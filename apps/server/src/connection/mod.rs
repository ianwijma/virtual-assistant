//! The WebSocket every device talks to the server over, at `/connection`.

mod admin_confirmation;
mod card_replies;
mod device_control;
mod registry;
mod rooms;
mod session;

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use heem_protocol::Envelope;
use heem_protocol::ids::DeviceId;
use tokio::sync::{mpsc, watch};

pub use admin_confirmation::ConfirmationCodes;
pub use device_control::{OUTCOME_TIMEOUT, PendingOutcome, send_device_command};
pub use registry::{Command, ConnectionId, ConnectionSink, Registry};
use session::Session;

use crate::bootstrap::AppState;
use crate::pairing::Place;

/// How long a write to a device may take. A device that stopped reading is
/// dropped after this, which also ends the growth of its (unbounded) command queue.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a web app's newer connection waits for the older one to end. A handler that
/// takes longer is not cut off: the newer one is closed, and tries again.
const OLDER_CONNECTION_ENDS_WITHIN: Duration = Duration::from_secs(5);

/// How many messages are held for a connection that waits for this. One more closes it.
const MAX_HELD_MESSAGES: usize = 16;

/// A message of more bytes than this gets extra time: as long as it needs on the
/// slowest line that is still used, in bytes a second. The app gives its own large
/// messages the same (`native_network.rs` in the bridge).
const SMALL_MESSAGE: usize = 64 * 1024;
const SLOWEST_LINE: f64 = 16.0 * 1024.0;

/// How long a message of this many bytes may take.
fn write_timeout(bytes: usize) -> Duration {
    if bytes <= SMALL_MESSAGE {
        return WRITE_TIMEOUT;
    }
    WRITE_TIMEOUT + Duration::from_secs_f64(bytes as f64 / SLOWEST_LINE)
}

/// The route handler: upgrade the request to a WebSocket and serve it.
pub async fn upgrade(
    State(state): State<AppState>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    socket: WebSocketUpgrade,
) -> Response {
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .map(str::to_string);
    let place = Place::of(address.ip());
    socket.on_upgrade(move |socket| serve(state, place, host, socket))
}

/// Serve one connection until it ends. One task per connection: it reads the
/// device's messages and the commands of the rest of the server, and writes
/// what the session wants to send.
async fn serve(state: AppState, place: Place, host: Option<String>, mut socket: WebSocket) {
    let (commands_in, mut commands) = mpsc::unbounded_channel();
    let connection = state.connections.register(commands_in.clone());
    if let Some(host) = host {
        state.connections.set_host(connection, host);
    }
    let mut replaced = state.connections.replaced_signal(connection);
    let mut session = Session::new(state.clone(), connection, place, commands_in);
    // What came while this connection waited for an older one to end.
    let mut held = VecDeque::new();

    'serving: loop {
        tokio::select! {
            () = until_replaced(&mut replaced) => break 'serving,
            frame = next_frame(&mut held, &mut socket) => match frame {
                // A replaced connection takes nothing more.
                _ if *replaced.borrow() => break 'serving,
                Some(Ok(Message::Text(text))) => {
                    // Text that is not an envelope is ignored, like an unknown type.
                    if let Ok(envelope) = Envelope::from_json(text.as_str()) {
                        // Waited for here, not in the handler, which is never cut off.
                        match session.takes_over(&envelope) {
                            Ok(None) => {}
                            Ok(Some(device)) => {
                                let older_ended = take_place(
                                    &state.connections,
                                    connection,
                                    &device,
                                    &mut replaced,
                                    &mut socket,
                                    &mut held,
                                );
                                if !older_ended.await {
                                    break 'serving;
                                }
                            }
                            Err(error) => {
                                tracing::warn!("a connection could not be taken over: {error}");
                                break 'serving;
                            }
                        }
                        session.handle(envelope).await;
                    }
                }
                // A binary message is a frame of microphone sound.
                Some(Ok(Message::Binary(bytes))) => session.on_binary(&bytes),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break 'serving,
            },
            command = commands.recv() => match command {
                _ if *replaced.borrow() => break 'serving,
                // Speech goes out as it is, in step with the envelopes after it.
                Some(Command::VoiceBinary(bytes)) => {
                    let frame = Message::Binary(bytes.into());
                    if !send_unless_replaced(&mut socket, &mut replaced, frame).await {
                        break 'serving;
                    }
                }
                Some(command) => session.command(command).await,
                None => break 'serving,
            },
        }
        // Before anything is sent: whatever the device learns, the claim is there.
        state.connections.set_claim(connection, session.device());
        for envelope in session.take_outgoing() {
            let Ok(text) = envelope.to_json() else {
                continue;
            };
            let frame = Message::Text(text.into());
            if !send_unless_replaced(&mut socket, &mut replaced, frame).await {
                break 'serving;
            }
        }
        if session.is_closing() {
            break 'serving;
        }
    }

    // Forget the connection first, so nothing is queued to it any more, then say
    // goodbye (bounded too: the device may have stopped reading).
    state.connections.remove(connection, |device| {
        state.notifications.device_disconnected(device);
        state.timers.device_disconnected(device);
    });
    session.ended().await;
    commands.close();
    // Only now is it gone for a newer connection of its device, which may be waiting.
    state.connections.release(connection);
    drop(replaced);
    let _ = send_bounded(&mut socket, Message::Close(None)).await;
}

/// The next message of the device: one that was held back first.
async fn next_frame(
    held: &mut VecDeque<Message>,
    socket: &mut WebSocket,
) -> Option<Result<Message, axum::Error>> {
    match held.pop_front() {
        Some(message) => Some(Ok(message)),
        None => socket.recv().await,
    }
}

/// A web app works on one connection (decision 2580): tell the older ones of this device
/// to end, and wait until they have. `false`: this connection closes instead, without
/// having become the device, because an older one did not end in time, a newer one took
/// this one's place, or the page is gone. The page's core tries again by itself.
async fn take_place(
    connections: &Registry,
    connection: ConnectionId,
    device: &DeviceId,
    replaced: &mut watch::Receiver<bool>,
    socket: &mut WebSocket,
    held: &mut VecDeque<Message>,
) -> bool {
    let Some(older) = connections.take_place_of(connection, device) else {
        return false;
    };
    let ended = tokio::time::timeout(OLDER_CONNECTION_ENDS_WITHIN, async {
        for older in older {
            older.closed().await;
        }
    });
    tokio::pin!(ended);
    loop {
        tokio::select! {
            biased;
            () = until_replaced(replaced) => return false,
            // Read, so the end of the socket is seen.
            frame = socket.recv() => match frame {
                Some(Ok(message @ (Message::Text(_) | Message::Binary(_))))
                    if held.len() < MAX_HELD_MESSAGES => held.push_back(message),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => return false,
            },
            ended = &mut ended => return ended.is_ok(),
        }
    }
}

/// Ready once a newer connection of the same web app takes this one's place.
async fn until_replaced(replaced: &mut watch::Receiver<bool>) {
    let _ = replaced.wait_for(|replaced| *replaced).await;
}

/// Send one frame, unless a newer connection takes this one's place first: a page that
/// stopped reading does not hold the newer one up. `false`: the connection must stop.
async fn send_unless_replaced(
    socket: &mut WebSocket,
    replaced: &mut watch::Receiver<bool>,
    message: Message,
) -> bool {
    tokio::select! {
        biased;
        () = until_replaced(replaced) => false,
        sent = send_bounded(socket, message) => sent,
    }
}

/// Send one frame. `false` when it failed or took too long: the connection must
/// then stop.
async fn send_bounded(socket: &mut WebSocket, message: Message) -> bool {
    let bytes = match &message {
        Message::Text(text) => text.len(),
        Message::Binary(bytes) => bytes.len(),
        _ => 0,
    };
    matches!(
        tokio::time::timeout(write_timeout(bytes), socket.send(message)).await,
        Ok(Ok(()))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_large_message_gets_more_time() {
        assert_eq!(write_timeout(0), WRITE_TIMEOUT);
        assert_eq!(write_timeout(SMALL_MESSAGE), WRITE_TIMEOUT);
        // The largest picture of a report, as base64.
        let picture = write_timeout(670_000);
        assert!(picture > Duration::from_secs(50) && picture < Duration::from_secs(52));
    }
}

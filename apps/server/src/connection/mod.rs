//! The WebSocket every device talks to the server over, at `/connection`.

mod admin_confirmation;
mod card_replies;
mod device_control;
mod registry;
mod rooms;
mod session;

use std::net::SocketAddr;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use heem_protocol::signin::Granted;
use heem_protocol::{Envelope, Message as ProtocolMessage};
use tokio::sync::mpsc;

pub use admin_confirmation::ConfirmationCodes;
pub use device_control::{OUTCOME_TIMEOUT, PendingOutcome, send_device_command};
pub use registry::{Command, ConnectionId, ConnectionSink, Registry};
use session::Session;

use crate::bootstrap::AppState;
use crate::pairing::Place;

/// How long a write to a device may take. A device that stopped reading is
/// dropped after this, which also ends the growth of its (unbounded) command queue.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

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
    let mut session = Session::new(state.clone(), connection, place, commands_in);

    'serving: loop {
        tokio::select! {
            frame = socket.recv() => match frame {
                Some(Ok(Message::Text(text))) => {
                    // Text that is not an envelope is ignored, like an unknown type.
                    if let Ok(envelope) = Envelope::from_json(text.as_str()) {
                        session.handle(envelope).await;
                    }
                }
                // A binary message is a frame of microphone sound.
                Some(Ok(Message::Binary(bytes))) => session.on_binary(&bytes),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break 'serving,
            },
            command = commands.recv() => match command {
                // Speech goes out as it is, in step with the envelopes after it.
                Some(Command::VoiceBinary(bytes)) => {
                    if !send_bounded(&mut socket, Message::Binary(bytes.into())).await {
                        break 'serving;
                    }
                }
                Some(command) => session.command(command).await,
                None => break 'serving,
            },
        }
        for envelope in session.take_outgoing() {
            let Ok(text) = envelope.to_json() else {
                continue;
            };
            if !send_bounded(&mut socket, Message::Text(text.into())).await {
                break 'serving;
            }
            if envelope.kind == Granted::TYPE {
                session.grant_written();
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
    // A grant whose write failed, and every grant still queued, stays approved
    // in the waiting devices table: the device is granted when it is back.
    session.ended().await;
    commands.close();
    let _ = send_bounded(&mut socket, Message::Close(None)).await;
}

/// Send one frame. `false` when it failed or took too long: the connection must
/// then stop.
async fn send_bounded(socket: &mut WebSocket, message: Message) -> bool {
    matches!(
        tokio::time::timeout(WRITE_TIMEOUT, socket.send(message)).await,
        Ok(Ok(()))
    )
}

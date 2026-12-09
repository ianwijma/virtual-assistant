//! The WebSocket every device talks to the server over, at `/connection`.

mod registry;
mod session;

use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use heem_protocol::signin::Granted;
use heem_protocol::{Envelope, Message as ProtocolMessage};
use tokio::sync::mpsc;

pub use registry::{Command, ConnectionId, ConnectionSink, Registry};
use session::Session;

use crate::bootstrap::AppState;

/// How long a write to a device may take. A device that stopped reading is
/// dropped after this, which also ends the growth of its (unbounded) command queue.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

/// The route handler: upgrade the request to a WebSocket and serve it.
pub async fn upgrade(State(state): State<AppState>, socket: WebSocketUpgrade) -> Response {
    socket.on_upgrade(move |socket| serve(state, socket))
}

/// Serve one connection until it ends. One task per connection: it reads the
/// device's messages and the commands of the rest of the server, and writes
/// what the session wants to send.
async fn serve(state: AppState, mut socket: WebSocket) {
    let (commands_in, mut commands) = mpsc::unbounded_channel();
    let connection = state.connections.register(commands_in.clone());
    let mut session = Session::new(state.clone(), connection, commands_in);

    'serving: loop {
        tokio::select! {
            frame = socket.recv() => match frame {
                Some(Ok(Message::Text(text))) => {
                    // Text that is not an envelope is ignored, like an unknown type.
                    if let Ok(envelope) = Envelope::from_json(text.as_str()) {
                        session.handle(envelope).await;
                    }
                }
                // Binary frames are not used yet.
                Some(Ok(Message::Binary(_) | Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break 'serving,
            },
            command = commands.recv() => match command {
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
    if let Some(device) = state.connections.remove(connection) {
        state.notifications.device_disconnected(&device);
    }
    // A grant whose write failed, and every grant still queued, is undone.
    session.ended().await;
    commands.close();
    while let Ok(command) = commands.try_recv() {
        if let Command::Granted {
            message, invite, ..
        } = command
        {
            session.undo_grant(&message.device, invite.as_deref()).await;
        }
    }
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

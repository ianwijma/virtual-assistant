//! The WebSocket every device talks to the server over, at `/connection`.

mod registry;
mod session;

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use heem_protocol::Envelope;
use tokio::sync::mpsc;

pub use registry::{Command, ConnectionId, Registry};
use session::Session;

use crate::bootstrap::AppState;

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
            if socket.send(Message::Text(text.into())).await.is_err() {
                break 'serving;
            }
        }
        if session.is_closing() {
            break 'serving;
        }
    }

    let _ = socket.send(Message::Close(None)).await;
    state.connections.remove(connection);
    session.ended();
}

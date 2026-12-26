//! A connection to the sound server over the PulseAudio protocol, which
//! PipeWire speaks too (`pipewire-pulse`). What is asked is with those who ask:
//! the volume (`computer_comfort`) and who records (`listening`).

use std::io::BufReader;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use pulseaudio::protocol::{
    self, AuthParams, AuthReply, Command, CommandReply, Prop, Props, SetClientNameReply,
};
use socket2::{Domain, SockAddr, Socket, Type};

/// How long one answer may take.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);

pub type AskError = Box<dyn std::error::Error + Send + Sync>;

/// A connection to the sound server.
pub struct SoundServer {
    socket: BufReader<UnixStream>,
    protocol_version: u16,
    next_number: u32,
}

impl SoundServer {
    pub fn connect() -> Result<Self, AskError> {
        let path = pulseaudio::socket_path_from_env().ok_or("there is no sound server")?;
        // A sound server that hangs has a full queue. Then this fails at once
        // instead of waiting for good.
        let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
        socket.set_nonblocking(true)?;
        socket.connect(&SockAddr::unix(path)?)?;
        socket.set_nonblocking(false)?;
        let socket = UnixStream::from(OwnedFd::from(socket));
        socket.set_read_timeout(Some(ANSWER_TIMEOUT))?;
        socket.set_write_timeout(Some(ANSWER_TIMEOUT))?;
        let mut server = Self {
            socket: BufReader::new(socket),
            protocol_version: protocol::MAX_VERSION,
            next_number: 0,
        };
        let cookie = pulseaudio::cookie_path_from_env()
            .and_then(|path| std::fs::read(path).ok())
            .unwrap_or_default();
        let auth: AuthReply = server.ask(&Command::Auth(AuthParams {
            version: protocol::MAX_VERSION,
            supports_shm: false,
            supports_memfd: false,
            cookie,
        }))?;
        server.protocol_version = protocol::MAX_VERSION.min(auth.version);
        let mut props = Props::new();
        props.set(Prop::ApplicationName, c"Heem");
        let _: SetClientNameReply = server.ask(&Command::SetClientName(props))?;
        Ok(server)
    }

    /// Sends a command and gives its number, which the answer repeats.
    fn send(&mut self, command: &Command) -> Result<u32, AskError> {
        let number = self.next_number;
        self.next_number = self.next_number.wrapping_add(1);
        protocol::write_command_message(
            self.socket.get_mut(),
            number,
            command,
            self.protocol_version,
        )?;
        Ok(number)
    }

    pub fn ask<R: CommandReply>(&mut self, command: &Command) -> Result<R, AskError> {
        let number = self.send(command)?;
        let (answered, reply) =
            protocol::read_reply_message(&mut self.socket, self.protocol_version)?;
        if answered != number {
            return Err("the sound server answered another question".into());
        }
        Ok(reply)
    }

    /// Has the sound server do something, which it answers without a value.
    pub fn tell(&mut self, command: &Command) -> Result<(), AskError> {
        let number = self.send(command)?;
        if protocol::read_ack_message(&mut self.socket)? != number {
            return Err("the sound server answered another question".into());
        }
        Ok(())
    }
}

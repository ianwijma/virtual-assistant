//! The volume of the sound output in use, asked of the sound server over the
//! PulseAudio protocol, which PipeWire speaks too (`pipewire-pulse`). The
//! output is looked up for each call, so a headset that takes over is followed.

use std::io::BufReader;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use pulseaudio::protocol::{
    self, AuthParams, AuthReply, ChannelVolume, Command, CommandReply, GetSinkInfo, Prop, Props,
    ServerInfo, SetClientNameReply, SetDeviceMuteParams, SetDeviceVolumeParams, SinkInfo, Volume,
};
use socket2::{Domain, SockAddr, Socket, Type};

/// How long one answer may take.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);
/// The output PulseAudio makes up when the computer has none.
const NO_OUTPUT: &[u8] = b"auto_null";

type AskError = Box<dyn std::error::Error + Send + Sync>;

/// A connection to the sound server.
struct SoundServer {
    socket: BufReader<UnixStream>,
    protocol_version: u16,
    next_number: u32,
}

impl SoundServer {
    fn connect() -> Result<Self, AskError> {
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

    fn ask<R: CommandReply>(&mut self, command: &Command) -> Result<R, AskError> {
        let number = self.send(command)?;
        let (answered, reply) =
            protocol::read_reply_message(&mut self.socket, self.protocol_version)?;
        if answered != number {
            return Err("the sound server answered another question".into());
        }
        Ok(reply)
    }

    /// Has the sound server do something, which it answers without a value.
    fn tell(&mut self, command: &Command) -> Result<(), AskError> {
        let number = self.send(command)?;
        if protocol::read_ack_message(&mut self.socket)? != number {
            return Err("the sound server answered another question".into());
        }
        Ok(())
    }

    /// The output in use. None when the computer has none.
    fn output(&mut self) -> Result<Option<SinkInfo>, AskError> {
        let server: ServerInfo = self.ask(&Command::GetServerInfo)?;
        let Some(name) = server
            .default_sink_name
            .filter(|name| !name.is_empty() && name.to_bytes() != NO_OUTPUT)
        else {
            return Ok(None);
        };
        let output = self.ask(&Command::GetSinkInfo(GetSinkInfo {
            index: None,
            name: Some(name),
        }))?;
        Ok(Some(output))
    }

    /// Whether the volume was set: not when another output is in use by now.
    /// Its volume may be far from this one, on somebody's ears.
    fn set_volume(&mut self, output_name: &str, percent: u8) -> Result<bool, AskError> {
        let Some(output) = self
            .output()?
            .filter(|output| name_of(output) == output_name)
        else {
            return Ok(false);
        };
        self.tell(&Command::SetSinkVolume(SetDeviceVolumeParams {
            device_index: Some(output.index),
            device_name: None,
            volume: volume_at(&output.cvolume, percent),
        }))?;
        // After the volume, so that the old one is never heard.
        if output.muted && percent > 0 {
            self.tell(&Command::SetSinkMute(SetDeviceMuteParams {
                device_index: Some(output.index),
                device_name: None,
                mute: false,
            }))?;
        }
        Ok(true)
    }
}

/// What tells one output from another: its name and the port in use. A
/// headphone in the same sound card is another port, with its own volume.
fn name_of(output: &SinkInfo) -> String {
    let name = output.name.to_string_lossy();
    match output.ports.get(output.active_port) {
        Some(port) => format!("{name}/{}", port.name.to_string_lossy()),
        None => name.into_owned(),
    }
}

/// The volume as the desktop shows it: that of the loudest channel. Above
/// 100% (amplified) it reads as 100.
fn percent_of(volume: &ChannelVolume) -> u8 {
    let loudest = loudest_of(volume);
    let normal = u64::from(Volume::NORM.as_u32());
    ((loudest * 100 + normal / 2) / normal).min(100) as u8
}

fn loudest_of(volume: &ChannelVolume) -> u64 {
    let channels = volume.channels().iter();
    channels.map(|v| u64::from(v.as_u32())).max().unwrap_or(0)
}

/// The same channels with the loudest at `percent`, and the others as far
/// below it as they were: a balance to the left stays one.
fn volume_at(now: &ChannelVolume, percent: u8) -> ChannelVolume {
    let loudest = loudest_of(now);
    let wanted = u64::from(Volume::NORM.as_u32()) * u64::from(percent) / 100;
    let mut volume = ChannelVolume::empty();
    for channel in now.channels() {
        let raw = (u64::from(channel.as_u32()) * wanted)
            .checked_div(loudest)
            .unwrap_or(wanted);
        volume.push(Volume::from_u32_clamped(raw as u32));
    }
    volume
}

/// The volume of the output in use, over a connection that is kept.
#[derive(Default)]
pub struct SoundOutput {
    kept: Option<SoundServer>,
    failed_before: bool,
}

impl SoundOutput {
    /// Runs `work` on the kept connection, or on a new one when there is none
    /// or the sound server has gone since. None when it cannot be asked.
    fn with_server<T>(
        &mut self,
        work: impl Fn(&mut SoundServer) -> Result<T, AskError>,
    ) -> Option<T> {
        if let Some(mut server) = self.kept.take()
            && let Ok(done) = work(&mut server)
        {
            self.kept = Some(server);
            return Some(done);
        }
        let done = SoundServer::connect().and_then(|mut server| {
            let done = work(&mut server)?;
            self.kept = Some(server);
            Ok(done)
        });
        match done {
            Ok(done) => {
                self.failed_before = false;
                Some(done)
            }
            Err(error) => {
                if !self.failed_before {
                    eprintln!("heem: could not ask the sound server for the volume: {error}");
                    self.failed_before = true;
                }
                None
            }
        }
    }

    /// The output in use and its volume; a muted one reads as 0. None without
    /// an output, or when the sound server cannot be asked.
    pub fn now(&mut self) -> Option<(String, u8)> {
        let output = self.with_server(SoundServer::output)??;
        let percent = if output.muted {
            0
        } else {
            percent_of(&output.cvolume)
        };
        Some((name_of(&output), percent))
    }

    /// Set the volume of this output. False when that was not done, such as
    /// when another output is in use by now.
    pub fn set_volume_percent(&mut self, output_name: &str, percent: u8) -> bool {
        self.with_server(|server| server.set_volume(output_name, percent))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::CString;

    use pulseaudio::protocol::port_info::{PortAvailable, PortDirection, PortInfo, PortType};

    use super::*;

    fn channels(raw: &[u32]) -> ChannelVolume {
        let mut volume = ChannelVolume::empty();
        for channel in raw {
            volume.push(Volume::from_u32_clamped(*channel));
        }
        volume
    }

    #[test]
    fn every_percent_reads_back_as_it_was_set() {
        for percent in 0..=100 {
            let set = volume_at(&channels(&[0x8000, 0x8000]), percent);
            assert_eq!(percent_of(&set), percent);
        }
    }

    #[test]
    fn the_balance_stays_and_silence_becomes_even() {
        let left = volume_at(&channels(&[0x8000, 0x4000]), 100);
        assert_eq!(left, channels(&[0x10000, 0x8000]));
        let from_silence = volume_at(&channels(&[0, 0]), 100);
        assert_eq!(from_silence, channels(&[0x10000, 0x10000]));
    }

    #[test]
    fn headphones_in_the_same_sound_card_are_another_output() {
        let mut card = SinkInfo {
            name: c"card".to_owned(),
            ports: ["speaker", "headphones"]
                .map(|name| PortInfo {
                    name: CString::new(name).unwrap(),
                    port_type: PortType::Unknown,
                    description: None,
                    dir: PortDirection::Output,
                    priority: 0,
                    available: PortAvailable::Unknown,
                    availability_group: None,
                })
                .into(),
            ..SinkInfo::default()
        };
        assert_eq!(name_of(&card), "card/speaker");
        card.active_port = 1;
        assert_eq!(name_of(&card), "card/headphones");
    }

    #[test]
    fn an_amplified_output_reads_as_100() {
        assert_eq!(percent_of(&channels(&[0x18000])), 100);
    }
}

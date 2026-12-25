//! Whether another application records from the microphone. On Linux the sound
//! server says so, over the PulseAudio protocol, which PipeWire speaks too
//! (`pipewire-pulse`), also for applications that use PipeWire directly.
//!
//! Windows and macOS have no check yet, as they have no lock check: always
//! listening stays off there. Windows can list the active sessions of the
//! capture devices with their process (`IAudioSessionManager2`), and macOS 14
//! the processes that record (`kAudioHardwarePropertyProcessObjectList` with
//! `kAudioProcessPropertyIsRunningInput`).

use super::ListeningControl;

/// What is known of the other applications that record.
#[derive(Clone, Debug, PartialEq, Eq)]
// A system without a check reads nothing.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub enum OtherRecorder {
    /// Nothing was read yet.
    NotRead,
    /// No other application records.
    Nobody,
    /// This application records. Empty when it gives no name.
    Application(String),
    /// The sound server cannot be asked.
    Unreadable,
}

/// Start watching the other recorders and tell the control what is read. The
/// sound server is asked only while always listening is on.
pub fn start_recorder_check(control: ListeningControl) {
    #[cfg(target_os = "linux")]
    linux::start(control);
    #[cfg(not(target_os = "linux"))]
    {
        drop(control);
        eprintln!(
            "heem: no check of other recorders on this system yet, so always listening waits"
        );
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::{HashMap, HashSet};
    use std::ffi::CStr;
    use std::io::BufReader;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    use pulseaudio::protocol::{
        self, AuthParams, AuthReply, ClientInfoList, Command, CommandReply, Prop, Props,
        SetClientNameReply, SourceInfoList, SourceOutputInfo, SourceOutputInfoList,
    };

    use super::{ListeningControl, OtherRecorder};

    /// How often the sound server is asked.
    const POLL: Duration = Duration::from_millis(500);
    /// How long one answer may take.
    const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);

    /// Volume meters read the microphone to draw a bar, and record nothing.
    /// GNOME leaves out the first two as well when it shows that the
    /// microphone is in use.
    const VOLUME_METERS: [&str; 4] = [
        "org.gnome.VolumeControl",
        "org.PulseAudio.pavucontrol",
        "org.kde.kmixd",
        "org.kde.plasma-pa",
    ];

    type AskError = Box<dyn std::error::Error + Send + Sync>;

    /// A connection to the sound server that only asks questions.
    struct SoundServer {
        socket: BufReader<UnixStream>,
        protocol_version: u16,
        next_number: u32,
    }

    impl SoundServer {
        fn connect() -> Result<Self, AskError> {
            let path = pulseaudio::socket_path_from_env().ok_or("there is no sound server")?;
            let socket = UnixStream::connect(path)?;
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

        fn ask<R: CommandReply>(&mut self, command: &Command) -> Result<R, AskError> {
            let number = self.next_number;
            self.next_number = self.next_number.wrapping_add(1);
            protocol::write_command_message(
                self.socket.get_mut(),
                number,
                command,
                self.protocol_version,
            )?;
            let (answered, reply) =
                protocol::read_reply_message(&mut self.socket, self.protocol_version)?;
            if answered != number {
                return Err("the sound server answered another question".into());
            }
            Ok(reply)
        }

        fn other_recorder(&mut self, own: &OwnProcess) -> Result<OtherRecorder, AskError> {
            let outputs: SourceOutputInfoList = self.ask(&Command::GetSourceOutputInfoList)?;
            if outputs.is_empty() {
                return Ok(OtherRecorder::Nobody);
            }
            let sources: SourceInfoList = self.ask(&Command::GetSourceInfoList)?;
            let microphones = sources
                .iter()
                .filter(|source| source.monitor_of_sink_index.is_none())
                .map(|source| source.index)
                .collect();
            let clients: ClientInfoList = self.ask(&Command::GetClientInfoList)?;
            let clients = clients
                .into_iter()
                .map(|client| (client.index, client.props))
                .collect();
            Ok(recorder_among(&outputs, &microphones, &clients, own))
        }
    }

    /// How this app shows up at the sound server.
    pub(super) struct OwnProcess {
        pub(super) process_id: String,
        pub(super) program_name: Option<String>,
    }

    impl OwnProcess {
        fn current() -> Self {
            Self {
                process_id: std::process::id().to_string(),
                program_name: std::env::current_exe()
                    .ok()
                    .and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned())),
            }
        }
    }

    /// A text property: of the stream itself, or else of the client it belongs to.
    fn text(stream: &Props, client: Option<&Props>, key: &CStr) -> Option<String> {
        let bytes = stream
            .get_bytes(key)
            .or_else(|| client.and_then(|props| props.get_bytes(key)))?;
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// The first stream that is another application recording from a microphone.
    ///
    /// Left out are this app, a stream that is paused, one that records what the
    /// computer plays, the volume meters, and the sound server's own streams,
    /// such as the inner side of a noise filter: who records through the filter
    /// has a stream of its own.
    pub(super) fn recorder_among(
        streams: &[SourceOutputInfo],
        microphones: &HashSet<u32>,
        clients: &HashMap<u32, Props>,
        own: &OwnProcess,
    ) -> OtherRecorder {
        for stream in streams {
            let Some(client_index) = stream.client_index else {
                continue;
            };
            if stream.corked || !microphones.contains(&stream.source_index) {
                continue;
            }
            let client = clients.get(&client_index);
            let of = |key: &CStr| text(&stream.props, client, key);
            let program = of(c"application.process.binary");
            let is_own = of(c"application.process.id").as_ref() == Some(&own.process_id)
                || (program.is_some() && program == own.program_name);
            let is_meter = of(c"application.id")
                .is_some_and(|id| VOLUME_METERS.contains(&id.as_str()))
                || of(c"stream.monitor").as_deref() == Some("true")
                || stream.resample_method.as_deref() == Some(c"peaks");
            let is_filter = stream.props.get_bytes(c"node.link-group").is_some();
            if is_own || is_meter || is_filter {
                continue;
            }
            let name = of(c"application.name").or(program).unwrap_or_default();
            return OtherRecorder::Application(name);
        }
        OtherRecorder::Nobody
    }

    /// Ask on the kept connection, or on a new one. One that failed is not kept.
    fn who_records(
        kept: &mut Option<SoundServer>,
        own: &OwnProcess,
    ) -> Result<OtherRecorder, AskError> {
        let mut server = match kept.take() {
            Some(server) => server,
            None => SoundServer::connect()?,
        };
        let recorder = server.other_recorder(own)?;
        *kept = Some(server);
        Ok(recorder)
    }

    pub fn start(control: ListeningControl) {
        let spawned = std::thread::Builder::new()
            .name("heem-recorder-check".to_owned())
            .spawn(move || {
                let own = OwnProcess::current();
                let mut kept: Option<SoundServer> = None;
                let mut failed_before = false;
                loop {
                    if control.asks_for_recorders() {
                        let mut read = who_records(&mut kept, &own);
                        // The sound server may just have started again: once more, on a
                        // new connection, before the person is warned.
                        if read.is_err() && !failed_before {
                            std::thread::sleep(POLL);
                            read = who_records(&mut kept, &own);
                        }
                        let recorder = match read {
                            Ok(recorder) => {
                                failed_before = false;
                                recorder
                            }
                            Err(error) => {
                                if !failed_before {
                                    eprintln!("heem: could not read who records: {error}");
                                    failed_before = true;
                                }
                                OtherRecorder::Unreadable
                            }
                        };
                        control.on_other_recorder(recorder);
                    } else {
                        kept = None;
                    }
                    std::thread::sleep(POLL);
                }
            });
        if let Err(error) = spawned {
            eprintln!("heem: could not start the check of other recorders: {error}");
        }
    }

    #[cfg(test)]
    mod tests {
        use std::ffi::CString;

        use super::*;

        const MICROPHONE: u32 = 1;
        const SPEAKER_MONITOR: u32 = 2;

        fn props(entries: &[(&CStr, &str)]) -> Props {
            let mut props = Props::new();
            for (key, value) in entries {
                props.set_bytes(key, CString::new(*value).unwrap().as_bytes_with_nul());
            }
            props
        }

        /// A running stream of the client 7 on the microphone.
        fn stream(entries: &[(&CStr, &str)]) -> SourceOutputInfo {
            SourceOutputInfo {
                client_index: Some(7),
                source_index: MICROPHONE,
                props: props(entries),
                ..SourceOutputInfo::default()
            }
        }

        fn found(streams: &[SourceOutputInfo], client: Props) -> OtherRecorder {
            let own = OwnProcess {
                process_id: "42".to_owned(),
                program_name: Some("heem-client".to_owned()),
            };
            let clients = HashMap::from([(7, client)]);
            recorder_among(streams, &HashSet::from([MICROPHONE]), &clients, &own)
        }

        #[test]
        fn another_application_is_named_by_its_stream_or_its_client() {
            let firefox = OtherRecorder::Application("Firefox".to_owned());
            let named = stream(&[(c"application.name", "Firefox")]);
            assert_eq!(found(&[named], Props::new()), firefox);
            let client = props(&[(c"application.name", "Firefox")]);
            assert_eq!(found(&[stream(&[])], client), firefox);
            assert_eq!(
                found(&[stream(&[])], Props::new()),
                OtherRecorder::Application(String::new()),
                "also without a name"
            );
        }

        #[test]
        fn what_is_no_other_recording_does_not_count() {
            let paused = SourceOutputInfo {
                corked: true,
                ..stream(&[])
            };
            let of_the_speaker = SourceOutputInfo {
                source_index: SPEAKER_MONITOR,
                ..stream(&[])
            };
            let of_the_sound_server = SourceOutputInfo {
                client_index: None,
                ..stream(&[])
            };
            let peaks = SourceOutputInfo {
                resample_method: Some(c"peaks".to_owned()),
                ..stream(&[])
            };
            let streams = [
                paused,
                of_the_speaker,
                of_the_sound_server,
                peaks,
                stream(&[(c"stream.monitor", "true")]),
                stream(&[(c"application.id", "org.PulseAudio.pavucontrol")]),
                stream(&[(c"node.link-group", "filter-chain-1")]),
                stream(&[(c"application.process.id", "42")]),
                stream(&[(c"application.process.binary", "heem-client")]),
            ];
            for stream in streams {
                assert_eq!(
                    found(std::slice::from_ref(&stream), Props::new()),
                    OtherRecorder::Nobody,
                    "{stream:?}"
                );
            }
            // Heem's own microphone, known by its client only.
            let own_client = props(&[(c"application.process.id", "42")]);
            assert_eq!(found(&[stream(&[])], own_client), OtherRecorder::Nobody);
        }

        /// By hand, on a computer with a sound server: prints who records now.
        #[test]
        #[ignore = "needs a sound server"]
        fn who_records_now() {
            let mut server = SoundServer::connect().unwrap();
            println!(
                "{:?}",
                server.other_recorder(&OwnProcess::current()).unwrap()
            );
        }
    }
}

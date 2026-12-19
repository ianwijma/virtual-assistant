# The development machine

What is installed on the machine the agent threads run on, and which
keys are set there. A thread reads this before it installs anything or
asks for a key.

Status: a record of the machine on 1 December 2026. The same install is
in `scripts/install-tools.sh`, for a fresh machine.
`scripts/check-tools.sh` lists what is installed, with the versions.

## Tools

Everything a thread needs for the first release is installed. The
versions are those of 1 December 2026.

| Tool | Version | For |
|---|---|---|
| Rust, with `rustfmt`, Clippy and `rust-src` | 1.100.1 | All Rust |
| Rust targets | | The browser (`wasm32-unknown-unknown`), Android (four), ARM64 Linux |
| `cargo-nextest`, `cargo-shear` | 0.9.152, 1.14.1 | Tests, unused dependencies |
| `sccache` | 0.20.1 | One compile cache for every worktree |
| `wasm-bindgen`, `wasm-opt` | 0.2.130, 120 | The core in the browser |
| Tauri CLI (`cargo tauri`) | 2.13.0 | The apps |
| `just` | 1.45.0 | One place for commands |
| Tauri's Linux libraries, `pkg-config`, clang, cmake, mold | WebKitGTK 2.52.6 | Building the desktop app |
| ALSA and PipeWire development files | | Sound |
| Node, npm, Bun | 22, 9.2, 1.3.9 | TypeScript |
| Java | 17 | Android builds |
| Android SDK: platforms 36 and 37.0, build tools 36.0.0, NDK 28.2, `adb`, the emulator | | Android. Tauri 2.13 compiles against platform 37.0 |
| An emulator phone, `heem-phone` | Android 16 | Android tests |
| Ollama, on this machine only | 0.40.19 | A local AI provider |
| `ffmpeg`, QEMU, Docker, Blender | 8.0.1, 10.2.1, 29.9, 5.3 | Films and sound, other desktops, containers, figures |
| `gh`, Claude Code, Codex, Tailscale | | Signed in |

Things to know:

- **The path.** Agent shells have a fixed path. The tools are linked into
  `~/.local/bin`, which is on it.
- **The environment.** `~/.heem-dev-env` sets `ANDROID_HOME`, `NDK_HOME`,
  `JAVA_HOME` and the `sccache` settings. It is loaded by every new
  shell.
- **The Android kit** is in `/workspace/tools/android-sdk`.
- **The wasm-bindgen CLI** must match the version of the `wasm-bindgen`
  crate. Install it again at the version the workspace pins.
- **Ollama** uses the small model `qwen3:1.7b`, under Apache 2.0, for
  the Ollama check. The machine has no graphics card, so it is slow.
  OpenRouter is the first provider here.
- **The Rust targets** for Android and ARM64 Linux are installed on the
  pinned Rust version. `rust-toolchain.toml` names only the browser
  target, so a new Rust version gets them from the install script.
- **A Tauri build works** for Linux and for Android. The set-up thread
  built the smallest Tauri 2 app outside the repository on 1 December
  2026: a `.deb` and an AppImage in about 3 minutes, and a debug APK for
  ARM64 in about 3 minutes.
- **Not yet tried:** building the server for ARM64 on this machine.
  There is no cross-linker; CI builds it on GitHub's ARM runners.

## Keys

The keys are in `~/.heem-secrets.env` on the machine, outside every
repository, and are loaded into every new shell. Never print a key,
commit one, or put one in a log. All were tested on 1 December 2026.

| Variable | Service | Tested by |
|---|---|---|
| `OPENROUTER_API_KEY` | OpenRouter | One short reply from a model |
| `DEEPGRAM_API_KEY` | Deepgram | Writing down two recordings |
| `ELEVENLABS_API_KEY` | ElevenLabs | Speaking one sentence |
| `CARTESIA_API_KEY` | Cartesia | Speaking one sentence |
| `HEEM_TEST_SMTP_HOST`, `_USER`, `_PASSWORD` | Gmail, with an app password | Signing in; nothing was sent |
| `HEEM_TEST_IMAP_HOST`, `_USER`, `_PASSWORD` | The same Gmail account | Opening the inbox read-only |
| `HEEM_TEST_GITHUB_TOKEN` | GitHub, limited to [the feedback repository](https://github.com/ianwijma/virtual-assistant-feedback) | Creating and closing one issue |
| `TS_AUTHKEY` | Tailscale, a reusable auth key | Joining from a container |
| `HEEM_TEST_YOUTUBE_API_KEY` | YouTube Data API v3 | One search call |

The two media servers of the package "Media sources" (an OpenSubsonic
server and Jellyfin) have no key. They run in local Docker containers for
the live test.

Rules for using them:

- **Spend little.** The accounts hold small amounts. A test calls a paid
  service once, with a short text or a few seconds of sound. Tests in CI
  use fakes and recorded sound, never these keys.
- **The mailbox is in real use.** Read it read-only. Send only to its own
  address. Never delete or move mail.
- **Tailscale.** A device that joins with the key stays on the owner's
  network. Log it out when the test is done, and name it so it can be
  recognised.
- **Feedback issues.** A test issue is closed straight after it is made.

Findings from the tests:

- Cartesia has retired the model `sonic-2`. `sonic-3` works, and Cartesia
  points to `sonic-latest`.
- The ElevenLabs key is on the starter tier, with a limit on characters
  each month.

## Open questions

None at the moment.

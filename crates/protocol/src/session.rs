//! Hello, welcome and what a device can do.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{Credential, DeviceId, PersonId};
use crate::people::Role;

/// A protocol version. A breaking change raises `major`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProtocolVersion {
    /// The major version.
    pub major: u16,
    /// The minor version.
    pub minor: u16,
}

impl ProtocolVersion {
    /// Whether this code works with a peer of that major version: the majors are equal.
    pub const fn works_with_major(major: u16) -> bool {
        major == PROTOCOL_VERSION.major
    }
}

/// The protocol version this code speaks.
pub const PROTOCOL_VERSION: ProtocolVersion = ProtocolVersion { major: 1, minor: 0 };

/// How a device shows the character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CharacterView {
    /// A live 3D view.
    Live,
    /// A still picture.
    Still,
}

/// What a device can do. Every field defaults to "no".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct Capabilities {
    /// It has a screen.
    #[ts(as = "Option<bool>", optional)]
    pub screen: bool,
    /// The A2UI catalog version it knows. Absent means it cannot draw described screens.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub a2ui_catalog: Option<u32>,
    /// How it shows the character. Absent means not at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub character: Option<CharacterView>,
    /// A person can type to it.
    #[ts(as = "Option<bool>", optional)]
    pub text_input: bool,
    /// It has a microphone.
    #[ts(as = "Option<bool>", optional)]
    pub microphone: bool,
    /// It has a speaker.
    #[ts(as = "Option<bool>", optional)]
    pub speaker: bool,
    /// It can listen for the wake word itself.
    #[ts(as = "Option<bool>", optional)]
    pub wake_word_on_device: bool,
    /// It can play media.
    #[ts(as = "Option<bool>", optional)]
    pub media: bool,
    /// It can pass on the notifications of its system.
    #[ts(as = "Option<bool>", optional)]
    pub notifications_source: bool,
    /// It can offer actions on notifications.
    #[ts(as = "Option<bool>", optional)]
    pub notifications_actions: bool,
    /// It can use the clipboard.
    #[ts(as = "Option<bool>", optional)]
    pub clipboard: bool,
    /// It can control windows.
    #[ts(as = "Option<bool>", optional)]
    pub window_control: bool,
    /// It can open its own settings when asked.
    #[ts(as = "Option<bool>", optional)]
    pub open_settings: bool,
    /// It can start applications.
    #[ts(as = "Option<bool>", optional)]
    pub start_applications: bool,
    /// It is always on.
    #[ts(as = "Option<bool>", optional)]
    pub always_on: bool,
    /// It can show an idle screen.
    #[ts(as = "Option<bool>", optional)]
    pub idle_screen: bool,
    /// It is the admin panel in a browser. Nobody talks to it, so the server sends
    /// it no assistants, no figures and no state of a voice.
    #[ts(as = "Option<bool>", optional)]
    pub admin_panel: bool,
    /// It is the web app in a browser. It works on one connection at a time, and
    /// until the first set-up of the server is finished it is only told that.
    #[ts(as = "Option<bool>", optional)]
    pub web_app: bool,
    /// Its page can sound a ring at this moment: the browser has neither paused it
    /// nor blocked its sound. Only a web app says it.
    #[ts(as = "Option<bool>", optional)]
    pub can_ring_now: bool,
}

/// Device to server: the first message on every connection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Hello {
    /// The protocol version the device speaks.
    pub version: ProtocolVersion,
    /// The build version of the app.
    pub app_version: String,
    /// The credential from sign-in. Absent on a device that is not set up yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub credential: Option<Credential>,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// The time zone the device is in now, an IANA name such as `Europe/Amsterdam`.
    /// Absent when the device cannot tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub time_zone: Option<String>,
}

impl Message for Hello {
    const TYPE: &'static str = "session.hello";
}

/// Server to device: the connection is accepted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Welcome {
    /// The protocol version the server speaks.
    pub version: ProtocolVersion,
    /// The build version of the server.
    pub server_version: String,
    /// The name of the household.
    pub household_name: String,
    /// The device this connection is. Absent before sign-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<DeviceId>,
    /// The person the device belongs to. Absent on a household device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person: Option<PersonId>,
    /// What that person may do, read when the session starts. Absent when
    /// there is no person. A client may shape what it shows by it; the
    /// server still checks every request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub role: Option<Role>,
}

impl Message for Welcome {
    const TYPE: &'static str = "session.welcome";
}

/// Which side has to update.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The app is too old.
    App,
    /// The server is too old.
    Server,
}

/// Server to device: the two versions cannot work together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct UpdateNeeded {
    /// The side that is behind.
    pub behind: Side,
}

impl Message for UpdateNeeded {
    const TYPE: &'static str = "session.update_needed";
}

/// Which way an address of the server goes. A device tries them in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServerAddressKind {
    /// The household's one address, chosen in the set-up.
    Household,
    /// An address on the home network.
    Home,
    /// The name of the server's computer on the home network (`.local`). It
    /// stays when the home address changes.
    HomeName,
    /// The server's address in its Tailscale network.
    Tailscale,
}

impl ServerAddressKind {
    /// The kind of an IP address. Tailscale gives IPv4 addresses in
    /// `100.64.0.0/10` and IPv6 addresses in `fd7a:115c:a1e0::/48`.
    pub fn of_ip(ip: IpAddr) -> Self {
        let tailscale = match ip {
            IpAddr::V4(v4) => {
                let [first, second, ..] = v4.octets();
                first == 100 && (64..128).contains(&second)
            }
            IpAddr::V6(v6) => v6.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
        };
        if tailscale {
            Self::Tailscale
        } else {
            Self::Home
        }
    }
}

/// One address the server can be reached at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServerAddress {
    /// Which way it goes.
    pub kind: ServerAddressKind,
    /// A host and port, as `session.connect` takes it. An IPv6 host is in brackets.
    pub address: String,
}

/// Server to device: every address the server can be reached at now. Sent to
/// each device that signs in, and to all of them when the addresses change. It
/// takes the place of the addresses told before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServerAddresses {
    /// The addresses, in the order to try them.
    pub addresses: Vec<ServerAddress>,
}

impl Message for ServerAddresses {
    const TYPE: &'static str = "session.server_addresses";
}

/// UI to its own core: connect to this server. The core keeps it and never
/// sends it on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Connect {
    /// A host, or host and port. The core connects to `wss://<address>/connection`,
    /// on port 443 when there is no port.
    pub address: String,
    /// The fingerprint of the server's key, when the UI knows it (an invite,
    /// a QR code or a found server). Absent: the core trusts the key of the
    /// first connection and keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub server_key_fingerprint: Option<String>,
}

impl Message for Connect {
    const TYPE: &'static str = "session.connect";
}

/// What kept a connection from being made, for the words a person sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ConnectFailure {
    /// The address is not one: the core cannot connect to it.
    AddressInvalid,
    /// Nothing answers at the address.
    Unreachable,
    /// Something answers there, and it is not a Heem server.
    NotHeem,
    /// A server answers there with another key than the expected one.
    OtherServer,
    /// The server runs an older version than this app.
    OlderServer,
}

/// Core to its own UI: the connection a `session.connect` asked for could not
/// be made, or was lost. It answers that `session.connect`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ConnectFailed {
    /// Why, in words for a log or a detail line.
    pub reason: String,
    /// What kept it from being made. Absent when a connection that was made
    /// was lost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub failure: Option<ConnectFailure>,
}

impl Message for ConnectFailed {
    const TYPE: &'static str = "session.connect_failed";
}

/// What the server answers at `/app/version.json`, a plain request without a
/// sign-in that the web app makes before it connects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WebAppVersion {
    /// The version the server runs.
    pub server_version: String,
}

/// Between the UI and its own core, never sent to the server: where the page
/// is, such as a step of the first set-up. The UI sends it when the place
/// changes, and the core keeps it in the page's temporary storage. After a
/// reload the core sends the kept one to the UI first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PageLocation {
    /// The place, in the UI's own words, for example `setup/ai_provider`.
    pub location: String,
}

impl Message for PageLocation {
    const TYPE: &'static str = "session.page_location";
}

/// UI to its own core, never sent to the server: forget the sign-in. The core
/// clears the page's temporary storage: the credential and the page location.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ForgetSignIn {}

impl Message for ForgetSignIn {
    const TYPE: &'static str = "session.forget_sign_in";
}

/// UI to its own core, never sent to the server: try again to store the sign-in of
/// `signin.not_saved`. Answered with the `signin.granted` that was held back, or with
/// `signin.not_saved`. The request fails when the core holds no such sign-in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct KeepSignInAgain {}

impl Message for KeepSignInAgain {
    const TYPE: &'static str = "session.keep_sign_in_again";
}

/// UI to its own core, never sent to the server: try the last signed-in server
/// again now, without waiting for the next try.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct SessionRetry {}

impl Message for SessionRetry {
    const TYPE: &'static str = "session.retry";
}

/// Device to server: what the device can do has changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct CapabilitiesChanged {
    /// The new capabilities.
    pub capabilities: Capabilities,
}

impl Message for CapabilitiesChanged {
    const TYPE: &'static str = "session.capabilities";
}

// biome-ignore-all format: generated
// biome-ignore-all lint: generated
// Generated from crates/protocol. Do not edit by hand.
// To regenerate, run:
//   HEEM_UPDATE_TYPES=1 cargo nextest run -p heem-protocol generated_types_are_current

export type MessageId = number;

export type Envelope = { 
/**
 * The message name, for example `session.hello`.
 */
type: string, 
/**
 * The id the sender gave this message.
 */
id: MessageId, 
/**
 * The id of the message this one answers. Left out when absent.
 */
re?: MessageId, 
/**
 * The message's own fields. Their shape depends on `type`.
 */
body: unknown, };

export type PersonId = string;

export type DeviceId = string;

export type AssistantId = string;

export type ConversationId = string;

export type ListId = string;

export type GalleryId = string;

export type PictureId = string;

export type TimerId = string;

export type ChangeId = string;

export type CommandKey = string;

export type CardId = string;

export type Credential = string;

export type LogId = "household" | { "person": PersonId };

export type Seq = number;

export type Version = number;

export type Timestamp = number;

export type CalendarDate = string;

export type ProtocolVersion = { 
/**
 * The major version.
 */
major: number, 
/**
 * The minor version.
 */
minor: number, };

export type CharacterView = "live" | "still";

export type Capabilities = { 
/**
 * It has a screen.
 */
screen?: boolean, 
/**
 * The A2UI catalog version it knows. Absent means it cannot draw described screens.
 */
a2ui_catalog?: number, 
/**
 * How it shows the character. Absent means not at all.
 */
character?: CharacterView, 
/**
 * A person can type to it.
 */
text_input?: boolean, 
/**
 * It has a microphone.
 */
microphone?: boolean, 
/**
 * It has a speaker.
 */
speaker?: boolean, 
/**
 * It can listen for the wake word itself.
 */
wake_word_on_device?: boolean, 
/**
 * It can play media.
 */
media?: boolean, 
/**
 * It can pass on the notifications of its system.
 */
notifications_source?: boolean, 
/**
 * It can offer actions on notifications.
 */
notifications_actions?: boolean, 
/**
 * It can use the clipboard.
 */
clipboard?: boolean, 
/**
 * It can control windows.
 */
window_control?: boolean, 
/**
 * It can open its own settings when asked.
 */
open_settings?: boolean, 
/**
 * It can start applications.
 */
start_applications?: boolean, 
/**
 * It is always on.
 */
always_on?: boolean, 
/**
 * It can show an idle screen.
 */
idle_screen?: boolean, 
/**
 * It is the admin panel in a browser. Nobody talks to it, so the server sends
 * it no assistants, no figures and no state of a voice.
 */
admin_panel?: boolean, 
/**
 * It is the web app in a browser. It works on one connection at a time, and
 * until the first set-up of the server is finished it is only told that.
 */
web_app?: boolean, 
/**
 * Its page can sound a ring at this moment: the browser has neither paused it
 * nor blocked its sound. Only a web app says it.
 */
can_ring_now?: boolean, };

export type Hello = { 
/**
 * The protocol version the device speaks.
 */
version: ProtocolVersion, 
/**
 * The build version of the app.
 */
app_version: string, 
/**
 * The credential from sign-in. Absent on a device that is not set up yet.
 */
credential?: Credential, 
/**
 * What the device can do.
 */
capabilities: Capabilities, 
/**
 * The time zone the device is in now, an IANA name such as `Europe/Amsterdam`.
 * Absent when the device cannot tell.
 */
time_zone?: string, };

export type Welcome = { 
/**
 * The protocol version the server speaks.
 */
version: ProtocolVersion, 
/**
 * The build version of the server.
 */
server_version: string, 
/**
 * The name of the household.
 */
household_name: string, 
/**
 * The device this connection is. Absent before sign-in.
 */
device?: DeviceId, 
/**
 * The person the device belongs to. Absent on a household device.
 */
person?: PersonId, 
/**
 * What that person may do, read when the session starts. Absent when
 * there is no person. A client may shape what it shows by it; the
 * server still checks every request.
 */
role?: Role, };

export type Side = "app" | "server";

export type UpdateNeeded = { 
/**
 * The side that is behind.
 */
behind: Side, };

export type CapabilitiesChanged = { 
/**
 * The new capabilities.
 */
capabilities: Capabilities, };

export type ServerAddressKind = "household" | "home" | "home_name" | "tailscale";

export type ServerAddress = { 
/**
 * Which way it goes.
 */
kind: ServerAddressKind, 
/**
 * A host and port, as `session.connect` takes it. An IPv6 host is in brackets.
 */
address: string, };

export type ServerAddresses = { 
/**
 * The addresses, in the order to try them.
 */
addresses: Array<ServerAddress>, };

export type Connect = { 
/**
 * A host, or host and port. The core connects to `wss://<address>/connection`,
 * on port 443 when there is no port.
 */
address: string, 
/**
 * The fingerprint of the server's key, when the UI knows it (an invite,
 * a QR code or a found server). Absent: the core trusts the key of the
 * first connection and keeps it.
 */
server_key_fingerprint?: string, };

export type ConnectFailure = "address_invalid" | "unreachable" | "not_heem" | "other_server" | "older_server";

export type ConnectFailed = { 
/**
 * Why, in words for a log or a detail line.
 */
reason: string, 
/**
 * What kept it from being made. Absent when a connection that was made
 * was lost.
 */
failure?: ConnectFailure, };

export type PageLocation = { 
/**
 * The place, in the UI's own words, for example `setup/ai_provider`.
 */
location: string, };

export type ForgetSignIn = Record<string, never>;

export type KeepSignInAgain = Record<string, never>;

export type SessionRetry = Record<string, never>;

export type DeviceKind = "personal" | "household";

export type DeviceForm = "phone" | "tablet" | "desktop" | "web_app" | "admin_panel";

export type SignInEmail = { 
/**
 * The email address.
 */
email: string, };

export type CodeSent = Record<string, never>;

export type SignInCode = { 
/**
 * The email address the code was sent for.
 */
email: string, 
/**
 * The code.
 */
code: string, };

export type SignInAccepted = Record<string, never>;

export type SignInInvite = { 
/**
 * The invite code.
 */
code: string, };

export type AskToJoin = { 
/**
 * What the device is.
 */
form: DeviceForm, 
/**
 * What the device can do.
 */
capabilities: Capabilities, 
/**
 * The waiting token of an earlier `signin.waiting`, when the device announces itself
 * again. Without it, or with one the server does not know, it is a new request.
 */
waiting_token?: string, };

export type WaitingForApproval = { 
/**
 * The secret the device keeps and sends with `signin.ask_to_join` when it announces
 * itself again, to take over its own request. A device that takes over its request gets
 * the same token back.
 */
waiting_token: string, 
/**
 * The number of two digits that the device shows, and the admin panel with the request.
 */
match_number: number, };

export type JoinApproved = { 
/**
 * The waiting token of the request, for `signin.register`.
 */
waiting_token: string, };

export type ListExistingDevices = { 
/**
 * The key of the browser it is in, as in `signin.register`. Only a browser sends it.
 */
browser_key?: string, };

export type ExistingDevice = { 
/**
 * The id of the device.
 */
device: DeviceId, 
/**
 * Its name.
 */
device_name: string, 
/**
 * The name of the room it is in.
 */
room_name?: string, 
/**
 * What it is. Absent when it never said.
 */
form?: DeviceForm, 
/**
 * When it was added.
 */
registered_at: Timestamp, 
/**
 * Whether it is connected now.
 */
connected: boolean, 
/**
 * Whether it was registered in the browser whose key was sent. One browser can be
 * several, each of another form. Absent means false.
 */
is_this_browser?: boolean, };

export type ExistingDevices = { 
/**
 * A person's own personal devices, with their admin panels, or the household devices.
 */
devices: Array<ExistingDevice>, };

export type Register = { 
/**
 * Whether the device is personal or household.
 */
kind: DeviceKind, 
/**
 * What the device is.
 */
form: DeviceForm, 
/**
 * The name of the device.
 */
name: string, 
/**
 * The room the device is in.
 */
room?: string, 
/**
 * What the device can do.
 */
capabilities: Capabilities, 
/**
 * The waiting token of an approved request. A household device needs it.
 */
waiting_token?: string, 
/**
 * The device whose place this one takes, from `signin.devices`. Absent: a new device.
 */
existing_device?: DeviceId, 
/**
 * The person said that this device takes the place of `existing_device` also while that
 * one is online, which signs it out there. Absent means false: such a device is then
 * refused with `device_is_online`.
 */
confirms_online_device?: boolean, 
/**
 * The random key a browser keeps, of at least 32 characters, so that it stays the same
 * device. Every page that signs in from a browser sends it. It is no sign-in. An admin
 * panel gets its device back by it; any other form finds it with
 * `signin.devices_list`. Ignored when it is shorter.
 */
browser_key?: string, };

export type Withdraw = { 
/**
 * The waiting token of the request, from `signin.waiting`.
 */
waiting_token: string, };

export type Withdrawn = Record<string, never>;

export type Granted = { 
/**
 * The credential to keep in secure storage.
 */
credential: Credential, 
/**
 * The id of the device.
 */
device: DeviceId, 
/**
 * The person the device belongs to. Absent on a household device.
 */
person?: PersonId, 
/**
 * What that person may do, read when the device is granted. Absent when
 * there is no person. A client may shape what it shows by it; the
 * server still checks every request.
 */
role?: Role, };

export type SignInNotSaved = Record<string, never>;

export type RefusedReason = "wrong" | "expired" | "too_many_tries" | "not_approved" | "setup_not_finished" | "device_not_available" | "device_is_online";

export type Refused = { 
/**
 * Why it was refused.
 */
reason: RefusedReason, };

export type AdminConfirmationRequestCode = Record<string, never>;

export type AdminConfirmationCodeRequested = Record<string, never>;

export type AdminConfirmationCheckCode = { 
/**
 * The code.
 */
code: string, };

export type AdminConfirmationAccepted = { 
/**
 * How long the confirmation holds, in seconds: this connection may remove
 * its own device and save its own accent. A duration, since the tablet's
 * clock may be off.
 */
valid_for_seconds: number, };

export type AdminConfirmationRefusedReason = "wrong" | "too_many_tries";

export type AdminConfirmationRefused = { 
/**
 * Why it was refused.
 */
reason: AdminConfirmationRefusedReason, };

export type AdminConfirmationNeeded = Record<string, never>;

export type MailSecurity = "tls" | "start_tls" | "none";

export type SetupNeeded = { 
/**
 * Whether the mail account is already saved.
 */
mail_account_set: boolean, 
/**
 * What the set-up's address field is filled with: the household's address
 * when one was chosen, else the server's first number address on the home
 * network. Absent when it has neither.
 */
suggested_household_address?: string, };

export type SetupMailAccount = { 
/**
 * The host name of the mail server.
 */
host: string, 
/**
 * The port of the mail server.
 */
port: number, 
/**
 * How the connection is encrypted.
 */
security: MailSecurity, 
/**
 * The user name for the mail server.
 */
username: string, 
/**
 * The password for the mail server.
 */
password: string, 
/**
 * The address the mails are sent from.
 */
from_address: string, };

export type SetupHousehold = { 
/**
 * The name of the household.
 */
household_name: string, 
/**
 * The language of the welcome, a BCP 47 tag such as `en`. The server keeps
 * it as the household's interface language, and keeps English in place of a
 * language the interface does not have.
 */
interface_language: string, 
/**
 * The household's time zone, an IANA name such as `Europe/Amsterdam`. The
 * server refuses a name it does not know.
 */
time_zone?: string, 
/**
 * The household's one address, a host only: a number address or a domain
 * name, without a scheme, port or path. It is fixed once the default
 * household assistant exists.
 */
household_address: string, 
/**
 * The admin was told that the household's address does not lead to this
 * server, and goes on with it.
 */
household_address_confirmed?: boolean, };

export type SetupAiProvider = { 
/**
 * The name of the assistant.
 */
assistant_name: string, 
/**
 * The language it speaks, for example `en`.
 */
language: string, 
/**
 * The AI provider, for example `openrouter`.
 */
provider_name: string, 
/**
 * The model at that provider. Empty until the provider's default is set.
 */
model_name: string, 
/**
 * The provider's API key. The server keeps it in the vault.
 */
api_key: string, 
/**
 * The household's address as the sender saw it. This step fixes the
 * stored one, so it is refused when the two differ.
 */
household_address: string, };

export type SetupSaved = Record<string, never>;

export type SetupRefusedReason = "already_set_up" | "mail_failed" | "admin_not_signed_in" | "provider_not_supported" | "api_key_missing" | "vault_failed" | "assistant_name_not_valid" | "time_zone_not_known" | "household_address_not_valid" | "household_address_fixed" | "household_address_elsewhere" | "household_address_missing" | "household_address_changed";

export type SetupRefused = { 
/**
 * Why it was refused.
 */
reason: SetupRefusedReason, 
/**
 * The mail server's answer, when the mail account failed.
 */
detail?: string, };

export type Role = "admin" | "member";

export type InvitePerson = { 
/**
 * The email address of the person.
 */
email: string, 
/**
 * The role the person gets.
 */
role: Role, };

export type PersonInvited = { 
/**
 * The id of the invited person.
 */
person: PersonId, };

export type ListPeople = Record<string, never>;

export type ListedPerson = { 
/**
 * The id of the person.
 */
person: PersonId, 
/**
 * The email address of the person.
 */
email: string, 
/**
 * The name of the person. Absent when no name is set.
 */
name?: string, 
/**
 * What the person may do.
 */
role: Role, };

export type PeopleListed = { 
/**
 * The people, oldest first.
 */
people: Array<ListedPerson>, };

export type HouseholdPeopleRead = Record<string, never>;

export type HouseholdMember = { 
/**
 * The id of the person.
 */
person: PersonId, 
/**
 * The name of the person. Absent when no name is set.
 */
name?: string, 
/**
 * The value of the person's `accent` setting. Absent when not set.
 */
accent?: unknown, 
/**
 * Whether the person has a photo.
 */
has_photo: boolean, };

export type HouseholdPeople = { 
/**
 * The members, oldest first.
 */
people: Array<HouseholdMember>, };

export type ListWaitingDevices = Record<string, never>;

export type WaitingDevice = { 
/**
 * The id of the request, for `devices.approve` and `devices.revoke`. A new device gets
 * it as its own id.
 */
device: DeviceId, 
/**
 * What the device can do.
 */
capabilities: Capabilities, 
/**
 * What the device is.
 */
form: DeviceForm, 
/**
 * The number of two digits that the device shows too.
 */
match_number: number, 
/**
 * When the device first asked.
 */
requested_at: Timestamp, };

export type WaitingDevices = { 
/**
 * The waiting devices.
 */
devices: Array<WaitingDevice>, };

export type ListNotSignedIn = Record<string, never>;

export type OpenWithoutSignIn = { 
/**
 * What it is. Absent when it did not say: only the web app and the admin panel do.
 */
form?: DeviceForm, 
/**
 * Since when it is connected.
 */
connected_at: Timestamp, };

export type NotSignedIn = { 
/**
 * The open pages and apps.
 */
open_without_sign_in: Array<OpenWithoutSignIn>, };

export type HouseholdDevicesRead = Record<string, never>;

export type HouseholdDeviceName = { 
/**
 * The device.
 */
device_id: DeviceId, 
/**
 * Its name.
 */
device_name: string, };

export type HouseholdDevices = { 
/**
 * The devices, by name.
 */
household_devices: Array<HouseholdDeviceName>, };

export type ApproveDevice = { 
/**
 * The device to approve.
 */
device: DeviceId, };

export type RevokeDevice = { 
/**
 * The device to remove.
 */
device: DeviceId, 
/**
 * Only end its sign-in, as Sign out and Reset do: the device stays in the list, so that
 * it can be chosen later. Only for a personal device; denied for any other. Absent
 * means false.
 */
keeps_device?: boolean, };

export type DeviceDone = Record<string, never>;

export type CreateDeviceInvite = { 
/**
 * How many devices may use the invite. Unlimited when absent.
 */
max_devices?: number, 
/**
 * Until when the invite works. Unlimited when absent.
 */
valid_until?: Timestamp, };

export type DeviceInviteCreated = { 
/**
 * The invite code.
 */
code: string, 
/**
 * The fingerprint of the server's key, for the device to check.
 */
server_key_fingerprint: string, };

export type WithdrawDeviceInvite = { 
/**
 * The invite code to withdraw.
 */
code: string, };

export type AssignedAssistant = { 
/**
 * The assistant's id.
 */
assistant: AssistantId, 
/**
 * The name of the assistant.
 */
name: string, 
/**
 * The phrases that wake the assistant, in order.
 */
wake_phrases: Array<AssignedWakePhrase>, };

export type AssignedWakePhrase = { 
/**
 * The ways to spell the phrase: the phrase as the household typed it
 * first, then its other spellings.
 */
spellings: Array<string>, };

export type AssistantsAssigned = { 
/**
 * The assistants on the device: the ones assigned to it and the ones on
 * every device.
 */
assistants: Array<AssignedAssistant>, };

export type PermissionDenied = { 
/**
 * One line that says why.
 */
reason: string, };

export type Change = { 
/**
 * The id the device gave this change.
 */
change: ChangeId, 
/**
 * The log the change goes to.
 */
log: LogId, 
/**
 * The key of the record the change is about. Absent for plain additions.
 */
record_key?: string, 
/**
 * The version the change was based on. Absent for plain additions.
 */
based_on?: Version, 
/**
 * The change makes the record. It is refused, with the value that stands,
 * when the record is already there. Absent means false.
 */
creates_record?: boolean, 
/**
 * The kind of event, for example `list.item_added`.
 */
kind: string, 
/**
 * The event's own data.
 */
data: unknown, };

export type Push = { 
/**
 * The changes, in order.
 */
changes: Array<Change>, };

export type Accepted = { 
/**
 * The change.
 */
change: ChangeId, 
/**
 * The position it got in its log.
 */
seq: Seq, };

export type RefusedChange = { 
/**
 * The change.
 */
change: ChangeId, 
/**
 * What the record is now.
 */
current: unknown, 
/**
 * The version of the record now.
 */
version: Version, 
/**
 * Why it was refused, when it was not stale: unknown setting, wrong type, not allowed.
 */
reason?: string, };

export type PushResult = { 
/**
 * The changes that were stored.
 */
accepted: Array<Accepted>, 
/**
 * The changes that were refused.
 */
refused: Array<RefusedChange>, };

export type LogPosition = { 
/**
 * The log.
 */
log: LogId, 
/**
 * The device has read up to this position.
 */
after: Seq, };

export type Follow = { 
/**
 * The positions.
 */
from: Array<LogPosition>, };

export type LogEvent = { 
/**
 * The position in the log.
 */
seq: Seq, 
/**
 * The kind of event, for example `list.item_added`.
 */
kind: string, 
/**
 * The key of the record the event is about.
 */
record_key?: string, 
/**
 * The person who caused the event.
 */
by?: PersonId, 
/**
 * When the event was stored.
 */
at: Timestamp, 
/**
 * The event's own data.
 */
data: unknown, };

export type Events = { 
/**
 * The log.
 */
log: LogId, 
/**
 * The events.
 */
events: Array<LogEvent>, };

export type Followed = Record<symbol, never>;

export type ReadTo = { 
/**
 * The log.
 */
log: LogId, 
/**
 * The last position the device stored.
 */
seq: Seq, };

export type Typed = { 
/**
 * The assistant that is spoken to.
 */
assistant: AssistantId, 
/**
 * The text.
 */
text: string, 
/**
 * The email the words are about: Reply and Ask a question on an email
 * card. When it is gone, or not the person's, the reply is `email.email`
 * without one, and no turn starts.
 */
about_email?: AboutEmail, 
/**
 * The conversation the words go into. Absent: the one that goes on, or a new one when
 * none does. A chosen one is named in a `conversations.entered`; one that is not the
 * person's own is answered with `permission.denied`, and no turn starts.
 */
conversation?: ChosenConversation, };

export type Speaker = "heard" | "typed" | "assistant";

export type VoiceText = { 
/**
 * The line. The same number is sent again with more text.
 */
line: number, 
/**
 * Who the line comes from.
 */
from: Speaker, 
/**
 * New text to add to the end of the line.
 */
append: string, 
/**
 * The line is complete.
 */
done: boolean, 
/**
 * The assistant whose words these are, or that the person spoke or typed to. A device
 * that shows another one leaves the line out. Absent only when the server knows none.
 */
assistant?: AssistantId, };

export type ToolsUsed = { 
/**
 * The assistant that answered, as in `voice.text`.
 */
assistant?: AssistantId, 
/**
 * The assistant composed a card and it was shown.
 */
screen_composed: boolean, 
/**
 * The other tools that did their work, such as `timers.set_timer`, each once, in the
 * order of their first use.
 */
tool_names: Array<string>, };

export type DeviceState = "idle" | "listening" | "thinking" | "speaking" | "follow_up" | "refusing" | "ringing";

export type VoiceState = { 
/**
 * What the device is doing.
 */
state: DeviceState, 
/**
 * The microphone is muted.
 */
muted?: boolean, 
/**
 * A notification has arrived.
 */
notification_arrived?: boolean, };

export type Played = { 
/**
 * The samples played so far.
 */
samples_played: number, 
/**
 * The delay of the output device, in milliseconds.
 */
output_delay_ms: number, 
/**
 * The device has stopped playing.
 */
playback_stopped: boolean, };

export type SpeechLoudness = { 
/**
 * Where the first value starts, in samples of the answer, as `voice.played` counts them.
 */
from_sample: number, 
/**
 * The loudness (RMS, 0 to 1) of each 20 ms of speech from there on, as far as it came.
 */
loudness: Array<number>, };

export type SpeechClause = { 
/**
 * The words, as they are spoken. Empty for speech that has no captions, such as an
 * announcement: those of the answer before go away.
 */
clause_text: string, 
/**
 * Where the clause's audio starts, in samples of the answer, as `voice.played` counts
 * them. 0 starts a new answer.
 */
clause_start_sample: number, };

export type Closed = Record<string, never>;

export type ConversationPlace = { 
/**
 * When something was last said in it.
 */
last_active_at: Timestamp, 
/**
 * The conversation.
 */
conversation_id: ConversationId, };

export type ConversationsList = { 
/**
 * Only what comes after this one: the last of the page before. Absent for the first
 * page.
 */
after?: ConversationPlace, };

export type ConversationSummary = { 
/**
 * The conversation.
 */
conversation_id: ConversationId, 
/**
 * The assistant it is with.
 */
assistant: AssistantId, 
/**
 * The first words of the person, cut when they are long. Absent when they said none,
 * as in a summary of an email.
 */
first_words?: string, 
/**
 * When something was last said in it.
 */
last_active_at: Timestamp, 
/**
 * Words may go into it. False: it can only be read, as its assistant was removed, or
 * does not answer this person on this device any more.
 */
can_go_on: boolean, };

export type ConversationsPage = { 
/**
 * Newest first.
 */
conversations: Array<ConversationSummary>, 
/**
 * There are older ones.
 */
has_more: boolean, };

export type ConversationRead = { 
/**
 * The conversation.
 */
conversation_id: ConversationId, 
/**
 * Only the lines before this one. Absent for the newest lines.
 */
before_line?: number, };

export type ConversationLine = { 
/**
 * Its number, as in `voice.text`. A number is left out where no line was shown. An
 * answer that was cut off has the number of the line after it.
 */
line: number, 
/**
 * Who it is from.
 */
from: Speaker, 
/**
 * The words.
 */
line_text: string, 
/**
 * When it was said.
 */
said_at: Timestamp, };

export type ConversationLines = { 
/**
 * The conversation.
 */
conversation_id: ConversationId, 
/**
 * The assistant it is with.
 */
assistant: AssistantId, 
/**
 * Oldest first.
 */
lines: Array<ConversationLine>, 
/**
 * There are earlier lines.
 */
has_more: boolean, };

export type ChosenConversation = { "choice": "new" } | { "choice": "kept", 
/**
 * The conversation.
 */
conversation_id: ConversationId, };

export type ConversationEntered = { 
/**
 * The conversation.
 */
conversation_id: ConversationId, 
/**
 * The assistant it is with.
 */
assistant: AssistantId, };

export type StartCall = { 
/**
 * The assistant that is called.
 */
assistant: AssistantId, };

export type MuteCall = { 
/**
 * The microphone is muted.
 */
muted: boolean, };

export type EndCall = Record<string, never>;

export type PushToTalkChange = "pressed" | "released" | "cancelled";

export type PushToTalk = { 
/**
 * What happened to the key.
 */
change: PushToTalkChange, };

export type SpeakerChipId = number;

export type SpeakerRecognised = { 
/**
 * The id of this chip. A touch on it reports this id.
 */
chip: SpeakerChipId, 
/**
 * The person who was recognised.
 */
person: PersonId, 
/**
 * The person's name. Absent when nobody has set one.
 */
name?: string, 
/**
 * The person has a photo. The device fetches it with `GET /people/{person_id}/photo`.
 */
has_photo: boolean, 
/**
 * The person's `accent` setting, as the settings carry it. Absent when the person
 * has set none: the device keeps its own.
 */
accent?: unknown, };

export type SpeakerGuest = Record<string, never>;

export type ReportWrongMatch = { 
/**
 * The chip that was touched.
 */
chip: SpeakerChipId, };

export type RecordingKind = { "kind": "wake_word", 
/**
 * The phrase that was said.
 */
phrase: string, } | { "kind": "sentence", 
/**
 * The place of the sentence in the list of sentences.
 */
index: number, };

export type EnrolmentRecording = { 
/**
 * What the recording holds.
 */
kind: RecordingKind, 
/**
 * The sound, in order.
 */
frames: Array<AudioFrame>, };

export type Submit = { 
/**
 * The recordings.
 */
recordings: Array<EnrolmentRecording>, };

export type Done = Record<string, never>;

export type EnrolmentRefused = { 
/**
 * Why the request is refused.
 */
reason: string, };

export type Delete = Record<string, never>;

export type VoicePart = { "kind": "sentence", 
/**
 * The stable number of the sentence.
 */
index: number, 
/**
 * The sentence to read.
 */
text: string, } | { "kind": "wake_word", 
/**
 * The phrase to say.
 */
phrase: string, 
/**
 * The assistant the phrase belongs to.
 */
assistant: AssistantId, 
/**
 * The name of that assistant.
 */
assistant_name: string, };

export type VoicePartState = { 
/**
 * The part.
 */
part: VoicePart, 
/**
 * How many recordings of it are kept.
 */
recordings_kept: number, 
/**
 * How many recordings of it are needed.
 */
recordings_needed: number, 
/**
 * Whether the part is still to record.
 */
to_record: boolean, };

export type EnrolmentState = { 
/**
 * Since when the voice is recorded. Absent while no voice is recorded.
 */
recorded_since?: Timestamp, 
/**
 * Every part, in order: the sentences, then per assistant its wake word phrases.
 */
parts: Array<VoicePartState>, };

export type NotificationId = string;

export type DeliveryId = string;

export type NotificationOwner = { "type": "person", 
/**
 * The person.
 */
person: PersonId, } | { "type": "household" };

export type NotificationKind = "notification" | "reminder" | "approval" | "question" | "timer" | "refused_change" | "voice_match_report" | "update_notice";

export type Section = "needs_attention" | "being_worked_on" | "settled";

export type TimerRingRef = { 
/**
 * The timer that rang.
 */
timer_id: TimerId, 
/**
 * The occurrence it rang for: the time the timer was due.
 */
due_at: Timestamp, };

export type ListRef = { 
/**
 * The list.
 */
list_id: ListId, };

export type Arrival = "silent" | "sound" | "spoken";

export type ForwardOrigin = { 
/**
 * The device that forwarded it.
 */
device: DeviceId, 
/**
 * The application that showed it on that device.
 */
application: string, 
/**
 * The source device's own key for the notification.
 */
source_key: string, 
/**
 * The application takes a reply to it. A reply is offered, never required.
 */
can_reply?: boolean, 
/**
 * A reply that did not reach the application. The notification is open again,
 * and takes no other reply.
 */
undelivered_reply?: string, };

export type ApprovalValueKind = "text" | "placeholder";

export type ApprovalViewValue = { 
/**
 * Whether it is the call's text or a placeholder word.
 */
value_kind: ApprovalValueKind, 
/**
 * The text, or the placeholder word.
 */
value_text: string, };

export type ApprovalViewRow = { 
/**
 * The argument's name, made readable, such as "To" or "Items 2 · Name".
 * When two names would read the same, both show their exact names.
 */
label: string, 
/**
 * Whether the label is the exact name, case kept, shown as written.
 */
label_is_exact_name: boolean, 
/**
 * The values: one, or one per item of a list of plain values.
 */
values: Array<ApprovalViewValue>, };

export type ApprovalView = { 
/**
 * The name of the assistant that asks, for the head line "Juno asks".
 */
assistant_name: string, 
/**
 * The tool's technical name, such as `notifications.send`.
 */
tool_name: string, 
/**
 * What the tool does, shown as the heading.
 */
tool_description: string, 
/**
 * One row per value of the call, in the order the model gave them.
 */
rows: Array<ApprovalViewRow>, };

export type Notification = { 
/**
 * The id of the notification.
 */
notification_id: NotificationId, 
/**
 * Whose it is.
 */
owner: NotificationOwner, 
/**
 * What it is.
 */
kind: NotificationKind, 
/**
 * Where it comes from, for example `email`, `assistant` or the forwarding application.
 */
source_name: string, 
/**
 * The title.
 */
title: string, 
/**
 * The text.
 */
body: string, 
/**
 * When it arrived.
 */
arrived_at: Timestamp, 
/**
 * The part of the list it sits in.
 */
section: Section, 
/**
 * Whether it must be answered before it can be acknowledged.
 */
needs_answer: boolean, 
/**
 * The people who have seen it.
 */
seen_by: Array<PersonId>, 
/**
 * Hidden until then.
 */
snoozed_until?: Timestamp, 
/**
 * The answer, once given.
 */
answer_text?: string, 
/**
 * Where it was forwarded from, if it was.
 */
forwarded_from?: ForwardOrigin, 
/**
 * Whether an action for the source device waits until that device is back.
 */
waiting_for_source: boolean, 
/**
 * The timer occurrence it rings for, when it is a ring. The timer card
 * acts on the matching notification with `notifications.acted`.
 */
timer_ring?: TimerRingRef, 
/**
 * The notification of a new email whose email holds a login code. The code
 * itself is asked with `email.login_code.get`. Never set on the copy a
 * household device gets, nor for a household mailbox.
 */
has_login_code?: boolean, 
/**
 * The view of the call an approval waits for, when its tool has no
 * read-back of its own. Without it the title says what is asked.
 */
approval_view?: ApprovalView, 
/**
 * The list it opens, when a list was sent to the device. Opening the
 * notification opens the list.
 */
list_ref?: ListRef, 
/**
 * The feedback report it is about. Only an admin's device gets it.
 */
feedback_report_key?: string, 
/**
 * A reply to the email it is about may have gone out: the mail server stopped
 * answering while it took it. Cleared once a reply went out for sure.
 */
reply_may_have_gone_out?: boolean, };

export type NotificationAction = { "type": "open" } | { "type": "open_on_source" } | { "type": "acknowledge" } | { "type": "reply", 
/**
 * The reply.
 */
text: string, } | { "type": "approve" } | { "type": "refuse" } | { "type": "accept" } | { "type": "skip_version" } | { "type": "snooze", 
/**
 * Until when. Without it: until tomorrow morning.
 */
until?: Timestamp, } | { "type": "delete" } | { "type": "move", 
/**
 * The section to move it to.
 */
section: Section, };

export type SourceRequest = { "type": "reply", 
/**
 * The reply.
 */
text: string, } | { "type": "open" };

export type NotificationDelivered = { 
/**
 * The notification.
 */
notification: Notification, 
/**
 * This delivery to this device. Kept when it is sent again.
 */
delivery_id: DeliveryId, 
/**
 * How it reaches this device.
 */
arrival: Arrival, 
/**
 * When set, title and body are empty: a household device may only say who it is for.
 */
owner_only: boolean, };

export type NotificationsReceived = { 
/**
 * The deliveries, changes and removals taken in.
 */
delivery_ids: Array<DeliveryId>, };

export type NotificationsConfirmed = { 
/**
 * The deliveries, changes and removals whose receipt is saved.
 */
delivery_ids: Array<DeliveryId>, };

export type NotificationChanged = { 
/**
 * The notification as it is now.
 */
notification: Notification, 
/**
 * This change to this device. Kept when it is sent again.
 */
delivery_id: DeliveryId, };

export type NotificationRemoved = { 
/**
 * The notification that is gone.
 */
notification_id: NotificationId, 
/**
 * This removal to this device. Kept when it is sent again.
 */
delivery_id: DeliveryId, };

export type NotificationForwarded = { 
/**
 * The application that showed it.
 */
application: string, 
/**
 * The device's own key for it.
 */
source_key: string, 
/**
 * The title.
 */
title: string, 
/**
 * The text.
 */
body: string, 
/**
 * Whether it must be answered.
 */
needs_answer: boolean, 
/**
 * Whether the application takes a reply to it. It does not make the reply required.
 */
can_reply: boolean, };

export type NotificationActed = { 
/**
 * The notification.
 */
notification_id: NotificationId, 
/**
 * What was done.
 */
action: NotificationAction, 
/**
 * When, if it may have waited for a connection. Absent: just now. An
 * acknowledgment from before the last snooze changes nothing.
 */
acted_at?: Timestamp, };

export type NotificationAnswerNotSent = Record<symbol, never>;

export type SourceActionRequested = { 
/**
 * This request. Kept when it is sent again.
 */
delivery_id: DeliveryId, 
/**
 * The notification.
 */
notification_id: NotificationId, 
/**
 * The application that showed it.
 */
application: string, 
/**
 * The device's own key for it.
 */
source_key: string, 
/**
 * What to do.
 */
request: SourceRequest, };

export type NotificationSourceStarted = { 
/**
 * What every `source_key` of this run begins with.
 */
key_prefix: string, };

export type NotificationSourceClosed = { 
/**
 * The device's own key for it.
 */
source_key: string, 
/**
 * The application put another one in its place, which is forwarded on its own.
 */
was_replaced: boolean, };

export type SourceActionOutcome = "carried_out" | "notification_gone" | "not_offered" | "application_gone" | "not_handed_over";

export type SourceActionEnded = { 
/**
 * The request.
 */
delivery_id: DeliveryId, 
/**
 * How it ended.
 */
outcome: SourceActionOutcome, };

export type WindowActionKind = "bring_forward" | "minimize" | "maximize" | "close";

export type DeviceCommandKind = { "type": "open_settings" } | { "type": "window_action", 
/**
 * What to do with the window.
 */
action: WindowActionKind, 
/**
 * Part of the application's name, or `None` to ignore it.
 */
application_name: string | null, 
/**
 * Part of the window's title, or `None` to ignore it.
 */
window_title: string | null, };

export type DeviceCommandResult = { "type": "done" } | { "type": "no_match" } | { "type": "ambiguous", 
/**
 * The titles of the windows that matched.
 */
window_titles: Array<string>, } | { "type": "failed" };

export type DeviceCommand = { 
/**
 * Names this command, so the device's reply can say which one it answers.
 */
command_key: CommandKey, 
/**
 * What the device is asked to do.
 */
command: DeviceCommandKind, };

export type DeviceCommandOutcome = { 
/**
 * The command this answers.
 */
command_key: CommandKey, 
/**
 * What came of it.
 */
outcome: DeviceCommandResult, };

export type ScreenLayoutVersion = { 
/**
 * Our screen's name, for example `timers` or `lists`.
 */
screen: string, 
/**
 * The version of the layout. It rises by one with each change.
 */
layout_version: number, };

export type LayoutsHeld = { 
/**
 * The A2UI catalog version of the device. `None`: it did not say.
 */
a2ui_catalog: number | null, 
/**
 * One entry for each of our screens the device has a layout of.
 */
layouts: Array<ScreenLayoutVersion>, };

export type LayoutUpdate = { 
/**
 * Our screen's name.
 */
screen: string, 
/**
 * The version of this layout.
 */
layout_version: number, 
/**
 * The lowest A2UI catalog version the layout needs.
 */
min_a2ui_catalog: number, 
/**
 * The layout, as A2UI 1.0 JSON.
 */
a2ui_layout: unknown, };

export type TagEvent = { 
/**
 * The tag's name, such as `smile` or `listen`.
 */
tag: string, 
/**
 * The value after the colon, such as `500`.
 */
value?: string, 
/**
 * When the device fires the tag.
 */
moment: TagMoment, };

export type TagMoment = { "kind": "in_clause", 
/**
 * The clause's number in this answer.
 */
clause: number, 
/**
 * Where the clause's audio starts, in samples from the start of the answer.
 */
clause_start_sample: number, 
/**
 * Time from the clause's start, in milliseconds.
 */
at_ms: number, } | { "kind": "at_text_offset", 
/**
 * Characters of the reply text as sent, counted in Unicode scalar values, with the tags removed.
 */
text_offset_chars: number, } | { "kind": "after_answer" };

export type GlanceBarKind = "alarms" | "urgent_items" | "list";

export type GlanceFact = { "fact_kind": "alarm", 
/**
 * The alarm.
 */
timer_id: TimerId, 
/**
 * What it is called, when it has a name.
 */
label?: string, 
/**
 * When it rings next. A repeating alarm that rings now already shows
 * its next time.
 */
due_at: Timestamp, 
/**
 * It is ringing now.
 */
ringing: boolean, } | { "fact_kind": "timer", 
/**
 * The timer.
 */
timer_id: TimerId, 
/**
 * What it is called, when it has a name.
 */
label?: string, 
/**
 * When it rings. Absent for a ringing timer with no next due time: the
 * tablet shows it as ringing, without a clock time.
 */
due_at?: Timestamp, 
/**
 * It is ringing now.
 */
ringing: boolean, } | { "fact_kind": "notification", 
/**
 * The notification.
 */
notification_id: NotificationId, 
/**
 * Its title.
 */
title: string, 
/**
 * Its text, when it has some.
 */
body?: string, } | { "fact_kind": "list", 
/**
 * The list.
 */
list_id: ListId, 
/**
 * Its name.
 */
list_name: string, 
/**
 * How many entries are not ticked.
 */
open_entry_count: number, };

export type GlanceBar = { 
/**
 * What kind of bar it is.
 */
bar_kind: GlanceBarKind, 
/**
 * The fact it shows.
 */
fact: GlanceFact, 
/**
 * The time the bar applies to: the due time of an alarm or timer, the time a
 * notification arrived. Absent for a list, and for a ringing timer with no
 * next due time.
 */
applies_at?: Timestamp, };

export type GlanceBarsChanged = { 
/**
 * At most three, in the order the tablet shows them.
 */
bars: Array<GlanceBar>, };

export type PinnedKind = "area" | "list" | "module_screen";

export type PinnedArea = { 
/**
 * The place, from 1 to 4.
 */
pin_position: number, 
/**
 * What the entry points at.
 */
pinned_kind: PinnedKind, 
/**
 * Which one: an area name, a list id or a module screen name.
 */
pinned_key: string, };

export type Ping = Record<string, never>;

export type Pong = Record<string, never>;

export type AudioFrame = { 
/**
 * The samples. A full frame has `FRAME_SAMPLES` of them, or `SPEECH_FRAME_SAMPLES`
 * when it is speech.
 */
samples: Array<number>, };

export type FigurePackageRef = { 
/**
 * The figure, for example `axolotl`.
 */
figure_id: string, 
/**
 * The version of the figure.
 */
figure_version: string, 
/**
 * The SHA-256 of the package's zip, as lower-case hex.
 */
package_hash: string, 
/**
 * The choice made for each option: option name to choice name.
 */
choices: { [key in string]: string }, };

export type AssistantFigure = { 
/**
 * The assistant.
 */
assistant_id: AssistantId, 
/**
 * Its figure. `None` means the assistant shows the sound wave.
 */
figure: FigurePackageRef | null, };

export type AssistantFigures = { 
/**
 * One entry per assistant on the device.
 */
assistants: Array<AssistantFigure>, };

export type BonePose = { 
/**
 * The humanoid bone name, for example `hips` or `head`.
 */
bone: string, 
/**
 * The local rotation as a quaternion: x, y, z, w.
 */
rotation: [number, number, number, number], };

export type ExpressionWeight = { 
/**
 * The expression name.
 */
name: string, 
/**
 * How strong it is, from 0 to 1.
 */
weight: number, };

export type Pose = { 
/**
 * The rotation of each bone.
 */
bones: Array<BonePose>, 
/**
 * The position of the hips in metres.
 */
hips_position: [number, number, number], 
/**
 * The weight of each expression.
 */
expressions: Array<ExpressionWeight>, 
/**
 * The point the eyes look at. Absent means straight ahead.
 */
look_at?: [number, number, number], };

export type Step = { "step": "device", 
/**
 * The message.
 */
envelope: Envelope, } | { "step": "server", 
/**
 * The message.
 */
envelope: Envelope, } | { "step": "disconnected" } | { "step": "reconnected" };

export type PanelPageOffered = { 
/**
 * The assistant that answers.
 */
assistant: AssistantId, 
/**
 * The name of the page, for the button.
 */
page_name: string, 
/**
 * The page's address in the panel, without the first `/`, such as `ai-providers`.
 */
page_address: string, };

export type PersonDetails = { 
/**
 * What the assistants call the person, when that is not their name.
 */
called_name?: string, 
/**
 * The birthday.
 */
birthday?: CalendarDate, 
/**
 * What the person does not eat, in their own words.
 */
food_to_avoid?: string, };

export type RememberedFact = { 
/**
 * The id of the fact.
 */
fact_id: string, 
/**
 * The sentence.
 */
fact_text: string, 
/**
 * It was kept by an assistant, in a conversation. When false, the person wrote it.
 */
kept_by_assistant: boolean, 
/**
 * The name of that assistant, while it exists.
 */
assistant_name?: string, 
/**
 * When it was kept.
 */
kept_at: Timestamp, };

export type ReadAboutYou = Record<string, never>;

export type SavePersonDetails = { 
/**
 * The fields as the person saw them saved when they changed them.
 */
seen_details: PersonDetails, 
/**
 * The fields as they are to be.
 */
details: PersonDetails, };

export type AddFact = { 
/**
 * The sentence.
 */
fact_text: string, };

export type ChangeFact = { 
/**
 * The id of the fact.
 */
fact_id: string, 
/**
 * The new sentence.
 */
fact_text: string, };

export type RemoveFact = { 
/**
 * The id of the fact.
 */
fact_id: string, };

export type AboutYouChangedMeanwhile = { 
/**
 * What is known now.
 */
known: AboutYou, };

export type AboutYou = { 
/**
 * What has a field of its own.
 */
details: PersonDetails, 
/**
 * The sentences, oldest first.
 */
facts: Array<RememberedFact>, };

export type RoomId = string;

export type AssistantOwner = { "type": "household" } | { "type": "person", 
/**
 * The person.
 */
person: PersonId, };

export type DeviceChoice = { "type": "all" } | { "type": "chosen", 
/**
 * The devices.
 */
devices: Array<DeviceId>, };

export type ModuleChoice = { "type": "all" } | { "type": "named", 
/**
 * The names of the modules.
 */
module_names: Array<string>, };

export type WakePhrase = { 
/**
 * The ways to spell the phrase: the phrase as the household typed it
 * first, then its other spellings.
 */
spellings: Array<string>, };

export type FigureChoice = { 
/**
 * The figure, for example `axolotl`.
 */
figure_id: string, 
/**
 * The choice made for each option: option name to choice name.
 */
choices: { [key in string]: string }, };

export type ElevenLabsVoice = { 
/**
 * The model, for example `eleven_v4_turbo`.
 */
model_name: string, 
/**
 * How steady the voice is, from 0 (lively) to 100 (always the same).
 * Absent while nobody has set it.
 */
stability_percent?: number, 
/**
 * How close it stays to the original voice, from 0 to 100. Absent while
 * nobody has set it.
 */
similarity_percent?: number, };

export type AssistantDraft = { 
/**
 * The name of the assistant.
 */
name: string, 
/**
 * The language it speaks, for example `en`.
 */
language: string, 
/**
 * It serves guests.
 */
serves_guests: boolean, 
/**
 * Whose it is.
 */
owner: AssistantOwner, 
/**
 * A person's own assistant also answers the rest of the household.
 */
shared_with_household: boolean, 
/**
 * The assistant's personality and purpose, part of its instructions.
 */
personality?: string, 
/**
 * How it talks, in its instructions. Absent: as the household chose.
 */
way_of_talking?: string, 
/**
 * The AI provider, for example `openrouter`.
 */
provider_name: string, 
/**
 * The model at that provider.
 */
model_name: string, 
/**
 * The modules it has.
 */
modules: ModuleChoice, 
/**
 * The phrases that wake it, in order.
 */
wake_phrases: Array<WakePhrase>, 
/**
 * The text-to-speech voice. Absent means the household's default voice.
 */
voice_id?: string, 
/**
 * The figure. Absent means no figure: a sound wave is shown.
 */
figure?: FigureChoice, 
/**
 * The devices it is on.
 */
devices: DeviceChoice, 
/**
 * How long, in milliseconds, it listens after its wake word. Absent
 * means the default of 8 seconds.
 */
listen_after_wake_ms?: number, 
/**
 * How strict it is in recognising a voice: the lowest similarity that
 * counts as a match, from 40 to 100. Absent keeps what is stored; a new
 * assistant then uses the default of 60. Only an admin sets it.
 */
strictness_percent?: number, 
/**
 * How it speaks with a voice of ElevenLabs. Absent keeps what is stored.
 * Only an admin sets it.
 */
elevenlabs_voice?: ElevenLabsVoice, };

export type AssistantRecord = { 
/**
 * The assistant's id.
 */
assistant: AssistantId, 
/**
 * The name of the assistant.
 */
name: string, 
/**
 * The language it speaks, for example `en`.
 */
language: string, 
/**
 * It serves guests.
 */
serves_guests: boolean, 
/**
 * Whose it is.
 */
owner: AssistantOwner, 
/**
 * A person's own assistant also answers the rest of the household.
 */
shared_with_household: boolean, 
/**
 * The assistant's personality and purpose, part of its instructions.
 */
personality?: string, 
/**
 * How it talks, in its instructions. Absent: as the household chose.
 */
way_of_talking?: string, 
/**
 * The AI provider, for example `openrouter`.
 */
provider_name: string, 
/**
 * The model at that provider.
 */
model_name: string, 
/**
 * The modules it has.
 */
modules: ModuleChoice, 
/**
 * The phrases that wake it, in order.
 */
wake_phrases: Array<WakePhrase>, 
/**
 * The text-to-speech voice. Absent means the household's default voice.
 */
voice_id?: string, 
/**
 * The figure. Absent means no figure: a sound wave is shown.
 */
figure?: FigureChoice, 
/**
 * The devices it is on.
 */
devices: DeviceChoice, 
/**
 * How long, in milliseconds, it listens after its wake word. Absent
 * means no stored row: the default of 8 seconds applies.
 */
listen_after_wake_ms?: number, 
/**
 * How strict it is in recognising a voice: the lowest similarity that
 * counts as a match, from 40 to 100. Absent means no stored row: the
 * default of 60 applies.
 */
strictness_percent?: number, 
/**
 * How it speaks with a voice of ElevenLabs. Absent means no stored row:
 * the default model, and the voice's own settings.
 */
elevenlabs_voice?: ElevenLabsVoice, };

export type SettingOwner = { "type": "household" } | { "type": "person", 
/**
 * The person.
 */
person: PersonId, } | { "type": "device", 
/**
 * The device.
 */
device: DeviceId, };

export type SettingValue = { 
/**
 * The key of the setting.
 */
setting_key: string, 
/**
 * The value, as JSON.
 */
value: unknown, };

export type ListedDevice = { 
/**
 * The id of the device.
 */
device: DeviceId, 
/**
 * The name of the device.
 */
name: string, 
/**
 * Whether the device is a person's or the household's.
 */
kind: DeviceKind, 
/**
 * What the device is. Absent when it never said.
 */
form?: DeviceForm, 
/**
 * The person the device belongs to. Absent for a household device.
 */
person?: PersonId, 
/**
 * The name of the room the device is in.
 */
room_name?: string, 
/**
 * When the device was registered.
 */
registered_at: Timestamp, 
/**
 * The device was removed and its credential cancelled.
 */
revoked: boolean, 
/**
 * The device is connected now.
 */
connected: boolean, };

export type PersonRecord = { 
/**
 * The id of the person.
 */
person: PersonId, 
/**
 * The email address of the person.
 */
email: string, 
/**
 * The person's name, when one is set.
 */
name?: string, 
/**
 * What the person may do.
 */
role: Role, 
/**
 * The person is removed.
 */
removed: boolean, 
/**
 * The person has a photo. Clients fetch it with `GET /people/{person_id}/photo`.
 */
has_photo: boolean, 
/**
 * The devices of the person.
 */
devices: Array<DeviceId>, 
/**
 * How many things the assistants know about the person. What they are is on the
 * person's own page "About you" only.
 */
known_things_count: number, };

export type ListedInvite = { 
/**
 * The invite code.
 */
code: string, 
/**
 * How many devices may use the invite. Unlimited when absent.
 */
max_devices?: number, 
/**
 * How many devices were added with it.
 */
devices_added: number, 
/**
 * Until when the invite works. Unlimited when absent.
 */
valid_until?: Timestamp, 
/**
 * The person who made the invite.
 */
created_by: PersonId, };

export type ListedRoom = { 
/**
 * The id of the room.
 */
room: RoomId, 
/**
 * The name of the room.
 */
room_name: string, };

export type ListedModule = { 
/**
 * The name of the module.
 */
module_name: string, };

export type ProviderState = "not_set_up" | "ready" | "failing";

export type ListedProvider = { 
/**
 * The name of the provider, for example `openrouter`.
 */
provider_name: string, 
/**
 * The provider needs an API key.
 */
needs_key: boolean, 
/**
 * Where the provider stands.
 */
state: ProviderState, };

export type FeedbackKind = "bug_report" | "suggestion";

export type FeedbackStatus = "waiting_for_review" | "sending" | "sent";

export type ListedReport = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * What kind of report it is.
 */
kind: FeedbackKind, 
/**
 * The title.
 */
title: string, 
/**
 * The name shown in the issue.
 */
filed_by_name: string, 
/**
 * When it was filed.
 */
filed_at: Timestamp, 
/**
 * Where it is in its life.
 */
status: FeedbackStatus, 
/**
 * It is sent, but its pictures could not be put into the issue.
 */
is_missing_pictures: boolean, };

export type ReportAttachmentKind = "fact" | "log_line";

export type ReportAttachment = { 
/**
 * The place of the attachment in the report, from 0.
 */
position: number, 
/**
 * A fact or a log line.
 */
attachment_kind: ReportAttachmentKind, 
/**
 * The name of a fact. Absent for a log line.
 */
label?: string, 
/**
 * The fact's value, or the log line.
 */
attachment_text: string, 
/**
 * Whether it is left out of the issue.
 */
is_removed: boolean, };

export type ReportLogUndo = { "step": "all_logs" } | { "step": "one_line", 
/**
 * The place of the line in the report, from 0.
 */
position: number, };

export type GithubTokenCheck = "not_set" | "works" | "rights_unknown" | "lacks_right" | "not_accepted" | "not_checked";

export type AdminRefusedReason = "not_found" | "last_admin" | "last_assistant" | "not_to_yourself" | "invalid_value" | "already_sent" | "report_changed" | "gallery_changed" | "no_git_hub_token" | "token_not_accepted" | "token_lacks_right" | "service_failed" | "link_not_valid";

export type AdminRefused = { 
/**
 * Why it was refused.
 */
reason: AdminRefusedReason, 
/**
 * More about the failure, when there is something to say.
 */
detail?: string, };

export type ListAssistants = Record<string, never>;

export type AssistantsListed = { 
/**
 * The assistants.
 */
assistants: Array<AssistantRecord>, 
/**
 * The cloud voice company of the household's voice, which speaks for every
 * assistant without a voice of its own. Absent when that voice runs on the
 * server.
 */
household_voice_company?: string, };

export type GetAssistant = { 
/**
 * The assistant.
 */
assistant: AssistantId, };

export type AssistantFound = { 
/**
 * The assistant.
 */
assistant: AssistantRecord, };

export type CreateAssistant = { 
/**
 * What the assistant is like.
 */
draft: AssistantDraft, };

export type AssistantCreated = { 
/**
 * The new assistant.
 */
assistant: AssistantRecord, };

export type ChangeAssistant = { 
/**
 * The assistant to change.
 */
assistant: AssistantId, 
/**
 * What it is like from now on.
 */
draft: AssistantDraft, };

export type AssistantChanged = { 
/**
 * The assistant as it is now.
 */
assistant: AssistantRecord, };

export type RemoveAssistant = { 
/**
 * The assistant to remove.
 */
assistant: AssistantId, };

export type AssistantRemoved = Record<string, never>;

export type AssignAssistant = { 
/**
 * The assistant.
 */
assistant: AssistantId, 
/**
 * Whose it is from now on.
 */
owner: AssistantOwner, 
/**
 * The devices it is on from now on.
 */
devices: DeviceChoice, };

export type ListProviders = Record<string, never>;

export type ProvidersListed = { 
/**
 * The providers.
 */
providers: Array<ListedProvider>, };

export type TestProvider = { 
/**
 * The provider to try.
 */
provider_name: string, 
/**
 * The model to try.
 */
model_name: string, };

export type ProviderTested = { 
/**
 * The model answered.
 */
works: boolean, 
/**
 * What went wrong, when it did not work.
 */
detail?: string, };

export type ListModels = { 
/**
 * The provider.
 */
provider_name: string, };

export type ListedModel = { 
/**
 * The name the provider knows the model by, which an assistant's record
 * holds, for example `openai/gpt-4o-mini`.
 */
model_name: string, 
/**
 * The name to show. The same as `model_name` when the provider gives no
 * other.
 */
display_name: string, 
/**
 * The person who asked starred it.
 */
favourite: boolean, };

export type ModelsListed = { 
/**
 * The provider.
 */
provider_name: string, 
/**
 * The models, in the provider's order.
 */
models: Array<ListedModel>, };

export type ListVoices = Record<string, never>;

export type ListedVoice = { 
/**
 * The id of the voice, which an assistant's record holds.
 */
voice_id: string, 
/**
 * The name to show.
 */
name: string, 
/**
 * The speech provider the voice belongs to.
 */
provider_name: string, 
/**
 * The language it speaks, for example `en`.
 */
language: string, 
/**
 * The voice can be used now. A voice in the cloud is always installed.
 */
installed: boolean, 
/**
 * How many bytes the download is. Absent when the voice is installed.
 */
download_bytes?: number, 
/**
 * The person who asked starred it.
 */
favourite: boolean, };

export type CloudVoiceState = "not_set_up" | "loading" | "ready" | "key_refused" | "unreachable";

export type CloudVoiceProvider = { 
/**
 * The provider's name, as in [`ListedVoice::provider_name`].
 */
provider_name: string, 
/**
 * The name its key has in the vault.
 */
key_secret_name: string, 
/**
 * Whether its voices can be used.
 */
state: CloudVoiceState, };

export type CloudTranscriptionProvider = { 
/**
 * The provider's name, as in the setting `speech_to_text_provider`.
 */
provider_name: string, 
/**
 * The name its key has in the vault.
 */
key_secret_name: string, 
/**
 * The vault holds a key for it.
 */
has_key: boolean, };

export type ParakeetState = { "type": "ready" } | { "type": "not_ready" } | { "type": "failed", 
/**
 * Why, written for the admin.
 */
reason: string, };

export type VoicesListed = { 
/**
 * The voices. Empty while the server has none.
 */
voices: Array<ListedVoice>, 
/**
 * The cloud voice companies the server knows.
 */
cloud_providers: Array<CloudVoiceProvider>, 
/**
 * The companies that can write down speech.
 */
transcription_providers: Array<CloudTranscriptionProvider>, 
/**
 * How Parakeet on this server is doing, while it is the saved choice for speech to text.
 */
parakeet?: ParakeetState, };

export type Favourite = { "type": "voice", 
/**
 * The id of the voice.
 */
voice_id: string, } | { "type": "model", 
/**
 * The provider.
 */
provider_name: string, 
/**
 * The name the provider knows the model by.
 */
model_name: string, };

export type ListFavourites = Record<string, never>;

export type AddFavourite = { 
/**
 * The voice or the model.
 */
favourite: Favourite, };

export type RemoveFavourite = { 
/**
 * The voice or the model.
 */
favourite: Favourite, };

export type FavouritesListed = { 
/**
 * The voices first, then the models; each in the order they were starred.
 */
favourites: Array<Favourite>, };

export type TestVoice = { 
/**
 * The voice.
 */
voice_id: string, 
/**
 * The language of the sentence, for example `en`.
 */
language: string, 
/**
 * The sentence. A fixed sentence when absent.
 */
sentence?: string, 
/**
 * How a voice of ElevenLabs is to speak it. Absent: as it does by itself.
 */
elevenlabs_voice?: ElevenLabsVoice, };

export type VoiceTested = { 
/**
 * The sound, in order.
 */
frames: Array<AudioFrame>, };

export type TestTranscription = { 
/**
 * The language of the sound, for example `en`.
 */
language: string, 
/**
 * What was said, in microphone frames, in order.
 */
frames: Array<AudioFrame>, };

export type TranscriptionTested = { 
/**
 * The words. Empty when no speech was heard.
 */
transcript: string, };

export type TestWakeWord = { 
/**
 * The language of the sound, for example `en`.
 */
language: string, 
/**
 * What was said, in microphone frames, in order.
 */
frames: Array<AudioFrame>, 
/**
 * The lowest score that wakes, from 0 to 1, as on the page: it may not be saved yet.
 */
needed_score: number, };

export type ClosestWakePhrase = { 
/**
 * The phrase, as the household typed it.
 */
phrase: string, 
/**
 * How alike it was, from 0 to 1.
 */
score: number, 
/**
 * It would have woken the assistant.
 */
wakes: boolean, };

export type WakeWordTested = { 
/**
 * The words that were heard. Empty when no speech was heard.
 */
transcript: string, 
/**
 * The wake phrase of an assistant that came closest. Absent when nothing was heard, or
 * no assistant has a wake phrase.
 */
closest?: ClosestWakePhrase, };

export type TryWakePhrase = { 
/**
 * The phrase, as typed.
 */
phrase: string, 
/**
 * The language, for example `en`.
 */
language: string, };

export type WakePhraseTried = { 
/**
 * The spellings it was heard as that would not wake the assistant. Each can be added as
 * another spelling. Empty when the phrase was understood each time.
 */
suggested_spellings: Array<string>, };

export type SetupSpeech = { 
/**
 * The speech to text provider, for example `local`.
 */
speech_to_text_provider: string, 
/**
 * The text to speech provider, for example `local`.
 */
text_to_speech_provider: string, 
/**
 * The language, for example `en`.
 */
language: string, 
/**
 * The voice.
 */
voice: string, };

export type ListModules = Record<string, never>;

export type ModulesListed = { 
/**
 * The modules.
 */
modules: Array<ListedModule>, };

export type ListSecretNames = Record<string, never>;

export type SecretNames = { 
/**
 * The names, never the values.
 */
secret_names: Array<string>, };

export type SetSecret = { 
/**
 * The name of the secret.
 */
secret_name: string, 
/**
 * The value of the secret.
 */
secret_value: string, };

export type SecretSaved = Record<string, never>;

export type RemoveSecret = { 
/**
 * The name of the secret.
 */
secret_name: string, };

export type SecretRemoved = { 
/**
 * There was such a secret.
 */
was_stored: boolean, };

export type ReadSettings = { 
/**
 * Whose settings.
 */
owner: SettingOwner, 
/**
 * Only these keys. Every setting when absent.
 */
setting_keys?: Array<string>, };

export type SettingsValues = { 
/**
 * Whose settings.
 */
owner: SettingOwner, 
/**
 * The values.
 */
values: Array<SettingValue>, };

export type WriteSettings = { 
/**
 * Whose settings.
 */
owner: SettingOwner, 
/**
 * The values to write.
 */
values: Array<SettingValue>, };

export type SettingsWritten = { 
/**
 * The keys the sender may not write. The rest were written.
 */
denied: Array<string>, };

export type ListReports = Record<string, never>;

export type ReportsListed = { 
/**
 * The reports.
 */
reports: Array<ListedReport>, };

export type FindReportOfNotification = { 
/**
 * The notification.
 */
notification_id: NotificationId, };

export type ReportOfNotification = { 
/**
 * The report's key. None for a notification that is about no report, or is
 * gone.
 */
report_key?: string, };

export type PreviewReport = { 
/**
 * The key of the report.
 */
report_key: string, };

export type ReportPreviewed = { 
/**
 * The repository, as `owner/name`.
 */
repository: string, 
/**
 * The issue title.
 */
title: string, 
/**
 * The title as it was written, to edit it. `title` has invisible breaks
 * where GitHub would make a mention or a reference of it.
 */
written_title: string, 
/**
 * The issue text, in Markdown.
 */
body: string, 
/**
 * The revision of the report the preview was built from. Sending needs it.
 */
review_revision: bigint, 
/**
 * A bug report or a suggestion.
 */
report_kind: FeedbackKind, 
/**
 * The name shown in the issue.
 */
filed_by_name: string, 
/**
 * When it was filed.
 */
filed_at: Timestamp, 
/**
 * The device type shown in the issue. Absent when its fact is removed.
 */
device_type?: string, 
/**
 * The words as they stand in the issue: the person's own, or an admin's
 * edit of them.
 */
words: string, 
/**
 * Every fact and log line, the removed ones too.
 */
report_attachments: Array<ReportAttachment>, 
/**
 * Every picture, the removed ones too. `feedback.read_picture` gives the
 * picture itself.
 */
report_pictures: Array<ReportPicture>, 
/**
 * Where the report is in its life.
 */
report_status: FeedbackStatus, 
/**
 * The address of the issue, once it is sent.
 */
issue_url?: string, 
/**
 * Why the pictures of a sent report are not in its issue. Absent when they
 * are, and when there are none.
 */
pictures_problem?: string, 
/**
 * Whether the sender has stored a GitHub token. Without one they cannot send.
 */
has_github_token: boolean, 
/**
 * GitHub's page for a new issue with this report filled in, for an admin
 * without a token. A report too long for a link is cut.
 */
new_issue_link: string, 
/**
 * A send ended without saying whether the issue was made. It is not sent
 * again: the repository has to be looked at.
 */
is_send_uncertain: boolean, 
/**
 * What one undo of the logs puts back. Absent when no log line is removed.
 */
log_undo?: ReportLogUndo, };

export type SendReport = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * The revision from the preview.
 */
review_revision: bigint, 
/**
 * The repository from the preview.
 */
previewed_repository: string, };

export type ReportSent = { 
/**
 * The address of the issue.
 */
issue_url: string, 
/**
 * Why the pictures are not in the issue. Absent when they are, and when the
 * report has none.
 */
pictures_problem?: string, };

export type AddReportPictures = { 
/**
 * The key of the report.
 */
report_key: string, };

export type LeaveReportPicturesOut = { 
/**
 * The key of the report.
 */
report_key: string, };

export type SetGithubToken = { 
/**
 * The token.
 */
github_token: string, };

export type ReadGithubToken = Record<string, never>;

export type RemoveGithubToken = Record<string, never>;

export type GithubTokenState = { 
/**
 * What is known of the token.
 */
token_check: GithubTokenCheck, 
/**
 * The GitHub account it belongs to, when GitHub said so.
 */
github_login?: string, 
/**
 * The repository reports go to, as `owner/name`.
 */
repository: string, };

export type MarkReportReported = { 
/**
 * The key of the report.
 */
report_key: string, };

export type ReportPicture = { 
/**
 * The place of the picture in the report, from 0.
 */
picture_position: number, 
/**
 * Its width, in pixels.
 */
width: number, 
/**
 * Its height, in pixels.
 */
height: number, 
/**
 * Whether it is left out of the issue.
 */
is_removed: boolean, };

export type ReadReportPicture = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * The place of the picture in the report, from 0.
 */
picture_position: number, };

export type ReportPictureRead = { 
/**
 * The JPEG file, as base64.
 */
picture_base64: string, };

export type SetReportPictureRemoved = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * The revision that was looked at. Refused when the report changed since.
 */
review_revision: number, 
/**
 * The place of the picture in the report, from 0.
 */
picture_position: number, 
/**
 * Whether it is left out of the issue from now on.
 */
is_removed: boolean, };

export type EditReportText = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * The revision that was looked at. Refused when the report changed since.
 */
review_revision: number, 
/**
 * The title from now on. Not empty.
 */
title: string, 
/**
 * The words from now on. Not empty.
 */
words: string, };

export type RemoveReportAttachment = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * The revision that was looked at. Refused when the report changed since.
 */
review_revision: number, 
/**
 * The place of the attachment in the report, from 0.
 */
position: number, };

export type RestoreReportAttachment = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * The revision that was looked at. Refused when the report changed since.
 */
review_revision: number, 
/**
 * The place of the attachment in the report, from 0.
 */
position: number, };

export type RemoveReportLogs = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * The revision that was looked at. Refused when the report changed since.
 */
review_revision: number, };

export type RestoreReportLogs = { 
/**
 * The key of the report.
 */
report_key: string, 
/**
 * The revision that was looked at. Refused when the report changed since.
 */
review_revision: number, };

export type ReportEdited = Record<string, never>;

export type GetPerson = { 
/**
 * The person.
 */
person: PersonId, };

export type PersonFound = { 
/**
 * The person.
 */
person: PersonRecord, };

export type ListRemovedPeople = Record<string, never>;

export type RemovedPeopleListed = { 
/**
 * The removed people.
 */
people: Array<PersonRecord>, };

export type SetPersonRole = { 
/**
 * The person.
 */
person: PersonId, 
/**
 * The new role.
 */
role: Role, };

export type SetPersonName = { 
/**
 * The person.
 */
person: PersonId, 
/**
 * The name. Blank clears it.
 */
name: string, };

export type RemovePerson = { 
/**
 * The person.
 */
person: PersonId, };

export type RestorePerson = { 
/**
 * The person.
 */
person: PersonId, };

export type PersonChanged = { 
/**
 * The person as they are now.
 */
person: PersonRecord, };

export type ListDevices = Record<string, never>;

export type DevicesListed = { 
/**
 * The devices.
 */
devices: Array<ListedDevice>, };

export type GetDevice = { 
/**
 * The device.
 */
device: DeviceId, };

export type DeviceFound = { 
/**
 * The device.
 */
device: ListedDevice, 
/**
 * What the device can do.
 */
capabilities: Capabilities, 
/**
 * The assistants on the device.
 */
assistants: Array<AssistantId>, };

export type RenameDevice = { 
/**
 * The device.
 */
device: DeviceId, 
/**
 * The new name.
 */
name: string, };

export type SetDeviceRoom = { 
/**
 * The device.
 */
device: DeviceId, 
/**
 * The name of the room. Absent takes the device out of its room.
 */
room_name?: string, };

export type ListDeviceInvites = Record<string, never>;

export type DeviceInvitesListed = { 
/**
 * The invites.
 */
invites: Array<ListedInvite>, };

export type ListRooms = Record<string, never>;

export type RoomsListed = { 
/**
 * The rooms.
 */
rooms: Array<ListedRoom>, };

export type RenameRoom = { 
/**
 * The room.
 */
room: RoomId, 
/**
 * The new name.
 */
room_name: string, };

export type RemoveRoom = { 
/**
 * The room.
 */
room: RoomId, };

export type IssueSignInCode = { 
/**
 * The email address of the person.
 */
email: string, };

export type IssueSignInCodeForDevice = Record<string, never>;

export type SignInCodeIssued = { 
/**
 * The code.
 */
code: string, 
/**
 * Until when the code works.
 */
valid_until: Timestamp, };

export type CreateAdminLink = Record<string, never>;

export type AdminLinkCreated = { 
/**
 * The address of the admin panel with the link's token.
 */
url: string, 
/**
 * Until when the link works. It works once.
 */
valid_until: Timestamp, };

export type ReadAdminLink = { 
/**
 * The token from the link.
 */
link_token: string, };

export type AdminLinkRead = { 
/**
 * The link is for the person who is signed in here.
 */
is_for_signed_in_person: boolean, 
/**
 * The name of the person the link is for.
 */
link_person_name: string, 
/**
 * The name of the person who is signed in here.
 */
signed_in_person_name: string, };

export type ListCreated = { 
/**
 * The new list.
 */
list_id: ListId, 
/**
 * Its name.
 */
list_name: string, 
/**
 * `checklist` or `note`.
 */
list_kind: string, };

export type ListItemAdded = { 
/**
 * The list the item is added to.
 */
list_id: ListId, 
/**
 * The new item's id.
 */
item_id: string, 
/**
 * The text.
 */
item_text: string, };

export type ListItemChanged = { 
/**
 * The list of the item.
 */
list_id: ListId, 
/**
 * The item.
 */
item_id: string, 
/**
 * The new text, when it changes.
 */
item_text?: string, 
/**
 * The new tick, when it changes.
 */
ticked?: boolean, 
/**
 * For an edit of an item the device added itself and has not yet seen from the
 * server: the change id of that add. The server accepts such an edit (based on
 * `Version(0)`) only when this add is the one it accepted.
 */
added_by_change?: ChangeId, 
/**
 * The log the version this edit is based on comes from: where the device's copy of
 * the item was settled. Versions are numbered per log, so a version is only known
 * together with its log. Set when the list has moved since.
 */
based_on_log?: LogId, };

export type ListKindChanged = { 
/**
 * The list.
 */
list_id: ListId, 
/**
 * `checklist` or `note`.
 */
list_kind: string, 
/**
 * For an edit of a list the device made itself and has not yet seen from the
 * server: the change id of its last change to the list. The server accepts such
 * an edit (based on `Version(0)`) only when that change is the latest on the list.
 */
based_on_change?: ChangeId, 
/**
 * The log the based-on version comes from, as for `list.item_changed`.
 */
based_on_log?: LogId, };

export type ListRenamed = { 
/**
 * The list.
 */
list_id: ListId, 
/**
 * Its new name.
 */
list_name: string, 
/**
 * As for `list.kind_changed`.
 */
based_on_change?: ChangeId, 
/**
 * The log the based-on version comes from, as for `list.item_changed`.
 */
based_on_log?: LogId, };

export type ListDeleted = { 
/**
 * The list that is deleted.
 */
list_id: ListId, 
/**
 * As for `list.kind_changed`.
 */
based_on_change?: ChangeId, 
/**
 * The log the based-on version comes from, as for `list.item_changed`.
 */
based_on_log?: LogId, };

export type ListItemRemoved = { 
/**
 * The list of the item.
 */
list_id: ListId, 
/**
 * The item that is removed.
 */
item_id: string, 
/**
 * For a remove of an item the device added itself and has not yet seen from the
 * server: the change id of its last change to the item. The server accepts it
 * (based on `Version(0)`) only when that change is the latest on the item.
 */
based_on_change?: ChangeId, 
/**
 * The log the based-on version comes from, as for `list.item_changed`.
 */
based_on_log?: LogId, };

export type ListMovedOut = { 
/**
 * The list that moves. It keeps its id.
 */
list_id: ListId, 
/**
 * The log it goes to: the household's, or the log of the person who makes it private.
 */
to_log: LogId, };

export type MovedListItem = { 
/**
 * The item's id.
 */
item_id: string, 
/**
 * The text.
 */
item_text: string, 
/**
 * The item is ticked.
 */
ticked: boolean, 
/**
 * Who added it, when known.
 */
added_by?: PersonId, 
/**
 * When it was added.
 */
added_at: Timestamp, };

export type ListMovedIn = { 
/**
 * The list. The id it had before.
 */
list_id: ListId, 
/**
 * Its name.
 */
list_name: string, 
/**
 * `checklist` or `note`.
 */
list_kind: string, 
/**
 * Who made the list, when known.
 */
created_by?: PersonId, 
/**
 * When the list was made.
 */
created_at: Timestamp, 
/**
 * Its items, in order.
 */
items: Array<MovedListItem>, };

export type HouseholdListsRead = Record<string, never>;

export type HouseholdListLine = { 
/**
 * The line's id.
 */
item_id: string, 
/**
 * The text.
 */
item_text: string, 
/**
 * The line is ticked. Kept while the list is a note.
 */
ticked: boolean, 
/**
 * Who added it, when known.
 */
added_by?: PersonId, 
/**
 * When it was added.
 */
added_at: Timestamp, };

export type ListSharedWith = { 
/**
 * The person.
 */
person_id: PersonId, 
/**
 * They may also change the lines, and not only look.
 */
may_change: boolean, };

export type EndedListShare = { 
/**
 * The list.
 */
list_id: ListId, 
/**
 * The person whose list it is.
 */
owner: PersonId, 
/**
 * What the list was called.
 */
list_name: string, };

export type HouseholdList = { 
/**
 * The list's id.
 */
list_id: ListId, 
/**
 * Its name.
 */
list_name: string, 
/**
 * `checklist` or `note`.
 */
list_kind: string, 
/**
 * The person the list is private to. Absent for a household list.
 */
owner?: PersonId, 
/**
 * The person signed in may make this list private: it is a household list they
 * made, and not the household's first "Shopping" list.
 */
may_make_private: boolean, 
/**
 * Another person owns the list and shares it with the person signed in.
 */
shared_by_owner: boolean, 
/**
 * The person signed in may change the lines. False for a list that is shared with
 * them to look at.
 */
may_change: boolean, 
/**
 * The people a private list is shared with.
 */
shared_with: Array<ListSharedWith>, 
/**
 * The lines, in the order they were added.
 */
lines: Array<HouseholdListLine>, };

export type HouseholdListCount = { 
/**
 * The list's id.
 */
list_id: ListId, 
/**
 * Its name.
 */
list_name: string, 
/**
 * How many entries it has, ticked ones too.
 */
entry_count: number, };

export type PersonListCount = { 
/**
 * The person the lists belong to.
 */
person: PersonId, 
/**
 * How many lists they have.
 */
list_count: number, 
/**
 * How many entries those lists have together.
 */
entry_count: number, };

export type HouseholdLists = { 
/**
 * The household's own lists.
 */
lists: Array<HouseholdListCount>, 
/**
 * The private lists of each person who has any.
 */
person_counts: Array<PersonListCount>, };

export type HouseholdListNamesRead = Record<string, never>;

export type HouseholdListName = { 
/**
 * The list's id.
 */
list_id: ListId, 
/**
 * Its name.
 */
list_name: string, };

export type HouseholdListNames = { 
/**
 * The lists.
 */
lists: Array<HouseholdListName>, };

export type ListsSendTargetsRead = { 
/**
 * The list.
 */
list_id: ListId, };

export type ListsSendTargets = { 
/**
 * The devices.
 */
devices: Array<ClipboardSendTarget>, };

export type ListsSend = { 
/**
 * The list.
 */
list_id: ListId, 
/**
 * The device it is sent to.
 */
device_id: DeviceId, };

export type ListsShare = { 
/**
 * The list.
 */
list_id: ListId, 
/**
 * The person it is shared with.
 */
person_id: PersonId, 
/**
 * They may also change the items, and not only look.
 */
may_change: boolean, };

export type ListsEndShare = { 
/**
 * The list.
 */
list_id: ListId, 
/**
 * The person it is no longer shared with.
 */
person_id: PersonId, };

export type ClipboardItemId = string;

export type ClipboardCopied = { 
/**
 * The new item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * `text`, `html`, `image` or `file`.
 */
content_kind: string, 
/**
 * The text. For html, the text of the page without its tags. For an image or
 * file, its name or "Image".
 */
plain_text: string, 
/**
 * The bytes' description. Only for `image` and `file`.
 */
content?: ClipboardContent, 
/**
 * The html, cleaned of scripts and remote resources. Only for `html`.
 */
cleaned_html?: string, 
/**
 * The name of the app the text was copied from, when known.
 */
source_app_name?: string, 
/**
 * The device it was copied on.
 */
source_device_id: DeviceId, 
/**
 * When it was copied.
 */
copied_at: Timestamp, 
/**
 * The text came from a password manager.
 */
from_password_manager: boolean, };

export type ClipboardPinned = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * The item is pinned. False unpins it.
 */
pinned: boolean, };

export type ClipboardDeleted = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, };

export type ClipboardSent = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * The device it is sent to.
 */
to_device_id: DeviceId, 
/**
 * The device that sent it. The server fills it from the sending connection, so
 * the sender leaves it out.
 */
sending_device_id?: DeviceId, 
/**
 * When it was sent.
 */
sent_at: Timestamp, };

export type ClipboardItemSummary = { 
/**
 * The item's id.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * `text`, `html`, `image` or `file`.
 */
content_kind: string, 
/**
 * The text.
 */
plain_text: string, 
/**
 * The bytes' description. Only for `image` and `file`.
 */
content?: ClipboardContent, 
/**
 * The bytes are on this device. Only a device read sets it.
 */
content_on_device: boolean, 
/**
 * When the item reached this device, when it came from another device.
 */
arrived_at?: Timestamp, 
/**
 * The cleaned html. Only for `html`.
 */
cleaned_html?: string, 
/**
 * The name of the app it was copied from, when known.
 */
source_app_name?: string, 
/**
 * The device it was copied on.
 */
source_device_id: DeviceId, 
/**
 * When it was copied.
 */
copied_at: Timestamp, 
/**
 * The item is pinned.
 */
pinned: boolean, 
/**
 * The text came from a password manager.
 */
from_password_manager: boolean, 
/**
 * The item is kept on this device only and is not synced. Only a device read sets it.
 */
local_only: boolean, };

export type ClipboardSearch = { 
/**
 * The words to find. Empty lists the newest items.
 */
query: string, 
/**
 * The most items to return.
 */
limit: number, };

export type ClipboardSearchResult = { 
/**
 * The items.
 */
clipboard_items: Array<ClipboardItemSummary>, };

export type ClipboardHistoryLimit = "forever" | "one_month" | "one_year";

export type ClipboardRetentionRead = Record<string, never>;

export type ClipboardRetentionWrite = { 
/**
 * How long history is kept.
 */
history_limit: ClipboardHistoryLimit, };

export type ClipboardRetention = { 
/**
 * How long history is kept.
 */
history_limit: ClipboardHistoryLimit, 
/**
 * How many items are kept, for every person.
 */
kept_item_count: number, 
/**
 * The bytes of text kept, for every person.
 */
kept_text_bytes: number, };

export type ClipboardDeviceHistoryRead = { 
/**
 * The words to find. Absent lists the newest items.
 */
query?: string, 
/**
 * The most items to return.
 */
limit: number, };

export type ClipboardDeviceHistory = { 
/**
 * The items.
 */
clipboard_items: Array<ClipboardItemSummary>, };

export type ClipboardDevicePaste = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * Put only the text on the clipboard, without the html. Copy as plain text.
 */
plain_text_only: boolean, };

export type ClipboardDevicePasted = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, };

export type ClipboardDeviceWriteSecret = { 
/**
 * The text.
 */
plain_text: string, };

export type ClipboardDeviceSecretWritten = Record<string, never>;

export type ClipboardContent = { 
/**
 * The media type of the bytes, such as `image/png`.
 */
media_type: string, 
/**
 * The file's name. Absent for an image.
 */
file_name?: string, 
/**
 * The size of the bytes.
 */
size_bytes: number, 
/**
 * The SHA-256 of the bytes, in lower-case hex.
 */
content_sha256: string, };

export type ClipboardHistoryLimitChanged = { 
/**
 * The new limit.
 */
history_limit: ClipboardHistoryLimit, };

export type ClipboardSendTarget = { 
/**
 * The device.
 */
device_id: DeviceId, 
/**
 * Its name.
 */
device_name: string, };

export type ClipboardDevicePin = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * Pin it. False unpins it.
 */
pinned: boolean, };

export type ClipboardDeviceDelete = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, };

export type ClipboardDeviceSend = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * The device it goes to.
 */
to_device_id: DeviceId, };

export type ClipboardDeviceOpen = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, };

export type ClipboardDeviceActionDone = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * The action: `pin`, `delete`, `send` or `open`.
 */
action_name: string, };

export type ClipboardDeviceSave = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, };

export type ClipboardDeviceSaved = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * Where the file was written.
 */
saved_path: string, };

export type ClipboardDevicePreviewRead = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, };

export type ClipboardDevicePreview = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * The image as a data URL. Absent when the item is not an image or cannot be read.
 */
image_data_url?: string, };

export type ClipboardDeviceArrived = { 
/**
 * The item.
 */
clipboard_item_id: ClipboardItemId, 
/**
 * The device that sent it.
 */
from_device_id: DeviceId, };

export type ClipboardSendTargetsRead = Record<string, never>;

export type ClipboardSendTargets = { 
/**
 * The asking person's other active devices.
 */
send_targets: Array<ClipboardSendTarget>, };

export type TimerKind = "timer" | "alarm" | "reminder";

export type TimerState = "running" | "paused" | "ringing" | "done";

export type Weekday = "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday";

export type TimerSet = { 
/**
 * The new timer.
 */
timer_id: TimerId, 
/**
 * What kind it is.
 */
kind: TimerKind, 
/**
 * What it is called. May be empty.
 */
label: string, 
/**
 * The person who set it, when known.
 */
set_by?: PersonId, 
/**
 * The device it was set on.
 */
set_on: DeviceId, 
/**
 * The device it rings on. Absent for a reminder.
 */
ring_on?: DeviceId, 
/**
 * How long a timer counts down, in milliseconds.
 */
duration_ms?: number, 
/**
 * The local time of an alarm or reminder, in minutes since midnight.
 */
minute_of_day?: number, 
/**
 * The day an alarm or reminder that rings once is due. For one that
 * repeats, the first day it may ring, when a person chose one.
 */
due_date?: CalendarDate, 
/**
 * The weekdays it repeats on. Empty: it does not repeat.
 */
repeat_days: Array<Weekday>, 
/**
 * When a device started the countdown. Set for a duration timer a device made.
 */
started_at?: Timestamp, 
/**
 * When it rings next. Absent when it will not ring again.
 */
next_due_at?: Timestamp, };

export type TimerCancelled = { 
/**
 * The timer that is cancelled.
 */
timer_id: TimerId, };

export type TimerRang = { 
/**
 * The timer that rang.
 */
timer_id: TimerId, 
/**
 * The occurrence that rang: the time it was due.
 */
due_at: Timestamp, 
/**
 * The notification the ring made.
 */
notification_id: NotificationId, 
/**
 * When it rang.
 */
rang_at: Timestamp, 
/**
 * The timer's next occurrence after this one, as the server reckons it with
 * the household's calendar. Absent when it will not ring again.
 */
next_due_at?: Timestamp, 
/**
 * The web app that should have rung it from its own copy, but was not
 * connected or stayed silent, at the first ring or after a snooze. A snooze
 * it keeps of this occurrence, which has ended by `rang_at`, does not ring
 * there any more. Absent when the timer does not ring on a web app that
 * holds its own copy.
 */
in_place_of?: DeviceId, };

export type TimerStopped = { 
/**
 * The timer that is stopped.
 */
timer_id: TimerId, 
/**
 * The occurrence that is stopped: the time it was due.
 */
due_at: Timestamp, 
/**
 * The timer's next occurrence after this one, as the server reckons it with
 * the household's calendar. Absent when it will not ring again.
 */
next_due_at?: Timestamp, 
/**
 * True when a person stopped the occurrence, from any device or client.
 * False for the server's own stop that follows a device's ring report. A
 * device that holds its own copy ends its ring and snooze of the
 * occurrence only on a person's stop.
 */
stopped_by_person: boolean, 
/**
 * When the person pressed Stop. The stop may arrive much later, and leaves
 * a snooze that was made after this moment. Absent on the server's own stop.
 */
stopped_at?: Timestamp, };

export type TimerRangOnDevice = { 
/**
 * The timer that rang.
 */
timer_id: TimerId, 
/**
 * The occurrence that rang: the time it was due.
 */
due_at: Timestamp, 
/**
 * The device that rang it.
 */
device: DeviceId, 
/**
 * When it rang.
 */
rang_at: Timestamp, };

export type TimerSnoozedOnDevice = { 
/**
 * The timer that was snoozed.
 */
timer_id: TimerId, 
/**
 * The occurrence that was snoozed: the time it was due.
 */
due_at: Timestamp, 
/**
 * The device that snoozed it.
 */
device: DeviceId, 
/**
 * When it rings again.
 */
snoozed_until: Timestamp, };

export type TimerRangAfterSnooze = { 
/**
 * The timer that rang again.
 */
timer_id: TimerId, 
/**
 * The occurrence that rang again: the time it was due.
 */
due_at: Timestamp, 
/**
 * The device that rang it.
 */
device: DeviceId, 
/**
 * When it rang again.
 */
rang_at: Timestamp, };

export type TimerRingPlace = { "kind": "set_on_device" } | { "kind": "device", 
/**
 * The device it rings on.
 */
device_id: DeviceId, };

export type TimerMadeOn = { 
/**
 * The device that made the change.
 */
device: DeviceId, 
/**
 * When it made the change, on its own clock.
 */
at: Timestamp, };

export type TimerChanged = { 
/**
 * The timer that is edited.
 */
timer_id: TimerId, 
/**
 * The new label.
 */
label?: string, 
/**
 * The new length of a timer, in milliseconds.
 */
duration_ms?: number, 
/**
 * The new local time of an alarm or reminder, in minutes since midnight.
 */
minute_of_day?: number, 
/**
 * The day of an alarm or reminder after the edit, whether or not the edit
 * changed it. Absent when it has none.
 */
due_date?: CalendarDate, 
/**
 * The new weekdays it repeats on. Empty: it does not repeat.
 */
repeat_days?: Array<Weekday>, 
/**
 * Where it rings now.
 */
ring_on?: TimerRingPlace, 
/**
 * When it rings next after the edit. Absent when it will not ring.
 */
next_due_at?: Timestamp, 
/**
 * The time left of a paused timer after the edit.
 */
remaining_ms?: number, 
/**
 * Whether an alarm is switched on. An alarm that is off rings nowhere.
 */
switched_on?: boolean, 
/**
 * The device that made the change, and when, on its own clock.
 */
made_on?: TimerMadeOn, };

export type TimerPaused = { 
/**
 * The timer that is paused.
 */
timer_id: TimerId, 
/**
 * The time left when it was paused, in milliseconds.
 */
remaining_ms: number, 
/**
 * The device that made the change, and when, on its own clock.
 */
made_on?: TimerMadeOn, };

export type TimerResumed = { 
/**
 * The timer that is resumed.
 */
timer_id: TimerId, 
/**
 * When it rings now.
 */
next_due_at: Timestamp, 
/**
 * The device that made the change, and when, on its own clock.
 */
made_on?: TimerMadeOn, };

export type TimerExtended = { 
/**
 * The timer that got more time.
 */
timer_id: TimerId, 
/**
 * The time added, in milliseconds.
 */
added_ms: number, 
/**
 * When it rings now. Set when the timer is running.
 */
next_due_at?: Timestamp, 
/**
 * The time left. Set when the timer is paused.
 */
remaining_ms?: number, 
/**
 * The device that made the change, and when, on its own clock.
 */
made_on?: TimerMadeOn, };

export type TimerRestarted = { 
/**
 * The timer that is restarted.
 */
timer_id: TimerId, 
/**
 * When it rings now: its full length from the restart.
 */
next_due_at: Timestamp, 
/**
 * The device that made the change, and when, on its own clock.
 */
made_on?: TimerMadeOn, };

export type HouseholdTimersRead = Record<string, never>;

export type HouseholdTimer = { 
/**
 * What was set.
 */
timer: TimerSet, 
/**
 * Where it is in its life.
 */
state: TimerState, 
/**
 * The time left of a paused timer, in milliseconds.
 */
remaining_ms?: number, 
/**
 * The occurrence that rings on this device now, by the time it was due.
 * Only the device's own copy fills it: Stop and Snooze name it.
 */
rang_due_at?: Timestamp, 
/**
 * When a snoozed occurrence rings again. Only the device's own copy
 * fills it.
 */
snoozed_until?: Timestamp, 
/**
 * Whether an alarm is switched on. False: it rings nowhere and shows as
 * "Off". Every other timer is on.
 */
switched_on: boolean, };

export type HouseholdTimerName = { 
/**
 * Its id.
 */
timer_id: TimerId, 
/**
 * What kind it is.
 */
kind: TimerKind, 
/**
 * What it is called. May be empty.
 */
label: string, 
/**
 * The person who set it, when known. Never present for a reminder.
 */
set_by?: PersonId, 
/**
 * False for an alarm that is off: switched off, or it rang once.
 */
switched_on: boolean, };

export type PersonReminderCount = { 
/**
 * The person who set them.
 */
person: PersonId, 
/**
 * How many are still to come, or wait for an answer.
 */
reminder_count: number, };

export type HouseholdTimers = { 
/**
 * Every timer and alarm, and the reminders set when nobody was
 * recognised. A finished timer or reminder is left out.
 */
timers: Array<HouseholdTimerName>, 
/**
 * The reminders of each person who has any.
 */
reminder_counts: Array<PersonReminderCount>, };

export type TimerPause = { 
/**
 * The timer to pause.
 */
timer_id: TimerId, };

export type TimerResume = { 
/**
 * The timer to resume.
 */
timer_id: TimerId, };

export type TimerExtend = { 
/**
 * The timer that gets more time.
 */
timer_id: TimerId, 
/**
 * The time to add, in milliseconds.
 */
added_ms: number, };

export type TimerCancel = { 
/**
 * The timer to cancel.
 */
timer_id: TimerId, };

export type TimerRestart = { 
/**
 * The timer to restart.
 */
timer_id: TimerId, };

export type SignInLink = { 
/**
 * The token from the link.
 */
link_token: string, };

export type EmailNotificationLevel = "least" | "title" | "summary";

export type ImapSecurity = "tls";

export type SmtpSecurity = "tls" | "starttls";

export type MailboxOwner = { "type": "person", 
/**
 * The person.
 */
person_id: PersonId, } | { "type": "household" };

export type MailboxSettings = { 
/**
 * The mailbox's opaque id, made by the server.
 */
mailbox_id: string, 
/**
 * Whose the mailbox is.
 */
owner: MailboxOwner, 
/**
 * The mailbox's email address.
 */
email_address: string, 
/**
 * The server that is read.
 */
imap_host: string, 
/**
 * The port of the server that is read.
 */
imap_port: number, 
/**
 * How the server that is read is reached.
 */
imap_security: ImapSecurity, 
/**
 * The server that sends replies.
 */
smtp_host: string, 
/**
 * The port of the server that sends replies.
 */
smtp_port: number, 
/**
 * How the server that sends replies is reached.
 */
smtp_security: SmtpSecurity, 
/**
 * The name to sign in with.
 */
login_name: string, 
/**
 * How much of a new email its notification shows.
 */
notification_level: EmailNotificationLevel, 
/**
 * How many days an email is kept.
 */
kept_for_days: number, 
/**
 * Whether an app password is stored for the mailbox.
 */
has_app_password: boolean, };

export type EmailMailboxesList = Record<string, never>;

export type EmailMailboxes = { 
/**
 * The mailboxes.
 */
mailboxes: Array<MailboxSettings>, };

export type EmailMailboxSet = { 
/**
 * The mailbox to change. None: a new mailbox.
 */
mailbox_id: string | null, 
/**
 * Whose the mailbox is.
 */
owner: MailboxOwner, 
/**
 * The mailbox's email address.
 */
email_address: string, 
/**
 * The server that is read.
 */
imap_host: string, 
/**
 * The port of the server that is read.
 */
imap_port: number, 
/**
 * How the server that is read is reached.
 */
imap_security: ImapSecurity, 
/**
 * The server that sends replies.
 */
smtp_host: string, 
/**
 * The port of the server that sends replies.
 */
smtp_port: number, 
/**
 * How the server that sends replies is reached.
 */
smtp_security: SmtpSecurity, 
/**
 * The name to sign in with.
 */
login_name: string, 
/**
 * How much of a new email its notification shows.
 */
notification_level: EmailNotificationLevel, 
/**
 * How many days an email is kept. None: keep the current number, or 7 for
 * a new mailbox.
 */
kept_for_days: number | null, 
/**
 * The app password. None: keep the stored one. Needed for a new mailbox.
 */
app_password: string | null, };

export type EmailSignInTry = { 
/**
 * The server that is read.
 */
imap_host: string, 
/**
 * The port of the server that is read.
 */
imap_port: number, 
/**
 * How the server that is read is reached.
 */
imap_security: ImapSecurity, 
/**
 * The server that sends replies.
 */
smtp_host: string, 
/**
 * The port of the server that sends replies.
 */
smtp_port: number, 
/**
 * How the server that sends replies is reached.
 */
smtp_security: SmtpSecurity, 
/**
 * The name to sign in with.
 */
login_name: string, 
/**
 * The app password.
 */
app_password: string, };

export type EmailSignInOutcome = "works" | "refused" | "unreachable";

export type EmailSignInTried = { 
/**
 * How it went.
 */
outcome: EmailSignInOutcome, };

export type EmailMailboxRemove = { 
/**
 * The mailbox to remove.
 */
mailbox_id: string, };

export type EmailReference = { "kind": "notification", 
/**
 * The notification of the new email.
 */
notification_id: NotificationId, } | { "kind": "email", 
/**
 * The email's opaque id.
 */
email_id: string, };

export type EmailLoginCodeGet = { 
/**
 * The email.
 */
email: EmailReference, };

export type EmailLoginCode = { 
/**
 * The email that was asked for.
 */
email: EmailReference, 
/**
 * The login code in the email.
 */
login_code: string | null, };

export type EmailDetails = { 
/**
 * The email's opaque id. A reply names it.
 */
email_id: string, 
/**
 * The sender's name, or their address when they gave none.
 */
from_display: string, 
/**
 * Who sent it.
 */
from_address: string, 
/**
 * Where a reply goes: its Reply-To, else its From.
 */
reply_address: string, 
/**
 * The subject a reply gets.
 */
reply_subject: string, 
/**
 * The address of the mailbox it came to: a reply is sent from it.
 */
mailbox_address: string, 
/**
 * The addresses it was sent to, joined with commas.
 */
to_addresses: string, 
/**
 * The subject.
 */
subject: string, 
/**
 * When it was sent, in milliseconds since 1970. None when it has no date.
 */
sent_at: bigint | null, 
/**
 * The plain text.
 */
text: string, 
/**
 * How many attachments it has. They are not kept.
 */
attachment_count: number, 
/**
 * Its Message-ID header, without angle brackets. None when it has none.
 */
message_id_header: string | null, 
/**
 * Whether a login code was found in it. The code is asked with
 * `email.login_code.get`.
 */
has_login_code: boolean, };

export type EmailGet = { 
/**
 * The email.
 */
email: EmailReference, };

export type EmailEmail = { 
/**
 * The email that was asked for.
 */
email_reference: EmailReference, 
/**
 * The email.
 */
email: EmailDetails | null, };

export type EmailReplySend = { 
/**
 * The notification of the email.
 */
notification_id: NotificationId, 
/**
 * The page's own key for this press of Send. The result carries it back, also over
 * a later connection, so it is never taken for that of another text.
 */
attempt_key: string, 
/**
 * The address that was shown. The reply goes nowhere else.
 */
reply_address: string, 
/**
 * The person's words.
 */
reply_text: string, };

export type EmailReplyOutcome = "sent" | "no_connection" | "gone" | "other_address" | "already_replied" | "on_its_way" | "misleading_address" | "empty" | "mail_server_failed" | "sign_in_refused" | "unknown";

export type EmailReplyResult = { 
/**
 * The notification that was replied to.
 */
notification_id: NotificationId, 
/**
 * The key of the press of Send it is about.
 */
attempt_key: string, 
/**
 * What came of it.
 */
outcome: EmailReplyOutcome, };

export type EmailSummarise = { 
/**
 * The assistant that is asked.
 */
assistant: AssistantId, 
/**
 * The email.
 */
email: EmailReference, };

export type EmailWordsPurpose = "reply" | "question";

export type AboutEmail = { 
/**
 * The email.
 */
email: EmailReference, 
/**
 * The button that was pressed.
 */
purpose: EmailWordsPurpose, };

export type EmailTurnBusy = { 
/**
 * The email that was named.
 */
email_reference: EmailReference, };

export type EmailSummaryStarted = { 
/**
 * The email that was named.
 */
email_reference: EmailReference, };

export type BackgroundModel = { 
/**
 * The AI provider, as an assistant names it: `openrouter` or `ollama`.
 */
provider_name: string, 
/**
 * The model of that provider.
 */
model_name: string, };

export type BackgroundModelGet = Record<string, never>;

export type BackgroundModelSet = { 
/**
 * The model to use.
 */
model: BackgroundModel, };

export type BackgroundModelClear = Record<string, never>;

export type BackgroundModelState = { 
/**
 * The model. None: none is set, and no email text goes to an AI.
 */
model: BackgroundModel | null, };

export type WeatherService = "openweather" | "met_norway";

export type TownSummary = { 
/**
 * The town's number in GeoNames.
 */
town_id: number, 
/**
 * The town's name.
 */
town_name: string, 
/**
 * The country, as two letters.
 */
country_code: string, 
/**
 * The region in letters, such as a state. None where a region has only a number.
 */
region_code: string | null, };

export type LiveInformationSettingsRead = Record<string, never>;

export type LiveInformationSettingsWrite = { 
/**
 * The address of the household's SearXNG. None: no web search.
 */
searxng_base_url: string | null, 
/**
 * The most searches in one day, for everyone together. None: no limit.
 */
searches_per_day_limit: number | null, 
/**
 * Where the weather comes from. None: no weather.
 */
weather_service: WeatherService | null, 
/**
 * A new key for OpenWeather. Absent: the stored one stays. Empty: it is removed.
 */
openweather_key?: string, 
/**
 * The name and contact MET Norway gets with every request, as it is typed.
 */
met_norway_contact: string | null, 
/**
 * The town the weather is for when nobody names one.
 */
household_town_id: number | null, };

export type LiveInformationSettings = { 
/**
 * The address of the household's SearXNG. None: no web search.
 */
searxng_base_url: string | null, 
/**
 * The most searches in one day, for everyone together. None: no limit.
 */
searches_per_day_limit: number | null, 
/**
 * How many searches were made today.
 */
searches_today_count: number, 
/**
 * Where the weather comes from. None: no weather.
 */
weather_service: WeatherService | null, 
/**
 * Whether a key for OpenWeather is stored. The key itself is never sent.
 */
has_openweather_key: boolean, 
/**
 * The name and contact MET Norway gets with every request.
 */
met_norway_contact: string | null, 
/**
 * The town the weather is for when nobody names one.
 */
household_town: TownSummary | null, };

export type LiveInformationKind = "web_search" | "weather";

export type LiveInformationTest = { 
/**
 * What to try.
 */
tested_kind: LiveInformationKind, };

export type LiveInformationTested = { 
/**
 * What was tried.
 */
tested_kind: LiveInformationKind, 
/**
 * Whether it works.
 */
works: boolean, 
/**
 * What came back, or what failed, in one sentence.
 */
detail: string, };

export type TownsFind = { 
/**
 * The start of the name. The letters of a country or a region can follow after a
 * comma, such as `Springfield, AU`.
 */
name_start: string, };

export type TownsFound = { 
/**
 * The towns, 8 at most.
 */
towns: Array<TownSummary>, };

export type UsageService = "claude_code" | "codex" | "openrouter" | "elevenlabs" | "cartesia" | "deepgram";

export type UsageUnit = "characters" | "credits" | "dollars";

export type UsageAmount = { "type": "percent", 
/**
 * How much is used, from 0 to 100.
 */
used_percent: number, } | { "type": "out_of", 
/**
 * How much is used. It can be more than the limit.
 */
used_amount: number, 
/**
 * The limit itself.
 */
limit_amount: number, 
/**
 * What both count.
 */
unit: UsageUnit, } | { "type": "left", 
/**
 * How much is left. It can be below zero.
 */
left_amount: number, 
/**
 * What it counts.
 */
unit: UsageUnit, };

export type UsageLimit = { 
/**
 * Tells it from the service's other limits, and stays the same.
 */
limit_key: string, 
/**
 * Its name for people, such as "5 hours".
 */
limit_name: string, 
/**
 * How far it is.
 */
amount: UsageAmount, 
/**
 * When it starts again. None: the service does not tell, or it never does.
 */
starts_again_at: Timestamp | null, };

export type ServiceUsage = { 
/**
 * The service.
 */
service_name: UsageService, 
/**
 * Its limits, as it told them last.
 */
limits: Array<UsageLimit>, 
/**
 * When it told them. None: it has not told any.
 */
told_at: Timestamp | null, 
/**
 * Why it does not tell, or why the last try failed, in one sentence.
 */
problem: string | null, };

export type UsageLimitsRead = Record<string, never>;

export type UsageBalanceWarning = { 
/**
 * The service.
 */
service_name: UsageService, 
/**
 * The amount, in what the service counts.
 */
warn_below_amount: number, };

export type UsageLimitsSettingsWrite = { 
/**
 * From which percentage the admins are warned, 1 to 99. None: only when a limit
 * is reached.
 */
warn_at_percent: number | null, 
/**
 * The warnings for what is left. A service that is not in it has none.
 */
balance_warnings: Array<UsageBalanceWarning>, 
/**
 * A new admin key for Cartesia. Absent: the stored one stays. Empty: it is removed.
 */
cartesia_admin_key?: string, };

export type UsageLimitsState = { 
/**
 * The services that are set up.
 */
services: Array<ServiceUsage>, 
/**
 * The services are being asked now: read again in a moment.
 */
is_asking: boolean, 
/**
 * From which percentage the admins are warned. None: only when a limit is reached.
 */
warn_at_percent: number | null, 
/**
 * The warnings for what is left, also of a service that is not in `services` now.
 */
balance_warnings: Array<UsageBalanceWarning>, 
/**
 * Whether an admin key for Cartesia is stored. The key itself is never sent.
 */
has_cartesia_admin_key: boolean, };

export type SignInMethodsRead = Record<string, never>;

export type SignInMethods = { 
/**
 * Google is set up.
 */
has_google: boolean, };

export type GoogleSignInStart = Record<string, never>;

export type GoogleCode = { 
/**
 * A secret of this device: it asks with it how the attempt stands, also on a later
 * connection. Never shown.
 */
attempt_token: string, 
/**
 * The code to type.
 */
user_code: string, 
/**
 * The address of Google's page.
 */
verification_url: string, 
/**
 * How long the code works from now on, in milliseconds. Not a time, as the clock of
 * the device can be wrong.
 */
valid_for_ms: number, };

export type GoogleSignInCheck = { 
/**
 * The token of the [`GoogleCode`].
 */
attempt_token: string, };

export type GoogleSignInCancel = { 
/**
 * The token of the [`GoogleCode`].
 */
attempt_token: string, };

export type GoogleWaiting = Record<string, never>;

export type GoogleRefusedReason = "not_set_up" | "denied" | "expired" | "unknown_account" | "account_taken" | "too_many_tries" | "unavailable";

export type GoogleRefused = { 
/**
 * Why.
 */
reason: GoogleRefusedReason, };

export type GoogleAccount = { 
/**
 * Google's own id of the account, which never changes.
 */
google_account_id: string, 
/**
 * Its email address when it was linked.
 */
account_email: string, 
/**
 * When it was linked.
 */
linked_at: Timestamp, };

export type GoogleAccountsRead = Record<string, never>;

export type GoogleAccounts = { 
/**
 * Google is set up. When it is not, nothing can be linked.
 */
is_set_up: boolean, 
/**
 * The accounts, the first linked first.
 */
accounts: Array<GoogleAccount>, };

export type GoogleAccountLink = Record<string, never>;

export type GoogleAccountLinkCheck = { 
/**
 * The token of the [`GoogleCode`].
 */
attempt_token: string, };

export type GoogleAccountLinkCancel = { 
/**
 * The token of the [`GoogleCode`].
 */
attempt_token: string, };

export type GoogleAccountUnlink = { 
/**
 * The account.
 */
google_account_id: string, };

export type GoogleSettingsRead = Record<string, never>;

export type GoogleSettingsWrite = { 
/**
 * The id of the app. None: nobody signs in with Google, and the secret goes too.
 */
client_id: string | null, 
/**
 * A new secret of the app. Absent: the stored one stays.
 */
client_secret?: string, };

export type GoogleSettings = { 
/**
 * The id of the app.
 */
client_id: string | null, 
/**
 * Whether a secret is stored. The secret itself is never sent.
 */
has_client_secret: boolean, };

export type GoogleSettingsTest = Record<string, never>;

export type GoogleSettingsTested = { 
/**
 * Google accepts the app.
 */
works: boolean, 
/**
 * What Google said, in one sentence.
 */
detail: string, };

export type MediaSourceKind = "open_subsonic" | "jellyfin" | "youtube";

export type MediaFindKind = "track" | "album" | "video";

export type MediaSourceSummary = { 
/**
 * The source's opaque id, made by the server.
 */
source_id: string, 
/**
 * What kind of source it is.
 */
source_kind: MediaSourceKind, 
/**
 * The name shown to people and to the assistant.
 */
display_name: string, 
/**
 * The server's address. None for YouTube.
 */
base_url: string | null, 
/**
 * The name used to sign in to the server. None for YouTube.
 */
account_name: string | null, };

export type MediaPlayback = { "type": "stream", 
/**
 * The URL to play.
 */
stream_url: string, } | { "type": "youtube", 
/**
 * The video's id.
 */
video_id: string, };

export type MediaItem = { 
/**
 * The source it comes from.
 */
source_id: string, 
/**
 * What kind of source it is.
 */
source_kind: MediaSourceKind, 
/**
 * The item's id in the source.
 */
item_id: string, 
/**
 * The title.
 */
title: string, 
/**
 * The artist, or the channel for a video.
 */
artist_name: string | null, 
/**
 * The album the track is on.
 */
album_name: string | null, 
/**
 * How long it plays, in seconds.
 */
duration_seconds: number | null, 
/**
 * The cover picture. Filled only in replies to a device (browse, and a
 * device's `media.find`). Always a Heem proxy address
 * (`/media/cover/{token}`) for a self-hosted source, never an upstream
 * URL. None in what the assistant's tool gets.
 */
cover_url: string | null, };

export type MediaAlbum = { 
/**
 * The source it comes from.
 */
source_id: string, 
/**
 * What kind of source it is.
 */
source_kind: MediaSourceKind, 
/**
 * The album's id in the source.
 */
album_id: string, 
/**
 * The album's name.
 */
album_name: string, 
/**
 * The artist.
 */
artist_name: string | null, 
/**
 * The year it came out.
 */
release_year: number | null, 
/**
 * How many tracks it has.
 */
track_count: number | null, 
/**
 * The cover picture. Filled only in replies to a device, and always a
 * Heem proxy address (`/media/cover/{token}`) for a self-hosted source,
 * never an upstream URL. None in what the assistant's tool gets.
 */
cover_url: string | null, };

export type MediaArtist = { 
/**
 * The source it comes from.
 */
source_id: string, 
/**
 * What kind of source it is.
 */
source_kind: MediaSourceKind, 
/**
 * The artist's id in the source.
 */
artist_id: string, 
/**
 * The artist's name.
 */
artist_name: string, 
/**
 * How many albums the artist has.
 */
album_count: number | null, 
/**
 * The cover picture. Filled only in replies to a device, and always a
 * Heem proxy address (`/media/cover/{token}`) for a self-hosted source,
 * never an upstream URL. None in what the assistant's tool gets.
 */
cover_url: string | null, };

export type MediaSourcesList = Record<string, never>;

export type MediaSourcesListed = { 
/**
 * The sources.
 */
sources: Array<MediaSourceSummary>, };

export type MediaSourceConnect = { 
/**
 * What kind of source it is.
 */
source_kind: MediaSourceKind, 
/**
 * The name shown to people and to the assistant.
 */
display_name: string, 
/**
 * The server's address. None for YouTube.
 */
base_url: string | null, 
/**
 * The name to sign in with. None for YouTube.
 */
account_name: string | null, 
/**
 * The password, or the API key for YouTube. Sent to the server only.
 */
secret: string, };

export type MediaSourceConnected = { 
/**
 * The new source.
 */
source: MediaSourceSummary, };

export type MediaSourceTest = { 
/**
 * The source to test.
 */
source_id: string, };

export type MediaSourceTested = { 
/**
 * The source that was tested. None: a source that was never stored.
 */
source_id: string | null, 
/**
 * Whether the connection works.
 */
works: boolean, 
/**
 * What went wrong, when it does not work.
 */
detail: string | null, };

export type MediaSourceRemove = { 
/**
 * The source to remove.
 */
source_id: string, };

export type MediaSourceRemoved = { 
/**
 * The source that was removed.
 */
source_id: string, };

export type MediaFind = { 
/**
 * What to look for.
 */
query: string, 
/**
 * Whether to look for tracks, an album or videos.
 */
find_kind: MediaFindKind, 
/**
 * The source to look in. None: every source that fits.
 */
source_id: string | null, };

export type MediaFound = { 
/**
 * What was looked for.
 */
query: string, 
/**
 * Whether tracks, an album or videos were looked for.
 */
find_kind: MediaFindKind, 
/**
 * The best matching album. Only for an album search.
 */
album: MediaAlbum | null, 
/**
 * The tracks or videos found.
 */
items: Array<MediaItem>, };

export type MediaPlay = { 
/**
 * The source the item comes from.
 */
source_id: string, 
/**
 * The item's id in the source.
 */
item_id: string, };

export type MediaPlayReady = { 
/**
 * The source the item comes from.
 */
source_id: string, 
/**
 * The item's id in the source.
 */
item_id: string, 
/**
 * How to play it.
 */
playback: MediaPlayback, 
/**
 * The cover picture, as a Heem proxy address. None for YouTube.
 */
cover_url: string | null, };

export type MediaBrowseSources = Record<string, never>;

export type MediaBrowseSourcesListed = { 
/**
 * The OpenSubsonic and Jellyfin sources.
 */
sources: Array<MediaSourceSummary>, };

export type MediaBrowseArtists = { 
/**
 * The source to browse.
 */
source_id: string, 
/**
 * How many artists to skip.
 */
offset: number, 
/**
 * How many artists to return.
 */
limit: number, };

export type MediaArtistsListed = { 
/**
 * The source that was browsed.
 */
source_id: string, 
/**
 * How many artists were skipped.
 */
offset: number, 
/**
 * The artists.
 */
artists: Array<MediaArtist>, };

export type MediaBrowseAlbums = { 
/**
 * The source to browse.
 */
source_id: string, 
/**
 * The artist. None: every album, by name.
 */
artist_id: string | null, 
/**
 * How many albums to skip.
 */
offset: number, 
/**
 * How many albums to return.
 */
limit: number, };

export type MediaAlbumsListed = { 
/**
 * The source that was browsed.
 */
source_id: string, 
/**
 * The artist that was asked for, if any.
 */
artist_id: string | null, 
/**
 * How many albums were skipped.
 */
offset: number, 
/**
 * The albums.
 */
albums: Array<MediaAlbum>, };

export type MediaBrowseAlbumTracks = { 
/**
 * The source to browse.
 */
source_id: string, 
/**
 * The album.
 */
album_id: string, };

export type MediaAlbumTracksListed = { 
/**
 * The source that was browsed.
 */
source_id: string, 
/**
 * The album.
 */
album: MediaAlbum, 
/**
 * The album's tracks.
 */
items: Array<MediaItem>, };

export type DeviceIdentityRead = Record<string, never>;

export type DeviceIdentity = { 
/**
 * The device.
 */
device_id?: DeviceId, 
/**
 * The person the device is signed in as.
 */
person_id?: PersonId, 
/**
 * The assistant assigned to the device.
 */
assistant_id?: AssistantId, household?: boolean, };

export type DeviceSettingValue = { 
/**
 * Whose setting it is.
 */
owner: SettingOwner, 
/**
 * The key of the setting.
 */
setting_key: string, 
/**
 * The value, as JSON.
 */
value: unknown, 
/**
 * The version of the setting on this device.
 */
version: Version, };

export type DeviceSettingsRead = Record<string, never>;

export type DeviceSettings = { 
/**
 * The settings.
 */
settings: Array<DeviceSettingValue>, 
/**
 * Changes kept on the device that the server has not settled yet.
 */
waiting_changes: Array<DeviceSettingChange>, };

export type DeviceSettingChange = { 
/**
 * Whose setting it is.
 */
owner: SettingOwner, 
/**
 * The key of the setting.
 */
setting_key: string, 
/**
 * The new value, as JSON.
 */
value: unknown, 
/**
 * The version the new value is based on. Absent when the page has no value yet.
 */
based_on_version?: Version, };

export type DeviceSettingsSave = { 
/**
 * The changes.
 */
changes: Array<DeviceSettingChange>, };

export type DeviceSettingSaveOutcome = { "type": "applied", 
/**
 * The version of the setting now.
 */
version: Version, } | { "type": "waiting" } | { "type": "stale", 
/**
 * The value the setting has now.
 */
current_value: unknown, 
/**
 * The version of the setting now.
 */
current_version: Version, } | { "type": "invalid", 
/**
 * Why the change is not valid.
 */
reason: string, } | { "type": "denied", 
/**
 * Why not.
 */
reason: string, };

export type DeviceSettingResult = { 
/**
 * Whose setting it was.
 */
owner: SettingOwner, 
/**
 * The key of the setting.
 */
setting_key: string, 
/**
 * How the save ended.
 */
outcome: DeviceSettingSaveOutcome, };

export type DeviceSettingsSaved = { 
/**
 * The result of each change.
 */
results: Array<DeviceSettingResult>, };

export type DeviceSettingsChanged = { 
/**
 * How each settled change ended.
 */
results: Array<DeviceSettingResult>, };

export type DeviceFigurePackageChanged = { 
/**
 * The assistant.
 */
assistant_id: AssistantId, };

export type DeviceCopyReadFailed = { 
/**
 * Why the read failed.
 */
reason: string, };

export type DeviceCopySaveFailure = "full" | "no_storage" | "place_taken" | "damaged" | "other";

export type DeviceCopySaveFailed = { 
/**
 * Why it could not be stored.
 */
reason: DeviceCopySaveFailure, };

export type WaitingRegistration = { 
/**
 * The secret of `signin.waiting`, for the next `signin.ask_to_join` and for
 * `signin.register`.
 */
waiting_token: string, };

export type DeviceWaitingRegistrationSave = { 
/**
 * The secret of `signin.waiting`.
 */
waiting_token: string, };

export type DeviceWaitingRegistrationRead = Record<string, never>;

export type DeviceWaitingRegistrationForget = Record<string, never>;

export type DeviceWaitingRegistration = { 
/**
 * Absent when none waits.
 */
registration?: WaitingRegistration, };

export type DeviceTimersRead = Record<string, never>;

export type DeviceTimers = { 
/**
 * The timers, alarms and reminders, with where each is in its life.
 */
timers: Array<HouseholdTimer>, };

export type DeviceTimersChanged = Record<string, never>;

export type DeviceTimerRingsRead = Record<string, never>;

export type DeviceTimerRingState = "due" | "ringing" | "missed";

export type DeviceTimerRing = { 
/**
 * The timer.
 */
timer_id: TimerId, 
/**
 * A timer or an alarm, never a reminder.
 */
timer_kind: TimerKind, 
/**
 * What the person called it. May be empty.
 */
label: string, 
/**
 * The occurrence: the time it was due.
 */
due_at: Timestamp, 
/**
 * The minute of the day an alarm is set for.
 */
minute_of_day?: number, 
/**
 * Since when it has to ring: `due_at`, or the end of its snooze.
 */
due_since: Timestamp, 
/**
 * When it was heard here. Absent until then.
 */
rang_at?: Timestamp, 
/**
 * Where it is.
 */
ring_state: DeviceTimerRingState, };

export type DeviceTimerRings = { 
/**
 * The rings, the oldest first. One for each timer.
 */
rings: Array<DeviceTimerRing>, 
/**
 * A timer or an alarm is set to ring on this device.
 */
has_timer_to_ring: boolean, };

export type DeviceSoundingRing = { 
/**
 * The timer.
 */
timer_id: TimerId, 
/**
 * The occurrence: the time it was due.
 */
due_at: Timestamp, 
/**
 * Since when it is heard. It counts as heard only when that is not before
 * the `due_since` of the ring.
 */
sounding_since: Timestamp, };

export type DeviceTimersSounding = { 
/**
 * What sounds. Empty: nothing.
 */
sounding_rings: Array<DeviceSoundingRing>, };

export type DeviceListsRead = Record<string, never>;

export type DeviceLists = { 
/**
 * The lists: those of the household, the private ones of the person signed in, and
 * those that others share with them.
 */
lists: Array<HouseholdList>, 
/**
 * The lists that others stopped sharing with the person signed in, which the page
 * has not told yet.
 */
ended_shares: Array<EndedListShare>, };

export type DeviceListsChanged = Record<string, never>;

export type DeviceEndedSharesSeen = { 
/**
 * The lists.
 */
list_ids: Array<ListId>, };

export type DeviceSyncStateRead = Record<string, never>;

export type DeviceWaitingChange = { 
/**
 * The change.
 */
change_id: ChangeId, 
/**
 * The kind of the event the change makes.
 */
event_kind: string, 
/**
 * The record the change is about, when it is about one.
 */
record_key?: string, };

export type DeviceChangeRefusal = "changed_first" | "not_allowed" | "not_possible";

export type DeviceRefusedRecordKind = "list" | "list_item" | "timer" | "setting";

export type DeviceTimerValue = { 
/**
 * What it is called.
 */
label?: string, 
/**
 * How long a timer counts down, in milliseconds.
 */
duration_ms?: number, 
/**
 * The local time of an alarm or reminder, in minutes since midnight.
 */
minute_of_day?: number, 
/**
 * The day of an alarm or reminder.
 */
due_date?: CalendarDate, 
/**
 * The weekdays it repeats on. Empty: it does not repeat.
 */
repeat_days?: Array<Weekday>, };

export type DeviceChangeValue = { "type": "text", 
/**
 * The text.
 */
text: string, } | { "type": "list", 
/**
 * What it is called.
 */
list_name?: string, 
/**
 * `checklist` or `note`.
 */
list_kind?: string, } | { "type": "timer", 
/**
 * The parts.
 */
timer: DeviceTimerValue, } | { "type": "setting", 
/**
 * The value, as the setting stores it.
 */
setting_value: unknown, } | { "type": "removed" };

export type DeviceRefusedChange = { 
/**
 * The change.
 */
change_id: ChangeId, 
/**
 * When the device heard that it was refused.
 */
refused_at: Timestamp, 
/**
 * What the change is about.
 */
record_kind: DeviceRefusedRecordKind, 
/**
 * The name of the record as the person knew it when they changed it. Absent
 * for a setting, and when the device does not hold it any more.
 */
record_name?: string, 
/**
 * Whose setting it is. Only for a setting.
 */
setting_owner?: SettingOwner, 
/**
 * Which setting it is. Only for a setting.
 */
setting_key?: string, 
/**
 * Why it was refused.
 */
refusal: DeviceChangeRefusal, 
/**
 * The person's own value.
 */
yours: DeviceChangeValue, 
/**
 * The value that stands. Only for a record that was changed first.
 */
stands?: DeviceChangeValue, 
/**
 * Who changed it first, when known.
 */
changed_first_by?: PersonId, 
/**
 * "Use mine" can be offered. Otherwise the change can only be dismissed.
 */
can_use_mine: boolean, };

export type DeviceRefusedChangeUseMine = { 
/**
 * The refused change.
 */
change_id: ChangeId, };

export type DeviceRefusedChangeDismiss = { 
/**
 * The refused change.
 */
change_id: ChangeId, };

export type DeviceRefusedChangeSettled = { 
/**
 * The choice was carried out.
 */
settled: boolean, };

export type DeviceSyncState = { 
/**
 * When the copy was last up to date: now while a connection follows home,
 * which it does once home has sent everything on it and while nothing of
 * it is missed. Else the last such time that was kept, also from before
 * the app started. Absent when there never was one.
 */
copy_up_to_date_at?: Timestamp, 
/**
 * Every change that waits to be sent, oldest first.
 */
waiting_changes: Array<DeviceWaitingChange>, 
/**
 * The changes the server refused that wait for the person's choice, one per
 * record, the newest first.
 */
refused_changes: Array<DeviceRefusedChange>, };

export type DeviceSyncStateChanged = Record<string, never>;

export type DeviceEnrolmentRead = Record<string, never>;

export type DeviceEnrolment = { 
/**
 * Absent until a state has arrived.
 */
state?: EnrolmentState, };

export type DeviceEnrolmentChanged = Record<string, never>;

export type DeviceClosedCardsRead = Record<string, never>;

export type DeviceCardClose = { 
/**
 * The name of the card, such as `voice_enrolment`.
 */
card_name: string, };

export type DeviceWakeWordCardClose = { 
/**
 * The wake word as spoken, such as `Okay Juno`.
 */
wake_word_phrase: string, };

export type DeviceClosedCards = { 
/**
 * The cards that are closed for good.
 */
card_names: Array<string>, 
/**
 * The wake words whose "new wake word" card is closed.
 */
wake_word_phrases: Array<string>, };

export type DeviceWebAppListeningRead = Record<string, never>;

export type DeviceWebAppListeningChoose = { 
/**
 * It hears the wake word while its page is open and in view.
 */
while_page_in_view: boolean, };

export type DeviceWebAppListening = { 
/**
 * It hears the wake word while its page is open and in view.
 */
while_page_in_view: boolean, };

export type DeviceListCreate = { 
/**
 * The name of the new list.
 */
list_name: string, 
/**
 * `checklist` or `note`.
 */
list_kind: string, 
/**
 * The list is private to the person the device is signed in as.
 */
private: boolean, };

export type DeviceListRename = { 
/**
 * The list.
 */
list_id: ListId, 
/**
 * Its new name.
 */
list_name: string, };

export type DeviceListKindChange = { 
/**
 * The list.
 */
list_id: ListId, 
/**
 * `checklist` or `note`.
 */
list_kind: string, };

export type DeviceListDelete = { 
/**
 * The list that is deleted.
 */
list_id: ListId, };

export type DeviceListItemAdd = { 
/**
 * The list the item is added to.
 */
list_id: ListId, 
/**
 * The text.
 */
item_text: string, };

export type DeviceListItemChange = { 
/**
 * The list of the item.
 */
list_id: ListId, 
/**
 * The item.
 */
item_id: string, 
/**
 * The new tick, when it changes.
 */
ticked?: boolean, 
/**
 * The new text, when it changes.
 */
item_text?: string, };

export type DeviceListItemRemove = { 
/**
 * The list of the item.
 */
list_id: ListId, 
/**
 * The item that is removed.
 */
item_id: string, };

export type DeviceListMakePrivate = { 
/**
 * The list.
 */
list_id: ListId, };

export type DeviceListShare = { 
/**
 * The list.
 */
list_id: ListId, };

export type DeviceListSaved = { 
/**
 * The write was saved.
 */
saved: boolean, 
/**
 * The list the write was about. For a new list: its id.
 */
list_id: ListId, 
/**
 * For an added item: the id of the new item.
 */
item_id?: string, };

export type DeviceTimerSet = { 
/**
 * What kind it is.
 */
timer_kind: TimerKind, 
/**
 * What it is called. May be empty.
 */
label: string, 
/**
 * How long a timer counts down, in milliseconds.
 */
duration_ms?: number, 
/**
 * The local time of an alarm or reminder, in minutes since midnight.
 */
minute_of_day?: number, 
/**
 * The day an alarm or reminder is due, or the first day a repeating one may
 * ring. Absent: the next time of day.
 */
due_date?: CalendarDate, 
/**
 * The weekdays it repeats on. Empty: it does not repeat.
 */
repeat_days: Array<Weekday>, 
/**
 * The device it rings on. Absent: this device.
 */
ring_on?: DeviceId, };

export type DeviceTimerPause = { 
/**
 * The timer.
 */
timer_id: TimerId, };

export type DeviceTimerResume = { 
/**
 * The timer.
 */
timer_id: TimerId, };

export type DeviceTimerExtend = { 
/**
 * The timer.
 */
timer_id: TimerId, 
/**
 * The time to add, in milliseconds.
 */
added_ms: number, };

export type DeviceTimerCancel = { 
/**
 * The timer.
 */
timer_id: TimerId, };

export type DeviceTimerRestart = { 
/**
 * The timer.
 */
timer_id: TimerId, };

export type DeviceTimerChange = { 
/**
 * The timer.
 */
timer_id: TimerId, 
/**
 * The new label, when it changes.
 */
label?: string, 
/**
 * The new length of a timer, in milliseconds, when it changes.
 */
duration_ms?: number, 
/**
 * The new local time of an alarm or reminder, when it changes.
 */
minute_of_day?: number, 
/**
 * The new day of an alarm or reminder, when it changes.
 */
due_date?: CalendarDate, 
/**
 * The new repeat days, when they change. Empty: it does not repeat.
 */
repeat_days?: Array<Weekday>, 
/**
 * The new device it rings on, when it changes.
 */
ring_on?: DeviceId, 
/**
 * Switch an alarm on or off, when it changes.
 */
switched_on?: boolean, };

export type DeviceTimerStop = { 
/**
 * The timer.
 */
timer_id: TimerId, 
/**
 * The occurrence that is stopped: the time it was due.
 */
due_at: Timestamp, };

export type DeviceTimerSnooze = { 
/**
 * The timer.
 */
timer_id: TimerId, 
/**
 * The occurrence that is snoozed: the time it was due.
 */
due_at: Timestamp, };

export type DeviceTimerSaved = { 
/**
 * The write was saved.
 */
saved: boolean, 
/**
 * The timer the write was about. For a new timer: its id.
 */
timer_id: TimerId, };

export type DeviceLayoutRead = { 
/**
 * Our screen's name, for example `timers` or `lists`.
 */
screen: string, };

export type DeviceLayout = { 
/**
 * Our screen's name.
 */
screen: string, 
/**
 * The version of the layout.
 */
layout_version: number, 
/**
 * The layout, as A2UI 1.0 messages.
 */
a2ui_layout: unknown, };

export type DeviceLayoutsChanged = { 
/**
 * Our screen's name.
 */
screen: string, };

export type DeviceNotificationsRead = Record<string, never>;

export type DeviceNotifications = { 
/**
 * The notifications.
 */
notifications: Array<Notification>, };

export type DevicePerson = { 
/**
 * The id of the person.
 */
person_id: PersonId, 
/**
 * The name of the person. Absent when no name is set.
 */
name?: string, 
/**
 * The accent of the person: the value of their `accent` setting. Absent when
 * they have not chosen one.
 */
accent?: unknown, 
/**
 * Whether the person has a photo.
 */
has_photo: boolean, };

export type DevicePeopleRead = Record<string, never>;

export type DevicePeople = { 
/**
 * The people.
 */
people: Array<DevicePerson>, };

export type DevicePeopleChanged = Record<string, never>;

export type DevicePersonPhotoRead = { 
/**
 * The person.
 */
person_id: PersonId, };

export type DevicePersonPhoto = { 
/**
 * The person.
 */
person_id: PersonId, 
/**
 * The media type of the photo. Absent when the person has no photo.
 */
content_type?: string, 
/**
 * The bytes of the photo, in base64. Absent when the person has no photo.
 */
photo_base64?: string, };

export type DeviceFigurePackageRead = { 
/**
 * The assistant.
 */
assistant_id: AssistantId, };

export type DeviceFigurePackage = { 
/**
 * The assistant.
 */
assistant_id: AssistantId, 
/**
 * Which figure it is, with the choices made for its options. Absent when no package is
 * kept.
 */
figure?: FigurePackageRef, 
/**
 * The bytes of the package (a zip), in base64. Absent when no package is kept.
 */
package_base64?: string, };

export type DeviceWallpaperRead = Record<string, never>;

export type DeviceWallpaperPictureRef = { 
/**
 * The picture. Read its bytes with `device_copy.wallpaper_picture_read`.
 */
picture_id: PictureId, };

export type DeviceWallpaperGallery = { 
/**
 * The gallery.
 */
gallery_id: GalleryId, 
/**
 * How often the picture changes, in minutes.
 */
change_every_minutes: number, 
/**
 * The pictures, in the order they are shown.
 */
pictures: Array<DeviceWallpaperPictureRef>, };

export type DeviceWallpaper = { 
/**
 * The gallery the device shows. Absent when no gallery is assigned.
 */
gallery?: DeviceWallpaperGallery, };

export type DeviceWallpaperChanged = Record<string, never>;

export type DeviceWallpaperPictureRead = { 
/**
 * The picture.
 */
picture_id: PictureId, };

export type DeviceWallpaperPictureBytes = { 
/**
 * The picture.
 */
picture_id: PictureId, 
/**
 * The media type of the picture. Absent when the picture is not available.
 */
media_type?: string, 
/**
 * The bytes of the picture, in base64. Absent when the picture is not available.
 */
picture_base64?: string, };

export type DeviceRoomLightReadingSave = { 
/**
 * The light now, in lux.
 */
lux: number, };

export type DeviceRoomLightReadingsRead = Record<string, never>;

export type DeviceRoomLightHourlyReading = { 
/**
 * The start of the hour, in milliseconds since the epoch.
 */
reading_hour_start_ms: number, 
/**
 * The lowest reading of the hour, in lux.
 */
lowest_lux: number, 
/**
 * The highest reading of the hour, in lux.
 */
highest_lux: number, };

export type DeviceRoomLightReadings = { 
/**
 * One entry per hour with a reading.
 */
readings: Array<DeviceRoomLightHourlyReading>, };

export type LogFilter = { 
/**
 * Only entries at or after this time.
 */
since?: Timestamp, 
/**
 * Only entries at or before this time.
 */
until?: Timestamp, 
/**
 * Only entries of this person.
 */
person?: PersonId, 
/**
 * Only entries of this device.
 */
device?: DeviceId, };

export type LogPagePosition = { 
/**
 * The time of the entry.
 */
at: Timestamp, 
/**
 * The id of the entry.
 */
entry_id: number, };

export type RequestTimelineStep = { 
/**
 * What the step was, for example `speech_ended`.
 */
step_kind: string, 
/**
 * When the step happened, in milliseconds from the start of the request.
 */
at_ms: number, };

export type RequestTimelineScreen = { 
/**
 * 1 for the first card of the request.
 */
screen_number: number, 
/**
 * How many times the model wrote it before it checked out.
 */
rounds_needed: number, 
/**
 * When it was shown, in milliseconds from the start of the request.
 */
shown_at_ms: number, };

export type RequestToolOutcome = "done" | "failed" | "refused" | "timed_out" | "approval_needed" | "cut_off";

export type RequestTimelineToolCall = { 
/**
 * The tool's name, such as `timer_set`.
 */
tool_name: string, 
/**
 * When it started, in milliseconds from the start of the request.
 */
started_at_ms: number, 
/**
 * When it ended, on the same clock.
 */
ended_at_ms: number, 
/**
 * How it ended.
 */
outcome: RequestToolOutcome, };

export type RequestWords = { 
/**
 * What the person said or typed.
 */
asked_text: string, 
/**
 * What the assistant answered: of a spoken answer the part that was heard.
 * Empty when it did not.
 */
answer_text: string, };

export type RequestTimelineEntry = { 
/**
 * The id of the timeline.
 */
request_timeline_id: number, 
/**
 * When the request finished.
 */
finished_at: Timestamp, 
/**
 * The device the request came from.
 */
device?: DeviceId, 
/**
 * The person who made the request, when it is known.
 */
person?: PersonId, 
/**
 * The steps, in the order they happened.
 */
steps: Array<RequestTimelineStep>, 
/**
 * The cards an assistant showed, in order. Empty when it showed none.
 */
screens: Array<RequestTimelineScreen>, 
/**
 * The tools an assistant used, in the order they started.
 */
tool_calls: Array<RequestTimelineToolCall>, 
/**
 * The person typed it.
 */
was_typed: boolean, 
/**
 * The words, as long as the conversation has them. Without them for a voice
 * that was refused, words about an email, and a request from before words
 * were kept.
 */
words?: RequestWords, };

export type SummoningDecisionScore = { 
/**
 * How close it was, in hundredths.
 */
score_percent: number, 
/**
 * The lowest score that was enough then, in hundredths.
 */
needed_percent: number, 
/**
 * The few words that were compared with the wake word. Not there for a voice, nor once
 * the words are 30 days old.
 */
heard_words?: string, };

export type SummoningDecisionEntry = { 
/**
 * The id of the decision.
 */
decision_id: number, 
/**
 * When it was decided.
 */
decided_at: Timestamp, 
/**
 * The device that was asked.
 */
device: DeviceId, 
/**
 * The assistant that was summoned, when there is one.
 */
assistant?: AssistantId, 
/**
 * The person who was recognised, when there is one.
 */
person?: PersonId, 
/**
 * The state before the decision.
 */
from_state: string, 
/**
 * The state after the decision.
 */
to_state: string, 
/**
 * The reason, as a code.
 */
reason_code: string, 
/**
 * The reason, as text an admin can read.
 */
reason_text: string, 
/**
 * How close the wake word or the voice was, when the decision compared one.
 */
score?: SummoningDecisionScore, };

export type SettingChangeLogEntry = { 
/**
 * The id of the change.
 */
setting_change_id: number, 
/**
 * When the setting changed.
 */
changed_at: Timestamp, 
/**
 * The person who changed it, when it was a person.
 */
changed_by?: PersonId, 
/**
 * The device the change was made from.
 */
changed_from_device?: DeviceId, 
/**
 * Whose setting it is: `household`, `person` or `device`.
 */
setting_scope: string, 
/**
 * The person or device the setting belongs to. Empty for the household.
 */
owner_key: string, 
/**
 * The key of the setting.
 */
setting_key: string, 
/**
 * The value before the change. Absent when the setting was not set.
 */
old_value?: unknown, 
/**
 * The value after the change, as JSON.
 */
new_value: unknown, 
/**
 * Whether the change can be undone.
 */
undoable: boolean, 
/**
 * Why it cannot be undone, when it cannot.
 */
not_undoable_reason?: string, 
/**
 * The change this one undoes, when it is an undo.
 */
undoes_setting_change_id?: number, 
/**
 * Whether a later change undid this one.
 */
undone: boolean, };

export type AdminAccessKind = "read" | "change";

export type AdminAccessEntry = { 
/**
 * The id of the entry.
 */
admin_access_entry_id: number, 
/**
 * When it happened.
 */
accessed_at: Timestamp, 
/**
 * The admin who acted.
 */
admin_person: PersonId, 
/**
 * The device the admin acted from.
 */
admin_device: DeviceId, 
/**
 * The person whose things were read or changed.
 */
accessed_person: PersonId, 
/**
 * Whether the admin read or changed.
 */
access_kind: AdminAccessKind, 
/**
 * The message the admin sent, for example `people.get`.
 */
request_type: string, };

export type ListRequestTimelines = { 
/**
 * Which timelines to return.
 */
filter: LogFilter, 
/**
 * Only this one, for the page of a request that is not in the list yet.
 */
request_timeline_id?: number, 
/**
 * Only timelines older than this position: the last entry of the
 * previous page. Without it the newest page is returned.
 */
before?: LogPagePosition, };

export type RequestTimelinesListed = { 
/**
 * The timelines.
 */
timelines: Array<RequestTimelineEntry>, 
/**
 * Whether older timelines exist than the last one returned.
 */
older_entries_exist: boolean, };

export type ListSummoningDecisions = { 
/**
 * Which decisions to return.
 */
filter: LogFilter, 
/**
 * Only decisions older than this position: the last entry of the
 * previous page. Without it the newest page is returned.
 */
before?: LogPagePosition, };

export type SummoningDecisionsListed = { 
/**
 * The decisions.
 */
decisions: Array<SummoningDecisionEntry>, 
/**
 * Whether older decisions exist than the last one returned.
 */
older_entries_exist: boolean, };

export type ListSettingChanges = { 
/**
 * Which changes to return.
 */
filter: LogFilter, 
/**
 * Only changes of the setting with this key.
 */
setting_key?: string, 
/**
 * Only changes of settings that belong to this: `household`, `person` or
 * `device`, as in [`SettingChangeLogEntry::setting_scope`].
 */
setting_scope?: string, 
/**
 * Only changes older than this position: the last entry of the
 * previous page. Without it the newest page is returned.
 */
before?: LogPagePosition, };

export type SettingChangesListed = { 
/**
 * The changes.
 */
changes: Array<SettingChangeLogEntry>, 
/**
 * Whether older changes exist than the last one returned.
 */
older_entries_exist: boolean, };

export type UndoSettingChange = { 
/**
 * The change to undo.
 */
setting_change_id: number, };

export type SettingChangeUndone = { 
/**
 * The change that was undone.
 */
setting_change_id: number, 
/**
 * The new change that holds the undo.
 */
undo_setting_change_id: number, };

export type ListAdminAccess = { 
/**
 * Which entries to return.
 */
filter: LogFilter, 
/**
 * Only entries older than this position: the last entry of the
 * previous page. Without it the newest page is returned.
 */
before?: LogPagePosition, };

export type AdminAccessListed = { 
/**
 * The entries.
 */
entries: Array<AdminAccessEntry>, 
/**
 * Whether older entries exist than the last one returned.
 */
older_entries_exist: boolean, };

export type WallpaperPicture = { 
/**
 * The picture's id.
 */
picture_id: PictureId, 
/**
 * The person who added it.
 */
added_by: PersonId, 
/**
 * The HTTP path to download the picture from.
 */
picture_path: string, };

export type WallpaperGallery = { 
/**
 * The gallery's id.
 */
gallery_id: GalleryId, 
/**
 * Its name.
 */
gallery_name: string, 
/**
 * How often the picture changes, in minutes. One of the change steps.
 */
change_every_minutes: number, 
/**
 * Members may add pictures to it. Admins always may.
 */
members_may_add: boolean, 
/**
 * The pictures, in the order they are shown.
 */
pictures: Array<WallpaperPicture>, 
/**
 * The devices it is assigned to by a device setting.
 */
assigned_device_ids: Array<DeviceId>, 
/**
 * It is assigned to all household devices by the household setting.
 */
assigned_to_all_household_devices: boolean, };

export type WallpaperPictureAdded = { 
/**
 * The picture that was added.
 */
picture: WallpaperPicture, };

export type DeviceWallpaperPicture = { 
/**
 * The picture's id.
 */
picture_id: PictureId, 
/**
 * The HTTP path to download the picture from.
 */
picture_path: string, };

export type DeviceGallery = { 
/**
 * The gallery's id.
 */
gallery_id: GalleryId, 
/**
 * How often the picture changes, in minutes.
 */
change_every_minutes: number, 
/**
 * The pictures, in the order they are shown.
 */
pictures: Array<DeviceWallpaperPicture>, };

export type WallpaperGalleriesRead = Record<string, never>;

export type WallpaperGalleries = { 
/**
 * The galleries.
 */
galleries: Array<WallpaperGallery>, 
/**
 * The household devices a gallery can be assigned to.
 */
household_devices: Array<HouseholdDeviceName>, };

export type WallpaperGallerySave = { 
/**
 * The gallery to change. Absent to make a new one.
 */
gallery_id?: GalleryId, 
/**
 * Its name.
 */
gallery_name: string, 
/**
 * How often the picture changes, in minutes. One of the change steps.
 */
change_every_minutes: number, 
/**
 * Members may add pictures to it.
 */
members_may_add: boolean, };

export type WallpaperGallerySaved = { 
/**
 * The gallery that was made or changed.
 */
gallery_id: GalleryId, };

export type WallpaperGalleryRemove = { 
/**
 * The gallery to remove.
 */
gallery_id: GalleryId, };

export type WallpaperGalleryRemoved = { 
/**
 * The gallery that was removed.
 */
gallery_id: GalleryId, };

export type WallpaperPictureRemove = { 
/**
 * The picture to remove.
 */
picture_id: PictureId, };

export type WallpaperPictureRemoved = { 
/**
 * The picture that was removed.
 */
picture_id: PictureId, };

export type WallpaperPicturesReorder = { 
/**
 * The gallery.
 */
gallery_id: GalleryId, 
/**
 * Every picture it has, each once, in the order they are to be shown.
 */
picture_ids: Array<PictureId>, };

export type WallpaperPicturesReordered = { 
/**
 * The gallery.
 */
gallery_id: GalleryId, 
/**
 * Every picture it has, in the order they are shown.
 */
picture_ids: Array<PictureId>, };

export type WallpaperAssign = { 
/**
 * The gallery to assign. Absent to clear the assignment.
 */
gallery_id?: GalleryId, 
/**
 * The device to assign it to. Absent for all household devices.
 */
device_id?: DeviceId, };

export type WallpaperAssigned = Record<string, never>;

export type GallerySavedEvent = { 
/**
 * The gallery.
 */
gallery_id: GalleryId, 
/**
 * Its name.
 */
gallery_name: string, 
/**
 * How often the picture changes, in minutes.
 */
change_every_minutes: number, 
/**
 * Members may add pictures to it.
 */
members_may_add: boolean, };

export type GalleryRemovedEvent = { 
/**
 * The gallery that was removed.
 */
gallery_id: GalleryId, };

export type GalleryPictureAddedEvent = { 
/**
 * The picture.
 */
picture_id: PictureId, 
/**
 * The gallery it was added to.
 */
gallery_id: GalleryId, 
/**
 * The HTTP path to download the picture from.
 */
picture_path: string, 
/**
 * The person who added it.
 */
added_by: PersonId, };

export type GalleryPictureRemovedEvent = { 
/**
 * The picture that was removed.
 */
picture_id: PictureId, 
/**
 * The gallery it was in.
 */
gallery_id: GalleryId, };

export type GalleryPicturesReorderedEvent = { 
/**
 * The gallery.
 */
gallery_id: GalleryId, 
/**
 * Every picture it had then, in the order they are shown.
 */
picture_ids: Array<PictureId>, };

export type VendorToolName = "claude_code" | "codex";

export type InstallStage = { "type": "not_installed" } | { "type": "downloading", 
/**
 * How much of the download is done, 0 to 100.
 */
percent: number, } | { "type": "installed" } | { "type": "failed", 
/**
 * Why, in words for the admin.
 */
reason: string, };

export type SignInStage = { "type": "unknown" } | { "type": "signed_out" } | { "type": "waiting", 
/**
 * Names this sign-in. A pasted code or a cancel carries it, so a
 * stale one cannot reach a newer sign-in.
 */
sign_in_attempt_id: string, 
/**
 * The page the person opens to sign in.
 */
link: string | null, 
/**
 * The code shown to the person, which they type on that page, when
 * the vendor gives one.
 */
user_code: string | null, 
/**
 * Whether the page gives a code that the person pastes back.
 */
needs_pasted_code: boolean, } | { "type": "signed_in" } | { "type": "failed", 
/**
 * Why, in words for the admin.
 */
reason: string, };

export type SignInWarning = { 
/**
 * The warning, in the vendor's words.
 */
warning_text: string, 
/**
 * The vendor's documentation page about it, when there is one.
 */
documentation_link: string | null, };

export type VendorToolState = { tool_name: VendorToolName, 
/**
 * The warning the page states at the sign-in. Either tool can fill it.
 */
sign_in_warning: SignInWarning | null, 
/**
 * The version this build installs, fixed in the code.
 */
fixed_version: string, 
/**
 * The version on the server, or `None` when not installed. The page
 * offers an update when it differs from `fixed_version`.
 */
installed_version: string | null, install: InstallStage, sign_in: SignInStage, };

export type VendorToolsList = Record<string, never>;

export type VendorToolsStates = { tools: Array<VendorToolState>, };

export type VendorToolInstall = { tool_name: VendorToolName, };

export type VendorToolUpdate = { tool_name: VendorToolName, };

export type VendorToolSignIn = { tool_name: VendorToolName, };

export type VendorToolSignInCode = { tool_name: VendorToolName, 
/**
 * The sign-in the code belongs to, from `SignInStage::Waiting`.
 */
sign_in_attempt_id: string, pasted_code: string, };

export type VendorToolSignInCancel = { tool_name: VendorToolName, 
/**
 * The sign-in to stop, from `SignInStage::Waiting`.
 */
sign_in_attempt_id: string, };

export type VendorToolStateChanged = { state: VendorToolState, };

export type VendorToolRefused = { tool_name: VendorToolName, reason: string, };

export type DatabaseCopy = { 
/**
 * The name of the file in the copies folder.
 */
file_name: string, 
/**
 * When the copy was made.
 */
made_at: Timestamp, 
/**
 * The version of the server program that made it.
 */
version: string, 
/**
 * The size of the file, in bytes.
 */
size_bytes: bigint, };

export type DatabaseCopiesList = Record<string, never>;

export type DatabaseCopies = { copies: Array<DatabaseCopy>, };

export type DatabaseCopyRemove = { 
/**
 * The name of the file in the copies folder.
 */
file_name: string, };

export type CopyRemovalGet = Record<string, never>;

export type CopyRemovalSet = { removal_after_days: number | null, };

export type CopyRemoval = { 
/**
 * Days after which a copy is removed. `null`: copies are never removed.
 */
removal_after_days: number | null, };

export type UpdateRefused = { reason: string, };

export type ModelKind = "speech_to_text" | "speech_gate" | "voice" | "speaker";

export type ModelDownloadStage = { "type": "not_installed" } | { "type": "downloading", 
/**
 * How much of the download is done, 0 to 100.
 */
percent: number, } | { "type": "installed" } | { "type": "failed", 
/**
 * Why, in words for the admin.
 */
reason: string, };

export type ModelState = { 
/**
 * The key of the model in the catalogue.
 */
model_key: string, model_kind: ModelKind, display_name: string, publisher_name: string, 
/**
 * The page the "by" link opens.
 */
publisher_link: string, licence_name: string, 
/**
 * The size of all its files together, in bytes.
 */
byte_count: number, stage: ModelDownloadStage, };

export type ModelsList = Record<string, never>;

export type ModelsDownload = Record<string, never>;

export type ModelsStates = { models: Array<ModelState>, };

export type FileFeedback = { 
/**
 * A random UUID made by the app, the same on every resend of one report, so
 * that the server keeps it once.
 */
device_report_key: string, 
/**
 * A bug report or a suggestion.
 */
kind: FeedbackKind, 
/**
 * What the person wrote. Kept as it is: an admin's edit is kept beside it.
 */
words: string, 
/**
 * The version of the app. The admin panel leaves it empty: it comes with
 * the server, which fills in its own version.
 */
app_version: string, 
/**
 * For example `linux`, `android`.
 */
platform: string, 
/**
 * For example `Phone`, `Desktop`.
 */
device_type: string, 
/**
 * The app's own recent log lines, oldest first.
 */
app_log_lines: Array<string>, 
/**
 * The pictures the person added, as base64 of a JPEG or PNG file, at most
 * [`REPORT_PICTURES_MAX`]. The server keeps only what is seen in them.
 */
pictures_base64?: Array<string>, };

export type FeedbackFiled = { 
/**
 * The key of the kept report.
 */
report_key: string, 
/**
 * The key the app gave the report in `feedback.file`.
 */
device_report_key: string, };

export type FeedbackRefused = { 
/**
 * The key the app gave the report in `feedback.file`.
 */
device_report_key: string, 
/**
 * Why it is not kept.
 */
reason: string, };

export type DescribeReportDevice = { 
/**
 * Names this question, so the answer can say which one it answers.
 */
description_key: string, };

export type ReportDeviceDescribed = { 
/**
 * The key of the question.
 */
description_key: string, 
/**
 * The version of the app.
 */
app_version: string, 
/**
 * For example `linux`, `android`.
 */
platform: string, 
/**
 * The app's own recent log lines, oldest first.
 */
app_log_lines: Array<string>, };

export type ReportsChanged = Record<string, never>;

export type DeviceFeedbackFile = { 
/**
 * A random UUID made by the app, the same on every resend of one report.
 */
device_report_key: string, 
/**
 * A bug report or a suggestion.
 */
kind: FeedbackKind, 
/**
 * What the person wrote.
 */
words: string, 
/**
 * Phone, tablet or desktop.
 */
device_form: DeviceForm, 
/**
 * The report home refused that this one takes the place of, when the app
 * still keeps it.
 */
replaces_device_report_key?: string, 
/**
 * The pictures the person added, as in `feedback.file`.
 */
pictures_base64?: Array<string>, };

export type FeedbackOutcome = { "type": "sent" } | { "type": "waiting" } | { "type": "not_sent" } | { "type": "refused", 
/**
 * Why.
 */
reason: string, };

export type DeviceFeedbackOutcome = { 
/**
 * Sent, waiting, not sent or refused.
 */
outcome: FeedbackOutcome, };

export type ComposedCard = { 
/**
 * The card's id.
 */
card_id: CardId, 
/**
 * The assistant that composed it.
 */
assistant: AssistantId, 
/**
 * A2UI 1.0 messages, in order. The surface id is the card id.
 */
a2ui_messages: Array<unknown>, };

export type CardAnswer = { 
/**
 * The card that was answered.
 */
card_id: CardId, 
/**
 * The assistant that composed it.
 */
assistant: AssistantId, 
/**
 * The name of the pressed button's action.
 */
action_name: string, 
/**
 * The action's own context, as the card gave it.
 */
action_values: Record<string, unknown>, 
/**
 * The card's data as the person left it, unchanged.
 */
entered_values: Record<string, unknown>, };

export type CardEntered = { 
/**
 * The card.
 */
card_id: CardId, 
/**
 * The assistant that composed it.
 */
assistant: AssistantId, 
/**
 * The card's data as it is now, unchanged.
 */
entered_values: Record<string, unknown>, };

export type CardAnswerOutcome = "accepted" | "card_unknown" | "already_answered" | "unknown_action" | "too_large" | "busy";

export type CardAnswerResult = { 
/**
 * The card that was answered.
 */
card_id: CardId, 
/**
 * What came of it.
 */
outcome: CardAnswerOutcome, };

export type CardValues = { 
/**
 * Names this change in its result.
 */
update_id: string, 
/**
 * The card that changes.
 */
card_id: CardId, 
/**
 * A2UI 1.0 `updateDataModel` messages, in order. They name only what differs.
 */
a2ui_messages: Array<unknown>, 
/**
 * How long the server waits for the result, in milliseconds. When this has passed
 * since the message arrived, the device leaves the card as it is.
 */
expires_after_ms: number, };

export type CardValuesResult = { 
/**
 * The change, as `a2ui.values` named it.
 */
update_id: string, 
/**
 * False when the device no longer has the card, when the card was answered, or when
 * the values came too late.
 */
shown: boolean, };

/** The body of every message, by its `type`. */
export type Messages = {
  "session.hello": Hello,
  "session.welcome": Welcome,
  "session.update_needed": UpdateNeeded,
  "session.capabilities": CapabilitiesChanged,
  "session.server_addresses": ServerAddresses,
  "session.connect": Connect,
  "session.connect_failed": ConnectFailed,
  "session.page_location": PageLocation,
  "session.forget_sign_in": ForgetSignIn,
  "session.keep_sign_in_again": KeepSignInAgain,
  "session.retry": SessionRetry,
  "signin.email": SignInEmail,
  "signin.code_sent": CodeSent,
  "signin.code": SignInCode,
  "signin.accepted": SignInAccepted,
  "signin.invite": SignInInvite,
  "signin.ask_to_join": AskToJoin,
  "signin.waiting": WaitingForApproval,
  "signin.approved": JoinApproved,
  "signin.devices_list": ListExistingDevices,
  "signin.devices": ExistingDevices,
  "signin.register": Register,
  "signin.withdraw": Withdraw,
  "signin.withdrawn": Withdrawn,
  "signin.granted": Granted,
  "signin.not_saved": SignInNotSaved,
  "signin.refused": Refused,
  "admin_confirmation.request_code": AdminConfirmationRequestCode,
  "admin_confirmation.code_requested": AdminConfirmationCodeRequested,
  "admin_confirmation.check_code": AdminConfirmationCheckCode,
  "admin_confirmation.accepted": AdminConfirmationAccepted,
  "admin_confirmation.refused": AdminConfirmationRefused,
  "admin_confirmation.needed": AdminConfirmationNeeded,
  "setup.needed": SetupNeeded,
  "setup.mail_account": SetupMailAccount,
  "setup.household": SetupHousehold,
  "setup.ai_provider": SetupAiProvider,
  "setup.saved": SetupSaved,
  "setup.refused": SetupRefused,
  "people.invite": InvitePerson,
  "people.invited": PersonInvited,
  "people.list": ListPeople,
  "people.listed": PeopleListed,
  "people.household_read": HouseholdPeopleRead,
  "people.household": HouseholdPeople,
  "devices.list_waiting": ListWaitingDevices,
  "devices.waiting_list": WaitingDevices,
  "devices.list_not_signed_in": ListNotSignedIn,
  "devices.not_signed_in": NotSignedIn,
  "devices.household_read": HouseholdDevicesRead,
  "devices.household": HouseholdDevices,
  "devices.approve": ApproveDevice,
  "devices.revoke": RevokeDevice,
  "devices.done": DeviceDone,
  "devices.invite_create": CreateDeviceInvite,
  "devices.invite_created": DeviceInviteCreated,
  "devices.invite_withdraw": WithdrawDeviceInvite,
  "assistants.assigned": AssistantsAssigned,
  "permission.denied": PermissionDenied,
  "sync.push": Push,
  "sync.push_result": PushResult,
  "sync.follow": Follow,
  "sync.events": Events,
  "sync.followed": Followed,
  "sync.read_to": ReadTo,
  "voice.typed": Typed,
  "voice.text": VoiceText,
  "voice.tools_used": ToolsUsed,
  "voice.state": VoiceState,
  "voice.played": Played,
  "voice.speech_loudness": SpeechLoudness,
  "voice.speech_clause": SpeechClause,
  "voice.closed": Closed,
  "conversations.list": ConversationsList,
  "conversations.page": ConversationsPage,
  "conversations.read": ConversationRead,
  "conversations.lines": ConversationLines,
  "conversations.entered": ConversationEntered,
  "call.start": StartCall,
  "call.mute": MuteCall,
  "call.end": EndCall,
  "voice.push_to_talk": PushToTalk,
  "speaker.recognised": SpeakerRecognised,
  "speaker.guest": SpeakerGuest,
  "speaker.wrong_match": ReportWrongMatch,
  "enrolment.submit": Submit,
  "enrolment.done": Done,
  "enrolment.refused": EnrolmentRefused,
  "enrolment.delete": Delete,
  "enrolment.state": EnrolmentState,
  "notifications.delivered": NotificationDelivered,
  "notifications.received": NotificationsReceived,
  "notifications.confirmed": NotificationsConfirmed,
  "notifications.changed": NotificationChanged,
  "notifications.removed": NotificationRemoved,
  "notifications.forwarded": NotificationForwarded,
  "notifications.acted": NotificationActed,
  "notifications.answer_not_sent": NotificationAnswerNotSent,
  "notifications.source_action": SourceActionRequested,
  "notifications.source_started": NotificationSourceStarted,
  "notifications.source_closed": NotificationSourceClosed,
  "notifications.source_action_ended": SourceActionEnded,
  "device_control.command": DeviceCommand,
  "device_control.outcome": DeviceCommandOutcome,
  "layouts.held": LayoutsHeld,
  "layouts.update": LayoutUpdate,
  "character.tag": TagEvent,
  "glance.bars": GlanceBarsChanged,
  "health.ping": Ping,
  "health.pong": Pong,
  "figure_files.assistant_figures": AssistantFigures,
  "help.page_offered": PanelPageOffered,
  "about_you.read": ReadAboutYou,
  "about_you.save_details": SavePersonDetails,
  "about_you.add_fact": AddFact,
  "about_you.change_fact": ChangeFact,
  "about_you.remove_fact": RemoveFact,
  "about_you.changed_meanwhile": AboutYouChangedMeanwhile,
  "about_you.known": AboutYou,
  "admin.refused": AdminRefused,
  "assistants.list": ListAssistants,
  "assistants.listed": AssistantsListed,
  "assistants.get": GetAssistant,
  "assistants.record": AssistantFound,
  "assistants.create": CreateAssistant,
  "assistants.created": AssistantCreated,
  "assistants.change": ChangeAssistant,
  "assistants.changed": AssistantChanged,
  "assistants.remove": RemoveAssistant,
  "assistants.removed": AssistantRemoved,
  "assistants.assign": AssignAssistant,
  "ai_providers.list": ListProviders,
  "ai_providers.listed": ProvidersListed,
  "ai_providers.test": TestProvider,
  "ai_providers.tested": ProviderTested,
  "ai_providers.list_models": ListModels,
  "ai_providers.models_listed": ModelsListed,
  "speech.list_voices": ListVoices,
  "speech.voices_listed": VoicesListed,
  "favourites.list": ListFavourites,
  "favourites.add": AddFavourite,
  "favourites.remove": RemoveFavourite,
  "favourites.listed": FavouritesListed,
  "speech.test_voice": TestVoice,
  "speech.voice_tested": VoiceTested,
  "speech.test_transcription": TestTranscription,
  "speech.transcription_tested": TranscriptionTested,
  "speech.test_wake_word": TestWakeWord,
  "speech.wake_word_tested": WakeWordTested,
  "speech.try_wake_phrase": TryWakePhrase,
  "speech.wake_phrase_tried": WakePhraseTried,
  "setup.speech": SetupSpeech,
  "modules.list": ListModules,
  "modules.listed": ModulesListed,
  "vault.list_names": ListSecretNames,
  "vault.names": SecretNames,
  "vault.set": SetSecret,
  "vault.saved": SecretSaved,
  "vault.remove": RemoveSecret,
  "vault.removed": SecretRemoved,
  "settings.read": ReadSettings,
  "settings.values": SettingsValues,
  "settings.write": WriteSettings,
  "settings.written": SettingsWritten,
  "feedback.list": ListReports,
  "feedback.reports": ReportsListed,
  "feedback.find_report": FindReportOfNotification,
  "feedback.report_found": ReportOfNotification,
  "feedback.preview": PreviewReport,
  "feedback.previewed": ReportPreviewed,
  "feedback.send": SendReport,
  "feedback.sent": ReportSent,
  "feedback.add_pictures": AddReportPictures,
  "feedback.leave_pictures_out": LeaveReportPicturesOut,
  "feedback.set_token": SetGithubToken,
  "feedback.read_token": ReadGithubToken,
  "feedback.remove_token": RemoveGithubToken,
  "feedback.token_state": GithubTokenState,
  "feedback.mark_reported": MarkReportReported,
  "feedback.read_picture": ReadReportPicture,
  "feedback.picture": ReportPictureRead,
  "feedback.set_picture_removed": SetReportPictureRemoved,
  "feedback.edit_text": EditReportText,
  "feedback.remove_attachment": RemoveReportAttachment,
  "feedback.restore_attachment": RestoreReportAttachment,
  "feedback.remove_logs": RemoveReportLogs,
  "feedback.restore_logs": RestoreReportLogs,
  "feedback.edited": ReportEdited,
  "people.get": GetPerson,
  "people.record": PersonFound,
  "people.list_removed": ListRemovedPeople,
  "people.removed_list": RemovedPeopleListed,
  "people.set_role": SetPersonRole,
  "people.set_name": SetPersonName,
  "people.remove": RemovePerson,
  "people.restore": RestorePerson,
  "people.changed": PersonChanged,
  "devices.list": ListDevices,
  "devices.listed": DevicesListed,
  "devices.get": GetDevice,
  "devices.record": DeviceFound,
  "devices.rename": RenameDevice,
  "devices.set_room": SetDeviceRoom,
  "devices.invite_list": ListDeviceInvites,
  "devices.invites": DeviceInvitesListed,
  "rooms.list": ListRooms,
  "rooms.listed": RoomsListed,
  "rooms.rename": RenameRoom,
  "rooms.remove": RemoveRoom,
  "signin.code_issue": IssueSignInCode,
  "signin.code_for_device": IssueSignInCodeForDevice,
  "signin.code_issued": SignInCodeIssued,
  "admin_link.create": CreateAdminLink,
  "admin_link.created": AdminLinkCreated,
  "admin_link.read": ReadAdminLink,
  "admin_link.was_read": AdminLinkRead,
  "lists.household_read": HouseholdListsRead,
  "lists.household": HouseholdLists,
  "lists.household_names_read": HouseholdListNamesRead,
  "lists.household_names": HouseholdListNames,
  "lists.send_targets_read": ListsSendTargetsRead,
  "lists.send_targets": ListsSendTargets,
  "lists.send": ListsSend,
  "lists.share": ListsShare,
  "lists.end_share": ListsEndShare,
  "clipboard.search": ClipboardSearch,
  "clipboard.search_result": ClipboardSearchResult,
  "clipboard.retention_read": ClipboardRetentionRead,
  "clipboard.retention_write": ClipboardRetentionWrite,
  "clipboard.retention": ClipboardRetention,
  "clipboard.device_history_read": ClipboardDeviceHistoryRead,
  "clipboard.device_history": ClipboardDeviceHistory,
  "clipboard.device_paste": ClipboardDevicePaste,
  "clipboard.device_pasted": ClipboardDevicePasted,
  "clipboard.device_write_secret": ClipboardDeviceWriteSecret,
  "clipboard.device_secret_written": ClipboardDeviceSecretWritten,
  "clipboard.device_pin": ClipboardDevicePin,
  "clipboard.device_delete": ClipboardDeviceDelete,
  "clipboard.device_send": ClipboardDeviceSend,
  "clipboard.device_open": ClipboardDeviceOpen,
  "clipboard.device_action_done": ClipboardDeviceActionDone,
  "clipboard.device_save": ClipboardDeviceSave,
  "clipboard.device_saved": ClipboardDeviceSaved,
  "clipboard.device_preview_read": ClipboardDevicePreviewRead,
  "clipboard.device_preview": ClipboardDevicePreview,
  "clipboard.device_arrived": ClipboardDeviceArrived,
  "clipboard.send_targets_read": ClipboardSendTargetsRead,
  "clipboard.send_targets": ClipboardSendTargets,
  "timers.household_read": HouseholdTimersRead,
  "timers.household": HouseholdTimers,
  "timers.pause": TimerPause,
  "timers.resume": TimerResume,
  "timers.extend": TimerExtend,
  "timers.cancel": TimerCancel,
  "timers.restart": TimerRestart,
  "signin.link": SignInLink,
  "email.mailboxes.list": EmailMailboxesList,
  "email.mailboxes": EmailMailboxes,
  "email.mailbox.set": EmailMailboxSet,
  "email.sign_in.try": EmailSignInTry,
  "email.sign_in.tried": EmailSignInTried,
  "email.mailbox.remove": EmailMailboxRemove,
  "email.login_code.get": EmailLoginCodeGet,
  "email.login_code": EmailLoginCode,
  "email.get": EmailGet,
  "email.email": EmailEmail,
  "email.reply_send": EmailReplySend,
  "email.reply_result": EmailReplyResult,
  "email.summarise": EmailSummarise,
  "email.turn_busy": EmailTurnBusy,
  "email.summary_started": EmailSummaryStarted,
  "background_model.get": BackgroundModelGet,
  "background_model.set": BackgroundModelSet,
  "background_model.clear": BackgroundModelClear,
  "background_model": BackgroundModelState,
  "live_information.settings_read": LiveInformationSettingsRead,
  "live_information.settings_write": LiveInformationSettingsWrite,
  "live_information.settings": LiveInformationSettings,
  "live_information.test": LiveInformationTest,
  "live_information.tested": LiveInformationTested,
  "live_information.towns_find": TownsFind,
  "live_information.towns_found": TownsFound,
  "usage_limits.read": UsageLimitsRead,
  "usage_limits.settings_write": UsageLimitsSettingsWrite,
  "usage_limits.state": UsageLimitsState,
  "signin.methods_read": SignInMethodsRead,
  "signin.methods": SignInMethods,
  "signin.google_start": GoogleSignInStart,
  "signin.google_code": GoogleCode,
  "signin.google_check": GoogleSignInCheck,
  "signin.google_cancel": GoogleSignInCancel,
  "signin.google_waiting": GoogleWaiting,
  "signin.google_refused": GoogleRefused,
  "google_accounts.read": GoogleAccountsRead,
  "google_accounts.list": GoogleAccounts,
  "google_accounts.link": GoogleAccountLink,
  "google_accounts.link_check": GoogleAccountLinkCheck,
  "google_accounts.link_cancel": GoogleAccountLinkCancel,
  "google_accounts.unlink": GoogleAccountUnlink,
  "google_sign_in.settings_read": GoogleSettingsRead,
  "google_sign_in.settings_write": GoogleSettingsWrite,
  "google_sign_in.settings": GoogleSettings,
  "google_sign_in.test": GoogleSettingsTest,
  "google_sign_in.tested": GoogleSettingsTested,
  "media.sources.list": MediaSourcesList,
  "media.sources.listed": MediaSourcesListed,
  "media.source.connect": MediaSourceConnect,
  "media.source.connected": MediaSourceConnected,
  "media.source.test": MediaSourceTest,
  "media.source.tested": MediaSourceTested,
  "media.source.remove": MediaSourceRemove,
  "media.source.removed": MediaSourceRemoved,
  "media.find": MediaFind,
  "media.found": MediaFound,
  "media.play": MediaPlay,
  "media.play_ready": MediaPlayReady,
  "media.browse.sources": MediaBrowseSources,
  "media.browse.sources_listed": MediaBrowseSourcesListed,
  "media.browse.artists": MediaBrowseArtists,
  "media.browse.artists_listed": MediaArtistsListed,
  "media.browse.albums": MediaBrowseAlbums,
  "media.browse.albums_listed": MediaAlbumsListed,
  "media.browse.album_tracks": MediaBrowseAlbumTracks,
  "media.browse.album_tracks_listed": MediaAlbumTracksListed,
  "device_copy.identity_read": DeviceIdentityRead,
  "device_copy.identity": DeviceIdentity,
  "device_copy.settings_read": DeviceSettingsRead,
  "device_copy.settings": DeviceSettings,
  "device_copy.settings_save": DeviceSettingsSave,
  "device_copy.settings_saved": DeviceSettingsSaved,
  "device_copy.settings_changed": DeviceSettingsChanged,
  "device_copy.figure_package_changed": DeviceFigurePackageChanged,
  "device_copy.read_failed": DeviceCopyReadFailed,
  "device_copy.save_failed": DeviceCopySaveFailed,
  "device_copy.waiting_registration_save": DeviceWaitingRegistrationSave,
  "device_copy.waiting_registration_read": DeviceWaitingRegistrationRead,
  "device_copy.waiting_registration_forget": DeviceWaitingRegistrationForget,
  "device_copy.waiting_registration": DeviceWaitingRegistration,
  "device_copy.timers_read": DeviceTimersRead,
  "device_copy.timers": DeviceTimers,
  "device_copy.timers_changed": DeviceTimersChanged,
  "device_copy.timer_rings_read": DeviceTimerRingsRead,
  "device_copy.timer_rings": DeviceTimerRings,
  "device_copy.timers_sounding": DeviceTimersSounding,
  "device_copy.lists_read": DeviceListsRead,
  "device_copy.lists": DeviceLists,
  "device_copy.lists_changed": DeviceListsChanged,
  "device_copy.ended_shares_seen": DeviceEndedSharesSeen,
  "device_copy.sync_state_read": DeviceSyncStateRead,
  "device_copy.refused_change_use_mine": DeviceRefusedChangeUseMine,
  "device_copy.refused_change_dismiss": DeviceRefusedChangeDismiss,
  "device_copy.refused_change_settled": DeviceRefusedChangeSettled,
  "device_copy.sync_state": DeviceSyncState,
  "device_copy.sync_state_changed": DeviceSyncStateChanged,
  "device_copy.enrolment_read": DeviceEnrolmentRead,
  "device_copy.enrolment": DeviceEnrolment,
  "device_copy.enrolment_changed": DeviceEnrolmentChanged,
  "device_copy.closed_cards_read": DeviceClosedCardsRead,
  "device_copy.card_close": DeviceCardClose,
  "device_copy.wake_word_card_close": DeviceWakeWordCardClose,
  "device_copy.closed_cards": DeviceClosedCards,
  "device_copy.web_app_listening_read": DeviceWebAppListeningRead,
  "device_copy.web_app_listening_choose": DeviceWebAppListeningChoose,
  "device_copy.web_app_listening": DeviceWebAppListening,
  "device_copy.list_create": DeviceListCreate,
  "device_copy.list_rename": DeviceListRename,
  "device_copy.list_kind_change": DeviceListKindChange,
  "device_copy.list_delete": DeviceListDelete,
  "device_copy.list_item_add": DeviceListItemAdd,
  "device_copy.list_item_change": DeviceListItemChange,
  "device_copy.list_item_remove": DeviceListItemRemove,
  "device_copy.list_make_private": DeviceListMakePrivate,
  "device_copy.list_share": DeviceListShare,
  "device_copy.list_saved": DeviceListSaved,
  "device_copy.timer_set": DeviceTimerSet,
  "device_copy.timer_pause": DeviceTimerPause,
  "device_copy.timer_resume": DeviceTimerResume,
  "device_copy.timer_extend": DeviceTimerExtend,
  "device_copy.timer_cancel": DeviceTimerCancel,
  "device_copy.timer_restart": DeviceTimerRestart,
  "device_copy.timer_change": DeviceTimerChange,
  "device_copy.timer_stop": DeviceTimerStop,
  "device_copy.timer_snooze": DeviceTimerSnooze,
  "device_copy.timer_saved": DeviceTimerSaved,
  "device_copy.layout_read": DeviceLayoutRead,
  "device_copy.layout": DeviceLayout,
  "device_copy.layouts_changed": DeviceLayoutsChanged,
  "device_copy.notifications_read": DeviceNotificationsRead,
  "device_copy.notifications": DeviceNotifications,
  "device_copy.people_read": DevicePeopleRead,
  "device_copy.people": DevicePeople,
  "device_copy.people_changed": DevicePeopleChanged,
  "device_copy.person_photo_read": DevicePersonPhotoRead,
  "device_copy.person_photo": DevicePersonPhoto,
  "device_copy.figure_package_read": DeviceFigurePackageRead,
  "device_copy.figure_package": DeviceFigurePackage,
  "device_copy.wallpaper_read": DeviceWallpaperRead,
  "device_copy.wallpaper": DeviceWallpaper,
  "device_copy.wallpaper_changed": DeviceWallpaperChanged,
  "device_copy.wallpaper_picture_read": DeviceWallpaperPictureRead,
  "device_copy.wallpaper_picture": DeviceWallpaperPictureBytes,
  "device_copy.room_light_reading_save": DeviceRoomLightReadingSave,
  "device_copy.room_light_readings_read": DeviceRoomLightReadingsRead,
  "device_copy.room_light_readings": DeviceRoomLightReadings,
  "logs.list_timelines": ListRequestTimelines,
  "logs.timelines": RequestTimelinesListed,
  "logs.list_summoning": ListSummoningDecisions,
  "logs.summoning": SummoningDecisionsListed,
  "logs.list_setting_changes": ListSettingChanges,
  "logs.setting_changes": SettingChangesListed,
  "logs.undo_setting_change": UndoSettingChange,
  "logs.setting_change_undone": SettingChangeUndone,
  "logs.list_admin_access": ListAdminAccess,
  "logs.admin_access": AdminAccessListed,
  "wallpapers.galleries_read": WallpaperGalleriesRead,
  "wallpapers.galleries": WallpaperGalleries,
  "wallpapers.gallery_save": WallpaperGallerySave,
  "wallpapers.gallery_saved": WallpaperGallerySaved,
  "wallpapers.gallery_remove": WallpaperGalleryRemove,
  "wallpapers.gallery_removed": WallpaperGalleryRemoved,
  "wallpapers.picture_remove": WallpaperPictureRemove,
  "wallpapers.picture_removed": WallpaperPictureRemoved,
  "wallpapers.pictures_reorder": WallpaperPicturesReorder,
  "wallpapers.pictures_reordered": WallpaperPicturesReordered,
  "wallpapers.assign": WallpaperAssign,
  "wallpapers.assigned": WallpaperAssigned,
  "vendor_tools.list": VendorToolsList,
  "vendor_tools.states": VendorToolsStates,
  "vendor_tools.install": VendorToolInstall,
  "vendor_tools.update": VendorToolUpdate,
  "vendor_tools.sign_in": VendorToolSignIn,
  "vendor_tools.sign_in_code": VendorToolSignInCode,
  "vendor_tools.sign_in_cancel": VendorToolSignInCancel,
  "vendor_tools.state": VendorToolStateChanged,
  "vendor_tools.refused": VendorToolRefused,
  "update.database_copies.list": DatabaseCopiesList,
  "update.database_copies": DatabaseCopies,
  "update.database_copies.remove": DatabaseCopyRemove,
  "update.copy_removal.get": CopyRemovalGet,
  "update.copy_removal.set": CopyRemovalSet,
  "update.copy_removal": CopyRemoval,
  "update.refused": UpdateRefused,
  "models.list": ModelsList,
  "models.download": ModelsDownload,
  "models.states": ModelsStates,
  "feedback.file": FileFeedback,
  "feedback.filed": FeedbackFiled,
  "feedback.refused": FeedbackRefused,
  "feedback.describe_device": DescribeReportDevice,
  "feedback.device_described": ReportDeviceDescribed,
  "feedback.reports_changed": ReportsChanged,
  "device_copy.feedback_file": DeviceFeedbackFile,
  "device_copy.feedback_outcome": DeviceFeedbackOutcome,
  "a2ui.card": ComposedCard,
  "a2ui.answer": CardAnswer,
  "a2ui.entered": CardEntered,
  "a2ui.answer_result": CardAnswerResult,
  "a2ui.values": CardValues,
  "a2ui.values_result": CardValuesResult,
};

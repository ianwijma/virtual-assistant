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

export type ListId = string;

export type ChangeId = string;

export type Credential = string;

export type LogId = "household" | { "person": PersonId };

export type Seq = number;

export type Version = number;

export type Timestamp = number;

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
idle_screen?: boolean, };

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
capabilities: Capabilities, };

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
person?: PersonId, };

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

export type ConnectFailed = { 
/**
 * Why, in words for a log or a detail line.
 */
reason: string, };

export type PageLocation = { 
/**
 * The place, in the UI's own words, for example `setup/ai_provider`.
 */
location: string, };

export type ForgetSignIn = Record<string, never>;

export type DeviceKind = "personal" | "household";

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

export type Register = { 
/**
 * Whether the device is personal or household.
 */
kind: DeviceKind, 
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
capabilities: Capabilities, };

export type WaitingForApproval = Record<string, never>;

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
person?: PersonId, };

export type RefusedReason = "wrong" | "expired" | "too_many_tries" | "not_approved";

export type Refused = { 
/**
 * Why it was refused.
 */
reason: RefusedReason, };

export type MailSecurity = "tls" | "start_tls" | "none";

export type SetupNeeded = { 
/**
 * Whether the mail account is already saved.
 */
mail_account_set: boolean, };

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
household_name: string, };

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
api_key: string, };

export type SetupSaved = Record<string, never>;

export type SetupRefusedReason = "already_set_up" | "mail_failed" | "admin_not_signed_in" | "provider_not_supported" | "api_key_missing" | "vault_failed";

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
 * What the person may do.
 */
role: Role, };

export type PeopleListed = { 
/**
 * The people, oldest first.
 */
people: Array<ListedPerson>, };

export type ListWaitingDevices = Record<string, never>;

export type WaitingDevice = { 
/**
 * The id of the device.
 */
device: DeviceId, 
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
capabilities: Capabilities, };

export type WaitingDevices = { 
/**
 * The waiting devices.
 */
devices: Array<WaitingDevice>, };

export type ApproveDevice = { 
/**
 * The device to approve.
 */
device: DeviceId, };

export type RevokeDevice = { 
/**
 * The device to remove.
 */
device: DeviceId, };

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
name: string, };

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
version: Version, };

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
text: string, };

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
done: boolean, };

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
 * The conversation is about to end.
 */
winding_down?: boolean, 
/**
 * A notification has arrived.
 */
notification_arrived?: boolean, };

export type Closed = Record<string, never>;

export type NotificationId = string;

export type NotificationOwner = { "type": "person", 
/**
 * The person.
 */
person: PersonId, } | { "type": "household" };

export type NotificationKind = "notification" | "reminder" | "approval" | "question" | "timer" | "refused_change" | "voice_match_report";

export type Section = "needs_attention" | "being_worked_on" | "settled";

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
source_key: string, };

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
waiting_for_source: boolean, };

export type NotificationAction = { "type": "open" } | { "type": "open_on_source" } | { "type": "acknowledge" } | { "type": "reply", 
/**
 * The reply.
 */
text: string, } | { "type": "snooze", 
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
 * How it reaches this device.
 */
arrival: Arrival, 
/**
 * When set, title and body are empty: a household device may only say who it is for.
 */
owner_only: boolean, };

export type NotificationChanged = { 
/**
 * The notification as it is now.
 */
notification: Notification, };

export type NotificationRemoved = { 
/**
 * The notification that is gone.
 */
notification_id: NotificationId, };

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
needs_answer: boolean, };

export type NotificationActed = { 
/**
 * The notification.
 */
notification_id: NotificationId, 
/**
 * What was done.
 */
action: NotificationAction, };

export type SourceActionRequested = { 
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

export type TagEvent = { 
/**
 * The tag's name, such as `smile`, `listen` or `pause`.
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
at_ms: number, } | { "kind": "after_answer" };

export type NotificationId = string;

export type NotificationOwner = { "type": "person", 
/**
 * The person.
 */
person: PersonId, } | { "type": "household" };

export type NotificationKind = "notification" | "reminder" | "approval" | "question" | "timer" | "refused_change" | "voice_match_report";

export type Section = "needs_attention" | "being_worked_on" | "settled";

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
source_key: string, };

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
waiting_for_source: boolean, };

export type NotificationAction = { "type": "open" } | { "type": "open_on_source" } | { "type": "acknowledge" } | { "type": "reply", 
/**
 * The reply.
 */
text: string, } | { "type": "snooze", 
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
 * How it reaches this device.
 */
arrival: Arrival, 
/**
 * When set, title and body are empty: a household device may only say who it is for.
 */
owner_only: boolean, };

export type NotificationChanged = { 
/**
 * The notification as it is now.
 */
notification: Notification, };

export type NotificationRemoved = { 
/**
 * The notification that is gone.
 */
notification_id: NotificationId, };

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
needs_answer: boolean, };

export type NotificationActed = { 
/**
 * The notification.
 */
notification_id: NotificationId, 
/**
 * What was done.
 */
action: NotificationAction, };

export type SourceActionRequested = { 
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

export type Ping = Record<string, never>;

export type Pong = Record<string, never>;

export type AudioFrame = { 
/**
 * The samples. A full frame has `FRAME_SAMPLES` of them.
 */
samples: Array<number>, };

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

/** The body of every message, by its `type`. */
export type Messages = {
  "session.hello": Hello,
  "session.welcome": Welcome,
  "session.update_needed": UpdateNeeded,
  "session.capabilities": CapabilitiesChanged,
  "session.connect": Connect,
  "session.connect_failed": ConnectFailed,
  "session.page_location": PageLocation,
  "session.forget_sign_in": ForgetSignIn,
  "signin.email": SignInEmail,
  "signin.code_sent": CodeSent,
  "signin.code": SignInCode,
  "signin.accepted": SignInAccepted,
  "signin.invite": SignInInvite,
  "signin.register": Register,
  "signin.waiting": WaitingForApproval,
  "signin.granted": Granted,
  "signin.refused": Refused,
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
  "devices.list_waiting": ListWaitingDevices,
  "devices.waiting_list": WaitingDevices,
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
  "sync.read_to": ReadTo,
  "voice.typed": Typed,
  "voice.text": VoiceText,
  "voice.state": VoiceState,
  "voice.closed": Closed,
  "notifications.delivered": NotificationDelivered,
  "notifications.changed": NotificationChanged,
  "notifications.removed": NotificationRemoved,
  "notifications.forwarded": NotificationForwarded,
  "notifications.acted": NotificationActed,
  "notifications.source_action": SourceActionRequested,
  "character.tag": TagEvent,
  "notifications.delivered": NotificationDelivered,
  "notifications.changed": NotificationChanged,
  "notifications.removed": NotificationRemoved,
  "notifications.forwarded": NotificationForwarded,
  "notifications.acted": NotificationActed,
  "notifications.source_action": SourceActionRequested,
  "health.ping": Ping,
  "health.pong": Pong,
};

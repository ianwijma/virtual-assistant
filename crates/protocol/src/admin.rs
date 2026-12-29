//! What an admin (or a person, for their own things) does in the admin panel:
//! assistants, AI providers, speech, modules, the vault, settings, feedback,
//! people, devices, rooms, sign-in codes and the quick link.
//!
//! A refusal for lack of rights is `permission.denied`. Any other failure is
//! `admin.refused`. A person's photo is not a message: it goes over HTTP.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::audio::AudioFrame;
use crate::envelope::Message;
use crate::feedback::FeedbackKind;
use crate::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use crate::notifications::NotificationId;
use crate::people::Role;
use crate::rooms::RoomId;
use crate::session::Capabilities;
use crate::signin::{DeviceForm, DeviceKind};

// ---------------------------------------------------------------------------
// Shared types.
// ---------------------------------------------------------------------------

/// Whose an assistant is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum AssistantOwner {
    /// The whole household's.
    Household,
    /// One person's.
    Person {
        /// The person.
        person: PersonId,
    },
}

/// The devices an assistant is on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum DeviceChoice {
    /// Every device, also devices that are added later.
    All,
    /// Only these devices.
    Chosen {
        /// The devices.
        devices: Vec<DeviceId>,
    },
}

/// The modules an assistant has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum ModuleChoice {
    /// Every module, also modules that are added later.
    All,
    /// Only these modules.
    Named {
        /// The names of the modules.
        module_names: Vec<String>,
    },
}

/// One wake phrase of an assistant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WakePhrase {
    /// The ways to spell the phrase: the phrase as the household typed it
    /// first, then its other spellings.
    pub spellings: Vec<String>,
}

/// The figure of an assistant and the choice made for each of its options.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FigureChoice {
    /// The figure, for example `axolotl`.
    pub figure_id: String,
    /// The choice made for each option: option name to choice name.
    pub choices: BTreeMap<String, String>,
}

/// How a voice of ElevenLabs is to speak.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ElevenLabsVoice {
    /// The model, for example `eleven_v4_turbo`.
    pub model_name: String,
    /// How steady the voice is, from 0 (lively) to 100 (always the same).
    /// Absent while nobody has set it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stability_percent: Option<u8>,
    /// How close it stays to the original voice, from 0 to 100. Absent while
    /// nobody has set it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub similarity_percent: Option<u8>,
}

/// What an admin (or the owner) fills in to make or change an assistant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AssistantDraft {
    /// The name of the assistant.
    pub name: String,
    /// The language it speaks, for example `en`.
    pub language: String,
    /// It serves guests.
    pub serves_guests: bool,
    /// Whose it is.
    pub owner: AssistantOwner,
    /// A person's own assistant also answers the rest of the household.
    pub shared_with_household: bool,
    /// The assistant's personality and purpose, part of its instructions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub personality: Option<String>,
    /// How it talks, in its instructions. Absent: as the household chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub way_of_talking: Option<String>,
    /// The AI provider, for example `openrouter`.
    pub provider_name: String,
    /// The model at that provider.
    pub model_name: String,
    /// The modules it has.
    pub modules: ModuleChoice,
    /// The phrases that wake it, in order.
    pub wake_phrases: Vec<WakePhrase>,
    /// The text-to-speech voice. Absent means the household's default voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub voice_id: Option<String>,
    /// The figure. Absent means no figure: a sound wave is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub figure: Option<FigureChoice>,
    /// The devices it is on.
    pub devices: DeviceChoice,
    /// How long, in milliseconds, it listens after its wake word. Absent
    /// means the default of 8 seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub listen_after_wake_ms: Option<u32>,
    /// How strict it is in recognising a voice: the lowest similarity that
    /// counts as a match, from 40 to 100. Absent keeps what is stored; a new
    /// assistant then uses the default of 60. Only an admin sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub strictness_percent: Option<u8>,
    /// How it speaks with a voice of ElevenLabs. Absent keeps what is stored.
    /// Only an admin sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub elevenlabs_voice: Option<ElevenLabsVoice>,
}

/// An assistant, as the server keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AssistantRecord {
    /// The assistant's id.
    pub assistant: AssistantId,
    /// The name of the assistant.
    pub name: String,
    /// The language it speaks, for example `en`.
    pub language: String,
    /// It serves guests.
    pub serves_guests: bool,
    /// Whose it is.
    pub owner: AssistantOwner,
    /// A person's own assistant also answers the rest of the household.
    pub shared_with_household: bool,
    /// The assistant's personality and purpose, part of its instructions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub personality: Option<String>,
    /// How it talks, in its instructions. Absent: as the household chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub way_of_talking: Option<String>,
    /// The AI provider, for example `openrouter`.
    pub provider_name: String,
    /// The model at that provider.
    pub model_name: String,
    /// The modules it has.
    pub modules: ModuleChoice,
    /// The phrases that wake it, in order.
    pub wake_phrases: Vec<WakePhrase>,
    /// The text-to-speech voice. Absent means the household's default voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub voice_id: Option<String>,
    /// The figure. Absent means no figure: a sound wave is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub figure: Option<FigureChoice>,
    /// The devices it is on.
    pub devices: DeviceChoice,
    /// How long, in milliseconds, it listens after its wake word. Absent
    /// means no stored row: the default of 8 seconds applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub listen_after_wake_ms: Option<u32>,
    /// How strict it is in recognising a voice: the lowest similarity that
    /// counts as a match, from 40 to 100. Absent means no stored row: the
    /// default of 60 applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub strictness_percent: Option<u8>,
    /// How it speaks with a voice of ElevenLabs. Absent means no stored row:
    /// the default model, and the voice's own settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub elevenlabs_voice: Option<ElevenLabsVoice>,
}

/// Whose settings are read or written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum SettingOwner {
    /// The household's.
    Household,
    /// One person's.
    Person {
        /// The person.
        person: PersonId,
    },
    /// One device's.
    Device {
        /// The device.
        device: DeviceId,
    },
}

/// One setting and its value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SettingValue {
    /// The key of the setting.
    pub setting_key: String,
    /// The value, as JSON.
    #[ts(type = "unknown")]
    pub value: serde_json::Value,
}

/// One device, as the admin panel lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListedDevice {
    /// The id of the device.
    pub device: DeviceId,
    /// The name of the device.
    pub name: String,
    /// Whether the device is a person's or the household's.
    pub kind: DeviceKind,
    /// Whether it is a phone, a tablet or a desktop. Absent when it never said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub form: Option<DeviceForm>,
    /// The person the device belongs to. Absent for a household device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person: Option<PersonId>,
    /// The name of the room the device is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room_name: Option<String>,
    /// When the device was registered.
    pub registered_at: Timestamp,
    /// The device was removed and its credential cancelled.
    pub revoked: bool,
    /// The device is connected now.
    pub connected: bool,
}

/// One person of the household, with everything the admin panel shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PersonRecord {
    /// The id of the person.
    pub person: PersonId,
    /// The email address of the person.
    pub email: String,
    /// The person's name, when one is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// What the person may do.
    pub role: Role,
    /// The person is removed.
    pub removed: bool,
    /// The person has a photo. Clients fetch it with `GET /people/{person_id}/photo`.
    pub has_photo: bool,
    /// The devices of the person.
    pub devices: Vec<DeviceId>,
    /// How many things the assistants know about the person. What they are is on the
    /// person's own page "About you" only.
    pub known_things_count: u32,
}

/// A device invite, as the admin panel lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListedInvite {
    /// The invite code.
    pub code: String,
    /// How many devices may use the invite. Unlimited when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub max_devices: Option<u32>,
    /// How many devices were added with it.
    pub devices_added: u32,
    /// Until when the invite works. Unlimited when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub valid_until: Option<Timestamp>,
    /// The person who made the invite.
    pub created_by: PersonId,
}

/// One module the server knows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListedModule {
    /// The name of the module.
    pub module_name: String,
}

/// Where an AI provider stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProviderState {
    /// It needs an API key and the vault has none.
    NotSetUp,
    /// A key is stored, or it needs none.
    Ready,
    /// The last test failed.
    Failing,
}

/// One AI provider the server can run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListedProvider {
    /// The name of the provider, for example `openrouter`.
    pub provider_name: String,
    /// The provider needs an API key.
    pub needs_key: bool,
    /// Where the provider stands.
    pub state: ProviderState,
}

/// Where a report is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackStatus {
    /// Filed, and not yet sent on by an admin.
    WaitingForReview,
    /// The issue is being created now.
    Sending,
    /// Sent to GitHub, exactly once.
    Sent,
}

/// One feedback report, as the admin panel lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListedReport {
    /// The key of the report.
    pub report_key: String,
    /// What kind of report it is.
    pub kind: FeedbackKind,
    /// The title.
    pub title: String,
    /// The name shown in the issue.
    pub filed_by_name: String,
    /// When it was filed.
    pub filed_at: Timestamp,
    /// Where it is in its life.
    pub status: FeedbackStatus,
    /// It is sent, but its pictures could not be put into the issue.
    pub is_missing_pictures: bool,
}

// ---------------------------------------------------------------------------
// Refusal.
// ---------------------------------------------------------------------------

/// Why an admin message was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AdminRefusedReason {
    /// There is no such assistant, person, device, report or secret.
    NotFound,
    /// This would leave the household without an admin.
    LastAdmin,
    /// This would leave the household without an assistant.
    LastAssistant,
    /// An admin may not do this to themselves.
    NotToYourself,
    /// A value is not allowed, for example an unknown provider or module.
    InvalidValue,
    /// The report is already sent, or is being sent.
    AlreadySent,
    /// The report or the repository changed after the preview was looked at.
    ReportChanged,
    /// Pictures were added to the wallpaper gallery or removed from it meanwhile: the
    /// order sent does not hold exactly the pictures it has now.
    GalleryChanged,
    /// The admin has not stored a GitHub token.
    NoGitHubToken,
    /// GitHub does not know the token, or it has expired. It is not stored.
    TokenNotAccepted,
    /// The token may not create issues. It is not stored.
    TokenLacksRight,
    /// The issue was not created, or the provider could not be reached.
    ServiceFailed,
    /// The link or code is not valid, or is used or expired.
    LinkNotValid,
}

/// Server to device: an admin message was refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AdminRefused {
    /// Why it was refused.
    pub reason: AdminRefusedReason,
    /// More about the failure, when there is something to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
}

impl Message for AdminRefused {
    const TYPE: &'static str = "admin.refused";
}

// ---------------------------------------------------------------------------
// Assistants.
// ---------------------------------------------------------------------------

/// Device to server: the assistants the sender may see.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListAssistants {}

impl Message for ListAssistants {
    const TYPE: &'static str = "assistants.list";
}

/// Server to device: the assistants. Answers `assistants.list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AssistantsListed {
    /// The assistants.
    pub assistants: Vec<AssistantRecord>,
    /// The cloud voice company of the household's voice, which speaks for every
    /// assistant without a voice of its own. Absent when that voice runs on the
    /// server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub household_voice_company: Option<String>,
}

impl Message for AssistantsListed {
    const TYPE: &'static str = "assistants.listed";
}

/// Device to server: one assistant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GetAssistant {
    /// The assistant.
    pub assistant: AssistantId,
}

impl Message for GetAssistant {
    const TYPE: &'static str = "assistants.get";
}

/// Server to device: one assistant. Answers `assistants.get`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AssistantFound {
    /// The assistant.
    pub assistant: AssistantRecord,
}

impl Message for AssistantFound {
    const TYPE: &'static str = "assistants.record";
}

/// Device to server: make an assistant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct CreateAssistant {
    /// What the assistant is like.
    pub draft: AssistantDraft,
}

impl Message for CreateAssistant {
    const TYPE: &'static str = "assistants.create";
}

/// Server to device: the assistant was made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AssistantCreated {
    /// The new assistant.
    pub assistant: AssistantRecord,
}

impl Message for AssistantCreated {
    const TYPE: &'static str = "assistants.created";
}

/// Device to server: replace everything an assistant is set to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ChangeAssistant {
    /// The assistant to change.
    pub assistant: AssistantId,
    /// What it is like from now on.
    pub draft: AssistantDraft,
}

impl Message for ChangeAssistant {
    const TYPE: &'static str = "assistants.change";
}

/// Server to device: the assistant was changed. Answers `assistants.change`
/// and `assistants.assign`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AssistantChanged {
    /// The assistant as it is now.
    pub assistant: AssistantRecord,
}

impl Message for AssistantChanged {
    const TYPE: &'static str = "assistants.changed";
}

/// Device to server: remove an assistant. The last assistant is refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemoveAssistant {
    /// The assistant to remove.
    pub assistant: AssistantId,
}

impl Message for RemoveAssistant {
    const TYPE: &'static str = "assistants.remove";
}

/// Server to device: the assistant was removed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct AssistantRemoved {}

impl Message for AssistantRemoved {
    const TYPE: &'static str = "assistants.removed";
}

/// Device to server: give an assistant to a person or the household, and put
/// it on devices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AssignAssistant {
    /// The assistant.
    pub assistant: AssistantId,
    /// Whose it is from now on.
    pub owner: AssistantOwner,
    /// The devices it is on from now on.
    pub devices: DeviceChoice,
}

impl Message for AssignAssistant {
    const TYPE: &'static str = "assistants.assign";
}

// ---------------------------------------------------------------------------
// AI providers.
// ---------------------------------------------------------------------------

/// Device to server: the AI providers the server can run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListProviders {}

impl Message for ListProviders {
    const TYPE: &'static str = "ai_providers.list";
}

/// Server to device: the AI providers. Answers `ai_providers.list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ProvidersListed {
    /// The providers.
    pub providers: Vec<ListedProvider>,
}

impl Message for ProvidersListed {
    const TYPE: &'static str = "ai_providers.listed";
}

/// Device to server: try a model with a one-token chat call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct TestProvider {
    /// The provider to try.
    pub provider_name: String,
    /// The model to try.
    pub model_name: String,
}

impl Message for TestProvider {
    const TYPE: &'static str = "ai_providers.test";
}

/// Server to device: the result of the test.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ProviderTested {
    /// The model answered.
    pub works: bool,
    /// What went wrong, when it did not work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
}

impl Message for ProviderTested {
    const TYPE: &'static str = "ai_providers.tested";
}

/// Device to server: the models of one AI provider.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ListModels {
    /// The provider.
    pub provider_name: String,
}

impl Message for ListModels {
    const TYPE: &'static str = "ai_providers.list_models";
}

/// One model of an AI provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListedModel {
    /// The name the provider knows the model by, which an assistant's record
    /// holds, for example `openai/gpt-4o-mini`.
    pub model_name: String,
    /// The name to show. The same as `model_name` when the provider gives no
    /// other.
    pub display_name: String,
    /// The person who asked starred it.
    pub favourite: bool,
}

/// Server to device: the models. Answers `ai_providers.list_models`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ModelsListed {
    /// The provider.
    pub provider_name: String,
    /// The models, in the provider's order.
    pub models: Vec<ListedModel>,
}

impl Message for ModelsListed {
    const TYPE: &'static str = "ai_providers.models_listed";
}

// ---------------------------------------------------------------------------
// Speech.
// ---------------------------------------------------------------------------

/// Device to server: the voices an admin can choose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListVoices {}

impl Message for ListVoices {
    const TYPE: &'static str = "speech.list_voices";
}

/// One voice an admin can choose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListedVoice {
    /// The id of the voice, which an assistant's record holds.
    pub voice_id: String,
    /// The name to show.
    pub name: String,
    /// The speech provider the voice belongs to.
    pub provider_name: String,
    /// The language it speaks, for example `en`.
    pub language: String,
    /// The voice can be used now. A voice in the cloud is always installed.
    pub installed: bool,
    /// How many bytes the download is. Absent when the voice is installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub download_bytes: Option<u64>,
    /// The person who asked starred it.
    pub favourite: bool,
}

/// Whether the voices of a cloud voice company can be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CloudVoiceState {
    /// The vault holds no key for it.
    NotSetUp,
    /// The server is asking the company for its voices. Ask again in a moment.
    Loading,
    /// Its voices are listed.
    Ready,
    /// The company refuses the key.
    KeyRefused,
    /// The company cannot be reached now. The voices listed before stay.
    Unreachable,
}

/// A company whose voices run in the cloud: what is spoken is sent to it as text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CloudVoiceProvider {
    /// The provider's name, as in [`ListedVoice::provider_name`].
    pub provider_name: String,
    /// The name its key has in the vault.
    pub key_secret_name: String,
    /// Whether its voices can be used.
    pub state: CloudVoiceState,
}

/// A company that can write down what is said to an assistant: the sound is sent to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CloudTranscriptionProvider {
    /// The provider's name, as in the setting `speech_to_text_provider`.
    pub provider_name: String,
    /// The name its key has in the vault.
    pub key_secret_name: String,
    /// The vault holds a key for it.
    pub has_key: bool,
}

/// Server to device: the voices. Answers `speech.list_voices`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct VoicesListed {
    /// The voices. Empty while the server has none.
    pub voices: Vec<ListedVoice>,
    /// The cloud voice companies the server knows.
    pub cloud_providers: Vec<CloudVoiceProvider>,
    /// The companies that can write down speech.
    pub transcription_providers: Vec<CloudTranscriptionProvider>,
    /// How Parakeet on this server is doing, while it is the saved choice for speech to text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parakeet: Option<ParakeetState>,
}

/// Whether Parakeet, the larger speech to text model of the server, can be used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParakeetState {
    /// It writes down the requests.
    Ready,
    /// It is not downloaded, or still loading.
    NotReady,
    /// It cannot be loaded.
    Failed {
        /// Why, written for the admin.
        reason: String,
    },
}

impl Message for VoicesListed {
    const TYPE: &'static str = "speech.voices_listed";
}

/// Device to server: speak a sentence with a voice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct TestVoice {
    /// The voice.
    pub voice_id: String,
    /// The language of the sentence, for example `en`.
    pub language: String,
    /// The sentence. A fixed sentence when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sentence: Option<String>,
    /// How a voice of ElevenLabs is to speak it. Absent: as it does by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub elevenlabs_voice: Option<ElevenLabsVoice>,
}

impl Message for TestVoice {
    const TYPE: &'static str = "speech.test_voice";
}

/// Server to device: the sentence, spoken. Answers `speech.test_voice`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct VoiceTested {
    /// The sound, in order.
    pub frames: Vec<AudioFrame>,
}

impl Message for VoiceTested {
    const TYPE: &'static str = "speech.voice_tested";
}

/// Device to server: write down what the admin just said, with the household's speech to
/// text. The sound is not kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct TestTranscription {
    /// The language of the sound, for example `en`.
    pub language: String,
    /// What was said, in microphone frames, in order.
    pub frames: Vec<AudioFrame>,
}

impl Message for TestTranscription {
    const TYPE: &'static str = "speech.test_transcription";
}

/// Server to device: what was heard. Answers `speech.test_transcription`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct TranscriptionTested {
    /// The words. Empty when no speech was heard.
    pub transcript: String,
}

impl Message for TranscriptionTested {
    const TYPE: &'static str = "speech.transcription_tested";
}

/// Device to server: would what the admin just said wake an assistant? The sound is not
/// kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct TestWakeWord {
    /// The language of the sound, for example `en`.
    pub language: String,
    /// What was said, in microphone frames, in order.
    pub frames: Vec<AudioFrame>,
    /// The lowest score that wakes, from 0 to 1, as on the page: it may not be saved yet.
    pub needed_score: f32,
}

impl Message for TestWakeWord {
    const TYPE: &'static str = "speech.test_wake_word";
}

/// Server to device: how close it was. Answers `speech.test_wake_word`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WakeWordTested {
    /// The words that were heard. Empty when no speech was heard.
    pub transcript: String,
    /// The wake phrase of an assistant that came closest. Absent when nothing was heard, or
    /// no assistant has a wake phrase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub closest: Option<ClosestWakePhrase>,
}

impl Message for WakeWordTested {
    const TYPE: &'static str = "speech.wake_word_tested";
}

/// How close what was said came to a wake phrase.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ClosestWakePhrase {
    /// The phrase, as the household typed it.
    pub phrase: String,
    /// How alike it was, from 0 to 1.
    pub score: f32,
    /// It would have woken the assistant.
    pub wakes: bool,
}

/// Device to server: say a wake phrase with the household's voice and see how the server's
/// speech to text writes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct TryWakePhrase {
    /// The phrase, as typed.
    pub phrase: String,
    /// The language, for example `en`.
    pub language: String,
}

impl Message for TryWakePhrase {
    const TYPE: &'static str = "speech.try_wake_phrase";
}

/// Server to device: how the phrase was written. Answers `speech.try_wake_phrase`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WakePhraseTried {
    /// The spellings it was heard as that would not wake the assistant. Each can be added as
    /// another spelling. Empty when the phrase was understood each time.
    pub suggested_spellings: Vec<String>,
}

impl Message for WakePhraseTried {
    const TYPE: &'static str = "speech.wake_phrase_tried";
}

/// Device to server: the speech step of the first-run set-up. Answered with
/// `setup.saved` or `setup.refused`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetupSpeech {
    /// The speech to text provider, for example `local`.
    pub speech_to_text_provider: String,
    /// The text to speech provider, for example `local`.
    pub text_to_speech_provider: String,
    /// The language, for example `en`.
    pub language: String,
    /// The voice.
    pub voice: String,
}

impl Message for SetupSpeech {
    const TYPE: &'static str = "setup.speech";
}

// ---------------------------------------------------------------------------
// Modules.
// ---------------------------------------------------------------------------

/// Device to server: the modules the server knows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListModules {}

impl Message for ListModules {
    const TYPE: &'static str = "modules.list";
}

/// Server to device: the modules. Answers `modules.list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ModulesListed {
    /// The modules.
    pub modules: Vec<ListedModule>,
}

impl Message for ModulesListed {
    const TYPE: &'static str = "modules.listed";
}

// ---------------------------------------------------------------------------
// Vault. No reply carries a secret's value.
// ---------------------------------------------------------------------------

/// Device to server: the names of the stored secrets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListSecretNames {}

impl Message for ListSecretNames {
    const TYPE: &'static str = "vault.list_names";
}

/// Server to device: the names of the stored secrets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SecretNames {
    /// The names, never the values.
    pub secret_names: Vec<String>,
}

impl Message for SecretNames {
    const TYPE: &'static str = "vault.names";
}

/// Device to server: store a secret, or replace it.
#[derive(Clone, Serialize, Deserialize, TS)]
pub struct SetSecret {
    /// The name of the secret.
    pub secret_name: String,
    /// The value of the secret.
    pub secret_value: String,
}

impl std::fmt::Debug for SetSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetSecret")
            .field("secret_name", &self.secret_name)
            .field("secret_value", &"..")
            .finish()
    }
}

impl Message for SetSecret {
    const TYPE: &'static str = "vault.set";
}

/// Server to device: the secret is stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct SecretSaved {}

impl Message for SecretSaved {
    const TYPE: &'static str = "vault.saved";
}

/// Device to server: remove a secret.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemoveSecret {
    /// The name of the secret.
    pub secret_name: String,
}

impl Message for RemoveSecret {
    const TYPE: &'static str = "vault.remove";
}

/// Server to device: the secret is removed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SecretRemoved {
    /// There was such a secret.
    pub was_stored: bool,
}

impl Message for SecretRemoved {
    const TYPE: &'static str = "vault.removed";
}

// ---------------------------------------------------------------------------
// Settings.
// ---------------------------------------------------------------------------

/// Device to server: read settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ReadSettings {
    /// Whose settings.
    pub owner: SettingOwner,
    /// Only these keys. Every setting when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub setting_keys: Option<Vec<String>>,
}

impl Message for ReadSettings {
    const TYPE: &'static str = "settings.read";
}

/// Server to device: the settings. Answers `settings.read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SettingsValues {
    /// Whose settings.
    pub owner: SettingOwner,
    /// The values.
    pub values: Vec<SettingValue>,
}

impl Message for SettingsValues {
    const TYPE: &'static str = "settings.values";
}

/// Device to server: write settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WriteSettings {
    /// Whose settings.
    pub owner: SettingOwner,
    /// The values to write.
    pub values: Vec<SettingValue>,
}

impl Message for WriteSettings {
    const TYPE: &'static str = "settings.write";
}

/// Server to device: the settings were written. Answers `settings.write`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SettingsWritten {
    /// The keys the sender may not write. The rest were written.
    pub denied: Vec<String>,
}

impl Message for SettingsWritten {
    const TYPE: &'static str = "settings.written";
}

// ---------------------------------------------------------------------------
// Feedback.
// ---------------------------------------------------------------------------

/// Device to server: the feedback reports.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListReports {}

impl Message for ListReports {
    const TYPE: &'static str = "feedback.list";
}

/// Server to device: the reports. Answers `feedback.list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ReportsListed {
    /// The reports.
    pub reports: Vec<ListedReport>,
}

impl Message for ReportsListed {
    const TYPE: &'static str = "feedback.reports";
}

/// Device to server: which report a notification is about. For a notification that
/// was touched in the list of the device itself, which holds no more than its id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct FindReportOfNotification {
    /// The notification.
    pub notification_id: NotificationId,
}

impl Message for FindReportOfNotification {
    const TYPE: &'static str = "feedback.find_report";
}

/// Server to device: the report. Answers `feedback.find_report`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ReportOfNotification {
    /// The report's key. None for a notification that is about no report, or is
    /// gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub report_key: Option<String>,
}

impl Message for ReportOfNotification {
    const TYPE: &'static str = "feedback.report_found";
}

/// Device to server: the issue a report would become.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PreviewReport {
    /// The key of the report.
    pub report_key: String,
}

impl Message for PreviewReport {
    const TYPE: &'static str = "feedback.preview";
}

/// Server to device: the issue as it will be created. Answers `feedback.preview`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ReportPreviewed {
    /// The repository, as `owner/name`.
    pub repository: String,
    /// The issue title.
    pub title: String,
    /// The title as it was written, to edit it. `title` has invisible breaks
    /// where GitHub would make a mention or a reference of it.
    pub written_title: String,
    /// The issue text, in Markdown.
    pub body: String,
    /// The revision of the report the preview was built from. Sending needs it.
    pub review_revision: i64,
    /// A bug report or a suggestion.
    pub report_kind: FeedbackKind,
    /// The name shown in the issue.
    pub filed_by_name: String,
    /// When it was filed.
    pub filed_at: Timestamp,
    /// The device type shown in the issue. Absent when its fact is removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device_type: Option<String>,
    /// The words as they stand in the issue: the person's own, or an admin's
    /// edit of them.
    pub words: String,
    /// Every fact and log line, the removed ones too.
    pub report_attachments: Vec<ReportAttachment>,
    /// Every picture, the removed ones too. `feedback.read_picture` gives the
    /// picture itself.
    pub report_pictures: Vec<ReportPicture>,
    /// Where the report is in its life.
    pub report_status: FeedbackStatus,
    /// The address of the issue, once it is sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub issue_url: Option<String>,
    /// Why the pictures of a sent report are not in its issue. Absent when they
    /// are, and when there are none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pictures_problem: Option<String>,
    /// Whether the sender has stored a GitHub token. Without one they cannot send.
    pub has_github_token: bool,
    /// GitHub's page for a new issue with this report filled in, for an admin
    /// without a token. A report too long for a link is cut.
    pub new_issue_link: String,
    /// A send ended without saying whether the issue was made. It is not sent
    /// again: the repository has to be looked at.
    pub is_send_uncertain: bool,
    /// What one undo of the logs puts back. Absent when no log line is removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub log_undo: Option<ReportLogUndo>,
}

/// The last step that removed log lines, which is what an undo takes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "step", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum ReportLogUndo {
    /// "Remove all logs": `feedback.restore_logs` takes it back.
    AllLogs,
    /// One line: `feedback.restore_attachment` with this position.
    OneLine {
        /// The place of the line in the report, from 0.
        #[ts(type = "number")]
        position: i64,
    },
}

/// What one attachment of a report is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReportAttachmentKind {
    /// A fact such as the app version.
    Fact,
    /// One line of the recent logs.
    LogLine,
}

/// One attached fact or log line of a report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportAttachment {
    /// The place of the attachment in the report, from 0.
    #[ts(type = "number")]
    pub position: i64,
    /// A fact or a log line.
    pub attachment_kind: ReportAttachmentKind,
    /// The name of a fact. Absent for a log line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    /// The fact's value, or the log line.
    pub attachment_text: String,
    /// Whether it is left out of the issue.
    pub is_removed: bool,
}

/// One picture of a report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportPicture {
    /// The place of the picture in the report, from 0.
    #[ts(type = "number")]
    pub picture_position: i64,
    /// Its width, in pixels.
    pub width: u32,
    /// Its height, in pixels.
    pub height: u32,
    /// Whether it is left out of the issue.
    pub is_removed: bool,
}

/// Device to server: one picture of a report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ReadReportPicture {
    /// The key of the report.
    pub report_key: String,
    /// The place of the picture in the report, from 0.
    #[ts(type = "number")]
    pub picture_position: i64,
}

impl Message for ReadReportPicture {
    const TYPE: &'static str = "feedback.read_picture";
}

/// Server to device: the picture, exactly as it would go to GitHub. Answers
/// `feedback.read_picture`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ReportPictureRead {
    /// The JPEG file, as base64.
    pub picture_base64: String,
}

impl Message for ReportPictureRead {
    const TYPE: &'static str = "feedback.picture";
}

/// Device to server: leave a picture out of the issue, or put it back. Answered
/// with `feedback.edited`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetReportPictureRemoved {
    /// The key of the report.
    pub report_key: String,
    /// The revision that was looked at. Refused when the report changed since.
    #[ts(type = "number")]
    pub review_revision: i64,
    /// The place of the picture in the report, from 0.
    #[ts(type = "number")]
    pub picture_position: i64,
    /// Whether it is left out of the issue from now on.
    pub is_removed: bool,
}

impl Message for SetReportPictureRemoved {
    const TYPE: &'static str = "feedback.set_picture_removed";
}

impl Message for ReportPreviewed {
    const TYPE: &'static str = "feedback.previewed";
}

/// Device to server: send a report on as a GitHub issue, under the sender's
/// own GitHub account. Refused when the report or the repository changed
/// since the preview.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SendReport {
    /// The key of the report.
    pub report_key: String,
    /// The revision from the preview.
    pub review_revision: i64,
    /// The repository from the preview.
    pub previewed_repository: String,
}

impl Message for SendReport {
    const TYPE: &'static str = "feedback.send";
}

/// Server to device: the issue was created.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ReportSent {
    /// The address of the issue.
    pub issue_url: String,
    /// Why the pictures are not in the issue. Absent when they are, and when the
    /// report has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pictures_problem: Option<String>,
}

impl Message for ReportSent {
    const TYPE: &'static str = "feedback.sent";
}

/// Device to server: try again to put the pictures of a sent report into its
/// issue, after that failed. Answered with `feedback.sent`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AddReportPictures {
    /// The key of the report.
    pub report_key: String,
}

impl Message for AddReportPictures {
    const TYPE: &'static str = "feedback.add_pictures";
}

/// Device to server: leave the issue of a sent report without the pictures that
/// could not be put into it. Refused as already sent when they are in it, or on
/// their way again. Answered with `feedback.edited`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct LeaveReportPicturesOut {
    /// The key of the report.
    pub report_key: String,
}

impl Message for LeaveReportPicturesOut {
    const TYPE: &'static str = "feedback.leave_pictures_out";
}

/// Device to server: a report was filed on GitHub by hand, so it leaves the
/// reports that wait. Nothing is sent. Answered with `feedback.edited`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct MarkReportReported {
    /// The key of the report.
    pub report_key: String,
}

impl Message for MarkReportReported {
    const TYPE: &'static str = "feedback.mark_reported";
}

/// Device to server: whether the sender has a GitHub token, and whether it
/// works. The server asks GitHub.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ReadGithubToken {}

impl Message for ReadGithubToken {
    const TYPE: &'static str = "feedback.read_token";
}

/// Device to server: remove the sender's own GitHub token.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct RemoveGithubToken {}

impl Message for RemoveGithubToken {
    const TYPE: &'static str = "feedback.remove_token";
}

/// What is known of a GitHub token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GithubTokenCheck {
    /// There is no token.
    NotSet,
    /// GitHub takes it, and it may create issues in public repositories.
    Works,
    /// GitHub takes it, but does not say what it may do: a token for chosen
    /// repositories only.
    RightsUnknown,
    /// GitHub takes it, but it may not create issues.
    LacksRight,
    /// GitHub does not take it: it is wrong, removed or expired.
    NotAccepted,
    /// GitHub could not be asked.
    NotChecked,
}

/// Server to device: the state of the sender's own GitHub token, never the
/// token. Answers `feedback.read_token`, `feedback.set_token` and
/// `feedback.remove_token`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GithubTokenState {
    /// What is known of the token.
    pub token_check: GithubTokenCheck,
    /// The GitHub account it belongs to, when GitHub said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub github_login: Option<String>,
    /// The repository reports go to, as `owner/name`.
    pub repository: String,
}

impl Message for GithubTokenState {
    const TYPE: &'static str = "feedback.token_state";
}

/// Device to server: store the sender's GitHub token. Answered with
/// `feedback.token_state`, or refused when GitHub does not take the token.
#[derive(Clone, Serialize, Deserialize, TS)]
pub struct SetGithubToken {
    /// The token.
    pub github_token: String,
}

impl std::fmt::Debug for SetGithubToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SetGithubToken(..)")
    }
}

impl Message for SetGithubToken {
    const TYPE: &'static str = "feedback.set_token";
}

/// Device to server: change the title and the words of a report that waits for
/// review. What the person wrote is kept beside it. Answered with
/// `feedback.edited`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct EditReportText {
    /// The key of the report.
    pub report_key: String,
    /// The revision that was looked at. Refused when the report changed since.
    #[ts(type = "number")]
    pub review_revision: i64,
    /// The title from now on. Not empty.
    pub title: String,
    /// The words from now on. Not empty.
    pub words: String,
}

impl Message for EditReportText {
    const TYPE: &'static str = "feedback.edit_text";
}

/// Device to server: leave one attachment out of the issue.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemoveReportAttachment {
    /// The key of the report.
    pub report_key: String,
    /// The revision that was looked at. Refused when the report changed since.
    #[ts(type = "number")]
    pub review_revision: i64,
    /// The place of the attachment in the report, from 0.
    #[ts(type = "number")]
    pub position: i64,
}

impl Message for RemoveReportAttachment {
    const TYPE: &'static str = "feedback.remove_attachment";
}

/// Device to server: put a removed attachment back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RestoreReportAttachment {
    /// The key of the report.
    pub report_key: String,
    /// The revision that was looked at. Refused when the report changed since.
    #[ts(type = "number")]
    pub review_revision: i64,
    /// The place of the attachment in the report, from 0.
    #[ts(type = "number")]
    pub position: i64,
}

impl Message for RestoreReportAttachment {
    const TYPE: &'static str = "feedback.restore_attachment";
}

/// Device to server: leave every log line out of the issue.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemoveReportLogs {
    /// The key of the report.
    pub report_key: String,
    /// The revision that was looked at. Refused when the report changed since.
    #[ts(type = "number")]
    pub review_revision: i64,
}

impl Message for RemoveReportLogs {
    const TYPE: &'static str = "feedback.remove_logs";
}

/// Device to server: put back every log line that was removed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RestoreReportLogs {
    /// The key of the report.
    pub report_key: String,
    /// The revision that was looked at. Refused when the report changed since.
    #[ts(type = "number")]
    pub review_revision: i64,
}

impl Message for RestoreReportLogs {
    const TYPE: &'static str = "feedback.restore_logs";
}

/// Server to device: the attachment or the log lines were removed or put
/// back. Look at the preview again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ReportEdited {}

impl Message for ReportEdited {
    const TYPE: &'static str = "feedback.edited";
}

// ---------------------------------------------------------------------------
// People. The photo goes over HTTP, see `PersonRecord::has_photo`.
// ---------------------------------------------------------------------------

/// Device to server: one person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GetPerson {
    /// The person.
    pub person: PersonId,
}

impl Message for GetPerson {
    const TYPE: &'static str = "people.get";
}

/// Server to device: one person. Answers `people.get`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PersonFound {
    /// The person.
    pub person: PersonRecord,
}

impl Message for PersonFound {
    const TYPE: &'static str = "people.record";
}

/// Device to server: the people who were removed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListRemovedPeople {}

impl Message for ListRemovedPeople {
    const TYPE: &'static str = "people.list_removed";
}

/// Server to device: the removed people. Answers `people.list_removed`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemovedPeopleListed {
    /// The removed people.
    pub people: Vec<PersonRecord>,
}

impl Message for RemovedPeopleListed {
    const TYPE: &'static str = "people.removed_list";
}

/// Device to server: change what a person may do. The last admin cannot be
/// made a member.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetPersonRole {
    /// The person.
    pub person: PersonId,
    /// The new role.
    pub role: Role,
}

impl Message for SetPersonRole {
    const TYPE: &'static str = "people.set_role";
}

/// Device to server: set the name of a person. A blank name clears it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetPersonName {
    /// The person.
    pub person: PersonId,
    /// The name. Blank clears it.
    pub name: String,
}

impl Message for SetPersonName {
    const TYPE: &'static str = "people.set_name";
}

/// Device to server: remove a person and close their connections. Not
/// yourself, not the last admin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemovePerson {
    /// The person.
    pub person: PersonId,
}

impl Message for RemovePerson {
    const TYPE: &'static str = "people.remove";
}

/// Device to server: bring a removed person back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RestorePerson {
    /// The person.
    pub person: PersonId,
}

impl Message for RestorePerson {
    const TYPE: &'static str = "people.restore";
}

/// Server to device: the person was changed. Answers `people.set_role`,
/// `people.set_name`, `people.remove` and `people.restore`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PersonChanged {
    /// The person as they are now.
    pub person: PersonRecord,
}

impl Message for PersonChanged {
    const TYPE: &'static str = "people.changed";
}

// ---------------------------------------------------------------------------
// Devices.
// ---------------------------------------------------------------------------

/// Device to server: the devices the sender may see.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListDevices {}

impl Message for ListDevices {
    const TYPE: &'static str = "devices.list";
}

/// Server to device: the devices. Answers `devices.list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicesListed {
    /// The devices.
    pub devices: Vec<ListedDevice>,
}

impl Message for DevicesListed {
    const TYPE: &'static str = "devices.listed";
}

/// Device to server: one device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GetDevice {
    /// The device.
    pub device: DeviceId,
}

impl Message for GetDevice {
    const TYPE: &'static str = "devices.get";
}

/// Server to device: one device. Answers `devices.get`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceFound {
    /// The device.
    pub device: ListedDevice,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// The assistants on the device.
    pub assistants: Vec<AssistantId>,
}

impl Message for DeviceFound {
    const TYPE: &'static str = "devices.record";
}

/// Device to server: rename a device. Answered with `devices.done`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RenameDevice {
    /// The device.
    pub device: DeviceId,
    /// The new name.
    pub name: String,
}

impl Message for RenameDevice {
    const TYPE: &'static str = "devices.rename";
}

/// Device to server: put a device in a room. The room is found by its name,
/// or made. Answered with `devices.done`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetDeviceRoom {
    /// The device.
    pub device: DeviceId,
    /// The name of the room. Absent takes the device out of its room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room_name: Option<String>,
}

impl Message for SetDeviceRoom {
    const TYPE: &'static str = "devices.set_room";
}

/// Device to server: the device invites that are still open.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListDeviceInvites {}

impl Message for ListDeviceInvites {
    const TYPE: &'static str = "devices.invite_list";
}

/// Server to device: the device invites. Answers `devices.invite_list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceInvitesListed {
    /// The invites.
    pub invites: Vec<ListedInvite>,
}

impl Message for DeviceInvitesListed {
    const TYPE: &'static str = "devices.invites";
}

// ---------------------------------------------------------------------------
// Rooms.
// ---------------------------------------------------------------------------

/// Device to server: rename a room. An admin only. Answered with
/// `devices.done`, or refused with `invalid_value` when another room has the
/// name, or `not_found`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RenameRoom {
    /// The room.
    pub room: RoomId,
    /// The new name.
    pub room_name: String,
}

impl Message for RenameRoom {
    const TYPE: &'static str = "rooms.rename";
}

/// Device to server: remove a room. An admin only. The devices in it are left
/// with no room. Answered with `devices.done`, or refused with `not_found`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemoveRoom {
    /// The room.
    pub room: RoomId,
}

impl Message for RemoveRoom {
    const TYPE: &'static str = "rooms.remove";
}

// ---------------------------------------------------------------------------
// Sign-in codes and the quick link.
// ---------------------------------------------------------------------------

/// Device to server: make a sign-in code for a person's email address,
/// without sending a mail.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct IssueSignInCode {
    /// The email address of the person.
    pub email: String,
}

impl Message for IssueSignInCode {
    const TYPE: &'static str = "signin.code_issue";
}

/// Device to server: make a sign-in code for the sender's own person, to sign
/// in another device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct IssueSignInCodeForDevice {}

impl Message for IssueSignInCodeForDevice {
    const TYPE: &'static str = "signin.code_for_device";
}

/// Server to device: the sign-in code. Answers `signin.code_issue` and
/// `signin.code_for_device`. The code is entered with `signin.code`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SignInCodeIssued {
    /// The code.
    pub code: String,
    /// Until when the code works.
    pub valid_until: Timestamp,
}

impl Message for SignInCodeIssued {
    const TYPE: &'static str = "signin.code_issued";
}

/// Device to server: make a one-time link that opens the admin panel signed in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct CreateAdminLink {}

impl Message for CreateAdminLink {
    const TYPE: &'static str = "admin_link.create";
}

/// Server to device: the link.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AdminLinkCreated {
    /// The address of the admin panel with the link's token.
    pub url: String,
    /// Until when the link works. It works once.
    pub valid_until: Timestamp,
}

impl Message for AdminLinkCreated {
    const TYPE: &'static str = "admin_link.created";
}

/// Browser to server, before sign-in: use a one-time link. Answered with
/// `signin.accepted`; the browser then registers with `signin.register`.
#[derive(Clone, Serialize, Deserialize, TS)]
pub struct SignInLink {
    /// The token from the link.
    pub link_token: String,
}

impl std::fmt::Debug for SignInLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SignInLink(..)")
    }
}

impl Message for SignInLink {
    const TYPE: &'static str = "signin.link";
}

/// Browser to server, when it is signed in already: who a one-time link is for.
/// The link is not used up by this.
#[derive(Clone, Serialize, Deserialize, TS)]
pub struct ReadAdminLink {
    /// The token from the link.
    pub link_token: String,
}

impl std::fmt::Debug for ReadAdminLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReadAdminLink(..)")
    }
}

impl Message for ReadAdminLink {
    const TYPE: &'static str = "admin_link.read";
}

/// Server to browser: who a link is for. Answers `admin_link.read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AdminLinkRead {
    /// The link is for the person who is signed in here.
    pub is_for_signed_in_person: bool,
    /// The name of the person the link is for.
    pub link_person_name: String,
    /// The name of the person who is signed in here.
    pub signed_in_person_name: String,
}

impl Message for AdminLinkRead {
    const TYPE: &'static str = "admin_link.was_read";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MessageIds;
    use crate::envelope::Envelope;

    fn draft() -> AssistantDraft {
        AssistantDraft {
            name: "Heem".into(),
            language: "en".into(),
            serves_guests: true,
            owner: AssistantOwner::Person {
                person: PersonId("p1".into()),
            },
            shared_with_household: false,
            personality: None,
            way_of_talking: None,
            provider_name: "ollama".into(),
            model_name: "llama3".into(),
            modules: ModuleChoice::Named {
                module_names: vec!["lists".into()],
            },
            wake_phrases: vec![WakePhrase {
                spellings: vec!["hey heem".into(), "hay heem".into()],
            }],
            voice_id: None,
            figure: None,
            devices: DeviceChoice::Chosen {
                devices: vec![DeviceId("d1".into())],
            },
            listen_after_wake_ms: None,
            strictness_percent: None,
            elevenlabs_voice: None,
        }
    }

    #[test]
    fn create_assistant_round_trips_with_its_tags() {
        let message = CreateAssistant { draft: draft() };
        let envelope = Envelope::new(MessageIds::new().next(), &message).unwrap();
        let json = envelope.to_json().unwrap();
        assert!(json.contains(r#""type":"assistants.create""#));
        assert!(json.contains(r#""owner":{"type":"person","person":"p1"}"#));
        assert!(json.contains(r#""modules":{"type":"named","module_names":["lists"]}"#));
        let back = Envelope::from_json(&json).unwrap();
        assert_eq!(back.decode::<CreateAssistant>().unwrap().unwrap(), message);
        assert_eq!(CreateAssistant::TYPE, "assistants.create");
    }

    #[test]
    fn settings_and_room_messages_round_trip() {
        let write = WriteSettings {
            owner: SettingOwner::Device {
                device: DeviceId("d1".into()),
            },
            values: vec![SettingValue {
                setting_key: "wake_sensitivity".into(),
                value: serde_json::json!(0.5),
            }],
        };
        let json = serde_json::to_string(&write).unwrap();
        assert_eq!(
            json,
            r#"{"owner":{"type":"device","device":"d1"},"values":[{"setting_key":"wake_sensitivity","value":0.5}]}"#
        );
        assert_eq!(serde_json::from_str::<WriteSettings>(&json).unwrap(), write);

        let room: SetDeviceRoom = serde_json::from_str(r#"{"device":"d1"}"#).unwrap();
        assert_eq!(room.room_name, None);
        assert_eq!(SetDeviceRoom::TYPE, "devices.set_room");
    }
}

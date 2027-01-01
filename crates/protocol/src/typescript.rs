//! The TypeScript types, generated from the Rust types.
//!
//! The text goes to `packages/bridge/src/types/protocol.ts`. The test
//! `generated_types_are_current` checks that the file is up to date.

use ts_rs::TS;

use crate::{Envelope, Message, MessageId};
use crate::{
    a2ui, about_you, admin, admin_confirmation, admin_logs, assistants, audio, call, character,
    clipboard, conversations, device_control, device_copy, devices, email, enrolment, favourites,
    feedback, figure, figure_files, glance, google_sign_in, health, ids, layouts, lists,
    live_information, media, models, notifications, people, permission, pinned_areas, push_to_talk,
    reference, rooms, session, setup, signin, speaker, sync, timer_commands, timers, update,
    usage_limits, vendor_tools, voice, wallpapers,
};

const HEADER: &str = "\
// biome-ignore-all format: generated
// biome-ignore-all lint: generated
// Generated from crates/protocol. Do not edit by hand.
// To regenerate, run:
//   HEEM_UPDATE_TYPES=1 cargo nextest run -p heem-protocol generated_types_are_current
";

/// The pieces of `protocol.ts` while it is being built.
#[derive(Default)]
struct Output {
    declarations: Vec<String>,
    messages: Vec<String>,
}

impl Output {
    /// Export a type.
    fn plain<T: TS + 'static>(&mut self) {
        let cfg = ts_rs::Config::default();
        self.declarations.push(format!("export {}", T::decl(&cfg)));
    }

    /// Export a message body, and add it to the `Messages` map under its `TYPE`.
    fn message<T: TS + Message + 'static>(&mut self) {
        self.plain::<T>();
        let cfg = ts_rs::Config::default();
        self.messages
            .push(format!("  \"{}\": {},", T::TYPE, T::name(&cfg)));
    }

    fn finish(self) -> String {
        format!(
            "{HEADER}\n{}\n\n/** The body of every message, by its `type`. */\nexport type Messages = {{\n{}\n}};\n",
            self.declarations.join("\n\n"),
            self.messages.join("\n"),
        )
    }
}

/// The full text of `protocol.ts`. To export a new type, add one line.
pub fn protocol_ts() -> String {
    let mut o = Output::default();
    // Envelope and ids.
    o.plain::<MessageId>();
    o.plain::<Envelope>();
    o.plain::<ids::PersonId>();
    o.plain::<ids::DeviceId>();
    o.plain::<ids::AssistantId>();
    o.plain::<ids::ConversationId>();
    o.plain::<ids::ListId>();
    o.plain::<ids::GalleryId>();
    o.plain::<ids::PictureId>();
    o.plain::<ids::TimerId>();
    o.plain::<ids::ChangeId>();
    o.plain::<ids::CommandKey>();
    o.plain::<ids::CardId>();
    o.plain::<ids::Credential>();
    o.plain::<ids::LogId>();
    o.plain::<ids::Seq>();
    o.plain::<ids::Version>();
    o.plain::<ids::Timestamp>();
    o.plain::<crate::calendar_date::CalendarDate>();
    // Session.
    o.plain::<session::ProtocolVersion>();
    o.plain::<session::CharacterView>();
    o.plain::<session::Capabilities>();
    o.message::<session::Hello>();
    o.message::<session::Welcome>();
    o.plain::<session::Side>();
    o.message::<session::UpdateNeeded>();
    o.message::<session::CapabilitiesChanged>();
    o.plain::<session::ServerAddressKind>();
    o.plain::<session::ServerAddress>();
    o.message::<session::ServerAddresses>();
    o.message::<session::Connect>();
    o.plain::<session::ConnectFailure>();
    o.message::<session::ConnectFailed>();
    o.message::<session::PageLocation>();
    o.message::<session::ForgetSignIn>();
    o.message::<session::KeepSignInAgain>();
    o.message::<session::SessionRetry>();
    // Sign-in.
    o.plain::<signin::DeviceKind>();
    o.plain::<signin::DeviceForm>();
    o.message::<signin::SignInEmail>();
    o.message::<signin::CodeSent>();
    o.message::<signin::SignInCode>();
    o.message::<signin::SignInAccepted>();
    o.message::<signin::SignInInvite>();
    o.message::<signin::AskToJoin>();
    o.message::<signin::WaitingForApproval>();
    o.message::<signin::JoinApproved>();
    o.message::<signin::ListExistingDevices>();
    o.plain::<signin::ExistingDevice>();
    o.message::<signin::ExistingDevices>();
    o.message::<signin::Register>();
    o.message::<signin::Withdraw>();
    o.message::<signin::Withdrawn>();
    o.message::<signin::Granted>();
    o.message::<signin::SignInNotSaved>();
    o.plain::<signin::RefusedReason>();
    o.message::<signin::Refused>();
    // An admin confirms at a household device.
    o.message::<admin_confirmation::AdminConfirmationRequestCode>();
    o.message::<admin_confirmation::AdminConfirmationCodeRequested>();
    o.message::<admin_confirmation::AdminConfirmationCheckCode>();
    o.message::<admin_confirmation::AdminConfirmationAccepted>();
    o.plain::<admin_confirmation::AdminConfirmationRefusedReason>();
    o.message::<admin_confirmation::AdminConfirmationRefused>();
    o.message::<admin_confirmation::AdminConfirmationNeeded>();
    // Set-up.
    o.plain::<setup::MailSecurity>();
    o.message::<setup::SetupNeeded>();
    o.message::<setup::SetupMailAccount>();
    o.message::<setup::SetupHousehold>();
    o.message::<setup::SetupAiProvider>();
    o.message::<setup::SetupSaved>();
    o.plain::<setup::SetupRefusedReason>();
    o.message::<setup::SetupRefused>();
    // People.
    o.plain::<people::Role>();
    o.message::<people::InvitePerson>();
    o.message::<people::PersonInvited>();
    o.message::<people::ListPeople>();
    o.plain::<people::ListedPerson>();
    o.message::<people::PeopleListed>();
    o.message::<people::HouseholdPeopleRead>();
    o.plain::<people::HouseholdMember>();
    o.message::<people::HouseholdPeople>();
    // Devices.
    o.message::<devices::ListWaitingDevices>();
    o.plain::<devices::WaitingDevice>();
    o.message::<devices::WaitingDevices>();
    o.message::<devices::ListNotSignedIn>();
    o.plain::<devices::OpenWithoutSignIn>();
    o.message::<devices::NotSignedIn>();
    o.message::<devices::HouseholdDevicesRead>();
    o.plain::<devices::HouseholdDeviceName>();
    o.message::<devices::HouseholdDevices>();
    o.message::<devices::ApproveDevice>();
    o.message::<devices::RevokeDevice>();
    o.message::<devices::DeviceDone>();
    o.message::<devices::CreateDeviceInvite>();
    o.message::<devices::DeviceInviteCreated>();
    o.message::<devices::WithdrawDeviceInvite>();
    // Assistants.
    o.plain::<assistants::AssignedAssistant>();
    o.plain::<assistants::AssignedWakePhrase>();
    o.message::<assistants::AssistantsAssigned>();
    // Permission.
    o.message::<permission::PermissionDenied>();
    // Sync.
    o.plain::<sync::Change>();
    o.message::<sync::Push>();
    o.plain::<sync::Accepted>();
    o.plain::<sync::RefusedChange>();
    o.message::<sync::PushResult>();
    o.plain::<sync::LogPosition>();
    o.message::<sync::Follow>();
    o.plain::<sync::LogEvent>();
    o.message::<sync::Events>();
    o.message::<sync::Followed>();
    o.message::<sync::ReadTo>();
    // Voice.
    o.message::<voice::Typed>();
    o.plain::<voice::Speaker>();
    o.message::<voice::VoiceText>();
    o.message::<voice::ToolsUsed>();
    o.plain::<voice::DeviceState>();
    o.message::<voice::VoiceState>();
    o.message::<voice::Played>();
    o.message::<voice::SpeechLoudness>();
    o.message::<voice::SpeechClause>();
    o.message::<voice::Closed>();
    // Conversations.
    o.plain::<conversations::ConversationPlace>();
    o.message::<conversations::ConversationsList>();
    o.plain::<conversations::ConversationSummary>();
    o.message::<conversations::ConversationsPage>();
    o.message::<conversations::ConversationRead>();
    o.plain::<conversations::ConversationLine>();
    o.message::<conversations::ConversationLines>();
    o.plain::<conversations::ChosenConversation>();
    o.message::<conversations::ConversationEntered>();
    // Call.
    o.message::<call::StartCall>();
    o.message::<call::MuteCall>();
    o.message::<call::EndCall>();
    o.plain::<push_to_talk::PushToTalkChange>();
    o.message::<push_to_talk::PushToTalk>();
    // Speaker.
    o.plain::<speaker::SpeakerChipId>();
    o.message::<speaker::SpeakerRecognised>();
    o.message::<speaker::SpeakerGuest>();
    o.message::<speaker::ReportWrongMatch>();

    // Enrolment.
    o.plain::<enrolment::RecordingKind>();
    o.plain::<enrolment::EnrolmentRecording>();
    o.message::<enrolment::Submit>();
    o.message::<enrolment::Done>();
    o.message::<enrolment::EnrolmentRefused>();
    o.message::<enrolment::Delete>();
    o.plain::<enrolment::VoicePart>();
    o.plain::<enrolment::VoicePartState>();
    o.message::<enrolment::EnrolmentState>();
    // Notifications.
    o.plain::<notifications::NotificationId>();
    o.plain::<notifications::DeliveryId>();
    o.plain::<notifications::NotificationOwner>();
    o.plain::<notifications::NotificationKind>();
    o.plain::<notifications::Section>();
    o.plain::<notifications::TimerRingRef>();
    o.plain::<notifications::ListRef>();
    o.plain::<notifications::Arrival>();
    o.plain::<notifications::ForwardOrigin>();
    o.plain::<notifications::ApprovalValueKind>();
    o.plain::<notifications::ApprovalViewValue>();
    o.plain::<notifications::ApprovalViewRow>();
    o.plain::<notifications::ApprovalView>();
    o.plain::<notifications::Notification>();
    o.plain::<notifications::NotificationAction>();
    o.plain::<notifications::SourceRequest>();
    o.message::<notifications::NotificationDelivered>();
    o.message::<notifications::NotificationsReceived>();
    o.message::<notifications::NotificationsConfirmed>();
    o.message::<notifications::NotificationChanged>();
    o.message::<notifications::NotificationRemoved>();
    o.message::<notifications::NotificationForwarded>();
    o.message::<notifications::NotificationActed>();
    o.message::<notifications::NotificationAnswerNotSent>();
    o.message::<notifications::SourceActionRequested>();
    o.message::<notifications::NotificationSourceStarted>();
    o.message::<notifications::NotificationSourceClosed>();
    o.plain::<notifications::SourceActionOutcome>();
    o.message::<notifications::SourceActionEnded>();
    // Device control.
    o.plain::<device_control::WindowActionKind>();
    o.plain::<device_control::DeviceCommandKind>();
    o.plain::<device_control::DeviceCommandResult>();
    o.message::<device_control::DeviceCommand>();
    o.message::<device_control::DeviceCommandOutcome>();
    // Layouts.
    o.plain::<layouts::ScreenLayoutVersion>();
    o.message::<layouts::LayoutsHeld>();
    o.message::<layouts::LayoutUpdate>();
    // Character.
    o.message::<character::TagEvent>();
    o.plain::<character::TagMoment>();
    // Glance bars.
    o.plain::<glance::GlanceBarKind>();
    o.plain::<glance::GlanceFact>();
    o.plain::<glance::GlanceBar>();
    o.message::<glance::GlanceBarsChanged>();
    // Pinned areas.
    o.plain::<pinned_areas::PinnedKind>();
    o.plain::<pinned_areas::PinnedArea>();
    // Health.
    o.message::<health::Ping>();
    o.message::<health::Pong>();
    // Audio.
    o.plain::<audio::AudioFrame>();
    // Figure files.
    o.plain::<figure_files::FigurePackageRef>();
    o.plain::<figure_files::AssistantFigure>();
    o.message::<figure_files::AssistantFigures>();
    // Figure.
    o.plain::<figure::BonePose>();
    o.plain::<figure::ExpressionWeight>();
    o.plain::<figure::Pose>();
    // Reference conversation.
    o.plain::<reference::Step>();
    // Help.
    o.message::<crate::help::PanelPageOffered>();
    // About you.
    o.plain::<about_you::PersonDetails>();
    o.plain::<about_you::RememberedFact>();
    o.message::<about_you::ReadAboutYou>();
    o.message::<about_you::SavePersonDetails>();
    o.message::<about_you::AddFact>();
    o.message::<about_you::ChangeFact>();
    o.message::<about_you::RemoveFact>();
    o.message::<about_you::AboutYouChangedMeanwhile>();
    o.message::<about_you::AboutYou>();
    // Admin.
    o.plain::<rooms::RoomId>();
    o.plain::<admin::AssistantOwner>();
    o.plain::<admin::DeviceChoice>();
    o.plain::<admin::ModuleChoice>();
    o.plain::<admin::WakePhrase>();
    o.plain::<admin::FigureChoice>();
    o.plain::<admin::ElevenLabsVoice>();
    o.plain::<admin::AssistantDraft>();
    o.plain::<admin::AssistantRecord>();
    o.plain::<admin::SettingOwner>();
    o.plain::<admin::SettingValue>();
    o.plain::<admin::ListedDevice>();
    o.plain::<admin::PersonRecord>();
    o.plain::<admin::ListedInvite>();
    o.plain::<rooms::ListedRoom>();
    o.plain::<admin::ListedModule>();
    o.plain::<admin::ProviderState>();
    o.plain::<admin::ListedProvider>();
    o.plain::<feedback::FeedbackKind>();
    o.plain::<admin::FeedbackStatus>();
    o.plain::<admin::ListedReport>();
    o.plain::<admin::ReportAttachmentKind>();
    o.plain::<admin::ReportAttachment>();
    o.plain::<admin::ReportLogUndo>();
    o.plain::<admin::GithubTokenCheck>();
    o.plain::<admin::AdminRefusedReason>();
    o.message::<admin::AdminRefused>();
    o.message::<admin::ListAssistants>();
    o.message::<admin::AssistantsListed>();
    o.message::<admin::GetAssistant>();
    o.message::<admin::AssistantFound>();
    o.message::<admin::CreateAssistant>();
    o.message::<admin::AssistantCreated>();
    o.message::<admin::ChangeAssistant>();
    o.message::<admin::AssistantChanged>();
    o.message::<admin::RemoveAssistant>();
    o.message::<admin::AssistantRemoved>();
    o.message::<admin::AssignAssistant>();
    o.message::<admin::ListProviders>();
    o.message::<admin::ProvidersListed>();
    o.message::<admin::TestProvider>();
    o.message::<admin::ProviderTested>();
    o.message::<admin::ListModels>();
    o.plain::<admin::ListedModel>();
    o.message::<admin::ModelsListed>();
    o.message::<admin::ListVoices>();
    o.plain::<admin::ListedVoice>();
    o.plain::<admin::CloudVoiceState>();
    o.plain::<admin::CloudVoiceProvider>();
    o.plain::<admin::CloudTranscriptionProvider>();
    o.plain::<admin::ParakeetState>();
    o.message::<admin::VoicesListed>();
    o.plain::<favourites::Favourite>();
    o.message::<favourites::ListFavourites>();
    o.message::<favourites::AddFavourite>();
    o.message::<favourites::RemoveFavourite>();
    o.message::<favourites::FavouritesListed>();
    o.message::<admin::TestVoice>();
    o.message::<admin::VoiceTested>();
    o.message::<admin::TestTranscription>();
    o.message::<admin::TranscriptionTested>();
    o.message::<admin::TestWakeWord>();
    o.plain::<admin::ClosestWakePhrase>();
    o.message::<admin::WakeWordTested>();
    o.message::<admin::TryWakePhrase>();
    o.message::<admin::WakePhraseTried>();
    o.message::<admin::SetupSpeech>();
    o.message::<admin::ListModules>();
    o.message::<admin::ModulesListed>();
    o.message::<admin::ListSecretNames>();
    o.message::<admin::SecretNames>();
    o.message::<admin::SetSecret>();
    o.message::<admin::SecretSaved>();
    o.message::<admin::RemoveSecret>();
    o.message::<admin::SecretRemoved>();
    o.message::<admin::ReadSettings>();
    o.message::<admin::SettingsValues>();
    o.message::<admin::WriteSettings>();
    o.message::<admin::SettingsWritten>();
    o.message::<admin::ListReports>();
    o.message::<admin::ReportsListed>();
    o.message::<admin::FindReportOfNotification>();
    o.message::<admin::ReportOfNotification>();
    o.message::<admin::PreviewReport>();
    o.message::<admin::ReportPreviewed>();
    o.message::<admin::SendReport>();
    o.message::<admin::ReportSent>();
    o.message::<admin::AddReportPictures>();
    o.message::<admin::LeaveReportPicturesOut>();
    o.message::<admin::SetGithubToken>();
    o.message::<admin::ReadGithubToken>();
    o.message::<admin::RemoveGithubToken>();
    o.message::<admin::GithubTokenState>();
    o.message::<admin::MarkReportReported>();
    o.plain::<admin::ReportPicture>();
    o.message::<admin::ReadReportPicture>();
    o.message::<admin::ReportPictureRead>();
    o.message::<admin::SetReportPictureRemoved>();
    o.message::<admin::EditReportText>();
    o.message::<admin::RemoveReportAttachment>();
    o.message::<admin::RestoreReportAttachment>();
    o.message::<admin::RemoveReportLogs>();
    o.message::<admin::RestoreReportLogs>();
    o.message::<admin::ReportEdited>();
    o.message::<admin::GetPerson>();
    o.message::<admin::PersonFound>();
    o.message::<admin::ListRemovedPeople>();
    o.message::<admin::RemovedPeopleListed>();
    o.message::<admin::SetPersonRole>();
    o.message::<admin::SetPersonName>();
    o.message::<admin::RemovePerson>();
    o.message::<admin::RestorePerson>();
    o.message::<admin::PersonChanged>();
    o.message::<admin::ListDevices>();
    o.message::<admin::DevicesListed>();
    o.message::<admin::GetDevice>();
    o.message::<admin::DeviceFound>();
    o.message::<admin::RenameDevice>();
    o.message::<admin::SetDeviceRoom>();
    o.message::<admin::ListDeviceInvites>();
    o.message::<admin::DeviceInvitesListed>();
    o.message::<rooms::ListRooms>();
    o.message::<rooms::RoomsListed>();
    o.message::<admin::RenameRoom>();
    o.message::<admin::RemoveRoom>();
    o.message::<admin::IssueSignInCode>();
    o.message::<admin::IssueSignInCodeForDevice>();
    o.message::<admin::SignInCodeIssued>();
    o.message::<admin::CreateAdminLink>();
    o.message::<admin::AdminLinkCreated>();
    o.message::<admin::ReadAdminLink>();
    o.message::<admin::AdminLinkRead>();
    // Lists.
    o.plain::<lists::ListCreated>();
    o.plain::<lists::ListItemAdded>();
    o.plain::<lists::ListItemChanged>();
    o.plain::<lists::ListKindChanged>();
    o.plain::<lists::ListRenamed>();
    o.plain::<lists::ListDeleted>();
    o.plain::<lists::ListItemRemoved>();
    o.plain::<lists::ListMovedOut>();
    o.plain::<lists::MovedListItem>();
    o.plain::<lists::ListMovedIn>();
    o.message::<lists::HouseholdListsRead>();
    o.plain::<lists::HouseholdListLine>();
    o.plain::<lists::ListSharedWith>();
    o.plain::<lists::EndedListShare>();
    o.plain::<lists::HouseholdList>();
    o.plain::<lists::HouseholdListCount>();
    o.plain::<lists::PersonListCount>();
    o.message::<lists::HouseholdLists>();
    o.message::<lists::HouseholdListNamesRead>();
    o.plain::<lists::HouseholdListName>();
    o.message::<lists::HouseholdListNames>();
    o.message::<lists::ListsSendTargetsRead>();
    o.message::<lists::ListsSendTargets>();
    o.message::<lists::ListsSend>();
    o.message::<lists::ListsShare>();
    o.message::<lists::ListsEndShare>();
    // Clipboard.
    o.plain::<clipboard::ClipboardItemId>();
    o.plain::<clipboard::ClipboardCopied>();
    o.plain::<clipboard::ClipboardPinned>();
    o.plain::<clipboard::ClipboardDeleted>();
    o.plain::<clipboard::ClipboardSent>();
    o.plain::<clipboard::ClipboardItemSummary>();
    o.message::<clipboard::ClipboardSearch>();
    o.message::<clipboard::ClipboardSearchResult>();
    o.plain::<clipboard::ClipboardHistoryLimit>();
    o.message::<clipboard::ClipboardRetentionRead>();
    o.message::<clipboard::ClipboardRetentionWrite>();
    o.message::<clipboard::ClipboardRetention>();
    o.message::<clipboard::ClipboardDeviceHistoryRead>();
    o.message::<clipboard::ClipboardDeviceHistory>();
    o.message::<clipboard::ClipboardDevicePaste>();
    o.message::<clipboard::ClipboardDevicePasted>();
    o.message::<clipboard::ClipboardDeviceWriteSecret>();
    o.message::<clipboard::ClipboardDeviceSecretWritten>();
    o.plain::<clipboard::ClipboardContent>();
    o.plain::<clipboard::ClipboardHistoryLimitChanged>();
    o.plain::<clipboard::ClipboardSendTarget>();
    o.message::<clipboard::ClipboardDevicePin>();
    o.message::<clipboard::ClipboardDeviceDelete>();
    o.message::<clipboard::ClipboardDeviceSend>();
    o.message::<clipboard::ClipboardDeviceOpen>();
    o.message::<clipboard::ClipboardDeviceActionDone>();
    o.message::<clipboard::ClipboardDeviceSave>();
    o.message::<clipboard::ClipboardDeviceSaved>();
    o.message::<clipboard::ClipboardDevicePreviewRead>();
    o.message::<clipboard::ClipboardDevicePreview>();
    o.message::<clipboard::ClipboardDeviceArrived>();
    o.message::<clipboard::ClipboardSendTargetsRead>();
    o.message::<clipboard::ClipboardSendTargets>();
    // Timers.
    o.plain::<timers::TimerKind>();
    o.plain::<timers::TimerState>();
    o.plain::<timers::Weekday>();
    o.plain::<timers::TimerSet>();
    o.plain::<timers::TimerCancelled>();
    o.plain::<timers::TimerRang>();
    o.plain::<timers::TimerStopped>();
    o.plain::<timers::TimerRangOnDevice>();
    o.plain::<timers::TimerSnoozedOnDevice>();
    o.plain::<timers::TimerRangAfterSnooze>();
    o.plain::<timers::TimerRingPlace>();
    o.plain::<timers::TimerMadeOn>();
    o.plain::<timers::TimerChanged>();
    o.plain::<timers::TimerPaused>();
    o.plain::<timers::TimerResumed>();
    o.plain::<timers::TimerExtended>();
    o.plain::<timers::TimerRestarted>();
    o.message::<timers::HouseholdTimersRead>();
    o.plain::<timers::HouseholdTimer>();
    o.plain::<timers::HouseholdTimerName>();
    o.plain::<timers::PersonReminderCount>();
    o.message::<timers::HouseholdTimers>();
    o.message::<timer_commands::TimerPause>();
    o.message::<timer_commands::TimerResume>();
    o.message::<timer_commands::TimerExtend>();
    o.message::<timer_commands::TimerCancel>();
    o.message::<timer_commands::TimerRestart>();
    o.message::<admin::SignInLink>();
    // Email.
    o.plain::<email::EmailNotificationLevel>();
    o.plain::<email::ImapSecurity>();
    o.plain::<email::SmtpSecurity>();
    o.plain::<email::MailboxOwner>();
    o.plain::<email::MailboxSettings>();
    o.message::<email::EmailMailboxesList>();
    o.message::<email::EmailMailboxes>();
    o.message::<email::EmailMailboxSet>();
    o.message::<email::EmailSignInTry>();
    o.plain::<email::EmailSignInOutcome>();
    o.message::<email::EmailSignInTried>();
    o.message::<email::EmailMailboxRemove>();
    o.plain::<email::EmailReference>();
    o.message::<email::EmailLoginCodeGet>();
    o.message::<email::EmailLoginCode>();
    o.plain::<email::EmailDetails>();
    o.message::<email::EmailGet>();
    o.message::<email::EmailEmail>();
    o.message::<email::EmailReplySend>();
    o.plain::<email::EmailReplyOutcome>();
    o.message::<email::EmailReplyResult>();
    o.message::<email::EmailSummarise>();
    o.plain::<email::EmailWordsPurpose>();
    o.plain::<email::AboutEmail>();
    o.message::<email::EmailTurnBusy>();
    o.message::<email::EmailSummaryStarted>();
    o.plain::<email::BackgroundModel>();
    o.message::<email::BackgroundModelGet>();
    o.message::<email::BackgroundModelSet>();
    o.message::<email::BackgroundModelClear>();
    o.message::<email::BackgroundModelState>();
    // Live information.
    o.plain::<live_information::WeatherService>();
    o.plain::<live_information::TownSummary>();
    o.message::<live_information::LiveInformationSettingsRead>();
    o.message::<live_information::LiveInformationSettingsWrite>();
    o.message::<live_information::LiveInformationSettings>();
    o.plain::<live_information::LiveInformationKind>();
    o.message::<live_information::LiveInformationTest>();
    o.message::<live_information::LiveInformationTested>();
    o.message::<live_information::TownsFind>();
    o.message::<live_information::TownsFound>();
    // Usage limits.
    o.plain::<usage_limits::UsageService>();
    o.plain::<usage_limits::UsageUnit>();
    o.plain::<usage_limits::UsageAmount>();
    o.plain::<usage_limits::UsageLimit>();
    o.plain::<usage_limits::ServiceUsage>();
    o.message::<usage_limits::UsageLimitsRead>();
    o.plain::<usage_limits::UsageBalanceWarning>();
    o.message::<usage_limits::UsageLimitsSettingsWrite>();
    o.message::<usage_limits::UsageLimitsState>();
    // Signing in with Google.
    o.message::<google_sign_in::SignInMethodsRead>();
    o.message::<google_sign_in::SignInMethods>();
    o.message::<google_sign_in::GoogleSignInStart>();
    o.message::<google_sign_in::GoogleCode>();
    o.message::<google_sign_in::GoogleSignInCheck>();
    o.message::<google_sign_in::GoogleSignInCancel>();
    o.message::<google_sign_in::GoogleWaiting>();
    o.plain::<google_sign_in::GoogleRefusedReason>();
    o.message::<google_sign_in::GoogleRefused>();
    o.plain::<google_sign_in::GoogleAccount>();
    o.message::<google_sign_in::GoogleAccountsRead>();
    o.message::<google_sign_in::GoogleAccounts>();
    o.message::<google_sign_in::GoogleAccountLink>();
    o.message::<google_sign_in::GoogleAccountLinkCheck>();
    o.message::<google_sign_in::GoogleAccountLinkCancel>();
    o.message::<google_sign_in::GoogleAccountUnlink>();
    o.message::<google_sign_in::GoogleSettingsRead>();
    o.message::<google_sign_in::GoogleSettingsWrite>();
    o.message::<google_sign_in::GoogleSettings>();
    o.message::<google_sign_in::GoogleSettingsTest>();
    o.message::<google_sign_in::GoogleSettingsTested>();
    // Media sources.
    o.plain::<media::MediaSourceKind>();
    o.plain::<media::MediaFindKind>();
    o.plain::<media::MediaSourceSummary>();
    o.plain::<media::MediaPlayback>();
    o.plain::<media::MediaItem>();
    o.plain::<media::MediaAlbum>();
    o.plain::<media::MediaArtist>();
    o.message::<media::MediaSourcesList>();
    o.message::<media::MediaSourcesListed>();
    o.message::<media::MediaSourceConnect>();
    o.message::<media::MediaSourceConnected>();
    o.message::<media::MediaSourceTest>();
    o.message::<media::MediaSourceTested>();
    o.message::<media::MediaSourceRemove>();
    o.message::<media::MediaSourceRemoved>();
    o.message::<media::MediaFind>();
    o.message::<media::MediaFound>();
    o.message::<media::MediaPlay>();
    o.message::<media::MediaPlayReady>();
    o.message::<media::MediaBrowseSources>();
    o.message::<media::MediaBrowseSourcesListed>();
    o.message::<media::MediaBrowseArtists>();
    o.message::<media::MediaArtistsListed>();
    o.message::<media::MediaBrowseAlbums>();
    o.message::<media::MediaAlbumsListed>();
    o.message::<media::MediaBrowseAlbumTracks>();
    o.message::<media::MediaAlbumTracksListed>();
    // Device copy.
    o.message::<device_copy::DeviceIdentityRead>();
    o.message::<device_copy::DeviceIdentity>();
    o.plain::<device_copy::DeviceSettingValue>();
    o.message::<device_copy::DeviceSettingsRead>();
    o.message::<device_copy::DeviceSettings>();
    o.plain::<device_copy::DeviceSettingChange>();
    o.message::<device_copy::DeviceSettingsSave>();
    o.plain::<device_copy::DeviceSettingSaveOutcome>();
    o.plain::<device_copy::DeviceSettingResult>();
    o.message::<device_copy::DeviceSettingsSaved>();
    o.message::<device_copy::DeviceSettingsChanged>();
    o.message::<device_copy::DeviceFigurePackageChanged>();
    o.message::<device_copy::DeviceCopyReadFailed>();
    o.plain::<device_copy::DeviceCopySaveFailure>();
    o.message::<device_copy::DeviceCopySaveFailed>();
    o.plain::<device_copy::WaitingRegistration>();
    o.message::<device_copy::DeviceWaitingRegistrationSave>();
    o.message::<device_copy::DeviceWaitingRegistrationRead>();
    o.message::<device_copy::DeviceWaitingRegistrationForget>();
    o.message::<device_copy::DeviceWaitingRegistration>();
    o.message::<device_copy::DeviceTimersRead>();
    o.message::<device_copy::DeviceTimers>();
    o.message::<device_copy::DeviceTimersChanged>();
    o.message::<device_copy::DeviceTimerRingsRead>();
    o.plain::<device_copy::DeviceTimerRingState>();
    o.plain::<device_copy::DeviceTimerRing>();
    o.message::<device_copy::DeviceTimerRings>();
    o.plain::<device_copy::DeviceSoundingRing>();
    o.message::<device_copy::DeviceTimersSounding>();
    o.message::<device_copy::DeviceListsRead>();
    o.message::<device_copy::DeviceLists>();
    o.message::<device_copy::DeviceListsChanged>();
    o.message::<device_copy::DeviceEndedSharesSeen>();
    o.message::<device_copy::DeviceSyncStateRead>();
    o.plain::<device_copy::DeviceWaitingChange>();
    o.plain::<device_copy::DeviceChangeRefusal>();
    o.plain::<device_copy::DeviceRefusedRecordKind>();
    o.plain::<device_copy::DeviceTimerValue>();
    o.plain::<device_copy::DeviceChangeValue>();
    o.plain::<device_copy::DeviceRefusedChange>();
    o.message::<device_copy::DeviceRefusedChangeUseMine>();
    o.message::<device_copy::DeviceRefusedChangeDismiss>();
    o.message::<device_copy::DeviceRefusedChangeSettled>();
    o.message::<device_copy::DeviceSyncState>();
    o.message::<device_copy::DeviceSyncStateChanged>();
    o.message::<device_copy::DeviceEnrolmentRead>();
    o.message::<device_copy::DeviceEnrolment>();
    o.message::<device_copy::DeviceEnrolmentChanged>();
    o.message::<device_copy::DeviceClosedCardsRead>();
    o.message::<device_copy::DeviceCardClose>();
    o.message::<device_copy::DeviceWakeWordCardClose>();
    o.message::<device_copy::DeviceClosedCards>();
    o.message::<device_copy::DeviceWebAppListeningRead>();
    o.message::<device_copy::DeviceWebAppListeningChoose>();
    o.message::<device_copy::DeviceWebAppListening>();
    o.message::<device_copy::DeviceListCreate>();
    o.message::<device_copy::DeviceListRename>();
    o.message::<device_copy::DeviceListKindChange>();
    o.message::<device_copy::DeviceListDelete>();
    o.message::<device_copy::DeviceListItemAdd>();
    o.message::<device_copy::DeviceListItemChange>();
    o.message::<device_copy::DeviceListItemRemove>();
    o.message::<device_copy::DeviceListMakePrivate>();
    o.message::<device_copy::DeviceListShare>();
    o.message::<device_copy::DeviceListSaved>();
    o.message::<device_copy::DeviceTimerSet>();
    o.message::<device_copy::DeviceTimerPause>();
    o.message::<device_copy::DeviceTimerResume>();
    o.message::<device_copy::DeviceTimerExtend>();
    o.message::<device_copy::DeviceTimerCancel>();
    o.message::<device_copy::DeviceTimerRestart>();
    o.message::<device_copy::DeviceTimerChange>();
    o.message::<device_copy::DeviceTimerStop>();
    o.message::<device_copy::DeviceTimerSnooze>();
    o.message::<device_copy::DeviceTimerSaved>();
    o.message::<device_copy::DeviceLayoutRead>();
    o.message::<device_copy::DeviceLayout>();
    o.message::<device_copy::DeviceLayoutsChanged>();
    o.message::<device_copy::DeviceNotificationsRead>();
    o.message::<device_copy::DeviceNotifications>();
    o.plain::<device_copy::DevicePerson>();
    o.message::<device_copy::DevicePeopleRead>();
    o.message::<device_copy::DevicePeople>();
    o.message::<device_copy::DevicePeopleChanged>();
    o.message::<device_copy::DevicePersonPhotoRead>();
    o.message::<device_copy::DevicePersonPhoto>();
    o.message::<device_copy::DeviceFigurePackageRead>();
    o.message::<device_copy::DeviceFigurePackage>();
    o.message::<device_copy::DeviceWallpaperRead>();
    o.plain::<device_copy::DeviceWallpaperPictureRef>();
    o.plain::<device_copy::DeviceWallpaperGallery>();
    o.message::<device_copy::DeviceWallpaper>();
    o.message::<device_copy::DeviceWallpaperChanged>();
    o.message::<device_copy::DeviceWallpaperPictureRead>();
    o.message::<device_copy::DeviceWallpaperPictureBytes>();
    o.message::<device_copy::DeviceRoomLightReadingSave>();
    o.message::<device_copy::DeviceRoomLightReadingsRead>();
    o.plain::<device_copy::DeviceRoomLightHourlyReading>();
    o.message::<device_copy::DeviceRoomLightReadings>();
    // Admin logs.
    o.plain::<admin_logs::LogFilter>();
    o.plain::<admin_logs::LogPagePosition>();
    o.plain::<admin_logs::RequestTimelineStep>();
    o.plain::<admin_logs::RequestTimelineScreen>();
    o.plain::<admin_logs::RequestToolOutcome>();
    o.plain::<admin_logs::RequestTimelineToolCall>();
    o.plain::<admin_logs::RequestWords>();
    o.plain::<admin_logs::RequestTimelineEntry>();
    o.plain::<admin_logs::SummoningDecisionScore>();
    o.plain::<admin_logs::SummoningDecisionEntry>();
    o.plain::<admin_logs::SettingChangeLogEntry>();
    o.plain::<admin_logs::AdminAccessKind>();
    o.plain::<admin_logs::AdminAccessEntry>();
    o.message::<admin_logs::ListRequestTimelines>();
    o.message::<admin_logs::RequestTimelinesListed>();
    o.message::<admin_logs::ListSummoningDecisions>();
    o.message::<admin_logs::SummoningDecisionsListed>();
    o.message::<admin_logs::ListSettingChanges>();
    o.message::<admin_logs::SettingChangesListed>();
    o.message::<admin_logs::UndoSettingChange>();
    o.message::<admin_logs::SettingChangeUndone>();
    o.message::<admin_logs::ListAdminAccess>();
    o.message::<admin_logs::AdminAccessListed>();
    // Wallpapers.
    o.plain::<wallpapers::WallpaperPicture>();
    o.plain::<wallpapers::WallpaperGallery>();
    o.plain::<wallpapers::WallpaperPictureAdded>();
    o.plain::<wallpapers::DeviceWallpaperPicture>();
    o.plain::<wallpapers::DeviceGallery>();
    o.message::<wallpapers::WallpaperGalleriesRead>();
    o.message::<wallpapers::WallpaperGalleries>();
    o.message::<wallpapers::WallpaperGallerySave>();
    o.message::<wallpapers::WallpaperGallerySaved>();
    o.message::<wallpapers::WallpaperGalleryRemove>();
    o.message::<wallpapers::WallpaperGalleryRemoved>();
    o.message::<wallpapers::WallpaperPictureRemove>();
    o.message::<wallpapers::WallpaperPictureRemoved>();
    o.message::<wallpapers::WallpaperPicturesReorder>();
    o.message::<wallpapers::WallpaperPicturesReordered>();
    o.message::<wallpapers::WallpaperAssign>();
    o.message::<wallpapers::WallpaperAssigned>();
    o.plain::<wallpapers::GallerySavedEvent>();
    o.plain::<wallpapers::GalleryRemovedEvent>();
    o.plain::<wallpapers::GalleryPictureAddedEvent>();
    o.plain::<wallpapers::GalleryPictureRemovedEvent>();
    o.plain::<wallpapers::GalleryPicturesReorderedEvent>();
    // Vendor tools.
    o.plain::<vendor_tools::VendorToolName>();
    o.plain::<vendor_tools::InstallStage>();
    o.plain::<vendor_tools::SignInStage>();
    o.plain::<vendor_tools::SignInWarning>();
    o.plain::<vendor_tools::VendorToolState>();
    o.message::<vendor_tools::VendorToolsList>();
    o.message::<vendor_tools::VendorToolsStates>();
    o.message::<vendor_tools::VendorToolInstall>();
    o.message::<vendor_tools::VendorToolUpdate>();
    o.message::<vendor_tools::VendorToolSignIn>();
    o.message::<vendor_tools::VendorToolSignInCode>();
    o.message::<vendor_tools::VendorToolSignInCancel>();
    o.message::<vendor_tools::VendorToolStateChanged>();
    o.message::<vendor_tools::VendorToolRefused>();
    o.plain::<update::DatabaseCopy>();
    o.message::<update::DatabaseCopiesList>();
    o.message::<update::DatabaseCopies>();
    o.message::<update::DatabaseCopyRemove>();
    o.message::<update::CopyRemovalGet>();
    o.message::<update::CopyRemovalSet>();
    o.message::<update::CopyRemoval>();
    o.message::<update::UpdateRefused>();
    // Models.
    o.plain::<models::ModelKind>();
    o.plain::<models::ModelDownloadStage>();
    o.plain::<models::ModelState>();
    o.message::<models::ModelsList>();
    o.message::<models::ModelsDownload>();
    o.message::<models::ModelsStates>();
    // Feedback from the apps.
    o.message::<feedback::FileFeedback>();
    o.message::<feedback::FeedbackFiled>();
    o.message::<feedback::FeedbackRefused>();
    o.message::<feedback::DescribeReportDevice>();
    o.message::<feedback::ReportDeviceDescribed>();
    o.message::<feedback::ReportsChanged>();
    o.message::<feedback::DeviceFeedbackFile>();
    o.plain::<feedback::FeedbackOutcome>();
    o.message::<feedback::DeviceFeedbackOutcome>();
    // Composed cards.
    o.message::<a2ui::ComposedCard>();
    o.message::<a2ui::CardAnswer>();
    o.message::<a2ui::CardEntered>();
    o.plain::<a2ui::CardAnswerOutcome>();
    o.message::<a2ui::CardAnswerResult>();
    o.message::<a2ui::CardValues>();
    o.message::<a2ui::CardValuesResult>();
    // Add new types here. A message body uses `o.message`, so it also joins `Messages`.
    o.finish()
}

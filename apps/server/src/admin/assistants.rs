//! The assistant messages of the admin panel.
//!
//! An admin may do everything. A member sees, makes, changes, removes and
//! assigns only their own assistants, and puts them only on their own
//! personal devices.

use std::collections::BTreeSet;

use heem_core::ports::permission::Actor;
use heem_core::ports::text_to_speech::ElevenLabsSettings;
use heem_core::ports::{PortError, PortErrorKind};
use heem_core::settings::{SPEECH_VOICE, SettingOwner};
use heem_modules::AssistantModules;
use heem_protocol::admin::{
    AdminRefusedReason, AssignAssistant, AssistantChanged, AssistantCreated, AssistantDraft,
    AssistantFound, AssistantOwner, AssistantRecord, AssistantRemoved, AssistantsListed,
    ChangeAssistant, CreateAssistant, DeviceChoice, ElevenLabsVoice, FigureChoice, GetAssistant,
    ListAssistants, ModuleChoice, RemoveAssistant, WakePhrase,
};
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::{Envelope, MessageId};
use rusqlite::OptionalExtension;

use super::Admin;
use super::permit::{admin_only, admin_or_active_own_device};
use crate::assistants::cloud_voice_settings::{are_valid, store_elevenlabs_settings};
use crate::assistants::{
    Assistant, AssistantDevices, AssistantFigure, AssistantWakePhrase, Guarded, NewAssistant,
};
use crate::enrolment::{
    HIGHEST_STRICTNESS_PERCENT, LOWEST_STRICTNESS_PERCENT, store_strictness_percent,
    stored_strictness_percent,
};
use crate::voice::CloudCompany;

fn owner_of(owner: &AssistantOwner) -> Option<PersonId> {
    match owner {
        AssistantOwner::Household => None,
        AssistantOwner::Person { person } => Some(person.clone()),
    }
}

/// The people whose devices gain or lose the assistant: the devices in only
/// one of the two sets, `Every` expanded to `all_devices`.
fn owners_of_changed_devices(
    before: &AssistantDevices,
    after: &AssistantDevices,
    all_devices: &[(DeviceId, Option<PersonId>)],
) -> BTreeSet<PersonId> {
    all_devices
        .iter()
        .filter(|(device, _)| before.contains(device) != after.contains(device))
        .filter_map(|(_, owner)| owner.clone())
        .collect()
}

fn devices_of(choice: &DeviceChoice) -> AssistantDevices {
    match choice {
        DeviceChoice::All => AssistantDevices::Every,
        DeviceChoice::Chosen { devices } => {
            AssistantDevices::Named(devices.iter().cloned().collect())
        }
    }
}

fn new_assistant(draft: AssistantDraft) -> Result<NewAssistant, ()> {
    let mut wake_phrases = Vec::new();
    for phrase in draft.wake_phrases {
        let mut spellings = phrase.spellings.into_iter();
        let first = spellings.next().filter(|first| !first.trim().is_empty());
        let Some(phrase) = first else {
            return Err(());
        };
        wake_phrases.push(AssistantWakePhrase {
            phrase,
            other_spellings: spellings.collect(),
        });
    }
    Ok(NewAssistant {
        name: draft.name,
        language: draft.language,
        // An assistant with a person owner is never a guest assistant (decision 1536).
        serves_guests: draft.serves_guests && owner_of(&draft.owner).is_none(),
        owner: owner_of(&draft.owner),
        shared_with_household: draft.shared_with_household,
        personality: draft.personality,
        way_of_talking: draft.way_of_talking,
        provider_name: draft.provider_name,
        model_name: draft.model_name,
        devices: devices_of(&draft.devices),
        modules: match draft.modules {
            ModuleChoice::All => AssistantModules::All,
            ModuleChoice::Named { module_names } => {
                AssistantModules::Named(module_names.into_iter().collect())
            }
        },
        wake_phrases,
        voice_id: draft.voice_id,
        figure: draft.figure.map(|figure| AssistantFigure {
            figure_id: figure.figure_id,
            choices: figure.choices,
        }),
    })
}

fn record_of(assistant: Assistant) -> AssistantRecord {
    AssistantRecord {
        assistant: assistant.id,
        name: assistant.name,
        language: assistant.language,
        serves_guests: assistant.serves_guests,
        owner: match assistant.owner {
            None => AssistantOwner::Household,
            Some(person) => AssistantOwner::Person { person },
        },
        shared_with_household: assistant.shared_with_household,
        personality: assistant.personality,
        way_of_talking: assistant.way_of_talking,
        provider_name: assistant.provider_name,
        model_name: assistant.model_name,
        modules: match assistant.modules {
            AssistantModules::All => ModuleChoice::All,
            AssistantModules::Named(names) => ModuleChoice::Named {
                module_names: names.into_iter().collect(),
            },
        },
        wake_phrases: assistant
            .wake_phrases
            .iter()
            .map(|phrase| WakePhrase {
                spellings: phrase.spellings(),
            })
            .collect(),
        voice_id: assistant.voice_id,
        figure: assistant.figure.map(|figure| FigureChoice {
            figure_id: figure.figure_id,
            choices: figure.choices,
        }),
        devices: match assistant.devices {
            AssistantDevices::Every => DeviceChoice::All,
            AssistantDevices::Named(devices) => DeviceChoice::Chosen {
                devices: devices.into_iter().collect(),
            },
        },
        listen_after_wake_ms: None,
        strictness_percent: None,
        elevenlabs_voice: None,
    }
}

/// The record with only the devices the actor may see in its chosen devices;
/// `None` is every device (an admin).
fn without_devices(
    mut record: AssistantRecord,
    visible: &Option<BTreeSet<DeviceId>>,
) -> AssistantRecord {
    if let (DeviceChoice::Chosen { devices }, Some(visible)) = (&mut record.devices, visible) {
        devices.retain(|device| visible.contains(device));
    }
    record
}

fn is_own(actor: &Actor, assistant: &Assistant) -> bool {
    assistant.owner.is_some() && assistant.owner == actor.person
}

/// An admin sees every assistant, a member only their own (decision 1370).
pub(super) fn may_see(actor: &Actor, assistant: &Assistant) -> bool {
    admin_only(actor) || is_own(actor, assistant)
}

/// What the panel shows a member whose create is refused for lack of a
/// household assistant.
const NO_HOUSEHOLD_ASSISTANT: &str = "Ask an admin to set up the household's assistant first";

/// The provider and model a member's assistant gets: a member may not list the
/// AI providers, so the draft's choice is ignored. A new assistant takes those
/// of the household's first assistant (the create is refused when there is
/// none), a changed one keeps its own.
// QUESTION (lead): a member's assistant uses the household default provider and model.
fn member_provider_of(existing: Option<&Assistant>, all: &[Assistant]) -> (String, String) {
    let source = existing.or_else(|| all.iter().find(|assistant| assistant.owner.is_none()));
    source
        .map(|assistant| {
            (
                assistant.provider_name.clone(),
                assistant.model_name.clone(),
            )
        })
        .unwrap_or_default()
}

/// The devices to store for a member's write: the stored assignment when it is
/// on every device (a member cannot narrow it), otherwise the chosen devices
/// and the stored ones the member does not see. `shown` is `None` for an admin,
/// whose choice is stored as it is.
fn merged_devices(
    stored: &AssistantDevices,
    chosen: AssistantDevices,
    shown: &Option<BTreeSet<DeviceId>>,
) -> AssistantDevices {
    match (stored, chosen, shown) {
        (AssistantDevices::Every, _, Some(_)) => AssistantDevices::Every,
        (AssistantDevices::Named(stored), AssistantDevices::Named(mut chosen), Some(shown)) => {
            chosen.extend(stored.difference(shown).cloned());
            AssistantDevices::Named(chosen)
        }
        // The stored row is on chosen devices (an admin narrowed it after the
        // member's early check): a member's "All devices" must not widen it.
        (AssistantDevices::Named(_), AssistantDevices::Every, Some(_)) => stored.clone(),
        (_, chosen, _) => chosen,
    }
}

/// The voice a member's write stores: only an admin chooses a cloud voice, as it
/// spends the household's key (decision 2215). One an admin chose stays.
fn members_voice(chosen: Option<String>, stored: Option<&String>) -> Option<String> {
    let is_cloud = chosen
        .as_deref()
        .is_some_and(|voice_id| CloudCompany::of_voice(voice_id).is_some());
    if is_cloud { stored.cloned() } else { chosen }
}

/// What a member's write stores, computed from the row read inside the write
/// transaction: the protected fields (provider, model, owner, guest service,
/// a cloud voice)
/// and the hidden device assignments come from that row. `shown` is `None` for
/// an admin, whose draft is stored as it is.
fn merged_for_actor(
    current: &Assistant,
    mut new: NewAssistant,
    shown: &Option<BTreeSet<DeviceId>>,
) -> NewAssistant {
    if shown.is_some() {
        new.provider_name = current.provider_name.clone();
        new.model_name = current.model_name.clone();
        new.owner = current.owner.clone();
        new.serves_guests = current.serves_guests;
        new.voice_id = members_voice(new.voice_id, current.voice_id.as_ref());
    }
    new.devices = merged_devices(&current.devices, new.devices, shown);
    new
}

/// The owner a member may give an assistant: themselves.
fn is_self(actor: &Actor, owner: &Option<PersonId>) -> bool {
    owner.is_some() && *owner == actor.person
}

/// Store the listening time of the assistant inside the transaction that
/// writes the assistant; `None` removes it, so the default counts.
fn store_listening_window(
    transaction: &rusqlite::Transaction<'_>,
    id: &AssistantId,
    listen_after_wake_ms: Option<u32>,
) -> rusqlite::Result<()> {
    match listen_after_wake_ms {
        Some(milliseconds) => transaction.execute(
            "INSERT INTO assistant_listening_windows (assistant_id, listen_after_wake_ms)
             VALUES (?1, ?2)
             ON CONFLICT (assistant_id)
             DO UPDATE SET listen_after_wake_ms = excluded.listen_after_wake_ms",
            rusqlite::params![id.0, milliseconds],
        ),
        None => transaction.execute(
            "DELETE FROM assistant_listening_windows WHERE assistant_id = ?1",
            [&id.0],
        ),
    }
    .map(|_| ())
}

/// The settings of an assistant that have a table of their own.
struct OwnSettings {
    listen_after_wake_ms: Option<u32>,
    strictness_percent: Option<u8>,
    elevenlabs: Option<ElevenLabsSettings>,
}

impl OwnSettings {
    /// Those of a draft. The strictness decides who is recognised, and a cloud voice spends
    /// the household's key, so only an admin sets these; a member's draft, and a draft
    /// without them, keeps what is stored.
    fn of_draft(actor: &Actor, draft: &AssistantDraft) -> Self {
        let is_admin = admin_only(actor);
        Self {
            listen_after_wake_ms: draft.listen_after_wake_ms,
            strictness_percent: draft.strictness_percent.filter(|_| is_admin),
            elevenlabs: draft
                .elevenlabs_voice
                .clone()
                .filter(|_| is_admin)
                .map(ElevenLabsSettings::from),
        }
    }

    /// Store them inside the transaction that writes the assistant.
    fn store(
        &self,
        transaction: &rusqlite::Transaction<'_>,
        id: &AssistantId,
    ) -> rusqlite::Result<()> {
        store_listening_window(transaction, id, self.listen_after_wake_ms)?;
        if let Some(percent) = self.strictness_percent {
            store_strictness_percent(transaction, id, percent)?;
        }
        if let Some(settings) = &self.elevenlabs {
            store_elevenlabs_settings(transaction, id, settings)?;
        }
        Ok(())
    }
}

impl Admin {
    /// The stored listening time of the assistant, `None` when it uses the default.
    fn listening_window_of(&self, id: &AssistantId) -> Result<Option<u32>, PortError> {
        let stored: Option<i64> = self.database.with(|connection| {
            connection
                .query_row(
                    "SELECT listen_after_wake_ms FROM assistant_listening_windows
                     WHERE assistant_id = ?1",
                    [&id.0],
                    |row| row.get(0),
                )
                .optional()
        })?;
        Ok(stored.and_then(|milliseconds| u32::try_from(milliseconds).ok()))
    }

    /// The record of an assistant, with the settings that have a table of their own.
    fn record_with_window(&self, assistant: Assistant) -> Result<AssistantRecord, PortError> {
        let listen_after_wake_ms = self.listening_window_of(&assistant.id)?;
        let strictness_percent = stored_strictness_percent(&self.database, &assistant.id)?;
        let elevenlabs = self.assistants.elevenlabs_settings(&assistant.id)?;
        let mut record = record_of(assistant);
        record.listen_after_wake_ms = listen_after_wake_ms;
        record.strictness_percent = strictness_percent;
        record.elevenlabs_voice = elevenlabs.map(ElevenLabsVoice::from);
        Ok(record)
    }

    pub(super) fn handle_assistants(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        let result = match envelope.kind.as_str() {
            "assistants.list" => self
                .decode::<ListAssistants>(envelope)
                .map(|_| self.list_assistants(actor, re)),
            "assistants.get" => self
                .decode::<GetAssistant>(envelope)
                .map(|message| self.get_assistant(actor, re, &message.assistant)),
            "assistants.create" => self
                .decode::<CreateAssistant>(envelope)
                .map(|message| self.create_assistant(actor, re, message.draft)),
            "assistants.change" => self
                .decode::<ChangeAssistant>(envelope)
                .map(|message| self.change_assistant(actor, re, &message.assistant, message.draft)),
            "assistants.remove" => self
                .decode::<RemoveAssistant>(envelope)
                .map(|message| self.remove_assistant(actor, re, &message.assistant)),
            "assistants.assign" => self
                .decode::<AssignAssistant>(envelope)
                .map(|message| self.assign_assistant(actor, re, message)),
            _ => return Ok(false),
        };
        if let Some(Err(error)) = result {
            self.refuse(
                actor,
                re,
                AdminRefusedReason::ServiceFailed,
                Some(error.to_string()),
            );
        }
        Ok(true)
    }

    /// The devices a member's answers show: their own active devices. `None`
    /// for an admin, who sees every device. The stored assignments keep the
    /// others (another person's devices, removed devices).
    fn shown_devices(&self, actor: &Actor) -> Result<Option<BTreeSet<DeviceId>>, PortError> {
        if admin_only(actor) {
            return Ok(None);
        }
        Ok(Some(
            self.identity
                .list_devices()?
                .into_iter()
                .filter(|device| !device.revoked && device.person == actor.person)
                .map(|device| device.id)
                .collect(),
        ))
    }

    /// The stored devices as the actor sees them.
    fn visible_devices(
        &self,
        actor: &Actor,
        devices: &AssistantDevices,
    ) -> Result<AssistantDevices, PortError> {
        Ok(match (devices, self.shown_devices(actor)?) {
            (AssistantDevices::Named(named), Some(shown)) => {
                AssistantDevices::Named(named.intersection(&shown).cloned().collect())
            }
            (devices, _) => devices.clone(),
        })
    }

    fn list_assistants(&self, actor: &Actor, re: MessageId) -> Result<(), PortError> {
        let hidden = self.shown_devices(actor)?;
        let shown: Vec<Assistant> = self
            .assistants
            .list()?
            .into_iter()
            .filter(|assistant| may_see(actor, assistant))
            .collect();
        // One entry per other person whose assistants are shown.
        let owners: BTreeSet<&PersonId> = shown
            .iter()
            .filter_map(|assistant| assistant.owner.as_ref())
            .collect();
        for owner in owners {
            self.access_log
                .note(actor, owner, AdminAccessKind::Read, "assistants.list");
        }
        let assistants = shown
            .into_iter()
            .map(|assistant| {
                Ok(without_devices(
                    self.record_with_window(assistant)?,
                    &hidden,
                ))
            })
            .collect::<Result<Vec<_>, PortError>>()?;
        let household_voice = self
            .settings
            .values()
            .value(&SettingOwner::Household, SPEECH_VOICE)?;
        let household_voice_company = household_voice
            .as_ref()
            .and_then(|voice_id| CloudCompany::of_voice(voice_id.as_str()?))
            .map(|(company, _)| company.provider_name().to_string());
        self.reply(
            actor,
            re,
            &AssistantsListed {
                assistants,
                household_voice_company,
            },
        );
        Ok(())
    }

    fn get_assistant(
        &self,
        actor: &Actor,
        re: MessageId,
        id: &AssistantId,
    ) -> Result<(), PortError> {
        match self.assistants.get(id)? {
            None => self.refuse(actor, re, AdminRefusedReason::NotFound, None),
            Some(assistant) if !may_see(actor, &assistant) => {
                self.deny(actor, re, "this assistant is not yours or shared with you");
            }
            Some(assistant) => {
                self.note_assistant_access(
                    actor,
                    &assistant,
                    AdminAccessKind::Read,
                    "assistants.get",
                );
                self.reply(
                    actor,
                    re,
                    &AssistantFound {
                        assistant: without_devices(
                            self.record_with_window(assistant)?,
                            &self.shown_devices(actor)?,
                        ),
                    },
                )
            }
        }
        Ok(())
    }

    fn create_assistant(
        &self,
        actor: &Actor,
        re: MessageId,
        mut draft: AssistantDraft,
    ) -> Result<(), PortError> {
        if !admin_only(actor) && !is_self(actor, &owner_of(&draft.owner)) {
            self.deny(actor, re, "a member may only make their own assistants");
            return Ok(());
        }
        if !admin_only(actor) {
            let all = self.assistants.list()?;
            if !all.iter().any(|assistant| assistant.owner.is_none()) {
                // Nothing to copy the provider and model from (decision 1542).
                self.deny(actor, re, NO_HOUSEHOLD_ASSISTANT);
                return Ok(());
            }
            (draft.provider_name, draft.model_name) = member_provider_of(None, &all);
            draft.voice_id = members_voice(draft.voice_id, None);
        }
        let own_settings = OwnSettings::of_draft(actor, &draft);
        let Some(new) = self.checked(actor, re, draft)? else {
            return Ok(());
        };
        if !self.may_put_on(actor, &new.devices)? {
            self.deny(
                actor,
                re,
                "a member may only use their own personal devices",
            );
            return Ok(());
        }
        let created = self
            .assistants
            .create_with(new, |transaction, id| own_settings.store(transaction, id))?;
        self.note_assistant_access(
            actor,
            &created,
            AdminAccessKind::Change,
            "assistants.create",
        );
        self.reply(
            actor,
            re,
            &AssistantCreated {
                assistant: without_devices(
                    self.record_with_window(created.clone())?,
                    &self.shown_devices(actor)?,
                ),
            },
        );
        self.push_assigned(None, Some(&created.devices));
        Ok(())
    }

    fn change_assistant(
        &self,
        actor: &Actor,
        re: MessageId,
        id: &AssistantId,
        mut draft: AssistantDraft,
    ) -> Result<(), PortError> {
        let Some(existing) = self.assistants.get(id)? else {
            self.refuse(actor, re, AdminRefusedReason::NotFound, None);
            return Ok(());
        };
        if !admin_only(actor)
            && !(is_own(actor, &existing) && is_self(actor, &owner_of(&draft.owner)))
        {
            self.deny(actor, re, "a member may only change their own assistants");
            return Ok(());
        }
        if !admin_only(actor) {
            (draft.provider_name, draft.model_name) = member_provider_of(Some(&existing), &[]);
        }
        // Checked before the draft, so a member's removed device is refused
        // as an unknown one.
        let chosen = devices_of(&draft.devices);
        if chosen != self.visible_devices(actor, &existing.devices)?
            && !self.may_put_on(actor, &chosen)?
        {
            self.deny(
                actor,
                re,
                "a member may only use their own personal devices",
            );
            return Ok(());
        }
        let own_settings = OwnSettings::of_draft(actor, &draft);
        let Some(new) = self.checked(actor, re, draft)? else {
            return Ok(());
        };
        let shown = self.shown_devices(actor)?;
        // A member's ownership is read again inside the write transaction,
        // and what a member may not change is taken from that row.
        let required_owner = (!admin_only(actor)).then(|| actor.person.clone()).flatten();
        let changed = match self.assistants.update_merging(
            id,
            required_owner.as_ref(),
            |current| merged_for_actor(current, new, &shown),
            |transaction, id| own_settings.store(transaction, id),
        )? {
            Guarded::Done(changed) => changed,
            Guarded::NotFound => {
                self.refuse(actor, re, AdminRefusedReason::NotFound, None);
                return Ok(());
            }
            Guarded::NotOwned => {
                self.deny(actor, re, "a member may only change their own assistants");
                return Ok(());
            }
        };
        // The previous and the new owner, and the owners of the devices that
        // lose or gain the assistant, once each.
        let mut owners: BTreeSet<PersonId> = existing
            .owner
            .iter()
            .chain(changed.owner.iter())
            .cloned()
            .collect();
        owners.extend(self.owners_of_changed_devices(&existing.devices, &changed.devices)?);
        for owner in &owners {
            self.access_log
                .note(actor, owner, AdminAccessKind::Change, "assistants.change");
        }
        self.reply(
            actor,
            re,
            &AssistantChanged {
                assistant: without_devices(
                    self.record_with_window(changed.clone())?,
                    &self.shown_devices(actor)?,
                ),
            },
        );
        self.push_assigned(Some(&existing.devices), Some(&changed.devices));
        Ok(())
    }

    /// The people whose working devices gain or lose the assistant.
    fn owners_of_changed_devices(
        &self,
        before: &AssistantDevices,
        after: &AssistantDevices,
    ) -> Result<BTreeSet<PersonId>, PortError> {
        let all_devices: Vec<(DeviceId, Option<PersonId>)> = self
            .identity
            .list_devices()?
            .into_iter()
            .filter(|record| !record.revoked)
            .map(|record| (record.id, record.person))
            .collect();
        Ok(owners_of_changed_devices(before, after, &all_devices))
    }

    /// Note an admin's read or change of an assistant that belongs to a person.
    fn note_assistant_access(
        &self,
        actor: &Actor,
        assistant: &Assistant,
        kind: AdminAccessKind,
        request_type: &str,
    ) {
        if let Some(person) = &assistant.owner {
            self.access_log.note(actor, person, kind, request_type);
        }
    }

    fn remove_assistant(
        &self,
        actor: &Actor,
        re: MessageId,
        id: &AssistantId,
    ) -> Result<(), PortError> {
        let Some(existing) = self.assistants.get(id)? else {
            self.refuse(actor, re, AdminRefusedReason::NotFound, None);
            return Ok(());
        };
        if !admin_only(actor) && !is_own(actor, &existing) {
            self.deny(actor, re, "a member may only remove their own assistants");
            return Ok(());
        }
        // A member's ownership is read again inside the write transaction.
        let required_owner = (!admin_only(actor)).then(|| actor.person.clone()).flatten();
        match self.assistants.remove_checked(id, required_owner.as_ref()) {
            Ok(Guarded::NotOwned) => {
                self.deny(actor, re, "a member may only remove their own assistants");
                Ok(())
            }
            Ok(Guarded::NotFound) => {
                self.refuse(actor, re, AdminRefusedReason::NotFound, None);
                Ok(())
            }
            Ok(Guarded::Done(())) => {
                self.note_assistant_access(
                    actor,
                    &existing,
                    AdminAccessKind::Change,
                    "assistants.remove",
                );
                self.reply(actor, re, &AssistantRemoved {});
                self.push_assigned(Some(&existing.devices), None);
                Ok(())
            }
            Err(error) if error.kind == PortErrorKind::Refused => {
                self.refuse(actor, re, AdminRefusedReason::LastAssistant, None);
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn assign_assistant(
        &self,
        actor: &Actor,
        re: MessageId,
        message: AssignAssistant,
    ) -> Result<(), PortError> {
        let Some(existing) = self.assistants.get(&message.assistant)? else {
            self.refuse(actor, re, AdminRefusedReason::NotFound, None);
            return Ok(());
        };
        let owner = owner_of(&message.owner);
        let devices = devices_of(&message.devices);
        if !admin_only(actor)
            && !(is_own(actor, &existing)
                && is_self(actor, &owner)
                && self.may_put_on(actor, &devices)?)
        {
            self.deny(
                actor,
                re,
                "a member may only put their own assistant on their own personal devices",
            );
            return Ok(());
        }
        if !self.owner_and_devices_exist(&owner, &devices)? {
            self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
            return Ok(());
        }
        let shown = self.shown_devices(actor)?;
        // A member's ownership is read again inside the write transaction,
        // and the assistant is built from that row.
        let required_owner = (!admin_only(actor)).then(|| actor.person.clone()).flatten();
        let changed = match self.assistants.update_merging(
            &message.assistant,
            required_owner.as_ref(),
            |current| {
                let mut new = NewAssistant::from(current.clone());
                // An assistant with a person owner is never a guest assistant (decision 1536).
                new.serves_guests = new.serves_guests && owner.is_none();
                new.owner = owner;
                new.devices = merged_devices(&current.devices, devices, &shown);
                new
            },
            |_, _| Ok(()),
        )? {
            Guarded::Done(changed) => changed,
            Guarded::NotFound => {
                self.refuse(actor, re, AdminRefusedReason::NotFound, None);
                return Ok(());
            }
            Guarded::NotOwned => {
                self.deny(
                    actor,
                    re,
                    "a member may only put their own assistant on their own personal devices",
                );
                return Ok(());
            }
        };
        // The person it is given to or taken from, and the people whose
        // devices gain or lose it.
        let mut people: BTreeSet<PersonId> = changed
            .owner
            .iter()
            .chain(existing.owner.iter())
            .cloned()
            .collect();
        people.extend(self.owners_of_changed_devices(&existing.devices, &changed.devices)?);
        for person in &people {
            self.access_log
                .note(actor, person, AdminAccessKind::Change, "assistants.assign");
        }
        self.reply(
            actor,
            re,
            &AssistantChanged {
                assistant: without_devices(
                    self.record_with_window(changed.clone())?,
                    &self.shown_devices(actor)?,
                ),
            },
        );
        self.push_assigned(Some(&existing.devices), Some(&changed.devices));
        Ok(())
    }

    /// Turn a draft into what is stored. A draft that is not valid is refused
    /// and `None`.
    fn checked(
        &self,
        actor: &Actor,
        re: MessageId,
        draft: AssistantDraft,
    ) -> Result<Option<NewAssistant>, PortError> {
        let modules_known = match &draft.modules {
            ModuleChoice::All => true,
            ModuleChoice::Named { module_names } => module_names
                .iter()
                .all(|name| self.module_names.contains(name)),
        };
        let name_given = !draft.name.trim().is_empty();
        // A listening time is from 1 to 60 seconds (decision 1438).
        let window_valid = draft
            .listen_after_wake_ms
            .is_none_or(|ms| (1_000..=60_000).contains(&ms));
        let strictness_valid = draft.strictness_percent.is_none_or(|percent| {
            (LOWEST_STRICTNESS_PERCENT..=HIGHEST_STRICTNESS_PERCENT).contains(&percent)
        });
        let voice_valid = draft
            .elevenlabs_voice
            .clone()
            .is_none_or(|voice| are_valid(&voice.into()));
        let settings_valid = window_valid && strictness_valid && voice_valid;
        let new = if modules_known && name_given && settings_valid {
            new_assistant(draft).ok()
        } else {
            None
        };
        let Some(new) = new else {
            self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
            return Ok(None);
        };
        if !self.owner_and_devices_exist(&new.owner, &new.devices)? {
            self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
            return Ok(None);
        }
        Ok(Some(new))
    }

    /// The owner is a person who is here, and the devices are devices that work.
    fn owner_and_devices_exist(
        &self,
        owner: &Option<PersonId>,
        devices: &AssistantDevices,
    ) -> Result<bool, PortError> {
        if let Some(person) = owner
            && !self
                .identity
                .person_by_id(person)?
                .is_some_and(|person| !person.removed)
        {
            return Ok(false);
        }
        if let AssistantDevices::Named(devices) = devices {
            for device in devices {
                // One that is signed out keeps its assistants, for when it is set up again.
                let record = self.identity.device_record(device)?;
                if record.is_none_or(|record| record.revoked) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// The actor may put an assistant on these devices: an admin anywhere, a
    /// member only on their own personal devices.
    fn may_put_on(&self, actor: &Actor, devices: &AssistantDevices) -> Result<bool, PortError> {
        if admin_only(actor) {
            return Ok(true);
        }
        match devices {
            AssistantDevices::Every => Ok(false),
            AssistantDevices::Named(devices) => {
                for device in devices {
                    if !admin_or_active_own_device(&self.identity, actor, device)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
        }
    }

    /// Tell every connected device the assistant was on or is on now what its
    /// assistants are, with the full list each. The person's apps are told their
    /// voice state, since the wake words they record may have changed.
    fn push_assigned(&self, before: Option<&AssistantDevices>, after: Option<&AssistantDevices>) {
        let targets: BTreeSet<DeviceId> = self
            .registry
            .connected_devices()
            .into_iter()
            .filter(|device| {
                before.is_some_and(|devices| devices.contains(device))
                    || after.is_some_and(|devices| devices.contains(device))
            })
            .collect();
        for device in targets {
            crate::figures::send_assistants_and_figures_to_device(
                &self.registry,
                &self.assistants,
                &device,
                || self.next_id(),
            );
        }
        crate::enrolment::send_voice_state_to_connected_people(
            &self.registry,
            &self.assistants,
            &self.identity,
            &crate::enrolment::DatabaseVoiceStore::new(self.database.clone()),
        );
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::permission::{Actor, Role as ActorRole};
    use heem_protocol::admin::{
        AssignAssistant, AssistantDraft, AssistantOwner, ChangeAssistant, CreateAssistant,
        DeviceChoice, ElevenLabsVoice, GetAssistant, ListAssistants, ModuleChoice, RemoveAssistant,
        WakePhrase,
    };
    use heem_protocol::ids::{AssistantId, DeviceId};
    use heem_protocol::people::Role;
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::DeviceKind;
    use serde_json::json;

    use super::super::testing::Harness;
    use super::{AssistantDevices, merged_devices, owners_of_changed_devices};
    use crate::identity::NewDevice;
    use heem_protocol::ids::PersonId;

    #[test]
    fn only_devices_that_lose_or_gain_the_assistant_count() {
        let alice_tablet = DeviceId("alice-tablet".into());
        let bob_phone = DeviceId("bob-phone".into());
        let all = [
            (alice_tablet.clone(), Some(PersonId("alice".into()))),
            (bob_phone, Some(PersonId("bob".into()))),
        ];
        // From every device to Alice's tablet: Bob's device loses it.
        let noted = owners_of_changed_devices(
            &AssistantDevices::Every,
            &AssistantDevices::Named([alice_tablet].into()),
            &all,
        );
        assert_eq!(noted, [PersonId("bob".into())].into());
    }

    #[test]
    fn a_member_saving_all_devices_does_not_widen_a_narrowed_assistant() {
        let tablet = DeviceId("alice-tablet".into());
        let stored = AssistantDevices::Named([tablet.clone()].into());
        let shown = Some([tablet].into());
        assert_eq!(
            merged_devices(&stored, AssistantDevices::Every, &shown),
            stored
        );
        // An admin's choice is stored as it is.
        assert_eq!(
            merged_devices(&stored, AssistantDevices::Every, &None),
            AssistantDevices::Every
        );
    }

    struct Setup {
        harness: Harness,
        admin: Actor,
        member: Actor,
        other: Actor,
    }

    fn setup() -> Setup {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        let actor = |email: &str, role: Role, actor_role| {
            let person = identity.invite_person(email, role).unwrap();
            Actor {
                device: DeviceId("d1".into()),
                person: Some(person.id),
                role: Some(actor_role),
            }
        };
        let admin = actor("ann@example.org", Role::Admin, ActorRole::Admin);
        let member = actor("bob@example.org", Role::Member, ActorRole::Member);
        let other = actor("cat@example.org", Role::Member, ActorRole::Member);
        Setup {
            harness,
            admin,
            member,
            other,
        }
    }

    fn register(setup: &Setup, id: &str, kind: DeviceKind, owner: Option<&Actor>) -> DeviceId {
        let id = DeviceId(id.into());
        setup
            .harness
            .admin
            .identity
            .register_device(NewDevice {
                id: id.clone(),
                kind,
                person: owner.and_then(|actor| actor.person.clone()),
                name: id.0.clone(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
        id
    }

    fn draft(owner: &Actor, devices: DeviceChoice) -> AssistantDraft {
        AssistantDraft {
            name: "Jeff".into(),
            language: "en".into(),
            serves_guests: false,
            owner: AssistantOwner::Person {
                person: owner.person.clone().unwrap(),
            },
            shared_with_household: false,
            personality: None,
            way_of_talking: None,
            provider_name: "openrouter".into(),
            model_name: "model".into(),
            modules: ModuleChoice::Named {
                module_names: vec!["lists".into()],
            },
            wake_phrases: vec![WakePhrase {
                spellings: vec!["hey jeff".into(), "hay jeff".into()],
            }],
            voice_id: None,
            figure: None,
            devices,
            listen_after_wake_ms: None,
            strictness_percent: None,
            elevenlabs_voice: None,
        }
    }

    async fn create(setup: &Setup, actor: &Actor, draft: AssistantDraft) -> AssistantId {
        setup.harness.send(actor, CreateAssistant { draft }).await;
        let reply = setup.harness.next();
        assert_eq!(reply.kind, "assistants.created", "{:?}", reply.body);
        AssistantId(
            reply.body["assistant"]["assistant"]
                .as_str()
                .unwrap()
                .into(),
        )
    }

    /// The household's assistant, which a member's own assistant copies from.
    async fn seed_household_assistant(setup: &Setup) {
        let mut household = draft(&setup.admin, DeviceChoice::Chosen { devices: vec![] });
        household.owner = AssistantOwner::Household;
        create(setup, &setup.admin, household).await;
    }

    #[tokio::test]
    async fn a_listening_time_is_stored_returned_read_by_the_voice_start_and_removed() {
        use crate::bootstrap::voice_session::listen_after_wake_of;
        use std::time::Duration;

        let setup = setup();
        let id = create(
            &setup,
            &setup.admin,
            draft(&setup.other, DeviceChoice::Chosen { devices: vec![] }),
        )
        .await;
        let database = &setup.harness.admin.database;
        assert_eq!(listen_after_wake_of(database, &id), Duration::from_secs(8));
        let change = |listen_after_wake_ms| {
            let mut changed = draft(&setup.other, DeviceChoice::Chosen { devices: vec![] });
            changed.listen_after_wake_ms = listen_after_wake_ms;
            ChangeAssistant {
                assistant: id.clone(),
                draft: changed,
            }
        };
        setup.harness.send(&setup.admin, change(Some(3000))).await;
        let reply = setup.harness.next();
        assert_eq!(reply.kind, "assistants.changed", "{:?}", reply.body);
        assert_eq!(reply.body["assistant"]["listen_after_wake_ms"], 3000);
        assert_eq!(
            listen_after_wake_of(database, &id),
            Duration::from_millis(3000)
        );
        // Nothing, under a second and over a minute are not allowed.
        for refused in [0, 999, 60_001] {
            setup
                .harness
                .send(&setup.admin, change(Some(refused)))
                .await;
            assert_eq!(setup.harness.next().kind, "admin.refused");
        }
        assert_eq!(
            listen_after_wake_of(database, &id),
            Duration::from_millis(3000)
        );
        // No value goes back to the default.
        setup.harness.send(&setup.admin, change(None)).await;
        let reply = setup.harness.next();
        assert_eq!(reply.kind, "assistants.changed", "{:?}", reply.body);
        assert!(reply.body["assistant"]["listen_after_wake_ms"].is_null());
        assert_eq!(listen_after_wake_of(database, &id), Duration::from_secs(8));
    }

    #[tokio::test]
    async fn the_strictness_of_an_assistant_is_an_admins_to_set() {
        use crate::enrolment::{
            DEFAULT_STRICTNESS, HIGHEST_STRICTNESS_PERCENT, LOWEST_STRICTNESS_PERCENT,
            strictness_of,
        };

        let setup = setup();
        seed_household_assistant(&setup).await;
        let own = || draft(&setup.member, DeviceChoice::Chosen { devices: vec![] });
        // A member's own draft does not set it, also not when it is made.
        let mut loose = own();
        loose.strictness_percent = Some(LOWEST_STRICTNESS_PERCENT);
        let id = create(&setup, &setup.member, loose.clone()).await;
        let database = &setup.harness.admin.database;
        assert_eq!(strictness_of(database, &id), DEFAULT_STRICTNESS);
        let change = |strictness_percent| {
            let mut changed = own();
            changed.strictness_percent = strictness_percent;
            ChangeAssistant {
                assistant: id.clone(),
                draft: changed,
            }
        };
        setup.harness.send(&setup.admin, change(Some(80))).await;
        let reply = setup.harness.next();
        assert_eq!(reply.kind, "assistants.changed", "{:?}", reply.body);
        assert_eq!(reply.body["assistant"]["strictness_percent"], 80);
        assert_eq!(strictness_of(database, &id), 0.8);
        // A member's change, and an admin's change that does not name it, keep it.
        let lowest = change(Some(LOWEST_STRICTNESS_PERCENT));
        setup.harness.send(&setup.member, lowest).await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        setup.harness.send(&setup.admin, change(None)).await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        assert_eq!(strictness_of(database, &id), 0.8);
        for refused in [
            LOWEST_STRICTNESS_PERCENT - 1,
            HIGHEST_STRICTNESS_PERCENT + 1,
        ] {
            setup
                .harness
                .send(&setup.admin, change(Some(refused)))
                .await;
            assert_eq!(setup.harness.next().kind, "admin.refused");
        }
        assert_eq!(strictness_of(database, &id), 0.8);
    }

    #[tokio::test]
    async fn how_a_cloud_voice_speaks_is_an_admins_to_set() {
        let setup = setup();
        seed_household_assistant(&setup).await;
        let lively = ElevenLabsVoice {
            model_name: "eleven_v4".into(),
            stability_percent: Some(20),
            // Never moved, so not stored either.
            similarity_percent: None,
        };
        let with = |voice: Option<ElevenLabsVoice>| {
            let mut draft = draft(&setup.member, DeviceChoice::Chosen { devices: vec![] });
            draft.elevenlabs_voice = voice;
            draft
        };
        let id = create(&setup, &setup.member, with(Some(lively.clone()))).await;
        let stored = || setup.harness.admin.assistants.elevenlabs_settings(&id);
        assert_eq!(stored().unwrap(), None);
        let change = |voice| ChangeAssistant {
            assistant: id.clone(),
            draft: with(voice),
        };
        let mut steady = lively.clone();
        steady.stability_percent = Some(100);
        setup
            .harness
            .send(&setup.admin, change(Some(lively.clone())))
            .await;
        let reply = setup.harness.next();
        assert_eq!(reply.kind, "assistants.changed", "{:?}", reply.body);
        assert_eq!(
            reply.body["assistant"]["elevenlabs_voice"],
            serde_json::to_value(&lively).unwrap()
        );
        // A member's change, and an admin's change that does not name it, keep it.
        setup
            .harness
            .send(&setup.member, change(Some(steady.clone())))
            .await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        setup.harness.send(&setup.admin, change(None)).await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        assert_eq!(stored().unwrap(), Some(lively.clone().into()));
        // Over the top, and a model that is not offered.
        steady.stability_percent = Some(101);
        let mut unknown = lively.clone();
        unknown.model_name = "eleven_v1".into();
        for refused in [steady, unknown] {
            setup
                .harness
                .send(&setup.admin, change(Some(refused)))
                .await;
            assert_eq!(setup.harness.next().kind, "admin.refused");
        }
        assert_eq!(stored().unwrap(), Some(lively.into()));
    }

    #[tokio::test]
    async fn a_member_cannot_change_another_persons_assistant() {
        let setup = setup();
        let id = create(
            &setup,
            &setup.admin,
            draft(&setup.other, DeviceChoice::Chosen { devices: vec![] }),
        )
        .await;
        let mut changed = draft(&setup.other, DeviceChoice::Chosen { devices: vec![] });
        changed.name = "Renamed".into();
        setup
            .harness
            .send(
                &setup.member,
                ChangeAssistant {
                    assistant: id.clone(),
                    draft: changed.clone(),
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "permission.denied");
        setup
            .harness
            .send(
                &setup.member,
                RemoveAssistant {
                    assistant: id.clone(),
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "permission.denied");
        // The owner may.
        setup
            .harness
            .send(
                &setup.other,
                ChangeAssistant {
                    assistant: id,
                    draft: changed,
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
    }

    #[tokio::test]
    async fn a_member_sees_only_their_own_assistants_and_gets_the_household_provider() {
        let setup = setup();
        let none = || DeviceChoice::Chosen { devices: vec![] };
        let mut household = draft(&setup.admin, none());
        household.owner = AssistantOwner::Household;
        household.provider_name = "household-provider".into();
        household.model_name = "household-model".into();
        let household_id = create(&setup, &setup.admin, household).await;
        let mut shared = draft(&setup.other, none());
        shared.shared_with_household = true;
        create(&setup, &setup.admin, shared).await;

        // The member's draft names another provider: the household's is used.
        let mut own = draft(&setup.member, none());
        own.voice_id = Some("elevenlabs:costly".into());
        own.provider_name = "chosen".into();
        own.model_name = "chosen".into();
        let own_id = create(&setup, &setup.member, own).await;
        let stored = setup
            .harness
            .admin
            .assistants
            .get(&own_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.provider_name, "household-provider");
        assert_eq!(stored.model_name, "household-model");
        // Only an admin chooses a cloud voice.
        assert_eq!(stored.voice_id, None);

        // A change by the member keeps it.
        let mut changed = draft(&setup.member, none());
        changed.provider_name = "chosen".into();
        setup
            .harness
            .send(
                &setup.member,
                ChangeAssistant {
                    assistant: own_id.clone(),
                    draft: changed,
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        let stored = setup
            .harness
            .admin
            .assistants
            .get(&own_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.provider_name, "household-provider");

        setup.harness.send(&setup.member, ListAssistants {}).await;
        let listed = setup.harness.next();
        assert_eq!(listed.kind, "assistants.listed");
        let names = listed.body["assistants"].as_array().unwrap();
        assert_eq!(names.len(), 1);
        assert_eq!(names[0]["assistant"], own_id.0);
        setup
            .harness
            .send(
                &setup.member,
                GetAssistant {
                    assistant: household_id,
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "permission.denied");
    }

    #[tokio::test]
    async fn a_member_keeps_an_admins_cloud_voice_and_hears_where_the_words_go() {
        use heem_core::settings::{SPEECH_VOICE, SettingOwner};

        let setup = setup();
        let none = || DeviceChoice::Chosen { devices: vec![] };
        let with_voice = |voice_id: Option<&str>| AssistantDraft {
            voice_id: voice_id.map(Into::into),
            ..draft(&setup.member, none())
        };
        let id = create(&setup, &setup.admin, with_voice(Some("cartesia:daniel"))).await;
        // What the member sends, and what is stored after it.
        for (sent, stored) in [
            (Some("elevenlabs:costly"), Some("cartesia:daniel")),
            (Some("cartesia:daniel"), Some("cartesia:daniel")),
            (Some("amy"), Some("amy")),
            (Some("cartesia:daniel"), Some("amy")),
            (None, None),
        ] {
            setup
                .harness
                .send(
                    &setup.member,
                    ChangeAssistant {
                        assistant: id.clone(),
                        draft: with_voice(sent),
                    },
                )
                .await;
            assert_eq!(setup.harness.next().kind, "assistants.changed");
            let kept = setup.harness.admin.assistants.get(&id).unwrap().unwrap();
            assert_eq!(kept.voice_id.as_deref(), stored);
        }

        for (household_voice, company) in [("amy", None), ("elevenlabs:sarah", Some("elevenlabs"))]
        {
            let owner = SettingOwner::Household;
            let values = vec![(SPEECH_VOICE.to_string(), household_voice.into())];
            setup
                .harness
                .admin
                .save_over(&setup.admin, &owner, values)
                .await
                .unwrap();
            setup.harness.send(&setup.member, ListAssistants {}).await;
            let listed = setup.harness.next();
            assert_eq!(listed.body["household_voice_company"].as_str(), company);
        }
    }

    #[tokio::test]
    async fn a_member_cannot_create_an_assistant_while_the_household_has_none() {
        let setup = setup();
        let none = DeviceChoice::Chosen { devices: vec![] };
        let own = draft(&setup.member, none);
        setup
            .harness
            .send(&setup.member, CreateAssistant { draft: own })
            .await;
        let reply = setup.harness.next();
        assert_eq!(reply.kind, "permission.denied");
        assert_eq!(reply.body["reason"], super::NO_HOUSEHOLD_ASSISTANT);
        assert!(setup.harness.admin.assistants.list().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_member_cannot_assign_to_a_household_device_or_make_a_household_assistant() {
        let setup = setup();
        seed_household_assistant(&setup).await;
        let own_device = register(&setup, "own", DeviceKind::Personal, Some(&setup.member));
        let kitchen = register(&setup, "kitchen", DeviceKind::Household, None);
        let id = create(
            &setup,
            &setup.member,
            draft(
                &setup.member,
                DeviceChoice::Chosen {
                    devices: vec![own_device.clone()],
                },
            ),
        )
        .await;
        let assign = |owner: AssistantOwner, devices| AssignAssistant {
            assistant: id.clone(),
            owner,
            devices,
        };
        let mine = AssistantOwner::Person {
            person: setup.member.person.clone().unwrap(),
        };
        setup
            .harness
            .send(
                &setup.member,
                assign(
                    mine.clone(),
                    DeviceChoice::Chosen {
                        devices: vec![kitchen.clone()],
                    },
                ),
            )
            .await;
        assert_eq!(setup.harness.next().kind, "permission.denied");
        setup
            .harness
            .send(
                &setup.member,
                assign(
                    AssistantOwner::Household,
                    DeviceChoice::Chosen {
                        devices: vec![own_device.clone()],
                    },
                ),
            )
            .await;
        assert_eq!(setup.harness.next().kind, "permission.denied");
        setup
            .harness
            .send(&setup.member, assign(mine.clone(), DeviceChoice::All))
            .await;
        assert_eq!(setup.harness.next().kind, "permission.denied");
        // Their own device is fine, and an admin may use the household device.
        setup
            .harness
            .send(
                &setup.member,
                assign(
                    mine.clone(),
                    DeviceChoice::Chosen {
                        devices: vec![own_device],
                    },
                ),
            )
            .await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        setup
            .harness
            .send(
                &setup.admin,
                assign(
                    mine,
                    DeviceChoice::Chosen {
                        devices: vec![kitchen],
                    },
                ),
            )
            .await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
    }

    #[tokio::test]
    async fn the_last_assistant_is_refused_and_a_change_resends_the_assigned_list() {
        let setup = setup();
        let id = create(&setup, &setup.admin, draft(&setup.admin, DeviceChoice::All)).await;
        assert_eq!(setup.harness.next().kind, "assistants.assigned");
        assert_eq!(setup.harness.next().kind, "figure_files.assistant_figures");
        // The connected device d1 hears of the rename.
        let mut renamed = draft(&setup.admin, DeviceChoice::All);
        renamed.name = "Renamed".into();
        renamed.provider_name = "ollama".into();
        setup
            .harness
            .send(
                &setup.admin,
                ChangeAssistant {
                    assistant: id.clone(),
                    draft: renamed,
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        let stored = setup.harness.admin.assistants.get(&id).unwrap().unwrap();
        assert_eq!(stored.provider_name, "ollama");
        let assigned = setup.harness.next();
        assert_eq!(assigned.kind, "assistants.assigned");
        assert_eq!(assigned.body["assistants"][0]["name"], "Renamed");
        assert_eq!(
            assigned.body["assistants"][0]["wake_phrases"][0]["spellings"][1],
            "hay jeff"
        );
        assert_eq!(setup.harness.next().kind, "figure_files.assistant_figures");

        setup
            .harness
            .send(&setup.admin, RemoveAssistant { assistant: id })
            .await;
        let refused = setup.harness.next();
        assert_eq!(refused.kind, "admin.refused");
        assert_eq!(refused.body["reason"], "last_assistant");
    }

    #[tokio::test]
    async fn a_member_does_not_see_other_devices_and_a_save_keeps_them() {
        let setup = setup();
        let own = register(&setup, "own", DeviceKind::Personal, Some(&setup.member));
        let theirs = register(&setup, "theirs", DeviceKind::Personal, Some(&setup.other));
        let id = create(
            &setup,
            &setup.admin,
            draft(
                &setup.member,
                DeviceChoice::Chosen {
                    devices: vec![own.clone(), theirs.clone()],
                },
            ),
        )
        .await;
        setup
            .harness
            .send(
                &setup.member,
                GetAssistant {
                    assistant: id.clone(),
                },
            )
            .await;
        let found = setup.harness.next();
        assert_eq!(found.kind, "assistants.record");
        assert_eq!(
            found.body["assistant"]["devices"]["devices"],
            json!(["own"])
        );

        // The member saves their visible choice: the other device stays.
        let mut changed = draft(
            &setup.member,
            DeviceChoice::Chosen {
                devices: vec![own.clone()],
            },
        );
        changed.name = "Renamed".into();
        setup
            .harness
            .send(
                &setup.member,
                ChangeAssistant {
                    assistant: id.clone(),
                    draft: changed,
                },
            )
            .await;
        let reply = setup.harness.next();
        assert_eq!(reply.kind, "assistants.changed");
        assert_eq!(
            reply.body["assistant"]["devices"]["devices"],
            json!(["own"])
        );
        let stored = setup.harness.admin.assistants.get(&id).unwrap().unwrap();
        assert_eq!(stored.name, "Renamed");
        assert_eq!(
            stored.devices,
            AssistantDevices::Named([own.clone(), theirs.clone()].into())
        );

        // The same for assign.
        setup
            .harness
            .send(
                &setup.member,
                AssignAssistant {
                    assistant: id.clone(),
                    owner: AssistantOwner::Person {
                        person: setup.member.person.clone().unwrap(),
                    },
                    devices: DeviceChoice::Chosen { devices: vec![] },
                },
            )
            .await;
        let reply = setup.harness.next();
        assert_eq!(reply.kind, "assistants.changed");
        assert_eq!(reply.body["assistant"]["devices"]["devices"], json!([]));
        let stored = setup.harness.admin.assistants.get(&id).unwrap().unwrap();
        assert_eq!(stored.devices, AssistantDevices::Named([theirs].into()));

        setup.harness.send(&setup.member, ListAssistants {}).await;
        let listed = setup.harness.next();
        assert_eq!(
            listed.body["assistants"][0]["devices"]["devices"],
            json!([])
        );
    }

    #[tokio::test]
    async fn a_person_owned_assistant_is_never_a_guest_assistant() {
        let setup = setup();
        seed_household_assistant(&setup).await;
        let none = || DeviceChoice::Chosen { devices: vec![] };
        let mut own = draft(&setup.member, none());
        own.serves_guests = true;
        let id = create(&setup, &setup.member, own).await;
        let stored = setup.harness.admin.assistants.get(&id).unwrap().unwrap();
        assert!(!stored.serves_guests);

        // An admin's household guest assistant loses it when given to a person.
        let mut household = draft(&setup.admin, none());
        household.owner = AssistantOwner::Household;
        household.serves_guests = true;
        let household_id = create(&setup, &setup.admin, household).await;
        assert!(
            setup
                .harness
                .admin
                .assistants
                .get(&household_id)
                .unwrap()
                .unwrap()
                .serves_guests
        );
        setup
            .harness
            .send(
                &setup.admin,
                AssignAssistant {
                    assistant: household_id.clone(),
                    owner: AssistantOwner::Person {
                        person: setup.member.person.clone().unwrap(),
                    },
                    devices: none(),
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        let stored = setup
            .harness
            .admin
            .assistants
            .get(&household_id)
            .unwrap()
            .unwrap();
        assert!(!stored.serves_guests);
    }

    #[tokio::test]
    async fn a_member_loses_the_right_when_the_assistant_is_transferred() {
        let setup = setup();
        seed_household_assistant(&setup).await;
        let none = || DeviceChoice::Chosen { devices: vec![] };
        let id = create(&setup, &setup.member, draft(&setup.member, none())).await;
        setup
            .harness
            .send(
                &setup.admin,
                AssignAssistant {
                    assistant: id.clone(),
                    owner: AssistantOwner::Person {
                        person: setup.other.person.clone().unwrap(),
                    },
                    devices: none(),
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "assistants.changed");
        setup
            .harness
            .send(
                &setup.member,
                ChangeAssistant {
                    assistant: id.clone(),
                    draft: draft(&setup.member, none()),
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "permission.denied");
        setup
            .harness
            .send(
                &setup.member,
                RemoveAssistant {
                    assistant: id.clone(),
                },
            )
            .await;
        assert_eq!(setup.harness.next().kind, "permission.denied");
        assert!(setup.harness.admin.assistants.get(&id).unwrap().is_some());
    }
}

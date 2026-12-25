//! The model's instructions (the system prompt), as the harness core design
//! describes (docs/design/technical/harness/core.md, decisions 1021 and 1205).
//! They depend only on the assistant record and the device, so they stay the
//! same at the start of every turn and the provider can keep them ready.

use heem_core::notifications::LocalCalendar;
use heem_protocol::ids::Timestamp;
use heem_protocol::session::{Capabilities, CharacterView};

use crate::assistants::Assistant;

// The wording is decision 1257 (docs/design/technical/harness/core.md).
const PERSONALITY_HEADING: &str = "Your personality and purpose:";
const DEVICE_HEADING: &str = "What the device you are talking through can do:";
const DEVICE_LISTS_NOTHING: &str = "The device you are talking through lists nothing it can do.";
const HAS_SCREEN: &str = "It has a screen.";
const CHARACTER_LIVE: &str = "It shows your character as a live 3D view.";
const CHARACTER_STILL: &str = "It shows your character as a still picture.";
const TEXT_INPUT: &str = "A person can type to it.";
const MICROPHONE: &str = "It has a microphone.";
const SPEAKER: &str = "It has a speaker.";
const WAKE_WORD_ON_DEVICE: &str = "It listens for the wake word itself.";
const MEDIA: &str = "It can play media.";
const NOTIFICATIONS_SOURCE: &str = "It can pass on the notifications of its system.";
const NOTIFICATIONS_ACTIONS: &str = "It can offer actions on notifications.";
const CLIPBOARD: &str = "It can use the clipboard.";
const WINDOW_CONTROL: &str = "It can control windows.";
const OPEN_SETTINGS: &str = "It can open its own settings when asked.";
const START_APPLICATIONS: &str = "It can start applications.";
const ALWAYS_ON: &str = "It is always on.";
const IDLE_SCREEN: &str = "It can show an idle screen.";

/// The model's instructions for one assistant on one device.
pub fn instructions(assistant: &Assistant, capabilities: &Capabilities) -> String {
    let mut sections = vec![format!(
        "You are {}, a home assistant. Answer briefly.",
        assistant.name
    )];
    if let Some(personality) = assistant.personality.as_deref().map(str::trim)
        && !personality.is_empty()
    {
        sections.push(format!("{PERSONALITY_HEADING}\n{personality}"));
    }
    sections.push(device_section(capabilities));
    sections.join("\n\n")
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// What a turn tells the model of the day and the time in the household. It is
/// not part of the instructions, because it is different in every turn.
pub fn time_note(calendar: &dyn LocalCalendar, now: Timestamp) -> String {
    let date = calendar.local_date(now);
    let time = calendar.local_time(now);
    format!(
        "It is {:?} {} {} {}, {:02}:{:02} at home.",
        time.weekday,
        date.day(),
        MONTHS[usize::from(date.month() - 1)],
        date.year(),
        time.minute_of_day / 60,
        time.minute_of_day % 60,
    )
}

fn device_section(capabilities: &Capabilities) -> String {
    let Capabilities {
        screen,
        a2ui_catalog,
        character,
        text_input,
        microphone,
        speaker,
        wake_word_on_device,
        media,
        notifications_source,
        notifications_actions,
        clipboard,
        window_control,
        open_settings,
        start_applications,
        always_on,
        idle_screen,
    } = capabilities;

    let mut phrases: Vec<String> = Vec::new();
    if *screen {
        phrases.push(HAS_SCREEN.to_string());
    }
    if let Some(version) = a2ui_catalog {
        phrases.push(format!(
            "It can draw described screens (A2UI catalog version {version})."
        ));
    }
    match character {
        Some(CharacterView::Live) => phrases.push(CHARACTER_LIVE.to_string()),
        Some(CharacterView::Still) => phrases.push(CHARACTER_STILL.to_string()),
        None => {}
    }
    let flags = [
        (*text_input, TEXT_INPUT),
        (*microphone, MICROPHONE),
        (*speaker, SPEAKER),
        (*wake_word_on_device, WAKE_WORD_ON_DEVICE),
        (*media, MEDIA),
        (*notifications_source, NOTIFICATIONS_SOURCE),
        (*notifications_actions, NOTIFICATIONS_ACTIONS),
        (*clipboard, CLIPBOARD),
        (*window_control, WINDOW_CONTROL),
        (*open_settings, OPEN_SETTINGS),
        (*start_applications, START_APPLICATIONS),
        (*always_on, ALWAYS_ON),
        (*idle_screen, IDLE_SCREEN),
    ];
    phrases.extend(
        flags
            .into_iter()
            .filter(|(set, _)| *set)
            .map(|(_, phrase)| phrase.to_string()),
    );

    if phrases.is_empty() {
        return DEVICE_LISTS_NOTHING.to_string();
    }
    let mut section = DEVICE_HEADING.to_string();
    for phrase in phrases {
        section.push_str("\n- ");
        section.push_str(&phrase);
    }
    section
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::{AssistantDevices, NewAssistant};
    use heem_modules::AssistantModules;
    use heem_protocol::ids::AssistantId;

    fn assistant(personality: Option<&str>) -> Assistant {
        let new = NewAssistant::default_household("Heem", "scripted", "test-model");
        Assistant {
            id: AssistantId("assistant-1".to_string()),
            name: new.name,
            language: new.language,
            serves_guests: new.serves_guests,
            owner: new.owner,
            shared_with_household: new.shared_with_household,
            personality: personality.map(str::to_string),
            provider_name: new.provider_name,
            model_name: new.model_name,
            devices: AssistantDevices::Every,
            modules: AssistantModules::All,
            wake_phrases: Vec::new(),
            voice_id: None,
            figure: None,
        }
    }

    #[test]
    fn the_time_note_names_the_day_and_time_of_the_household() {
        // 31 December 2026, 23:05 UTC is New Year's Day an hour east of it.
        let now = Timestamp(1_798_758_300_000);
        let calendar = heem_core::notifications::FixedOffsetCalendar { offset_minutes: 60 };
        assert_eq!(
            time_note(&calendar, now),
            "It is Friday 1 January 2027, 00:05 at home."
        );
    }

    #[test]
    fn personality_and_capabilities_make_the_whole_text() {
        let capabilities = Capabilities {
            screen: true,
            a2ui_catalog: Some(1),
            character: Some(CharacterView::Still),
            speaker: true,
            ..Capabilities::default()
        };
        let text = instructions(
            &assistant(Some("  You help in the kitchen.  ")),
            &capabilities,
        );
        assert_eq!(
            text,
            "You are Heem, a home assistant. Answer briefly.\n\n\
             Your personality and purpose:\nYou help in the kitchen.\n\n\
             What the device you are talking through can do:\n\
             - It has a screen.\n\
             - It can draw described screens (A2UI catalog version 1).\n\
             - It shows your character as a still picture.\n\
             - It has a speaker."
        );
    }

    #[test]
    fn no_personality_and_no_capabilities_leave_two_short_sections() {
        for personality in [None, Some("  ")] {
            let text = instructions(&assistant(personality), &Capabilities::default());
            assert!(!text.contains("personality"));
            assert_eq!(
                text,
                "You are Heem, a home assistant. Answer briefly.\n\n\
                 The device you are talking through lists nothing it can do."
            );
        }
    }
}

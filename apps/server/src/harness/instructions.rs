//! The model's instructions (the system prompt), as the harness core design
//! describes (docs/design/technical/harness/core.md, decisions 1021 and 1205).
//! They depend only on the assistant record, the household's way of talking and the
//! device, so they stay the same at the start of every turn and the provider can keep
//! them ready. Who talks is a part of its own, in `who_talks`.

use std::sync::Arc;

use heem_core::notifications::LocalCalendar;
use heem_protocol::ids::Timestamp;
use heem_protocol::session::{Capabilities, CharacterView};

use crate::assistants::Assistant;

// The wording is in docs/design/technical/harness/core.md.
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

/// How an assistant talks when neither it nor the household has words of its own. The
/// admin panel reads the same file, to show what an empty field means.
const WAY_OF_TALKING: &str = include_str!("way_of_talking.txt");

/// The model's instructions for one assistant on one device. `household_way` is how the
/// household wants its assistants to talk; an assistant's own words win.
pub fn instructions(
    assistant: &Assistant,
    household_way: Option<&str>,
    capabilities: &Capabilities,
) -> String {
    let way_of_talking = [assistant.way_of_talking.as_deref(), household_way]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|text| !text.is_empty())
        .unwrap_or(WAY_OF_TALKING.trim());
    let mut sections = vec![format!("You are {}. {way_of_talking}", assistant.name)];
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

const ANSWER_IS_SPOKEN: &str = "The person spoke, and your answer is read aloud.";
const ANSWER_IS_READ: &str =
    "Your answer is shown as text, and may be a little longer when that helps.";

/// Where a device is that is in another time zone than home. The clocks there may read
/// the same now and not in another season.
pub struct DeviceElsewhere {
    /// The time there.
    pub calendar: Arc<dyn LocalCalendar>,
    /// The IANA name of its zone, such as `Africa/Accra`.
    pub zone_name: String,
    /// The IANA name of the household's zone.
    pub home_zone_name: String,
}

/// What a turn tells the model of this moment: the day and the time in the household,
/// those where the device is when it is in another time zone, and whether the answer
/// is spoken. It is not part of the instructions, because it can differ in every turn.
pub fn turn_note(
    home: &dyn LocalCalendar,
    elsewhere: Option<&DeviceElsewhere>,
    now: Timestamp,
    spoken: bool,
) -> String {
    let mut note = format!("It is {} at home.", moment_words(home, now));
    if let Some(device) = elsewhere {
        note.push_str(&format!(
            " Home is in {}, but the person's device is now in {}, where it is {}.",
            device.home_zone_name,
            device.zone_name,
            moment_words(device.calendar.as_ref(), now)
        ));
    }
    note.push(' ');
    note.push_str(if spoken {
        ANSWER_IS_SPOKEN
    } else {
        ANSWER_IS_READ
    });
    note
}

/// A moment in words, such as `Friday 1 January 2027, 00:05`.
fn moment_words(calendar: &dyn LocalCalendar, now: Timestamp) -> String {
    let date = calendar.local_date(now);
    let time = calendar.local_time(now);
    format!(
        "{:?} {} {} {}, {:02}:{:02}",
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
        // Nobody talks to an assistant there.
        admin_panel: _,
        // What it can do is in the fields above.
        web_app: _,
        // About this moment, for where a ring goes.
        can_ring_now: _,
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
            way_of_talking: None,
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
    fn the_turn_note_names_the_time_at_home_and_at_a_device_elsewhere() {
        use heem_core::notifications::FixedOffsetCalendar;
        // 31 December 2026, 23:05 UTC is New Year's Day an hour east of it.
        let now = Timestamp(1_798_758_300_000);
        let home = FixedOffsetCalendar { offset_minutes: 60 };
        assert_eq!(
            turn_note(&home, None, now, true),
            "It is Friday 1 January 2027, 00:05 at home. \
             The person spoke, and your answer is read aloud."
        );
        let away = DeviceElsewhere {
            calendar: Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
            zone_name: "Europe/London".to_string(),
            home_zone_name: "Europe/Amsterdam".to_string(),
        };
        assert_eq!(
            turn_note(&home, Some(&away), now, false),
            "It is Friday 1 January 2027, 00:05 at home. \
             Home is in Europe/Amsterdam, but the person's device is now in Europe/London, \
             where it is Thursday 31 December 2026, 23:05. \
             Your answer is shown as text, and may be a little longer when that helps."
        );
    }

    #[test]
    fn an_assistants_own_way_of_talking_wins_over_the_households() {
        let mut assistant = assistant(None);
        let first_line = |assistant: &Assistant, household: Option<&str>| {
            let text = instructions(assistant, household, &Capabilities::default());
            text.lines().next().unwrap().to_string()
        };
        assert!(first_line(&assistant, Some(" ")).starts_with("You are Heem. Talk like a person"));
        assert_eq!(
            first_line(&assistant, Some("Rhyme.")),
            "You are Heem. Rhyme."
        );
        assistant.way_of_talking = Some("Whisper.".to_string());
        assert_eq!(
            first_line(&assistant, Some("Rhyme.")),
            "You are Heem. Whisper."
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
            Some("Answer briefly."),
            &capabilities,
        );
        assert_eq!(
            text,
            "You are Heem. Answer briefly.\n\n\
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
            let text = instructions(
                &assistant(personality),
                Some("Answer briefly."),
                &Capabilities::default(),
            );
            assert!(!text.contains("personality"));
            assert_eq!(
                text,
                "You are Heem. Answer briefly.\n\n\
                 The device you are talking through lists nothing it can do."
            );
        }
    }
}

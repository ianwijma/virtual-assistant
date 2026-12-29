//! The catalogue of settings: for each wire key, the scopes it is kept at and
//! the typed columns (or rows) that hold it.
//!
//! The source is `docs/design/technical/server/settings.md`, "The columns". The
//! server's tables are built to match. Pure logic: no input or output.

use heem_protocol::ids::DeviceId;
use heem_protocol::pinned_areas::{PINNED_AREA_PLACES, PinnedArea};
use serde_json::{Number, Value};

use super::SettingScope;
use crate::notifications::{RoutingRule, RuleWhen, WeeklySchedule};

/// The type of one column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnType {
    /// A JSON bool, kept as `INTEGER` 0 or 1.
    Switch,
    /// A JSON string, one of these.
    Choice(&'static [&'static str]),
    /// A JSON string, free: an id, an IANA zone, a repository.
    Text,
    /// A JSON string `HH:MM`, from 00:00 to 23:59.
    TimeOfDay,
    /// A JSON string `#RRGGBB`.
    Colour,
    /// A JSON integer.
    Integer {
        /// The lowest value.
        min: i64,
        /// The highest value, if there is one.
        max: Option<i64>,
    },
    /// A JSON number.
    Real {
        /// The lowest value.
        min: f64,
        /// The highest value.
        max: f64,
    },
}

/// One column of a scope table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingColumn {
    /// The column name.
    pub name: &'static str,
    /// What it holds.
    pub column_type: ColumnType,
}

/// How a setting is kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettingShape {
    /// Columns on the scope table (`household_settings`, `person_settings`, `device_settings`).
    Columns(&'static [SettingColumn]),
    /// Rows in a table of its own, keyed by `device_id` and a position. Device scope only.
    List {
        /// The table.
        table: &'static str,
        /// The column with the position, from 1.
        position_column: &'static str,
        /// The column with the value.
        value_column: &'static str,
        /// What the value is.
        value_type: ColumnType,
        /// The most rows.
        max_rows: usize,
    },
    /// The four pinned areas: a row per place in `device_pinned_areas`, with a kind and a
    /// key each. Device scope only.
    PinnedAreas,
    /// The household's routing rules: rows in the rule tables. Household scope only.
    RoutingRules,
    /// A weekly schedule: a row per weekday a window holds. Person and device scope.
    QuietHours,
    /// The household devices that may say more of a person's notifications: a row per device
    /// in `person_devices_that_say_more`. Person scope only.
    DevicesThatSayMore,
}

/// One setting: its wire key, where it is kept and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingDefinition {
    /// The key on the wire.
    pub key: &'static str,
    /// The scopes it can be kept at.
    pub scopes: &'static [SettingScope],
    /// The columns or rows.
    pub shape: SettingShape,
}

/// One stored value, as the database holds it.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    /// Not set.
    Null,
    /// An integer, or a switch as 0 or 1.
    Integer(i64),
    /// A real number.
    Real(f64),
    /// Text.
    Text(String),
}

/// A checked value, ready to store.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingCells {
    /// One cell for every column of the setting, in the catalogue's order.
    Columns(Vec<(&'static str, Cell)>),
    /// One cell per row, in order. Positions are 1 to n.
    List(Vec<Cell>),
    /// The pinned areas, by place. Empty clears them.
    PinnedAreas(Vec<PinnedArea>),
    /// The routing rules, in order. Empty clears them.
    RoutingRules(Vec<RoutingRule>),
    /// A weekly schedule. No windows clears it.
    QuietHours(WeeklySchedule),
    /// Devices, by id. Empty clears them.
    Devices(Vec<DeviceId>),
}

const HOUSEHOLD: &[SettingScope] = &[SettingScope::Household];
const PERSON: &[SettingScope] = &[SettingScope::Person];
const DEVICE: &[SettingScope] = &[SettingScope::Device];
const HOUSEHOLD_DEVICE: &[SettingScope] = &[SettingScope::Household, SettingScope::Device];
const HOUSEHOLD_PERSON_DEVICE: &[SettingScope] = &[
    SettingScope::Household,
    SettingScope::Person,
    SettingScope::Device,
];
const PERSON_DEVICE: &[SettingScope] = &[SettingScope::Person, SettingScope::Device];

const ACCENTS: &[&str] = &[
    "tide", "ember", "aurora", "moss", "blossom", "cherry", "graphite", "own",
];
const MINUTE_OF_DAY: ColumnType = ColumnType::Integer {
    min: 0,
    max: Some(1439),
};
const LIGHT_AND_DARK: &[&str] = &[
    "follow_device",
    "light",
    "dark",
    "time_of_day",
    "room_light",
];
const NIGHT_SCREENS: &[&str] = &["clock", "figure_asleep"];
const DENSITIES: &[&str] = &["compact", "roomy"];
/// Who writes down what is said to an assistant. The local engine hears everything all the
/// same, to find the wake word.
const SPEECH_TO_TEXT_PROVIDERS: &[&str] = &[
    super::LOCAL_SPEECH_PROVIDER,
    super::PARAKEET_PROVIDER,
    "elevenlabs",
    "deepgram",
];
const TEXT_TO_SPEECH_PROVIDERS: &[&str] = &[super::LOCAL_SPEECH_PROVIDER, "elevenlabs", "cartesia"];
/// The languages the interface can be shown in: English only, until there are
/// translations.
pub const INTERFACE_LANGUAGES: &[&str] = &[super::ENGLISH];
const GLASS_LEVELS: &[&str] = &["clear", "thicker", "solid"];
const VIBRATIONS: &[&str] = &["on", "off_in_conversation", "off"];
/// What a click on the desktop's card of a ringing timer does.
const TIMER_CARD_CLICKS: &[&str] = &["stop", "open_timers"];
const CONVERSATION_MODES: &[&str] = &["assistant_decides", super::CONTINUOUS_CONVERSATION];
const TEXT_SIZES: &[&str] = &["small", "medium", "large"];
/// The screens the phone can open on: the four of a new person's bar.
const OPENING_SCREENS: &[&str] = &["overview", "assistant", "timeline", "chat"];
const PINNED_GLANCE_BAR_KINDS: &[&str] = &["alarms", "urgent_items", "list"];
const GLANCE_BAR_KINDS: &[&str] = &["alarms", "urgent_items", "list"];
const MAIN_ACTIONS: &[&str] = &["open", "acknowledge"];
const DIGEST_FREQUENCIES: &[&str] = &["off", "hourly", "daily"];

const COUNT: ColumnType = ColumnType::Integer { min: 0, max: None };
const PERCENT: ColumnType = ColumnType::Integer {
    min: 0,
    max: Some(100),
};

const fn column(name: &'static str, column_type: ColumnType) -> SettingColumn {
    SettingColumn { name, column_type }
}

/// A setting kept in one column, under the key of its column.
macro_rules! single {
    ($key:literal, $scopes:expr, $column:literal, $ty:expr) => {
        SettingDefinition {
            key: $key,
            scopes: $scopes,
            shape: SettingShape::Columns(&[column($column, $ty)]),
        }
    };
}

/// Every setting that has a wire key.
pub const SETTINGS: &[SettingDefinition] = &[
    SettingDefinition {
        key: "accent",
        scopes: HOUSEHOLD_PERSON_DEVICE,
        shape: SettingShape::Columns(&[
            column("accent_name", ColumnType::Choice(ACCENTS)),
            column("accent_own_first_light_colour", ColumnType::Colour),
            column("accent_own_first_dark_colour", ColumnType::Colour),
            column("accent_own_second_light_colour", ColumnType::Colour),
            column("accent_own_second_dark_colour", ColumnType::Colour),
        ]),
    },
    single!(
        "light_and_dark",
        DEVICE,
        "light_and_dark",
        ColumnType::Choice(LIGHT_AND_DARK)
    ),
    SettingDefinition {
        key: "night_screen",
        scopes: DEVICE,
        shape: SettingShape::Columns(&[
            column("night_screen", ColumnType::Choice(NIGHT_SCREENS)),
            column("night_starts_at", ColumnType::TimeOfDay),
            column("night_ends_at", ColumnType::TimeOfDay),
        ]),
    },
    single!("density", DEVICE, "density", ColumnType::Choice(DENSITIES)),
    single!(
        "glass_level",
        DEVICE,
        "glass_level",
        ColumnType::Choice(GLASS_LEVELS)
    ),
    single!(
        "see_through_launcher",
        DEVICE,
        "see_through_launcher",
        ColumnType::Switch
    ),
    single!(
        "conversation_sounds",
        DEVICE,
        "conversation_sounds",
        ColumnType::Switch
    ),
    single!("other_sounds", DEVICE, "other_sounds", ColumnType::Switch),
    single!(
        "clipboard_arrival_sound",
        DEVICE,
        "clipboard_arrival_sound",
        ColumnType::Switch
    ),
    single!(
        "timer_card_click",
        DEVICE,
        "timer_card_click",
        ColumnType::Choice(TIMER_CARD_CLICKS)
    ),
    single!(
        "vibration",
        DEVICE,
        "vibration",
        ColumnType::Choice(VIBRATIONS)
    ),
    single!(
        "reduced_motion",
        DEVICE,
        "reduced_motion",
        ColumnType::Switch
    ),
    single!(
        "chat_text_size",
        DEVICE,
        "chat_text_size",
        ColumnType::Choice(TEXT_SIZES)
    ),
    single!(
        "call_text_line",
        DEVICE,
        "call_text_line",
        ColumnType::Switch
    ),
    single!(
        "opening_screen",
        DEVICE,
        "opening_screen",
        ColumnType::Choice(OPENING_SCREENS)
    ),
    single!(
        "last_picked_assistant_id",
        DEVICE,
        "last_picked_assistant_id",
        ColumnType::Text
    ),
    single!(
        "starting_assistant_id",
        DEVICE,
        "starting_assistant_id",
        ColumnType::Text
    ),
    single!(
        "push_to_talk_assistant_id",
        DEVICE,
        "push_to_talk_assistant_id",
        ColumnType::Text
    ),
    single!(
        "sync_password_manager_copies",
        DEVICE,
        "sync_password_manager_copies",
        ColumnType::Switch
    ),
    single!("kiosk_mode", DEVICE, "kiosk_mode", ColumnType::Switch),
    single!(
        "card_large_seconds",
        HOUSEHOLD_DEVICE,
        "card_large_seconds",
        ColumnType::Integer {
            min: 1,
            max: Some(300)
        }
    ),
    single!(
        "idle_figure_changes",
        HOUSEHOLD_DEVICE,
        "idle_figure_changes",
        ColumnType::Switch
    ),
    single!(
        "conversation_mode",
        HOUSEHOLD_DEVICE,
        "conversation_mode",
        ColumnType::Choice(CONVERSATION_MODES)
    ),
    single!(
        "conversation_silence_seconds",
        HOUSEHOLD_DEVICE,
        "conversation_silence_seconds",
        ColumnType::Integer {
            min: 5,
            max: Some(300)
        }
    ),
    SettingDefinition {
        key: "archive_old_conversations",
        scopes: HOUSEHOLD,
        shape: SettingShape::Columns(&[
            column("archive_old_conversations", ColumnType::Switch),
            column("archive_after_days", COUNT),
            column("delete_archived_after_days", COUNT),
        ]),
    },
    single!(
        "approval_reminder_after_answers",
        PERSON,
        "approval_reminder_after_answers",
        ColumnType::Switch
    ),
    single!(
        "approval_reminder_on_silence",
        PERSON,
        "approval_reminder_on_silence",
        ColumnType::Switch
    ),
    single!("volume", DEVICE, "volume_percent", PERCENT),
    single!("brightness", DEVICE, "brightness_percent", PERCENT),
    single!(
        "guests_allowed",
        HOUSEHOLD_DEVICE,
        "guests_allowed",
        ColumnType::Switch
    ),
    single!(
        "any_browser_reaches_guest_assistant",
        HOUSEHOLD,
        "any_browser_reaches_guest_assistant",
        ColumnType::Switch
    ),
    single!(
        "wallpaper_gallery_id",
        HOUSEHOLD_DEVICE,
        "wallpaper_gallery_id",
        ColumnType::Text
    ),
    SettingDefinition {
        key: "pinned_glance_bar",
        scopes: HOUSEHOLD_DEVICE,
        shape: SettingShape::Columns(&[
            column(
                "pinned_glance_bar_kind",
                ColumnType::Choice(PINNED_GLANCE_BAR_KINDS),
            ),
            column("pinned_glance_bar_list_id", ColumnType::Text),
        ]),
    },
    SettingDefinition {
        key: "glance_bar_lists",
        scopes: DEVICE,
        shape: SettingShape::List {
            table: "device_glance_bar_lists",
            position_column: "list_position",
            value_column: "list_id",
            value_type: ColumnType::Text,
            max_rows: 2,
        },
    },
    SettingDefinition {
        key: "pinned_areas",
        scopes: DEVICE,
        shape: SettingShape::PinnedAreas,
    },
    SettingDefinition {
        key: "glance_bar_kinds",
        scopes: DEVICE,
        shape: SettingShape::List {
            table: "device_glance_bar_kinds",
            position_column: "kind_position",
            value_column: "glance_bar_kind",
            value_type: ColumnType::Choice(GLANCE_BAR_KINDS),
            max_rows: 3,
        },
    },
    single!(
        "keep_wrong_match_snippets",
        HOUSEHOLD,
        "keep_wrong_match_snippets",
        ColumnType::Switch
    ),
    single!(
        "notification_main_action",
        PERSON_DEVICE,
        "notification_main_action",
        ColumnType::Choice(MAIN_ACTIONS)
    ),
    single!(
        "household_time_zone",
        HOUSEHOLD,
        "household_time_zone",
        ColumnType::Text
    ),
    single!(
        "household_time_zone_from_device",
        HOUSEHOLD,
        "household_time_zone_from_device",
        ColumnType::Switch
    ),
    single!(
        "household_address",
        HOUSEHOLD,
        "household_address",
        ColumnType::Text
    ),
    single!(
        "assistant_way_of_talking",
        HOUSEHOLD,
        "assistant_way_of_talking",
        ColumnType::Text
    ),
    single!("morning_time", PERSON, "morning_minute", MINUTE_OF_DAY),
    single!(
        "digest_frequency",
        PERSON,
        "digest_frequency",
        ColumnType::Choice(DIGEST_FREQUENCIES)
    ),
    single!(
        "digest_daily_minute",
        PERSON,
        "digest_daily_minute",
        MINUTE_OF_DAY
    ),
    single!(
        "digest_night_starts_minute",
        HOUSEHOLD,
        "digest_night_starts_minute",
        MINUTE_OF_DAY
    ),
    single!(
        "digest_night_ends_minute",
        HOUSEHOLD,
        "digest_night_ends_minute",
        MINUTE_OF_DAY
    ),
    SettingDefinition {
        key: super::NOTIFICATION_ROUTING_RULES,
        scopes: HOUSEHOLD,
        shape: SettingShape::RoutingRules,
    },
    SettingDefinition {
        key: "quiet_hours",
        scopes: PERSON_DEVICE,
        shape: SettingShape::QuietHours,
    },
    SettingDefinition {
        key: super::HOUSEHOLD_DEVICES_THAT_SAY_MORE,
        scopes: PERSON,
        shape: SettingShape::DevicesThatSayMore,
    },
    single!(
        "chat_history_advanced_mode",
        PERSON,
        "chat_history_advanced_mode",
        ColumnType::Switch
    ),
    single!(
        "wake_word_threshold",
        HOUSEHOLD_DEVICE,
        "wake_word_threshold",
        ColumnType::Real { min: 0.0, max: 1.0 }
    ),
    SettingDefinition {
        key: super::INTERRUPTION_NUMBERS,
        scopes: HOUSEHOLD_DEVICE,
        shape: SettingShape::Columns(&[
            column(
                "interruption_pause_after_ms",
                ColumnType::Integer {
                    min: 100,
                    max: Some(10_000),
                },
            ),
            column(
                "interruption_silence_reset_ms",
                ColumnType::Integer {
                    min: 100,
                    max: Some(5000),
                },
            ),
            column(
                "interruption_resume_after_ms",
                ColumnType::Integer {
                    min: 500,
                    max: Some(30_000),
                },
            ),
        ]),
    },
    single!(
        "turn_end_silence_ms",
        HOUSEHOLD_DEVICE,
        "turn_end_silence_ms",
        ColumnType::Integer {
            min: 300,
            max: Some(5000)
        }
    ),
    single!(
        "speech_to_text_provider",
        HOUSEHOLD,
        "speech_to_text_provider",
        ColumnType::Choice(SPEECH_TO_TEXT_PROVIDERS)
    ),
    single!(
        "text_to_speech_provider",
        HOUSEHOLD,
        "text_to_speech_provider",
        ColumnType::Choice(TEXT_TO_SPEECH_PROVIDERS)
    ),
    single!(
        "speech_language",
        HOUSEHOLD,
        "speech_language",
        ColumnType::Text
    ),
    single!("speech_voice", HOUSEHOLD, "speech_voice", ColumnType::Text),
    single!(
        "interface_language",
        HOUSEHOLD_DEVICE,
        "interface_language",
        ColumnType::Choice(INTERFACE_LANGUAGES)
    ),
    single!(
        "settled_notifications_kept_days",
        HOUSEHOLD,
        "settled_notifications_kept_days",
        COUNT
    ),
    single!(
        "feedback_repository",
        HOUSEHOLD,
        "feedback_repository",
        ColumnType::Text
    ),
];

/// What holds for the household while a setting was never set, for the settings whose
/// default is kept here. `None` for the others: their reader has the default.
pub fn household_default(setting_key: &str) -> Option<Value> {
    (setting_key == super::KEEP_WRONG_MATCH_SNIPPETS).then_some(Value::Bool(true))
}

/// The definition of a setting, by its wire key.
pub fn definition(setting_key: &str) -> Option<&'static SettingDefinition> {
    SETTINGS
        .iter()
        .find(|definition| definition.key == setting_key)
}

fn scope_name(scope: SettingScope) -> &'static str {
    match scope {
        SettingScope::Household => "household",
        SettingScope::Person => "person",
        SettingScope::Device => "device",
    }
}

impl ColumnType {
    /// What a value of this type looks like, as a phrase after "must be".
    fn expected(&self) -> String {
        match self {
            ColumnType::Switch => "true or false".to_string(),
            ColumnType::Choice(names) => format!("one of {}", names.join(", ")),
            ColumnType::Text => "text".to_string(),
            ColumnType::TimeOfDay => "a time of day as HH:MM".to_string(),
            ColumnType::Colour => "a colour as #RRGGBB".to_string(),
            ColumnType::Integer {
                min,
                max: Some(max),
            } => {
                format!("a whole number from {min} to {max}")
            }
            ColumnType::Integer { min, max: None } => {
                format!("a whole number of {min} or more")
            }
            ColumnType::Real { min, max } => format!("a number from {min} to {max}"),
        }
    }

    /// Check one JSON value against this type and turn it into a cell.
    fn cell(&self, label: &str, value: &Value) -> Result<Cell, String> {
        let wrong = || Err(format!("{label} must be {}", self.expected()));
        match self {
            ColumnType::Switch => match value {
                Value::Bool(on) => Ok(Cell::Integer(i64::from(*on))),
                _ => wrong(),
            },
            ColumnType::Choice(names) => match value.as_str() {
                Some(text) if names.contains(&text) => Ok(Cell::Text(text.to_string())),
                _ => wrong(),
            },
            ColumnType::Text => match value.as_str() {
                Some(text) if !text.is_empty() => Ok(Cell::Text(text.to_string())),
                _ => wrong(),
            },
            ColumnType::TimeOfDay => match value.as_str() {
                Some(text) if is_time_of_day(text) => Ok(Cell::Text(text.to_string())),
                _ => wrong(),
            },
            ColumnType::Colour => match value.as_str() {
                Some(text) if is_colour(text) => Ok(Cell::Text(text.to_string())),
                _ => wrong(),
            },
            ColumnType::Integer { min, max } => match value.as_i64() {
                Some(number) if number >= *min && max.is_none_or(|max| number <= max) => {
                    Ok(Cell::Integer(number))
                }
                _ => wrong(),
            },
            ColumnType::Real { min, max } => match value.as_f64() {
                Some(number) if number >= *min && number <= *max => Ok(Cell::Real(number)),
                _ => wrong(),
            },
        }
    }

    /// The JSON value of a stored cell. `None` for a null or a cell of the wrong kind.
    fn value(&self, cell: &Cell) -> Option<Value> {
        match (self, cell) {
            (_, Cell::Null) => None,
            (ColumnType::Switch, Cell::Integer(number)) => Some(Value::Bool(*number != 0)),
            (ColumnType::Integer { .. }, Cell::Integer(number)) => Some(Value::from(*number)),
            (ColumnType::Real { .. }, Cell::Real(number)) => {
                Number::from_f64(*number).map(Value::Number)
            }
            (ColumnType::Real { .. }, Cell::Integer(number)) => {
                Number::from_f64(*number as f64).map(Value::Number)
            }
            (
                ColumnType::Choice(_)
                | ColumnType::Text
                | ColumnType::TimeOfDay
                | ColumnType::Colour,
                Cell::Text(text),
            ) => Some(Value::String(text.clone())),
            _ => None,
        }
    }
}

fn is_time_of_day(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 5
        && bytes[2] == b':'
        && [0, 1, 3, 4].iter().all(|&i| bytes[i].is_ascii_digit())
        && text[..2].parse::<u32>().is_ok_and(|hours| hours < 24)
        && text[3..].parse::<u32>().is_ok_and(|minutes| minutes < 60)
}

fn is_colour(text: &str) -> bool {
    text.len() == 7
        && text.starts_with('#')
        && text[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Refuse a schedule with a minute past the end of the day, a window with no weekday,
/// or the same weekday and start minute twice. No windows at all is refused unless
/// `may_be_empty`.
fn check_schedule(key: &str, schedule: &WeeklySchedule, may_be_empty: bool) -> Result<(), String> {
    if schedule.windows.is_empty() && !may_be_empty {
        return Err(format!("{key} has a schedule with no windows"));
    }
    let late = schedule
        .windows
        .iter()
        .any(|window| window.start_minute > 1439 || window.end_minute > 1439);
    if late {
        return Err(format!("{key} has a minute after 1439"));
    }
    if schedule
        .windows
        .iter()
        .any(|window| window.weekdays.is_empty())
    {
        return Err(format!("{key} has a window with no weekday"));
    }
    let mut starts = Vec::new();
    for window in &schedule.windows {
        for weekday in &window.weekdays {
            let start = (*weekday, window.start_minute);
            if starts.contains(&start) {
                return Err(format!(
                    "{key} has two windows starting at the same minute on one weekday"
                ));
            }
            starts.push(start);
        }
    }
    Ok(())
}

/// An accent needs a name. The own accent needs all four colours, a built-in
/// accent none.
fn check_accent_cells(cells: &[(&'static str, Cell)]) -> Result<(), String> {
    let is_set = |(name, cell): &&(&'static str, Cell)| {
        name.starts_with("accent_own_") && *cell != Cell::Null
    };
    let own_colours = cells.iter().filter(is_set).count();
    let name_cell = cells
        .iter()
        .find(|(name, _)| *name == "accent_name")
        .map(|(_, cell)| cell);
    match name_cell {
        None | Some(Cell::Null) => Err("accent needs an accent_name".to_string()),
        Some(Cell::Text(name)) if name == "own" && own_colours != 4 => {
            Err("an own accent needs all four colours".to_string())
        }
        Some(Cell::Text(name)) if name != "own" && own_colours != 0 => {
            Err("a built-in accent has no own colours".to_string())
        }
        Some(_) => Ok(()),
    }
}

impl SettingDefinition {
    /// The columns this setting has on a scope's table. Empty for a setting
    /// kept in rows.
    pub fn columns(&self) -> &'static [SettingColumn] {
        match self.shape {
            SettingShape::Columns(columns) => columns,
            _ => &[],
        }
    }

    /// Check a value against this setting at a scope. `Err` is a short English sentence.
    ///
    /// JSON `null` clears the setting: every column null, or no rows.
    pub fn cells(&self, scope: SettingScope, value: &Value) -> Result<SettingCells, String> {
        if !self.scopes.contains(&scope) {
            return Err(format!(
                "{} is not kept for a {}",
                self.key,
                scope_name(scope)
            ));
        }
        match self.shape {
            SettingShape::Columns(columns) => {
                if value.is_null() {
                    return Ok(SettingCells::Columns(
                        columns.iter().map(|c| (c.name, Cell::Null)).collect(),
                    ));
                }
                if let [only] = columns {
                    let cell = only.column_type.cell(self.key, value)?;
                    return Ok(SettingCells::Columns(vec![(only.name, cell)]));
                }
                let Some(fields) = value.as_object() else {
                    let names: Vec<&str> = columns.iter().map(|c| c.name).collect();
                    return Err(format!(
                        "{} must be an object with fields from {}",
                        self.key,
                        names.join(", ")
                    ));
                };
                if let Some(unknown) = fields
                    .keys()
                    .find(|field| !columns.iter().any(|c| c.name == field.as_str()))
                {
                    return Err(format!("{} has no field {unknown}", self.key));
                }
                let mut cells = Vec::with_capacity(columns.len());
                for column in columns {
                    let cell = match fields.get(column.name) {
                        None | Some(Value::Null) => Cell::Null,
                        Some(field) => column
                            .column_type
                            .cell(&format!("{}.{}", self.key, column.name), field)?,
                    };
                    cells.push((column.name, cell));
                }
                if self.key == "accent" {
                    check_accent_cells(&cells)?;
                }
                if cells.iter().all(|(_, cell)| *cell == Cell::Null) {
                    return Err(format!("{} needs at least one field", self.key));
                }
                Ok(SettingCells::Columns(cells))
            }
            SettingShape::List {
                value_type,
                max_rows,
                ..
            } => {
                if value.is_null() {
                    return Ok(SettingCells::List(Vec::new()));
                }
                let Some(entries) = value.as_array() else {
                    return Err(format!("{} must be a list", self.key));
                };
                if entries.len() > max_rows {
                    return Err(format!("{} must have at most {max_rows} entries", self.key));
                }
                let cells = entries
                    .iter()
                    .map(|entry| value_type.cell(self.key, entry))
                    .collect::<Result<Vec<_>, _>>()?;
                if cells
                    .iter()
                    .enumerate()
                    .any(|(index, cell)| cells[..index].contains(cell))
                {
                    return Err(format!("{} list entries must be unique", self.key));
                }
                Ok(SettingCells::List(cells))
            }
            SettingShape::PinnedAreas => {
                if value.is_null() {
                    return Ok(SettingCells::PinnedAreas(Vec::new()));
                }
                let mut areas: Vec<PinnedArea> =
                    serde_json::from_value(value.clone()).map_err(|error| {
                        format!("{} is not a list of pinned areas: {error}", self.key)
                    })?;
                if areas.len() > usize::from(PINNED_AREA_PLACES) {
                    return Err(format!(
                        "{} must have at most {PINNED_AREA_PLACES} entries",
                        self.key
                    ));
                }
                for (index, area) in areas.iter().enumerate() {
                    if !(1..=PINNED_AREA_PLACES).contains(&area.pin_position) {
                        return Err(format!(
                            "{} places must be from 1 to {PINNED_AREA_PLACES}",
                            self.key
                        ));
                    }
                    if areas[..index]
                        .iter()
                        .any(|other| other.pin_position == area.pin_position)
                    {
                        return Err(format!(
                            "{} has place {} twice",
                            self.key, area.pin_position
                        ));
                    }
                    if area.pinned_key.trim().is_empty() {
                        return Err(format!("{} needs a key for every entry", self.key));
                    }
                    if areas[..index].iter().any(|other| {
                        other.pinned_kind == area.pinned_kind && other.pinned_key == area.pinned_key
                    }) {
                        return Err(format!(
                            "{} has {} {:?} twice",
                            self.key, area.pinned_key, area.pinned_kind
                        ));
                    }
                }
                areas.sort_by_key(|area| area.pin_position);
                Ok(SettingCells::PinnedAreas(areas))
            }
            SettingShape::RoutingRules => {
                if value.is_null() {
                    return Ok(SettingCells::RoutingRules(Vec::new()));
                }
                let rules: Vec<RoutingRule> = serde_json::from_value(value.clone())
                    .map_err(|error| format!("{} is not a list of rules: {error}", self.key))?;
                for (index, rule) in rules.iter().enumerate() {
                    if rules[..index].iter().any(|r| r.rule_id == rule.rule_id) {
                        return Err(format!("{} has the rule {} twice", self.key, rule.rule_id));
                    }
                    if let RuleWhen::Schedule(schedule) = &rule.when {
                        check_schedule(self.key, schedule, false)?;
                    }
                }
                Ok(SettingCells::RoutingRules(rules))
            }
            SettingShape::QuietHours => {
                if value.is_null() {
                    return Ok(SettingCells::QuietHours(WeeklySchedule::default()));
                }
                let schedule: WeeklySchedule = serde_json::from_value(value.clone())
                    .map_err(|error| format!("{} is not a weekly schedule: {error}", self.key))?;
                check_schedule(self.key, &schedule, true)?;
                Ok(SettingCells::QuietHours(schedule))
            }
            SettingShape::DevicesThatSayMore => {
                if value.is_null() {
                    return Ok(SettingCells::Devices(Vec::new()));
                }
                let mut devices: Vec<DeviceId> = serde_json::from_value(value.clone())
                    .map_err(|error| format!("{} is not a list of devices: {error}", self.key))?;
                devices.sort();
                devices.dedup();
                Ok(SettingCells::Devices(devices))
            }
        }
    }

    /// The JSON value from stored cells. `None` when every cell is null or there are no rows.
    pub fn value_from(&self, cells: &SettingCells) -> Option<Value> {
        match (&self.shape, cells) {
            (SettingShape::Columns(columns), SettingCells::Columns(cells)) => {
                let mut fields = serde_json::Map::new();
                for (name, cell) in cells {
                    let Some(column) = columns.iter().find(|c| c.name == *name) else {
                        continue;
                    };
                    if let Some(value) = column.column_type.value(cell) {
                        fields.insert(column.name.to_string(), value);
                    }
                }
                if fields.is_empty() {
                    None
                } else if let [only] = columns {
                    fields.remove(only.name)
                } else {
                    Some(Value::Object(fields))
                }
            }
            (SettingShape::List { value_type, .. }, SettingCells::List(cells)) => {
                if cells.is_empty() {
                    return None;
                }
                Some(Value::Array(
                    cells.iter().filter_map(|c| value_type.value(c)).collect(),
                ))
            }
            (SettingShape::PinnedAreas, SettingCells::PinnedAreas(areas)) => {
                if areas.is_empty() {
                    None
                } else {
                    serde_json::to_value(areas).ok()
                }
            }
            (SettingShape::RoutingRules, SettingCells::RoutingRules(rules)) => {
                if rules.is_empty() {
                    None
                } else {
                    serde_json::to_value(rules).ok()
                }
            }
            (SettingShape::QuietHours, SettingCells::QuietHours(schedule)) => {
                if schedule.windows.is_empty() {
                    None
                } else {
                    serde_json::to_value(schedule).ok()
                }
            }
            (SettingShape::DevicesThatSayMore, SettingCells::Devices(devices)) => {
                if devices.is_empty() {
                    None
                } else {
                    serde_json::to_value(devices).ok()
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn cells(key: &str, scope: SettingScope, value: Value) -> Result<SettingCells, String> {
        definition(key).unwrap().cells(scope, &value)
    }

    #[test]
    fn an_unknown_key_has_no_definition() {
        assert!(definition("household.name_shown").is_none());
    }

    #[test]
    fn volume_is_a_whole_number_from_0_to_100() {
        assert!(cells("volume", SettingScope::Device, json!(40)).is_ok());
        let error = cells("volume", SettingScope::Device, json!(101)).unwrap_err();
        assert_eq!(error, "volume must be a whole number from 0 to 100");
        assert!(cells("volume", SettingScope::Device, json!("loud")).is_err());
    }

    #[test]
    fn night_screen_round_trips() {
        let value =
            json!({"night_screen": "clock", "night_starts_at": "22:00", "night_ends_at": "07:00"});
        let def = definition("night_screen").unwrap();
        let stored = def.cells(SettingScope::Device, &value).unwrap();
        assert_eq!(def.value_from(&stored), Some(value));
    }

    #[test]
    fn pinned_areas_round_trip_and_refuse_bad_places() {
        let device = SettingScope::Device;
        let four = json!([
            {"pin_position": 2, "pinned_kind": "list", "pinned_key": "l1"},
            {"pin_position": 1, "pinned_kind": "area", "pinned_key": "overview"},
            {"pin_position": 3, "pinned_kind": "module_screen", "pinned_key": "m"},
            {"pin_position": 4, "pinned_kind": "area", "pinned_key": "chat"}
        ]);
        let definition = definition("pinned_areas").unwrap();
        let stored = definition.cells(device, &four).unwrap();
        let back = definition.value_from(&stored).unwrap();
        assert_eq!(back[0]["pin_position"], 1);
        assert_eq!(back[1]["pinned_kind"], "list");
        let bad = [
            json!([{"pin_position": 0, "pinned_kind": "area", "pinned_key": "a"}]),
            json!([{"pin_position": 5, "pinned_kind": "area", "pinned_key": "a"}]),
            json!([
                {"pin_position": 1, "pinned_kind": "area", "pinned_key": "a"},
                {"pin_position": 1, "pinned_kind": "area", "pinned_key": "b"}
            ]),
            json!([{"pin_position": 1, "pinned_kind": "page", "pinned_key": "a"}]),
            json!([{"pin_position": 1, "pinned_kind": "area", "pinned_key": ""}]),
            json!([
                {"pin_position": 1, "pinned_kind": "area", "pinned_key": "a"},
                {"pin_position": 2, "pinned_kind": "area", "pinned_key": "b"},
                {"pin_position": 3, "pinned_kind": "area", "pinned_key": "c"},
                {"pin_position": 4, "pinned_kind": "area", "pinned_key": "d"},
                {"pin_position": 1, "pinned_kind": "list", "pinned_key": "e"}
            ]),
        ];
        for value in bad {
            assert!(definition.cells(device, &value).is_err(), "{value}");
        }
        assert!(definition.cells(SettingScope::Person, &four).is_err());
    }

    #[test]
    fn pinned_areas_refuse_the_same_entry_twice() {
        let definition = definition("pinned_areas").unwrap();
        let device = SettingScope::Device;
        let twice = json!([
            {"pin_position": 1, "pinned_kind": "list", "pinned_key": "l1"},
            {"pin_position": 2, "pinned_kind": "list", "pinned_key": "l1"}
        ]);
        assert!(definition.cells(device, &twice).is_err());
        // The same key of another kind is another entry.
        let other_kind = json!([
            {"pin_position": 1, "pinned_kind": "list", "pinned_key": "x"},
            {"pin_position": 2, "pinned_kind": "area", "pinned_key": "x"}
        ]);
        assert!(definition.cells(device, &other_kind).is_ok());
    }

    #[test]
    fn glance_bar_lists_hold_at_most_two() {
        let scope = SettingScope::Device;
        assert!(cells("glance_bar_lists", scope, json!(["a", "b", "c"])).is_err());
        let two = definition("glance_bar_lists")
            .unwrap()
            .cells(scope, &json!(["a", "b"]))
            .unwrap();
        assert_eq!(
            definition("glance_bar_lists").unwrap().value_from(&two),
            Some(json!(["a", "b"]))
        );
    }

    #[test]
    fn the_main_action_has_no_household_value() {
        let error = cells(
            "notification_main_action",
            SettingScope::Household,
            json!("open"),
        )
        .unwrap_err();
        assert_eq!(
            error,
            "notification_main_action is not kept for a household"
        );
    }

    #[test]
    fn every_scope_takes_an_own_accent_with_all_four_colours() {
        let own = json!({
            "accent_name": "own",
            "accent_own_first_light_colour": "#112233",
            "accent_own_first_dark_colour": "#223344",
            "accent_own_second_light_colour": "#445566",
            "accent_own_second_dark_colour": "#556677"
        });
        let partial = json!({
            "accent_name": "own",
            "accent_own_first_light_colour": "#112233",
            "accent_own_first_dark_colour": null
        });
        let colours_only = json!({"accent_own_first_light_colour": "#112233"});
        let built_in_with_colour =
            json!({"accent_name": "moss", "accent_own_first_light_colour": "#112233"});
        for scope in [
            SettingScope::Household,
            SettingScope::Person,
            SettingScope::Device,
        ] {
            assert!(cells("accent", scope, own.clone()).is_ok());
            assert!(cells("accent", scope, partial.clone()).is_err());
            assert!(cells("accent", scope, json!({"accent_name": "own"})).is_err());
            assert!(cells("accent", scope, colours_only.clone()).is_err());
            assert!(cells("accent", scope, built_in_with_colour.clone()).is_err());
            assert!(cells("accent", scope, json!({"accent_name": "moss"})).is_ok());
            assert!(cells("accent", scope, json!(null)).is_ok());
        }
    }

    #[test]
    fn routing_rules_and_quiet_hours_are_checked_against_the_core_types() {
        let schedule = json!({"windows": [
            {"weekdays": ["monday", "tuesday"], "start_minute": 1320, "end_minute": 420}
        ]});
        let rules = json!([{
            "rule_id": "r1", "owner": {"type": "household"}, "what": "everything",
            "when": {"schedule": schedule}, "targets": [{"device": "a"}], "arrival": "sound"
        }]);
        assert!(cells("notification_routing_rules", SettingScope::Household, rules).is_ok());
        assert!(cells("quiet_hours", SettingScope::Person, schedule).is_ok());
        let late = json!({"windows": [
            {"weekdays": ["monday"], "start_minute": 0, "end_minute": 1440}
        ]});
        assert!(cells("quiet_hours", SettingScope::Device, late).is_err());
        assert!(cells("quiet_hours", SettingScope::Device, json!("always")).is_err());
        assert!(cells("quiet_hours", SettingScope::Household, json!(null)).is_err());
    }

    #[test]
    fn repeated_or_empty_windows_and_repeated_list_entries_are_refused() {
        let rule = |when: Value| {
            json!([{
                "rule_id": "r1", "owner": {"type": "household"}, "what": "everything",
                "when": when, "targets": [{"device": "a"}], "arrival": "sound"
            }])
        };
        let window = |weekdays: Value, start: u32| json!({"weekdays": weekdays, "start_minute": start, "end_minute": 100});
        let rules = SettingScope::Household;
        // The same weekday and start minute twice, across windows.
        let twice = json!({"windows": [window(json!(["monday"]), 60), window(json!(["monday", "friday"]), 60)]});
        assert!(cells("quiet_hours", SettingScope::Person, twice.clone()).is_err());
        assert!(
            cells(
                "notification_routing_rules",
                rules,
                rule(json!({"schedule": twice}))
            )
            .is_err()
        );
        // Another start minute on the same weekday is fine.
        let apart =
            json!({"windows": [window(json!(["monday"]), 60), window(json!(["monday"]), 90)]});
        assert!(cells("quiet_hours", SettingScope::Person, apart).is_ok());
        // An empty schedule is refused in a rule, and a window with no weekday anywhere.
        let none = json!({"windows": []});
        assert!(
            cells(
                "notification_routing_rules",
                rules,
                rule(json!({"schedule": none.clone()}))
            )
            .is_err()
        );
        let no_days = json!({"windows": [window(json!([]), 60)]});
        assert!(cells("quiet_hours", SettingScope::Person, no_days.clone()).is_err());
        assert!(
            cells(
                "notification_routing_rules",
                rules,
                rule(json!({"schedule": no_days}))
            )
            .is_err()
        );
        // No windows in quiet hours means none, and "always" is unchanged.
        assert!(cells("quiet_hours", SettingScope::Person, none).is_ok());
        assert!(cells("notification_routing_rules", rules, rule(json!("always"))).is_ok());
        // A list kind twice.
        let device = SettingScope::Device;
        assert!(cells("glance_bar_kinds", device, json!(["alarms", "alarms"])).is_err());
        assert!(cells("glance_bar_kinds", device, json!(["alarms", "list"])).is_ok());
        assert!(cells("glance_bar_lists", device, json!(["a", "a"])).is_err());
    }

    #[test]
    fn keys_and_columns_are_unique() {
        for (index, setting) in SETTINGS.iter().enumerate() {
            assert!(
                SETTINGS[..index]
                    .iter()
                    .all(|other| other.key != setting.key)
            );
        }
        for scope in [
            SettingScope::Household,
            SettingScope::Person,
            SettingScope::Device,
        ] {
            let mut names = Vec::new();
            for setting in SETTINGS.iter().filter(|s| s.scopes.contains(&scope)) {
                names.extend(setting.columns().iter().map(|c| c.name));
            }
            let count = names.len();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), count, "a column name twice at {scope:?}");
        }
    }
}

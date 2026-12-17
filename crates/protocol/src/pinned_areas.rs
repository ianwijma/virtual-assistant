//! The four pinned areas of a device: the value of the `pinned_areas` setting.
//!
//! The value travels as JSON inside `setting.changed`, a list of these entries.
//! The server keeps a row for each in `device_pinned_areas`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a pinned entry points at. The same values as the `pinned_kind` column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PinnedKind {
    /// An area of the app, such as the overview or the timeline.
    Area,
    /// A single list, such as Shopping. The key is the list id.
    List,
    /// A screen of a module. The key names the screen.
    ModuleScreen,
}

/// One pinned entry and the place it holds.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct PinnedArea {
    /// The place, from 1 to 4.
    pub pin_position: u8,
    /// What the entry points at.
    pub pinned_kind: PinnedKind,
    /// Which one: an area name, a list id or a module screen name.
    pub pinned_key: String,
}

/// The most places a device has.
pub const PINNED_AREA_PLACES: u8 = 4;

fn area(pin_position: u8, pinned_key: &str) -> PinnedArea {
    PinnedArea {
        pin_position,
        pinned_kind: PinnedKind::Area,
        pinned_key: pinned_key.to_string(),
    }
}

/// The four a personal device starts with: Overview, the assistant, Timeline and Chat.
pub fn default_pinned_areas_personal() -> Vec<PinnedArea> {
    vec![
        area(1, "overview"),
        area(2, "assistant"),
        area(3, "timeline"),
        area(4, "chat"),
    ]
}

/// The four a household tablet starts with: the assistant, Lists, Timeline and Chat.
pub fn default_pinned_areas_household_tablet() -> Vec<PinnedArea> {
    vec![
        area(1, "assistant"),
        area(2, "lists"),
        area(3, "timeline"),
        area(4, "chat"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_round_trips_as_json() {
        let entry = PinnedArea {
            pin_position: 2,
            pinned_kind: PinnedKind::ModuleScreen,
            pinned_key: "x".to_string(),
        };
        let json = serde_json::to_value(&entry).unwrap();
        assert_eq!(json["pinned_kind"], "module_screen");
        assert_eq!(serde_json::from_value::<PinnedArea>(json).unwrap(), entry);
    }

    #[test]
    fn the_defaults_fill_all_four_places() {
        for set in [
            default_pinned_areas_personal(),
            default_pinned_areas_household_tablet(),
        ] {
            let places: Vec<u8> = set.iter().map(|entry| entry.pin_position).collect();
            assert_eq!(places, [1, 2, 3, 4]);
        }
    }
}

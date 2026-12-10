//! Layouts: how the server keeps a device's screens up to date.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// A layout version of one screen, as a device has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ScreenLayoutVersion {
    /// Our screen's name, for example `timers` or `lists`.
    pub screen: String,
    /// The version of the layout. It rises by one with each change.
    pub layout_version: u32,
}

/// Device to server: the layouts this device has. Sent after `session.welcome`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct LayoutsHeld {
    /// The A2UI catalog version of the device. `None`: it did not say.
    pub a2ui_catalog: Option<u32>,
    /// One entry for each of our screens the device has a layout of.
    pub layouts: Vec<ScreenLayoutVersion>,
}

impl Message for LayoutsHeld {
    const TYPE: &'static str = "layouts.held";
}

/// Server to device: a newer layout of one of our screens. One message for each screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct LayoutUpdate {
    /// Our screen's name.
    pub screen: String,
    /// The version of this layout.
    pub layout_version: u32,
    /// The lowest A2UI catalog version the layout needs.
    pub min_a2ui_catalog: u32,
    /// The layout, as A2UI 1.0 JSON.
    #[ts(type = "unknown")]
    pub a2ui_layout: serde_json::Value,
}

impl Message for LayoutUpdate {
    const TYPE: &'static str = "layouts.update";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Envelope, MessageId};

    #[test]
    fn layout_messages_round_trip() {
        let held = LayoutsHeld {
            a2ui_catalog: Some(2),
            layouts: vec![ScreenLayoutVersion {
                screen: "timers".into(),
                layout_version: 1,
            }],
        };
        let envelope = Envelope::new(MessageId(1), &held).unwrap();
        assert_eq!(envelope.kind, "layouts.held");
        assert_eq!(envelope.body["a2ui_catalog"], 2);
        assert_eq!(envelope.body["layouts"][0]["layout_version"], 1);
        assert_eq!(envelope.decode::<LayoutsHeld>().unwrap().unwrap(), held);

        let update = LayoutUpdate {
            screen: "timers".into(),
            layout_version: 2,
            min_a2ui_catalog: 1,
            a2ui_layout: serde_json::json!({"components": []}),
        };
        let envelope = Envelope::new(MessageId(2), &update).unwrap();
        assert_eq!(envelope.kind, "layouts.update");
        assert_eq!(envelope.body["min_a2ui_catalog"], 1);
        assert_eq!(envelope.decode::<LayoutUpdate>().unwrap().unwrap(), update);
    }
}

//! Help about Heem itself.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::AssistantId;

/// Server to device: the answer that comes now is about a page of the admin panel. The
/// device shows a button under that answer, which opens the page. Sent only to a
/// person's own device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PanelPageOffered {
    /// The assistant that answers.
    pub assistant: AssistantId,
    /// The name of the page, for the button.
    pub page_name: String,
    /// The page's address in the panel, without the first `/`, such as `ai-providers`.
    pub page_address: String,
}

impl Message for PanelPageOffered {
    const TYPE: &'static str = "help.page_offered";
}

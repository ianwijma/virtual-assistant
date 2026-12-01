use std::sync::Mutex;

use crate::ports::PortError;
use crate::ports::tool::{Tool, ToolContext, ToolSpec};

/// A [`Tool`] that records its calls and gives a set answer.
pub struct FakeTool {
    spec: ToolSpec,
    result: Result<serde_json::Value, PortError>,
    calls: Mutex<Vec<(ToolContext, serde_json::Value)>>,
}

impl FakeTool {
    /// A tool with this spec that always gives this result.
    pub fn new(spec: ToolSpec, result: Result<serde_json::Value, PortError>) -> Self {
        Self {
            spec,
            result,
            calls: Mutex::new(Vec::new()),
        }
    }

    /// Every call so far: the context and the arguments.
    pub fn calls(&self) -> Vec<(ToolContext, serde_json::Value)> {
        self.calls.lock().unwrap().clone()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for FakeTool {
    fn spec(&self) -> ToolSpec {
        self.spec.clone()
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        self.calls.lock().unwrap().push((ctx.clone(), args));
        self.result.clone()
    }
}

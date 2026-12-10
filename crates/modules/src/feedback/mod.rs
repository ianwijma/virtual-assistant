//! The module `feedback`: tools to report a bug or suggest a feature.
//!
//! The tools only hand the report to a [`FeedbackFiler`]. The server keeps it
//! until an admin has reviewed it.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Risk};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use serde_json::json;

/// What kind of report it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    /// Something does not work.
    BugReport,
    /// Something that could be better.
    Suggestion,
}

/// A report a person gave, before it is stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiledReport {
    /// What kind of report it is.
    pub kind: ReportKind,
    /// A short title.
    pub title: String,
    /// The person's own words.
    pub words: String,
}

/// The key of a stored report.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReportKey(pub String);

/// Where a report goes. The server stores it and tells the admins.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait FeedbackFiler:
    heem_core::ports::SendOutsideWasm + heem_core::ports::SyncOutsideWasm
{
    /// Store a report from `actor`.
    async fn file(&self, actor: &Actor, report: FiledReport) -> Result<ReportKey, PortError>;
}

/// The tools of the module: `feedback.report_bug` and `feedback.suggest_feature`.
pub fn feedback_tools(filer: Arc<dyn FeedbackFiler>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(FileTool {
            filer: filer.clone(),
            kind: ReportKind::BugReport,
        }),
        Arc::new(FileTool {
            filer,
            kind: ReportKind::Suggestion,
        }),
    ]
}

/// One tool of the module. It files a bug report or a suggestion.
struct FileTool {
    filer: Arc<dyn FeedbackFiler>,
    kind: ReportKind,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for FileTool {
    fn spec(&self) -> ToolSpec {
        let (name, description) = match self.kind {
            ReportKind::BugReport => (
                "feedback.report_bug",
                "Report a bug. An admin reviews it before it is sent on.",
            ),
            ReportKind::Suggestion => (
                "feedback.suggest_feature",
                "Suggest a feature. An admin reviews it before it is sent on.",
            ),
        };
        ToolSpec {
            name: name.to_string(),
            module: "feedback".to_string(),
            description: description.to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "A short title." },
                    "words": { "type": "string", "description": "What the person said, in their own words." }
                },
                "required": ["title", "words"]
            }),
            risk: Risk::Message,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        let title = args["title"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `title` is missing"))?;
        let words = args["words"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `words` is missing"))?;
        let report = FiledReport {
            kind: self.kind,
            title: title.to_string(),
            words: words.to_string(),
        };
        let key = self.filer.file(&ctx.actor, report).await?;
        Ok(json!({ "report_key": key.0, "status": "waiting_for_review" }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_protocol::ids::{AssistantId, DeviceId};

    use super::*;

    #[derive(Default)]
    struct Recording {
        reports: Mutex<Vec<FiledReport>>,
    }

    #[async_trait::async_trait]
    impl FeedbackFiler for Recording {
        async fn file(&self, _actor: &Actor, report: FiledReport) -> Result<ReportKey, PortError> {
            self.reports.lock().unwrap().push(report);
            Ok(ReportKey("r-1".to_string()))
        }
    }

    #[test]
    fn feedback_tools_file_the_right_kind() {
        let recording = Arc::new(Recording::default());
        let tools = feedback_tools(recording.clone());
        let ctx = ToolContext {
            actor: Actor {
                device: DeviceId("tablet".to_string()),
                person: None,
                role: None,
            },
            assistant: AssistantId("assistant-1".to_string()),
            capabilities: Default::default(),
        };
        for (name, kind) in [
            ("feedback.report_bug", ReportKind::BugReport),
            ("feedback.suggest_feature", ReportKind::Suggestion),
        ] {
            let tool = tools.iter().find(|tool| tool.spec().name == name).unwrap();
            let result = block_on(tool.call(&ctx, json!({ "title": "T", "words": "W" }))).unwrap();
            assert_eq!(
                result,
                json!({ "report_key": "r-1", "status": "waiting_for_review" })
            );
            let reports = recording.reports.lock().unwrap();
            assert_eq!(
                reports.last().unwrap(),
                &FiledReport {
                    kind,
                    title: "T".to_string(),
                    words: "W".to_string()
                }
            );
        }
    }
}

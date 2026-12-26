//! The module `timers`: tools that set timers, alarms and reminders, list them and cancel them.

use std::sync::Arc;

use heem_core::notifications::means_the_speaker;
use heem_core::notifications::schedule::Weekday;
use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_core::timers::{NewTimer, Timer, TimerId, TimerKind, Timers};
use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::DeviceId;
use serde_json::{Value, json};

/// The tools of the module: set a timer, an alarm or a reminder, list them, cancel one.
pub fn tools(timers: Arc<dyn Timers>) -> Vec<Arc<dyn Tool>> {
    let mut tools: Vec<Arc<dyn Tool>> = [TimerKind::Timer, TimerKind::Alarm, TimerKind::Reminder]
        .into_iter()
        .map(|kind| {
            Arc::new(SetTool {
                timers: timers.clone(),
                kind,
            }) as Arc<dyn Tool>
        })
        .collect();
    tools.push(Arc::new(ListTool {
        timers: timers.clone(),
    }));
    tools.push(Arc::new(CancelTool { timers }));
    tools
}

/// The tool that sets one kind of timer.
struct SetTool {
    timers: Arc<dyn Timers>,
    kind: TimerKind,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for SetTool {
    fn spec(&self) -> ToolSpec {
        let device = json!({ "type": "string", "description": "The name of the device to ring on, or exactly `my phone` or `my computer` for that of who is speaking. Default: this device." });
        let label = json!({ "type": "string", "description": "What it is for. Optional." });
        let time = json!({ "type": "string", "description": "The time at home, as HH:MM. When the person's device is elsewhere, turn their time and day into those at home." });
        let date = json!({
            "type": "string",
            "description": "The day, as YYYY-MM-DD, such as 2027-01-15. Leave out for the next \
                time the clock reads `time`. With `repeat_days`: the first day it may ring. \
                \"Friday\" is the first Friday to come; \"next Friday\" said on a Friday is a week \
                later. When a day can mean two days, pick one. Always say the day and the date \
                you set, so the person can correct it."
        });
        let repeat_days = json!({
            "type": "array",
            "items": { "type": "string", "enum": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] },
            "description": "The weekdays to repeat on. Optional: leave out to ring once."
        });
        let (name, description, parameters) = match self.kind {
            TimerKind::Timer => (
                "timers.set_timer",
                "Set a timer that counts down and then rings.",
                json!({
                    "type": "object",
                    "properties": {
                        "duration_seconds": { "type": "integer", "description": "How long to count down, in seconds." },
                        "label": label,
                        "device": device
                    },
                    "required": ["duration_seconds"]
                }),
            ),
            TimerKind::Alarm => (
                "timers.set_alarm",
                "Set an alarm that rings at a time of day, today or on a later day.",
                json!({
                    "type": "object",
                    "properties": {
                        "time": time,
                        "date": date,
                        "repeat_days": repeat_days,
                        "label": label,
                        "device": device
                    },
                    "required": ["time"]
                }),
            ),
            TimerKind::Reminder => (
                "timers.set_reminder",
                "Set a reminder: a notification at a time of day, today or on a later day.",
                json!({
                    "type": "object",
                    "properties": {
                        "time": time,
                        "date": date,
                        "text": { "type": "string", "description": "What to remind about." },
                        "repeat_days": repeat_days
                    },
                    "required": ["time", "text"]
                }),
            ),
        };
        ToolSpec {
            name: name.to_string(),
            module: "timers".to_string(),
            description: description.to_string(),
            parameters,
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        }
    }

    fn means_the_speaker(&self, args: &Value) -> bool {
        args["device"].as_str().is_some_and(means_the_speaker)
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let new = match self.kind {
            TimerKind::Timer => {
                let seconds = args["duration_seconds"]
                    .as_u64()
                    .filter(|seconds| *seconds > 0)
                    .ok_or_else(|| {
                        PortError::other(
                            "the argument `duration_seconds` is missing or not a positive whole number",
                        )
                    })?;
                let duration_ms = seconds.checked_mul(1000).ok_or_else(|| {
                    PortError::other("the argument `duration_seconds` is too large")
                })?;
                NewTimer {
                    kind: TimerKind::Timer,
                    label: text(&args, "label"),
                    duration_ms: Some(duration_ms),
                    minute_of_day: None,
                    due_date: None,
                    repeat_days: Vec::new(),
                    ring_on: device(&args),
                }
            }
            TimerKind::Alarm | TimerKind::Reminder => {
                let reminder = self.kind == TimerKind::Reminder;
                let label = if reminder {
                    match args["text"].as_str().filter(|text| !text.is_empty()) {
                        Some(text) => text.to_string(),
                        None => return Err(PortError::other("the argument `text` is missing")),
                    }
                } else {
                    text(&args, "label")
                };
                NewTimer {
                    kind: self.kind,
                    label,
                    duration_ms: None,
                    minute_of_day: Some(parse_time(&args)?),
                    due_date: parse_date(&args)?,
                    repeat_days: parse_days(&args)?,
                    ring_on: if reminder { None } else { device(&args) },
                }
            }
        };
        let timer = self.timers.set(&ctx.actor, new).await?;
        Ok(describe(self.timers.as_ref(), &timer))
    }
}

/// The tool that lists the timers that are set.
struct ListTool {
    timers: Arc<dyn Timers>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ListTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "timers.list_timers".to_string(),
            module: "timers".to_string(),
            description: "List the timers, alarms and reminders that are set.".to_string(),
            parameters: json!({ "type": "object", "properties": {} }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(&self, ctx: &ToolContext, _args: Value) -> Result<Value, PortError> {
        let timers = self.timers.list(&ctx.actor).await?;
        let describe = |timer| describe(self.timers.as_ref(), timer);
        Ok(Value::Array(timers.iter().map(describe).collect()))
    }
}

/// The tool that cancels a timer.
struct CancelTool {
    timers: Arc<dyn Timers>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for CancelTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "timers.cancel_timer".to_string(),
            module: "timers".to_string(),
            description: "Cancel a timer, alarm or reminder.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "The id from `timers.list_timers`." }
                },
                "required": ["id"]
            }),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let id = args["id"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `id` is missing"))?;
        self.timers
            .cancel(&ctx.actor, &TimerId(id.to_string()))
            .await?;
        Ok(json!({ "id": id, "cancelled": true }))
    }
}

/// A text argument, empty when it is missing.
fn text(args: &Value, name: &str) -> String {
    args[name].as_str().unwrap_or_default().to_string()
}

/// The device argument, when one is given.
fn device(args: &Value) -> Option<DeviceId> {
    args["device"]
        .as_str()
        .filter(|name| !name.is_empty())
        .map(|name| DeviceId(name.to_string()))
}

/// The `time` argument, "HH:MM", as minutes since midnight.
fn parse_time(args: &Value) -> Result<u16, PortError> {
    let time = args["time"]
        .as_str()
        .ok_or_else(|| PortError::other("the argument `time` is missing"))?;
    let bad = || PortError::other("the argument `time` must look like 07:30");
    let (hours, minutes) = time.split_once(':').ok_or_else(bad)?;
    let hours: u16 = hours.trim().parse().map_err(|_| bad())?;
    let minutes: u16 = minutes.trim().parse().map_err(|_| bad())?;
    if hours > 23 || minutes > 59 {
        return Err(bad());
    }
    Ok(hours * 60 + minutes)
}

/// The `date` argument, "YYYY-MM-DD". Missing or empty: none. A day that does
/// not exist, such as 29 February 2027, is refused.
fn parse_date(args: &Value) -> Result<Option<CalendarDate>, PortError> {
    let bad = || {
        PortError::other("the argument `date` must be a day that exists, and look like 2027-01-15")
    };
    match args.get("date") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => match value.as_str().ok_or_else(bad)?.trim() {
            "" => Ok(None),
            text => text.parse().map(Some).map_err(|_| bad()),
        },
    }
}

/// The `repeat_days` argument as weekdays, without doubles. Missing: none.
fn parse_days(args: &Value) -> Result<Vec<Weekday>, PortError> {
    let Some(list) = args.get("repeat_days").filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    let bad =
        || PortError::other("`repeat_days` must be a list of mon, tue, wed, thu, fri, sat, sun");
    let mut days = Vec::new();
    for entry in list.as_array().ok_or_else(bad)? {
        let day = match entry.as_str().ok_or_else(bad)?.to_lowercase().as_str() {
            "mon" => Weekday::Monday,
            "tue" => Weekday::Tuesday,
            "wed" => Weekday::Wednesday,
            "thu" => Weekday::Thursday,
            "fri" => Weekday::Friday,
            "sat" => Weekday::Saturday,
            "sun" => Weekday::Sunday,
            _ => return Err(bad()),
        };
        if !days.contains(&day) {
            days.push(day);
        }
    }
    Ok(days)
}

/// A timer as the tools show it. `date` is the day it rings next, which for one
/// that repeats is not the day it starts on. One that does not ring again has
/// the day it had.
fn describe(timers: &dyn Timers, timer: &Timer) -> Value {
    let date = match timer.next_due_at {
        Some(at) if timer.kind != TimerKind::Timer => Some(timers.local_date(at)),
        _ => timer.due_date,
    };
    json!({
        "id": timer.id.0,
        "kind": timer.kind.as_str(),
        "label": timer.label,
        "due_at": timer.next_due_at.map(|at| at.0),
        "date": date.map(|date| format!("{:?} {date}", Weekday::of(date))),
        "time": timer.minute_of_day.map(|minute| format!("{:02}:{:02}", minute / 60, minute % 60)),
        "repeat_days": timer.repeat_days,
        "switched_on": timer.switched_on,
        "ring_on": timer.ring_on.as_ref().map(|device| device.0.clone()),
        "state": timer.state.as_str(),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_core::notifications::schedule::{FixedOffsetCalendar, LocalCalendar};
    use heem_core::ports::permission::Actor;
    use heem_protocol::ids::{AssistantId, Timestamp};

    use super::*;

    #[derive(Default)]
    struct Recording {
        requests: Mutex<Vec<NewTimer>>,
    }

    #[async_trait::async_trait]
    impl Timers for Recording {
        async fn set(&self, _actor: &Actor, new: NewTimer) -> Result<Timer, PortError> {
            self.requests.lock().unwrap().push(new.clone());
            let now = CAL.moment_at("2026-12-26".parse().unwrap(), 600);
            Ok(Timer {
                next_due_at: Some(heem_core::timers::first_due(&new, now, &CAL).unwrap()),
                id: TimerId("t-1".to_string()),
                kind: new.kind,
                label: new.label,
                set_by: None,
                set_on: DeviceId("kitchen".to_string()),
                ring_on: new.ring_on,
                duration_ms: new.duration_ms,
                minute_of_day: new.minute_of_day,
                due_date: new.due_date,
                repeat_days: new.repeat_days,
                state: heem_core::timers::TimerState::Running,
                remaining_ms: None,
                finished_by_device_ring: false,
                switched_on: true,
                created_at: Timestamp(0),
                finished_at: None,
                last_rang_date: None,
            })
        }

        async fn list(&self, _actor: &Actor) -> Result<Vec<Timer>, PortError> {
            Ok(Vec::new())
        }

        fn local_date(&self, at: Timestamp) -> CalendarDate {
            CAL.local_date(at)
        }

        async fn cancel(&self, _actor: &Actor, _id: &TimerId) -> Result<(), PortError> {
            Ok(())
        }
    }

    const CAL: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 60 };

    #[test]
    fn timers_tools_parse_the_arguments() {
        let recording = Arc::new(Recording::default());
        let tools = tools(recording.clone());
        let ctx = ToolContext {
            actor: Actor {
                device: DeviceId("kitchen".to_string()),
                person: None,
                role: None,
            },
            assistant: AssistantId("assistant-1".to_string()),
            capabilities: Default::default(),
        };
        let find = |name: &str| tools.iter().find(|tool| tool.spec().name == name).unwrap();

        let result = block_on(find("timers.set_alarm").call(
            &ctx,
            json!({ "time": "07:30", "repeat_days": ["mon", "fri"], "date": "2027-01-16" }),
        ))
        .unwrap();
        assert_eq!(result["kind"], "alarm");
        // It starts on a Saturday: the day told is that of the first ring.
        assert_eq!(result["date"], "Monday 2027-01-18");
        assert_eq!(result["state"], "running");
        let requests = recording.requests.lock().unwrap();
        assert_eq!(requests[0].minute_of_day, Some(450));
        assert_eq!(
            requests[0].repeat_days,
            vec![Weekday::Monday, Weekday::Friday]
        );
        drop(requests);

        let error = block_on(find("timers.set_timer").call(&ctx, json!({}))).unwrap_err();
        assert!(error.to_string().contains("duration_seconds"));
        let too_large = json!({ "duration_seconds": u64::MAX });
        assert!(block_on(find("timers.set_timer").call(&ctx, too_large)).is_err());
        assert_eq!(recording.requests.lock().unwrap().len(), 1);

        let result = block_on(find("timers.set_reminder").call(
            &ctx,
            json!({ "time": "09:00", "text": "Call the dentist", "date": "2027-01-15" }),
        ))
        .unwrap();
        assert_eq!(result["date"], "Friday 2027-01-15");
        assert_eq!(result["time"], "09:00");
        // There is no 29 February in 2027.
        let no_such_day = json!({ "time": "09:00", "text": "x", "date": "2027-02-29" });
        assert!(block_on(find("timers.set_reminder").call(&ctx, no_such_day)).is_err());
        assert_eq!(recording.requests.lock().unwrap().len(), 2);
    }
}

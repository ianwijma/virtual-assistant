//! When the admins are told about a limit, and in which words. Pure: it reads no clock
//! and no table.

use heem_protocol::ids::Timestamp;
use heem_protocol::usage_limits::{UsageAmount, UsageLimit, UsageUnit};
use jiff::tz::TimeZone;

/// How far a limit is, as the admins are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum NoticeLevel {
    Near,
    Reached,
}

/// What the admins were told about a limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Notice {
    pub level: NoticeLevel,
    /// When the limit would start again, as the service said then.
    pub starts_again_at: Option<Timestamp>,
}

/// What to do after a service told a limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    /// Nothing changed.
    Keep,
    /// The limit started again: the next warning counts as new.
    Forget,
    /// Tell the admins, and note it.
    Tell(Notice),
}

/// Two times this close are the same start: some services tell it a little different
/// each time.
const SAME_START_MS: i64 = 60 * 60 * 1000;

/// How many points under the warning a limit goes before the next warning counts as new.
const WELL_BELOW: f64 = 5.0;

/// How much is used, in percent. None for a service that tells only what is left.
pub(super) fn used_percent(amount: &UsageAmount) -> Option<f64> {
    match *amount {
        UsageAmount::Percent { used_percent } => Some(used_percent),
        UsageAmount::OutOf {
            used_amount,
            limit_amount,
            ..
        } => Some(if limit_amount > 0.0 {
            used_amount / limit_amount * 100.0
        } else {
            // Nothing may be used.
            100.0
        }),
        UsageAmount::Left { .. } => None,
    }
}

/// The step for a limit. `noticed` is what the admins were told before.
pub(super) fn step_for(
    limit: &UsageLimit,
    warn_at_percent: Option<u8>,
    warn_below: Option<f64>,
    noticed: Option<Notice>,
) -> Step {
    let near_from = warn_at_percent.map_or(100.0, f64::from);
    let (level, well_below) = match (used_percent(&limit.amount), &limit.amount) {
        (Some(used), _) => (
            if used >= 100.0 {
                Some(NoticeLevel::Reached)
            } else if used >= near_from {
                Some(NoticeLevel::Near)
            } else {
                None
            },
            used < near_from - WELL_BELOW,
        ),
        (None, UsageAmount::Left { left_amount, .. }) => (
            if *left_amount <= 0.0 {
                Some(NoticeLevel::Reached)
            } else if warn_below.is_some_and(|below| *left_amount < below) {
                Some(NoticeLevel::Near)
            } else {
                None
            },
            true,
        ),
        (None, _) => (None, true),
    };
    let started_again = noticed.is_some_and(|notice| {
        matches!(
            (notice.starts_again_at, limit.starts_again_at),
            (Some(then), Some(now)) if now.0 - then.0 > SAME_START_MS
        )
    });
    let told = noticed.filter(|_| !started_again).map(|one| one.level);
    match level {
        Some(level) if told < Some(level) => Step::Tell(Notice {
            level,
            starts_again_at: limit.starts_again_at,
        }),
        None if noticed.is_some() && (started_again || well_below) => Step::Forget,
        _ => Step::Keep,
    }
}

/// The title and the text of the notification.
pub(super) fn words(
    service_title: &str,
    limit: &UsageLimit,
    level: NoticeLevel,
    now: Timestamp,
    zone: &TimeZone,
) -> (String, String) {
    let starts_again = limit
        .starts_again_at
        .and_then(|at| start_words(at, now, zone))
        .map(|when| format!(" It starts again {when}."))
        .unwrap_or_default();
    let name = &limit.limit_name;
    match (&limit.amount, level) {
        (UsageAmount::Left { .. }, NoticeLevel::Reached) => (
            format!("{service_title} has nothing left"),
            format!("{name}: {}.", amount_words(&limit.amount)),
        ),
        (UsageAmount::Left { .. }, NoticeLevel::Near) => (
            format!("{service_title} is nearly empty"),
            format!("{name}: {}.", amount_words(&limit.amount)),
        ),
        (_, NoticeLevel::Reached) => (
            format!("{service_title} has reached its limit"),
            format!("{name}: {}.{starts_again}", amount_words(&limit.amount)),
        ),
        (_, NoticeLevel::Near) => (
            format!("{service_title} is near its limit"),
            format!("{name}: {}.{starts_again}", amount_words(&limit.amount)),
        ),
    }
}

/// "86% used", "62,300 of 100,000 characters used" or "$41.20".
fn amount_words(amount: &UsageAmount) -> String {
    match *amount {
        // Rounded down, so that 99.6 is not told as reached.
        UsageAmount::Percent { used_percent } => format!("{}% used", used_percent.floor()),
        UsageAmount::OutOf {
            used_amount,
            limit_amount,
            unit,
        } => match unit {
            UsageUnit::Dollars => format!("${used_amount:.2} of ${limit_amount:.2} used"),
            UsageUnit::Characters | UsageUnit::Credits => format!(
                "{} of {} {} used",
                grouped(used_amount),
                grouped(limit_amount),
                unit_word(unit)
            ),
        },
        UsageAmount::Left { left_amount, unit } => match unit {
            UsageUnit::Dollars if left_amount < 0.0 => format!("-${:.2}", -left_amount),
            UsageUnit::Dollars => format!("${left_amount:.2}"),
            UsageUnit::Characters | UsageUnit::Credits => {
                format!("{} {}", grouped(left_amount), unit_word(unit))
            }
        },
    }
}

fn unit_word(unit: UsageUnit) -> &'static str {
    match unit {
        UsageUnit::Characters => "characters",
        UsageUnit::Credits => "credits",
        UsageUnit::Dollars => "dollars",
    }
}

/// 100000 as "100,000".
fn grouped(amount: f64) -> String {
    let whole = amount.trunc() as i64;
    let digits = whole.unsigned_abs().to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    if whole < 0 { format!("-{text}") } else { text }
}

/// "today at 16:00" or "on 14 January at 09:00". None for a time in the past.
fn start_words(at: Timestamp, now: Timestamp, zone: &TimeZone) -> Option<String> {
    if at <= now {
        return None;
    }
    let local = |time: Timestamp| {
        jiff::Timestamp::from_millisecond(time.0)
            .ok()
            .map(|time| time.to_zoned(zone.clone()))
    };
    let (at, now) = (local(at)?, local(now)?);
    Some(if at.date() == now.date() {
        at.strftime("today at %H:%M").to_string()
    } else {
        at.strftime("on %-d %B at %H:%M").to_string()
    })
}

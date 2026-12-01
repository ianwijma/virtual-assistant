//! The contrast check: every text pair reaches at least 4.5 to 1.

use super::color::{Color, contrast};
use super::source::Source;

pub const MINIMUM: f64 = 4.5;

pub struct Row {
    pub label: String,
    pub ratio: f64,
}

/// Every pair, in light and dark, for each accent. Translucent colours are
/// laid over what is under them first.
pub fn rows(src: &Source) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for theme in ["light", "dark"] {
        for accent in src.contexts("accent")? {
            let flat = src.resolve(&[("theme", theme), ("accent", &accent)])?;
            let color =
                |name: &str| -> Result<Color, String> { flat.final_color(flat.by_css(name)?) };
            let bg = color("bg")?;
            let surface = color("surface")?.over(&bg);
            let mut add = |what: &str, fg: Color, under: &Color| {
                let ratio = contrast(&fg.over(under), under);
                rows.push(Row {
                    label: format!("{theme}, {accent}: {what}"),
                    ratio,
                });
            };
            let accent_color = color("accent")?;
            add("text on accent", color("on-accent")?, &accent_color);
            add("accent on bg", accent_color, &bg);
            add("text on bg", color("text")?, &bg);
            add("text-2 on bg", color("text-2")?, &bg);
            for status in ["success", "warning", "danger"] {
                add(&format!("{status} on bg"), color(status)?, &bg);
                add(&format!("{status} on surface"), color(status)?, &surface);
            }
        }
    }
    Ok(rows)
}

/// Known shortfalls, waiting for the owner's answer; see
/// docs/open-questions.md. These pairs are below 4.5 to 1 with the agreed
/// values, and are only warned about. A pair on this list may not get worse
/// than its ratio here (compared at 2 decimals). A pair that is not on the
/// list fails as soon as it is below 4.5. Remove a line when the owner
/// decides and the value is changed.
const KNOWN_SHORTFALLS: [(&str, f64); 11] = [
    ("light, tide: accent on bg", 4.40),
    ("light, tide: success on bg", 4.44),
    ("light, ember: success on bg", 4.43),
    ("light, aurora: success on bg", 4.42),
    ("light, moss: success on bg", 4.44),
    ("light, blossom: text on accent", 4.19),
    ("light, blossom: accent on bg", 3.70),
    ("light, blossom: success on bg", 4.45),
    ("light, cherry: accent on bg", 4.35),
    ("light, cherry: success on bg", 4.43),
    ("light, graphite: success on bg", 4.36),
];

/// The outcome of the check: warnings for known shortfalls, errors for
/// anything else below the minimum or worse than its listed ratio.
pub struct Report {
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

pub fn check(rows: &[Row]) -> Report {
    let mut report = Report {
        warnings: Vec::new(),
        errors: Vec::new(),
    };
    for row in rows.iter().filter(|r| r.ratio < MINIMUM) {
        let shown = (row.ratio * 100.0).round() / 100.0;
        let line = format!("{}: {shown:.2} to 1 (needs {MINIMUM} to 1)", row.label);
        match KNOWN_SHORTFALLS
            .iter()
            .find(|(label, _)| *label == row.label)
        {
            Some((_, listed)) if shown >= *listed => report.warnings.push(line),
            Some((_, listed)) => report
                .errors
                .push(format!("{line}, worse than the known {listed:.2}")),
            None => report.errors.push(line),
        }
    }
    report
}

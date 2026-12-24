//! The contrast check: every text pair reaches at least 4.5 to 1.

use super::color::{Color, contrast};
use super::node::Node;
use super::source::{Flat, Source, alias_path};

pub const MINIMUM: f64 = 4.5;

pub struct Row {
    pub label: String,
    pub ratio: f64,
}

/// A plain panel is `surface` over `bg` with `surface-tint` laid over it. The
/// tint is a gradient, so there is one panel colour at each end of it. The
/// stops and their amounts are read from the source.
fn plain_panels(flat: &Flat, surface: &Color) -> Result<Vec<Color>, String> {
    let tint = flat.by_css("surface-tint")?;
    let gradient = tint
        .ext
        .get("gradient")
        .ok_or("surface-tint has no gradient")?;
    let mut panels = Vec::new();
    for stop in gradient.get("stops").map(Node::arr).unwrap_or_default() {
        let path = stop
            .get("with")
            .and_then(alias_path)
            .ok_or("bad tint stop")?;
        let percent = stop
            .get("percent")
            .and_then(Node::num)
            .ok_or("bad tint stop")?;
        let with = flat.get(path).ok_or_else(|| format!("no token {path}"))?;
        let color = flat.final_color(with)?;
        let stop_color = Color {
            rgb: color.rgb,
            // The stop's amount, times the alpha the colour itself has.
            alpha: percent / 100.0 * color.alpha,
        };
        panels.push(stop_color.over(surface));
    }
    Ok(panels)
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
            let panels = plain_panels(&flat, &surface)?;
            // The lowest ratio over the colours the text can sit on.
            let mut add = |what: &str, fg: Color, unders: &[Color]| {
                let ratio = unders
                    .iter()
                    .map(|under| contrast(&fg.over(under), under))
                    .fold(f64::MAX, f64::min);
                rows.push(Row {
                    label: format!("{theme}, {accent}: {what}"),
                    ratio,
                });
            };
            let accent_color = color("accent")?;
            add("text on accent", color("on-accent")?, &[accent_color]);
            add("accent on bg", accent_color, &[bg]);
            // The page, a chip on it, and the chosen row, also under the pointer.
            // Rounded to 8 bits as drawn, like `accentTextColour` in `@heem/ui`.
            let drawn = |share: f64, under: &Color| Color {
                rgb: accent_color
                    .mix(share, under)
                    .rgb
                    .map(|c| (c * 255.0).round() / 255.0),
                alpha: 1.0,
            };
            let glass = color("glass-solid")?;
            let page = drawn(0.0, &bg);
            let word_grounds = [
                page,
                drawn(0.14, &page),
                drawn(0.14, &glass),
                drawn(0.22, &glass),
            ];
            add("words in the accent", color("accent-text")?, &word_grounds);
            add("text on bg", color("text")?, &[bg]);
            add("text-2 on bg", color("text-2")?, &[bg]);
            add("text on panel", color("text")?, &panels);
            add("text-2 on panel", color("text-2")?, &panels);
            for status in ["success", "warning", "danger"] {
                add(&format!("{status} on bg"), color(status)?, &[bg]);
                add(&format!("{status} on surface"), color(status)?, &[surface]);
                add(&format!("{status} on panel"), color(status)?, &panels);
            }
        }
    }
    Ok(rows)
}

/// Known shortfalls, waiting for the owner's answer; see
/// docs/open-questions.md. These pairs are below 4.5 to 1 with the agreed
/// values, and are only warned about. A pair on this list may not get worse
/// than its ratio here (kept with 4 decimals, compared with a tiny epsilon).
/// A pair that is not on the list fails as soon as it is below 4.5. Remove a
/// line when the owner decides and the value is changed.
const KNOWN_SHORTFALLS: [(&str, f64); 0] = [];

/// Room for rounding when comparing with a listed ratio.
const EPSILON: f64 = 0.0005;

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
            Some((_, listed)) if row.ratio + EPSILON >= *listed => report.warnings.push(line),
            Some((_, listed)) => report
                .errors
                .push(format!("{line}, worse than the known {listed:.4}")),
            None => report.errors.push(line),
        }
    }
    report
}

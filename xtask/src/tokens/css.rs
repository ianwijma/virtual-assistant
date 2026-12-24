//! Writing `tokens.css`: the one theme, as CSS custom properties.

use super::color::{Color, lead, num};
use super::node::Node;
use super::source::{Flat, Source, Token, alias_path};

/// Names that are written without quotes in a font family list.
const GENERIC_FAMILIES: [&str; 11] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "math",
];

/// The same source resolved for light and for dark.
pub struct Pair {
    pub light: Flat,
    pub dark: Flat,
}

impl Pair {
    pub fn new(src: &Source, extra: &[(&str, &str)]) -> Result<Pair, String> {
        let resolve = |theme: &'static str| {
            let mut input = vec![("theme", theme)];
            input.extend_from_slice(extra);
            src.resolve(&input)
        };
        Ok(Pair {
            light: resolve("light")?,
            dark: resolve("dark")?,
        })
    }

    /// `var(--name)` when the value is an alias of a token that has a CSS
    /// name. When light and dark point at different tokens, each gets its own
    /// variable inside `light-dark()`.
    fn alias_var(&self, ty: &str, light: &Node, dark: &Node) -> Option<String> {
        let (l, d) = (alias_path(light)?, alias_path(dark)?);
        let var = |flat: &Flat, path: &str| Some(format!("var(--{})", flat.get(path)?.css()?));
        if l == d {
            var(&self.light, l)
        } else if ty != "color" {
            // `light-dark()` takes colours only; the caller writes one
            // declaration per scheme.
            None
        } else {
            Some(format!(
                "light-dark({}, {})",
                var(&self.light, l)?,
                var(&self.dark, d)?
            ))
        }
    }

    /// The CSS value of a token, or `None` when this input has no such token.
    pub fn render(&self, path: &str) -> Result<Option<String>, String> {
        let (Some(l), Some(d)) = (self.light.get(path), self.dark.get(path)) else {
            return Ok(None);
        };
        if let Some(var) = self.alias_var(&l.ty, &l.value, &d.value) {
            return Ok(Some(var));
        }
        let value = match l.ty.as_str() {
            "color" => light_dark(&self.light.color(&l.value)?, &self.dark.color(&d.value)?),
            "shadow" => self.shadow(l, d)?,
            _ => plain(&self.light, l)?,
        };
        Ok(Some(value))
    }

    /// The light and the dark value of a token that is not a colour but
    /// differs between the two. CSS cannot hold both in one `light-dark()`.
    fn theme_values(&self, path: &str) -> Result<Option<(String, String)>, String> {
        let (Some(l), Some(d)) = (self.light.get(path), self.dark.get(path)) else {
            return Ok(None);
        };
        if matches!(l.ty.as_str(), "color" | "shadow")
            || self.alias_var(&l.ty, &l.value, &d.value).is_some()
        {
            return Ok(None);
        }
        let (a, b) = (plain(&self.light, l)?, plain(&self.dark, d)?);
        Ok((a != b).then_some((a, b)))
    }

    /// `0 2px 8px -2px <colour>`: only the colour may differ.
    fn shadow(&self, l: &Token, d: &Token) -> Result<String, String> {
        let part = |flat: &Flat, token: &Token, key: &str| {
            let node = token
                .value
                .get(key)
                .ok_or_else(|| format!("{}: no {key}", token.path))?;
            flat.value(node)
        };
        let mut words = Vec::new();
        for key in ["offsetX", "offsetY", "blur", "spread"] {
            let (a, b) = (part(&self.light, l, key)?, part(&self.dark, d, key)?);
            if a != b {
                return Err(format!(
                    "{}: only the colour of a shadow may differ",
                    l.path
                ));
            }
            words.push(dimension(&a)?);
        }
        let color = light_dark(
            &self.light.color(&part(&self.light, l, "color")?)?,
            &self.dark.color(&part(&self.dark, d, "color")?)?,
        );
        words.push(color);
        Ok(words.join(" "))
    }

    /// The value of a token worked out from the accent, as `color-mix()`.
    fn derived(&self, path: &str) -> Result<String, String> {
        let l = self
            .light
            .get(path)
            .ok_or_else(|| format!("no token {path}"))?;
        let d = self
            .dark
            .get(path)
            .ok_or_else(|| format!("no token {path}"))?;
        if let Some(mix) = l.ext.get("mix") {
            let base = light_dark(&self.light.color(&l.value)?, &self.dark.color(&d.value)?);
            return self.mix(mix, &base);
        }
        let gradient = l.ext.get("gradient").ok_or("not a derived token")?;
        let angle = gradient
            .get("angle")
            .and_then(Node::num)
            .ok_or("bad gradient")?;
        let stops: Result<Vec<String>, String> = gradient
            .get("stops")
            .map(Node::arr)
            .unwrap_or_default()
            .iter()
            .map(|s| self.mix(s, "transparent"))
            .collect();
        Ok(format!(
            "linear-gradient({}deg,\n    {})",
            num(angle),
            stops?.join(",\n    ")
        ))
    }

    fn mix(&self, mix: &Node, base: &str) -> Result<String, String> {
        let with = mix
            .get("with")
            .and_then(alias_path)
            .and_then(|p| self.light.get(p))
            .and_then(Token::css)
            .ok_or("bad mix")?;
        let percent = mix.get("percent").and_then(Node::num).ok_or("bad mix")?;
        Ok(format!(
            "color-mix(in srgb, var(--{with}) {}%, {base})",
            num(percent)
        ))
    }
}

fn light_dark(light: &Color, dark: &Color) -> String {
    let (a, b) = (light.css(), dark.css());
    if a == b {
        a
    } else {
        format!("light-dark({a}, {b})")
    }
}

fn dimension(value: &Node) -> Result<String, String> {
    let number = value
        .get("value")
        .and_then(Node::num)
        .ok_or("bad dimension")?;
    let unit = value
        .get("unit")
        .and_then(Node::str)
        .ok_or("bad dimension")?;
    Ok(if number == 0.0 {
        "0".to_string()
    } else {
        format!("{}{unit}", num(number))
    })
}

fn family(flat: &Flat, value: &Node) -> Result<String, String> {
    if let Some(var) = alias_path(value)
        .and_then(|p| flat.get(p))
        .and_then(Token::css)
    {
        return Ok(format!("var(--{var})"));
    }
    let value = flat.value(value)?;
    let names = match &value {
        Node::Arr(items) => items.iter().filter_map(Node::str).collect(),
        other => other.str().into_iter().collect::<Vec<_>>(),
    };
    let quote = |n: &str| {
        if GENERIC_FAMILIES.contains(&n) {
            n.to_string()
        } else {
            format!("\"{n}\"")
        }
    };
    Ok(names.into_iter().map(quote).collect::<Vec<_>>().join(", "))
}

/// `weight size/line family`. The line height is a ratio in the source. A
/// whole ratio is written as it is, any other as pixels, as the design does.
fn typography(flat: &Flat, value: &Node) -> Result<String, String> {
    let need = |key: &str| {
        value
            .get(key)
            .ok_or_else(|| format!("typography: no {key}"))
    };
    let font_size = need("fontSize")?;
    let size = font_size
        .get("value")
        .and_then(Node::num)
        .ok_or("bad fontSize")?;
    let unit = font_size
        .get("unit")
        .and_then(Node::str)
        .ok_or("bad fontSize")?;
    let weight = need("fontWeight")?.num().ok_or("bad fontWeight")?;
    let ratio = need("lineHeight")?.num().ok_or("bad lineHeight")?;
    // The Design Tokens format requires it. The `font` shorthand cannot hold it.
    need("letterSpacing")?;
    let line = if ratio.fract() == 0.0 {
        num(ratio)
    } else {
        format!("{}{unit}", num((size * ratio * 1000.0).round() / 1000.0))
    };
    Ok(format!(
        "{} {}{unit}/{line} {}",
        num(weight),
        num(size),
        family(flat, need("fontFamily")?)?
    ))
}

/// The value of a token that does not depend on light or dark.
fn plain(flat: &Flat, token: &Token) -> Result<String, String> {
    let value = flat.value(&token.value)?;
    match token.ty.as_str() {
        // A bare 0 is not a length inside `calc()`, so a zero token keeps a unit.
        "dimension" => dimension(&value).map(|d| if d == "0" { "0px".to_string() } else { d }),
        "duration" => {
            let n = value
                .get("value")
                .and_then(Node::num)
                .ok_or("bad duration")?;
            Ok(format!(
                "{}{}",
                num(n),
                value
                    .get("unit")
                    .and_then(Node::str)
                    .ok_or("bad duration")?
            ))
        }
        "number" => {
            let unit = token
                .ext
                .get("unit")
                .and_then(Node::str)
                .unwrap_or_default();
            Ok(format!("{}{unit}", num(value.num().ok_or("bad number")?)))
        }
        "cubicBezier" => {
            let p: Vec<f64> = value.arr().iter().filter_map(Node::num).collect();
            Ok(if p == [0.0, 0.0, 1.0, 1.0] {
                "linear".to_string()
            } else {
                format!(
                    "cubic-bezier({})",
                    p.iter().map(|x| lead(*x)).collect::<Vec<_>>().join(",")
                )
            })
        }
        "fontFamily" => family(flat, &token.value),
        "typography" => typography(flat, &value),
        other => Err(format!("{}: type {other} is not supported", token.path)),
    }
}

/// The letter spacing of a type token, `None` when it is 0. The `font`
/// shorthand cannot hold it, so it gets a property of its own.
pub fn tracking(flat: &Flat, token: &Token) -> Result<Option<String>, String> {
    if token.ty != "typography" {
        return Ok(None);
    }
    let value = flat.value(&token.value)?;
    let spacing = value
        .get("letterSpacing")
        .ok_or("typography: no letterSpacing")?;
    let number = spacing
        .get("value")
        .and_then(Node::num)
        .ok_or("bad letterSpacing")?;
    let unit = spacing
        .get("unit")
        .and_then(Node::str)
        .ok_or("bad letterSpacing")?;
    Ok((number != 0.0).then(|| format!("{}{unit}", num(number))))
}

/// `  --type-x-tracking: value;`
fn tracking_declaration(token: &Token, value: &str) -> String {
    format!(
        "  --{}-tracking: {value};\n",
        token.css().unwrap_or_default()
    )
}

/// `  --name: value; /* description */`
fn declaration(token: &Token, value: &str) -> String {
    let note = token
        .description
        .as_ref()
        .map(|d| format!(" /* {d} */"))
        .unwrap_or_default();
    format!("  --{}: {value};{note}\n", token.css().unwrap_or_default())
}

/// Declarations of the tokens that differ from the default input.
fn changes(default: &Pair, other: &Pair) -> Result<String, String> {
    let mut out = String::new();
    for token in default
        .light
        .tokens
        .iter()
        .filter(|t| t.css().is_some() && !t.is_derived())
    {
        let (a, b) = (default.render(&token.path)?, other.render(&token.path)?);
        if let (Some(a), Some(b), Some(changed)) = (a, b, other.light.get(&token.path))
            && a != b
        {
            out.push_str(&declaration(changed, &b));
        }
        let (a, b) = (
            tracking(&default.light, token)?,
            other
                .light
                .get(&token.path)
                .map(|t| tracking(&other.light, t))
                .transpose()?
                .flatten(),
        );
        if a != b {
            let value = b.unwrap_or_else(|| "0".to_string());
            out.push_str(&tracking_declaration(token, &value));
        }
    }
    Ok(out)
}

fn block(selector: &str, body: &str) -> String {
    format!("{selector} {{\n{body}}}\n")
}

/// A rule inside `@media`.
fn media(query: &str, selector: &str, body: &str) -> String {
    let inner: String = block(selector, body)
        .lines()
        .map(|line| format!("  {line}\n"))
        .collect();
    block(&format!("@media {query}"), &inner)
}

pub fn generate(src: &Source) -> Result<String, String> {
    let default = Pair::new(src, &[])?;

    // Split the tokens: plain ones, ones that differ between light and dark but
    // are not colours, and ones worked out from the accent.
    let mut root = String::new();
    let (mut theme_light, mut theme_dark, mut derived) =
        (String::new(), String::new(), String::new());
    for (index, (_, description)) in default.light.sections.iter().enumerate() {
        let mut section = String::new();
        for token in default
            .light
            .tokens
            .iter()
            .filter(|t| t.section == index && t.css().is_some())
        {
            if token.is_derived() {
                derived.push_str(&declaration(token, &default.derived(&token.path)?));
            } else if let Some((l, d)) = default.theme_values(&token.path)? {
                theme_light.push_str(&declaration(token, &l));
                theme_dark.push_str(&declaration(token, &d));
            } else if let Some(value) = default.render(&token.path)? {
                section.push_str(&declaration(token, &value));
                if let Some(spacing) = tracking(&default.light, token)? {
                    section.push_str(&tracking_declaration(token, &spacing));
                }
            }
        }
        if !section.is_empty() {
            if let Some(text) = description {
                root.push_str(&format!("  /* {text} */\n"));
            }
            root.push_str(&section);
            root.push('\n');
        }
    }
    let root = root.trim_end().to_string() + "\n";

    let mut out = String::from(
        "/*\n  The Heem design tokens as CSS custom properties.\n\n  GENERATED by `cargo run -p heem-xtask -- tokens` from\n  packages/tokens/src/heem.resolver.json. Do not edit this file.\n\n  Light and dark: every colour is written as light-dark(light, dark) and\n  follows the device. Put class \"light\" or \"dark\" on an element to force one.\n  Accent: put one of the accent classes on any element.\n  Density: roomy by default, class \"compact\" for the desktop and admin panel.\n  Motion: full by default, class \"reduced-motion\" to force reduced motion.\n*/\n\n",
    );
    out.push_str(&block(
        ":root",
        &format!("  color-scheme: light dark;\n{theme_light}"),
    ));
    out.push_str(&media("(prefers-color-scheme: dark)", ":root", &theme_dark));
    out.push_str(&block(
        ".light",
        &format!("  color-scheme: light;\n{theme_light}"),
    ));
    out.push_str(&block(
        ".dark",
        &format!("  color-scheme: dark;\n{theme_dark}"),
    ));
    out.push_str("/* Text colour is set again where the scheme is forced, or it would be inherited already worked out. */\n");
    out.push_str(&block(".light, .dark", "  color: var(--text);\n"));
    out.push('\n');
    out.push_str(&block(":root", &root));

    let compact = Pair::new(src, &[("density", "compact")])?;
    out.push('\n');
    out.push_str(&block(".compact", &changes(&default, &compact)?));

    // Accent classes carry every token that differs between accents.
    let mut accents = Vec::new();
    for name in src.contexts("accent")? {
        let pair = Pair::new(src, &[("accent", &name)])?;
        accents.push((name, pair));
    }
    let mut varying: Vec<&Token> = Vec::new();
    for (_, pair) in &accents {
        for token in pair
            .light
            .tokens
            .iter()
            .filter(|t| t.css().is_some() && !t.is_derived())
        {
            // The tokens the accent modifier sets are written in every class,
            // even when all accents agree (such as `--on-accent`), so an accent
            // inside another accent gets its own values.
            let owned = token.path.starts_with("accent.");
            let changed = pair.render(&token.path)? != default.render(&token.path)?;
            if (changed || owned) && !varying.iter().any(|v| v.path == token.path) {
                varying.push(token);
            }
        }
    }
    out.push('\n');
    for (name, pair) in &accents {
        let mut body = String::new();
        for token in &varying {
            if let (Some(value), Some(own)) =
                (pair.render(&token.path)?, pair.light.get(&token.path))
            {
                body.push_str(&declaration(own, &value));
            }
        }
        out.push_str(&block(&format!(".accent-{name}"), &body));
    }

    let reduced = Pair::new(src, &[("motion", "reduced")])?;
    let body = changes(&default, &reduced)?;
    out.push('\n');
    out.push_str(&media("(prefers-reduced-motion: reduce)", ":root", &body));
    out.push_str(&block(".reduced-motion", &body));

    out.push_str("\n/* Tokens worked out from the accent. They are declared again in every scope that can\n   change the accent or the mode, so they are worked out again there. */\n");
    out.push_str(&block(
        ":root, .light, .dark, [class*=\"accent-\"]",
        &derived,
    ));
    Ok(out)
}

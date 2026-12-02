//! Colours: reading a Design Tokens colour, writing CSS, and the contrast maths.

use super::node::Node;

/// Write a number with at most four decimals and no trailing zeros.
pub fn num(x: f64) -> String {
    let s = format!("{x:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// Like `num`, without the zero before the point: `.2`, not `0.2`.
pub fn lead(x: f64) -> String {
    let s = num(x);
    if let Some(rest) = s.strip_prefix("0.") {
        format!(".{rest}")
    } else if let Some(rest) = s.strip_prefix("-0.") {
        format!("-.{rest}")
    } else {
        s
    }
}

/// An sRGB colour. The channels are kept at 8 bits, as in the CSS.
#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub rgb: [f64; 3],
    pub alpha: f64,
}

impl Color {
    /// Read the `$value` of a colour token. Only sRGB is used.
    pub fn parse(value: &Node) -> Result<Color, String> {
        if value.get("colorSpace").and_then(Node::str) != Some("srgb") {
            return Err(format!("only srgb colours are supported: {value:?}"));
        }
        let parts = value.get("components").map(Node::arr).unwrap_or_default();
        let channel = |i: usize| match parts.get(i).and_then(Node::num) {
            Some(c) => Ok((c * 255.0).round() / 255.0),
            None => Err(format!("bad colour components: {value:?}")),
        };
        let alpha = value.get("alpha").and_then(Node::num).unwrap_or(1.0);
        Ok(Color {
            rgb: [channel(0)?, channel(1)?, channel(2)?],
            alpha,
        })
    }

    fn bytes(&self) -> [u8; 3] {
        self.rgb.map(|c| (c * 255.0).round() as u8)
    }

    /// The CSS form: `#RRGGBB`, `rgba(r,g,b,.a)` or `transparent`.
    pub fn css(&self) -> String {
        let [r, g, b] = self.bytes();
        if self.alpha <= 0.0 {
            "transparent".to_string()
        } else if self.alpha >= 1.0 {
            format!("#{r:02X}{g:02X}{b:02X}")
        } else {
            format!("rgba({r},{g},{b},{})", lead(self.alpha))
        }
    }

    /// This colour laid over an opaque background.
    pub fn over(&self, bg: &Color) -> Color {
        let rgb = [0, 1, 2].map(|i| self.rgb[i] * self.alpha + bg.rgb[i] * (1.0 - self.alpha));
        Color { rgb, alpha: 1.0 }
    }

    /// `color-mix(in srgb, self fraction, base)` for opaque colours.
    pub fn mix(&self, fraction: f64, base: &Color) -> Color {
        let rgb = [0, 1, 2].map(|i| self.rgb[i] * fraction + base.rgb[i] * (1.0 - fraction));
        Color { rgb, alpha: 1.0 }
    }

    /// WCAG relative luminance.
    pub fn luminance(&self) -> f64 {
        let lin = |c: f64| {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let [r, g, b] = self.rgb.map(lin);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
}

/// WCAG contrast ratio of two opaque colours.
pub fn contrast(a: &Color, b: &Color) -> f64 {
    let (x, y) = (a.luminance(), b.luminance());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_21() {
        let black = Color {
            rgb: [0.0; 3],
            alpha: 1.0,
        };
        let white = Color {
            rgb: [1.0; 3],
            alpha: 1.0,
        };
        assert!((contrast(&black, &white) - 21.0).abs() < 1e-9);
    }
}

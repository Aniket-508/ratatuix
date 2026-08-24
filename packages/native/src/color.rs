//! Color parsing: CSS strings -> ratatui `Color`.
//!
//! Terminal colors are not a subset of sRGB. An ANSI palette name like `red`
//! resolves against the user's terminal theme, which is what a TUI usually
//! wants, while `#ff0000` pins an exact truecolor value the theme cannot
//! retint. Both matter, so both are accepted and the palette wins on names.
//!
//! Resolution order:
//!   1. `reset` / `transparent` -> `Color::Reset` (the terminal default).
//!   2. `ansi(N)` -> `Color::Indexed(N)`, the xterm-256 palette.
//!   3. ratatui's own `FromStr` -> the 16 ANSI palette names + `#rrggbb`.
//!   4. `csscolorparser` -> `Color::Rgb`, covering `rgb()`, `hsl()`, `oklch()`
//!      and every other CSS Color 4 form.
//!
//! An unparseable string yields `None`. Callers drop that one property rather
//! than rejecting the whole style object, matching gpuix.

use ratatui::style::Color;
use std::str::FromStr;

/// Parse a CSS-ish color string into a ratatui `Color`.
pub fn parse_color(input: &str) -> Option<Color> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower == "reset" || lower == "transparent" || lower == "none" {
        return Some(Color::Reset);
    }

    if let Some(index) = parse_ansi_index(&lower) {
        return Some(Color::Indexed(index));
    }

    // ratatui understands the 16 palette names ("red", "light-blue", ...)
    // plus "#rrggbb". Palette names are preferred over the CSS values with
    // the same spelling so terminal themes keep control of their own colors.
    if let Ok(color) = Color::from_str(&lower) {
        return Some(color);
    }

    let css = csscolorparser::parse(trimmed).ok()?;
    let [r, g, b, _a] = css.to_rgba8();
    Some(Color::Rgb(r, g, b))
}

/// `ansi(N)` / `ansi (N)` -> palette index. Values above 255 are rejected.
fn parse_ansi_index(lower: &str) -> Option<u8> {
    let rest = lower.strip_prefix("ansi")?.trim_start();
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?;
    inner.trim().parse::<u8>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_names_beat_css_values() {
        // Color::Red, not Color::Rgb(255, 0, 0): the terminal theme decides
        // what "red" looks like.
        assert_eq!(parse_color("red"), Some(Color::Red));
        assert_eq!(parse_color("RED"), Some(Color::Red));
        assert_eq!(parse_color("light-blue"), Some(Color::LightBlue));
    }

    #[test]
    fn hex_is_truecolor() {
        assert_eq!(parse_color("#ff8800"), Some(Color::Rgb(255, 136, 0)));
        assert_eq!(parse_color("#f80"), Some(Color::Rgb(255, 136, 0)));
    }

    #[test]
    fn css_functions_resolve_to_rgb() {
        assert_eq!(parse_color("rgb(1, 2, 3)"), Some(Color::Rgb(1, 2, 3)));
        assert!(matches!(
            parse_color("oklch(70% 0.1 250)"),
            Some(Color::Rgb(..))
        ));
        assert!(matches!(
            parse_color("hsl(120, 100%, 50%)"),
            Some(Color::Rgb(..))
        ));
    }

    #[test]
    fn indexed_palette() {
        assert_eq!(parse_color("ansi(240)"), Some(Color::Indexed(240)));
        assert_eq!(parse_color("ansi(0)"), Some(Color::Indexed(0)));
        // Out of range falls through to the CSS parser, which also fails.
        assert_eq!(parse_color("ansi(256)"), None);
    }

    #[test]
    fn reset_covers_the_transparent_spellings() {
        assert_eq!(parse_color("reset"), Some(Color::Reset));
        assert_eq!(parse_color("transparent"), Some(Color::Reset));
    }

    #[test]
    fn garbage_is_rejected_not_defaulted() {
        assert_eq!(parse_color("not-a-color"), None);
        assert_eq!(parse_color(""), None);
        assert_eq!(parse_color("   "), None);
    }
}

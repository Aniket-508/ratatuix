//! `StyleDesc` — the serde shape of the `style` prop as it crosses the FFI.
//!
//! This is deliberately *not* a napi struct. React sends style objects inside
//! the `applyBatch` JSON payload, so a plain serde struct with camelCase field
//! names decodes them in one pass.
//!
//! # Divergence from gpuix
//!
//! Layout is identical: every field here maps onto a `taffy::Style` field, the
//! same engine GPUI drives. Only the unit changes — a number is **terminal
//! cells** (one column wide, one row tall), not pixels.
//!
//! The visual half is rebuilt for a cell grid:
//!
//! | gpuix (GPU)                      | ratatuix (terminal)                  |
//! |----------------------------------|--------------------------------------|
//! | `borderWidth` + `borderRadius`   | `borderStyle` (line-drawing glyphs)  |
//! | `fontWeight`, `fontSize`         | `bold`, `dim` (no size axis at all)  |
//! | `boxShadow`, `opacity`           | dropped — no compositing in a cell   |
//! | `cursor`                         | dropped — no pointer to restyle      |
//!
//! and gains attributes only a terminal has: `italic`, `underline`, `reverse`,
//! `strikethrough`, `blink`, `underlineColor`.

use serde::{Deserialize, Deserializer};

/// A length along one axis: a cell count, `"auto"`, or a `"NN%"` string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DimensionValue {
    Cells(f32),
    Percent(f32),
    Auto,
}

impl<'de> Deserialize<'de> for DimensionValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Number(f32),
            Text(String),
        }

        match Raw::deserialize(deserializer)? {
            Raw::Number(n) => Ok(DimensionValue::Cells(n)),
            Raw::Text(text) => {
                let trimmed = text.trim();
                if trimmed.eq_ignore_ascii_case("auto") {
                    return Ok(DimensionValue::Auto);
                }
                if let Some(pct) = trimmed.strip_suffix('%') {
                    if let Ok(value) = pct.trim().parse::<f32>() {
                        return Ok(DimensionValue::Percent(value / 100.0));
                    }
                }
                // A bare numeric string is a cell count. Anything else is a
                // typo; `auto` keeps layout running instead of failing it.
                match trimmed.parse::<f32>() {
                    Ok(value) => Ok(DimensionValue::Cells(value)),
                    Err(_) => Ok(DimensionValue::Auto),
                }
            }
        }
    }
}

/// How a box draws its border. Maps onto `ratatui::widgets::BorderType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BorderStyleValue {
    None,
    Plain,
    Rounded,
    Double,
    Thick,
    QuadrantInside,
    QuadrantOutside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverflowValue {
    Visible,
    Hidden,
    Scroll,
    Clip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlignValue {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WhiteSpaceValue {
    /// Wrap at the box width.
    Normal,
    /// One line, clipped or ellipsized at the box width.
    Nowrap,
    /// Honour `\n`, never wrap on width.
    Pre,
}

/// The `style` prop. Every field is optional; absent means "inherit or default".
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StyleDesc {
    // ── Layout ───────────────────────────────────────────────────────
    /// `"flex"` (default), `"block"`, or `"none"` to remove from layout.
    pub display: Option<String>,
    /// React's `hideInstance` sends `visibility: "hidden"`; it must round-trip.
    pub visibility: Option<String>,
    pub flex_direction: Option<String>,
    pub flex_wrap: Option<String>,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub flex_basis: Option<DimensionValue>,
    pub align_items: Option<String>,
    pub align_self: Option<String>,
    pub align_content: Option<String>,
    pub justify_content: Option<String>,

    // ── Gaps ─────────────────────────────────────────────────────────
    pub gap: Option<f32>,
    pub row_gap: Option<f32>,
    pub column_gap: Option<f32>,

    // ── Sizing ───────────────────────────────────────────────────────
    pub width: Option<DimensionValue>,
    pub height: Option<DimensionValue>,
    pub min_width: Option<DimensionValue>,
    pub min_height: Option<DimensionValue>,
    pub max_width: Option<DimensionValue>,
    pub max_height: Option<DimensionValue>,

    // ── Padding ──────────────────────────────────────────────────────
    pub padding: Option<f32>,
    pub padding_top: Option<f32>,
    pub padding_right: Option<f32>,
    pub padding_bottom: Option<f32>,
    pub padding_left: Option<f32>,

    // ── Margin ───────────────────────────────────────────────────────
    pub margin: Option<f32>,
    pub margin_top: Option<f32>,
    pub margin_right: Option<f32>,
    pub margin_bottom: Option<f32>,
    pub margin_left: Option<f32>,

    // ── Position ─────────────────────────────────────────────────────
    pub position: Option<String>,
    pub top: Option<DimensionValue>,
    pub right: Option<DimensionValue>,
    pub bottom: Option<DimensionValue>,
    pub left: Option<DimensionValue>,

    // ── Overflow ─────────────────────────────────────────────────────
    pub overflow: Option<OverflowValue>,
    pub overflow_x: Option<OverflowValue>,
    pub overflow_y: Option<OverflowValue>,

    // ── Color ────────────────────────────────────────────────────────
    pub background_color: Option<String>,
    /// Inherits down the tree, unlike GPUI. See `paint::Inherited`.
    pub color: Option<String>,

    // ── Border ───────────────────────────────────────────────────────
    /// Any value but `none` reserves one cell on each side for the glyphs.
    pub border_style: Option<BorderStyleValue>,
    pub border_color: Option<String>,
    /// Text drawn into the top border line.
    pub title: Option<String>,

    // ── Text attributes (terminal-native; inherit down the tree) ──────
    pub bold: Option<bool>,
    pub dim: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub underline_color: Option<String>,
    pub reverse: Option<bool>,
    pub strikethrough: Option<bool>,
    pub blink: Option<bool>,

    // ── Text layout ──────────────────────────────────────────────────
    pub text_align: Option<TextAlignValue>,
    pub white_space: Option<WhiteSpaceValue>,
    /// Truncate to N lines. The last kept line gets an ellipsis.
    pub line_clamp: Option<u32>,

    // ── Hit testing ──────────────────────────────────────────────────
    /// `"none"` passes clicks through to whatever is painted beneath.
    pub pointer_events: Option<String>,
}

impl StyleDesc {
    /// `display: none` or `visibility: hidden` — the element and its subtree
    /// contribute nothing to layout or paint.
    pub fn is_hidden(&self) -> bool {
        self.display.as_deref() == Some("none") || self.visibility.as_deref() == Some("hidden")
    }

    pub fn border(&self) -> BorderStyleValue {
        self.border_style.unwrap_or(BorderStyleValue::None)
    }

    /// A border consumes one cell per side.
    pub fn has_border(&self) -> bool {
        self.border() != BorderStyleValue::None || self.title.is_some()
    }

    /// Resolved overflow on the horizontal axis.
    pub fn overflow_x(&self) -> OverflowValue {
        self.overflow_x
            .or(self.overflow)
            .unwrap_or(OverflowValue::Visible)
    }

    /// Resolved overflow on the vertical axis.
    pub fn overflow_y(&self) -> OverflowValue {
        self.overflow_y
            .or(self.overflow)
            .unwrap_or(OverflowValue::Visible)
    }

    pub fn scrolls_y(&self) -> bool {
        self.overflow_y() == OverflowValue::Scroll
    }

    pub fn scrolls_x(&self) -> bool {
        self.overflow_x() == OverflowValue::Scroll
    }

    /// Whether this box clips its children to its own rect.
    pub fn clips(&self) -> bool {
        !matches!(self.overflow_x(), OverflowValue::Visible)
            || !matches!(self.overflow_y(), OverflowValue::Visible)
    }

    pub fn ignores_pointer(&self) -> bool {
        self.pointer_events.as_deref() == Some("none")
    }

    /// A filled background swallows clicks aimed at boxes painted beneath it,
    /// matching gpuix's `should_occlude`.
    pub fn occludes(&self) -> bool {
        !self.ignores_pointer() && (self.background_color.is_some() || self.has_border())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> StyleDesc {
        serde_json::from_str(json).expect("style should decode")
    }

    #[test]
    fn empty_object_is_all_defaults() {
        let style = parse("{}");
        assert_eq!(style, StyleDesc::default());
        assert!(!style.is_hidden());
        assert!(!style.has_border());
    }

    #[test]
    fn camel_case_keys_map_to_snake_case_fields() {
        let style =
            parse(r##"{"flexDirection":"column","backgroundColor":"#111","paddingTop":2}"##);
        assert_eq!(style.flex_direction.as_deref(), Some("column"));
        assert_eq!(style.background_color.as_deref(), Some("#111"));
        assert_eq!(style.padding_top, Some(2.0));
    }

    #[test]
    fn dimensions_accept_cells_percent_and_auto() {
        let style = parse(r#"{"width":20,"height":"50%","minWidth":"auto","maxWidth":"12"}"#);
        assert_eq!(style.width, Some(DimensionValue::Cells(20.0)));
        assert_eq!(style.height, Some(DimensionValue::Percent(0.5)));
        assert_eq!(style.min_width, Some(DimensionValue::Auto));
        assert_eq!(style.max_width, Some(DimensionValue::Cells(12.0)));
    }

    #[test]
    fn unknown_keys_are_ignored_not_fatal() {
        // gpuix drops GPU-only properties silently; a shared component library
        // passing `borderRadius` must not break the whole style object.
        let style = parse(r#"{"borderRadius":8,"boxShadow":{"offsetX":1},"bold":true}"#);
        assert_eq!(style.bold, Some(true));
    }

    #[test]
    fn react_hide_instance_round_trips() {
        assert!(parse(r#"{"visibility":"hidden"}"#).is_hidden());
        assert!(parse(r#"{"display":"none"}"#).is_hidden());
    }

    #[test]
    fn overflow_axes_fall_back_to_the_shorthand() {
        let style = parse(r#"{"overflow":"scroll","overflowX":"hidden"}"#);
        assert_eq!(style.overflow_x(), OverflowValue::Hidden);
        assert_eq!(style.overflow_y(), OverflowValue::Scroll);
        assert!(style.scrolls_y());
        assert!(!style.scrolls_x());
        assert!(style.clips());
    }

    #[test]
    fn border_and_title_both_reserve_edges() {
        assert!(parse(r#"{"borderStyle":"rounded"}"#).has_border());
        assert!(parse(r#"{"title":"Logs"}"#).has_border());
        assert!(!parse(r#"{"borderStyle":"none"}"#).has_border());
    }

    #[test]
    fn occlusion_matches_gpuix_semantics() {
        assert!(parse(r##"{"backgroundColor":"#000"}"##).occludes());
        assert!(!parse(r##"{"backgroundColor":"#000","pointerEvents":"none"}"##).occludes());
        assert!(!parse("{}").occludes());
    }
}

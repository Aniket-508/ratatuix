//! Text measurement and wrapping in terminal cells.
//!
//! One function produces the wrapped lines, and both taffy's measure callback
//! and the painter call it. That is the whole point of this module: if measure
//! and paint disagreed by even one cell, boxes would size to one shape and
//! draw another. gpuix gets that consistency for free because GPUI measures
//! and paints the same text system; here it has to be deliberate.
//!
//! Width is `unicode_width`'s display width, so CJK and emoji count as two
//! cells. Segmentation is by grapheme cluster, so a combining accent or a
//! ZWJ emoji sequence is never split down the middle.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::style::WhiteSpaceValue;

/// Display width of a string in terminal cells.
pub fn display_width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// Wrap `text` to `max_width` cells.
///
/// `\n` always starts a new line. `Nowrap` and `Pre` never wrap on width;
/// `Normal` wraps at word boundaries and hard-breaks any single word too long
/// to fit. A `max_width` of zero yields one empty line per input line rather
/// than looping forever.
pub fn wrap_text(text: &str, max_width: usize, white_space: WhiteSpaceValue) -> Vec<String> {
    let mut out = Vec::new();

    for raw_line in text.split('\n') {
        match white_space {
            WhiteSpaceValue::Nowrap | WhiteSpaceValue::Pre => {
                out.push(raw_line.to_string());
            }
            WhiteSpaceValue::Normal => {
                if max_width == 0 {
                    out.push(String::new());
                    continue;
                }
                wrap_line(raw_line, max_width, &mut out);
            }
        }
    }

    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Greedy word wrap for one logical line.
fn wrap_line(line: &str, max_width: usize, out: &mut Vec<String>) {
    if line.is_empty() {
        out.push(String::new());
        return;
    }

    let mut current = String::new();
    let mut current_width = 0usize;

    // `split_word_bounds` keeps whitespace as its own token, so trailing
    // spaces can be dropped at a break without losing interior spacing.
    for word in line.split_word_bounds() {
        let word_width = display_width(word);

        if word.chars().all(char::is_whitespace) {
            // Never open a line with the space that followed a break.
            if current_width == 0 {
                continue;
            }
            if current_width + word_width > max_width {
                out.push(current.trim_end().to_string());
                current.clear();
                current_width = 0;
                continue;
            }
            current.push_str(word);
            current_width += word_width;
            continue;
        }

        if current_width + word_width <= max_width {
            current.push_str(word);
            current_width += word_width;
            continue;
        }

        // Flush the line in progress before placing this word. Normal
        // whitespace collapses at a line break, so do not paint a trailing
        // space in the final cell.
        if current_width > 0 {
            out.push(current.trim_end().to_string());
            current.clear();
            current_width = 0;
        }

        if word_width <= max_width {
            current.push_str(word);
            current_width = word_width;
            continue;
        }

        // A single word wider than the box: hard-break it by grapheme.
        for chunk in break_graphemes(word, max_width) {
            let chunk_width = display_width(&chunk);
            if chunk_width == max_width {
                out.push(chunk);
            } else {
                current = chunk;
                current_width = chunk_width;
            }
        }
    }

    if current_width > 0 || out.is_empty() {
        // Preserve author-supplied trailing whitespace at the end of a logical
        // text node. React may split inline content into sibling text nodes
        // (`\"Count: \"`, `count`), so trimming here would concatenate them.
        out.push(current);
    }
}

/// Split a too-long word into chunks of at most `max_width` cells, never
/// splitting a grapheme cluster.
fn break_graphemes(word: &str, max_width: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut chunk = String::new();
    let mut chunk_width = 0usize;

    for grapheme in word.graphemes(true) {
        let width = display_width(grapheme).max(1);
        if chunk_width + width > max_width && chunk_width > 0 {
            chunks.push(std::mem::take(&mut chunk));
            chunk_width = 0;
        }
        chunk.push_str(grapheme);
        chunk_width += width;
    }
    if !chunk.is_empty() {
        chunks.push(chunk);
    }
    chunks
}

/// Truncate to `max_width` cells, appending `…` when anything was removed.
///
/// The ellipsis occupies one cell, so a one-cell box shows only `…`.
pub fn truncate_ellipsis(text: &str, max_width: usize) -> String {
    if display_width(text) <= max_width {
        return text.to_string();
    }
    if max_width == 0 {
        return String::new();
    }
    if max_width == 1 {
        return "…".to_string();
    }

    let budget = max_width - 1;
    let mut out = String::new();
    let mut width = 0usize;
    for grapheme in text.graphemes(true) {
        let gw = display_width(grapheme).max(1);
        if width + gw > budget {
            break;
        }
        out.push_str(grapheme);
        width += gw;
    }
    out.push('…');
    out
}

/// Clip to a horizontal cell window, used when a parent scrolls on X.
///
/// Returns the visible substring plus the number of blank cells to emit first,
/// which is how a double-width glyph straddling the left edge is handled: the
/// glyph is dropped and one pad cell takes its place, so columns stay aligned.
pub fn clip_horizontal(text: &str, skip: usize, width: usize) -> (usize, String) {
    if width == 0 {
        return (0, String::new());
    }

    let mut cursor = 0usize;
    let mut lead_pad = 0usize;
    let mut out = String::new();
    let mut out_width = 0usize;

    for grapheme in text.graphemes(true) {
        let gw = display_width(grapheme).max(1);
        let start = cursor;
        let end = cursor + gw;
        cursor = end;

        if end <= skip {
            continue;
        }
        if start < skip {
            // Straddles the left edge: pad the exposed columns.
            let exposed = end - skip;
            let pad = exposed.min(width);
            lead_pad += pad;
            out_width += pad;
            if out_width >= width {
                break;
            }
            continue;
        }
        if out_width + gw > width {
            break;
        }
        out.push_str(grapheme);
        out_width += gw;
    }

    (lead_pad, out)
}

/// Measure text as taffy needs it: the width of the longest line when
/// unconstrained, and the wrapped line count at a given width.
pub struct TextMeasure {
    pub content: String,
    pub white_space: WhiteSpaceValue,
}

impl TextMeasure {
    /// Widest single line, ignoring any wrapping.
    pub fn max_line_width(&self) -> usize {
        self.content
            .split('\n')
            .map(display_width)
            .max()
            .unwrap_or(0)
    }

    /// Longest unbreakable run — the narrowest this text can get without
    /// hard-breaking a word. taffy's min-content width.
    pub fn min_line_width(&self) -> usize {
        if self.white_space != WhiteSpaceValue::Normal {
            return self.max_line_width();
        }
        self.content
            .split('\n')
            .flat_map(|line| line.split_word_bounds())
            .filter(|word| !word.chars().all(char::is_whitespace))
            .map(display_width)
            .max()
            .unwrap_or(0)
    }

    /// Wrapped size at a concrete width, in cells.
    pub fn size_at(&self, width: usize) -> (usize, usize) {
        let lines = wrap_text(&self.content, width, self.white_space);
        let widest = lines.iter().map(|l| display_width(l)).max().unwrap_or(0);
        (widest, lines.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use WhiteSpaceValue::{Normal, Nowrap, Pre};

    #[test]
    fn wraps_at_word_boundaries() {
        assert_eq!(
            wrap_text("the quick brown fox", 10, Normal),
            vec!["the quick", "brown fox"]
        );
    }

    #[test]
    fn does_not_leak_the_break_space_onto_the_next_line() {
        for line in wrap_text("alpha beta gamma delta", 11, Normal) {
            assert!(!line.starts_with(' '), "leading space in {line:?}");
        }
    }

    #[test]
    fn newlines_always_break() {
        assert_eq!(wrap_text("a\nb", 80, Normal), vec!["a", "b"]);
        assert_eq!(wrap_text("a\nb", 80, Nowrap), vec!["a", "b"]);
    }

    #[test]
    fn nowrap_and_pre_ignore_width() {
        assert_eq!(wrap_text("aaaa bbbb", 3, Nowrap), vec!["aaaa bbbb"]);
        assert_eq!(wrap_text("aaaa bbbb", 3, Pre), vec!["aaaa bbbb"]);
    }

    #[test]
    fn a_word_wider_than_the_box_is_hard_broken() {
        assert_eq!(wrap_text("abcdefgh", 3, Normal), vec!["abc", "def", "gh"]);
    }

    #[test]
    fn zero_width_terminates() {
        assert_eq!(wrap_text("anything at all", 0, Normal), vec![""]);
    }

    #[test]
    fn empty_input_is_one_empty_line() {
        assert_eq!(wrap_text("", 10, Normal), vec![""]);
    }

    #[test]
    fn wide_glyphs_count_two_cells() {
        assert_eq!(display_width("日本語"), 6);
        // Four cells fits exactly two CJK glyphs.
        assert_eq!(wrap_text("日本語", 4, Normal), vec!["日本", "語"]);
    }

    #[test]
    fn grapheme_clusters_are_never_split() {
        let flag = "🇯🇵";
        let lines = wrap_text(flag, 1, Normal);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], flag);
    }

    #[test]
    fn measure_reports_min_and_max_content() {
        let m = TextMeasure {
            content: "hello wonderful world".into(),
            white_space: Normal,
        };
        assert_eq!(m.max_line_width(), 21);
        assert_eq!(m.min_line_width(), 9); // "wonderful"
        assert_eq!(m.size_at(15), (15, 2));
    }

    #[test]
    fn ellipsis_reserves_its_own_cell() {
        assert_eq!(truncate_ellipsis("abcdef", 10), "abcdef");
        assert_eq!(truncate_ellipsis("abcdef", 4), "abc…");
        assert_eq!(truncate_ellipsis("abcdef", 1), "…");
        assert_eq!(truncate_ellipsis("abcdef", 0), "");
        assert_eq!(display_width(&truncate_ellipsis("abcdef", 4)), 4);
    }

    #[test]
    fn horizontal_clip_pads_a_straddling_wide_glyph() {
        // Skipping one cell into "日本" cuts the first glyph in half. The
        // half-glyph becomes a pad cell so following columns stay aligned.
        let (pad, text) = clip_horizontal("日本", 1, 3);
        assert_eq!(pad, 1);
        assert_eq!(text, "本");
        assert_eq!(pad + display_width(&text), 3);
    }

    #[test]
    fn horizontal_clip_basic_window() {
        assert_eq!(clip_horizontal("abcdef", 2, 3), (0, "cde".to_string()));
        assert_eq!(clip_horizontal("abcdef", 0, 100), (0, "abcdef".to_string()));
        assert_eq!(clip_horizontal("abcdef", 10, 3), (0, String::new()));
    }
}

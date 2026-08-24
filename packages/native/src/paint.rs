//! Paint a laid-out retained tree into a ratatui `Buffer`.
//!
//! Ratatuix always defines the complete frame. `Terminal::draw` compares this
//! buffer with the previous one and writes only changed cells, so there is no
//! whole-screen repaint on the wire even though this function is intentionally
//! simple and deterministic.

use std::collections::HashMap;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Borders, Widget},
};

use crate::{
    color::parse_color,
    layout::{FloatBounds, LayoutResult},
    retained_tree::{RetainedElement, RetainedTree},
    style::{BorderStyleValue, StyleDesc, TextAlignValue, WhiteSpaceValue},
    text::{clip_horizontal, display_width, truncate_ellipsis, wrap_text},
};

/// Screen-space bounds after ancestor scroll offsets. Signed origins preserve
/// partially-visible nodes without lossy saturation at zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
}

impl Bounds {
    pub fn contains(self, x: u16, y: u16) -> bool {
        let x = i32::from(x);
        let y = i32::from(y);
        x >= self.x
            && y >= self.y
            && x < self.x + i32::from(self.width)
            && y < self.y + i32::from(self.height)
    }

    fn shifted(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClipRect {
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
}

impl ClipRect {
    pub fn screen(width: u16, height: u16) -> Self {
        Self {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    pub fn contains(self, x: u16, y: u16) -> bool {
        Bounds {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
        .contains(x, y)
    }

    pub fn intersection(self, bounds: Bounds) -> Self {
        let left = self.x.max(bounds.x);
        let top = self.y.max(bounds.y);
        let right = (self.x + i32::from(self.width)).min(bounds.x + i32::from(bounds.width));
        let bottom = (self.y + i32::from(self.height)).min(bounds.y + i32::from(bounds.height));
        if right <= left || bottom <= top {
            return Self {
                x: left,
                y: top,
                width: 0,
                height: 0,
            };
        }
        Self {
            x: left,
            y: top,
            width: (right - left) as u16,
            height: (bottom - top) as u16,
        }
    }

    fn as_ratatui(self) -> Option<Rect> {
        if self.width == 0 || self.height == 0 || self.x < 0 || self.y < 0 {
            return None;
        }
        Some(Rect::new(
            self.x as u16,
            self.y as u16,
            self.width,
            self.height,
        ))
    }
}

#[derive(Default)]
pub struct PaintSnapshot {
    pub bounds: HashMap<u64, Bounds>,
    pub clips: HashMap<u64, ClipRect>,
    /// Laid-out child span before scroll offsets, used to clamp native scroll.
    pub content_size: HashMap<u64, (u16, u16)>,
    pub paint_order: Vec<u64>,
    pub painted_text: Vec<String>,
}

impl PaintSnapshot {
    /// Topmost event target at a cell. Later-painted descendants and siblings
    /// win. `pointerEvents: none` is filtered during traversal.
    pub fn hit_test(&self, tree: &RetainedTree, x: u16, y: u16) -> Option<u64> {
        self.paint_order.iter().rev().copied().find(|id| {
            let Some(element) = tree.get(*id) else {
                return false;
            };
            if element.style().ignores_pointer() {
                return false;
            }
            self.bounds
                .get(id)
                .is_some_and(|bounds| bounds.contains(x, y))
                && self.clips.get(id).is_some_and(|clip| clip.contains(x, y))
        })
    }

    pub fn scroll_limits(&self, id: u64, has_border: bool) -> (u16, u16) {
        let Some(bounds) = self.bounds.get(&id) else {
            return (0, 0);
        };
        let (content_width, content_height) =
            self.content_size.get(&id).copied().unwrap_or_default();
        let edge = if has_border { 2 } else { 0 };
        let viewport_width = bounds.width.saturating_sub(edge);
        let viewport_height = bounds.height.saturating_sub(edge);
        (
            content_width.saturating_sub(viewport_width),
            content_height.saturating_sub(viewport_height),
        )
    }
}

#[derive(Clone, Copy, Default)]
struct Inherited {
    fg: Option<Color>,
    underline_color: Option<Color>,
    modifiers: Modifier,
    text_align: Option<TextAlignValue>,
    white_space: Option<WhiteSpaceValue>,
}

impl Inherited {
    fn descend(self, style: &StyleDesc) -> Self {
        let mut next = self;
        if let Some(color) = style.color.as_deref().and_then(parse_color) {
            next.fg = Some(color);
        }
        if let Some(color) = style.underline_color.as_deref().and_then(parse_color) {
            next.underline_color = Some(color);
        }
        set_modifier(&mut next.modifiers, Modifier::BOLD, style.bold);
        set_modifier(&mut next.modifiers, Modifier::DIM, style.dim);
        set_modifier(&mut next.modifiers, Modifier::ITALIC, style.italic);
        set_modifier(&mut next.modifiers, Modifier::UNDERLINED, style.underline);
        set_modifier(&mut next.modifiers, Modifier::REVERSED, style.reverse);
        set_modifier(
            &mut next.modifiers,
            Modifier::CROSSED_OUT,
            style.strikethrough,
        );
        set_modifier(&mut next.modifiers, Modifier::SLOW_BLINK, style.blink);
        if style.text_align.is_some() {
            next.text_align = style.text_align;
        }
        if style.white_space.is_some() {
            next.white_space = style.white_space;
        }
        next
    }

    fn terminal_style(self, background: Option<Color>) -> Style {
        let mut style = Style::default().add_modifier(self.modifiers);
        if let Some(fg) = self.fg {
            style = style.fg(fg);
        }
        if let Some(bg) = background {
            style = style.bg(bg);
        }
        if let Some(color) = self.underline_color {
            style = style.underline_color(color);
        }
        style
    }
}

fn set_modifier(modifiers: &mut Modifier, flag: Modifier, value: Option<bool>) {
    match value {
        Some(true) => modifiers.insert(flag),
        Some(false) => modifiers.remove(flag),
        None => {}
    }
}

pub fn paint_tree(
    tree: &RetainedTree,
    layout: &LayoutResult,
    buffer: &mut Buffer,
) -> PaintSnapshot {
    let mut snapshot = PaintSnapshot::default();
    let Some(root) = tree.root_id else {
        return snapshot;
    };
    let area = buffer.area;
    paint_node(
        tree,
        layout,
        buffer,
        root,
        0,
        0,
        ClipRect::screen(area.width, area.height),
        Inherited::default(),
        &mut snapshot,
    );
    snapshot
}

#[allow(clippy::too_many_arguments)]
fn paint_node(
    tree: &RetainedTree,
    layout: &LayoutResult,
    buffer: &mut Buffer,
    id: u64,
    ancestor_dx: i32,
    ancestor_dy: i32,
    parent_clip: ClipRect,
    inherited: Inherited,
    snapshot: &mut PaintSnapshot,
) {
    let Some(element) = tree.get(id) else { return };
    let style = element.style();
    if style.is_hidden() {
        return;
    }
    let Some(raw) = layout.bounds.get(&id) else {
        return;
    };
    let bounds = float_to_bounds(*raw).shifted(ancestor_dx, ancestor_dy);
    let visible = parent_clip.intersection(bounds);
    snapshot.bounds.insert(id, bounds);
    snapshot.clips.insert(id, visible);
    snapshot.paint_order.push(id);
    snapshot
        .content_size
        .insert(id, child_span(element, layout));

    let inherited = inherited.descend(&style);
    paint_box(buffer, bounds, visible, &style, inherited);
    if element.is_text() {
        paint_text(
            buffer, element, bounds, visible, &style, inherited, snapshot,
        );
    }

    let child_clip = if style.clips() {
        parent_clip.intersection(inner_bounds(bounds, style.has_border()))
    } else {
        parent_clip
    };
    let child_dx = ancestor_dx - i32::from(element.scroll.x);
    let child_dy = ancestor_dy - i32::from(element.scroll.y);
    for child in &element.children {
        paint_node(
            tree, layout, buffer, *child, child_dx, child_dy, child_clip, inherited, snapshot,
        );
    }
}

fn child_span(element: &RetainedElement, layout: &LayoutResult) -> (u16, u16) {
    let mut left = f32::MAX;
    let mut top = f32::MAX;
    let mut right = f32::MIN;
    let mut bottom = f32::MIN;
    for child in &element.children {
        let Some(bounds) = layout.bounds.get(child) else {
            continue;
        };
        left = left.min(bounds.x);
        top = top.min(bounds.y);
        right = right.max(bounds.x + bounds.width);
        bottom = bottom.max(bounds.y + bounds.height);
    }
    if left == f32::MAX {
        return (0, 0);
    }
    (
        (right - left).max(0.0).ceil().min(u16::MAX as f32) as u16,
        (bottom - top).max(0.0).ceil().min(u16::MAX as f32) as u16,
    )
}

fn float_to_bounds(bounds: FloatBounds) -> Bounds {
    Bounds {
        x: bounds.x.round() as i32,
        y: bounds.y.round() as i32,
        width: bounds.width.max(0.0).round().min(u16::MAX as f32) as u16,
        height: bounds.height.max(0.0).round().min(u16::MAX as f32) as u16,
    }
}

fn inner_bounds(bounds: Bounds, border: bool) -> Bounds {
    if !border {
        return bounds;
    }
    Bounds {
        x: bounds.x + 1,
        y: bounds.y + 1,
        width: bounds.width.saturating_sub(2),
        height: bounds.height.saturating_sub(2),
    }
}

fn paint_box(
    buffer: &mut Buffer,
    bounds: Bounds,
    visible: ClipRect,
    style: &StyleDesc,
    inherited: Inherited,
) {
    let background = style.background_color.as_deref().and_then(parse_color);
    let terminal_style = inherited.terminal_style(background);
    fill_clip(buffer, visible, terminal_style);

    if !style.has_border()
        || bounds.x < 0
        || bounds.y < 0
        || bounds.width == 0
        || bounds.height == 0
    {
        return;
    }
    let rect = Rect::new(
        bounds.x as u16,
        bounds.y as u16,
        bounds.width,
        bounds.height,
    );
    if buffer.area.intersection(rect) != rect {
        // Block assumes all four corners exist. A partially scrolled block is
        // already clipped by the buffer; drawing it manually would leak edges.
        return;
    }
    let border_color = style.border_color.as_deref().and_then(parse_color);
    let mut border_style = inherited.terminal_style(background);
    if let Some(color) = border_color {
        border_style = border_style.fg(color);
    }
    let mut block = Block::new()
        .borders(Borders::ALL)
        .border_type(border_type(style.border()))
        .border_style(border_style);
    if let Some(title) = &style.title {
        block = block.title(title.clone());
    }
    block.render(rect, buffer);
}

fn fill_clip(buffer: &mut Buffer, clip: ClipRect, style: Style) {
    let Some(rect) = clip.as_ratatui() else {
        return;
    };
    buffer.set_style(rect, style);
    // `set_style` preserves a symbol left from a previous widget in this frame.
    // Explicitly fill so a background box occludes content painted beneath it.
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            if let Some(cell) = buffer.cell_mut((x, y)) {
                cell.set_symbol(" ").set_style(style);
            }
        }
    }
}

fn border_type(style: BorderStyleValue) -> BorderType {
    match style {
        BorderStyleValue::None | BorderStyleValue::Plain => BorderType::Plain,
        BorderStyleValue::Rounded => BorderType::Rounded,
        BorderStyleValue::Double => BorderType::Double,
        BorderStyleValue::Thick => BorderType::Thick,
        BorderStyleValue::QuadrantInside => BorderType::QuadrantInside,
        BorderStyleValue::QuadrantOutside => BorderType::QuadrantOutside,
    }
}

fn paint_text(
    buffer: &mut Buffer,
    element: &RetainedElement,
    bounds: Bounds,
    visible: ClipRect,
    style: &StyleDesc,
    inherited: Inherited,
    snapshot: &mut PaintSnapshot,
) {
    let Some(content) = &element.content else {
        return;
    };
    let content_bounds = inner_bounds(bounds, style.has_border());
    let content_clip = visible.intersection(content_bounds);
    if content_clip.width == 0 || content_clip.height == 0 {
        return;
    }

    let white_space = inherited.white_space.unwrap_or(WhiteSpaceValue::Normal);
    let width = usize::from(content_bounds.width);
    let mut lines = wrap_text(content, width, white_space);
    if let Some(clamp) = style.line_clamp {
        let clamp = clamp as usize;
        if lines.len() > clamp {
            lines.truncate(clamp);
            if let Some(last) = lines.last_mut() {
                *last = truncate_ellipsis(last, width);
            }
        }
    }

    let terminal_style =
        inherited.terminal_style(style.background_color.as_deref().and_then(parse_color));
    let align = inherited.text_align.unwrap_or(TextAlignValue::Left);
    for (line_index, line) in lines.into_iter().enumerate() {
        let y = content_bounds.y + line_index as i32;
        if y < content_clip.y || y >= content_clip.y + i32::from(content_clip.height) {
            continue;
        }
        let line_width = display_width(&line).min(width);
        let aligned_x = match align {
            TextAlignValue::Left => content_bounds.x,
            TextAlignValue::Center => {
                content_bounds.x + ((width.saturating_sub(line_width)) / 2) as i32
            }
            TextAlignValue::Right => content_bounds.x + width.saturating_sub(line_width) as i32,
        };
        let draw_left = aligned_x.max(content_clip.x);
        let skip = (draw_left - aligned_x).max(0) as usize;
        let available =
            (content_clip.x + i32::from(content_clip.width) - draw_left).max(0) as usize;
        let (lead_pad, visible_text) = clip_horizontal(&line, skip, available);
        let x = draw_left.max(0) as u16;
        if y >= 0 {
            for pad in 0..lead_pad.min(available) {
                if let Some(cell) = buffer.cell_mut((x.saturating_add(pad as u16), y as u16)) {
                    cell.set_symbol(" ").set_style(terminal_style);
                }
            }
            buffer.set_stringn(
                x.saturating_add(lead_pad as u16),
                y as u16,
                &visible_text,
                available.saturating_sub(lead_pad),
                terminal_style,
            );
            if !visible_text.is_empty() {
                snapshot.painted_text.push(visible_text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::compute_layout;

    fn render(tree: &RetainedTree, width: u16, height: u16) -> (Buffer, PaintSnapshot) {
        let layout = compute_layout(tree, width, height).unwrap();
        let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
        let snapshot = paint_tree(tree, &layout, &mut buffer);
        (buffer, snapshot)
    }

    fn lines(buffer: &Buffer) -> Vec<String> {
        let area = buffer.area;
        (area.top()..area.bottom())
            .map(|y| {
                (area.left()..area.right())
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect()
    }

    #[test]
    fn static_tree_renders_text_and_border() {
        let mut tree = RetainedTree::new();
        tree.create_element(1, "div".into());
        tree.set_style(
            1,
            serde_json::from_str(r##"{"borderStyle":"rounded","borderColor":"cyan","title":"ratatuix","flexDirection":"column"}"##).unwrap(),
        );
        tree.create_element(2, "text".into());
        tree.set_text(2, "Hello from React".into());
        tree.set_style(2, serde_json::from_str(r#"{"bold":true}"#).unwrap());
        tree.append_child(1, 2);
        tree.set_root(1);

        let (buffer, snapshot) = render(&tree, 24, 5);
        assert_eq!(
            lines(&buffer),
            vec![
                "╭ratatuix──────────────╮",
                "│Hello from React      │",
                "│                      │",
                "│                      │",
                "╰──────────────────────╯",
            ]
        );
        assert_eq!(snapshot.painted_text, vec!["Hello from React"]);
        assert_eq!(snapshot.hit_test(&tree, 1, 1), Some(2));
    }

    #[test]
    fn later_sibling_wins_hit_testing() {
        let mut tree = RetainedTree::new();
        tree.create_element(1, "div".into());
        tree.set_style(
            1,
            serde_json::from_str(r#"{"position":"relative"}"#).unwrap(),
        );
        for id in [2, 3] {
            tree.create_element(id, "div".into());
            tree.set_style(
                id,
                serde_json::from_str(r#"{"position":"absolute","width":4,"height":2}"#).unwrap(),
            );
            tree.append_child(1, id);
        }
        tree.set_root(1);
        let (_, snapshot) = render(&tree, 10, 5);
        assert_eq!(snapshot.hit_test(&tree, 1, 1), Some(3));
    }

    #[test]
    fn pointer_events_none_passes_through() {
        let mut tree = RetainedTree::new();
        tree.create_element(1, "div".into());
        for id in [2, 3] {
            tree.create_element(id, "div".into());
            tree.set_style(
                id,
                serde_json::from_str(r#"{"position":"absolute","width":4,"height":2}"#).unwrap(),
            );
            tree.append_child(1, id);
        }
        tree.set_style(
            3,
            serde_json::from_str(
                r#"{"position":"absolute","width":4,"height":2,"pointerEvents":"none"}"#,
            )
            .unwrap(),
        );
        tree.set_root(1);
        let (_, snapshot) = render(&tree, 10, 5);
        assert_eq!(snapshot.hit_test(&tree, 1, 1), Some(2));
    }
}

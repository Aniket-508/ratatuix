//! CSS-like layout in terminal-cell units, powered by Taffy.
//!
//! GPUI uses Taffy internally. Using it directly keeps ratatuix's React style
//! contract familiar and preserves the reference architecture: flexbox remains
//! flexbox; only the unit changes from pixels to terminal cells.

use std::collections::HashMap;

use taffy::prelude::*;

use crate::{
    retained_tree::RetainedTree,
    style::{DimensionValue, StyleDesc, WhiteSpaceValue},
    text::TextMeasure,
};

#[derive(Debug)]
pub enum LayoutError {
    MissingRoot,
    MissingElement(u64),
    Taffy(taffy::TaffyError),
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingRoot => write!(f, "retained tree has no root"),
            Self::MissingElement(id) => write!(f, "retained tree is missing element {id}"),
            Self::Taffy(error) => write!(f, "layout failed: {error}"),
        }
    }
}

impl std::error::Error for LayoutError {}

impl From<taffy::TaffyError> for LayoutError {
    fn from(value: taffy::TaffyError) -> Self {
        Self::Taffy(value)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FloatBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

struct NodeContext {
    text: TextMeasure,
}

pub struct LayoutResult {
    pub bounds: HashMap<u64, FloatBounds>,
    /// Pre-order traversal. Painting in this order gives later siblings the
    /// same "drawn later wins" behavior as a DOM or GPUI scene.
    pub paint_order: Vec<u64>,
}

/// Compute a complete layout for one terminal frame.
pub fn compute_layout(
    tree: &RetainedTree,
    width: u16,
    height: u16,
) -> Result<LayoutResult, LayoutError> {
    let root_id = tree.root_id.ok_or(LayoutError::MissingRoot)?;
    let mut taffy: TaffyTree<NodeContext> = TaffyTree::new();
    let mut node_ids = HashMap::<u64, NodeId>::new();
    let root_node = build_node(
        tree,
        root_id,
        &mut taffy,
        &mut node_ids,
        true,
        width,
        height,
    )?;

    taffy.compute_layout_with_measure(
        root_node,
        Size {
            width: AvailableSpace::Definite(width as f32),
            height: AvailableSpace::Definite(height as f32),
        },
        |known, available, _node_id, context, _style| {
            let Some(context) = context else {
                return Size::ZERO;
            };
            measure_text(&context.text, known, available)
        },
    )?;

    let mut result = LayoutResult {
        bounds: HashMap::with_capacity(node_ids.len()),
        paint_order: Vec::with_capacity(node_ids.len()),
    };
    collect_layout(tree, &taffy, &node_ids, root_id, 0.0, 0.0, &mut result)?;
    Ok(result)
}

fn build_node(
    tree: &RetainedTree,
    id: u64,
    taffy: &mut TaffyTree<NodeContext>,
    node_ids: &mut HashMap<u64, NodeId>,
    root: bool,
    terminal_width: u16,
    terminal_height: u16,
) -> Result<NodeId, LayoutError> {
    let element = tree.get(id).ok_or(LayoutError::MissingElement(id))?;
    let style = element.style();
    let mut taffy_style = to_taffy_style(&style);

    if root {
        // A React root always owns the terminal viewport. Explicit root sizes
        // are useful inside tests but must never leave stale cells outside it.
        taffy_style.size = Size {
            width: Dimension::length(terminal_width as f32),
            height: Dimension::length(terminal_height as f32),
        };
    }

    let mut children = Vec::with_capacity(element.children.len());
    for child in &element.children {
        children.push(build_node(
            tree,
            *child,
            taffy,
            node_ids,
            false,
            terminal_width,
            terminal_height,
        )?);
    }

    let node = if element.is_text() && element.content.is_some() && children.is_empty() {
        let context = NodeContext {
            text: TextMeasure {
                content: element.content.clone().unwrap_or_default(),
                white_space: style.white_space.unwrap_or(WhiteSpaceValue::Normal),
            },
        };
        taffy.new_leaf_with_context(taffy_style, context)?
    } else {
        taffy.new_with_children(taffy_style, &children)?
    };
    node_ids.insert(id, node);
    Ok(node)
}

fn collect_layout(
    tree: &RetainedTree,
    taffy: &TaffyTree<NodeContext>,
    node_ids: &HashMap<u64, NodeId>,
    id: u64,
    parent_x: f32,
    parent_y: f32,
    out: &mut LayoutResult,
) -> Result<(), LayoutError> {
    let node = *node_ids.get(&id).ok_or(LayoutError::MissingElement(id))?;
    let layout = taffy.layout(node)?;
    let x = parent_x + layout.location.x;
    let y = parent_y + layout.location.y;
    out.bounds.insert(
        id,
        FloatBounds {
            x,
            y,
            width: layout.size.width,
            height: layout.size.height,
        },
    );
    out.paint_order.push(id);

    let element = tree.get(id).ok_or(LayoutError::MissingElement(id))?;
    for child in &element.children {
        collect_layout(tree, taffy, node_ids, *child, x, y, out)?;
    }
    Ok(())
}

fn measure_text(
    text: &TextMeasure,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Size<f32> {
    let width = known.width.unwrap_or_else(|| match available.width {
        AvailableSpace::MinContent => text.min_line_width() as f32,
        AvailableSpace::MaxContent => text.max_line_width() as f32,
        AvailableSpace::Definite(width) => {
            let max = text.max_line_width() as f32;
            if text.white_space == WhiteSpaceValue::Normal {
                width.min(max).max(1.0)
            } else {
                max
            }
        }
    });
    let measured = text.size_at(width.max(0.0).floor() as usize);
    Size {
        width: known.width.unwrap_or(measured.0 as f32),
        height: known.height.unwrap_or(measured.1 as f32),
    }
}

fn to_taffy_style(style: &StyleDesc) -> Style {
    let border = if style.has_border() { 1.0 } else { 0.0 };
    Style {
        display: match style.display.as_deref() {
            Some("none") => Display::None,
            Some("block") => Display::Block,
            Some("grid") => Display::Grid,
            _ => Display::Flex,
        },
        position: match style.position.as_deref() {
            Some("absolute") => Position::Absolute,
            _ => Position::Relative,
        },
        inset: taffy_rect_auto(style.top, style.right, style.bottom, style.left),
        size: Size {
            width: dimension(style.width),
            height: dimension(style.height),
        },
        min_size: Size {
            width: dimension(style.min_width),
            height: dimension(style.min_height),
        },
        max_size: Size {
            width: dimension(style.max_width),
            height: dimension(style.max_height),
        },
        margin: spacing_auto(
            style.margin,
            style.margin_top,
            style.margin_right,
            style.margin_bottom,
            style.margin_left,
        ),
        padding: spacing(
            style.padding,
            style.padding_top,
            style.padding_right,
            style.padding_bottom,
            style.padding_left,
        ),
        border: Rect::length(border),
        align_items: align_items(style.align_items.as_deref()),
        align_self: align_self(style.align_self.as_deref()),
        align_content: align_content(style.align_content.as_deref()),
        justify_content: justify_content(style.justify_content.as_deref()),
        gap: Size {
            width: LengthPercentage::length(style.column_gap.or(style.gap).unwrap_or(0.0).max(0.0)),
            height: LengthPercentage::length(style.row_gap.or(style.gap).unwrap_or(0.0).max(0.0)),
        },
        flex_direction: match style.flex_direction.as_deref() {
            Some("column") => FlexDirection::Column,
            Some("rowReverse") => FlexDirection::RowReverse,
            Some("columnReverse") => FlexDirection::ColumnReverse,
            _ => FlexDirection::Row,
        },
        flex_wrap: match style.flex_wrap.as_deref() {
            Some("wrap") => FlexWrap::Wrap,
            Some("wrapReverse") => FlexWrap::WrapReverse,
            _ => FlexWrap::NoWrap,
        },
        flex_basis: dimension(style.flex_basis),
        flex_grow: style.flex_grow.unwrap_or(0.0),
        flex_shrink: style.flex_shrink.unwrap_or(1.0),
        ..Default::default()
    }
}

fn dimension(value: Option<DimensionValue>) -> Dimension {
    match value.unwrap_or(DimensionValue::Auto) {
        DimensionValue::Cells(value) => Dimension::length(value.max(0.0)),
        DimensionValue::Percent(value) => Dimension::percent(value),
        DimensionValue::Auto => Dimension::auto(),
    }
}

fn inset(value: Option<DimensionValue>) -> LengthPercentageAuto {
    match value.unwrap_or(DimensionValue::Auto) {
        DimensionValue::Cells(value) => LengthPercentageAuto::length(value),
        DimensionValue::Percent(value) => LengthPercentageAuto::percent(value),
        DimensionValue::Auto => LengthPercentageAuto::auto(),
    }
}

fn taffy_rect_auto(
    top: Option<DimensionValue>,
    right: Option<DimensionValue>,
    bottom: Option<DimensionValue>,
    left: Option<DimensionValue>,
) -> Rect<LengthPercentageAuto> {
    Rect {
        left: inset(left),
        right: inset(right),
        top: inset(top),
        bottom: inset(bottom),
    }
}

fn spacing(
    all: Option<f32>,
    top: Option<f32>,
    right: Option<f32>,
    bottom: Option<f32>,
    left: Option<f32>,
) -> Rect<LengthPercentage> {
    let all = all.unwrap_or(0.0);
    Rect {
        left: LengthPercentage::length(left.unwrap_or(all).max(0.0)),
        right: LengthPercentage::length(right.unwrap_or(all).max(0.0)),
        top: LengthPercentage::length(top.unwrap_or(all).max(0.0)),
        bottom: LengthPercentage::length(bottom.unwrap_or(all).max(0.0)),
    }
}

fn spacing_auto(
    all: Option<f32>,
    top: Option<f32>,
    right: Option<f32>,
    bottom: Option<f32>,
    left: Option<f32>,
) -> Rect<LengthPercentageAuto> {
    let all = all.unwrap_or(0.0);
    Rect {
        left: LengthPercentageAuto::length(left.unwrap_or(all)),
        right: LengthPercentageAuto::length(right.unwrap_or(all)),
        top: LengthPercentageAuto::length(top.unwrap_or(all)),
        bottom: LengthPercentageAuto::length(bottom.unwrap_or(all)),
    }
}

fn align_items(value: Option<&str>) -> Option<AlignItems> {
    Some(match value {
        Some("start") => AlignItems::START,
        Some("end") => AlignItems::END,
        Some("flexStart") => AlignItems::FLEX_START,
        Some("flexEnd") => AlignItems::FLEX_END,
        Some("center") => AlignItems::CENTER,
        Some("baseline") => AlignItems::BASELINE,
        Some("stretch") => AlignItems::STRETCH,
        _ => return None,
    })
}

fn align_self(value: Option<&str>) -> Option<AlignSelf> {
    Some(match value {
        Some("start") => AlignSelf::START,
        Some("end") => AlignSelf::END,
        Some("flexStart") => AlignSelf::FLEX_START,
        Some("flexEnd") => AlignSelf::FLEX_END,
        Some("center") => AlignSelf::CENTER,
        Some("baseline") => AlignSelf::BASELINE,
        Some("stretch") => AlignSelf::STRETCH,
        _ => return None,
    })
}

fn align_content(value: Option<&str>) -> Option<AlignContent> {
    Some(match value {
        Some("start") => AlignContent::START,
        Some("end") => AlignContent::END,
        Some("flexStart") => AlignContent::FLEX_START,
        Some("flexEnd") => AlignContent::FLEX_END,
        Some("center") => AlignContent::CENTER,
        Some("stretch") => AlignContent::STRETCH,
        Some("spaceBetween") => AlignContent::SPACE_BETWEEN,
        Some("spaceAround") => AlignContent::SPACE_AROUND,
        Some("spaceEvenly") => AlignContent::SPACE_EVENLY,
        _ => return None,
    })
}

fn justify_content(value: Option<&str>) -> Option<JustifyContent> {
    Some(match value {
        Some("start") => JustifyContent::START,
        Some("end") => JustifyContent::END,
        Some("flexStart") => JustifyContent::FLEX_START,
        Some("flexEnd") => JustifyContent::FLEX_END,
        Some("center") => JustifyContent::CENTER,
        Some("stretch") => JustifyContent::STRETCH,
        Some("spaceBetween") => JustifyContent::SPACE_BETWEEN,
        Some("spaceAround") => JustifyContent::SPACE_AROUND,
        Some("spaceEvenly") => JustifyContent::SPACE_EVENLY,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree_with_style(style: &str) -> RetainedTree {
        let mut tree = RetainedTree::new();
        tree.create_element(1, "div".into());
        tree.set_style(1, serde_json::from_str(style).unwrap());
        tree.set_root(1);
        tree
    }

    #[test]
    fn root_always_owns_the_terminal() {
        let tree = tree_with_style(r#"{"width":2,"height":1}"#);
        let layout = compute_layout(&tree, 80, 24).unwrap();
        assert_eq!(layout.bounds[&1].width, 80.0);
        assert_eq!(layout.bounds[&1].height, 24.0);
    }

    #[test]
    fn column_flex_and_gap_use_cell_units() {
        let mut tree = tree_with_style(r#"{"flexDirection":"column","gap":1}"#);
        for id in [2, 3] {
            tree.create_element(id, "div".into());
            tree.set_style(
                id,
                serde_json::from_str(r#"{"height":2,"width":"100%"}"#).unwrap(),
            );
            tree.append_child(1, id);
        }
        let layout = compute_layout(&tree, 20, 10).unwrap();
        assert_eq!(layout.bounds[&2].y, 0.0);
        assert_eq!(layout.bounds[&2].height, 2.0);
        assert_eq!(layout.bounds[&3].y, 3.0);
        assert_eq!(layout.bounds[&3].width, 20.0);
    }

    #[test]
    fn text_measure_wraps_to_available_width() {
        let mut tree = tree_with_style(r#"{"flexDirection":"column"}"#);
        tree.create_element(2, "text".into());
        tree.set_text(2, "one two three four".into());
        tree.append_child(1, 2);
        let layout = compute_layout(&tree, 8, 10).unwrap();
        assert_eq!(layout.bounds[&2].width, 8.0);
        assert!(layout.bounds[&2].height >= 2.0);
    }

    #[test]
    fn border_reserves_one_cell_on_each_edge() {
        let mut tree = tree_with_style(r#"{"borderStyle":"rounded","flexDirection":"column"}"#);
        tree.create_element(2, "div".into());
        tree.set_style(
            2,
            serde_json::from_str(r#"{"width":"100%","height":"100%"}"#).unwrap(),
        );
        tree.append_child(1, 2);
        let layout = compute_layout(&tree, 10, 5).unwrap();
        assert_eq!(layout.bounds[&2].x, 1.0);
        assert_eq!(layout.bounds[&2].y, 1.0);
        assert_eq!(layout.bounds[&2].width, 8.0);
        assert_eq!(layout.bounds[&2].height, 3.0);
    }
}

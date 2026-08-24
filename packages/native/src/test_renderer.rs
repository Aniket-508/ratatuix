//! Headless renderer backed by ratatui's `TestBackend`.
//!
//! It implements the same mutation surface as `RatatuixRenderer`, then adds
//! deterministic inspection and event simulation. No PTY, sleeps, ANSI parser,
//! or screenshot comparison: tests assert the actual terminal cells.

use parking_lot::Mutex;
use ratatui::{backend::TestBackend, layout::Rect, widgets::Widget, Terminal};

use napi::{Error, Result};

use crate::{
    batch::apply_batch_to_tree,
    events::{EventModifiers, EventPayload},
    layout::{compute_layout, LayoutResult},
    paint::{paint_tree, Bounds, PaintSnapshot},
    retained_tree::{RetainedTree, ScrollOffset},
    style::StyleDesc,
};

struct TestState {
    terminal: Terminal<TestBackend>,
    snapshot: PaintSnapshot,
    last_revision: u64,
    draw_count: u64,
    focused: Option<u64>,
}

#[napi]
pub struct TestRatatuixRenderer {
    tree: Mutex<RetainedTree>,
    state: Mutex<TestState>,
    events: Mutex<Vec<EventPayload>>,
}

#[napi]
impl TestRatatuixRenderer {
    #[napi(constructor)]
    pub fn new(width: Option<u32>, height: Option<u32>) -> Result<Self> {
        let width = checked_size(width.unwrap_or(80), "width")?;
        let height = checked_size(height.unwrap_or(24), "height")?;
        let terminal = Terminal::new(TestBackend::new(width, height)).map_err(|error| {
            Error::from_reason(format!("failed to create TestBackend: {error}"))
        })?;
        Ok(Self {
            tree: Mutex::new(RetainedTree::new()),
            state: Mutex::new(TestState {
                terminal,
                snapshot: PaintSnapshot::default(),
                last_revision: 0,
                draw_count: 0,
                focused: None,
            }),
            events: Mutex::new(Vec::new()),
        })
    }

    // ── Same mutation protocol as production ────────────────────────

    #[napi]
    pub fn create_element(&self, id: f64, element_type: String) -> Result<()> {
        self.tree.lock().create_element(to_id(id)?, element_type);
        Ok(())
    }

    #[napi]
    pub fn destroy_element(&self, id: f64) -> Result<Vec<f64>> {
        Ok(self
            .tree
            .lock()
            .destroy_element(to_id(id)?)
            .into_iter()
            .map(|value| value as f64)
            .collect())
    }

    #[napi]
    pub fn append_child(&self, parent_id: f64, child_id: f64) -> Result<()> {
        self.tree
            .lock()
            .append_child(to_id(parent_id)?, to_id(child_id)?);
        Ok(())
    }

    #[napi]
    pub fn remove_child(&self, parent_id: f64, child_id: f64) -> Result<()> {
        self.tree
            .lock()
            .remove_child(to_id(parent_id)?, to_id(child_id)?);
        Ok(())
    }

    #[napi]
    pub fn insert_before(&self, parent_id: f64, child_id: f64, before_id: f64) -> Result<()> {
        self.tree
            .lock()
            .insert_before(to_id(parent_id)?, to_id(child_id)?, to_id(before_id)?);
        Ok(())
    }

    #[napi]
    pub fn set_style(&self, id: f64, style_json: String) -> Result<()> {
        let style: StyleDesc = serde_json::from_str(&style_json)
            .map_err(|error| Error::from_reason(format!("invalid style: {error}")))?;
        self.tree.lock().set_style(to_id(id)?, style);
        Ok(())
    }

    #[napi]
    pub fn set_text(&self, id: f64, content: String) -> Result<()> {
        self.tree.lock().set_text(to_id(id)?, content);
        Ok(())
    }

    #[napi]
    pub fn set_event_listener(&self, id: f64, event_type: String, has_handler: bool) -> Result<()> {
        self.tree
            .lock()
            .set_event_listener(to_id(id)?, event_type, has_handler);
        Ok(())
    }

    #[napi]
    pub fn set_root(&self, id: f64) -> Result<()> {
        self.tree.lock().set_root(to_id(id)?);
        Ok(())
    }

    #[napi]
    pub fn set_custom_prop(&self, id: f64, key: String, value_json: String) -> Result<()> {
        let value: serde_json::Value = serde_json::from_str(&value_json)
            .map_err(|error| Error::from_reason(format!("invalid custom prop {key}: {error}")))?;
        self.tree.lock().set_custom_prop(to_id(id)?, key, value);
        Ok(())
    }

    #[napi]
    pub fn commit_mutations(&self) {}

    #[napi]
    pub fn apply_batch(&self, json: String) -> Result<Vec<f64>> {
        apply_batch_to_tree(&mut self.tree.lock(), &json)
    }

    // ── Draw / inspect ───────────────────────────────────────────────

    /// Draw only when the retained revision changed. Returns whether a draw
    /// happened, making the no-idle-redraw contract directly testable.
    #[napi]
    pub fn flush(&self) -> Result<bool> {
        self.flush_internal(false)
    }

    fn flush_internal(&self, force: bool) -> Result<bool> {
        let tree = self.tree.lock();
        let revision = tree.revision();
        let mut state = self.state.lock();
        if !force && state.last_revision == revision {
            return Ok(false);
        }
        let area = state
            .terminal
            .size()
            .map_err(|error| Error::from_reason(error.to_string()))?;
        let layout = match tree.root_id {
            Some(_) => Some(
                compute_layout(&tree, area.width, area.height)
                    .map_err(|error| Error::from_reason(error.to_string()))?,
            ),
            None => None,
        };
        let mut snapshot = None;
        state
            .terminal
            .draw(|frame| {
                if let Some(layout) = &layout {
                    frame.render_widget(
                        TestTreeWidget {
                            tree: &tree,
                            layout,
                            snapshot: &mut snapshot,
                        },
                        frame.area(),
                    );
                }
            })
            .map_err(|error| Error::from_reason(error.to_string()))?;
        let auto_focus = tree.auto_focus_target();
        state.snapshot = snapshot.unwrap_or_default();
        state.last_revision = revision;
        state.draw_count += 1;
        let should_auto_focus = state.focused.is_none();
        drop(state);
        drop(tree);
        if should_auto_focus {
            if let Some(target) = auto_focus {
                self.focus_internal(Some(target));
            }
        }
        Ok(true)
    }

    #[napi]
    pub fn resize(&self, width: u32, height: u32) -> Result<()> {
        let width = checked_size(width, "width")?;
        let height = checked_size(height, "height")?;
        self.state
            .lock()
            .terminal
            .backend_mut()
            .resize(width, height);
        self.flush_internal(true)?;
        Ok(())
    }

    #[napi]
    pub fn get_draw_count(&self) -> f64 {
        self.state.lock().draw_count as f64
    }

    #[napi]
    pub fn get_window_size(&self) -> Result<crate::renderer::TerminalSize> {
        let area = self
            .state
            .lock()
            .terminal
            .size()
            .map_err(|error| Error::from_reason(error.to_string()))?;
        Ok(crate::renderer::TerminalSize {
            width: u32::from(area.width),
            height: u32::from(area.height),
        })
    }

    #[napi]
    pub fn get_screen_lines(&self) -> Vec<String> {
        screen_lines(self.state.lock().terminal.backend().buffer())
    }

    #[napi]
    pub fn get_screen_text(&self) -> String {
        self.get_screen_lines().join("\n")
    }

    #[napi]
    pub fn get_all_text(&self) -> Vec<String> {
        self.tree.lock().all_text()
    }

    #[napi]
    pub fn get_painted_text(&self) -> Vec<String> {
        self.state.lock().snapshot.painted_text.clone()
    }

    #[napi]
    pub fn get_tree_json(&self) -> Result<String> {
        let tree = self.tree.lock();
        let state = self.state.lock();
        serde_json::to_string_pretty(&tree.to_json(&state.snapshot.bounds))
            .map_err(|error| Error::from_reason(error.to_string()))
    }

    #[napi]
    pub fn get_element_bounds(&self, element_id: f64) -> Result<Option<Vec<f64>>> {
        let id = to_id(element_id)?;
        Ok(self.state.lock().snapshot.bounds.get(&id).map(bounds_array))
    }

    #[napi]
    pub fn get_root_id(&self) -> Option<f64> {
        self.tree.lock().root_id.map(|id| id as f64)
    }

    #[napi]
    pub fn get_scroll_offset(&self, element_id: f64) -> Result<Option<Vec<f64>>> {
        let id = to_id(element_id)?;
        Ok(self
            .tree
            .lock()
            .get(id)
            .map(|element| vec![f64::from(element.scroll.x), f64::from(element.scroll.y)]))
    }

    #[napi]
    pub fn scroll_to(&self, element_id: f64, x: f64, y: f64) -> Result<()> {
        let id = to_id(element_id)?;
        self.flush()?;
        let mut tree = self.tree.lock();
        let has_border = tree
            .get(id)
            .map(|element| element.style().has_border())
            .unwrap_or(false);
        let state = self.state.lock();
        let (max_x, max_y) = if state.snapshot.bounds.contains_key(&id) {
            state.snapshot.scroll_limits(id, has_border)
        } else {
            (u16::MAX, u16::MAX)
        };
        drop(state);
        tree.set_scroll(
            id,
            ScrollOffset {
                x: (x.max(0.0).min(f64::from(u16::MAX)) as u16).min(max_x),
                y: (y.max(0.0).min(f64::from(u16::MAX)) as u16).min(max_y),
            },
        );
        Ok(())
    }

    // ── Deterministic native event simulation ───────────────────────

    #[napi]
    pub fn simulate_click(&self, x: u32, y: u32) -> Result<()> {
        let x = checked_coordinate(x, "x")?;
        let y = checked_coordinate(y, "y")?;
        self.flush()?;
        let tree = self.tree.lock();
        let Some(hit) = self.state.lock().snapshot.hit_test(&tree, x, y) else {
            return Ok(());
        };
        let focusable = focusable_ancestor(&tree, hit);
        let targets = listener_targets(&tree, hit, "click");
        drop(tree);
        if let Some(focusable) = focusable {
            self.focus_internal(Some(focusable));
        }
        for target in targets {
            self.events.lock().push(EventPayload {
                element_id: target as f64,
                event_type: "click".into(),
                x: Some(u32::from(x)),
                y: Some(u32::from(y)),
                button: Some(0),
                click_count: Some(1),
                is_right_click: Some(false),
                modifiers: Some(EventModifiers::default()),
                ..Default::default()
            });
        }
        Ok(())
    }

    #[napi]
    pub fn simulate_key(&self, key: String) {
        let tree = self.tree.lock();
        let start = self.state.lock().focused.or(tree.root_id);
        let targets = start
            .map(|id| listener_targets(&tree, id, "keyDown"))
            .unwrap_or_default();
        let key_char = (key.chars().count() == 1).then_some(key.clone());
        drop(tree);
        for target in targets {
            self.events.lock().push(EventPayload {
                element_id: target as f64,
                event_type: "keyDown".into(),
                key: Some(key.clone()),
                key_char: key_char.clone(),
                is_held: Some(false),
                modifiers: Some(EventModifiers::default()),
                ..Default::default()
            });
        }
    }

    #[napi]
    pub fn focus_element(&self, element_id: f64) -> Result<()> {
        self.focus_internal(Some(to_id(element_id)?));
        Ok(())
    }

    #[napi]
    pub fn get_focused_element(&self) -> Option<f64> {
        self.state.lock().focused.map(|id| id as f64)
    }

    fn focus_internal(&self, next: Option<u64>) {
        let previous = {
            let mut state = self.state.lock();
            if state.focused == next {
                return;
            }
            std::mem::replace(&mut state.focused, next)
        };
        let tree = self.tree.lock();
        let mut events = self.events.lock();
        if previous.is_some_and(|id| {
            tree.get(id)
                .is_some_and(|element| element.has_event("blur"))
        }) {
            events.push(EventPayload {
                element_id: previous.unwrap() as f64,
                event_type: "blur".into(),
                ..Default::default()
            });
        }
        if next.is_some_and(|id| {
            tree.get(id)
                .is_some_and(|element| element.has_event("focus"))
        }) {
            events.push(EventPayload {
                element_id: next.unwrap() as f64,
                event_type: "focus".into(),
                ..Default::default()
            });
        }
    }

    #[napi]
    pub fn drain_events(&self) -> Vec<EventPayload> {
        std::mem::take(&mut *self.events.lock())
    }
}

struct TestTreeWidget<'a> {
    tree: &'a RetainedTree,
    layout: &'a LayoutResult,
    snapshot: &'a mut Option<PaintSnapshot>,
}

impl Widget for TestTreeWidget<'_> {
    fn render(self, _area: Rect, buffer: &mut ratatui::buffer::Buffer) {
        *self.snapshot = Some(paint_tree(self.tree, self.layout, buffer));
    }
}

fn screen_lines(buffer: &ratatui::buffer::Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect()
}

fn listener_targets(tree: &RetainedTree, start: u64, event_type: &str) -> Vec<u64> {
    let mut targets = Vec::new();
    let mut current = Some(start);
    while let Some(id) = current {
        let Some(element) = tree.get(id) else { break };
        if element.has_event(event_type) {
            targets.push(id);
        }
        current = element.parent;
    }
    targets
}

fn focusable_ancestor(tree: &RetainedTree, start: u64) -> Option<u64> {
    let mut current = Some(start);
    while let Some(id) = current {
        let element = tree.get(id)?;
        if element.focusable() {
            return Some(id);
        }
        current = element.parent;
    }
    None
}

fn checked_size(value: u32, name: &str) -> Result<u16> {
    let converted = u16::try_from(value)
        .map_err(|_| Error::from_reason(format!("{name} must fit in 16 bits")))?;
    if converted == 0 {
        return Err(Error::from_reason(format!(
            "{name} must be greater than zero"
        )));
    }
    Ok(converted)
}

fn checked_coordinate(value: u32, name: &str) -> Result<u16> {
    u16::try_from(value).map_err(|_| Error::from_reason(format!("{name} must fit in 16 bits")))
}

fn to_id(value: f64) -> Result<u64> {
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 || value > (1_u64 << 53) as f64 {
        return Err(Error::from_reason(format!("invalid element id {value}")));
    }
    Ok(value as u64)
}

fn bounds_array(bounds: &Bounds) -> Vec<f64> {
    vec![
        f64::from(bounds.x),
        f64::from(bounds.y),
        f64::from(bounds.width),
        f64::from(bounds.height),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn static_batch() -> String {
        r##"[
            ["createElement",1,"div"],
            ["setStyle",1,{"borderStyle":"rounded","title":"ratatuix","flexDirection":"column"}],
            ["createElement",2,"text"],
            ["setText",2,"Hello from React"],
            ["appendChild",1,2],
            ["setRoot",1]
        ]"##
        .into()
    }

    #[test]
    fn renders_real_terminal_cells() {
        let renderer = TestRatatuixRenderer::new(Some(24), Some(5)).unwrap();
        renderer.apply_batch(static_batch()).unwrap();
        assert!(renderer.flush().unwrap());
        assert_eq!(
            renderer.get_screen_lines(),
            vec![
                "╭ratatuix──────────────╮",
                "│Hello from React      │",
                "│                      │",
                "│                      │",
                "╰──────────────────────╯",
            ]
        );
    }

    #[test]
    fn an_identical_commit_does_not_draw() {
        let renderer = TestRatatuixRenderer::new(Some(24), Some(5)).unwrap();
        renderer.apply_batch(static_batch()).unwrap();
        assert!(renderer.flush().unwrap());
        let count = renderer.get_draw_count();
        assert!(!renderer.flush().unwrap());
        assert_eq!(renderer.get_draw_count(), count);
        // gpuix's host config resends the complete style on every update. The
        // retained-tree equality check keeps that from causing terminal output.
        renderer
            .set_style(
                1.0,
                r#"{"borderStyle":"rounded","title":"ratatuix","flexDirection":"column"}"#.into(),
            )
            .unwrap();
        assert!(!renderer.flush().unwrap());
        assert_eq!(renderer.get_draw_count(), count);
    }

    #[test]
    fn click_uses_layout_hit_testing_and_native_event_flags() {
        let renderer = TestRatatuixRenderer::new(Some(20), Some(3)).unwrap();
        renderer
            .apply_batch(
                r#"[["createElement",1,"div"],["createElement",2,"text"],["setText",2,"Press"],["setEventListener",2,"click",true],["appendChild",1,2],["setRoot",1]]"#.into(),
            )
            .unwrap();
        renderer.simulate_click(1, 0).unwrap();
        let events = renderer.drain_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].element_id, 2.0);
        assert_eq!(events[0].event_type, "click");
    }

    #[test]
    fn scrolling_clamps_to_the_laid_out_content() {
        let renderer = TestRatatuixRenderer::new(Some(10), Some(3)).unwrap();
        renderer
            .apply_batch(
                r#"[
                    ["createElement",1,"div"],
                    ["setStyle",1,{"flexDirection":"column","overflowY":"scroll"}],
                    ["createElement",2,"text"],["setStyle",2,{"height":1}],["setText",2,"zero"],
                    ["createElement",3,"text"],["setStyle",3,{"height":1}],["setText",3,"one"],
                    ["createElement",4,"text"],["setStyle",4,{"height":1}],["setText",4,"two"],
                    ["createElement",5,"text"],["setStyle",5,{"height":1}],["setText",5,"three"],
                    ["createElement",6,"text"],["setStyle",6,{"height":1}],["setText",6,"four"],
                    ["appendChild",1,2],["appendChild",1,3],["appendChild",1,4],
                    ["appendChild",1,5],["appendChild",1,6],["setRoot",1]
                ]"#
                .into(),
            )
            .unwrap();
        renderer.flush().unwrap();
        renderer.scroll_to(1.0, 0.0, 999.0).unwrap();
        renderer.flush().unwrap();

        assert_eq!(
            renderer.get_scroll_offset(1.0).unwrap(),
            Some(vec![0.0, 2.0])
        );
        assert_eq!(
            renderer.get_screen_lines(),
            vec!["two       ", "three     ", "four      "]
        );
    }
}

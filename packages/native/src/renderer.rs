//! Production ratatui renderer and crossterm input loop.
//!
//! There is no frame timer. The terminal thread blocks on a channel and draws
//! only for one of three reasons:
//!
//! 1. a React commit changed the retained tree;
//! 2. native scrolling changed an offset;
//! 3. crossterm reported a resize.
//!
//! Multiple React commits that arrive before a draw are coalesced by
//! `draw_queued`. At draw time ratatui still receives the complete frame, then
//! its own previous-buffer diff writes only changed cells to the terminal.

use std::{
    io::{self, IsTerminal},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::Duration,
};

use crossterm::{
    cursor::Show,
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode, KeyEvent, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
    },
    execute,
    terminal::{
        disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen, SetTitle,
    },
};
use napi::{
    threadsafe_function::{ThreadsafeFunction, ThreadsafeFunctionCallMode},
    Error, Result,
};
use parking_lot::Mutex;
use ratatui::{backend::CrosstermBackend, layout::Rect, widgets::Widget, Terminal};

use crate::{
    batch::apply_batch_to_tree,
    events::{EventModifiers, EventPayload},
    layout::{compute_layout, LayoutResult},
    paint::{paint_tree, Bounds, PaintSnapshot},
    retained_tree::{RetainedTree, ScrollOffset},
    style::StyleDesc,
};

type EventCallback = Arc<dyn Fn(EventPayload) + Send + Sync>;

#[derive(Default)]
struct RuntimeState {
    snapshot: PaintSnapshot,
    width: u16,
    height: u16,
    last_revision: u64,
    focused: Option<u64>,
    hovered: Option<u64>,
    pressed: Option<(u64, MouseButton)>,
}

struct Shared {
    tree: Arc<Mutex<RetainedTree>>,
    callback: Option<EventCallback>,
    command_tx: Mutex<Option<Sender<UiCommand>>>,
    draw_queued: AtomicBool,
    initialized: AtomicBool,
    stopping: AtomicBool,
    draw_count: AtomicU64,
    runtime: Mutex<RuntimeState>,
}

impl Shared {
    fn request_draw(&self) {
        if self.draw_queued.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(sender) = self.command_tx.lock().as_ref() {
            if sender.send(UiCommand::Draw { force: false }).is_err() {
                self.draw_queued.store(false, Ordering::Release);
            }
        }
    }

    fn emit(&self, payload: EventPayload) {
        if let Some(callback) = &self.callback {
            callback(payload);
        }
    }
}

enum UiCommand {
    Draw { force: bool },
    Input(Event),
    Shutdown,
}

#[derive(Clone, Debug, Default)]
#[napi(object)]
pub struct TerminalOptions {
    /// Terminal window/tab title. Defaults to `ratatuix`.
    pub title: Option<String>,
    /// Enable crossterm mouse capture. Defaults to true.
    pub mouse_capture: Option<bool>,
    /// Enable bracketed paste. Defaults to true.
    pub bracketed_paste: Option<bool>,
}

#[derive(Clone, Copy, Debug)]
#[napi(object)]
pub struct TerminalSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug)]
#[napi(object)]
pub struct RendererStats {
    /// Number of full frames given to ratatui. Idle time never increments it.
    pub draw_count: f64,
    pub retained_revision: f64,
    pub width: u32,
    pub height: u32,
}

#[napi]
pub struct RatatuixRenderer {
    shared: Arc<Shared>,
    terminal_thread: Mutex<Option<thread::JoinHandle<()>>>,
}

#[napi]
impl RatatuixRenderer {
    #[napi(constructor)]
    pub fn new(event_callback: Option<ThreadsafeFunction<EventPayload>>) -> Self {
        let callback = event_callback.map(|function| {
            let function = Arc::new(function);
            Arc::new(move |payload: EventPayload| {
                function.call(Ok(payload), ThreadsafeFunctionCallMode::NonBlocking);
            }) as EventCallback
        });
        Self {
            shared: Arc::new(Shared {
                tree: Arc::new(Mutex::new(RetainedTree::new())),
                callback,
                command_tx: Mutex::new(None),
                draw_queued: AtomicBool::new(false),
                initialized: AtomicBool::new(false),
                stopping: AtomicBool::new(false),
                draw_count: AtomicU64::new(0),
                runtime: Mutex::new(RuntimeState::default()),
            }),
            terminal_thread: Mutex::new(None),
        }
    }

    /// Take over the current TTY and start the blocking native UI thread.
    #[napi]
    pub fn init(&self, options: Option<TerminalOptions>) -> Result<()> {
        if self.shared.initialized.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            self.shared.initialized.store(false, Ordering::Release);
            return Err(Error::from_reason(
                "ratatuix needs a TTY for production rendering; use TestRatatuixRenderer in tests",
            ));
        }

        let options = options.unwrap_or_default();
        let (command_tx, command_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        *self.shared.command_tx.lock() = Some(command_tx.clone());
        self.shared.stopping.store(false, Ordering::Release);
        let shared = Arc::clone(&self.shared);
        let handle = thread::Builder::new()
            .name("ratatuix-terminal".into())
            .spawn(move || run_terminal(shared, command_tx, command_rx, ready_tx, options))
            .map_err(|error| {
                Error::from_reason(format!("failed to start terminal thread: {error}"))
            })?;
        *self.terminal_thread.lock() = Some(handle);

        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(reason)) => {
                self.shared.initialized.store(false, Ordering::Release);
                *self.shared.command_tx.lock() = None;
                if let Some(handle) = self.terminal_thread.lock().take() {
                    let _ = handle.join();
                }
                Err(Error::from_reason(reason))
            }
            Err(error) => {
                self.shared.initialized.store(false, Ordering::Release);
                Err(Error::from_reason(format!(
                    "terminal initialization timed out: {error}"
                )))
            }
        }
    }

    #[napi]
    pub fn shutdown(&self) {
        if let Some(sender) = self.shared.command_tx.lock().take() {
            let _ = sender.send(UiCommand::Shutdown);
        }
        self.shared.stopping.store(true, Ordering::Release);
        if let Some(handle) = self.terminal_thread.lock().take() {
            let _ = handle.join();
        }
        self.shared.initialized.store(false, Ordering::Release);
    }

    #[napi]
    pub fn is_initialized(&self) -> bool {
        self.shared.initialized.load(Ordering::Acquire)
    }

    /// Compatibility with gpuix's public API. A terminal never needs JS ticks.
    #[napi]
    pub fn requires_tick(&self) -> bool {
        false
    }

    /// Compatibility no-op. Rendering is driven by dirty signals, never ticks.
    #[napi]
    pub fn tick(&self) -> bool {
        self.is_initialized()
    }

    // ── Mutation protocol ────────────────────────────────────────────

    #[napi]
    pub fn create_element(&self, id: f64, element_type: String) -> Result<()> {
        self.shared
            .tree
            .lock()
            .create_element(to_id(id)?, element_type);
        self.shared.request_draw();
        Ok(())
    }

    #[napi]
    pub fn destroy_element(&self, id: f64) -> Result<Vec<f64>> {
        let destroyed = self
            .shared
            .tree
            .lock()
            .destroy_element(to_id(id)?)
            .into_iter()
            .map(|value| value as f64)
            .collect();
        self.shared.request_draw();
        Ok(destroyed)
    }

    #[napi]
    pub fn append_child(&self, parent_id: f64, child_id: f64) -> Result<()> {
        self.shared
            .tree
            .lock()
            .append_child(to_id(parent_id)?, to_id(child_id)?);
        self.shared.request_draw();
        Ok(())
    }

    #[napi]
    pub fn remove_child(&self, parent_id: f64, child_id: f64) -> Result<()> {
        self.shared
            .tree
            .lock()
            .remove_child(to_id(parent_id)?, to_id(child_id)?);
        self.shared.request_draw();
        Ok(())
    }

    #[napi]
    pub fn insert_before(&self, parent_id: f64, child_id: f64, before_id: f64) -> Result<()> {
        self.shared.tree.lock().insert_before(
            to_id(parent_id)?,
            to_id(child_id)?,
            to_id(before_id)?,
        );
        self.shared.request_draw();
        Ok(())
    }

    #[napi]
    pub fn set_style(&self, id: f64, style_json: String) -> Result<()> {
        let style: StyleDesc = serde_json::from_str(&style_json)
            .map_err(|error| Error::from_reason(format!("invalid style: {error}")))?;
        self.shared.tree.lock().set_style(to_id(id)?, style);
        self.shared.request_draw();
        Ok(())
    }

    #[napi]
    pub fn set_text(&self, id: f64, content: String) -> Result<()> {
        self.shared.tree.lock().set_text(to_id(id)?, content);
        self.shared.request_draw();
        Ok(())
    }

    #[napi]
    pub fn set_event_listener(&self, id: f64, event_type: String, has_handler: bool) -> Result<()> {
        self.shared
            .tree
            .lock()
            .set_event_listener(to_id(id)?, event_type, has_handler);
        Ok(())
    }

    #[napi]
    pub fn set_root(&self, id: f64) -> Result<()> {
        self.shared.tree.lock().set_root(to_id(id)?);
        self.shared.request_draw();
        Ok(())
    }

    #[napi]
    pub fn set_custom_prop(&self, id: f64, key: String, value_json: String) -> Result<()> {
        let value: serde_json::Value = serde_json::from_str(&value_json)
            .map_err(|error| Error::from_reason(format!("invalid custom prop {key}: {error}")))?;
        self.shared
            .tree
            .lock()
            .set_custom_prop(to_id(id)?, key, value);
        self.shared.request_draw();
        Ok(())
    }

    /// Direct-call commit boundary. Calls are coalesced into one pending draw.
    #[napi]
    pub fn commit_mutations(&self) {
        self.shared.request_draw();
    }

    /// Apply every React mutation under one tree lock and queue one draw.
    #[napi]
    pub fn apply_batch(&self, json: String) -> Result<Vec<f64>> {
        let mut tree = self.shared.tree.lock();
        let before = tree.revision();
        let destroyed = apply_batch_to_tree(&mut tree, &json)?;
        let changed = tree.revision() != before;
        drop(tree);
        if changed {
            self.shared.request_draw();
        }
        Ok(destroyed)
    }

    // ── Imperative/query API ─────────────────────────────────────────

    #[napi]
    pub fn get_window_size(&self) -> TerminalSize {
        let runtime = self.shared.runtime.lock();
        TerminalSize {
            width: u32::from(runtime.width),
            height: u32::from(runtime.height),
        }
    }

    #[napi]
    pub fn get_stats(&self) -> RendererStats {
        let runtime = self.shared.runtime.lock();
        let revision = self.shared.tree.lock().revision();
        RendererStats {
            draw_count: self.shared.draw_count.load(Ordering::Acquire) as f64,
            retained_revision: revision as f64,
            width: u32::from(runtime.width),
            height: u32::from(runtime.height),
        }
    }

    #[napi]
    pub fn focus_element(&self, element_id: f64) -> Result<()> {
        focus_element(&self.shared, Some(to_id(element_id)?));
        Ok(())
    }

    #[napi]
    pub fn get_focused_element(&self) -> Option<f64> {
        self.shared.runtime.lock().focused.map(|id| id as f64)
    }

    #[napi]
    pub fn scroll_to(&self, element_id: f64, x: f64, y: f64) -> Result<()> {
        let id = to_id(element_id)?;
        let mut tree = self.shared.tree.lock();
        let has_border = tree
            .get(id)
            .map(|element| element.style().has_border())
            .unwrap_or(false);
        let (max_x, max_y) = scroll_limits(&self.shared, id, has_border);
        let offset = ScrollOffset {
            x: (x.max(0.0).min(f64::from(u16::MAX)) as u16).min(max_x),
            y: (y.max(0.0).min(f64::from(u16::MAX)) as u16).min(max_y),
        };
        tree.set_scroll(id, offset);
        drop(tree);
        self.shared.request_draw();
        Ok(())
    }

    #[napi]
    pub fn get_scroll_offset(&self, element_id: f64) -> Result<Option<Vec<f64>>> {
        let id = to_id(element_id)?;
        Ok(self
            .shared
            .tree
            .lock()
            .get(id)
            .map(|element| vec![f64::from(element.scroll.x), f64::from(element.scroll.y)]))
    }

    #[napi]
    pub fn get_all_text(&self) -> Vec<String> {
        self.shared.tree.lock().all_text()
    }

    #[napi]
    pub fn get_painted_text(&self) -> Vec<String> {
        self.shared.runtime.lock().snapshot.painted_text.clone()
    }

    #[napi]
    pub fn get_tree_json(&self) -> Result<String> {
        let tree = self.shared.tree.lock();
        let runtime = self.shared.runtime.lock();
        serde_json::to_string_pretty(&tree.to_json(&runtime.snapshot.bounds))
            .map_err(|error| Error::from_reason(error.to_string()))
    }

    #[napi]
    pub fn get_element_bounds(&self, element_id: f64) -> Result<Option<Vec<f64>>> {
        let id = to_id(element_id)?;
        Ok(self
            .shared
            .runtime
            .lock()
            .snapshot
            .bounds
            .get(&id)
            .map(bounds_array))
    }

    #[napi]
    pub fn get_root_id(&self) -> Option<f64> {
        self.shared.tree.lock().root_id.map(|id| id as f64)
    }
}

impl Drop for RatatuixRenderer {
    fn drop(&mut self) {
        if let Some(sender) = self.shared.command_tx.lock().take() {
            let _ = sender.send(UiCommand::Shutdown);
        }
        self.shared.stopping.store(true, Ordering::Release);
        // Never detach a terminal-owning thread: leaving raw mode active would
        // corrupt the user's shell. Joining is bounded by the input poll timeout.
        if let Some(handle) = self.terminal_thread.lock().take() {
            let _ = handle.join();
        }
    }
}

fn run_terminal(
    shared: Arc<Shared>,
    command_tx: Sender<UiCommand>,
    command_rx: Receiver<UiCommand>,
    ready: mpsc::SyncSender<std::result::Result<(), String>>,
    options: TerminalOptions,
) {
    let mouse = options.mouse_capture.unwrap_or(true);
    let paste = options.bracketed_paste.unwrap_or(true);
    let title = options.title.unwrap_or_else(|| "ratatuix".into());

    let setup = setup_terminal(&title, mouse, paste);
    let mut terminal = match setup {
        Ok(terminal) => {
            let _ = ready.send(Ok(()));
            terminal
        }
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };

    let input_shared = Arc::clone(&shared);
    let input_tx = command_tx.clone();
    let input_thread = thread::Builder::new()
        .name("ratatuix-input".into())
        .spawn(move || read_input(input_shared, input_tx))
        .ok();

    let _ = draw_frame(&shared, &mut terminal, true);
    while let Ok(command) = command_rx.recv() {
        match command {
            UiCommand::Draw { force } => {
                shared.draw_queued.store(false, Ordering::Release);
                let _ = draw_frame(&shared, &mut terminal, force);
            }
            UiCommand::Input(input) => {
                if handle_input(&shared, input) {
                    let _ = draw_frame(&shared, &mut terminal, false);
                }
            }
            UiCommand::Shutdown => break,
        }
    }

    shared.stopping.store(true, Ordering::Release);
    if let Some(handle) = input_thread {
        let _ = handle.join();
    }
    restore_terminal(&mut terminal, mouse, paste);
    shared.initialized.store(false, Ordering::Release);
}

type ProductionTerminal = Terminal<CrosstermBackend<io::Stdout>>;

fn setup_terminal(
    title: &str,
    mouse: bool,
    paste: bool,
) -> std::result::Result<ProductionTerminal, String> {
    enable_raw_mode().map_err(|error| format!("failed to enable raw mode: {error}"))?;
    let mut stdout = io::stdout();
    let mut setup = execute!(stdout, EnterAlternateScreen, SetTitle(title));
    if setup.is_ok() && mouse {
        setup = execute!(stdout, EnableMouseCapture);
    }
    if setup.is_ok() && paste {
        setup = execute!(stdout, EnableBracketedPaste);
    }
    if let Err(error) = setup {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        return Err(format!("failed to enter alternate screen: {error}"));
    }
    let backend = CrosstermBackend::new(stdout);
    Terminal::new(backend).map_err(|error| format!("failed to create ratatui terminal: {error}"))
}

fn restore_terminal(terminal: &mut ProductionTerminal, mouse: bool, paste: bool) {
    let _ = terminal.show_cursor();
    let _ = disable_raw_mode();
    if mouse {
        let _ = execute!(io::stdout(), DisableMouseCapture);
    }
    if paste {
        let _ = execute!(io::stdout(), DisableBracketedPaste);
    }
    let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
}

fn read_input(shared: Arc<Shared>, sender: Sender<UiCommand>) {
    while !shared.stopping.load(Ordering::Acquire) {
        match event::poll(Duration::from_millis(50)) {
            Ok(true) => match event::read() {
                Ok(input) => {
                    if sender.send(UiCommand::Input(input)).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            },
            Ok(false) => {}
            Err(_) => break,
        }
    }
}

struct TreeWidget<'a> {
    tree: &'a RetainedTree,
    layout: &'a LayoutResult,
    snapshot: &'a mut Option<PaintSnapshot>,
}

impl Widget for TreeWidget<'_> {
    fn render(self, _area: Rect, buffer: &mut ratatui::buffer::Buffer) {
        *self.snapshot = Some(paint_tree(self.tree, self.layout, buffer));
    }
}

fn draw_frame(
    shared: &Shared,
    terminal: &mut ProductionTerminal,
    force: bool,
) -> std::result::Result<(), String> {
    let tree = shared.tree.lock();
    let revision = tree.revision();
    if !force && shared.runtime.lock().last_revision == revision {
        return Ok(());
    }
    let area = terminal
        .size()
        .map_err(|error| format!("failed to read terminal size: {error}"))?;
    let layout = match tree.root_id {
        Some(_) => Some(
            compute_layout(&tree, area.width, area.height)
                .map_err(|error| format!("failed to layout frame: {error}"))?,
        ),
        None => None,
    };
    let mut snapshot = None;
    terminal
        .draw(|frame| {
            if let Some(layout) = &layout {
                frame.render_widget(
                    TreeWidget {
                        tree: &tree,
                        layout,
                        snapshot: &mut snapshot,
                    },
                    frame.area(),
                );
            }
        })
        .map_err(|error| format!("failed to draw terminal frame: {error}"))?;

    let auto_focus = tree.auto_focus_target();
    let mut runtime = shared.runtime.lock();
    runtime.snapshot = snapshot.unwrap_or_default();
    runtime.width = area.width;
    runtime.height = area.height;
    runtime.last_revision = revision;
    drop(runtime);
    drop(tree);
    if shared.runtime.lock().focused.is_none() {
        if let Some(target) = auto_focus {
            focus_element(shared, Some(target));
        }
    }
    shared.draw_count.fetch_add(1, Ordering::AcqRel);
    Ok(())
}

fn handle_input(shared: &Shared, input: Event) -> bool {
    match input {
        Event::Resize(width, height) => {
            {
                let mut runtime = shared.runtime.lock();
                runtime.width = width;
                runtime.height = height;
                runtime.last_revision = 0;
            }
            shared.emit(EventPayload {
                element_id: 0.0,
                event_type: "resize".into(),
                width: Some(u32::from(width)),
                height: Some(u32::from(height)),
                ..Default::default()
            });
            true
        }
        Event::Key(key) => handle_key(shared, key),
        Event::Mouse(mouse) => handle_mouse(shared, mouse),
        Event::Paste(value) => {
            let tree = shared.tree.lock();
            let start = shared.runtime.lock().focused.or(tree.root_id);
            let targets = start
                .map(|id| listener_targets(&tree, id, "paste"))
                .unwrap_or_default();
            drop(tree);
            for target in targets {
                shared.emit(EventPayload {
                    element_id: target as f64,
                    event_type: "paste".into(),
                    value: Some(value.clone()),
                    ..Default::default()
                });
            }
            false
        }
        _ => false,
    }
}

fn handle_key(shared: &Shared, key: KeyEvent) -> bool {
    if key.kind == KeyEventKind::Release {
        emit_key(shared, "keyUp", &key);
        return false;
    }
    if key.code == KeyCode::Tab && key.kind == KeyEventKind::Press {
        let backwards = key
            .modifiers
            .contains(crossterm::event::KeyModifiers::SHIFT);
        focus_next(shared, backwards);
        return false;
    }
    emit_key(shared, "keyDown", &key);
    false
}

fn emit_key(shared: &Shared, event_type: &str, key: &KeyEvent) {
    let tree = shared.tree.lock();
    let start = shared.runtime.lock().focused.or(tree.root_id);
    let targets = start
        .map(|id| listener_targets(&tree, id, event_type))
        .unwrap_or_default();
    let (name, character) = key_name(key.code);
    let modifiers = Some(EventModifiers::from(key.modifiers));
    drop(tree);
    for target in targets {
        shared.emit(EventPayload {
            element_id: target as f64,
            event_type: event_type.into(),
            key: Some(name.clone()),
            key_char: character.clone(),
            is_held: Some(key.kind == KeyEventKind::Repeat),
            modifiers: modifiers.clone(),
            ..Default::default()
        });
    }
}

fn key_name(code: KeyCode) -> (String, Option<String>) {
    match code {
        KeyCode::Char(character) => (character.to_string(), Some(character.to_string())),
        KeyCode::Enter => ("enter".into(), Some("\n".into())),
        KeyCode::Esc => ("escape".into(), None),
        KeyCode::Backspace => ("backspace".into(), None),
        KeyCode::Delete => ("delete".into(), None),
        KeyCode::Left => ("left".into(), None),
        KeyCode::Right => ("right".into(), None),
        KeyCode::Up => ("up".into(), None),
        KeyCode::Down => ("down".into(), None),
        KeyCode::Home => ("home".into(), None),
        KeyCode::End => ("end".into(), None),
        KeyCode::PageUp => ("pageUp".into(), None),
        KeyCode::PageDown => ("pageDown".into(), None),
        KeyCode::Tab => ("tab".into(), Some("\t".into())),
        KeyCode::BackTab => ("tab".into(), Some("\t".into())),
        KeyCode::Insert => ("insert".into(), None),
        KeyCode::F(number) => (format!("f{number}"), None),
        KeyCode::Null => ("null".into(), None),
        KeyCode::CapsLock => ("capsLock".into(), None),
        KeyCode::ScrollLock => ("scrollLock".into(), None),
        KeyCode::NumLock => ("numLock".into(), None),
        KeyCode::PrintScreen => ("printScreen".into(), None),
        KeyCode::Pause => ("pause".into(), None),
        KeyCode::Menu => ("menu".into(), None),
        KeyCode::KeypadBegin => ("keypadBegin".into(), None),
        KeyCode::Media(_) => ("media".into(), None),
        KeyCode::Modifier(_) => ("modifier".into(), None),
    }
}

fn handle_mouse(shared: &Shared, mouse: MouseEvent) -> bool {
    let target = {
        let tree = shared.tree.lock();
        shared
            .runtime
            .lock()
            .snapshot
            .hit_test(&tree, mouse.column, mouse.row)
    };
    let modifiers = Some(EventModifiers::from(mouse.modifiers));
    match mouse.kind {
        MouseEventKind::Down(button) => {
            if let Some(id) = target {
                maybe_focus_on_click(shared, id);
                shared.runtime.lock().pressed = Some((id, button));
                emit_mouse(shared, id, "mouseDown", mouse, Some(button), modifiers);
            }
            false
        }
        MouseEventKind::Up(button) => {
            if let Some(id) = target {
                emit_mouse(
                    shared,
                    id,
                    "mouseUp",
                    mouse,
                    Some(button),
                    modifiers.clone(),
                );
            }
            let pressed = shared.runtime.lock().pressed.take();
            if let (Some((down_id, down_button)), Some(up_id)) = (pressed, target) {
                if down_id == up_id && down_button == button {
                    emit_mouse(shared, up_id, "click", mouse, Some(button), modifiers);
                }
            }
            false
        }
        MouseEventKind::Moved | MouseEventKind::Drag(_) => {
            update_hover(shared, target, mouse.column, mouse.row, mouse.modifiers);
            if let Some(id) = target {
                emit_mouse(
                    shared,
                    id,
                    "mouseMove",
                    mouse,
                    drag_button(mouse.kind),
                    modifiers,
                );
            }
            false
        }
        MouseEventKind::ScrollUp => scroll_at(shared, target, 0, -3, mouse),
        MouseEventKind::ScrollDown => scroll_at(shared, target, 0, 3, mouse),
        MouseEventKind::ScrollLeft => scroll_at(shared, target, -3, 0, mouse),
        MouseEventKind::ScrollRight => scroll_at(shared, target, 3, 0, mouse),
    }
}

fn drag_button(kind: MouseEventKind) -> Option<MouseButton> {
    match kind {
        MouseEventKind::Drag(button) => Some(button),
        _ => None,
    }
}

fn emit_mouse(
    shared: &Shared,
    start: u64,
    event_type: &str,
    mouse: MouseEvent,
    button: Option<MouseButton>,
    modifiers: Option<EventModifiers>,
) {
    let targets = listener_targets(&shared.tree.lock(), start, event_type);
    let button_number = button.map(mouse_button);
    for target in targets {
        shared.emit(EventPayload {
            element_id: target as f64,
            event_type: event_type.into(),
            x: Some(u32::from(mouse.column)),
            y: Some(u32::from(mouse.row)),
            button: button_number,
            click_count: (event_type == "click").then_some(1),
            is_right_click: (event_type == "click").then_some(button == Some(MouseButton::Right)),
            pressed_button: (event_type == "mouseMove")
                .then_some(button_number)
                .flatten(),
            modifiers: modifiers.clone(),
            ..Default::default()
        });
    }
}

fn mouse_button(button: MouseButton) -> u32 {
    match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    }
}

fn update_hover(
    shared: &Shared,
    next: Option<u64>,
    x: u16,
    y: u16,
    modifiers: crossterm::event::KeyModifiers,
) {
    let previous = {
        let mut runtime = shared.runtime.lock();
        if runtime.hovered == next {
            return;
        }
        std::mem::replace(&mut runtime.hovered, next)
    };
    if let Some(previous) = previous {
        if let Some(target) = listener_target(&shared.tree.lock(), previous, "mouseLeave") {
            shared.emit(EventPayload {
                element_id: target as f64,
                event_type: "mouseLeave".into(),
                x: Some(u32::from(x)),
                y: Some(u32::from(y)),
                hovered: Some(false),
                modifiers: Some(EventModifiers::from(modifiers)),
                ..Default::default()
            });
        }
    }
    if let Some(next) = next {
        if let Some(target) = listener_target(&shared.tree.lock(), next, "mouseEnter") {
            shared.emit(EventPayload {
                element_id: target as f64,
                event_type: "mouseEnter".into(),
                x: Some(u32::from(x)),
                y: Some(u32::from(y)),
                hovered: Some(true),
                modifiers: Some(EventModifiers::from(modifiers)),
                ..Default::default()
            });
        }
    }
}

fn scroll_at(shared: &Shared, target: Option<u64>, dx: i16, dy: i16, mouse: MouseEvent) -> bool {
    let Some(start) = target else { return false };
    let mut tree = shared.tree.lock();
    let mut current = Some(start);
    let mut scroller = None;
    while let Some(id) = current {
        let Some(element) = tree.get(id) else { break };
        let style = element.style();
        if (dy != 0 && style.scrolls_y()) || (dx != 0 && style.scrolls_x()) {
            scroller = Some(id);
            break;
        }
        current = element.parent;
    }
    let Some(scroller) = scroller else {
        return false;
    };
    let element = tree.get(scroller).expect("scroller came from this tree");
    let old = element.scroll;
    let has_border = element.style().has_border();
    let (max_x, max_y) = scroll_limits(shared, scroller, has_border);
    let next = ScrollOffset {
        x: add_signed(old.x, dx).min(max_x),
        y: add_signed(old.y, dy).min(max_y),
    };
    if next == old {
        return false;
    }
    tree.set_scroll(scroller, next);
    let event_target = listener_target(&tree, scroller, "scroll");
    drop(tree);
    if let Some(event_target) = event_target {
        shared.emit(EventPayload {
            element_id: event_target as f64,
            event_type: "scroll".into(),
            x: Some(u32::from(mouse.column)),
            y: Some(u32::from(mouse.row)),
            delta_x: Some(f64::from(dx)),
            delta_y: Some(f64::from(dy)),
            modifiers: Some(EventModifiers::from(mouse.modifiers)),
            ..Default::default()
        });
    }
    true
}

fn scroll_limits(shared: &Shared, id: u64, has_border: bool) -> (u16, u16) {
    let runtime = shared.runtime.lock();
    if !runtime.snapshot.bounds.contains_key(&id) {
        return (u16::MAX, u16::MAX);
    }
    runtime.snapshot.scroll_limits(id, has_border)
}

fn add_signed(value: u16, delta: i16) -> u16 {
    if delta >= 0 {
        value.saturating_add(delta as u16)
    } else {
        value.saturating_sub(delta.unsigned_abs())
    }
}

fn listener_target(tree: &RetainedTree, start: u64, event_type: &str) -> Option<u64> {
    let mut current = Some(start);
    while let Some(id) = current {
        let element = tree.get(id)?;
        if element.has_event(event_type) {
            return Some(id);
        }
        current = element.parent;
    }
    None
}

/// Listener chain from the target toward the root. Emitting each payload gives
/// React handlers the same target-to-ancestor bubbling order as gpuix/GPUI.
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

fn maybe_focus_on_click(shared: &Shared, start: u64) {
    let tree = shared.tree.lock();
    let mut current = Some(start);
    while let Some(id) = current {
        let Some(element) = tree.get(id) else { break };
        if element.focusable() {
            drop(tree);
            focus_element(shared, Some(id));
            return;
        }
        current = element.parent;
    }
}

fn focus_next(shared: &Shared, backwards: bool) {
    let order = shared.tree.lock().tab_order();
    if order.is_empty() {
        return;
    }
    let current = shared.runtime.lock().focused;
    let index = current.and_then(|id| order.iter().position(|candidate| *candidate == id));
    let next = if backwards {
        match index {
            Some(0) | None => *order.last().unwrap(),
            Some(index) => order[index - 1],
        }
    } else {
        match index {
            Some(index) if index + 1 < order.len() => order[index + 1],
            _ => order[0],
        }
    };
    focus_element(shared, Some(next));
}

fn focus_element(shared: &Shared, next: Option<u64>) {
    let previous = {
        let mut runtime = shared.runtime.lock();
        if runtime.focused == next {
            return;
        }
        std::mem::replace(&mut runtime.focused, next)
    };
    if let Some(previous) = previous {
        if shared
            .tree
            .lock()
            .get(previous)
            .is_some_and(|element| element.has_event("blur"))
        {
            shared.emit(EventPayload {
                element_id: previous as f64,
                event_type: "blur".into(),
                ..Default::default()
            });
        }
    }
    if let Some(next) = next {
        if shared
            .tree
            .lock()
            .get(next)
            .is_some_and(|element| element.has_event("focus"))
        {
            shared.emit(EventPayload {
                element_id: next as f64,
                event_type: "focus".into(),
                ..Default::default()
            });
        }
    }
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

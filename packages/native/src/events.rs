//! Rust -> JavaScript event contract.
//!
//! One napi object covers every terminal event. Fields are optional so the FFI
//! stays small and event-specific payloads remain typed on the JS side.

use crossterm::event::KeyModifiers;

#[derive(Debug, Clone, Default)]
#[napi(object)]
pub struct EventPayload {
    pub element_id: f64,
    pub event_type: String,

    // Mouse coordinates are terminal cells, not pixels.
    pub x: Option<u32>,
    pub y: Option<u32>,
    /// 0 = left, 1 = middle, 2 = right.
    pub button: Option<u32>,
    pub click_count: Option<u32>,
    pub is_right_click: Option<bool>,
    pub pressed_button: Option<u32>,

    pub key: Option<String>,
    pub key_char: Option<String>,
    pub is_held: Option<bool>,

    // Wheel deltas are terminal rows/columns.
    pub delta_x: Option<f64>,
    pub delta_y: Option<f64>,

    pub hovered: Option<bool>,
    pub modifiers: Option<EventModifiers>,

    // Resize payload.
    pub width: Option<u32>,
    pub height: Option<u32>,

    // Generic custom-element payload; reserved for future terminal widgets.
    pub value: Option<String>,
}

#[derive(Debug, Clone, Default)]
#[napi(object)]
pub struct EventModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Command on macOS, Super/Windows elsewhere.
    pub cmd: bool,
}

impl From<KeyModifiers> for EventModifiers {
    fn from(value: KeyModifiers) -> Self {
        Self {
            shift: value.contains(KeyModifiers::SHIFT),
            ctrl: value.contains(KeyModifiers::CONTROL),
            alt: value.contains(KeyModifiers::ALT),
            cmd: value.contains(KeyModifiers::SUPER),
        }
    }
}

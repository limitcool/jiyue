//! Shared 3x3 gesture pattern pad (Single Source of Truth for both lock screen unlock and
//! settings enrollment wizard).
//!
//! Supports both continuous press-drag-release swiping (with live vector path + rubber-band
//! pointer line and automatic skipped-middle-dot completion) and classic click-by-click entry.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, FontWeight, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PathBuilder, Pixels, Rgba, SharedString, Window, canvas, div, point, prelude::*,
    px,
};

use crate::theme::{ActiveTheme, RADIUS_L};

/// Geometry specification for a 3x3 pattern pad.
#[derive(Clone, Copy, Debug)]
pub struct PatternPadSpec {
    /// Outer padding inside the rounded pad container (px).
    pub pad: f32,
    /// Diameter of each circular dot (px).
    pub dot: f32,
    /// Gap between adjacent dots (px).
    pub gap: f32,
    /// Pointer hit radius around each dot center (px).
    pub hit_radius: f32,
    /// Stroke width of the connecting lines (px).
    pub line_w: f32,
}

impl PatternPadSpec {
    /// Spacious pad for the full-screen app lock card.
    pub const LOCK: Self = Self {
        pad: 20.0,
        dot: 48.0,
        gap: 22.0,
        hit_radius: 26.0,
        line_w: 3.5,
    };

    /// Compact pad for the inline enrollment wizard in Settings.
    pub const ENROLL: Self = Self {
        pad: 16.0,
        dot: 40.0,
        gap: 18.0,
        hit_radius: 22.0,
        line_w: 3.0,
    };

    pub const fn total_size(self) -> f32 {
        self.pad * 2.0 + self.dot * 3.0 + self.gap * 2.0
    }
}

/// Mutable gesture interaction state kept by either the lock screen or enrollment wizard.
#[derive(Clone, Debug)]
pub struct PatternPadState {
    pub nodes: Vec<u8>,
    pub dragging: bool,
    /// Number of nodes added during the current press-drag gesture (used to tell swipe vs click).
    pub drag_added: usize,
    /// Current pointer coordinates relative to the pad top-left while dragging.
    pub pointer: Option<(f32, f32)>,
    /// Last painted window bounds of the pad container (mutated during paint without re-rendering).
    pub bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Default for PatternPadState {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            dragging: false,
            drag_added: 0,
            pointer: None,
            bounds: Rc::new(Cell::new(None)),
        }
    }
}

impl PatternPadState {
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.dragging = false;
        self.drag_added = 0;
        self.pointer = None;
    }
}

/// Center `(x, y)` of dot `idx` (`0..=8`) in pad-local px.
pub fn dot_center(spec: PatternPadSpec, idx: u8) -> (f32, f32) {
    let r = (idx / 3) as f32;
    let c = (idx % 3) as f32;
    let stride = spec.dot + spec.gap;
    (
        spec.pad + spec.dot * 0.5 + c * stride,
        spec.pad + spec.dot * 0.5 + r * stride,
    )
}

/// Returns the dot index (`0..=8`) whose hit circle contains `(local_x, local_y)`.
pub fn hit_dot(spec: PatternPadSpec, local_x: f32, local_y: f32) -> Option<u8> {
    let r2 = spec.hit_radius * spec.hit_radius;
    for idx in 0..9u8 {
        let (cx, cy) = dot_center(spec, idx);
        let dx = local_x - cx;
        let dy = local_y - cy;
        if dx * dx + dy * dy <= r2 {
            return Some(idx);
        }
    }
    None
}

/// Standard 3x3 pattern rule: if jumping directly across a collinear midpoint (e.g. 0->2 via 1,
/// 0->8 via 4, 2->6 via 4, 1->7 via 4), returns that intermediate dot index.
pub fn skipped_middle(from: u8, to: u8) -> Option<u8> {
    if from >= 9 || to >= 9 || from == to {
        return None;
    }
    let (r1, c1) = (from / 3, from % 3);
    let (r2, c2) = (to / 3, to % 3);
    if (r1 + r2) % 2 == 0 && (c1 + c2) % 2 == 0 {
        Some(((r1 + r2) / 2) * 3 + ((c1 + c2) / 2))
    } else {
        None
    }
}

/// Appends `idx` (plus any unvisited collinear middle dot) to `nodes`. Returns count added.
pub fn push_node(nodes: &mut Vec<u8>, idx: u8) -> usize {
    if idx >= 9 || nodes.contains(&idx) {
        return 0;
    }
    let mut added = 0;
    if let Some(&prev) = nodes.last()
        && let Some(mid) = skipped_middle(prev, idx)
        && !nodes.contains(&mid)
    {
        nodes.push(mid);
        added += 1;
    }
    nodes.push(idx);
    added + 1
}

/// Handles left mouse button press at pad-local coordinates `(local_x, local_y)`.
pub fn begin_drag(state: &mut PatternPadState, spec: PatternPadSpec, local_x: f32, local_y: f32) {
    state.dragging = true;
    state.drag_added = 0;
    state.pointer = Some((local_x, local_y));
    if let Some(idx) = hit_dot(spec, local_x, local_y) {
        // Pressing on an already-selected dot restarts a fresh gesture from that dot.
        if state.nodes.contains(&idx) {
            state.nodes.clear();
        }
        state.drag_added += push_node(&mut state.nodes, idx);
    }
}

/// Handles mouse movement at pad-local coordinates while dragging. Returns `true` if UI should repaint.
pub fn move_drag(
    state: &mut PatternPadState,
    spec: PatternPadSpec,
    local_x: f32,
    local_y: f32,
) -> bool {
    if !state.dragging {
        return false;
    }
    state.pointer = Some((local_x, local_y));
    if let Some(idx) = hit_dot(spec, local_x, local_y) {
        state.drag_added += push_node(&mut state.nodes, idx);
    }
    true
}

/// Finishes a drag gesture. Returns `true` when the gesture was a multi-dot swipe (`drag_added >= 2`)
/// and should auto-submit on release; single-dot clicks return `false` so click-by-click entry works too.
pub fn end_drag(state: &mut PatternPadState) -> bool {
    let was_dragging = state.dragging;
    let swiped = was_dragging && state.drag_added >= 2;
    state.dragging = false;
    state.pointer = None;
    state.drag_added = 0;
    swiped
}

/// Converts window pixel position into pad-local coordinates using the cached painted bounds.
pub fn to_local(
    bounds: &Cell<Option<Bounds<Pixels>>>,
    pos: gpui::Point<Pixels>,
) -> Option<(f32, f32)> {
    let b = bounds.get()?;
    Some((f32::from(pos.x - b.origin.x), f32::from(pos.y - b.origin.y)))
}

/// Renders the interactive 3x3 gesture pattern pad (live vector strokes + 9 numbered dots).
pub fn render_pattern_pad(
    id: &'static str,
    t: &ActiveTheme,
    spec: PatternPadSpec,
    state: &PatternPadState,
    on_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_move: impl Fn(&MouseMoveEvent, &mut Window, &mut App) + 'static,
    on_up: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let total = spec.total_size();
    let nodes = state.nodes.clone();
    let pointer = if state.dragging { state.pointer } else { None };
    let bounds_cell = state.bounds.clone();
    let line_color = t.ac;
    let rubber_color = Rgba { a: 0.45, ..t.ac };

    let stroke_layer = canvas(
        move |bounds, _, _| {
            bounds_cell.set(Some(bounds));
        },
        move |bounds, _, window, _| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let at = |(lx, ly): (f32, f32)| point(px(ox + lx), px(oy + ly));

            if nodes.len() >= 2 {
                let mut pb = PathBuilder::stroke(px(spec.line_w));
                let first = dot_center(spec, nodes[0]);
                pb.move_to(at(first));
                for &idx in &nodes[1..] {
                    pb.line_to(at(dot_center(spec, idx)));
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, Hsla::from(line_color));
                }
            }

            if let (Some(&last), Some(ptr)) = (nodes.last(), pointer) {
                let mut pb = PathBuilder::stroke(px((spec.line_w - 0.5).max(2.0)));
                pb.move_to(at(dot_center(spec, last)));
                pb.line_to(at(ptr));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, Hsla::from(rubber_color));
                }
            }
        },
    )
    .absolute()
    .inset_0();

    let mut pad = div()
        .id(id)
        .relative()
        .w(px(total))
        .h(px(total))
        .rounded(px(RADIUS_L))
        .bg(t.input_bg)
        .border_1()
        .border_color(if state.dragging {
            t.ac_line
        } else {
            t.border_subtle
        })
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, on_down)
        .on_mouse_move(on_move)
        .on_mouse_up(MouseButton::Left, on_up)
        .child(stroke_layer);

    let inner_dot = (spec.dot * 0.56).round();
    for idx in 0..9u8 {
        let (cx, cy) = dot_center(spec, idx);
        let pos = state.nodes.iter().position(|&n| n == idx);
        let active = pos.is_some();

        let center_el = if let Some(order) = pos {
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(inner_dot))
                .rounded_full()
                .bg(t.ac)
                .text_size(px(if spec.dot >= 44.0 { 12.5 } else { 11.0 }))
                .font_weight(FontWeight::BOLD)
                .text_color(t.ac_on)
                .child(SharedString::from((order + 1).to_string()))
        } else {
            div().size(px(7.0)).rounded_full().bg(t.border_strong)
        };

        pad = pad.child(
            div()
                .absolute()
                .left(px(cx - spec.dot * 0.5))
                .top(px(cy - spec.dot * 0.5))
                .flex()
                .items_center()
                .justify_center()
                .size(px(spec.dot))
                .rounded_full()
                .border_2()
                .border_color(if active { t.ac } else { t.border_default })
                .bg(if active { t.ac_soft } else { t.elevated })
                .shadow(t.shadow_control())
                .child(center_el),
        );
    }

    pad.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipped_middle_covers_all_eight_collinear_jumps() {
        assert_eq!(skipped_middle(0, 2), Some(1));
        assert_eq!(skipped_middle(2, 0), Some(1));
        assert_eq!(skipped_middle(3, 5), Some(4));
        assert_eq!(skipped_middle(6, 8), Some(7));
        assert_eq!(skipped_middle(0, 6), Some(3));
        assert_eq!(skipped_middle(1, 7), Some(4));
        assert_eq!(skipped_middle(2, 8), Some(5));
        assert_eq!(skipped_middle(0, 8), Some(4));
        assert_eq!(skipped_middle(2, 6), Some(4));
        // Knight moves and adjacent moves have no skipped midpoint
        assert_eq!(skipped_middle(0, 1), None);
        assert_eq!(skipped_middle(0, 5), None);
        assert_eq!(skipped_middle(1, 6), None);
    }

    #[test]
    fn swipe_drag_auto_completes_middle_and_signals_auto_submit() {
        let mut st = PatternPadState::default();
        let spec = PatternPadSpec::ENROLL;
        let (x0, y0) = dot_center(spec, 0);
        let (x2, y2) = dot_center(spec, 2);
        let (x8, y8) = dot_center(spec, 8);

        begin_drag(&mut st, spec, x0, y0);
        assert_eq!(st.nodes, vec![0]);
        assert!(move_drag(&mut st, spec, x2, y2));
        assert_eq!(st.nodes, vec![0, 1, 2]);
        assert!(move_drag(&mut st, spec, x8, y8));
        assert_eq!(st.nodes, vec![0, 1, 2, 5, 8]);
        assert!(end_drag(&mut st));
    }

    #[test]
    fn single_click_does_not_auto_submit_and_allows_click_by_click() {
        let mut st = PatternPadState::default();
        let spec = PatternPadSpec::LOCK;
        for idx in [0u8, 1, 4, 7] {
            let (x, y) = dot_center(spec, idx);
            begin_drag(&mut st, spec, x, y);
            assert!(!end_drag(&mut st));
        }
        assert_eq!(st.nodes, vec![0, 1, 4, 7]);
    }
}

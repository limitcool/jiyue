//! Shared UI widgets (IME-capable line input, buttons, toggles, dropdowns, modal, context menu).
//! Owned by W1.6. Every colour comes from `ActiveTheme` tokens (the danger red aside).
//!
//! Layout of the library:
//! - `line_input`: `LineInput` entity (text field with IME, selection, undo, password mode).
//! - `controls`: stateless controls (button, toggle, segmented, select, checkbox, kbd, badge,
//!   form_row, progress_bar, spinner, empty_state) and the keyboard helper `select_action`.
//! - `overlay`: modal, confirm_dialog, context_menu (flips inside the window), popover placement,
//!   tooltip, and the menu key helper `menu_action`.
//! - `text_edit`: pure text model behind `LineInput` (boundaries, password masks, undo).
//! - `demo`: a catalogue of all of the above, shown with `demo::render_demo`.
//!
//! Setup: call `widgets::bind_keys(cx)` once next to `ui::text_input::bind_keys(cx)`.
#![allow(dead_code)]

pub mod controls;
pub mod demo;
pub mod line_input;
pub mod overlay;
pub mod text_edit;

#[allow(unused_imports)]
pub use controls::{
    BadgeKind, ButtonKind, ButtonSize, IconBtnSize, ListAction, action_chip, badge, button,
    button_loading, button_sized, callout_banner, callout_banner_action, checkbox, checkbox_toggle,
    choice_chip, choice_chip_icon, empty_state, form_block, form_row, form_row_with_extra,
    icon_badge_box, icon_button, icon_button_loading, icon_button_sized, icon_toggle_button,
    indeterminate_progress_bar, kbd, loading_banner, option_rail, progress_bar, rail_option,
    removable_tag_chip, search_bar, section_title, section_title_icon, segmented, segmented_full,
    segmented_icons, select, select_action, select_placed, selectable_row, setting_card, slider,
    spinner, spinner_colored, status_banner, stepper, toggle, toggle_view,
};
#[allow(unused_imports)]
pub use line_input::{LineInput, LineInputBlur, LineInputEvent};
#[allow(unused_imports)]
pub use overlay::{
    MenuItem, confirm_dialog, context_menu, floating_banner, is_escape, menu_action, modal,
    modal_custom, place_menu, place_popover, scrim_shell, settings_dialog_bottom_inset,
    should_open_upward, tooltip,
};

use gpui::App;

/// Registers the key bindings of the widgets (`LineInput`). Call once at app start.
pub fn bind_keys(cx: &mut App) {
    line_input::bind_keys(cx);
}

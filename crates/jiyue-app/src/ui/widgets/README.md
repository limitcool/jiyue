# Jiyue UI Single Source of Truth (SSOT)

All desktop application chrome in `crates/jiyue-app/src/ui/` MUST build from the shared primitives
in this directory and the semantic slots in `ActiveTheme` (`crates/jiyue-app/src/theme.rs`).

## Quick Reference

| Category | Canonical Primitives (`ui/widgets/controls.rs` & `overlay.rs`) |
| --- | --- |
| Buttons & Icons | `button`, `button_sized`, `icon_button`, `icon_button_sized`, `icon_toggle_button` |
| Switches & Checks | `toggle`, `toggle_view`, `checkbox`, `checkbox_toggle` |
| Choices & Rails | `segmented`, `segmented_full`, `option_rail` + `rail_option`, `choice_chip`, `choice_chip_icon`, `action_chip`, `removable_tag_chip` |
| Dropdowns | `select`, `select_placed`, `should_open_upward`, `settings_dialog_bottom_inset` |
| Inputs & Lists | `LineInput`, `search_bar` (borderless `LineInput` + `.h_full()`), `selectable_row`, `stepper`, `slider` |
| Layout & Feedback | `setting_card`, `section_title`, `section_title_icon`, `form_row`, `form_row_with_extra`, `form_block`, `status_banner`, `callout_banner`, `icon_badge_box`, `badge`, `kbd`, `progress_bar`, `spinner`, `empty_state` |
| Modals & Menus | `modal`, `confirm_dialog`, `context_menu`, `place_popover`, `place_menu`, `tooltip` |

## Rules (Enforced by `scripts/check-ui-ssot.py`)

1. **No legacy tokens in app chrome**: never use `t.raised`, `t.line`, `t.st`, `t.selected`, or
   `.bg(t.active)` for selection rows. Use `t.elevated`, `t.surface`, `t.panel`,
   `t.border_default`, `t.border_subtle`, `t.danger`, and `t.ac_soft`.
2. **No hardcoded hex colors**: derive every color from `ActiveTheme`. Rare physical-contrast
   exceptions (e.g. QR modules, white slider knobs) require `// ui-ssot-allow: <reason>`.
3. **Reuse before writing**: search inputs MUST go through `search_bar`, list selection rows MUST
   go through `selectable_row`, option grids MUST go through `option_rail` + `rail_option`, and
   cross-screen interactive widgets (e.g. `security_ui/pattern.rs`, encrypted block cards) MUST
   share one single source module.
4. **Verify locally**: run `python3 scripts/check-ui-ssot.py` (also enforced in `.github/workflows/ci.yml`).

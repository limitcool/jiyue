//! Settings -> Security & Privacy page (`设置 → 安全与隐私`).
//!
//! Covers both Evernote-style app lock (all unlock methods, triggers, privacy cover style) and
//! content-block encryption preferences (session key cache duration, optional OS keychain storage).

use std::time::Instant;

use gpui::{
    AnyElement, Bounds, Context, Entity, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, PathPromptOptions, Pixels, SharedString, div, img,
    prelude::*, px,
};
use jiyue_core::enc::{
    self, ArrowDir, ClickPoint, PIC_POINTS_LEN, RHYTHM_MAX_TAPS, RHYTHM_MIN_TAPS,
};

use super::config::{self, CoverStyle, LockMethod};
use super::lock;
use super::pattern::{self, PatternPadSpec, PatternPadState};
use super::platform;
use crate::RustdianApp;
use crate::theme::RADIUS_M;
use crate::ui::ext::ToastKind;
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, badge, button, callout_banner, form_row, form_row_with_extra,
    icon_badge_box, option_rail, rail_option, section_title_icon, segmented, setting_card,
    toggle_view,
};
use crate::ui::widgets::line_input::{LineInput, LineInputEvent};
use crate::ui::widgets::modal;

#[derive(Default)]
pub struct SecuritySettingsUi {
    /// Active enrollment wizard inside the Security settings page.
    pub wizard: Option<EnrollWizard>,
}

pub enum EnrollWizard {
    Primary {
        is_pin: bool,
        input1: Entity<LineInput>,
        input2: Entity<LineInput>,
        error: Option<String>,
        _subs: Vec<gpui::Subscription>,
    },
    Pattern {
        first: Option<Vec<u8>>,
        pad: PatternPadState,
        error: Option<String>,
    },
    Picture {
        image_file: String,
        first: Option<Vec<ClickPoint>>,
        current: Vec<ClickPoint>,
        bounds: Option<Bounds<Pixels>>,
        error: Option<String>,
    },
    Arrows {
        first: Option<Vec<ArrowDir>>,
        current: Vec<ArrowDir>,
        error: Option<String>,
    },
    Rhythm {
        first: Option<Vec<u64>>,
        taps: Vec<Instant>,
        error: Option<String>,
    },
}

fn save_cfg(app: &mut RustdianApp) {
    if let Err(err) = config::save(&app.ext.security.config) {
        app.toast(ToastKind::Error, err);
    }
}

fn open_primary_wizard(app: &mut RustdianApp, is_pin: bool, cx: &mut Context<RustdianApp>) {
    let theme = app.theme;
    let ph1 = if is_pin {
        crate::t!("sec-err-pin-ph", len = app.ext.security.config.pin_length)
    } else {
        crate::t!("sec-set-pass-ph1")
    };
    let ph2 = crate::t!("sec-set-pass-ph2");
    let input1 = cx.new(|cx| {
        let mut i = LineInput::new(cx, ph1);
        i.set_password(true, cx);
        i.set_theme(theme, cx);
        i
    });
    let input2 = cx.new(|cx| {
        let mut i = LineInput::new(cx, ph2);
        i.set_password(true, cx);
        i.set_theme(theme, cx);
        i
    });
    let s1 = cx.subscribe(&input1, |this, _, ev: &LineInputEvent, cx| {
        if matches!(ev, LineInputEvent::Submit(_)) {
            confirm_primary(this, cx);
        } else if matches!(ev, LineInputEvent::Cancel) {
            this.ext.security.settings.wizard = None;
            cx.notify();
        }
    });
    let s2 = cx.subscribe(&input2, |this, _, ev: &LineInputEvent, cx| {
        if matches!(ev, LineInputEvent::Submit(_)) {
            confirm_primary(this, cx);
        } else if matches!(ev, LineInputEvent::Cancel) {
            this.ext.security.settings.wizard = None;
            cx.notify();
        }
    });
    let focus_target = input1.clone();
    app.ext.security.settings.wizard = Some(EnrollWizard::Primary {
        is_pin,
        input1,
        input2,
        error: None,
        _subs: vec![s1, s2],
    });
    super::focus_input_soon(cx, focus_target);
    cx.notify();
}

fn confirm_primary(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let (is_pin, v1, v2) = match app.ext.security.settings.wizard.as_ref() {
        Some(EnrollWizard::Primary {
            is_pin,
            input1,
            input2,
            ..
        }) => (
            *is_pin,
            input1.read(cx).text().trim().to_string(),
            input2.read(cx).text().trim().to_string(),
        ),
        _ => return,
    };
    if is_pin {
        let target_len = app.ext.security.config.pin_length;
        if v1.len() != target_len || !enc::is_valid_pin(&v1) {
            set_wizard_error(app, crate::t!("sec-set-pin-invalid", len = target_len));
            cx.notify();
            return;
        }
    } else if v1.chars().count() < 4 {
        set_wizard_error(app, crate::t!("sec-set-pass-short"));
        cx.notify();
        return;
    }
    if v1 != v2 {
        set_wizard_error(app, crate::t!("sec-enc-pass-mismatch"));
        cx.notify();
        return;
    }
    match lock::save_primary_secret(&v1) {
        Ok(()) => {
            app.ext.security.config.lock_enabled = true;
            app.ext.security.config.primary_is_pin = is_pin;
            if is_pin {
                app.ext.security.config.primary_method = LockMethod::Pin;
            } else if app.ext.security.config.primary_method == LockMethod::Pin {
                app.ext.security.config.primary_method = LockMethod::Password;
            }
            save_cfg(app);
            app.ext.security.settings.wizard = None;
            app.toast(ToastKind::Success, crate::t!("sec-set-saved"));
        }
        Err(err) => set_wizard_error(app, err),
    }
    cx.notify();
}

fn pick_picture(_app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let picked = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = picked.await else {
            return;
        };
        let Some(src) = paths.into_iter().next() else {
            return;
        };
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp"))
            .unwrap_or_else(|| "png".to_string());
        let filename = format!("lock_picture.{ext}");
        let Some(dst) = config::picture_path(&filename) else {
            return;
        };
        if let Some(dir) = dst.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::copy(&src, &dst).is_err() {
            let _ = this.update(cx, |app, cx| {
                app.toast(ToastKind::Error, crate::t!("sec-set-pic-copy-failed"));
                cx.notify();
            });
            return;
        }
        let _ = this.update(cx, |app, cx| {
            app.ext.security.settings.wizard = Some(EnrollWizard::Picture {
                image_file: filename,
                first: None,
                current: Vec::new(),
                bounds: None,
                error: None,
            });
            cx.notify();
        });
    })
    .detach();
}

fn confirm_pattern_wizard(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(EnrollWizard::Pattern { first, pad, error }) =
        app.ext.security.settings.wizard.as_mut()
    else {
        return;
    };
    if pad.nodes.len() < enc::PATTERN_MIN_LEN {
        pad.clear();
        *error = Some(crate::t!("sec-err-pattern-min", min = enc::PATTERN_MIN_LEN));
        cx.notify();
        return;
    }
    let attempt = std::mem::take(&mut pad.nodes);
    pad.clear();
    if let Some(prev) = first.take() {
        if prev == attempt {
            match lock::save_pattern_secret(&prev) {
                Ok(()) => {
                    app.ext.security.settings.wizard = None;
                    app.toast(ToastKind::Success, crate::t!("sec-set-saved"));
                }
                Err(e) => *error = Some(e),
            }
        } else {
            *error = Some(crate::t!("sec-set-mismatch-retry"));
        }
    } else {
        *first = Some(attempt);
        *error = None;
    }
    cx.notify();
}

/// Finishes an active settings pattern enrollment swipe when the mouse button is released outside
/// the 3x3 pad bounds.
pub fn finish_pattern_drag(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let dragging = matches!(
        app.ext.security.settings.wizard.as_ref(),
        Some(EnrollWizard::Pattern { pad, .. }) if pad.dragging
    );
    if !dragging {
        return;
    }
    let swiped = if let Some(EnrollWizard::Pattern { pad, .. }) =
        app.ext.security.settings.wizard.as_mut()
    {
        pattern::end_drag(pad)
    } else {
        false
    };
    if swiped {
        confirm_pattern_wizard(app, cx);
    } else {
        cx.notify();
    }
}

fn confirm_arrows_wizard(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(EnrollWizard::Arrows {
        first,
        current,
        error,
    }) = app.ext.security.settings.wizard.as_mut()
    else {
        return;
    };
    if current.len() < enc::ARROWS_MIN_LEN {
        *error = Some(crate::t!("sec-err-arrows-min", min = enc::ARROWS_MIN_LEN));
        cx.notify();
        return;
    }
    if let Some(prev) = first.take() {
        if prev == *current {
            match lock::save_arrows_secret(&prev) {
                Ok(()) => {
                    app.ext.security.settings.wizard = None;
                    app.toast(ToastKind::Success, crate::t!("sec-set-saved"));
                }
                Err(e) => *error = Some(e),
            }
        } else {
            *error = Some(crate::t!("sec-set-mismatch-retry"));
            current.clear();
        }
    } else {
        *first = Some(std::mem::take(current));
        *error = None;
    }
    cx.notify();
}

fn confirm_rhythm_wizard(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(EnrollWizard::Rhythm { first, taps, error }) =
        app.ext.security.settings.wizard.as_mut()
    else {
        return;
    };
    if taps.len() < RHYTHM_MIN_TAPS {
        *error = Some(crate::t!("sec-err-rhythm-min", min = RHYTHM_MIN_TAPS));
        cx.notify();
        return;
    }
    let ivs: Vec<u64> = taps
        .windows(2)
        .map(|w| w[1].duration_since(w[0]).as_millis().max(1) as u64)
        .collect();
    taps.clear();
    if let Some(prev) = first.take() {
        let exp = match enc::normalize_rhythm(&prev) {
            Ok(v) => v,
            Err(e) => {
                *error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        if enc::verify_rhythm_ratios(&exp, &ivs, enc::RHYTHM_RATIO_TOLERANCE) {
            match lock::save_rhythm_secret(&prev) {
                Ok(()) => {
                    app.ext.security.settings.wizard = None;
                    app.toast(ToastKind::Success, crate::t!("sec-set-saved"));
                }
                Err(e) => *error = Some(e),
            }
        } else {
            *error = Some(crate::t!("sec-set-mismatch-retry"));
        }
    } else {
        *first = Some(ivs);
        *error = None;
    }
    cx.notify();
}

/// Captures keyboard input while a non-text enrollment wizard (Arrows, Rhythm, Pattern, Picture)
/// is active inside Settings -> Security & Privacy.
pub fn handle_key(app: &mut RustdianApp, ev: &KeyDownEvent, cx: &mut Context<RustdianApp>) -> bool {
    if !app.settings.open {
        return false;
    }
    let mods = ev.keystroke.modifiers;
    let no_mods = !(mods.control || mods.alt || mods.platform);
    let key = ev.keystroke.key.as_str();

    match app.ext.security.settings.wizard.as_mut() {
        Some(EnrollWizard::Arrows { current, error, .. }) => {
            if !no_mods {
                return false;
            }
            let dir = match key {
                "up" | "w" if !ev.is_held => Some(ArrowDir::Up),
                "down" | "s" if !ev.is_held => Some(ArrowDir::Down),
                "left" | "a" if !ev.is_held => Some(ArrowDir::Left),
                "right" | "d" if !ev.is_held => Some(ArrowDir::Right),
                _ => None,
            };
            if let Some(d) = dir {
                if current.len() < enc::ARROWS_MAX_LEN {
                    current.push(d);
                }
                *error = None;
                cx.notify();
                return true;
            }
            match key {
                "up" | "down" | "left" | "right" | "w" | "a" | "s" | "d" => true,
                "backspace" => {
                    current.pop();
                    *error = None;
                    cx.notify();
                    true
                }
                "enter" if !ev.is_held => {
                    confirm_arrows_wizard(app, cx);
                    true
                }
                "escape" => {
                    if !current.is_empty() {
                        current.clear();
                        *error = None;
                    } else {
                        app.ext.security.settings.wizard = None;
                    }
                    cx.notify();
                    true
                }
                _ => false,
            }
        }
        Some(EnrollWizard::Rhythm { taps, error, .. }) => {
            if !no_mods {
                return false;
            }
            match key {
                "space" | " " => {
                    if !ev.is_held {
                        if taps.len() >= RHYTHM_MAX_TAPS {
                            taps.clear();
                        }
                        taps.push(Instant::now());
                        *error = None;
                        cx.notify();
                    }
                    true
                }
                "backspace" => {
                    taps.clear();
                    *error = None;
                    cx.notify();
                    true
                }
                "enter" if !ev.is_held => {
                    confirm_rhythm_wizard(app, cx);
                    true
                }
                "escape" => {
                    if !taps.is_empty() {
                        taps.clear();
                        *error = None;
                    } else {
                        app.ext.security.settings.wizard = None;
                    }
                    cx.notify();
                    true
                }
                _ => false,
            }
        }
        Some(EnrollWizard::Pattern { pad, error, .. }) => {
            if !no_mods {
                return false;
            }
            match key {
                "backspace" => {
                    pad.clear();
                    *error = None;
                    cx.notify();
                    true
                }
                "enter" if !ev.is_held => {
                    confirm_pattern_wizard(app, cx);
                    true
                }
                "escape" => {
                    if !pad.nodes.is_empty() {
                        pad.clear();
                        *error = None;
                    } else {
                        app.ext.security.settings.wizard = None;
                    }
                    cx.notify();
                    true
                }
                _ => false,
            }
        }
        Some(EnrollWizard::Picture { current, error, .. }) => {
            if !no_mods {
                return false;
            }
            match key {
                "backspace" => {
                    current.pop();
                    *error = None;
                    cx.notify();
                    true
                }
                "escape" => {
                    app.ext.security.settings.wizard = None;
                    cx.notify();
                    true
                }
                _ => false,
            }
        }
        Some(EnrollWizard::Primary { .. }) | None => false,
    }
}

fn set_wizard_error(app: &mut RustdianApp, msg: String) {
    match app.ext.security.settings.wizard.as_mut() {
        Some(EnrollWizard::Primary { error, .. })
        | Some(EnrollWizard::Pattern { error, .. })
        | Some(EnrollWizard::Picture { error, .. })
        | Some(EnrollWizard::Arrows { error, .. })
        | Some(EnrollWizard::Rhythm { error, .. }) => *error = Some(msg),
        None => {}
    }
}

pub fn render_settings_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let cfg = app.ext.security.config.clone();
    let cred = lock::load_lock_cred();
    let has_primary = lock::has_any_lock_secret(&cred);

    let mut page = div().flex().flex_col().gap(px(18.0)).w_full().pb(px(16.0));
    let method_count = lock::available_methods(&cfg, &cred).len();

    // ---- Top Semantic Protection Status Banner ----
    let (bn_bg, bn_border, bn_fg, bn_text) = if cfg.lock_enabled && has_primary {
        (
            t.ok_soft,
            gpui::Rgba { a: 0.36, ..t.ok },
            t.ok,
            crate::t!("sec-status-protected", count = method_count),
        )
    } else {
        (
            t.warn_soft,
            gpui::Rgba { a: 0.36, ..t.warn },
            t.warn,
            crate::t!("sec-status-unprotected"),
        )
    };
    let me_bn = cx.entity();
    let banner = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .w_full()
        .px(px(14.0))
        .py(px(11.0))
        .rounded(px(RADIUS_M))
        .bg(bn_bg)
        .border_1()
        .border_color(bn_border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded(px(8.0))
                        .bg(t.elevated)
                        .child(icon("shield", 16.0, bn_fg)),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(bn_fg)
                        .child(SharedString::from(bn_text)),
                ),
        )
        .child(if cfg.lock_enabled && has_primary {
            button(
                &t,
                &crate::t!("sec-set-btn-lock-now"),
                ButtonKind::Primary,
                Some("shield"),
                move |_, _, cx| me_bn.update(cx, lock::lock_now),
            )
        } else {
            button(
                &t,
                &crate::t!("sec-set-btn-set-pin"),
                ButtonKind::Primary,
                Some("hash"),
                move |_, _, cx| me_bn.update(cx, |app, cx| open_primary_wizard(app, true, cx)),
            )
        });
    page = page.child(banner);

    // ---- Section 1: App Lock ----
    page = page.child(section_title_icon(
        &t,
        Some("shield"),
        &crate::t!("sec-set-lock-section"),
    ));

    let mut lock_card = setting_card(&t);

    // Master toggle
    let me_tgl = cx.entity();
    lock_card = lock_card.child(form_row(
        &t,
        &crate::t!("sec-set-lock-enable"),
        &crate::t!("sec-set-lock-enable-desc"),
        div()
            .id("sec-lock-toggle")
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                me_tgl.update(cx, |app, cx| {
                    if !app.ext.security.config.lock_enabled
                        && !lock::has_any_lock_secret(&lock::load_lock_cred())
                    {
                        open_primary_wizard(
                            app,
                            app.ext.security.config.primary_method == LockMethod::Pin,
                            cx,
                        );
                        return;
                    }
                    app.ext.security.config.lock_enabled = !app.ext.security.config.lock_enabled;
                    save_cfg(app);
                    cx.notify();
                });
            })
            .child(toggle_view(&t, cfg.lock_enabled)),
        false,
    ));

    // Primary secrets row with semantic status badge
    let me_pin = cx.entity();
    let me_pw = cx.entity();
    let actions = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(if has_primary {
            badge(&t, &crate::t!("sec-badge-ready"), BadgeKind::Ok)
        } else {
            badge(&t, &crate::t!("sec-badge-missing"), BadgeKind::Warn)
        })
        .child(button(
            &t,
            &crate::t!("sec-set-btn-set-pin"),
            ButtonKind::Secondary,
            Some("hash"),
            move |_, _, cx| me_pin.update(cx, |app, cx| open_primary_wizard(app, true, cx)),
        ))
        .child(button(
            &t,
            &crate::t!("sec-set-btn-set-pass"),
            ButtonKind::Secondary,
            Some("keyboard"),
            move |_, _, cx| me_pw.update(cx, |app, cx| open_primary_wizard(app, false, cx)),
        ));
    lock_card = lock_card.child(form_row(
        &t,
        &crate::t!("sec-set-primary-secret"),
        &if has_primary {
            crate::t!("sec-set-primary-ready")
        } else {
            crate::t!("sec-set-primary-missing")
        },
        actions,
        false,
    ));

    // PIN length segmented bar
    let pin_opts = [
        crate::t!("sec-err-pin-digits", len = 4),
        crate::t!("sec-err-pin-digits", len = 6),
    ];
    let pin_idx = usize::from(cfg.pin_length == 6);
    let me_plen = cx.entity();
    lock_card = lock_card.child(form_row(
        &t,
        &crate::t!("sec-set-pin-len"),
        &crate::t!("sec-set-pin-len-desc"),
        segmented(
            &t,
            &pin_opts,
            pin_idx,
            std::rc::Rc::new(move |idx, _, cx| {
                let len = if *idx == 1 { 6 } else { 4 };
                me_plen.update(cx, |app, cx| {
                    app.ext.security.config.pin_length = len;
                    save_cfg(app);
                    cx.notify();
                });
            }),
        ),
        false,
    ));

    // Default unlock method recessed grid panel
    let mut method_grid = option_rail(&t).w_full();
    for m in LockMethod::ALL {
        let selected = cfg.primary_method == m;
        let me = cx.entity();
        method_grid = method_grid.child(
            rail_option(
                &t,
                Some(m.icon_name()),
                &m.label(),
                selected,
                move |_, _, cx| {
                    me.update(cx, |app, cx| {
                        app.ext.security.config.primary_method = m;
                        save_cfg(app);
                        cx.notify();
                    });
                },
            )
            .id(SharedString::from(format!("def-method-{m:?}"))),
        );
    }
    lock_card = lock_card.child(form_row_with_extra(
        &t,
        &crate::t!("sec-set-default-method"),
        &crate::t!("sec-set-default-method-desc"),
        div(),
        method_grid,
        false,
    ));

    // Fun unlock methods as 2x2 semantic colored tile cards
    type TileAction = fn(&mut RustdianApp, &mut Context<RustdianApp>);
    let fun_tile = |id: &'static str,
                    ic: &'static str,
                    title: String,
                    enrolled: bool,
                    tint_bg: gpui::Rgba,
                    tint_fg: gpui::Rgba,
                    on_click: TileAction,
                    cx: &mut Context<RustdianApp>| {
        let me = cx.entity();
        div()
            .id(id)
            .flex()
            .flex_1()
            .min_w(px(220.0))
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .p(px(11.0))
            .rounded(px(10.0))
            .bg(t.elevated)
            .border_1()
            .border_color(if enrolled { t.ok } else { t.border_default })
            .shadow(t.shadow_control())
            .cursor_pointer()
            .hover(|s| s.border_color(t.ac_line).bg(t.hover))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                me.update(cx, on_click);
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(34.0))
                            .rounded(px(8.0))
                            .bg(tint_bg)
                            .child(icon(ic, 17.0, tint_fg)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.tx)
                                    .child(SharedString::from(title)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(if enrolled { t.ok } else { t.tx3 })
                                    .child(SharedString::from(if enrolled {
                                        crate::t!("sec-state-enrolled")
                                    } else {
                                        crate::t!("sec-state-tap-enroll")
                                    })),
                            ),
                    ),
            )
            .child(if enrolled {
                icon("check", 15.0, t.ok)
            } else {
                icon("chevron-right", 14.0, t.tx3)
            })
    };

    let fun_grid = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .w_full()
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .w_full()
                .child(fun_tile(
                    "tile-pattern",
                    "table",
                    crate::t!("sec-set-enroll-pattern"),
                    !cred.pattern_hash.is_empty(),
                    t.ac_soft,
                    t.ac,
                    |app, cx| {
                        app.ext.security.settings.wizard = Some(EnrollWizard::Pattern {
                            first: None,
                            pad: PatternPadState::default(),
                            error: None,
                        });
                        super::focus_handle_soon(cx, app.focus.clone());
                        cx.notify();
                    },
                    cx,
                ))
                .child(fun_tile(
                    "tile-picture",
                    "photo",
                    crate::t!("sec-set-enroll-pic"),
                    !cfg.picture_file.is_empty(),
                    t.ok_soft,
                    t.ok,
                    pick_picture,
                    cx,
                )),
        )
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .w_full()
                .child(fun_tile(
                    "tile-arrows",
                    "arrows-sort",
                    crate::t!("sec-set-enroll-arrows"),
                    !cred.arrows_hash.is_empty(),
                    t.warn_soft,
                    t.warn,
                    |app, cx| {
                        app.ext.security.settings.wizard = Some(EnrollWizard::Arrows {
                            first: None,
                            current: Vec::new(),
                            error: None,
                        });
                        super::focus_handle_soon(cx, app.focus.clone());
                        cx.notify();
                    },
                    cx,
                ))
                .child(fun_tile(
                    "tile-rhythm",
                    "bolt",
                    crate::t!("sec-set-enroll-rhythm"),
                    !cred.rhythm_hash.is_empty(),
                    t.danger_soft,
                    t.danger,
                    |app, cx| {
                        app.ext.security.settings.wizard = Some(EnrollWizard::Rhythm {
                            first: None,
                            taps: Vec::new(),
                            error: None,
                        });
                        super::focus_handle_soon(cx, app.focus.clone());
                        cx.notify();
                    },
                    cx,
                )),
        );

    lock_card = lock_card.child(form_row_with_extra(
        &t,
        &crate::t!("sec-set-fun-methods"),
        &crate::t!("sec-set-fun-methods-desc"),
        div(),
        fun_grid,
        false,
    ));

    // Cover style mini preview cards
    let cover_preview_card = |id: &'static str,
                              style: CoverStyle,
                              label_key: &'static str,
                              selected: bool,
                              cx: &mut Context<RustdianApp>| {
        let me = cx.entity();
        let preview = if style == CoverStyle::Card {
            div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .h(px(52.0))
                .rounded(px(6.0))
                .bg(t.input_bg)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(4.0))
                        .w(px(54.0))
                        .h(px(36.0))
                        .rounded(px(6.0))
                        .bg(t.elevated)
                        .border_1()
                        .border_color(t.border_default)
                        .child(icon("shield", 11.0, t.ac))
                        .child(
                            div()
                                .flex()
                                .gap(px(3.0))
                                .child(div().size(px(3.5)).rounded_full().bg(t.ac))
                                .child(div().size(px(3.5)).rounded_full().bg(t.ac))
                                .child(div().size(px(3.5)).rounded_full().bg(t.border_default))
                                .child(div().size(px(3.5)).rounded_full().bg(t.border_default)),
                        ),
                )
        } else {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .w_full()
                .h(px(52.0))
                .rounded(px(6.0))
                .bg(t.input_bg)
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::LIGHT)
                        .text_color(t.tx)
                        .child("14:30"),
                )
                .child(
                    div()
                        .w(px(36.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(t.border_default),
                )
        };
        div()
            .id(id)
            .flex()
            .flex_1()
            .flex_col()
            .gap(px(7.0))
            .p(px(9.0))
            .rounded(px(10.0))
            .bg(if selected { t.ac_soft } else { t.elevated })
            .border_1()
            .border_color(if selected { t.ac } else { t.border_default })
            .cursor_pointer()
            .hover(|s| s.border_color(t.ac_line))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                me.update(cx, |app, cx| {
                    app.ext.security.config.cover_style = style;
                    save_cfg(app);
                    cx.notify();
                });
            })
            .child(preview)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if selected { t.ac } else { t.tx2 })
                            .child(SharedString::from(crate::t!(label_key))),
                    )
                    .when(selected, |d| d.child(icon("check", 13.0, t.ac))),
            )
    };
    let cover_grid = div()
        .flex()
        .gap(px(10.0))
        .w_full()
        .child(cover_preview_card(
            "cover-card",
            CoverStyle::Card,
            "sec-set-cover-card",
            cfg.cover_style == CoverStyle::Card,
            cx,
        ))
        .child(cover_preview_card(
            "cover-clock",
            CoverStyle::Clock,
            "sec-set-cover-clock",
            cfg.cover_style == CoverStyle::Clock,
            cx,
        ));
    lock_card = lock_card.child(form_row_with_extra(
        &t,
        &crate::t!("sec-set-cover-style"),
        &crate::t!("sec-set-cover-style-desc"),
        div(),
        cover_grid,
        false,
    ));

    // Idle timeout segmented control
    let idle_vals = [0u32, 1, 5, 15, 30];
    let idle_labels: Vec<String> = idle_vals
        .iter()
        .map(|&m| {
            if m == 0 {
                crate::t!("sec-set-off")
            } else {
                format!("{m}m")
            }
        })
        .collect();
    let idle_sel = idle_vals
        .iter()
        .position(|&m| m == cfg.idle_timeout_mins)
        .unwrap_or(0);
    let me_idle = cx.entity();
    lock_card = lock_card.child(form_row(
        &t,
        &crate::t!("sec-set-idle-timeout"),
        &crate::t!("sec-set-idle-timeout-desc"),
        segmented(
            &t,
            &idle_labels,
            idle_sel,
            std::rc::Rc::new(move |idx, _, cx| {
                let mins = idle_vals.get(*idx).copied().unwrap_or(0);
                me_idle.update(cx, |app, cx| {
                    app.ext.security.config.idle_timeout_mins = mins;
                    save_cfg(app);
                    cx.notify();
                });
            }),
        ),
        false,
    ));

    // Blur timeout segmented control
    let blur_vals = [0u32, 15, 60, 300];
    let blur_labels: Vec<String> = blur_vals
        .iter()
        .map(|&s| {
            if s == 0 {
                crate::t!("sec-set-off")
            } else if s < 60 {
                format!("{s}s")
            } else {
                format!("{}m", s / 60)
            }
        })
        .collect();
    let blur_sel = blur_vals
        .iter()
        .position(|&s| s == cfg.blur_timeout_secs)
        .unwrap_or(0);
    let me_blur = cx.entity();
    lock_card = lock_card.child(form_row(
        &t,
        &crate::t!("sec-set-blur-timeout"),
        &crate::t!("sec-set-blur-timeout-desc"),
        segmented(
            &t,
            &blur_labels,
            blur_sel,
            std::rc::Rc::new(move |idx, _, cx| {
                let secs = blur_vals.get(*idx).copied().unwrap_or(0);
                me_blur.update(cx, |app, cx| {
                    app.ext.security.config.blur_timeout_secs = secs;
                    save_cfg(app);
                    cx.notify();
                });
            }),
        ),
        false,
    ));

    // Booleans: startup, sleep, biometric, remote QR
    let bool_rows: [(&str, &str, &str, bool); 4] = [
        (
            "startup",
            "sec-set-lock-startup",
            "sec-set-lock-startup-desc",
            cfg.lock_on_startup,
        ),
        (
            "sleep",
            "sec-set-lock-sleep",
            "sec-set-lock-sleep-desc",
            cfg.lock_on_sleep,
        ),
        (
            "bio",
            "sec-set-allow-bio",
            "sec-set-allow-bio-desc",
            cfg.allow_biometric,
        ),
        (
            "qr",
            "sec-set-allow-qr",
            "sec-set-allow-qr-desc",
            cfg.allow_remote_qr,
        ),
    ];
    for (idx, (id, title_k, desc_k, on)) in bool_rows.into_iter().enumerate() {
        let me = cx.entity();
        let is_last = idx + 1 == bool_rows.len();
        lock_card = lock_card.child(form_row(
            &t,
            &crate::t!(title_k),
            &crate::t!(desc_k),
            div()
                .id(SharedString::from(format!("sec-opt-{id}")))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    me.update(cx, |app, cx| {
                        let c = &mut app.ext.security.config;
                        match id {
                            "startup" => c.lock_on_startup = !c.lock_on_startup,
                            "sleep" => c.lock_on_sleep = !c.lock_on_sleep,
                            "bio" => c.allow_biometric = !c.allow_biometric,
                            "qr" => c.allow_remote_qr = !c.allow_remote_qr,
                            _ => {}
                        }
                        save_cfg(app);
                        cx.notify();
                    });
                })
                .child(toggle_view(&t, on)),
            is_last,
        ));
    }

    page = page.child(lock_card);

    // ---- Section 2: Content Block Encryption ----
    page = page.child(section_title_icon(
        &t,
        Some("shield"),
        &crate::t!("sec-set-enc-section"),
    ));

    let mut enc_card = setting_card(&t);
    let cache_vals = [0u32, 5, 15, 30];
    let cache_labels: Vec<String> = cache_vals
        .iter()
        .map(|&m| {
            if m == 0 {
                crate::t!("sec-set-enc-cache-off")
            } else {
                format!("{m}m")
            }
        })
        .collect();
    let cache_sel = cache_vals
        .iter()
        .position(|&m| m == cfg.enc_cache_mins)
        .unwrap_or(2);
    let me_cache = cx.entity();
    enc_card = enc_card.child(form_row(
        &t,
        &crate::t!("sec-set-enc-cache"),
        &crate::t!("sec-set-enc-cache-desc"),
        segmented(
            &t,
            &cache_labels,
            cache_sel,
            std::rc::Rc::new(move |idx, _, cx| {
                let mins = cache_vals.get(*idx).copied().unwrap_or(15);
                me_cache.update(cx, |app, cx| {
                    app.ext.security.config.enc_cache_mins = mins;
                    save_cfg(app);
                    cx.notify();
                });
            }),
        ),
        false,
    ));

    let me_kc = cx.entity();
    enc_card = enc_card.child(form_row(
        &t,
        &crate::t!("sec-set-enc-keychain"),
        &crate::t!("sec-set-enc-keychain-desc"),
        div()
            .id("sec-enc-kc-toggle")
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                me_kc.update(cx, |app, cx| {
                    let next = !app.ext.security.config.enc_use_keychain;
                    app.ext.security.config.enc_use_keychain = next;
                    if !next {
                        let _ = platform::secret_store_delete(super::enc::KEYCHAIN_BLOCK_PASS_KEY);
                    }
                    save_cfg(app);
                    cx.notify();
                });
            })
            .child(toggle_view(&t, cfg.enc_use_keychain)),
        false,
    ));

    let me_relock = cx.entity();
    enc_card = enc_card.child(form_row(
        &t,
        &crate::t!("sec-set-enc-lock-all"),
        &crate::t!("sec-set-enc-lock-all-desc"),
        crate::ui::widgets::controls::button(
            &t,
            &crate::t!("sec-set-enc-lock-all-btn"),
            ButtonKind::Secondary,
            Some("shield"),
            move |_, _, cx| {
                me_relock.update(cx, |app, cx| {
                    app.ext.security.enc.lock_all();
                    app.toast(ToastKind::Info, crate::t!("sec-set-enc-locked-toast"));
                    cx.notify();
                });
            },
        ),
        true,
    ));

    page = page.child(enc_card);

    if has_primary {
        let me_rm = cx.entity();
        page = page
            .child(section_title_icon(
                &t,
                Some("alert-triangle"),
                &crate::t!("sync-danger-zone"),
            ))
            .child(
                setting_card(&t)
                    .border_color(t.danger_soft)
                    .py(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(icon_badge_box(
                                        &t,
                                        "alert-triangle",
                                        BadgeKind::Danger,
                                        32.0,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_1()
                                            .min_w_0()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_size(px(13.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(t.tx)
                                                    .child(SharedString::from(crate::t!(
                                                        "sec-set-clear-lock"
                                                    ))),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .line_height(px(17.0))
                                                    .text_color(t.tx3)
                                                    .child(SharedString::from(crate::t!(
                                                        "sec-set-clear-lock-desc"
                                                    ))),
                                            ),
                                    ),
                            )
                            .child(button(
                                &t,
                                &crate::t!("sec-set-clear-lock-btn"),
                                ButtonKind::Danger,
                                Some("trash"),
                                move |_, _, cx| {
                                    me_rm.update(cx, |app, cx| {
                                        if let Err(err) = lock::clear_all_lock_secrets() {
                                            app.toast(ToastKind::Error, err);
                                        } else {
                                            app.ext.security.config.lock_enabled = false;
                                            app.ext.security.config.picture_file.clear();
                                            save_cfg(app);
                                            app.toast(
                                                ToastKind::Info,
                                                crate::t!("sec-set-cleared"),
                                            );
                                        }
                                        cx.notify();
                                    });
                                },
                            )),
                    ),
            );
    }

    page.into_any_element()
}

/// Centred SSOT modal for enrolling a lock-screen credential (PIN, passphrase, pattern,
/// picture points, arrows, or tap rhythm). Rendered over the settings dialog by `settings.rs`.
pub fn render_wizard_modal(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Option<AnyElement> {
    let t = app.theme;
    let wiz = app.ext.security.settings.wizard.as_ref()?;
    let me_cancel = cx.entity();
    let me_close = cx.entity();
    let mut body = div().flex().flex_col().gap(px(12.0)).w_full();
    let mut left_actions = div().flex().items_center().gap(px(6.0));
    let mut right_actions = div().flex().items_center().gap(px(8.0));

    let (title, width) =
        match wiz {
            EnrollWizard::Primary {
                is_pin,
                input1,
                input2,
                error,
                ..
            } => {
                let me_ok = cx.entity();
                body = body.child(input1.clone()).child(input2.clone());
                if let Some(msg) = error {
                    body = body.child(callout_banner(&t, "alert-triangle", msg, BadgeKind::Danger));
                }
                right_actions = right_actions
                    .child(button(
                        &t,
                        &crate::t!("common-cancel"),
                        ButtonKind::Secondary,
                        None,
                        move |_, _, cx| {
                            me_cancel.update(cx, |app, cx| {
                                app.ext.security.settings.wizard = None;
                                cx.notify();
                            });
                        },
                    ))
                    .child(button(
                        &t,
                        &crate::t!("sec-set-save"),
                        ButtonKind::Primary,
                        Some("check"),
                        move |_, _, cx| me_ok.update(cx, confirm_primary),
                    ));
                let title = if *is_pin {
                    crate::t!("sec-set-btn-set-pin")
                } else {
                    crate::t!("sec-set-btn-set-pass")
                };
                (title, 420.0)
            }
            EnrollWizard::Pattern { first, pad, error } => {
                let spec = PatternPadSpec::ENROLL;
                let pad_el = pattern::render_pattern_pad(
                    "enroll-pattern-pad",
                    &t,
                    spec,
                    pad,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        let Some(EnrollWizard::Pattern { pad, error, .. }) =
                            this.ext.security.settings.wizard.as_mut()
                        else {
                            return;
                        };
                        let Some((lx, ly)) = pattern::to_local(&pad.bounds, ev.position) else {
                            return;
                        };
                        pattern::begin_drag(pad, spec, lx, ly);
                        *error = None;
                        cx.notify();
                    }),
                    cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                        let dragging = matches!(
                            this.ext.security.settings.wizard.as_ref(),
                            Some(EnrollWizard::Pattern { pad, .. }) if pad.dragging
                        );
                        if !dragging {
                            return;
                        }
                        if ev.pressed_button != Some(MouseButton::Left) {
                            let swiped = if let Some(EnrollWizard::Pattern { pad, .. }) =
                                this.ext.security.settings.wizard.as_mut()
                            {
                                pattern::end_drag(pad)
                            } else {
                                false
                            };
                            if swiped {
                                confirm_pattern_wizard(this, cx);
                            } else {
                                cx.notify();
                            }
                            return;
                        }
                        if let Some(EnrollWizard::Pattern { pad, .. }) =
                            this.ext.security.settings.wizard.as_mut()
                            && let Some((lx, ly)) = pattern::to_local(&pad.bounds, ev.position)
                            && pattern::move_drag(pad, spec, lx, ly)
                        {
                            cx.notify();
                        }
                    }),
                    cx.listener(|this, _: &MouseUpEvent, _, cx| {
                        let swiped = if let Some(EnrollWizard::Pattern { pad, .. }) =
                            this.ext.security.settings.wizard.as_mut()
                        {
                            pattern::end_drag(pad)
                        } else {
                            false
                        };
                        if swiped {
                            confirm_pattern_wizard(this, cx);
                        } else {
                            cx.notify();
                        }
                    }),
                );
                let me_clr = cx.entity();
                let me_ok = cx.entity();
                body =
                    body.child(div().text_size(px(12.5)).text_color(t.tx2).child(
                        SharedString::from(if first.is_none() {
                            crate::t!("sec-set-pattern-step1")
                        } else {
                            crate::t!("sec-set-pattern-step2")
                        }),
                    ))
                    .child(div().flex().justify_center().py(px(6.0)).child(pad_el));
                if let Some(msg) = error {
                    body = body.child(callout_banner(&t, "alert-triangle", msg, BadgeKind::Danger));
                }
                left_actions = left_actions.child(button(
                    &t,
                    &crate::t!("sec-lock-clear"),
                    ButtonKind::Ghost,
                    Some("refresh"),
                    move |_, _, cx| {
                        me_clr.update(cx, |app, cx| {
                            if let Some(EnrollWizard::Pattern { pad, error, .. }) =
                                app.ext.security.settings.wizard.as_mut()
                            {
                                pad.clear();
                                *error = None;
                            }
                            cx.notify();
                        });
                    },
                ));
                right_actions = right_actions
                    .child(button(
                        &t,
                        &crate::t!("common-cancel"),
                        ButtonKind::Secondary,
                        None,
                        move |_, _, cx| {
                            me_cancel.update(cx, |app, cx| {
                                app.ext.security.settings.wizard = None;
                                cx.notify();
                            });
                        },
                    ))
                    .child(button(
                        &t,
                        &crate::t!("sec-set-confirm"),
                        ButtonKind::Primary,
                        Some("check"),
                        move |_, _, cx| {
                            me_ok.update(cx, confirm_pattern_wizard);
                        },
                    ));
                (crate::t!("sec-set-enroll-pattern"), 420.0)
            }
            EnrollWizard::Picture {
                image_file,
                first,
                current,
                error,
                ..
            } => {
                let frame_w = 396.0_f32;
                let frame_h = 236.0_f32;
                let path = config::picture_path(image_file)?;
                let (ox, oy, rw, rh) = lock::image_fit_rect(&path, frame_w, frame_h);
                let me_bounds = cx.entity();
                let mut stage = div()
                    .id("enr-pic-stage")
                    .relative()
                    .w(px(frame_w))
                    .h(px(frame_h))
                    .rounded(px(RADIUS_M))
                    .overflow_hidden()
                    .border_1()
                    .border_color(t.border_default)
                    .bg(t.panel)
                    .cursor_pointer()
                    .child(img(path).size_full().object_fit(ObjectFit::Contain))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            let Some(EnrollWizard::Picture {
                                image_file,
                                first,
                                current,
                                bounds: Some(b),
                                error,
                            }) = this.ext.security.settings.wizard.as_mut()
                            else {
                                return;
                            };
                            let local_x = f32::from(ev.position.x - b.origin.x) - ox;
                            let local_y = f32::from(ev.position.y - b.origin.y) - oy;
                            if local_x < 0.0 || local_y < 0.0 || local_x > rw || local_y > rh {
                                return;
                            }
                            current.push(ClickPoint::clamped(local_x / rw, local_y / rh));
                            *error = None;
                            if current.len() >= PIC_POINTS_LEN {
                                if let Some(prev) = first.take() {
                                    if enc::verify_pic_points(&prev, current, enc::PIC_TOLERANCE) {
                                        let file = image_file.clone();
                                        match lock::save_picture_secret(&prev) {
                                            Ok(()) => {
                                                this.ext.security.config.picture_file = file;
                                                save_cfg(this);
                                                this.ext.security.settings.wizard = None;
                                                this.toast(
                                                    ToastKind::Success,
                                                    crate::t!("sec-set-saved"),
                                                );
                                            }
                                            Err(e) => *error = Some(e),
                                        }
                                    } else {
                                        *error = Some(crate::t!("sec-set-mismatch-retry"));
                                        current.clear();
                                    }
                                } else {
                                    *first = Some(std::mem::take(current));
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .child(
                        gpui::canvas(
                            move |bounds, _, cx| {
                                me_bounds.update(cx, |app, _| {
                                    if let Some(EnrollWizard::Picture { bounds: slot, .. }) =
                                        app.ext.security.settings.wizard.as_mut()
                                    {
                                        *slot = Some(bounds);
                                    }
                                });
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    );
                for (i, pt) in current.iter().enumerate() {
                    stage = stage.child(
                        div()
                            .absolute()
                            .left(px(ox + pt.x * rw - 11.0))
                            .top(px(oy + pt.y * rh - 11.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.0))
                            .rounded(px(11.0))
                            .border_2()
                            .border_color(t.ac)
                            .bg(t.ac_soft)
                            .text_size(px(10.0))
                            .text_color(t.tx)
                            .child(SharedString::from((i + 1).to_string())),
                    );
                }
                let me_clr = cx.entity();
                body =
                    body.child(div().text_size(px(12.5)).text_color(t.tx2).child(
                        SharedString::from(if first.is_none() {
                            crate::t!("sec-set-pic-step1")
                        } else {
                            crate::t!("sec-set-pic-step2")
                        }),
                    ))
                    .child(div().flex().justify_center().child(stage));
                if let Some(msg) = error {
                    body = body.child(callout_banner(&t, "alert-triangle", msg, BadgeKind::Danger));
                }
                left_actions = left_actions.child(button(
                    &t,
                    &crate::t!("sec-lock-clear"),
                    ButtonKind::Ghost,
                    Some("refresh"),
                    move |_, _, cx| {
                        me_clr.update(cx, |app, cx| {
                            if let Some(EnrollWizard::Picture { current, error, .. }) =
                                app.ext.security.settings.wizard.as_mut()
                            {
                                current.clear();
                                *error = None;
                            }
                            cx.notify();
                        });
                    },
                ));
                right_actions = right_actions.child(button(
                    &t,
                    &crate::t!("common-cancel"),
                    ButtonKind::Secondary,
                    None,
                    move |_, _, cx| {
                        me_cancel.update(cx, |app, cx| {
                            app.ext.security.settings.wizard = None;
                            cx.notify();
                        });
                    },
                ));
                (crate::t!("sec-set-enroll-pic"), 452.0)
            }
            EnrollWizard::Arrows {
                first,
                current,
                error,
            } => {
                let mut dots = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .min_h(px(20.0));
                for _ in current {
                    dots = dots.child(div().size(px(10.0)).rounded_full().bg(t.ac));
                }
                let btn = |d: ArrowDir, id: &'static str, cx: &mut Context<RustdianApp>| {
                    div()
                        .id(id)
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.0))
                        .rounded(px(RADIUS_M))
                        .bg(t.elevated)
                        .border_1()
                        .border_b_2()
                        .border_color(t.border_default)
                        .shadow(t.shadow_control())
                        .hover(|s| s.bg(t.ac_soft).border_color(t.ac_line).text_color(t.ac))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.tx)
                        .cursor_pointer()
                        .child(SharedString::from(d.symbol()))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(EnrollWizard::Arrows { current, error, .. }) =
                                    this.ext.security.settings.wizard.as_mut()
                                {
                                    if current.len() < enc::ARROWS_MAX_LEN {
                                        current.push(d);
                                    }
                                    *error = None;
                                }
                                cx.notify();
                            }),
                        )
                };
                let dpad = div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .py(px(6.0))
                    .child(btn(ArrowDir::Up, "enr-arr-u", cx))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(btn(ArrowDir::Left, "enr-arr-l", cx))
                            .child(btn(ArrowDir::Down, "enr-arr-d", cx))
                            .child(btn(ArrowDir::Right, "enr-arr-r", cx)),
                    );
                let me_clr = cx.entity();
                let me_ok = cx.entity();
                body =
                    body.child(div().text_size(px(12.5)).text_color(t.tx2).child(
                        SharedString::from(if first.is_none() {
                            crate::t!("sec-set-arrows-step1")
                        } else {
                            crate::t!("sec-set-arrows-step2")
                        }),
                    ))
                    .child(dots)
                    .child(dpad);
                if let Some(msg) = error {
                    body = body.child(callout_banner(&t, "alert-triangle", msg, BadgeKind::Danger));
                }
                left_actions = left_actions.child(button(
                    &t,
                    &crate::t!("sec-lock-clear"),
                    ButtonKind::Ghost,
                    Some("refresh"),
                    move |_, _, cx| {
                        me_clr.update(cx, |app, cx| {
                            if let Some(EnrollWizard::Arrows { current, error, .. }) =
                                app.ext.security.settings.wizard.as_mut()
                            {
                                current.clear();
                                *error = None;
                            }
                            cx.notify();
                        });
                    },
                ));
                right_actions = right_actions
                    .child(button(
                        &t,
                        &crate::t!("common-cancel"),
                        ButtonKind::Secondary,
                        None,
                        move |_, _, cx| {
                            me_cancel.update(cx, |app, cx| {
                                app.ext.security.settings.wizard = None;
                                cx.notify();
                            });
                        },
                    ))
                    .child(button(
                        &t,
                        &crate::t!("sec-set-confirm"),
                        ButtonKind::Primary,
                        Some("check"),
                        move |_, _, cx| {
                            me_ok.update(cx, confirm_arrows_wizard);
                        },
                    ));
                (crate::t!("sec-set-enroll-arrows"), 420.0)
            }
            EnrollWizard::Rhythm { first, taps, error } => {
                let mut dots = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .min_h(px(20.0));
                for _ in taps {
                    dots = dots.child(div().size(px(9.0)).rounded(px(4.5)).bg(t.ac));
                }
                let me_clr = cx.entity();
                let me_ok = cx.entity();
                body =
                    body.child(div().text_size(px(12.5)).text_color(t.tx2).child(
                        SharedString::from(if first.is_none() {
                            crate::t!("sec-set-rhythm-step1")
                        } else {
                            crate::t!("sec-set-rhythm-step2")
                        }),
                    ))
                    .child(dots)
                    .child(
                        div().flex().justify_center().py(px(6.0)).child(
                            div()
                                .id("enr-rhythm-pad")
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(px(180.0))
                                .h(px(48.0))
                                .rounded(px(RADIUS_M))
                                .bg(t.ac_soft)
                                .border_1()
                                .border_color(t.ac)
                                .cursor_pointer()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.ac)
                                .child(SharedString::from(crate::t!("sec-lock-rhythm-tap")))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        if let Some(EnrollWizard::Rhythm { taps, error, .. }) =
                                            this.ext.security.settings.wizard.as_mut()
                                        {
                                            if taps.len() >= RHYTHM_MAX_TAPS {
                                                taps.clear();
                                            }
                                            taps.push(Instant::now());
                                            *error = None;
                                        }
                                        cx.notify();
                                    }),
                                ),
                        ),
                    );
                if let Some(msg) = error {
                    body = body.child(callout_banner(&t, "alert-triangle", msg, BadgeKind::Danger));
                }
                left_actions = left_actions.child(button(
                    &t,
                    &crate::t!("sec-lock-clear"),
                    ButtonKind::Ghost,
                    Some("refresh"),
                    move |_, _, cx| {
                        me_clr.update(cx, |app, cx| {
                            if let Some(EnrollWizard::Rhythm { taps, error, .. }) =
                                app.ext.security.settings.wizard.as_mut()
                            {
                                taps.clear();
                                *error = None;
                            }
                            cx.notify();
                        });
                    },
                ));
                right_actions = right_actions
                    .child(button(
                        &t,
                        &crate::t!("common-cancel"),
                        ButtonKind::Secondary,
                        None,
                        move |_, _, cx| {
                            me_cancel.update(cx, |app, cx| {
                                app.ext.security.settings.wizard = None;
                                cx.notify();
                            });
                        },
                    ))
                    .child(button(
                        &t,
                        &crate::t!("sec-set-confirm"),
                        ButtonKind::Primary,
                        Some("check"),
                        move |_, _, cx| {
                            me_ok.update(cx, confirm_rhythm_wizard);
                        },
                    ));
                (crate::t!("sec-set-enroll-rhythm"), 420.0)
            }
        };

    let footer_bar = div()
        .flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(left_actions)
        .child(right_actions)
        .into_any_element();

    Some(modal(
        &t,
        &title,
        body,
        vec![footer_bar],
        width,
        move |_, _, cx| {
            me_close.update(cx, |app, cx| {
                app.ext.security.settings.wizard = None;
                cx.notify();
            });
        },
    ))
}

//! Unified security module: Evernote-style app lock screen + `jiyue-enc` content-block encryption.

pub mod config;
pub mod enc;
pub mod lock;
pub mod pattern;
pub mod platform;
pub mod remote;
pub mod settings;

use std::time::Duration;

use gpui::{AnyElement, AppContext, Context, KeyDownEvent};

use crate::ui::ext::{ExtCommand, ExtEvent, PaletteCommand, ToastKind};
use crate::{AppCommand, RustdianApp};

const TICK_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct State {
    pub config: config::SecurityConfig,
    pub lock: lock::LockState,
    pub enc: enc::EncState,
    pub settings: settings::SecuritySettingsUi,
    _tick_task: Option<gpui::Task<()>>,
}

#[derive(Clone, Debug)]
pub enum Command {
    LockApp,
    EncryptSelection,
    LockAllBlocks,
}

/// Shared window-handle helper preferring the active `RustdianApp` window and falling back to
/// any live `RustdianApp` window (avoids Linux blur/focus transition drops).
pub(crate) fn app_window_handle(cx: &gpui::App) -> Option<gpui::AnyWindowHandle> {
    cx.active_window()
        .filter(|h| h.downcast::<RustdianApp>().is_some())
        .or_else(|| {
            cx.windows()
                .into_iter()
                .find(|h| h.downcast::<RustdianApp>().is_some())
        })
}

/// Focuses a `LineInput` on the next frame once its modal/overlay has mounted.
pub(crate) fn focus_input_soon(
    cx: &mut Context<RustdianApp>,
    input: gpui::Entity<crate::ui::widgets::line_input::LineInput>,
) {
    let Some(handle) = app_window_handle(cx) else {
        return;
    };
    cx.spawn(async move |_, cx| {
        let _ = cx.update_window(handle, |_, window, _| {
            window.on_next_frame(move |window, cx| {
                input.update(cx, |i, cx| i.focus(window, cx));
            });
            window.refresh();
        });
    })
    .detach();
}

/// Focuses a raw `FocusHandle` on the next frame (used to pull focus off the editor when locking).
pub(crate) fn focus_handle_soon(cx: &mut Context<RustdianApp>, focus: gpui::FocusHandle) {
    let Some(handle) = app_window_handle(cx) else {
        return;
    };
    cx.spawn(async move |_, cx| {
        let _ = cx.update_window(handle, |_, window, _| {
            window.on_next_frame(move |window, cx| {
                window.focus(&focus, cx);
            });
            window.refresh();
        });
    })
    .detach();
}

pub fn init(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.ext.security.config = config::load();
    if app.ext.security.config.lock_enabled && app.ext.security.config.lock_on_startup {
        if lock::has_any_lock_secret(&lock::load_lock_cred()) {
            lock::lock_now(app, cx);
        } else {
            app.toast(ToastKind::Warn, crate::t!("sec-lock-startup-missing"));
        }
    }
    let task = cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(TICK_INTERVAL).await;
            let alive = this.update(cx, |app, cx| {
                app.ext.security.enc.prune_expired();
                lock::tick(app, cx);
            });
            if alive.is_err() {
                break;
            }
        }
    });
    app.ext.security._tick_task = Some(task);
}

/// Called from the window activation observer (`main.rs`).
pub fn on_window_activation(app: &mut RustdianApp, active: bool, cx: &mut Context<RustdianApp>) {
    if active {
        app.ext.security.lock.blur_since = None;
        app.ext.security.lock.last_activity = std::time::Instant::now();
    } else if app.ext.security.config.lock_enabled && app.ext.security.config.blur_timeout_secs > 0
    {
        app.ext.security.lock.blur_since = Some(std::time::Instant::now());
        // Check immediate lock on blur when timeout is 1s? Wait for tick otherwise.
    }
    let _ = cx;
}

/// Keyboard hook: while locked, eats every global shortcut so nothing leaks behind the cover.
/// Also handles interactive security settings enrollment wizards (arrow keys, tap rhythm, etc.).
pub fn handle_key(app: &mut RustdianApp, ev: &KeyDownEvent, cx: &mut Context<RustdianApp>) -> bool {
    if lock::handle_key(app, ev, cx) {
        return true;
    }
    if settings::handle_key(app, ev, cx) {
        return true;
    }
    if ev.keystroke.key == "escape" && enc::handle_escape(app, cx) {
        return true;
    }
    false
}

/// Overlays: lock screen sits above everything else; encryption modals sit beneath it.
pub fn overlays(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Vec<AnyElement> {
    let mut out = Vec::new();
    if let Some(el) = enc::overlay(app, cx) {
        out.push(el);
    }
    if let Some(el) = lock::overlay(app, cx) {
        out.push(el);
    }
    out
}

pub fn on_event(_app: &mut RustdianApp, _ev: &ExtEvent, _cx: &mut Context<RustdianApp>) {}

pub fn run(app: &mut RustdianApp, cmd: Command, cx: &mut Context<RustdianApp>) {
    match cmd {
        Command::LockApp => lock::lock_now(app, cx),
        Command::EncryptSelection => {
            if !lock::is_locked(app) {
                enc::open_create(app, cx);
            }
        }
        Command::LockAllBlocks => {
            app.ext.security.enc.lock_all();
            app.toast(ToastKind::Info, crate::t!("sec-set-enc-locked-toast"));
            cx.notify();
        }
    }
}

pub fn palette_commands() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            label: "立即锁定霁月", // i18n-allow-cjk: search key; shown via palette
            icon: "shield",
            shortcut: "Ctrl+Shift+L",
            command: AppCommand::Ext(ExtCommand::Security(Command::LockApp)),
        },
        PaletteCommand {
            label: "加密选中文本", // i18n-allow-cjk: search key; shown via palette
            icon: "shield",
            shortcut: "",
            command: AppCommand::Ext(ExtCommand::Security(Command::EncryptSelection)),
        },
        PaletteCommand {
            label: "重新锁定所有加密内容块", // i18n-allow-cjk: search key; shown via palette
            icon: "shield",
            shortcut: "",
            command: AppCommand::Ext(ExtCommand::Security(Command::LockAllBlocks)),
        },
    ]
}

pub fn overlay_open(app: &RustdianApp) -> bool {
    app.ext.security.lock.locked || app.ext.security.enc.modal.is_some()
}

pub fn render_settings_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    settings::render_settings_section(app, cx)
}

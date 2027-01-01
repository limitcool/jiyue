//! Evernote-style full-screen app lock with multiple fun & practical unlock methods:
//! - Numeric PIN (4 or 6 digits, auto-submits when full)
//! - Password / Passphrase
//! - 3x3 Gesture Pattern
//! - Picture Click (Windows Picture Password style: click 3 positions on a custom image)
//! - Arrow-Key Sequence (blind directional code, dots only)
//! - Tap Rhythm (Morse-like spacebar / button rhythm with forgiving tolerance)
//! - Platform Biometric (Windows Hello / macOS Touch ID)
//! - One-time LAN QR Remote Unlock (scan on phone & tap Confirm)
//! - Boss-key minimal big-clock privacy cover

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{
    AnyElement, Bounds, Context, Entity, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels, SharedString, div, img, prelude::*, px,
};
use jiyue_core::config::credentials::{self, LOCK_TABLE, LockCredential};
use jiyue_core::enc::{
    self, ArrowDir, ClickPoint, LockoutState, PIC_POINTS_LEN, PIC_TOLERANCE, RHYTHM_MAX_TAPS,
    RHYTHM_MIN_TAPS, RHYTHM_RATIO_TOLERANCE,
};
use zeroize::Zeroizing;

use super::config::{CoverStyle, LockMethod, SecurityConfig};
use super::pattern::{self, PatternPadSpec, PatternPadState};
use super::platform;
use super::remote::RemoteUnlockSession;
use crate::RustdianApp;
use crate::theme::RADIUS_M;
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{ButtonKind, button};
use crate::ui::widgets::line_input::{LineInput, LineInputEvent};

pub const KEYCHAIN_PIC_POINTS_KEY: &str = "lock_pic_points";
pub const KEYCHAIN_RHYTHM_RATIOS_KEY: &str = "lock_rhythm_ratios";
pub const LOCK_CRED_ID: &str = "default";

const SLEEP_JUMP_SECS: u64 = 120;
const RHYTHM_AUTO_SUBMIT_MS: u64 = 1_200;

pub struct LockState {
    pub locked: bool,
    /// When `CoverStyle::Clock` is active, hides the unlock card until user clicks or presses a key.
    pub cover_peeking_clock: bool,
    pub active_method: LockMethod,
    pub error: Option<String>,
    pub busy: bool,
    pub lockout: LockoutState,

    /// Input buffer for PIN mode (never logged; zeroized on clear).
    pub pin_buf: Zeroizing<String>,
    /// Input entity for Password mode.
    pub password_input: Option<Entity<LineInput>>,
    pub password_sub: Option<gpui::Subscription>,
    /// Interactive 3x3 gesture pattern state (swipe + click).
    pub pattern: PatternPadState,
    /// Clicked normalized coordinates for Picture Click unlock.
    pub pic_clicks: Vec<ClickPoint>,
    /// Last painted pixel bounds of the Picture Click image container (used to normalize clicks).
    pub pic_bounds: Option<Bounds<Pixels>>,
    /// Blind arrow-key sequence buffer.
    pub arrow_seq: Vec<ArrowDir>,
    /// Timestamps of taps for Tap Rhythm unlock.
    pub rhythm_taps: Vec<Instant>,
    /// Active LAN QR unlock session (only alive while on `LockMethod::Qr`).
    pub remote: Option<RemoteUnlockSession>,
    /// Dedicated focus handle that steals focus from the editor while locked.
    pub lock_focus: Option<gpui::FocusHandle>,

    /// Activity & trigger tracking.
    pub last_activity: Instant,
    pub blur_since: Option<Instant>,
    pub last_wall_unix_secs: u64,
}

impl Default for LockState {
    fn default() -> Self {
        Self {
            locked: false,
            cover_peeking_clock: false,
            active_method: LockMethod::Pin,
            error: None,
            busy: false,
            lockout: LockoutState::default(),
            pin_buf: Zeroizing::new(String::new()),
            password_input: None,
            password_sub: None,
            pattern: PatternPadState::default(),
            pic_clicks: Vec::new(),
            pic_bounds: None,
            arrow_seq: Vec::new(),
            rhythm_taps: Vec::new(),
            remote: None,
            lock_focus: None,
            last_activity: Instant::now(),
            blur_since: None,
            last_wall_unix_secs: unix_secs(),
        }
    }
}

impl LockState {
    pub fn reset_inputs(&mut self) {
        self.pin_buf.clear();
        self.pattern.clear();
        self.pic_clicks.clear();
        self.arrow_seq.clear();
        self.rhythm_taps.clear();
        self.error = None;
        self.busy = false;
        self.remote = None;
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load_lock_cred() -> LockCredential {
    credentials::load()
        .value
        .lock
        .get(LOCK_CRED_ID)
        .cloned()
        .unwrap_or_default()
}

pub fn is_locked(app: &RustdianApp) -> bool {
    app.ext.security.lock.locked
}

pub fn touch_activity(app: &mut RustdianApp) {
    if !app.ext.security.lock.locked {
        app.ext.security.lock.last_activity = Instant::now();
    }
}

pub fn focus_handle(app: &RustdianApp) -> Option<gpui::FocusHandle> {
    app.ext.security.lock.lock_focus.clone()
}

pub fn has_any_lock_secret(cred: &LockCredential) -> bool {
    !cred.primary_hash.is_empty()
}

/// Lists unlock methods configured and ready to show on the lock screen.
pub fn available_methods(cfg: &SecurityConfig, cred: &LockCredential) -> Vec<LockMethod> {
    let mut out = Vec::new();
    if !cred.primary_hash.is_empty() {
        if cfg.primary_is_pin {
            out.push(LockMethod::Pin);
        } else {
            out.push(LockMethod::Password);
        }
    }
    if !cred.pattern_hash.is_empty() {
        out.push(LockMethod::Pattern);
    }
    if !cfg.picture_file.is_empty()
        && (!cred.pic_grid_hash.is_empty()
            || platform::secret_store_load(KEYCHAIN_PIC_POINTS_KEY).is_some())
    {
        out.push(LockMethod::Picture);
    }
    if !cred.arrows_hash.is_empty() {
        out.push(LockMethod::Arrows);
    }
    if !cred.rhythm_hash.is_empty()
        || platform::secret_store_load(KEYCHAIN_RHYTHM_RATIOS_KEY).is_some()
    {
        out.push(LockMethod::Rhythm);
    }
    if cfg.allow_remote_qr {
        out.push(LockMethod::Qr);
    }
    out
}

pub fn lock_now(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let cred = load_lock_cred();
    if !app.ext.security.config.lock_enabled || !has_any_lock_secret(&cred) {
        app.toast(
            crate::ui::ext::ToastKind::Warn,
            crate::t!("sec-lock-not-configured"),
        );
        return;
    }
    // Always wipe decrypted content blocks and session keys when locking the app.
    app.ext.security.enc.lock_all();
    let cfg = app.ext.security.config.clone();
    let methods = available_methods(&cfg, &cred);
    let initial = if methods.contains(&cfg.primary_method) {
        cfg.primary_method
    } else {
        methods.first().copied().unwrap_or(LockMethod::Password)
    };

    let theme = app.theme;
    let pw = cx.new(|cx| {
        let mut i = LineInput::new(cx, crate::t!("sec-lock-pass-placeholder"));
        i.set_password(true, cx);
        i.set_theme(theme, cx);
        i
    });
    let sub = cx.subscribe(&pw, |this, _, ev: &LineInputEvent, cx| {
        if matches!(ev, LineInputEvent::Submit(_)) {
            verify_password_input(this, cx);
        }
    });

    let focus_pw = (initial == LockMethod::Password && cfg.cover_style != CoverStyle::Clock)
        .then(|| pw.clone());
    let lock_fh = cx.focus_handle();
    app.want_focus = false;
    let ls = &mut app.ext.security.lock;
    ls.reset_inputs();
    ls.locked = true;
    ls.cover_peeking_clock = cfg.cover_style == CoverStyle::Clock;
    ls.active_method = initial;
    ls.password_input = Some(pw);
    ls.password_sub = Some(sub);
    ls.lock_focus = Some(lock_fh.clone());
    ls.blur_since = None;
    if initial == LockMethod::Qr {
        start_qr_session(app);
    }
    if let Some(input) = focus_pw {
        super::focus_input_soon(cx, input);
    } else {
        super::focus_handle_soon(cx, lock_fh);
    }
    cx.notify();
}

pub fn unlock_success(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let ls = &mut app.ext.security.lock;
    ls.reset_inputs();
    ls.locked = false;
    ls.cover_peeking_clock = false;
    ls.password_input = None;
    ls.password_sub = None;
    ls.lock_focus = None;
    ls.lockout.reset();
    ls.last_activity = Instant::now();
    ls.blur_since = None;
    ls.last_wall_unix_secs = unix_secs();
    cx.notify();
}

fn check_lockout(app: &mut RustdianApp) -> bool {
    let rem = app.ext.security.lock.lockout.remaining_secs(now_ms());
    if rem > 0 {
        app.ext.security.lock.error = Some(crate::t!("sec-lock-cooldown", secs = rem));
        true
    } else {
        false
    }
}

fn record_failure(app: &mut RustdianApp, custom: Option<String>) {
    let rem = app.ext.security.lock.lockout.record_failure(now_ms());
    app.ext.security.lock.error = Some(if rem > 0 {
        crate::t!("sec-lock-cooldown", secs = rem)
    } else {
        custom.unwrap_or_else(|| crate::t!("sec-lock-wrong"))
    });
}

fn start_qr_session(app: &mut RustdianApp) {
    match RemoteUnlockSession::start() {
        Ok(sess) => {
            app.ext.security.lock.remote = Some(sess);
            app.ext.security.lock.error = None;
        }
        Err(msg) => {
            app.ext.security.lock.remote = None;
            app.ext.security.lock.error = Some(msg);
        }
    }
}

fn switch_method(app: &mut RustdianApp, method: LockMethod, cx: &mut Context<RustdianApp>) {
    let ls = &mut app.ext.security.lock;
    ls.active_method = method;
    ls.pin_buf.clear();
    ls.pattern.clear();
    ls.pic_clicks.clear();
    ls.arrow_seq.clear();
    ls.rhythm_taps.clear();
    ls.error = None;
    ls.remote = None;
    if method == LockMethod::Qr {
        start_qr_session(app);
    } else if method == LockMethod::Password
        && let Some(input) = app.ext.security.lock.password_input.clone()
    {
        super::focus_input_soon(cx, input);
    } else if let Some(fh) = app.ext.security.lock.lock_focus.clone() {
        super::focus_handle_soon(cx, fh);
    }
    cx.notify();
}

pub fn verify_password_input(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) {
        cx.notify();
        return;
    }
    let Some(pw) = app
        .ext
        .security
        .lock
        .password_input
        .as_ref()
        .map(|i| Zeroizing::new(i.read(cx).text()))
    else {
        return;
    };
    let cred = load_lock_cred();
    if enc::verify_secret(pw.as_str(), &cred.primary_hash) {
        unlock_success(app, cx);
    } else {
        record_failure(app, None);
        if let Some(input) = app.ext.security.lock.password_input.clone() {
            input.update(cx, |i, cx| i.set_text("", cx));
        }
        cx.notify();
    }
}

fn push_pin_digit(app: &mut RustdianApp, ch: char, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) {
        cx.notify();
        return;
    }
    let target_len = app.ext.security.config.pin_length;
    if app.ext.security.lock.pin_buf.len() >= target_len {
        return;
    }
    app.ext.security.lock.pin_buf.push(ch);
    app.ext.security.lock.error = None;
    if app.ext.security.lock.pin_buf.len() == target_len {
        let attempt = app.ext.security.lock.pin_buf.clone();
        let cred = load_lock_cred();
        if enc::verify_secret(attempt.as_str(), &cred.primary_hash) {
            unlock_success(app, cx);
            return;
        }
        app.ext.security.lock.pin_buf.clear();
        record_failure(app, None);
    }
    cx.notify();
}

fn verify_pattern(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) {
        cx.notify();
        return;
    }
    let encoded = match enc::encode_pattern(&app.ext.security.lock.pattern.nodes) {
        Ok(s) => s,
        Err(err) => {
            app.ext.security.lock.pattern.clear();
            app.ext.security.lock.error = Some(err.to_string());
            cx.notify();
            return;
        }
    };
    let cred = load_lock_cred();
    if enc::verify_secret(&encoded, &cred.pattern_hash) {
        unlock_success(app, cx);
    } else {
        app.ext.security.lock.pattern.clear();
        record_failure(app, None);
        cx.notify();
    }
}

/// Finishes an active lock-screen pattern swipe even if the mouse button was released outside
/// the 3x3 pad bounds.
pub fn finish_pattern_drag(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if !app.ext.security.lock.pattern.dragging {
        return;
    }
    if pattern::end_drag(&mut app.ext.security.lock.pattern) {
        verify_pattern(app, cx);
    } else {
        cx.notify();
    }
}

fn push_pic_click(app: &mut RustdianApp, pt: ClickPoint, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) {
        cx.notify();
        return;
    }
    app.ext.security.lock.pic_clicks.push(pt);
    app.ext.security.lock.error = None;
    if app.ext.security.lock.pic_clicks.len() >= PIC_POINTS_LEN {
        let clicks = std::mem::take(&mut app.ext.security.lock.pic_clicks);
        let ok = if let Some(raw) = platform::secret_store_load(KEYCHAIN_PIC_POINTS_KEY)
            && let Some(expected) = enc::deserialize_pic_points(raw.as_str())
        {
            enc::verify_pic_points(&expected, &clicks, PIC_TOLERANCE)
        } else {
            let cred = load_lock_cred();
            enc::encode_pic_grid(&clicks)
                .is_ok_and(|grid| enc::verify_secret(&grid, &cred.pic_grid_hash))
        };
        if ok {
            unlock_success(app, cx);
            return;
        }
        record_failure(app, Some(crate::t!("sec-lock-pic-wrong")));
    }
    cx.notify();
}

fn push_arrow(app: &mut RustdianApp, dir: ArrowDir, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) {
        cx.notify();
        return;
    }
    if app.ext.security.lock.arrow_seq.len() < enc::ARROWS_MAX_LEN {
        app.ext.security.lock.arrow_seq.push(dir);
        app.ext.security.lock.error = None;
    }
    cx.notify();
}

fn verify_arrows(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) {
        cx.notify();
        return;
    }
    let encoded = match enc::encode_arrows(&app.ext.security.lock.arrow_seq) {
        Ok(s) => s,
        Err(err) => {
            app.ext.security.lock.error = Some(err.to_string());
            cx.notify();
            return;
        }
    };
    let cred = load_lock_cred();
    if enc::verify_secret(&encoded, &cred.arrows_hash) {
        unlock_success(app, cx);
    } else {
        app.ext.security.lock.arrow_seq.clear();
        record_failure(app, None);
        cx.notify();
    }
}

fn push_rhythm_tap(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) {
        cx.notify();
        return;
    }
    let taps = &mut app.ext.security.lock.rhythm_taps;
    if taps.len() >= RHYTHM_MAX_TAPS {
        taps.clear();
    }
    taps.push(Instant::now());
    app.ext.security.lock.error = None;
    cx.notify();
}

fn verify_rhythm(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) {
        cx.notify();
        return;
    }
    let taps = std::mem::take(&mut app.ext.security.lock.rhythm_taps);
    if taps.len() < RHYTHM_MIN_TAPS {
        app.ext.security.lock.error = Some(crate::t!("sec-lock-rhythm-too-short"));
        cx.notify();
        return;
    }
    let intervals: Vec<u64> = taps
        .windows(2)
        .map(|w| w[1].duration_since(w[0]).as_millis().max(1) as u64)
        .collect();
    let ok = if let Some(raw) = platform::secret_store_load(KEYCHAIN_RHYTHM_RATIOS_KEY)
        && let Some(expected) = enc::deserialize_rhythm_ratios(raw.as_str())
    {
        enc::verify_rhythm_ratios(&expected, &intervals, RHYTHM_RATIO_TOLERANCE)
    } else {
        let cred = load_lock_cred();
        enc::encode_rhythm_pattern(&intervals)
            .is_ok_and(|pat| enc::verify_secret(&pat, &cred.rhythm_hash))
    };
    if ok {
        unlock_success(app, cx);
    } else {
        record_failure(app, Some(crate::t!("sec-lock-rhythm-wrong")));
        cx.notify();
    }
}

pub fn try_biometric_unlock(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if check_lockout(app) || app.ext.security.lock.busy {
        cx.notify();
        return;
    }
    app.ext.security.lock.busy = true;
    app.ext.security.lock.error = None;
    let reason = crate::t!("sec-lock-bio-reason");
    let task = cx
        .background_executor()
        .spawn(async move { platform::verify_biometric(&reason) });
    cx.spawn(async move |this, cx| {
        let res = task.await;
        let _ = this.update(cx, |app, cx| {
            app.ext.security.lock.busy = false;
            match res {
                Ok(()) => unlock_success(app, cx),
                Err(msg) => {
                    app.ext.security.lock.error = Some(msg);
                    cx.notify();
                }
            }
        });
    })
    .detach();
}

/// Periodic housekeeping: idle lock, blur timeout, OS sleep jump detection, tap-rhythm auto-submit,
/// and remote LAN QR polling.
pub fn tick(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let now_inst = Instant::now();
    let now_wall = unix_secs();
    let wall_delta = now_wall.saturating_sub(app.ext.security.lock.last_wall_unix_secs);
    app.ext.security.lock.last_wall_unix_secs = now_wall;

    if app.ext.security.lock.locked {
        // Remote QR poll
        if let Some(sess) = app.ext.security.lock.remote.as_ref() {
            if sess.is_unlocked() {
                unlock_success(app, cx);
                return;
            }
            if sess.is_expired() {
                app.ext.security.lock.remote = None;
                app.ext.security.lock.error = Some(crate::t!("sec-lock-qr-expired"));
                cx.notify();
            }
        }
        // Tap rhythm auto-submit after a quiet pause
        if app.ext.security.lock.active_method == LockMethod::Rhythm
            && app.ext.security.lock.rhythm_taps.len() >= RHYTHM_MIN_TAPS
            && app.ext.security.lock.rhythm_taps.last().is_some_and(|t| {
                now_inst.duration_since(*t) >= Duration::from_millis(RHYTHM_AUTO_SUBMIT_MS)
            })
        {
            verify_rhythm(app, cx);
        }
        return;
    }

    let cfg = &app.ext.security.config;
    if !cfg.lock_enabled {
        return;
    }
    if cfg.lock_on_sleep && wall_delta >= SLEEP_JUMP_SECS {
        lock_now(app, cx);
        return;
    }
    if cfg.idle_timeout_mins > 0
        && now_inst.duration_since(app.ext.security.lock.last_activity)
            >= Duration::from_secs(u64::from(cfg.idle_timeout_mins) * 60)
    {
        lock_now(app, cx);
        return;
    }
    if cfg.blur_timeout_secs > 0
        && let Some(since) = app.ext.security.lock.blur_since
        && now_inst.duration_since(since) >= Duration::from_secs(u64::from(cfg.blur_timeout_secs))
    {
        lock_now(app, cx);
    }
}

/// Called during the capture phase on the root element so locked windows never leak keystrokes
/// to background editors or global actions. Returns `true` when the event must stop propagating.
pub fn intercept_capture_key(
    app: &mut RustdianApp,
    ev: &KeyDownEvent,
    cx: &mut Context<RustdianApp>,
) -> bool {
    if !app.ext.security.lock.locked {
        return handle_key(app, ev, cx);
    }
    if app.ext.security.lock.cover_peeking_clock {
        app.ext.security.lock.cover_peeking_clock = false;
        if app.ext.security.lock.active_method == LockMethod::Password
            && let Some(input) = app.ext.security.lock.password_input.clone()
        {
            super::focus_input_soon(cx, input);
        }
        cx.notify();
        return true;
    }
    let mods = ev.keystroke.modifiers;
    if app.ext.security.lock.active_method == LockMethod::Password
        && !(mods.control || mods.alt || mods.platform)
    {
        return false;
    }
    handle_key(app, ev, cx);
    true
}

/// Intercepts all keys while locked; also handles `Ctrl/Cmd+Shift+L` lock shortcut and tracks activity.
pub fn handle_key(app: &mut RustdianApp, ev: &KeyDownEvent, cx: &mut Context<RustdianApp>) -> bool {
    let key = ev.keystroke.key.as_str();
    let mods = ev.keystroke.modifiers;

    if !app.ext.security.lock.locked {
        app.ext.security.lock.last_activity = Instant::now();
        // Global lock chord: Ctrl+Shift+L (or Cmd+Shift+L on macOS).
        if (mods.control || mods.platform)
            && mods.shift
            && !mods.alt
            && key.eq_ignore_ascii_case("l")
            && app.ext.security.config.lock_enabled
        {
            lock_now(app, cx);
            return true;
        }
        return false;
    }

    if app.ext.security.lock.cover_peeking_clock {
        app.ext.security.lock.cover_peeking_clock = false;
        cx.notify();
        return true;
    }

    let no_mods = !(mods.control || mods.alt || mods.platform);
    match app.ext.security.lock.active_method {
        LockMethod::Pin => {
            if !ev.is_held && no_mods && key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
                push_pin_digit(app, key.as_bytes()[0] as char, cx);
            } else if key == "backspace" {
                app.ext.security.lock.pin_buf.pop();
                cx.notify();
            } else if key == "escape" {
                app.ext.security.lock.pin_buf.clear();
                cx.notify();
            }
        }
        LockMethod::Password => {
            // Block global shortcuts with modifiers, while letting LineInput receive normal typing
            // and Enter (its Submit subscription invokes `verify_password_input` once).
            return mods.control || mods.alt || mods.platform;
        }
        LockMethod::Arrows => {
            if no_mods {
                match key {
                    "up" | "w" if !ev.is_held => push_arrow(app, ArrowDir::Up, cx),
                    "down" | "s" if !ev.is_held => push_arrow(app, ArrowDir::Down, cx),
                    "left" | "a" if !ev.is_held => push_arrow(app, ArrowDir::Left, cx),
                    "right" | "d" if !ev.is_held => push_arrow(app, ArrowDir::Right, cx),
                    "backspace" => {
                        app.ext.security.lock.arrow_seq.pop();
                        cx.notify();
                    }
                    "escape" => {
                        app.ext.security.lock.arrow_seq.clear();
                        app.ext.security.lock.error = None;
                        cx.notify();
                    }
                    "enter" if !ev.is_held => verify_arrows(app, cx),
                    _ => {}
                }
            }
        }
        LockMethod::Rhythm => {
            if no_mods {
                if (key == "space" || key == " ") && !ev.is_held {
                    push_rhythm_tap(app, cx);
                } else if key == "enter" && !ev.is_held {
                    verify_rhythm(app, cx);
                } else if key == "backspace" || key == "escape" {
                    app.ext.security.lock.rhythm_taps.clear();
                    cx.notify();
                }
            }
        }
        LockMethod::Pattern => {
            if no_mods {
                if key == "backspace" || key == "escape" {
                    app.ext.security.lock.pattern.clear();
                    cx.notify();
                } else if key == "enter" && !ev.is_held {
                    verify_pattern(app, cx);
                }
            }
        }
        LockMethod::Picture | LockMethod::Qr => {}
    }
    true
}

/// Saves a primary lock secret (PIN or password) to `credentials.toml`.
pub fn save_primary_secret(secret: &str) -> Result<(), String> {
    let hash = enc::hash_secret(secret).map_err(|e| e.to_string())?;
    credentials::write_field(
        &credentials::path(),
        LOCK_TABLE,
        LOCK_CRED_ID,
        "primary_hash",
        Some(&hash),
    )?;
    Ok(())
}

pub fn save_pattern_secret(nodes: &[u8]) -> Result<(), String> {
    let encoded = enc::encode_pattern(nodes).map_err(|e| e.to_string())?;
    let hash = enc::hash_secret(&encoded).map_err(|e| e.to_string())?;
    credentials::write_field(
        &credentials::path(),
        LOCK_TABLE,
        LOCK_CRED_ID,
        "pattern_hash",
        Some(&hash),
    )?;
    Ok(())
}

pub fn save_arrows_secret(dirs: &[ArrowDir]) -> Result<(), String> {
    let encoded = enc::encode_arrows(dirs).map_err(|e| e.to_string())?;
    let hash = enc::hash_secret(&encoded).map_err(|e| e.to_string())?;
    credentials::write_field(
        &credentials::path(),
        LOCK_TABLE,
        LOCK_CRED_ID,
        "arrows_hash",
        Some(&hash),
    )?;
    Ok(())
}

pub fn save_picture_secret(points: &[ClickPoint]) -> Result<(), String> {
    let serialized = enc::serialize_pic_points(points).map_err(|e| e.to_string())?;
    let keychain_ok = platform::secret_store_save(KEYCHAIN_PIC_POINTS_KEY, &serialized).is_ok();
    let grid = enc::encode_pic_grid(points).map_err(|e| e.to_string())?;
    let hash = enc::hash_secret(&grid).map_err(|e| e.to_string())?;
    credentials::write_field(
        &credentials::path(),
        LOCK_TABLE,
        LOCK_CRED_ID,
        "pic_grid_hash",
        Some(&hash),
    )?;
    let _ = keychain_ok;
    Ok(())
}

pub fn save_rhythm_secret(intervals_ms: &[u64]) -> Result<(), String> {
    let ratios = enc::normalize_rhythm(intervals_ms).map_err(|e| e.to_string())?;
    let serialized = enc::serialize_rhythm_ratios(&ratios).map_err(|e| e.to_string())?;
    let _ = platform::secret_store_save(KEYCHAIN_RHYTHM_RATIOS_KEY, &serialized);
    let pat = enc::encode_rhythm_pattern(intervals_ms).map_err(|e| e.to_string())?;
    let hash = enc::hash_secret(&pat).map_err(|e| e.to_string())?;
    credentials::write_field(
        &credentials::path(),
        LOCK_TABLE,
        LOCK_CRED_ID,
        "rhythm_hash",
        Some(&hash),
    )?;
    Ok(())
}

pub fn clear_all_lock_secrets() -> Result<(), String> {
    let path = credentials::path();
    for field in [
        "primary_hash",
        "pattern_hash",
        "arrows_hash",
        "pic_grid_hash",
        "rhythm_hash",
    ] {
        credentials::write_field(&path, LOCK_TABLE, LOCK_CRED_ID, field, None)?;
    }
    let _ = platform::secret_store_delete(KEYCHAIN_PIC_POINTS_KEY);
    let _ = platform::secret_store_delete(KEYCHAIN_RHYTHM_RATIOS_KEY);
    Ok(())
}

fn format_clock() -> String {
    let secs = unix_secs();
    let offset = time::UtcOffset::current_local_offset()
        .map(|o| i64::from(o.whole_seconds()))
        .unwrap_or(0);
    let local = (secs as i64) + offset;
    let rem = local.rem_euclid(86_400);
    format!("{:02}:{:02}", rem / 3600, (rem % 3600) / 60)
}

pub fn overlay(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Option<AnyElement> {
    if !app.ext.security.lock.locked {
        return None;
    }
    let t = app.theme;
    let ls = &app.ext.security.lock;
    let cfg = &app.ext.security.config;

    // Minimal Boss-Key big-clock privacy cover.
    if ls.cover_peeking_clock {
        return Some(
            div()
                .id("lock-clock-cover")
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.0))
                .bg(t.canvas)
                .occlude()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.ext.security.lock.cover_peeking_clock = false;
                        if this.ext.security.lock.active_method == LockMethod::Password
                            && let Some(input) = this.ext.security.lock.password_input.clone()
                        {
                            super::focus_input_soon(cx, input);
                        }
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .text_size(px(72.0))
                        .font_weight(FontWeight::LIGHT)
                        .text_color(t.tx)
                        .child(SharedString::from(format_clock())),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(t.tx3)
                        .child(SharedString::from(crate::t!("sec-lock-clock-hint"))),
                )
                .into_any_element(),
        );
    }

    let cred = load_lock_cred();
    let methods = available_methods(cfg, &cred);
    let active = ls.active_method;
    let has_err = ls.error.is_some();

    let mut card = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(18.0))
        .w(px(440.0))
        .p(px(30.0))
        .rounded(px(16.0))
        .bg(t.elevated)
        .border_1()
        .border_color(t.border_default)
        .shadow(t.shadow_popover())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    // Branded shield emblem with semantic soft halo (shifts to danger tint on error).
    let (halo_bg, halo_border, icon_fg) = if has_err {
        (t.danger_soft, t.danger, t.danger)
    } else {
        (t.ac_soft, t.ac_line, t.ac)
    };
    card = card.child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(58.0))
                    .rounded(px(29.0))
                    .bg(halo_bg)
                    .border_1()
                    .border_color(halo_border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(40.0))
                            .rounded(px(20.0))
                            .bg(t.elevated)
                            .shadow(t.shadow_control())
                            .child(icon("shield", 21.0, icon_fg)),
                    ),
            )
            .child(
                div()
                    .text_size(px(19.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.tx)
                    .child(SharedString::from(crate::t!("sec-lock-title"))),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(t.tx3)
                    .child(SharedString::from(crate::t!("sec-lock-subtitle"))),
            ),
    );

    if cfg.allow_biometric
        && let Some(bio_label) = platform::biometric_label()
        && platform::biometric_available()
    {
        let me = cx.entity();
        card = card.child(button(
            &t,
            &format!("{} {bio_label}", crate::t!("sec-lock-bio-btn")),
            ButtonKind::Primary,
            Some("shield"),
            move |_, _, cx| {
                me.update(cx, try_biometric_unlock);
            },
        ));
    }

    // Recessed segmented pill switcher for configured unlock methods.
    if methods.len() > 1 {
        let mut tabs = div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(3.0))
            .p(px(3.0))
            .rounded(px(RADIUS_M))
            .bg(t.input_bg)
            .border_1()
            .border_color(t.border_subtle);
        for m in methods {
            let selected = m == active;
            let me = cx.entity();
            let mut seg = div()
                .id(SharedString::from(format!("lock-tab-{m:?}")))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.0))
                .h(px(28.0))
                .px(px(11.0))
                .rounded(px(6.0))
                .text_size(px(12.0))
                .cursor_pointer()
                .whitespace_nowrap()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    me.update(cx, |app, cx| switch_method(app, m, cx));
                })
                .child(icon(
                    m.icon_name(),
                    13.0,
                    if selected { t.ac } else { t.tx3 },
                ))
                .child(SharedString::from(m.label()));
            if selected {
                seg = seg
                    .bg(t.elevated)
                    .text_color(t.tx)
                    .font_weight(FontWeight::MEDIUM)
                    .shadow(t.shadow_control());
            } else {
                seg = seg
                    .text_color(t.tx2)
                    .hover(|s| s.text_color(t.tx).bg(t.hover));
            }
            tabs = tabs.child(seg);
        }
        card = card.child(tabs);
    }

    let body = match active {
        LockMethod::Pin => render_pin_body(app, cx),
        LockMethod::Password => render_password_body(app, cx),
        LockMethod::Pattern => render_pattern_body(app, cx),
        LockMethod::Picture => render_picture_body(app, cx),
        LockMethod::Arrows => render_arrows_body(app, cx),
        LockMethod::Rhythm => render_rhythm_body(app, cx),
        LockMethod::Qr => render_qr_body(app, cx),
    };
    card = card.child(body);

    if let Some(msg) = ls.error.as_ref() {
        card = card.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(12.0))
                .py(px(7.0))
                .rounded(px(RADIUS_M))
                .bg(t.danger_soft)
                .border_1()
                .border_color(t.danger)
                .text_size(px(12.0))
                .text_color(t.danger)
                .child(icon("alert-triangle", 14.0, t.danger))
                .child(SharedString::from(msg.clone())),
        );
    }

    Some(
        div()
            .id("app-lock-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(t.canvas)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(card)
            .into_any_element(),
    )
}

fn render_pin_body(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let len = app.ext.security.config.pin_length;
    let filled = app.ext.security.lock.pin_buf.len();
    let has_err = app.ext.security.lock.error.is_some();

    let mut dots = div().flex().items_center().gap(px(16.0)).py(px(8.0));
    for i in 0..len {
        let on = i < filled;
        let (outer_bg, border_col, inner_bg) = if has_err && filled == 0 {
            (t.danger_soft, t.danger, t.danger_soft)
        } else if on {
            (t.ac_soft, t.ac, t.ac)
        } else {
            (t.input_bg, t.border_default, t.input_bg)
        };
        dots = dots.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(22.0))
                .rounded(px(11.0))
                .bg(outer_bg)
                .border_1()
                .border_color(border_col)
                .when(on, |d| {
                    d.child(div().size(px(10.0)).rounded(px(5.0)).bg(inner_bg))
                }),
        );
    }

    let rows: [&[&str]; 4] = [
        &["1", "2", "3"],
        &["4", "5", "6"],
        &["7", "8", "9"],
        &["C", "0", "BS"],
    ];
    let mut pad = div().flex().flex_col().gap(px(10.0));
    for row in rows {
        let mut r = div().flex().gap(px(12.0));
        for key in row {
            let k = *key;
            let is_clear = k == "C";
            let is_bs = k == "BS";
            let mut btn = div()
                .id(SharedString::from(format!("pin-key-{k}")))
                .flex()
                .items_center()
                .justify_center()
                .w(px(74.0))
                .h(px(48.0))
                .rounded(px(12.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| match k {
                        "C" => {
                            this.ext.security.lock.pin_buf.clear();
                            this.ext.security.lock.error = None;
                            cx.notify();
                        }
                        "BS" => {
                            this.ext.security.lock.pin_buf.pop();
                            cx.notify();
                        }
                        d if d.len() == 1 => {
                            push_pin_digit(this, d.as_bytes()[0] as char, cx);
                        }
                        _ => {}
                    }),
                );

            if is_clear {
                btn = btn
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.tx3)
                    .hover(|s| s.bg(t.danger_soft).text_color(t.danger))
                    .child("C");
            } else if is_bs {
                btn = btn
                    .hover(|s| s.bg(t.hover))
                    .child(icon("chevron-left", 18.0, t.tx2));
            } else {
                btn = btn
                    .bg(t.panel)
                    .border_1()
                    .border_color(t.border_default)
                    .border_b_2()
                    .shadow(t.shadow_control())
                    .hover(|s| s.bg(t.ac_soft).border_color(t.ac_line).text_color(t.ac))
                    .text_size(px(19.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.tx)
                    .child(SharedString::from(k));
            }
            r = r.child(btn);
        }
        pad = pad.child(r);
    }
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.0))
        .child(dots)
        .child(
            div()
                .text_size(px(11.5))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!(
                    "sec-lock-pin-hint",
                    len = len
                ))),
        )
        .child(pad)
        .into_any_element()
}

fn render_password_body(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let me = cx.entity();
    let mut col = div().flex().flex_col().gap(px(10.0)).w_full();
    if let Some(input) = app.ext.security.lock.password_input.clone() {
        col = col.child(input);
    }
    col.child(div().flex().justify_end().child(button(
        &t,
        &crate::t!("sec-lock-unlock-btn"),
        ButtonKind::Primary,
        None,
        move |_, _, cx| {
            me.update(cx, verify_password_input);
        },
    )))
    .into_any_element()
}

fn render_pattern_body(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let spec = PatternPadSpec::LOCK;
    let pad = pattern::render_pattern_pad(
        "lock-pattern-pad",
        &t,
        spec,
        &app.ext.security.lock.pattern,
        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
            let Some((lx, ly)) =
                pattern::to_local(&this.ext.security.lock.pattern.bounds, ev.position)
            else {
                return;
            };
            pattern::begin_drag(&mut this.ext.security.lock.pattern, spec, lx, ly);
            this.ext.security.lock.error = None;
            cx.notify();
        }),
        cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
            if !this.ext.security.lock.pattern.dragging {
                return;
            }
            if ev.pressed_button != Some(MouseButton::Left) {
                let swiped = pattern::end_drag(&mut this.ext.security.lock.pattern);
                if swiped {
                    verify_pattern(this, cx);
                } else {
                    cx.notify();
                }
                return;
            }
            if let Some((lx, ly)) =
                pattern::to_local(&this.ext.security.lock.pattern.bounds, ev.position)
                && pattern::move_drag(&mut this.ext.security.lock.pattern, spec, lx, ly)
            {
                cx.notify();
            }
        }),
        cx.listener(|this, _: &MouseUpEvent, _, cx| {
            if pattern::end_drag(&mut this.ext.security.lock.pattern) {
                verify_pattern(this, cx);
            } else {
                cx.notify();
            }
        }),
    );
    let me_clr = cx.entity();
    let me_ok = cx.entity();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("sec-lock-pattern-hint"))),
        )
        .child(pad)
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .child(button(
                    &t,
                    &crate::t!("sec-lock-clear"),
                    ButtonKind::Ghost,
                    None,
                    move |_, _, cx| {
                        me_clr.update(cx, |app, cx| {
                            app.ext.security.lock.pattern.clear();
                            cx.notify();
                        });
                    },
                ))
                .child(button(
                    &t,
                    &crate::t!("sec-lock-unlock-btn"),
                    ButtonKind::Primary,
                    None,
                    move |_, _, cx| {
                        me_ok.update(cx, verify_pattern);
                    },
                )),
        )
        .into_any_element()
}

/// Computes the fitted `(offset_x, offset_y, width, height)` of an image rendered with
/// `ObjectFit::Contain` inside a `frame_w x frame_h` stage.
pub(crate) fn contain_rect(
    frame_w: f32,
    frame_h: f32,
    img_w: f32,
    img_h: f32,
) -> (f32, f32, f32, f32) {
    if frame_w <= 0.0 || frame_h <= 0.0 || img_w <= 0.0 || img_h <= 0.0 {
        return (0.0, 0.0, frame_w.max(1.0), frame_h.max(1.0));
    }
    let scale = (frame_w / img_w).min(frame_h / img_h);
    let rw = (img_w * scale).max(1.0);
    let rh = (img_h * scale).max(1.0);
    let ox = (frame_w - rw) / 2.0;
    let oy = (frame_h - rh) / 2.0;
    (ox, oy, rw, rh)
}

pub(crate) fn image_fit_rect(
    path: &std::path::Path,
    frame_w: f32,
    frame_h: f32,
) -> (f32, f32, f32, f32) {
    match image::image_dimensions(path) {
        Ok((iw, ih)) => contain_rect(frame_w, frame_h, iw as f32, ih as f32),
        Err(_) => (0.0, 0.0, frame_w, frame_h),
    }
}

fn render_picture_body(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let Some(path) =
        super::config::picture_path(&app.ext.security.config.picture_file).filter(|p| p.is_file())
    else {
        return div()
            .text_size(px(12.5))
            .text_color(t.danger)
            .child(SharedString::from(crate::t!("sec-lock-pic-missing")))
            .into_any_element();
    };
    let clicks = app.ext.security.lock.pic_clicks.clone();
    let frame_w = 340.0_f32;
    let frame_h = 210.0_f32;
    let (ox, oy, rw, rh) = image_fit_rect(&path, frame_w, frame_h);

    let mut stage = div()
        .id("pic-lock-stage")
        .relative()
        .w(px(frame_w))
        .h(px(frame_h))
        .rounded(px(RADIUS_M))
        .overflow_hidden()
        .border_1()
        .border_color(t.border_default)
        .bg(t.input_bg)
        .cursor_pointer()
        .child(img(path).size_full().object_fit(ObjectFit::Contain))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                let Some(b) = this.ext.security.lock.pic_bounds else {
                    return;
                };
                let local_x = f32::from(ev.position.x - b.origin.x) - ox;
                let local_y = f32::from(ev.position.y - b.origin.y) - oy;
                if local_x < 0.0 || local_y < 0.0 || local_x > rw || local_y > rh {
                    return;
                }
                push_pic_click(this, ClickPoint::clamped(local_x / rw, local_y / rh), cx);
            }),
        );

    let me_bounds = cx.entity();
    stage = stage.child(
        gpui::canvas(
            move |bounds, _, cx| {
                me_bounds.update(cx, |app, _| {
                    app.ext.security.lock.pic_bounds = Some(bounds);
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0(),
    );

    for (i, pt) in clicks.iter().enumerate() {
        stage = stage.child(
            div()
                .absolute()
                .left(px(ox + pt.x * rw - 13.0))
                .top(px(oy + pt.y * rh - 13.0))
                .flex()
                .items_center()
                .justify_center()
                .size(px(26.0))
                .rounded(px(13.0))
                .border_2()
                .border_color(t.ac)
                .bg(t.ac_soft)
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .text_color(t.tx)
                .child(SharedString::from((i + 1).to_string())),
        );
    }

    let me_clr = cx.entity();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!(
                    "sec-lock-pic-progress",
                    done = clicks.len(),
                    total = PIC_POINTS_LEN
                ))),
        )
        .child(stage)
        .child(button(
            &t,
            &crate::t!("sec-lock-clear"),
            ButtonKind::Ghost,
            None,
            move |_, _, cx| {
                me_clr.update(cx, |app, cx| {
                    app.ext.security.lock.pic_clicks.clear();
                    cx.notify();
                });
            },
        ))
        .into_any_element()
}

fn render_arrows_body(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let count = app.ext.security.lock.arrow_seq.len();
    let mut dots = div()
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(px(8.0))
        .min_h(px(22.0));
    for _ in 0..count {
        dots = dots.child(div().size(px(10.0)).rounded(px(5.0)).bg(t.ac));
    }
    let arrow_btn = |dir: ArrowDir, id: &'static str, cx: &mut Context<RustdianApp>| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(48.0))
            .rounded(px(RADIUS_M))
            .bg(t.panel)
            .border_1()
            .border_b_2()
            .border_color(t.border_default)
            .shadow(t.shadow_control())
            .cursor_pointer()
            .hover(|s| s.bg(t.ac_soft).border_color(t.ac_line).text_color(t.ac))
            .text_size(px(18.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.tx)
            .child(SharedString::from(dir.symbol()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| push_arrow(this, dir, cx)),
            )
    };
    let me_clr = cx.entity();
    let me_ok = cx.entity();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("sec-lock-arrows-hint"))),
        )
        .child(dots)
        .child(arrow_btn(ArrowDir::Up, "arrow-up", cx))
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .child(arrow_btn(ArrowDir::Left, "arrow-left", cx))
                .child(arrow_btn(ArrowDir::Down, "arrow-down", cx))
                .child(arrow_btn(ArrowDir::Right, "arrow-right", cx)),
        )
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .child(button(
                    &t,
                    &crate::t!("sec-lock-clear"),
                    ButtonKind::Ghost,
                    None,
                    move |_, _, cx| {
                        me_clr.update(cx, |app, cx| {
                            app.ext.security.lock.arrow_seq.clear();
                            cx.notify();
                        });
                    },
                ))
                .child(button(
                    &t,
                    &crate::t!("sec-lock-unlock-btn"),
                    ButtonKind::Primary,
                    None,
                    move |_, _, cx| {
                        me_ok.update(cx, verify_arrows);
                    },
                )),
        )
        .into_any_element()
}

fn render_rhythm_body(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let count = app.ext.security.lock.rhythm_taps.len();
    let mut dots = div().flex().gap(px(8.0)).min_h(px(18.0));
    for _ in 0..count {
        dots = dots.child(div().size(px(10.0)).rounded(px(5.0)).bg(t.ac));
    }
    let me_clr = cx.entity();
    let me_ok = cx.entity();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("sec-lock-rhythm-hint"))),
        )
        .child(dots)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(124.0))
                .rounded(px(62.0))
                .bg(if count > 0 { t.ac_soft } else { t.input_bg })
                .border_1()
                .border_color(if count > 0 {
                    t.ac_line
                } else {
                    t.border_subtle
                })
                .child(
                    div()
                        .id("rhythm-tap-pad")
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(4.0))
                        .size(px(96.0))
                        .rounded(px(48.0))
                        .bg(t.elevated)
                        .border_2()
                        .border_color(t.ac)
                        .shadow(t.shadow_control())
                        .cursor_pointer()
                        .hover(|s| s.bg(t.ac_soft))
                        .child(icon("bolt", 20.0, t.ac))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.ac)
                                .child(SharedString::from(crate::t!("sec-lock-rhythm-tap"))),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| push_rhythm_tap(this, cx)),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .child(button(
                    &t,
                    &crate::t!("sec-lock-clear"),
                    ButtonKind::Ghost,
                    None,
                    move |_, _, cx| {
                        me_clr.update(cx, |app, cx| {
                            app.ext.security.lock.rhythm_taps.clear();
                            cx.notify();
                        });
                    },
                ))
                .child(button(
                    &t,
                    &crate::t!("sec-lock-verify-now"),
                    ButtonKind::Primary,
                    None,
                    move |_, _, cx| {
                        me_ok.update(cx, verify_rhythm);
                    },
                )),
        )
        .into_any_element()
}

fn render_qr_body(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let Some(sess) = app.ext.security.lock.remote.as_ref() else {
        let me = cx.entity();
        return div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .child(button(
                &t,
                &crate::t!("sec-lock-qr-refresh"),
                ButtonKind::Secondary,
                Some("qrcode"),
                move |_, _, cx| {
                    me.update(cx, |app, cx| {
                        start_qr_session(app);
                        cx.notify();
                    });
                },
            ))
            .into_any_element();
    };

    let cell = (168.0 / sess.qr_size.max(1) as f32).floor().max(2.0);
    let total = cell * sess.qr_size as f32;
    let mut rows = div()
        .flex()
        .flex_col()
        .p(px(10.0))
        .rounded(px(RADIUS_M))
        .bg(gpui::rgb(0xffffff)); // ui-ssot-allow: QR quiet zone must be pure white for scanner contrast
    for r in 0..sess.qr_size {
        let mut row = div().flex().h(px(cell));
        for c in 0..sess.qr_size {
            let dark = sess.qr_modules[r * sess.qr_size + c];
            row = row.child(div().w(px(cell)).h(px(cell)).bg(if dark {
                gpui::rgb(0x111111) // ui-ssot-allow: QR dark module high contrast
            } else {
                gpui::rgb(0xffffff) // ui-ssot-allow: QR light module high contrast
            }));
        }
        rows = rows.child(row);
    }

    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!(
                    "sec-lock-qr-hint",
                    secs = sess.remaining_secs()
                ))),
        )
        .child(div().w(px(total + 20.0)).child(rows))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contain_rect_preserves_aspect_ratio_and_centers() {
        // Wide image 200x100 inside 340x210 -> fits width 340, height 170, oy = 20
        let (ox, oy, rw, rh) = contain_rect(340.0, 210.0, 200.0, 100.0);
        assert!((ox - 0.0).abs() < 1e-3);
        assert!((oy - 20.0).abs() < 1e-3);
        assert!((rw - 340.0).abs() < 1e-3);
        assert!((rh - 170.0).abs() < 1e-3);

        // Tall image 100x200 inside 340x210 -> fits height 210, width 105, ox = 117.5
        let (ox2, oy2, rw2, rh2) = contain_rect(340.0, 210.0, 100.0, 200.0);
        assert!((ox2 - 117.5).abs() < 1e-3);
        assert!((oy2 - 0.0).abs() < 1e-3);
        assert!((rw2 - 105.0).abs() < 1e-3);
        assert!((rh2 - 210.0).abs() < 1e-3);
    }

    #[test]
    fn available_methods_reflect_configured_secrets() {
        let mut cfg = SecurityConfig::default();
        let mut cred = LockCredential::default();
        assert!(!has_any_lock_secret(&cred));
        cred.primary_hash = "jiyue-lock:v1:stub".into();
        cred.pattern_hash = "jiyue-lock:v1:stub".into();
        cfg.allow_remote_qr = true;
        cfg.primary_is_pin = true;
        let methods_pin = available_methods(&cfg, &cred);
        assert!(methods_pin.contains(&LockMethod::Pin));
        assert!(!methods_pin.contains(&LockMethod::Password));
        assert!(methods_pin.contains(&LockMethod::Pattern));
        assert!(methods_pin.contains(&LockMethod::Qr));
        assert!(!methods_pin.contains(&LockMethod::Arrows));

        cfg.primary_is_pin = false;
        let methods_pw = available_methods(&cfg, &cred);
        assert!(methods_pw.contains(&LockMethod::Password));
        assert!(!methods_pw.contains(&LockMethod::Pin));
    }
}

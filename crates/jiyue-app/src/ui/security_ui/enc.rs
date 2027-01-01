//! Desktop UI for in-place ` ```jiyue-enc ` content-block encryption.
//!
//! Security invariant: decrypted plaintext lives strictly in zeroized memory inside [`EncState`]
//! (or inside an ephemeral, unattached modal `TextEditor`). It is never written into `app.editors`,
//! `vault.notes`, disk `.md` files, `.jiyue/history`, or `recovery/`.

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, Entity, FontWeight, MouseButton, SharedString, div, prelude::*, px,
};
use jiyue_core::enc::{self, BlockKey};
use zeroize::Zeroizing;

use super::platform;
use crate::RustdianApp;
use crate::theme::{RADIUS_M, RADIUS_XL};
use crate::ui::ext::ToastKind;
use crate::ui::text_input::TextEditor;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, button, callout_banner, icon_badge_box, icon_button,
};
use crate::ui::widgets::line_input::{LineInput, LineInputEvent};
use crate::ui::widgets::overlay::modal as overlay_modal;

pub const KEYCHAIN_BLOCK_PASS_KEY: &str = "block_default_pass";

#[derive(Default)]
pub struct EncState {
    pub modal: Option<EncModal>,
    /// Cached derived keys for session reuse (cleared on lock or timeout).
    cached_keys: Vec<(BlockKey, Instant)>,
    /// Optional cached default passphrase in zeroized RAM.
    cached_pass: Option<(Zeroizing<String>, Instant)>,
}

pub enum EncModal {
    /// Encrypting the current editor selection (or inserting a new encrypted block at caret).
    Create {
        note_path: String,
        range: Range<usize>,
        plaintext: Zeroizing<String>,
        pass1: Entity<LineInput>,
        pass2: Entity<LineInput>,
        remember_keychain: bool,
        use_default_if_saved: bool,
        error: Option<String>,
        _subs: Vec<gpui::Subscription>,
    },
    /// Prompting for the passphrase to unlock an existing `jiyue-enc` block.
    Unlock {
        note_path: String,
        range: Range<usize>,
        block_text: String,
        pass: Entity<LineInput>,
        busy: bool,
        error: Option<String>,
        _sub: gpui::Subscription,
    },
    /// Viewing / editing decrypted plaintext strictly in ephemeral RAM.
    View {
        note_path: String,
        range: Range<usize>,
        original_block: String,
        passphrase: Zeroizing<String>,
        editor: Entity<TextEditor>,
        changing_pass: bool,
        new_pass1: Entity<LineInput>,
        new_pass2: Entity<LineInput>,
        error: Option<String>,
    },
}

impl EncState {
    /// Immediately wipes every open modal and cached key/passphrase from RAM.
    pub fn lock_all(&mut self) {
        self.modal = None;
        self.cached_keys.clear();
        self.cached_pass = None;
    }

    pub fn prune_expired(&mut self) {
        let now = Instant::now();
        self.cached_keys.retain(|(_, exp)| *exp > now);
        if self
            .cached_pass
            .as_ref()
            .is_some_and(|(_, exp)| *exp <= now)
        {
            self.cached_pass = None;
        }
    }

    pub fn cache_ttl(mins: u32) -> Option<Duration> {
        (mins > 0).then(|| Duration::from_secs(u64::from(mins) * 60))
    }

    fn cache_session_secret(&mut self, key: BlockKey, passphrase: &str, cache_mins: u32) {
        let Some(ttl) = Self::cache_ttl(cache_mins) else {
            return;
        };
        let exp = Instant::now() + ttl;
        self.cached_keys.retain(|(k, _)| k.salt != key.salt);
        self.cached_keys.push((key, exp));
        self.cached_pass = Some((Zeroizing::new(passphrase.to_string()), exp));
    }

    fn try_cached_decrypt(
        &mut self,
        block_text: &str,
    ) -> Option<(Zeroizing<String>, Zeroizing<String>)> {
        self.prune_expired();
        let parsed = enc::parse_block(block_text).ok()?;
        let (pass, _) = self.cached_pass.as_ref()?;
        for (key, _) in &self.cached_keys {
            if key.matches_block(&parsed)
                && let Ok(plain) = enc::decrypt_parsed(&parsed, key)
            {
                return Some((plain, pass.clone()));
            }
        }
        // Fallback: try cached default passphrase against this block's salt (supports multi-block sessions).
        if let Ok((plain, key)) = enc::decrypt_block(block_text, pass.as_str()) {
            let exp = self.cached_pass.as_ref().map(|(_, e)| *e)?;
            self.cached_keys.push((key, exp));
            return Some((plain, pass.clone()));
        }
        None
    }
}

/// Opens the "Encrypt selected text" modal for the active note editor.
pub fn open_create(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if super::lock::is_locked(app) {
        return;
    }
    let Some((path, editor)) = crate::ui::ai_ui::active_editor(app) else {
        app.toast(ToastKind::Warn, crate::t!("sec-enc-no-active-note"));
        return;
    };
    let (range, plaintext) = {
        let ed = editor.read(cx);
        let text = ed.text();
        let (a, b) = ed.selection_offsets();
        let lo = a.min(b);
        let hi = a.max(b);
        let slice = text.get(lo..hi).unwrap_or("").to_string();
        (lo..hi, Zeroizing::new(slice))
    };
    if enc::is_enc_block(plaintext.as_str()) {
        app.toast(ToastKind::Info, crate::t!("sec-enc-already-encrypted"));
        return;
    }

    let theme = app.theme;
    let pass1 = cx.new(|cx| {
        let mut i = LineInput::new(cx, crate::t!("sec-enc-pass-placeholder"));
        i.set_password(true, cx);
        i.set_theme(theme, cx);
        i
    });
    let pass2 = cx.new(|cx| {
        let mut i = LineInput::new(cx, crate::t!("sec-enc-pass-confirm-placeholder"));
        i.set_password(true, cx);
        i.set_theme(theme, cx);
        i
    });
    let sub1 = cx.subscribe(&pass1, |this, _, ev: &LineInputEvent, cx| {
        if matches!(ev, LineInputEvent::Submit(_)) {
            confirm_create(this, cx);
        } else if matches!(ev, LineInputEvent::Cancel) {
            this.ext.security.enc.modal = None;
            cx.notify();
        }
    });
    let sub2 = cx.subscribe(&pass2, |this, _, ev: &LineInputEvent, cx| {
        if matches!(ev, LineInputEvent::Submit(_)) {
            confirm_create(this, cx);
        } else if matches!(ev, LineInputEvent::Cancel) {
            this.ext.security.enc.modal = None;
            cx.notify();
        }
    });
    let has_saved = app.ext.security.config.enc_use_keychain
        && platform::secret_store_load(KEYCHAIN_BLOCK_PASS_KEY).is_some();

    let focus_target = pass1.clone();
    app.ext.security.enc.modal = Some(EncModal::Create {
        note_path: path,
        range,
        plaintext,
        pass1,
        pass2,
        remember_keychain: app.ext.security.config.enc_use_keychain,
        use_default_if_saved: has_saved,
        error: None,
        _subs: vec![sub1, sub2],
    });
    super::focus_input_soon(cx, focus_target);
    cx.notify();
}

/// Opens an existing `jiyue-enc` block by its source byte range in the active editor.
pub fn open_block(app: &mut RustdianApp, range: Range<usize>, cx: &mut Context<RustdianApp>) {
    if super::lock::is_locked(app) {
        return;
    }
    let Some((path, editor)) = crate::ui::ai_ui::active_editor(app) else {
        return;
    };
    let block_text = editor
        .read(cx)
        .text()
        .get(range.clone())
        .unwrap_or("")
        .to_string();
    if !enc::is_enc_block(&block_text) {
        return;
    }

    // Fast path: reuse unlocked session key/passphrase in RAM without re-prompting.
    if let Some((plain, pass)) = app.ext.security.enc.try_cached_decrypt(&block_text) {
        open_view_modal(app, path, range, block_text, pass, plain, cx);
        return;
    }

    let theme = app.theme;
    let pass = cx.new(|cx| {
        let mut i = LineInput::new(cx, crate::t!("sec-enc-pass-placeholder"));
        i.set_password(true, cx);
        i.set_theme(theme, cx);
        i
    });
    let sub = cx.subscribe(&pass, |this, _, ev: &LineInputEvent, cx| {
        if matches!(ev, LineInputEvent::Submit(_)) {
            confirm_unlock(this, cx);
        } else if matches!(ev, LineInputEvent::Cancel) {
            this.ext.security.enc.modal = None;
            cx.notify();
        }
    });
    let focus_target = pass.clone();
    app.ext.security.enc.modal = Some(EncModal::Unlock {
        note_path: path,
        range,
        block_text,
        pass,
        busy: false,
        error: None,
        _sub: sub,
    });
    super::focus_input_soon(cx, focus_target);
    cx.notify();
}

/// Encrypts the pending selection and replaces its range in the note editor with ` ```jiyue-enc `.
fn confirm_create(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let (note_path, range, plaintext, pw1, pw2, remember, use_saved) =
        match app.ext.security.enc.modal.as_ref() {
            Some(EncModal::Create {
                note_path,
                range,
                plaintext,
                pass1,
                pass2,
                remember_keychain,
                use_default_if_saved,
                ..
            }) => (
                note_path.clone(),
                range.clone(),
                plaintext.clone(),
                Zeroizing::new(pass1.read(cx).text()),
                Zeroizing::new(pass2.read(cx).text()),
                *remember_keychain,
                *use_default_if_saved,
            ),
            _ => return,
        };

    let effective_pw = if use_saved && pw1.trim().is_empty() {
        match platform::secret_store_load(KEYCHAIN_BLOCK_PASS_KEY) {
            Some(saved) => saved,
            None => {
                set_create_error(app, crate::t!("sec-enc-keychain-missing"));
                cx.notify();
                return;
            }
        }
    } else {
        if pw1.trim().is_empty() {
            set_create_error(app, crate::t!("sec-enc-pass-empty"));
            cx.notify();
            return;
        }
        if pw1.trim() != pw2.trim() {
            set_create_error(app, crate::t!("sec-enc-pass-mismatch"));
            cx.notify();
            return;
        }
        pw1
    };

    let encrypted = match enc::encrypt_block(plaintext.as_str(), effective_pw.as_str()) {
        Ok(b) => b,
        Err(err) => {
            set_create_error(app, err.to_string());
            cx.notify();
            return;
        }
    };
    if remember {
        let _ = platform::secret_store_save(KEYCHAIN_BLOCK_PASS_KEY, effective_pw.as_str());
        app.ext.security.config.enc_use_keychain = true;
        let _ = super::config::save(&app.ext.security.config);
    }
    if let Ok(parsed) = enc::parse_block(&encrypted)
        && let Ok(key) = enc::BlockKey::derive(
            effective_pw.as_str(),
            parsed.m_cost_kib,
            parsed.t_cost,
            parsed.p_cost,
            parsed.salt,
        )
    {
        let cache_mins = app.ext.security.config.enc_cache_mins;
        app.ext
            .security
            .enc
            .cache_session_secret(key, effective_pw.as_str(), cache_mins);
    }

    let replacement = format!("{encrypted}\n");
    let replaced = replace_note_range(app, &note_path, range, None, &replacement, cx);
    app.ext.security.enc.modal = None;
    if replaced {
        app.toast(ToastKind::Success, crate::t!("sec-enc-created-toast"));
    } else {
        app.toast(ToastKind::Error, crate::t!("sec-enc-write-failed"));
    }
    cx.notify();
}

fn confirm_unlock(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let (note_path, range, block_text, pw) = match app.ext.security.enc.modal.as_ref() {
        Some(EncModal::Unlock {
            note_path,
            range,
            block_text,
            pass,
            busy: false,
            ..
        }) => (
            note_path.clone(),
            range.clone(),
            block_text.clone(),
            Zeroizing::new(pass.read(cx).text()),
        ),
        _ => return,
    };
    if pw.trim().is_empty() {
        set_unlock_error(app, crate::t!("sec-enc-pass-empty"));
        cx.notify();
        return;
    }
    let result = enc::decrypt_block(&block_text, pw.as_str());
    match result {
        Ok((plain, key)) => {
            let cache_mins = app.ext.security.config.enc_cache_mins;
            app.ext
                .security
                .enc
                .cache_session_secret(key, pw.as_str(), cache_mins);
            open_view_modal(app, note_path, range, block_text, pw, plain, cx);
        }
        Err(err) => {
            set_unlock_error(app, err.to_string());
        }
    }
    cx.notify();
}

fn unlock_with_keychain(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let (note_path, range, block_text) = match app.ext.security.enc.modal.as_mut() {
        Some(EncModal::Unlock {
            note_path,
            range,
            block_text,
            busy,
            error,
            ..
        }) => {
            if *busy {
                return;
            }
            *busy = true;
            *error = None;
            (note_path.clone(), range.clone(), block_text.clone())
        }
        _ => return,
    };
    let require_bio =
        app.ext.security.config.enc_keychain_require_biometric && platform::biometric_available();
    let reason = crate::t!("sec-enc-bio-reason");
    let task = cx.background_executor().spawn(async move {
        if require_bio {
            platform::verify_biometric(&reason)?;
        }
        let pw = platform::secret_store_load(KEYCHAIN_BLOCK_PASS_KEY)
            .ok_or_else(|| crate::t!("sec-enc-keychain-missing"))?;
        let (plain, key) =
            enc::decrypt_block(&block_text, pw.as_str()).map_err(|e| e.to_string())?;
        Ok::<_, String>((note_path, range, block_text, pw, plain, key))
    });
    cx.spawn(async move |this, cx| {
        let outcome = task.await;
        let _ = this.update(cx, |app, cx| {
            match outcome {
                Ok((note_path, range, block_text, pw, plain, key)) => {
                    let cache_mins = app.ext.security.config.enc_cache_mins;
                    app.ext
                        .security
                        .enc
                        .cache_session_secret(key, pw.as_str(), cache_mins);
                    open_view_modal(app, note_path, range, block_text, pw, plain, cx);
                }
                Err(msg) => {
                    if let Some(EncModal::Unlock { busy, error, .. }) =
                        app.ext.security.enc.modal.as_mut()
                    {
                        *busy = false;
                        *error = Some(msg);
                    }
                }
            }
            cx.notify();
        });
    })
    .detach();
}

fn open_view_modal(
    app: &mut RustdianApp,
    note_path: String,
    range: Range<usize>,
    original_block: String,
    passphrase: Zeroizing<String>,
    plain: Zeroizing<String>,
    cx: &mut Context<RustdianApp>,
) {
    let theme = app.theme;
    let editor = cx.new(|cx| {
        let mut ed = TextEditor::new(plain.as_str(), theme, cx);
        ed.set_live(false, cx);
        ed
    });
    let new_pass1 = cx.new(|cx| {
        let mut i = LineInput::new(cx, crate::t!("sec-enc-new-pass-placeholder"));
        i.set_password(true, cx);
        i.set_theme(theme, cx);
        i
    });
    let new_pass2 = cx.new(|cx| {
        let mut i = LineInput::new(cx, crate::t!("sec-enc-pass-confirm-placeholder"));
        i.set_password(true, cx);
        i.set_theme(theme, cx);
        i
    });
    app.ext.security.enc.modal = Some(EncModal::View {
        note_path,
        range,
        original_block,
        passphrase,
        editor,
        changing_pass: false,
        new_pass1,
        new_pass2,
        error: None,
    });
}

fn save_view_modal(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let (note_path, range, original_block, cur_pass, plain, changing, np1, np2) =
        match app.ext.security.enc.modal.as_ref() {
            Some(EncModal::View {
                note_path,
                range,
                original_block,
                passphrase,
                editor,
                changing_pass,
                new_pass1,
                new_pass2,
                ..
            }) => (
                note_path.clone(),
                range.clone(),
                original_block.clone(),
                passphrase.clone(),
                Zeroizing::new(editor.read(cx).text()),
                *changing_pass,
                Zeroizing::new(new_pass1.read(cx).text()),
                Zeroizing::new(new_pass2.read(cx).text()),
            ),
            _ => return,
        };

    let next_pass = if changing {
        if np1.trim().is_empty() {
            set_view_error(app, crate::t!("sec-enc-pass-empty"));
            cx.notify();
            return;
        }
        if np1.trim() != np2.trim() {
            set_view_error(app, crate::t!("sec-enc-pass-mismatch"));
            cx.notify();
            return;
        }
        np1
    } else {
        cur_pass
    };

    let encrypted = match enc::encrypt_block(plain.as_str(), next_pass.as_str()) {
        Ok(b) => b,
        Err(err) => {
            set_view_error(app, err.to_string());
            cx.notify();
            return;
        }
    };
    if replace_note_range(
        app,
        &note_path,
        range,
        Some(&original_block),
        &encrypted,
        cx,
    ) {
        app.ext.security.enc.modal = None;
        app.toast(ToastKind::Success, crate::t!("sec-enc-saved-toast"));
    } else {
        set_view_error(app, crate::t!("sec-enc-write-failed"));
    }
    cx.notify();
}

fn decrypt_permanently(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let (note_path, range, original_block, plain) = match app.ext.security.enc.modal.as_ref() {
        Some(EncModal::View {
            note_path,
            range,
            original_block,
            editor,
            ..
        }) => (
            note_path.clone(),
            range.clone(),
            original_block.clone(),
            Zeroizing::new(editor.read(cx).text()),
        ),
        _ => return,
    };
    if replace_note_range(
        app,
        &note_path,
        range,
        Some(&original_block),
        plain.as_str(),
        cx,
    ) {
        app.ext.security.enc.modal = None;
        app.toast(ToastKind::Info, crate::t!("sec-enc-decrypted-toast"));
    } else {
        set_view_error(app, crate::t!("sec-enc-write-failed"));
    }
    cx.notify();
}

fn replace_note_range(
    app: &mut RustdianApp,
    note_path: &str,
    range: Range<usize>,
    expected_original: Option<&str>,
    replacement: &str,
    cx: &mut Context<RustdianApp>,
) -> bool {
    let Some(editor) = app.editor_for(note_path) else {
        return false;
    };
    let text = editor.read(cx).text();
    let target = match expected_original {
        Some(orig) if text.get(range.clone()) == Some(orig) => range,
        Some(orig) => {
            // Relocate exact block if concurrent edits shifted byte offsets.
            let Some(pos) = text.find(orig) else {
                return false;
            };
            pos..pos + orig.len()
        }
        None => range,
    };
    if target.end > text.len()
        || !text.is_char_boundary(target.start)
        || !text.is_char_boundary(target.end)
    {
        return false;
    }
    editor.update(cx, |ed, cx| ed.replace_text_range(target, replacement, cx))
}

fn set_create_error(app: &mut RustdianApp, msg: String) {
    if let Some(EncModal::Create { error, .. }) = app.ext.security.enc.modal.as_mut() {
        *error = Some(msg);
    }
}

fn set_unlock_error(app: &mut RustdianApp, msg: String) {
    if let Some(EncModal::Unlock { error, .. }) = app.ext.security.enc.modal.as_mut() {
        *error = Some(msg);
    }
}

fn set_view_error(app: &mut RustdianApp, msg: String) {
    if let Some(EncModal::View { error, .. }) = app.ext.security.enc.modal.as_mut() {
        *error = Some(msg);
    }
}

pub fn handle_escape(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) -> bool {
    if app.ext.security.enc.modal.is_some() {
        app.ext.security.enc.modal = None;
        cx.notify();
        true
    } else {
        false
    }
}

pub fn overlay(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Option<AnyElement> {
    let modal = app.ext.security.enc.modal.as_ref()?;
    let t = app.theme;
    match modal {
        EncModal::Create {
            pass1,
            pass2,
            remember_keychain,
            use_default_if_saved,
            error,
            ..
        } => {
            let mut body = div().flex().flex_col().gap(px(12.0));
            if *use_default_if_saved {
                body = body.child(callout_banner(
                    &t,
                    "info-circle",
                    &crate::t!("sec-enc-default-hint"),
                    BadgeKind::Accent,
                ));
            }
            let me_rem = cx.entity();
            body = body.child(pass1.clone()).child(pass2.clone()).child(
                div()
                    .id("enc-remember-keychain")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.5))
                    .text_color(t.tx2)
                    .child(crate::ui::widgets::controls::checkbox(
                        &t,
                        *remember_keychain,
                        move |_, _, cx| {
                            me_rem.update(cx, |this, cx| {
                                if let Some(EncModal::Create {
                                    remember_keychain, ..
                                }) = this.ext.security.enc.modal.as_mut()
                                {
                                    *remember_keychain = !*remember_keychain;
                                }
                                cx.notify();
                            });
                        },
                    ))
                    .child(SharedString::from(crate::t!("sec-enc-remember-keychain"))),
            );
            if let Some(msg) = error {
                body = body.child(callout_banner(&t, "alert-triangle", msg, BadgeKind::Danger));
            }
            let me_ok = cx.entity();
            let me_cancel = cx.entity();
            let footer = vec![
                button(
                    &t,
                    &crate::t!("common-cancel"),
                    ButtonKind::Ghost,
                    None,
                    move |_, _, cx| {
                        me_cancel.update(cx, |app, cx| {
                            app.ext.security.enc.modal = None;
                            cx.notify();
                        });
                    },
                )
                .into_any_element(),
                button(
                    &t,
                    &crate::t!("sec-enc-encrypt-btn"),
                    ButtonKind::Primary,
                    Some("shield"),
                    move |_, _, cx| {
                        me_ok.update(cx, confirm_create);
                    },
                )
                .into_any_element(),
            ];
            Some(overlay_modal(
                &t,
                &crate::t!("sec-enc-create-title"),
                body,
                footer,
                420.0,
                cx.listener(|this, _, _, cx| {
                    this.ext.security.enc.modal = None;
                    cx.notify();
                }),
            ))
        }
        EncModal::Unlock {
            pass, busy, error, ..
        } => {
            let mut body = div().flex().flex_col().gap(px(12.0));
            if app.ext.security.config.enc_use_keychain {
                let me_kc = cx.entity();
                let label = if app.ext.security.config.enc_keychain_require_biometric
                    && let Some(bio) = platform::biometric_label()
                    && platform::biometric_available()
                {
                    format!("{} {}", crate::t!("sec-enc-unlock-with"), bio)
                } else {
                    crate::t!("sec-enc-unlock-keychain")
                };
                body = body.child(button(
                    &t,
                    &label,
                    ButtonKind::Secondary,
                    Some("shield"),
                    move |_, _, cx| {
                        me_kc.update(cx, unlock_with_keychain);
                    },
                ));
            }
            body = body.child(pass.clone());
            if *busy {
                body = body.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.tx3)
                        .child(SharedString::from(crate::t!("sec-enc-verifying"))),
                );
            }
            if let Some(msg) = error {
                body = body.child(callout_banner(&t, "alert-triangle", msg, BadgeKind::Danger));
            }
            let me_ok = cx.entity();
            let me_cancel = cx.entity();
            let footer = vec![
                button(
                    &t,
                    &crate::t!("common-cancel"),
                    ButtonKind::Ghost,
                    None,
                    move |_, _, cx| {
                        me_cancel.update(cx, |app, cx| {
                            app.ext.security.enc.modal = None;
                            cx.notify();
                        });
                    },
                )
                .into_any_element(),
                button(
                    &t,
                    &crate::t!("sec-enc-unlock-btn"),
                    ButtonKind::Primary,
                    None,
                    move |_, _, cx| {
                        me_ok.update(cx, confirm_unlock);
                    },
                )
                .into_any_element(),
            ];
            Some(overlay_modal(
                &t,
                &crate::t!("sec-enc-unlock-title"),
                body,
                footer,
                380.0,
                cx.listener(|this, _, _, cx| {
                    this.ext.security.enc.modal = None;
                    cx.notify();
                }),
            ))
        }
        EncModal::View {
            editor,
            changing_pass,
            new_pass1,
            new_pass2,
            error,
            ..
        } => {
            let header = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .h(px(52.0))
                .px(px(20.0))
                .bg(t.panel)
                .border_b_1()
                .border_color(t.border_subtle)
                .rounded_t(px(RADIUS_XL - 1.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.tx)
                        .child(icon_badge_box(&t, "shield", BadgeKind::Ok, 26.0))
                        .child(SharedString::from(crate::t!("sec-enc-view-title"))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(button(
                            &t,
                            &crate::t!("sec-enc-change-pass"),
                            ButtonKind::Ghost,
                            None,
                            {
                                let me = cx.entity();
                                move |_, _, cx| {
                                    me.update(cx, |app, cx| {
                                        if let Some(EncModal::View { changing_pass, .. }) =
                                            app.ext.security.enc.modal.as_mut()
                                        {
                                            *changing_pass = !*changing_pass;
                                        }
                                        cx.notify();
                                    });
                                }
                            },
                        ))
                        .child(icon_button(
                            &t,
                            "x",
                            cx.listener(|this, _, _, cx| {
                                this.ext.security.enc.modal = None;
                                cx.notify();
                            }),
                        )),
                );

            let mut content = div()
                .flex()
                .flex_1()
                .min_h_0()
                .flex_col()
                .gap(px(12.0))
                .px(px(20.0))
                .pt(px(16.0))
                .pb(px(16.0))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .rounded(px(RADIUS_M))
                        .border_1()
                        .border_color(t.border_default)
                        .bg(t.canvas)
                        .overflow_hidden()
                        .child(editor.clone()),
                );

            if *changing_pass {
                content = content.child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(div().flex_1().child(new_pass1.clone()))
                        .child(div().flex_1().child(new_pass2.clone())),
                );
            }
            if let Some(msg) = error {
                content =
                    content.child(callout_banner(&t, "alert-triangle", msg, BadgeKind::Danger));
            }

            let me_dec = cx.entity();
            let me_lock = cx.entity();
            let me_save = cx.entity();
            let footer = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .h(px(56.0))
                .px(px(16.0))
                .bg(t.panel)
                .border_t_1()
                .border_color(t.border_subtle)
                .rounded_b(px(RADIUS_XL - 1.0))
                .child(button(
                    &t,
                    &crate::t!("sec-enc-decrypt-perm"),
                    ButtonKind::Danger,
                    None,
                    move |_, _, cx| {
                        me_dec.update(cx, decrypt_permanently);
                    },
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(button(
                            &t,
                            &crate::t!("sec-enc-relock"),
                            ButtonKind::Secondary,
                            None,
                            move |_, _, cx| {
                                me_lock.update(cx, |app, cx| {
                                    app.ext.security.enc.lock_all();
                                    cx.notify();
                                });
                            },
                        ))
                        .child(button(
                            &t,
                            &crate::t!("sec-enc-save-reencrypt"),
                            ButtonKind::Primary,
                            Some("shield"),
                            move |_, _, cx| {
                                me_save.update(cx, save_view_modal);
                            },
                        )),
                );

            let card = div()
                .flex()
                .flex_col()
                .w(px(640.0))
                .h(px(480.0))
                .rounded(px(RADIUS_XL))
                .bg(t.elevated)
                .border_1()
                .border_color(t.border_default)
                .shadow(t.shadow_modal())
                .overflow_hidden()
                .font_family(crate::ui::fonts::ui_name())
                .text_size(px(13.0))
                .text_color(t.tx)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(header)
                .child(content)
                .child(footer);

            Some(
                div()
                    .id("enc-modal-scrim")
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(t.scrim)
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.ext.security.enc.modal = None;
                            cx.notify();
                        }),
                    )
                    .child(card)
                    .into_any_element(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn collect_all_bytes(dir: &Path, out: &mut Vec<u8>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_all_bytes(&p, out);
            } else if let Ok(data) = std::fs::read(&p) {
                out.extend_from_slice(&data);
                out.push(b'\n');
            }
        }
    }

    #[test]
    fn history_and_recovery_never_store_decrypted_plaintext() {
        let secret = "绝密恢复测试明文-948271";
        let encrypted = enc::encrypt_block(secret, "strong-test-pass").expect("encrypt");
        let note_md = format!("# 标题\n\n公开段\n\n{encrypted}\n");

        let root =
            std::env::temp_dir().join(format!("jiyue-enc-hist-rec-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("mkdir");

        // 1. Real history snapshot on disk
        let hist_dir = root.join(".jiyue").join("history");
        let mut hist = jiyue_history::History::open(&hist_dir).expect("open history");
        let id = hist
            .snapshot(
                "secret.md",
                note_md.as_bytes(),
                jiyue_history::SnapshotMeta::auto(),
                1_700_000_000_000,
            )
            .expect("snapshot");
        assert!(id.is_some());

        // 2. Real crash recovery journal on disk
        jiyue_core::recovery::write(
            &root,
            &jiyue_core::recovery::Journal {
                path: "secret.md".to_string(),
                base_mtime_ms: Some(1_700_000_000_000),
                saved_at_ms: 1_700_000_001_000,
                text: note_md.clone(),
            },
        )
        .expect("write recovery");

        // Verify raw bytes of every file in .jiyue/history and .jiyue/recovery exclude plaintext.
        let mut hist_bytes = Vec::new();
        collect_all_bytes(&hist_dir, &mut hist_bytes);
        let hist_text = String::from_utf8_lossy(&hist_bytes);
        assert!(
            !hist_text.contains(secret),
            "plaintext leaked into history!"
        );

        let mut rec_bytes = Vec::new();
        collect_all_bytes(&root.join(".jiyue").join("recovery"), &mut rec_bytes);
        let rec_text = String::from_utf8_lossy(&rec_bytes);
        assert!(
            !rec_text.contains(secret),
            "plaintext leaked into recovery!"
        );
        assert!(
            rec_text.contains("jiyue-enc"),
            "recovery should preserve ciphertext block"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}

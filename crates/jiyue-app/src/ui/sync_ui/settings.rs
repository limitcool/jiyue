//! The 同步 page of the settings dialog: backend, connection fields, automatic sync, device name,
//! ignore rules, connection test, and the danger zone.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, SharedString, div, prelude::*, px,
};
use jiyue_sync::store::ConnectionReport;

use super::config::{
    Backend, DEBOUNCE_CHOICES, Interval, S3_PRESETS, SyncConfig, SyncPreset, WEBDAV_PRESETS,
    debounce_index, normalize_endpoint, normalize_prefix, parse_ignore_text, test_override,
};
use super::secrets;
use super::service;
use super::{Confirm, new_vault_id};
use crate::RustdianApp;
use crate::jobs::spawn_blocking;
use crate::theme::{ActiveTheme, RADIUS_M};
use crate::ui::text_input::TextEditor;
use crate::ui::widgets::line_input::LineInput;
use crate::ui::widgets::{
    BadgeKind, ButtonKind, ButtonSize, badge, button, button_loading, callout_banner, form_block,
    form_row, icon_badge_box, indeterminate_progress_bar, option_rail, rail_option,
    section_title_icon, segmented, setting_card, spinner, status_banner, toggle,
};

/// Entities of the form, created once in `init`. Cheap to clone.
#[derive(Clone)]
pub struct Inputs {
    pub s3_endpoint: Entity<LineInput>,
    pub s3_region: Entity<LineInput>,
    pub s3_bucket: Entity<LineInput>,
    pub s3_prefix: Entity<LineInput>,
    pub s3_key: Entity<LineInput>,
    pub s3_secret: Entity<LineInput>,
    pub dav_endpoint: Entity<LineInput>,
    pub dav_user: Entity<LineInput>,
    pub dav_password: Entity<LineInput>,
    pub dav_root: Entity<LineInput>,
    pub e2ee_passphrase: Entity<LineInput>,
    pub device: Entity<LineInput>,
    pub ignore: Entity<TextEditor>,
}

impl Inputs {
    pub fn new(theme: ActiveTheme, cx: &mut Context<RustdianApp>) -> Self {
        let line = |cx: &mut Context<RustdianApp>, placeholder: &'static str, secret: bool| {
            cx.new(|cx| {
                let mut input = LineInput::new(cx, placeholder);
                input.set_theme(theme, cx);
                if secret {
                    input.set_password(true, cx);
                }
                input
            })
        };
        Self {
            s3_endpoint: line(cx, "https://s3.example.com", false),
            s3_region: line(cx, "us-east-1", false),
            s3_bucket: line(cx, "存储桶名称", false),
            s3_prefix: line(cx, "jiyue/我的笔记/", false),
            s3_key: line(cx, "Access Key ID", false),
            s3_secret: line(cx, "Secret Access Key", true),
            dav_endpoint: line(cx, "https://dav.example.com/dav", false),
            dav_user: line(cx, "用户名", false),
            dav_password: line(cx, "密码", true),
            dav_root: line(cx, "jiyue/我的笔记/", false),
            e2ee_passphrase: line(cx, "端到端加密口令（切勿遗忘）", true),
            device: line(cx, "本机名称", false),
            ignore: cx.new(|cx| TextEditor::new("", theme, cx)),
        }
    }
}

/// Result of the connection test shown in the settings page.
#[derive(Clone, Debug, Default)]
pub enum TestState {
    #[default]
    Idle,
    Running,
    Done(ConnectionReport),
    Failed(String),
}

/// Writes the saved values into the form entities (also the placeholder of the secret field).
pub fn fill_inputs(app: &RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(inputs) = app.ext.sync.inputs.clone() else {
        return;
    };
    let d = &app.ext.sync.draft;
    let display = app.ext.sync.secret_display.clone();
    let set = |entity: &Entity<LineInput>, text: &str, cx: &mut Context<RustdianApp>| {
        entity.update(cx, |input, cx| input.set_text(text, cx));
    };
    set(&inputs.s3_endpoint, &d.s3_endpoint, cx);
    set(&inputs.s3_region, &d.s3_region, cx);
    set(&inputs.s3_bucket, &d.s3_bucket, cx);
    set(&inputs.s3_prefix, &d.s3_root_prefix, cx);
    set(&inputs.s3_key, &d.s3_access_key_id, cx);
    set(&inputs.dav_endpoint, &d.webdav_endpoint, cx);
    set(&inputs.dav_user, &d.webdav_username, cx);
    set(&inputs.dav_root, &d.webdav_root, cx);
    set(&inputs.device, &d.device_name, cx);
    let ignore_text = d.ignore_patterns.join("\n");
    inputs
        .ignore
        .update(cx, |editor, cx| editor.set_text(&ignore_text, cx));
    inputs.s3_bucket.update(cx, |input, cx| {
        input.set_placeholder(crate::t!("sync-bucket-placeholder"), cx);
    });
    inputs.device.update(cx, |input, cx| {
        input.set_placeholder(crate::t!("sync-device-name-placeholder"), cx);
    });
    for secret in [&inputs.s3_secret, &inputs.dav_password] {
        secret.update(cx, |input, cx| {
            input.set_text("", cx);
            let placeholder = match &display {
                crate::ui::config_ui::SecretDisplay::Literal => {
                    crate::t!(
                        "sync-secret-saved-plain",
                        masked = crate::ui::config_ui::MASKED
                    )
                }
                crate::ui::config_ui::SecretDisplay::None => crate::t!("sync-secret-unsaved"),
                _ => secrets::STORED_PLACEHOLDER.to_string(),
            };
            input.set_placeholder(&placeholder, cx);
        });
    }
    let e2ee_display = app.ext.sync.e2ee_display.clone();
    inputs.e2ee_passphrase.update(cx, |input, cx| {
        input.set_text("", cx);
        let placeholder = match &e2ee_display {
            crate::ui::config_ui::SecretDisplay::Literal => {
                crate::t!(
                    "sync-secret-saved-plain",
                    masked = crate::ui::config_ui::MASKED
                )
            }
            crate::ui::config_ui::SecretDisplay::None => {
                crate::t!("sync-e2ee-passphrase-placeholder")
            }
            _ => secrets::STORED_PLACEHOLDER.to_string(),
        };
        input.set_placeholder(&placeholder, cx);
    });
}

/// Removes the vault's stored E2EE passphrase and refreshes the form.
pub fn clear_e2ee_secret(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let cfg = app.ext.sync.saved.clone();
    match secrets::delete_e2ee(&cfg) {
        Ok(ok) => {
            crate::ui::config_ui::check_permissions(app, ok);
            app.toast(
                crate::ui::ext::ToastKind::Info,
                "已清除端到端加密口令（credentials.toml）",
            );
        }
        Err(e) => app.toast(
            crate::ui::ext::ToastKind::Error,
            format!("无法清除端到端加密口令：{e}"),
        ),
    }
    app.ext.sync.e2ee_stored = secrets::e2ee_exists(&cfg);
    app.ext.sync.e2ee_display = secrets::e2ee_display(&cfg);
    fill_inputs(app, cx);
    cx.notify();
}

/// Removes the vault's stored sync secret and refreshes the form.
pub fn clear_secret(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let cfg = app.ext.sync.saved.clone();
    match secrets::delete(&cfg) {
        Ok(ok) => {
            crate::ui::config_ui::check_permissions(app, ok);
            app.toast(
                crate::ui::ext::ToastKind::Info,
                "已清除同步密钥（credentials.toml）",
            );
        }
        Err(e) => app.toast(
            crate::ui::ext::ToastKind::Error,
            format!("无法清除同步密钥：{e}"),
        ),
    }
    app.ext.sync.secret_stored = secrets::exists(&cfg);
    app.ext.sync.secret_display = secrets::display(&cfg);
    fill_inputs(app, cx);
    cx.notify();
}

/// Applies the theme to the form entities (after a theme change).
pub fn set_theme(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let theme = app.theme;
    let Some(inputs) = app.ext.sync.inputs.clone() else {
        return;
    };
    for input in [
        &inputs.s3_endpoint,
        &inputs.s3_region,
        &inputs.s3_bucket,
        &inputs.s3_prefix,
        &inputs.s3_key,
        &inputs.s3_secret,
        &inputs.dav_endpoint,
        &inputs.dav_user,
        &inputs.dav_password,
        &inputs.dav_root,
        &inputs.e2ee_passphrase,
        &inputs.device,
    ] {
        input.update(cx, |i, cx| i.set_theme(theme, cx));
    }
    inputs
        .ignore
        .update(cx, |editor, cx| editor.set_theme(theme, cx));
}

/// The form as the user sees it now: the draft with every text field read, normalised, and the
/// typed secret (empty when nothing was typed).
pub fn read_form(app: &RustdianApp, cx: &App) -> Option<(SyncConfig, String)> {
    let inputs = app.ext.sync.inputs.as_ref()?;
    let mut cfg = app.ext.sync.draft.clone();
    cfg.s3_endpoint = normalize_endpoint(&inputs.s3_endpoint.read(cx).text());
    cfg.s3_region = inputs.s3_region.read(cx).text().trim().to_owned();
    cfg.s3_bucket = inputs.s3_bucket.read(cx).text().trim().to_owned();
    cfg.s3_root_prefix = normalize_prefix(&inputs.s3_prefix.read(cx).text());
    cfg.s3_access_key_id = inputs.s3_key.read(cx).text().trim().to_owned();
    cfg.webdav_endpoint = normalize_endpoint(&inputs.dav_endpoint.read(cx).text());
    cfg.webdav_username = inputs.dav_user.read(cx).text().trim().to_owned();
    cfg.webdav_root = normalize_prefix(&inputs.dav_root.read(cx).text());
    cfg.device_name = inputs.device.read(cx).text().trim().to_owned();
    cfg.ignore_patterns = parse_ignore_text(&inputs.ignore.read(cx).text());
    let typed = match cfg.backend {
        Backend::S3 => inputs.s3_secret.read(cx).text(),
        Backend::WebDav => inputs.dav_password.read(cx).text(),
    };
    Some((cfg, typed))
}

/// Reads the E2EE passphrase currently typed in the form (empty if unchanged/unsupplied).
pub fn read_e2ee_typed(app: &RustdianApp, cx: &App) -> String {
    app.ext
        .sync
        .inputs
        .as_ref()
        .map(|i| i.e2ee_passphrase.read(cx).text())
        .unwrap_or_default()
}

/// Saves the form: validates when the sync is on, writes the secret to the credential manager and
/// the settings file. A disabled sync may be saved incomplete.
pub fn save(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some((cfg, typed)) = read_form(app, cx) else {
        return;
    };
    let typed_e2ee = read_e2ee_typed(app, cx);
    let root = app.vault.root_dir.clone();
    let folder = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("vault")
        .to_owned();
    let cfg = cfg.with_defaults(&folder, new_vault_id);
    let has_secret = !typed.is_empty() || secrets::exists(&cfg);
    let has_e2ee = !typed_e2ee.trim().is_empty() || secrets::e2ee_exists(&cfg);
    let mut note: Option<String> = None;
    if let Err(e) = cfg.validate_all(has_secret, has_e2ee) {
        if cfg.enabled {
            app.ext.sync.settings_msg = Some((false, e));
            cx.notify();
            return;
        }
        note = Some(format!("已保存，未启用同步。{e}"));
    }
    if !typed.is_empty() {
        match secrets::save(&cfg, &typed) {
            Ok(ok) => crate::ui::config_ui::check_permissions(app, ok),
            Err(e) => {
                app.ext.sync.settings_msg = Some((false, e));
                cx.notify();
                return;
            }
        }
    }
    if !typed_e2ee.trim().is_empty() {
        match secrets::save_e2ee(&cfg, typed_e2ee.trim()) {
            Ok(ok) => crate::ui::config_ui::check_permissions(app, ok),
            Err(e) => {
                app.ext.sync.settings_msg = Some((false, e));
                cx.notify();
                return;
            }
        }
    }
    match secrets::save_identity(&cfg) {
        Ok(ok) => crate::ui::config_ui::check_permissions(app, ok),
        Err(e) => {
            app.ext.sync.settings_msg = Some((false, e));
            cx.notify();
            return;
        }
    }
    if let Err(e) = cfg.save(&root) {
        app.ext.sync.settings_msg = Some((false, format!("无法保存同步设置：{e}")));
        cx.notify();
        return;
    }
    let stored = secrets::exists(&cfg);
    let display = secrets::display(&cfg);
    let e2ee_stored = secrets::e2ee_exists(&cfg);
    let e2ee_display = secrets::e2ee_display(&cfg);
    let s = &mut app.ext.sync;
    s.secret_display = display;
    s.e2ee_stored = e2ee_stored;
    s.e2ee_display = e2ee_display;
    s.saved = cfg.clone();
    s.draft = cfg;
    s.secret_stored = stored;
    s.config_error = None;
    s.settings_msg = Some(match note {
        Some(text) => (true, text),
        None => (true, "已保存".into()),
    });
    fill_inputs(app, cx);
    cx.notify();
}

/// Connection test on a background thread. Uses the typed secret, or the stored one.
pub fn test_connection(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some((cfg, typed)) = read_form(app, cx) else {
        return;
    };
    let typed_e2ee = read_e2ee_typed(app, cx);
    let over = test_override();
    if over.is_none() {
        let has_secret = !typed.is_empty() || secrets::exists(&cfg);
        let has_e2ee = !typed_e2ee.trim().is_empty() || secrets::e2ee_exists(&cfg);
        if let Err(e) = cfg.validate_all(has_secret, has_e2ee) {
            app.ext.sync.test = TestState::Failed(e);
            cx.notify();
            return;
        }
    }
    app.ext.sync.test = TestState::Running;
    cx.notify();
    spawn_blocking(
        cx,
        move || check_remote(cfg, typed, typed_e2ee),
        |app, result, cx| {
            app.ext.sync.test = match result {
                Ok(report) => TestState::Done(report),
                Err(e) => TestState::Failed(e),
            };
            cx.notify();
        },
    );
}

/// Blocking part of the connection test (runs on a background thread).
fn check_remote(
    cfg: SyncConfig,
    typed: String,
    typed_e2ee: String,
) -> Result<ConnectionReport, String> {
    Ok(service::open_store_with_e2ee(&cfg, &typed, &typed_e2ee)?.check_connection())
}

/// The 同步 category body.
pub fn render_settings_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let s = &app.ext.sync;
    let Some(inputs) = s.inputs.clone() else {
        return div().into_any_element();
    };
    let d = &s.draft;
    let s3 = d.backend == Backend::S3;

    let backend = segmented(
        &t,
        &Backend::LABELS,
        d.backend.index(),
        Rc::new(cx.listener(|this, i: &usize, _, cx| {
            this.ext.sync.draft.backend = Backend::from_index(*i);
            cx.notify();
        })),
    );

    let mut body = div()
        .flex()
        .flex_col()
        .w_full()
        .pb(px(16.0))
        .font_family(crate::ui::fonts::ui_name());

    let last = last_line(app);
    let dirty = read_form(app, cx).is_some_and(|(cfg, typed)| {
        !typed.is_empty() || !read_e2ee_typed(app, cx).trim().is_empty() || cfg != s.saved
    });
    let backend_label = Backend::LABELS
        .get(d.backend.index())
        .copied()
        .unwrap_or("S3");
    let e2ee_sub = if d.e2ee_enabled {
        crate::t!("sync-status-e2ee-on")
    } else {
        crate::t!("sync-status-e2ee-off")
    };
    let is_testing = matches!(s.test, TestState::Running);
    let is_syncing = s.service.running.is_some();
    let top_banner = if let Some(err) = &s.config_error {
        status_banner(
            &t,
            "alert-triangle",
            &crate::t!("sync-status-error-title"),
            Some(err.as_str()),
            BadgeKind::Danger,
            button_loading(
                &t,
                "sync-test-btn-err",
                &crate::t!("sync-test-connection"),
                ButtonKind::Secondary,
                ButtonSize::Medium,
                is_testing,
                Some("bolt"),
                cx.listener(|this, _, _, cx| {
                    test_connection(this, cx);
                }),
            ),
        )
    } else if s.saved.enabled {
        let sub = format!("{e2ee_sub} · {last}");
        status_banner(
            &t,
            "cloud",
            &crate::t!("sync-status-on-title", backend = backend_label),
            Some(&sub),
            BadgeKind::Ok,
            button_loading(
                &t,
                "sync-now-btn-top",
                &crate::t!("sync-sync-now"),
                ButtonKind::Primary,
                ButtonSize::Medium,
                is_syncing,
                Some("refresh"),
                cx.listener(|this, _, _, cx| {
                    super::open_modal(this, super::Modal::Sync);
                    super::start_run(this, super::service::RunKind::Manual, cx);
                    cx.notify();
                }),
            ),
        )
    } else {
        let sub = format!("{backend_label} · {e2ee_sub}");
        status_banner(
            &t,
            "cloud",
            &crate::t!("sync-status-off-title"),
            Some(&sub),
            BadgeKind::Warn,
            button_loading(
                &t,
                "sync-test-btn-off",
                &crate::t!("sync-test-connection"),
                ButtonKind::Secondary,
                ButtonSize::Medium,
                is_testing,
                Some("bolt"),
                cx.listener(|this, _, _, cx| {
                    test_connection(this, cx);
                }),
            ),
        )
    };
    body = body.child(top_banner);

    let presets: &[SyncPreset] = if s3 { S3_PRESETS } else { WEBDAV_PRESETS };
    let preset_row = option_rail(&t)
        .w_full()
        .children(presets.iter().map(|preset| {
            let preset = *preset;
            let active = s.preset_hint.as_deref() == Some(preset.hint);
            rail_option(
                &t,
                Some(preset.icon),
                preset.label,
                active,
                cx.listener(move |this, _, _, cx| {
                    if let Some((mut cfg, _)) = read_form(this, cx) {
                        cfg.apply_preset(&preset);
                        this.ext.sync.draft = cfg;
                        this.ext.sync.preset_hint = Some(preset.hint.to_owned());
                        fill_inputs(this, cx);
                        cx.notify();
                    }
                }),
            )
            .id(SharedString::from(format!("sync_preset_{}", preset.id)))
        }));

    let mut preset_content = div().flex().flex_col().gap(px(8.0)).child(preset_row);
    if let Some(hint) = s.preset_hint.as_deref() {
        preset_content =
            preset_content.child(callout_banner(&t, "info-circle", hint, BadgeKind::Accent));
    }
    let presets_block = form_block(
        &t,
        &crate::t!("sync-presets"),
        &crate::t!("sync-presets-desc"),
        Some("sparkles"),
        preset_content,
        false,
    );

    body = body.child(section_title_icon(
        &t,
        Some("cloud"),
        &crate::t!("sync-connection"),
    ));
    let mut conn_card = setting_card(&t)
        .child(form_row(
            &t,
            &crate::t!("sync-backend"),
            &crate::t!("sync-backend-desc"),
            backend,
            false,
        ))
        .child(presets_block);
    if s3 {
        conn_card = conn_card
            .child(form_row(
                &t,
                &crate::t!("sync-server-addr"),
                &crate::t!("sync-server-addr-desc-s3"),
                field(&t, &inputs.s3_endpoint),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-region"),
                &crate::t!("sync-region-desc"),
                field(&t, &inputs.s3_region),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-bucket"),
                &crate::t!("sync-bucket-desc"),
                field(&t, &inputs.s3_bucket),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-prefix"),
                &crate::t!("sync-prefix-desc"),
                field(&t, &inputs.s3_prefix),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-access-key-id"),
                &crate::t!("sync-access-key-id-desc"),
                field(&t, &inputs.s3_key),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-secret-access-key"),
                &crate::t!("sync-secret-desc"),
                crate::ui::config_ui::secret_control(
                    &t,
                    &s.secret_display,
                    field(&t, &inputs.s3_secret).into_any_element(),
                    cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| clear_secret(this, cx)),
                ),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-path-style"),
                &crate::t!("sync-path-style-desc"),
                toggle(
                    &t,
                    d.s3_path_style,
                    cx.listener(|this, _, _, cx| {
                        this.ext.sync.draft.s3_path_style = !this.ext.sync.draft.s3_path_style;
                        cx.notify();
                    }),
                ),
                true,
            ));
    } else {
        conn_card = conn_card
            .child(form_row(
                &t,
                &crate::t!("sync-server-addr"),
                &crate::t!("sync-server-addr-desc-dav"),
                field(&t, &inputs.dav_endpoint),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-username"),
                &crate::t!("sync-username-desc"),
                field(&t, &inputs.dav_user),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-password"),
                &crate::t!("sync-secret-desc"),
                crate::ui::config_ui::secret_control(
                    &t,
                    &s.secret_display,
                    field(&t, &inputs.dav_password).into_any_element(),
                    cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| clear_secret(this, cx)),
                ),
                false,
            ))
            .child(form_row(
                &t,
                &crate::t!("sync-dav-root"),
                &crate::t!("sync-dav-root-desc"),
                field(&t, &inputs.dav_root),
                true,
            ));
    }
    body = body.child(conn_card);

    body = body.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .pt(px(14.0))
            .pb(px(6.0))
            .child(
                section_title_icon(&t, Some("shield"), &crate::t!("sync-e2ee-section"))
                    .pt(px(0.0))
                    .pb(px(0.0)),
            )
            .child(if d.e2ee_enabled {
                badge(&t, &crate::t!("sync-badge-e2ee-on"), BadgeKind::Ok)
            } else {
                badge(&t, &crate::t!("sync-badge-e2ee-off"), BadgeKind::Neutral)
            }),
    );
    let mut e2ee_card = setting_card(&t).child(form_row(
        &t,
        &crate::t!("sync-e2ee-enable"),
        &crate::t!("sync-e2ee-enable-desc"),
        toggle(
            &t,
            d.e2ee_enabled,
            cx.listener(|this, _, _, cx| {
                this.ext.sync.draft.e2ee_enabled = !this.ext.sync.draft.e2ee_enabled;
                cx.notify();
            }),
        ),
        !d.e2ee_enabled,
    ));
    if d.e2ee_enabled {
        e2ee_card = e2ee_card
            .child(form_row(
                &t,
                &crate::t!("sync-e2ee-passphrase"),
                &crate::t!("sync-e2ee-passphrase-desc"),
                crate::ui::config_ui::secret_control(
                    &t,
                    &s.e2ee_display,
                    field(&t, &inputs.e2ee_passphrase).into_any_element(),
                    cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                        clear_e2ee_secret(this, cx);
                    }),
                ),
                false,
            ))
            .child(div().py(px(8.0)).child(callout_banner(
                &t,
                "alert-triangle",
                &crate::t!("sync-e2ee-warning"),
                BadgeKind::Warn,
            )));
    }
    body = body.child(e2ee_card);

    body = body.child(section_title_icon(
        &t,
        Some("refresh"),
        &crate::t!("sync-auto-sync-section"),
    ));
    let auto_card = setting_card(&t)
        .child(form_row(
            &t,
            &crate::t!("sync-enable"),
            &crate::t!("sync-enable-desc"),
            toggle(
                &t,
                d.enabled,
                cx.listener(|this, _, _, cx| {
                    this.ext.sync.draft.enabled = !this.ext.sync.draft.enabled;
                    cx.notify();
                }),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("sync-periodic"),
            &crate::t!("sync-periodic-desc"),
            toggle(
                &t,
                d.auto_sync,
                cx.listener(|this, _, _, cx| {
                    this.ext.sync.draft.auto_sync = !this.ext.sync.draft.auto_sync;
                    cx.notify();
                }),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("sync-interval"),
            &crate::t!("sync-interval-desc"),
            segmented(
                &t,
                &Interval::labels(),
                d.interval.index(),
                Rc::new(cx.listener(|this, i: &usize, _, cx| {
                    this.ext.sync.draft.interval = Interval::from_index(*i);
                    cx.notify();
                })),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("sync-on-save"),
            &crate::t!("sync-on-save-desc"),
            toggle(
                &t,
                d.sync_on_save,
                cx.listener(|this, _, _, cx| {
                    this.ext.sync.draft.sync_on_save = !this.ext.sync.draft.sync_on_save;
                    cx.notify();
                }),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("sync-debounce"),
            &crate::t!("sync-debounce-desc"),
            segmented(
                &t,
                &super::config::debounce_labels(),
                debounce_index(d.save_debounce_secs),
                Rc::new(cx.listener(|this, i: &usize, _, cx| {
                    let secs = DEBOUNCE_CHOICES.get(*i).copied().unwrap_or(10);
                    this.ext.sync.draft.save_debounce_secs = secs;
                    cx.notify();
                })),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("sync-on-start"),
            &crate::t!("sync-on-start-desc"),
            toggle(
                &t,
                d.sync_on_start,
                cx.listener(|this, _, _, cx| {
                    this.ext.sync.draft.sync_on_start = !this.ext.sync.draft.sync_on_start;
                    cx.notify();
                }),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("sync-on-exit"),
            &crate::t!("sync-on-exit-desc"),
            toggle(
                &t,
                d.sync_on_exit,
                cx.listener(|this, _, _, cx| {
                    this.ext.sync.draft.sync_on_exit = !this.ext.sync.draft.sync_on_exit;
                    cx.notify();
                }),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("sync-device-name"),
            &crate::t!("sync-device-name-desc"),
            field(&t, &inputs.device),
            true,
        ));
    body = body.child(auto_card);

    body = body.child(section_title_icon(
        &t,
        Some("sliders"),
        &crate::t!("sync-ignore-rules"),
    ));
    body = body.child(
        setting_card(&t)
            .py(px(12.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(t.tx3)
                    .pb(px(8.0))
                    .child(SharedString::from(crate::t!("sync-ignore-desc"))),
            )
            .child(
                div()
                    .h(px(96.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(t.border_default)
                    .bg(t.surface)
                    .overflow_hidden()
                    .child(inputs.ignore.clone()),
            ),
    );

    let (msg_ok, msg) = match &s.settings_msg {
        Some((ok, text)) => (*ok, Some(text.clone())),
        None => (true, None),
    };
    body = body.child(
        div().pt(px(12.0)).child(
            setting_card(&t)
                .py(px(12.0))
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.tx3)
                                .child(SharedString::from(last)),
                        )
                        .when(dirty, |d| {
                            d.child(badge(
                                &t,
                                &crate::t!("sync-unsaved-changes"),
                                BadgeKind::Warn,
                            ))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(button_loading(
                            &t,
                            "sync-test-btn-footer",
                            &crate::t!("sync-test-connection"),
                            ButtonKind::Secondary,
                            ButtonSize::Medium,
                            is_testing,
                            Some("bolt"),
                            cx.listener(|this, _, _, cx| {
                                test_connection(this, cx);
                            }),
                        ))
                        .child(button_loading(
                            &t,
                            "sync-now-btn-spin",
                            &crate::t!("sync-sync-now"),
                            ButtonKind::Secondary,
                            ButtonSize::Medium,
                            is_syncing,
                            Some("refresh"),
                            cx.listener(|this, _, _, cx| {
                                super::open_modal(this, super::Modal::Sync);
                                super::start_run(this, super::service::RunKind::Manual, cx);
                                cx.notify();
                            }),
                        ))
                        .child(button(
                            &t,
                            &crate::t!("sync-save-settings"),
                            ButtonKind::Primary,
                            Some("check"),
                            cx.listener(|this, _, _, cx| {
                                save(this, cx);
                            }),
                        )),
                )
                .children(msg.map(|text| note_line(&t, msg_ok, &text))),
        ),
    );

    if let Some(card) = test_card(&t, &s.test) {
        body = body.child(card);
    }

    body = body.child(section_title_icon(
        &t,
        Some("alert-triangle"),
        &crate::t!("sync-danger-zone"),
    ));
    body = body.child(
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
                                                "sync-reset-state"
                                            ))),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(t.tx3)
                                            .child(SharedString::from(crate::t!(
                                                "sync-reset-state-desc"
                                            ))),
                                    ),
                            ),
                    )
                    .child(button(
                        &t,
                        &crate::t!("sync-reset-btn"),
                        ButtonKind::Danger,
                        Some("trash"),
                        cx.listener(|this, _, _, cx| {
                            this.ext.sync.confirm = Some(Confirm::Reset);
                            cx.notify();
                        }),
                    )),
            ),
    );

    body.into_any_element()
}

/// Line of text under the settings buttons. Success is soft green, errors use red callout.
fn note_line(t: &ActiveTheme, ok: bool, text: &str) -> AnyElement {
    callout_banner(
        t,
        if ok { "check" } else { "alert-triangle" },
        text,
        if ok { BadgeKind::Ok } else { BadgeKind::Danger },
    )
    .into_any_element()
}

/// One text field in a form row (30px high).
fn field(_t: &ActiveTheme, input: &Entity<LineInput>) -> impl IntoElement + use<> {
    div().w(px(260.0)).flex_none().child(input.clone())
}

/// "Last sync" summary above the buttons.
fn last_line(app: &RustdianApp) -> String {
    let s = &app.ext.sync;
    if !s.saved.enabled {
        return "同步未启用".into();
    }
    match (s.last_ok_ms, s.service.last.as_ref()) {
        (Some(ms), Some(last)) => format!(
            "上次同步：{} · {}",
            super::schedule::relative_zh(jiyue_sync::state::now_ms(), ms),
            super::schedule::report_summary(&last.report)
        ),
        (Some(ms), None) => format!(
            "上次同步：{}",
            super::schedule::relative_zh(jiyue_sync::state::now_ms(), ms)
        ),
        _ => "尚未同步".into(),
    }
}

/// Report card for the connection test, or `None` before the first test.
fn test_card(t: &ActiveTheme, test: &TestState) -> Option<AnyElement> {
    let report = match test {
        TestState::Idle => return None,
        TestState::Running => {
            return Some(
                setting_card(t)
                    .mt(px(8.0))
                    .py(px(11.0))
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(28.0))
                                    .rounded(px(RADIUS_M))
                                    .bg(t.ac_soft)
                                    .child(spinner(t, 14.0)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(t.tx2)
                                    .child("正在测试连接…"),
                            ),
                    )
                    .child(indeterminate_progress_bar(t, "sync-test-bar"))
                    .into_any_element(),
            );
        }
        TestState::Failed(e) => {
            return Some(
                div()
                    .pt(px(8.0))
                    .child(callout_banner(
                        t,
                        "alert-triangle",
                        &format!("连接测试失败：{e}"),
                        BadgeKind::Danger,
                    ))
                    .into_any_element(),
            );
        }
        TestState::Done(report) => report,
    };
    let row = |label: &str, value: &str, kind: BadgeKind, last: bool| {
        let mut r = div()
            .flex()
            .items_center()
            .justify_between()
            .py(px(6.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(t.tx)
                    .child(SharedString::from(label.to_owned())),
            )
            .child(badge(t, value, kind));
        if !last {
            r = r.border_b_1().border_color(t.line_soft);
        }
        r
    };
    let mut card = setting_card(t)
        .mt(px(8.0))
        .py(px(10.0))
        .font_weight(FontWeight::NORMAL)
        .child(row(
            "可连接",
            yes_no(report.reachable),
            ok_kind(report.reachable),
            false,
        ))
        .child(row(
            "可列出",
            yes_no(report.can_list),
            ok_kind(report.can_list),
            false,
        ))
        .child(row(
            "可写入",
            yes_no(report.can_write),
            ok_kind(report.can_write),
            false,
        ))
        .child(row(
            "可删除",
            yes_no(report.can_delete),
            ok_kind(report.can_delete),
            false,
        ))
        .child(row(
            "版本控制",
            if report.supports_versions {
                "已开启"
            } else {
                "未开启"
            },
            ok_kind(report.supports_versions),
            false,
        ))
        .child(row(
            "条件写入",
            if report.conditional_put_supported {
                "支持"
            } else {
                "不支持"
            },
            ok_kind(report.conditional_put_supported),
            true,
        ));
    if !report.supports_versions {
        card = card.child(div().pt(px(8.0)).child(callout_banner(
            t,
            "info-circle",
            "在桶上开启版本控制后，才能恢复历史版本。应用不会修改桶的设置。",
            BadgeKind::Neutral,
        )));
    } else if report.message.contains("s3:ListBucketVersions") {
        card = card.child(div().pt(px(8.0)).child(callout_banner(
            t,
            "alert-triangle",
            "桶已开启版本控制，但策略缺少 s3:ListBucketVersions 权限：日常同步与删除不受影响；如需查看远端历史版本，请在桶级策略中添加 s3:ListBucketVersions。",
            BadgeKind::Warn,
        )));
    }
    if !report.conditional_put_supported {
        card = card.child(div().pt(px(6.0)).child(callout_banner(
            t,
            "alert-triangle",
            "服务器不支持条件写入，两台设备同时修改时可能互相覆盖。",
            BadgeKind::Warn,
        )));
    }
    if !report.message.is_empty() {
        card = card.child(
            div()
                .pt(px(4.0))
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(report.message.clone())),
        );
    }
    Some(card.into_any_element())
}

fn yes_no(v: bool) -> &'static str {
    if v { "是" } else { "否" }
}

fn ok_kind(v: bool) -> BadgeKind {
    if v { BadgeKind::Ok } else { BadgeKind::Warn }
}

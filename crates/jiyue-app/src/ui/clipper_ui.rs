//! Generic URL web clipper modal.
//!
//! Fetches an `http://` / `https://` page on a background thread, extracts its main article as
//! Markdown, optionally downloads embedded remote images (`<= 5 MB`) into the vault's attachment
//! folder while rewriting links via `rewrite_markdown_images`, writes the note atomically under
//! the chosen target folder (default `Clippings`), reloads the vault, and opens the new note.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use gpui::{AnyElement, Context, Entity, KeyDownEvent, Subscription, Window, div, prelude::*, px};
use jiyue_core::daily::Date;
use jiyue_core::fsops;
use jiyue_miniflux::web_clip::{fetch_web_article, render_web_clip_note, validate_clip_url};
use jiyue_miniflux::{normalize_folder, rewrite_markdown_images, sanitize_filename_stem};

use crate::theme::ActiveTheme;
use crate::ui::attach_ui;
use crate::ui::ext::{ExtEvent, ToastKind};
use crate::ui::files_ui;
use crate::ui::miniflux_reader;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, ButtonSize, IconBtnSize, button_loading, button_sized, form_block,
    form_row, icon_button_sized, spinner, status_banner, toggle,
};
use crate::ui::widgets::line_input::{LineInput, LineInputEvent};
use crate::ui::widgets::overlay;
use crate::{RustdianApp, ViewportMode};

/// Default vault-relative folder for generic web clippings.
pub const DEFAULT_WEB_CLIP_FOLDER: &str = "Clippings";

/// Commands handled by the web clipper module.
#[derive(Clone, Debug)]
pub enum Command {
    Open,
}

/// Module state owned by `ExtState::clipper`.
pub struct State {
    pub open: bool,
    pub busy: bool,
    pub download_images: bool,
    pub folder: String,
    pub error: Option<String>,
    pub url_input: Option<Entity<LineInput>>,
    pub folder_input: Option<Entity<LineInput>>,
    pub focus_pending: bool,
    subs: Vec<Subscription>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            busy: false,
            download_images: true,
            folder: DEFAULT_WEB_CLIP_FOLDER.to_string(),
            error: None,
            url_input: None,
            folder_input: None,
            focus_pending: false,
            subs: Vec::new(),
        }
    }
}

/// Initializes the clipper inputs lazily or during app start-up.
pub fn init(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    ensure_inputs(app, cx);
}

/// Keeps input colors synced with theme switches.
pub fn on_event(app: &mut RustdianApp, ev: &ExtEvent, cx: &mut Context<RustdianApp>) {
    if matches!(ev, ExtEvent::ThemeChanged) {
        let t = app.theme;
        for inp in [&app.ext.clipper.url_input, &app.ext.clipper.folder_input]
            .into_iter()
            .flatten()
        {
            inp.update(cx, |i, cx| i.set_theme(t, cx));
        }
    }
}

/// True while the web clipper dialog is open.
pub fn overlay_open(app: &RustdianApp) -> bool {
    app.ext.clipper.open
}

/// Focuses the URL field on the frame after the modal opens.
pub fn focus_on_open(app: &mut RustdianApp, window: &mut Window, cx: &mut Context<RustdianApp>) {
    if !app.ext.clipper.focus_pending {
        return;
    }
    app.ext.clipper.focus_pending = false;
    if let Some(input) = app.ext.clipper.url_input.clone() {
        input.update(cx, |i, cx| i.focus(window, cx));
    }
}

/// Dispatches a `Command` into the web clipper module.
pub fn run(app: &mut RustdianApp, cmd: Command, cx: &mut Context<RustdianApp>) {
    match cmd {
        Command::Open => open_dialog(app, cx),
    }
    cx.notify();
}

/// Handles Escape while the clipper dialog is open.
pub fn handle_key(app: &mut RustdianApp, ev: &KeyDownEvent, cx: &mut Context<RustdianApp>) -> bool {
    if !app.ext.clipper.open || !overlay::is_escape(ev) {
        return false;
    }
    close_dialog(app);
    cx.notify();
    true
}

/// Renders the web clipper modal when open.
pub fn overlay(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Option<AnyElement> {
    if !app.ext.clipper.open {
        return None;
    }
    let t = app.theme;
    let busy = app.ext.clipper.busy;
    let download_images = app.ext.clipper.download_images;
    let banner = render_status_banner(&t, app, cx);

    let url_field: AnyElement = match &app.ext.clipper.url_input {
        Some(inp) => inp.clone().into_any_element(),
        None => div().into_any_element(),
    };
    let folder_field: AnyElement = match &app.ext.clipper.folder_input {
        Some(inp) => div().w(px(210.0)).child(inp.clone()).into_any_element(),
        None => div().into_any_element(),
    };

    let body = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .font_family(crate::ui::fonts::ui_name())
        .child(div().pb(px(6.0)).child(banner))
        .child(form_block(
            &t,
            &crate::t!("clipper-url-label"),
            &crate::t!("clipper-url-desc"),
            Some("link"),
            url_field,
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("clipper-folder-label"),
            &crate::t!("clipper-folder-desc"),
            folder_field,
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("clipper-images-label"),
            &crate::t!("clipper-images-desc"),
            toggle(
                &t,
                download_images,
                cx.listener(|this, _, _, cx| {
                    if !this.ext.clipper.busy {
                        this.ext.clipper.download_images = !this.ext.clipper.download_images;
                        cx.notify();
                    }
                }),
            ),
            true,
        ));

    let submit_label = if busy {
        crate::t!("clipper-btn-clipping")
    } else {
        crate::t!("clipper-btn-clip")
    };
    let footer = vec![
        button_sized(
            &t,
            &crate::t!("clipper-btn-cancel"),
            ButtonKind::Ghost,
            ButtonSize::Medium,
            None,
            cx.listener(|this, _, _, cx| {
                close_dialog(this);
                cx.notify();
            }),
        )
        .into_any_element(),
        button_loading(
            &t,
            "clipper-submit-spin",
            &submit_label,
            ButtonKind::Primary,
            ButtonSize::Medium,
            busy,
            Some("download"),
            cx.listener(|this, _, _, cx| {
                submit_clip(this, cx);
            }),
        )
        .into_any_element(),
    ];

    let on_close = cx.listener(|this: &mut RustdianApp, _, _, cx| {
        close_dialog(this);
        cx.notify();
    });
    Some(overlay::modal(
        &t,
        &crate::t!("clipper-title"),
        body,
        footer,
        520.0,
        on_close,
    ))
}

fn render_status_banner(
    t: &ActiveTheme,
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
) -> AnyElement {
    if app.ext.clipper.busy {
        status_banner(
            t,
            "globe",
            &crate::t!("clipper-status-busy-title"),
            Some(&crate::t!("clipper-status-busy-desc")),
            BadgeKind::Accent,
            spinner(t, 16.0),
        )
        .into_any_element()
    } else if let Some(err) = app.ext.clipper.error.as_deref() {
        status_banner(
            t,
            "alert-triangle",
            &crate::t!("clipper-status-error-title"),
            Some(err),
            BadgeKind::Danger,
            icon_button_sized(
                t,
                "x",
                IconBtnSize::Small,
                cx.listener(|this, _, _, cx| {
                    this.ext.clipper.error = None;
                    if let Some(inp) = this.ext.clipper.url_input.clone() {
                        inp.update(cx, |i, cx| i.set_error(false, cx));
                    }
                    cx.notify();
                }),
            ),
        )
        .into_any_element()
    } else {
        status_banner(
            t,
            "globe",
            &crate::t!("clipper-status-ready-title"),
            Some(&crate::t!("clipper-status-ready-desc")),
            BadgeKind::Neutral,
            div(),
        )
        .into_any_element()
    }
}

fn ensure_inputs(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let t = app.theme;
    if app.ext.clipper.url_input.is_none() {
        let url_input = cx.new(|cx| {
            let mut inp = LineInput::new(cx, crate::t!("clipper-url-placeholder"));
            inp.set_theme(t, cx);
            inp
        });
        let sub = cx.subscribe(
            &url_input,
            |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| match ev {
                LineInputEvent::Changed(_) => {
                    if this.ext.clipper.error.is_some() {
                        this.ext.clipper.error = None;
                        if let Some(inp) = this.ext.clipper.url_input.clone() {
                            inp.update(cx, |i, cx| i.set_error(false, cx));
                        }
                        cx.notify();
                    }
                }
                LineInputEvent::Submit(_) => submit_clip(this, cx),
                LineInputEvent::Cancel => {
                    close_dialog(this);
                    cx.notify();
                }
            },
        );
        app.ext.clipper.subs.push(sub);
        app.ext.clipper.url_input = Some(url_input);
    }

    if app.ext.clipper.folder_input.is_none() {
        let initial_folder = normalized_clip_folder(&app.ext.clipper.folder);
        let folder_input = cx.new(|cx| {
            let mut inp = LineInput::new(cx, DEFAULT_WEB_CLIP_FOLDER);
            inp.set_theme(t, cx);
            inp.set_text(&initial_folder, cx);
            inp
        });
        let sub = cx.subscribe(
            &folder_input,
            |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| match ev {
                LineInputEvent::Changed(text) => {
                    this.ext.clipper.folder = text.clone();
                }
                LineInputEvent::Submit(_) => submit_clip(this, cx),
                LineInputEvent::Cancel => {
                    close_dialog(this);
                    cx.notify();
                }
            },
        );
        app.ext.clipper.subs.push(sub);
        app.ext.clipper.folder_input = Some(folder_input);
    }
}

fn open_dialog(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    ensure_inputs(app, cx);
    let prefill = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .and_then(|raw| detect_clipboard_url(&raw));

    if let Some(inp) = app.ext.clipper.url_input.clone() {
        inp.update(cx, |i, cx| {
            i.set_error(false, cx);
            match prefill.as_deref() {
                Some(url) => {
                    i.set_text(url, cx);
                    i.select_all(cx);
                }
                None => i.set_text("", cx),
            }
        });
    }

    let folder = normalized_clip_folder(&app.ext.clipper.folder);
    app.ext.clipper.folder = folder.clone();
    if let Some(inp) = app.ext.clipper.folder_input.clone() {
        inp.update(cx, |i, cx| i.set_text(&folder, cx));
    }

    app.ext.clipper.open = true;
    app.ext.clipper.error = None;
    app.ext.clipper.focus_pending = true;
}

fn close_dialog(app: &mut RustdianApp) {
    app.ext.clipper.open = false;
    app.ext.clipper.focus_pending = false;
    app.ext.clipper.error = None;
}

fn submit_clip(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if app.ext.clipper.busy {
        return;
    }
    let raw_url = app
        .ext
        .clipper
        .url_input
        .as_ref()
        .map(|i| i.read(cx).text())
        .unwrap_or_default();
    let url = match validate_clip_url(&raw_url) {
        Ok(valid) => valid,
        Err(_) => {
            app.ext.clipper.error = Some(crate::t!("clipper-err-invalid-url"));
            if let Some(inp) = app.ext.clipper.url_input.clone() {
                inp.update(cx, |i, cx| i.set_error(true, cx));
            }
            cx.notify();
            return;
        }
    };

    let raw_folder = app
        .ext
        .clipper
        .folder_input
        .as_ref()
        .map(|i| i.read(cx).text())
        .unwrap_or_else(|| app.ext.clipper.folder.clone());
    let folder = normalized_clip_folder(&raw_folder);
    app.ext.clipper.folder = folder.clone();

    let root = app.vault.root_dir.clone();
    let download_images = app.ext.clipper.download_images;
    let attach_settings = app.ext.attach.settings.clone();
    let now = attach_ui::import::now_stamp();
    let stamp_id = jiyue_history::system_now_ms().max(0);
    let today = Date::today();
    let clipped_date = format!("{:04}-{:02}-{:02}", today.year, today.month, today.day);
    let mut name_taken: HashSet<String> = app
        .ext
        .attach
        .files
        .files
        .iter()
        .map(|f| attach_ui::resolve::basename(f).to_string())
        .collect();

    app.ext.clipper.busy = true;
    app.ext.clipper.error = None;
    if let Some(inp) = app.ext.clipper.url_input.clone() {
        inp.update(cx, |i, cx| i.set_error(false, cx));
    }
    cx.notify();

    cx.spawn(async move |this, cx| {
        let task_res = cx
            .background_executor()
            .spawn(async move {
                let article = fetch_web_article(&url)?;
                let rel = allocate_web_clip_path(&root, &folder, &article.title, stamp_id)?;
                let mut saved_images = 0usize;

                let rewritten_body = if download_images {
                    let mut url_map: HashMap<String, Option<String>> = HashMap::new();
                    let mut seq = 0usize;
                    let (rewritten, count) =
                        rewrite_markdown_images(&article.markdown, |_alt, img_url| {
                            if let Some(cached) = url_map.get(img_url) {
                                return cached.clone();
                            }
                            let localized = (|| {
                                let (bytes, ext) =
                                    miniflux_reader::load_or_fetch_image_bytes(img_url)?;
                                seq += 1;
                                let suggested = format!("clip-{stamp_id}-{seq}.{ext}");
                                let plan = jiyue_md::attach::plan_import_checked(
                                    &attach_settings,
                                    &rel,
                                    Some(&suggested),
                                    &bytes,
                                    now,
                                    &|r| fs::read(root.join(r)).ok(),
                                    &|f| name_taken.contains(f),
                                );
                                jiyue_md::attach::write_import(&root, &plan, &bytes).ok()?;
                                let fname =
                                    attach_ui::resolve::basename(&plan.dest_rel).to_string();
                                name_taken.insert(fname);
                                Some(plan.link_text)
                            })();
                            url_map.insert(img_url.to_string(), localized.clone());
                            localized
                        });
                    saved_images = count;
                    Some(rewritten)
                } else {
                    None
                };

                let doc = render_web_clip_note(&article, &clipped_date, rewritten_body.as_deref());
                let abs = root.join(&rel);
                if let Some(parent) = abs.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fsops::write_atomic(&abs, doc.as_bytes()).map_err(|e| e.to_string())?;
                Ok::<_, String>((rel, doc, saved_images))
            })
            .await;

        let _ = this.update(cx, |app, cx| {
            app.ext.clipper.busy = false;
            match task_res {
                Ok((rel, doc, saved_images)) => {
                    close_dialog(app);
                    app.ext.files.last_written.insert(rel.clone(), doc);
                    files_ui::actions::reload(app, &[], cx);
                    if saved_images > 0 {
                        app.toast(
                            ToastKind::Success,
                            crate::t!(
                                "clipper-toast-saved-images",
                                path = rel.as_str(),
                                count = saved_images
                            ),
                        );
                    } else {
                        app.toast(
                            ToastKind::Success,
                            crate::t!("clipper-toast-saved", path = rel.as_str()),
                        );
                    }
                    if let Some(idx) = app.note_index(&rel) {
                        app.viewport_mode = ViewportMode::Editor;
                        app.open_note_by_index(idx);
                    }
                }
                Err(err) => {
                    app.ext.clipper.error = Some(err);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Returns a trimmed clipboard string when it looks like a valid `http://` / `https://` URL.
pub fn detect_clipboard_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return None;
    }
    validate_clip_url(trimmed).ok()
}

fn normalized_clip_folder(raw: &str) -> String {
    normalize_folder(raw, DEFAULT_WEB_CLIP_FOLDER)
}

fn allocate_web_clip_path(
    root: &Path,
    folder: &str,
    title: &str,
    stamp_id: i64,
) -> Result<String, String> {
    let clean_dir = normalized_clip_folder(folder);
    let stem = sanitize_filename_stem(title, stamp_id);
    for n in 0..1000u32 {
        let candidate = if n == 0 {
            format!("{stem}.md")
        } else {
            format!("{stem} {n}.md")
        };
        let rel = if clean_dir.is_empty() {
            candidate
        } else {
            format!("{clean_dir}/{candidate}")
        };
        fsops::safe_rel_path(&rel).map_err(|e| e.to_string())?;
        if !root.join(&rel).exists() {
            return Ok(rel);
        }
    }
    let fallback = if clean_dir.is_empty() {
        format!("clip-{stamp_id}.md")
    } else {
        format!("{clean_dir}/clip-{stamp_id}.md")
    };
    fsops::safe_rel_path(&fallback).map_err(|e| e.to_string())?;
    Ok(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_clipboard_url_prefills_only_valid_web_urls() {
        assert_eq!(
            detect_clipboard_url("  https://example.com/article  ").as_deref(),
            Some("https://example.com/article")
        );
        assert_eq!(
            detect_clipboard_url("http://localhost:3000/post").as_deref(),
            Some("http://localhost:3000/post")
        );
        assert_eq!(detect_clipboard_url("plain text"), None);
        assert_eq!(detect_clipboard_url("file:///C:/a.txt"), None);
        assert_eq!(detect_clipboard_url("https://a.com\nhttps://b.com"), None);
    }

    #[test]
    fn allocate_web_clip_path_avoids_collisions_and_traversal() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("jiyue-web-clipper-test-{nanos}"));
        let dir = root.join(DEFAULT_WEB_CLIP_FOLDER);
        fs::create_dir_all(&dir).expect("mkdir");

        let p1 = allocate_web_clip_path(&root, "../evil", "Test: Note?", 42).expect("p1");
        assert_eq!(p1, "Clippings/Test Note.md");
        fs::write(root.join(&p1), b"x").expect("write");

        let p2 = allocate_web_clip_path(&root, "Clippings", "Test: Note?", 42).expect("p2");
        assert_eq!(p2, "Clippings/Test Note 1.md");

        let _ = fs::remove_dir_all(&root);
    }
}

//! Standalone native GPUI progress window for Jiyue self-updates (`--apply-update`).
//!
//! Spawned from a self-copied temporary helper binary so the main app can exit cleanly while
//! this window remains visible, showing real extraction/copying/installer progress, completion
//! feedback, and actionable error recovery (retry, open log, relaunch previous version).

use std::time::Duration;

use futures_channel::mpsc;
use futures_util::StreamExt;
use gpui::{
    App, Bounds, Context, FontWeight, IntoElement, SharedString, Window, WindowBounds,
    WindowControlArea, WindowOptions, div, prelude::*, px, size,
};

use crate::config_store;
use crate::i18n;
use crate::theme::{ActiveTheme, RADIUS_L, RADIUS_M, ThemeKind};
use crate::ui::assets::Assets;
use crate::ui::ext;
use crate::ui::sidebar::logo_mark;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, ButtonSize, IconBtnSize, badge, button_sized, callout_banner,
    icon_badge_box, icon_button_sized, indeterminate_progress_bar, progress_bar, spinner,
};
use crate::update::{self, InstallOutcome, InstallStage, UpdaterArgs};

const WIN_W: f32 = 460.0;
const WIN_H: f32 = 300.0;

#[derive(Clone, Debug)]
enum UiStage {
    Running {
        label: String,
        fraction: Option<f32>,
    },
    Done {
        manual_mac_dmg: bool,
    },
    Failed(String),
}

struct UpdaterView {
    theme: ActiveTheme,
    args: UpdaterArgs,
    stage: UiStage,
    run_id: u64,
    ready_signaled: bool,
}

impl UpdaterView {
    fn new(args: UpdaterArgs, theme: ActiveTheme, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            theme,
            args,
            stage: UiStage::Running {
                label: crate::t!("updater-step-wait"),
                fraction: Some(0.08),
            },
            run_id: 0,
            ready_signaled: false,
        };
        this.signal_ready_once();
        this.start_job(cx);
        this
    }

    fn can_close(&self) -> bool {
        self.args.demo || !matches!(self.stage, UiStage::Running { .. })
    }

    fn signal_ready_once(&mut self) {
        if self.ready_signaled {
            return;
        }
        self.ready_signaled = true;
        if let Some(ref flag) = self.args.ready_file {
            if let Some(parent) = flag.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(flag, b"ready");
        }
    }

    fn start_job(&mut self, cx: &mut Context<Self>) {
        self.run_id += 1;
        let run_id = self.run_id;
        self.stage = UiStage::Running {
            label: crate::t!("updater-step-wait"),
            fraction: Some(0.08),
        };
        cx.notify();

        if self.args.demo {
            self.start_demo(run_id, cx);
        } else {
            self.start_real(run_id, cx);
        }
    }

    fn preview_failure(&mut self, cx: &mut Context<Self>) {
        self.run_id += 1;
        self.stage = UiStage::Failed(crate::t!("updater-demo-error-sample"));
        cx.notify();
    }

    fn start_demo(&mut self, run_id: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let sleep_ms = async |ms: u64, cx: &gpui::AsyncApp| {
                cx.background_executor()
                    .timer(Duration::from_millis(ms))
                    .await;
            };
            let set_stage = |cx: &mut gpui::AsyncApp, stage: UiStage| -> bool {
                this.update(cx, |view, cx| {
                    if view.run_id != run_id {
                        return false;
                    }
                    view.stage = stage;
                    cx.notify();
                    true
                })
                .unwrap_or(false)
            };

            sleep_ms(600, cx).await;
            if !set_stage(
                cx,
                UiStage::Running {
                    label: crate::t!("updater-step-extract"),
                    fraction: Some(0.32),
                },
            ) {
                return;
            }
            sleep_ms(650, cx).await;

            let total = 12usize;
            for done in 1..=total {
                let fraction = 0.36 + 0.60 * (done as f32 / total as f32);
                if !set_stage(
                    cx,
                    UiStage::Running {
                        label: crate::t!("updater-step-copy", done = done, total = total),
                        fraction: Some(fraction),
                    },
                ) {
                    return;
                }
                sleep_ms(115, cx).await;
            }

            let _ = set_stage(
                cx,
                UiStage::Done {
                    manual_mac_dmg: false,
                },
            );
        })
        .detach();
    }

    fn start_real(&mut self, run_id: u64, cx: &mut Context<Self>) {
        let args = self.args.clone();
        let (tx, mut rx) = mpsc::unbounded::<update::InstallProgress>();

        let progress_view = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            while let Some(prog) = rx.next().await {
                let alive = progress_view
                    .update(cx, |view, cx| {
                        if view.run_id != run_id {
                            return;
                        }
                        let label = match prog.stage {
                            InstallStage::WaitingParent => crate::t!("updater-step-wait"),
                            InstallStage::Extracting if prog.total > 0 => crate::t!(
                                "updater-step-extract-progress",
                                done = prog.done,
                                total = prog.total
                            ),
                            InstallStage::Extracting => crate::t!("updater-step-extract"),
                            InstallStage::CopyingFiles => {
                                crate::t!("updater-step-copy", done = prog.done, total = prog.total)
                            }
                            InstallStage::RollingBack => crate::t!("updater-step-rollback"),
                            InstallStage::InstallingMsi => crate::t!("updater-step-install-msi"),
                            InstallStage::OpeningDmg => crate::t!("updater-step-install-dmg"),
                            InstallStage::PreparingLinux => crate::t!("updater-step-install-linux"),
                        };
                        view.stage = UiStage::Running {
                            label,
                            fraction: prog.fraction,
                        };
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();

        let args_for_bg = args.clone();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    update::run_install_step(&args_for_bg, move |p| {
                        let _ = tx.unbounded_send(p);
                    })
                })
                .await;

            match outcome {
                Ok(InstallOutcome::ManualMacDmg) => {
                    let _ = this.update(cx, |view, cx| {
                        if view.run_id == run_id {
                            view.stage = UiStage::Done {
                                manual_mac_dmg: true,
                            };
                            cx.notify();
                        }
                    });
                }
                Ok(InstallOutcome::RelaunchTarget(target)) => {
                    let still_current = this
                        .update(cx, |view, cx| {
                            if view.run_id != run_id {
                                return false;
                            }
                            view.stage = UiStage::Done {
                                manual_mac_dmg: false,
                            };
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !still_current {
                        return;
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(700))
                        .await;
                    if let Err(err) = update::relaunch_target(&target, &args.from_version) {
                        let _ = this.update(cx, |view, cx| {
                            if view.run_id == run_id {
                                view.stage = UiStage::Failed(err);
                                cx.notify();
                            }
                        });
                        return;
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    cx.update(|cx| cx.quit());
                }
                Err(err) => {
                    let _ = this.update(cx, |view, cx| {
                        if view.run_id == run_id {
                            view.stage = UiStage::Failed(err);
                            cx.notify();
                        }
                    });
                }
            }
        })
        .detach();
    }
}

impl Render for UpdaterView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let is_demo = self.args.demo;
        let can_close = self.can_close();

        let (heading, icon_name, badge_kind) = match &self.stage {
            UiStage::Running { .. } => {
                (crate::t!("updater-heading"), "arrow-up", BadgeKind::Accent)
            }
            UiStage::Done { .. } => (crate::t!("updater-heading-done"), "check", BadgeKind::Ok),
            UiStage::Failed(_) => (
                crate::t!("updater-heading-failed"),
                "alert-triangle",
                BadgeKind::Danger,
            ),
        };

        let ver_chip = if !self.args.from_version.is_empty() && !self.args.to_version.is_empty() {
            format!("v{} -> v{}", self.args.from_version, self.args.to_version)
        } else if !self.args.to_version.is_empty() {
            format!("v{}", self.args.to_version)
        } else {
            String::new()
        };

        let titlebar = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(38.0))
            .px(px(14.0))
            .window_control_area(WindowControlArea::Drag)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(logo_mark())
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.tx2)
                            .child(SharedString::from(crate::t!("updater-window-title"))),
                    )
                    .when(is_demo, |d| {
                        d.child(badge(&t, &crate::t!("updater-demo-badge"), BadgeKind::Warn))
                    }),
            )
            .when(can_close, |d| {
                d.child(icon_button_sized(
                    &t,
                    "x",
                    IconBtnSize::Small,
                    cx.listener(|_, _, _, cx| {
                        cx.quit();
                    }),
                ))
            });

        let header = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(icon_badge_box(&t, icon_name, badge_kind, 38.0))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.tx)
                            .truncate()
                            .child(SharedString::from(heading)),
                    )
                    .when(!ver_chip.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.tx3)
                                .child(SharedString::from(ver_chip)),
                        )
                    }),
            );

        let body: gpui::AnyElement = match &self.stage {
            UiStage::Running { label, fraction } => {
                let pct_text = fraction
                    .map(|f| format!("{:.0}%", (f * 100.0).clamp(0.0, 100.0)))
                    .unwrap_or_default();
                let bar = match fraction {
                    Some(f) => progress_bar(&t, *f).into_any_element(),
                    None => indeterminate_progress_bar(&t, "updater-indeterminate"),
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(spinner(&t, 14.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(12.5))
                                            .text_color(t.tx2)
                                            .truncate()
                                            .child(SharedString::from(label.clone())),
                                    ),
                            )
                            .when(!pct_text.is_empty(), |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.ac)
                                        .child(SharedString::from(pct_text)),
                                )
                            }),
                    )
                    .child(bar)
                    .child(
                        div()
                            .pt(px(2.0))
                            .text_size(px(11.5))
                            .text_color(t.tx3)
                            .child(SharedString::from(crate::t!("updater-hint-keep-open"))),
                    )
                    .into_any_element()
            }
            UiStage::Done { manual_mac_dmg } => {
                let text = if is_demo {
                    crate::t!("updater-step-done-demo")
                } else if *manual_mac_dmg {
                    crate::t!("updater-step-install-dmg")
                } else {
                    crate::t!("updater-step-done")
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .w_full()
                    .child(progress_bar(&t, 1.0))
                    .child(callout_banner(&t, "check", &text, BadgeKind::Ok))
                    .into_any_element()
            }
            UiStage::Failed(err) => callout_banner(&t, "alert-triangle", err, BadgeKind::Danger)
                .w_full()
                .into_any_element(),
        };

        let footer = match &self.stage {
            UiStage::Running { .. } => div().flex().justify_end().items_center().gap(px(8.0)),
            UiStage::Done { .. } if is_demo => div()
                .flex()
                .justify_end()
                .items_center()
                .gap(px(8.0))
                .child(button_sized(
                    &t,
                    &crate::t!("updater-demo-trigger-fail"),
                    ButtonKind::Secondary,
                    ButtonSize::Small,
                    Some("alert-triangle"),
                    cx.listener(|this, _, _, cx| this.preview_failure(cx)),
                ))
                .child(button_sized(
                    &t,
                    &crate::t!("updater-demo-replay"),
                    ButtonKind::Secondary,
                    ButtonSize::Small,
                    Some("refresh"),
                    cx.listener(|this, _, _, cx| this.start_job(cx)),
                ))
                .child(button_sized(
                    &t,
                    &crate::t!("updater-btn-close"),
                    ButtonKind::Primary,
                    ButtonSize::Small,
                    None,
                    cx.listener(|_, _, _, cx| cx.quit()),
                )),
            UiStage::Done { manual_mac_dmg } => div()
                .flex()
                .justify_end()
                .items_center()
                .gap(px(8.0))
                .when(*manual_mac_dmg, |d| {
                    d.child(button_sized(
                        &t,
                        &crate::t!("updater-btn-close"),
                        ButtonKind::Primary,
                        ButtonSize::Small,
                        None,
                        cx.listener(|_, _, _, cx| cx.quit()),
                    ))
                }),
            UiStage::Failed(_) => {
                let log_path = self.args.log_path.clone();
                let old_exe = self.args.target_exe.clone();
                let has_log = log_path.is_file();
                let has_old = !is_demo && old_exe.is_file();
                let from_ver = self.args.from_version.clone();
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .items_center()
                    .gap(px(8.0))
                    .when(has_log, |d| {
                        let p = log_path.clone();
                        d.child(button_sized(
                            &t,
                            &crate::t!("updater-btn-open-log"),
                            ButtonKind::Ghost,
                            ButtonSize::Small,
                            Some("file-text"),
                            move |_, _, _| ext::open_with_default_app(&p),
                        ))
                    })
                    .when(has_old, |d| {
                        let exe = old_exe.clone();
                        let fv = from_ver.clone();
                        d.child(button_sized(
                            &t,
                            &crate::t!("updater-btn-relaunch-old"),
                            ButtonKind::Secondary,
                            ButtonSize::Small,
                            None,
                            move |_, _, cx| {
                                let _ = update::relaunch_target(&exe, &fv);
                                cx.quit();
                            },
                        ))
                    })
                    .child(button_sized(
                        &t,
                        &crate::t!("updater-btn-retry"),
                        ButtonKind::Primary,
                        ButtonSize::Small,
                        Some("refresh"),
                        cx.listener(|this, _, _, cx| this.start_job(cx)),
                    ))
                    .child(button_sized(
                        &t,
                        &crate::t!("updater-btn-close"),
                        ButtonKind::Secondary,
                        ButtonSize::Small,
                        None,
                        cx.listener(|_, _, _, cx| cx.quit()),
                    ))
            }
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.elevated)
            .border_1()
            .border_color(t.border_default)
            .rounded(px(if cfg!(target_os = "linux") {
                RADIUS_L
            } else {
                0.0
            }))
            .font_family(crate::ui::fonts::ui_name())
            .text_color(t.tx)
            .child(titlebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .justify_between()
                    .px(px(22.0))
                    .pt(px(14.0))
                    .pb(px(18.0))
                    .child(
                        div().flex().flex_col().gap(px(18.0)).child(header).child(
                            div()
                                .p(px(14.0))
                                .rounded(px(RADIUS_M))
                                .bg(t.surface)
                                .border_1()
                                .border_color(t.border_subtle)
                                .child(body),
                        ),
                    )
                    .child(footer),
            )
    }
}

/// Runs the standalone GPUI updater window event loop until completion or user close.
pub fn run_updater_window(args: UpdaterArgs) {
    let saved_theme = config_store::saved_theme();
    let kind = ThemeKind::from_name(&saved_theme).unwrap_or(ThemeKind::Ink);
    let theme = ActiveTheme::from_kind(kind);
    crate::theme::set_current_theme(kind);
    i18n::set_locale(&config_store::saved_locale());

    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(WIN_W), px(WIN_H)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(SharedString::from(crate::t!("updater-window-title"))),
                    appears_transparent: true,
                    traffic_light_position: cfg!(target_os = "macos")
                        .then_some(gpui::point(px(12.0), px(11.0))),
                }),
                app_id: Some("jiyue-updater".to_string()),
                window_min_size: Some(size(px(420.0), px(260.0))),
                window_decorations: cfg!(target_os = "linux")
                    .then_some(gpui::WindowDecorations::Client),
                ..Default::default()
            };
            crate::ui::fonts::ensure_installed(|| cx.text_system().all_font_names());
            let args_for_win = args.clone();
            cx.open_window(options, move |window, cx| {
                let view = cx.new(|cx| UpdaterView::new(args_for_win, theme, cx));
                let guard = view.clone();
                window.on_window_should_close(cx, move |_, cx| guard.read(cx).can_close());
                view
            })
            .detach();
            cx.activate(true);
        });
}

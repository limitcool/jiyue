//! Dialogs of the AI features: consent before the first use, the rewrite instruction, the summary
//! confirmation, and the confirmation before a provider is removed.

use gpui::{AnyElement, App, Context, MouseDownEvent, Window, div, prelude::*, px};

use super::{Modal, effective_config, host_of, notes, selection, settings};
use crate::RustdianApp;
use crate::theme::RADIUS_M;
use crate::ui::icons::icon;
use crate::ui::widgets::{BadgeKind, ButtonKind, button, callout_banner, icon_badge_box, modal};

/// A close handler for a dialog (fresh copy for each use).
fn closer(
    cx: &mut Context<RustdianApp>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    cx.listener(|this, _: &MouseDownEvent, _, cx| {
        this.ext.ai.modal = Modal::None;
        this.ext.ai.target = None;
        cx.notify();
    })
}

fn bullet_row(t: &crate::theme::ActiveTheme, ic: &str, text: &str) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.0))
        .child(div().mt(px(2.0)).child(icon(ic, 13.5, t.ac)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.5))
                .line_height(px(18.0))
                .text_color(t.tx2)
                .child(text.to_string()),
        )
}

/// Renders the open dialog. Called only while `modal` is not `Modal::None`.
pub fn render(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    match &app.ext.ai.modal {
        Modal::None => div().into_any_element(),
        Modal::Consent => {
            // The provider that would be used once AI is on (the master switch is still off here).
            let cfg = effective_config(&app.ext.ai);
            let who = match cfg
                .active_chat
                .as_deref()
                .and_then(|id| cfg.providers.iter().find(|p| p.id == id))
            {
                Some(p) => format!("{}（{}）", p.name, host_of(&p.base_url)),
                None => "尚未选择服务商".to_string(),
            };
            let body = div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(callout_banner(
                    &t,
                    "sparkles",
                    &format!("开启后，AI 功能会把你主动选择的内容发送给你配置的服务商：{who}。"),
                    BadgeKind::Accent,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .p(px(12.0))
                        .rounded(px(RADIUS_M))
                        .bg(t.panel)
                        .border_1()
                        .border_color(t.border_subtle)
                        .child(bullet_row(
                            &t,
                            "eye",
                            "· 提问：发送前会显示预览，你确认后才发送，包括所选笔记和选中文字。",
                        ))
                        .child(bullet_row(
                            &t,
                            "pencil",
                            "· 选区操作与总结：你选中的文字，或整篇笔记。",
                        ))
                        .child(bullet_row(
                            &t,
                            "database",
                            "· 向量索引：未排除的笔记会被切块后发送给嵌入服务（需要选择嵌入服务）。",
                        )),
                )
                .child(callout_banner(
                    &t,
                    "shield",
                    "排除的文件夹和标签下的笔记永远不会发送。API 密钥以明文保存在 credentials.toml（用户目录）中，不写入笔记库。",
                    BadgeKind::Warn,
                ));
            let footer = vec![
                button(&t, "取消", ButtonKind::Secondary, None, closer(cx)).into_any_element(),
                button(
                    &t,
                    "我已了解，开启",
                    ButtonKind::Primary,
                    Some("check"),
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        settings::confirm_enable(this, cx);
                    }),
                )
                .into_any_element(),
            ];
            modal(&t, "开启 AI 功能", body, footer, 500.0, closer(cx))
        }
        Modal::Rewrite => {
            let body = div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .text_color(t.tx2)
                        .child(
                            "输入改写要求。选中的文字会发送给 AI，结果以对比形式显示，接受后才会替换。",
                        ),
                )
                .child(
                    div()
                        .w(px(436.0))
                        .h(px(32.0))
                        .children(app.ext.ai.inputs.rewrite.clone()),
                );
            let footer = vec![
                button(&t, "取消", ButtonKind::Secondary, None, closer(cx)).into_any_element(),
                button(
                    &t,
                    "改写",
                    ButtonKind::Primary,
                    Some("pencil"),
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        selection::confirm_rewrite_from_modal(this, cx);
                    }),
                )
                .into_any_element(),
            ];
            modal(&t, "改写选区", body, footer, 480.0, closer(cx))
        }
        Modal::Summary => {
            let (provider, target_len) = {
                let cfg = effective_config(&app.ext.ai);
                let provider = cfg
                    .chat_provider()
                    .map(|p| format!("{}（{}）", p.name, host_of(&p.base_url)))
                    .unwrap_or_else(|| "未配置服务商".into());
                let len = app
                    .ext
                    .ai
                    .target
                    .as_ref()
                    .map(|t| t.text.chars().count())
                    .unwrap_or(0);
                (provider, len)
            };
            let body = div()
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(icon_badge_box(&t, "file-text", BadgeKind::Accent, 34.0))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap(px(6.0))
                        .text_size(px(13.0))
                        .line_height(px(19.0))
                        .text_color(t.tx2)
                        .child(format!(
                            "将把整篇笔记（约 {target_len} 字）发送给 {provider} 生成摘要。"
                        ))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.tx3)
                                .child("摘要会显示在右侧助手中，你可以再选择插入到笔记顶部。"),
                        ),
                );
            let footer = vec![
                button(&t, "取消", ButtonKind::Secondary, None, closer(cx)).into_any_element(),
                button(
                    &t,
                    "发送并总结",
                    ButtonKind::Primary,
                    Some("file-text"),
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        notes::confirm_summary(this, cx);
                    }),
                )
                .into_any_element(),
            ];
            modal(&t, "总结当前笔记", body, footer, 460.0, closer(cx))
        }
        Modal::DeleteProvider(id) => {
            let name = app
                .ext
                .ai
                .config
                .providers
                .iter()
                .find(|p| &p.id == id)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let body = div()
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(icon_badge_box(
                    &t,
                    "alert-triangle",
                    BadgeKind::Danger,
                    34.0,
                ))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap(px(4.0))
                        .text_size(px(13.0))
                        .line_height(px(19.0))
                        .text_color(t.tx2)
                        .child(format!("确定删除服务「{name}」吗？"))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.tx3)
                                .child("它保存的 API 密钥也会从 credentials.toml 中删除。"),
                        ),
                );
            let id = id.clone();
            let footer = vec![
                button(&t, "取消", ButtonKind::Secondary, None, closer(cx)).into_any_element(),
                button(
                    &t,
                    "删除",
                    ButtonKind::Danger,
                    Some("trash"),
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        settings::delete_provider(this, &id, cx);
                    }),
                )
                .into_any_element(),
            ];
            modal(&t, "删除服务", body, footer, 420.0, closer(cx))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_dialog_is_none() {
        assert_eq!(Modal::default(), Modal::None);
    }
}

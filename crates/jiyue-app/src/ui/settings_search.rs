//! Live cross-category search index and result list for the Settings dialog.
//!
//! Indexes every major settings row across all 10 categories plus all customizable shortcuts from
//! `ui::keymap::SPECS`, matching Chinese, English, pinyin full/initials, multi-word AND queries,
//! and formatted shortcut chords (e.g. `Ctrl+K`).

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    SharedString, Window, div, prelude::*, px,
};

use crate::RustdianApp;
use crate::theme::RADIUS_M;
use crate::ui::icons::icon;
use crate::ui::keymap;
use crate::ui::pinyin_match;
use crate::ui::settings::{self, CAT_DAILY, CAT_KEYMAP};
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, ButtonSize, badge, button_sized, empty_state, icon_badge_box, kbd,
    selectable_row,
};

/// Number of settings categories (`0..=10`).
pub const CATEGORY_COUNT: usize = 11;
/// Maximum number of hits returned per query.
const MAX_HITS: usize = 40;

/// Static search entry mapping to a concrete settings row or section.
pub struct SettingEntry {
    pub category: usize,
    pub icon: &'static str,
    pub title_key: &'static str,
    pub desc_key: &'static str,
    pub keywords: &'static str,
    pub scroll_y: f32,
    pub open_qr: bool,
}

/// Complete index of major settings entries across all 10 categories.
pub const ENTRIES: &[SettingEntry] = &[
    // 0: 编辑器
    SettingEntry {
        category: 0,
        icon: "eye",
        title_key: "settings-editor-mode-live",
        desc_key: "settings-editor-mode-live-desc",
        keywords: "live preview source markdown 源码模式 编辑模式 实时预览", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: 0,
        icon: "pencil",
        title_key: "settings-autoname",
        desc_key: "settings-autoname-desc",
        keywords: "autoname rename heading filename 自动命名 标题 文件名", // i18n-allow-cjk: search keywords
        scroll_y: 120.0,
        open_qr: false,
    },
    SettingEntry {
        category: 0,
        icon: "photo",
        title_key: "settings-editor-attach-row",
        desc_key: "settings-editor-attach-desc",
        keywords: "attachment image paste drag drop 附件 图片 粘贴 拖拽", // i18n-allow-cjk: search keywords
        scroll_y: 180.0,
        open_qr: false,
    },
    // 1: 外观
    SettingEntry {
        category: 1,
        icon: "sparkles",
        title_key: "settings-ui-style",
        desc_key: "settings-ui-style-desc",
        keywords: "ui style layout skin 界面风格 布局 质感 引导", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "palette",
        title_key: "settings-theme",
        desc_key: "settings-theme-desc",
        keywords: "theme color dark light paper ink fog moss slate 配色 深色 浅色 暗黑", // i18n-allow-cjk: search keywords
        scroll_y: 80.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "palette",
        title_key: "settings-appearance-mode",
        desc_key: "settings-appearance-mode-desc",
        keywords: "system dark light auto 跟随系统 浅色 深色 自动切换", // i18n-allow-cjk: search keywords
        scroll_y: 120.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "palette",
        title_key: "settings-light-theme",
        desc_key: "settings-light-theme-desc",
        keywords: "light theme paper fog 浅色主题 纸 雾 日间", // i18n-allow-cjk: search keywords
        scroll_y: 180.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "palette",
        title_key: "settings-dark-theme",
        desc_key: "settings-dark-theme-desc",
        keywords: "dark theme ink moss graphite 深色主题 墨 苔 石墨 夜间 暗黑", // i18n-allow-cjk: search keywords
        scroll_y: 260.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "globe",
        title_key: "settings-language",
        desc_key: "settings-language-desc",
        keywords: "language locale zh en chinese english 语言 中文 英文 简体", // i18n-allow-cjk: search keywords
        scroll_y: 220.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "layout-sidebar",
        title_key: "settings-show-left-sidebar",
        desc_key: "settings-show-left-sidebar-desc",
        keywords: "sidebar left file tree 左侧栏 文件树", // i18n-allow-cjk: search keywords
        scroll_y: 260.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "layout-sidebar-right",
        title_key: "settings-show-right-panel",
        desc_key: "settings-show-right-panel-desc",
        keywords: "right panel outline backlinks 右侧栏 大纲 反向链接", // i18n-allow-cjk: search keywords
        scroll_y: 300.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "text-size",
        title_key: "settings-editor-font-size",
        desc_key: "settings-editor-font-size-desc",
        keywords: "font size zoom body text 字号 字体大小 正文 缩放", // i18n-allow-cjk: search keywords
        scroll_y: 420.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "sliders",
        title_key: "settings-line-height",
        desc_key: "settings-line-height-desc",
        keywords: "line height spacing leading 行高 行距 排版", // i18n-allow-cjk: search keywords
        scroll_y: 460.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "code",
        title_key: "settings-code-font-size",
        desc_key: "settings-code-font-size-desc",
        keywords: "code font size monospace 代码字号 代码块 等宽", // i18n-allow-cjk: search keywords
        scroll_y: 500.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "layout-sidebar",
        title_key: "settings-ui-font",
        desc_key: "settings-ui-font-desc",
        keywords: "ui font family interface 界面字体 字体族", // i18n-allow-cjk: search keywords
        scroll_y: 620.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "text-size",
        title_key: "settings-editor-font",
        desc_key: "settings-editor-font-desc",
        keywords: "editor body font family 正文字体 字体族", // i18n-allow-cjk: search keywords
        scroll_y: 660.0,
        open_qr: false,
    },
    SettingEntry {
        category: 1,
        icon: "code",
        title_key: "settings-code-font",
        desc_key: "settings-code-font-desc",
        keywords: "code font family monospace nerd 代码字体 等宽 字体族", // i18n-allow-cjk: search keywords
        scroll_y: 700.0,
        open_qr: false,
    },
    // 2: 目录与模板
    SettingEntry {
        category: 2,
        icon: "calendar",
        title_key: "settings-daily-folder",
        desc_key: "settings-daily-folder-desc",
        keywords: "daily note journal folder 日记 目录 文件夹", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "folder",
        title_key: "settings-daily-inbox-folder",
        desc_key: "settings-daily-inbox-folder-desc",
        keywords: "inbox capture fleeting folder 收集箱 随手记 闪念 目录", // i18n-allow-cjk: search keywords
        scroll_y: 80.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "checkbox",
        title_key: "settings-daily-todo-folder",
        desc_key: "settings-daily-todo-folder-desc",
        keywords: "todo task list folder 待办 任务 清单 目录", // i18n-allow-cjk: search keywords
        scroll_y: 150.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "folder-open",
        title_key: "settings-template-folder",
        desc_key: "settings-template-folder-desc",
        keywords: "template folder _templates 模板 文件夹 目录", // i18n-allow-cjk: search keywords
        scroll_y: 220.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "photo",
        title_key: "settings-daily-attach-folder",
        desc_key: "settings-daily-attach-folder-desc",
        keywords: "attachment assets resources folder 附件 图片 目录", // i18n-allow-cjk: search keywords
        scroll_y: 320.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "calendar",
        title_key: "settings-daily-format",
        desc_key: "settings-daily-format-desc",
        keywords: "date format yyyy-mm-dd daily filename 日期格式 文件名", // i18n-allow-cjk: search keywords
        scroll_y: 440.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "file-text",
        title_key: "settings-daily-template",
        desc_key: "settings-daily-template-desc",
        keywords: "daily template 日记模板", // i18n-allow-cjk: search keywords
        scroll_y: 500.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "checkbox",
        title_key: "settings-template-todo",
        desc_key: "settings-template-todo-desc",
        keywords: "todo template 待办模板 清单模板", // i18n-allow-cjk: search keywords
        scroll_y: 540.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "file-text",
        title_key: "settings-template-inbox",
        desc_key: "settings-template-inbox-desc",
        keywords: "inbox capture template 随手记模板 闪念模板", // i18n-allow-cjk: search keywords
        scroll_y: 580.0,
        open_qr: false,
    },
    SettingEntry {
        category: 2,
        icon: "sparkles",
        title_key: "settings-daily-standard-templates",
        desc_key: "settings-daily-standard-templates-desc",
        keywords: "init standard template generate 生成 标准模板", // i18n-allow-cjk: search keywords
        scroll_y: 620.0,
        open_qr: false,
    },
    // 3: 同步
    SettingEntry {
        category: 3,
        icon: "cloud",
        title_key: "sync-backend",
        desc_key: "sync-presets-desc",
        keywords: "sync backend s3 webdav minio rustfs r2 同步 存储后端 预设", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: 3,
        icon: "globe",
        title_key: "sync-server-addr",
        desc_key: "sync-server-addr-desc-s3",
        keywords: "sync endpoint url server address 服务器地址 端点", // i18n-allow-cjk: search keywords
        scroll_y: 120.0,
        open_qr: false,
    },
    SettingEntry {
        category: 3,
        icon: "database",
        title_key: "sync-bucket",
        desc_key: "sync-secret-desc",
        keywords: "bucket access key secret credentials 存储桶 密钥 凭证", // i18n-allow-cjk: search keywords
        scroll_y: 220.0,
        open_qr: false,
    },
    SettingEntry {
        category: 3,
        icon: "shield",
        title_key: "sync-e2ee-section",
        desc_key: "sync-e2ee-enable-desc",
        keywords: "e2ee encryption passphrase xchacha20 端到端加密 同步加密 口令", // i18n-allow-cjk: search keywords
        scroll_y: 420.0,
        open_qr: false,
    },
    SettingEntry {
        category: 3,
        icon: "clock",
        title_key: "sync-auto-sync-section",
        desc_key: "sync-periodic-desc",
        keywords: "auto sync periodic interval debounce start exit 自动同步 定时 保存后同步", // i18n-allow-cjk: search keywords
        scroll_y: 620.0,
        open_qr: false,
    },
    SettingEntry {
        category: 3,
        icon: "bolt",
        title_key: "sync-device-name",
        desc_key: "sync-device-name-desc",
        keywords: "device name conflict 本机名称 设备名", // i18n-allow-cjk: search keywords
        scroll_y: 780.0,
        open_qr: false,
    },
    SettingEntry {
        category: 3,
        icon: "sliders",
        title_key: "sync-ignore-rules",
        desc_key: "sync-ignore-desc",
        keywords: "ignore exclude pattern glob 忽略规则 排除", // i18n-allow-cjk: search keywords
        scroll_y: 860.0,
        open_qr: false,
    },
    SettingEntry {
        category: 3,
        icon: "refresh",
        title_key: "sync-reset-state",
        desc_key: "sync-reset-state-desc",
        keywords: "reset sync state danger 重置同步 危险区", // i18n-allow-cjk: search keywords
        scroll_y: 1020.0,
        open_qr: false,
    },
    SettingEntry {
        category: 3,
        icon: "qrcode",
        title_key: "settings-mobile-qr-sync",
        desc_key: "settings-cat-desc-sync",
        keywords: "qr qrcode mobile export phone 手机扫码 二维码 导出配置", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: true,
    },
    // 4: AI
    SettingEntry {
        category: 4,
        icon: "sparkles",
        title_key: "ai-enable",
        desc_key: "ai-enable-desc",
        keywords: "ai assistant enable switch 人工智能 助手 开关", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: 4,
        icon: "cpu",
        title_key: "ai-providers",
        desc_key: "ai-no-providers-hint",
        keywords: "ai provider openai anthropic claude api key model 服务商 模型 密钥", // i18n-allow-cjk: search keywords
        scroll_y: 120.0,
        open_qr: false,
    },
    SettingEntry {
        category: 4,
        icon: "sparkles",
        title_key: "ai-chat-service",
        desc_key: "ai-add-service-first",
        keywords: "ai chat model 对话服务 问答", // i18n-allow-cjk: search keywords
        scroll_y: 320.0,
        open_qr: false,
    },
    SettingEntry {
        category: 4,
        icon: "database",
        title_key: "ai-embed-service",
        desc_key: "ai-index-desc",
        keywords: "ai embedding vector semantic search 嵌入服务 向量 语义检索", // i18n-allow-cjk: search keywords
        scroll_y: 380.0,
        open_qr: false,
    },
    SettingEntry {
        category: 4,
        icon: "shield",
        title_key: "ai-excluded-folders",
        desc_key: "ai-exclusions-desc",
        keywords: "ai exclude privacy folder tag 排除 隐私 目录 标签", // i18n-allow-cjk: search keywords
        scroll_y: 480.0,
        open_qr: false,
    },
    SettingEntry {
        category: 4,
        icon: "database",
        title_key: "ai-vector-index",
        desc_key: "ai-index-desc",
        keywords: "vector index rebuild 向量索引 重建", // i18n-allow-cjk: search keywords
        scroll_y: 620.0,
        open_qr: false,
    },
    // 5: 随手记与待办
    SettingEntry {
        category: 5,
        icon: "checkbox",
        title_key: "memos-capture-mode",
        desc_key: "memos-capture-mode-desc",
        keywords: "capture mode memos stream daily card 快速记录 保存方式 闪念", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: 5,
        icon: "file-text",
        title_key: "memos-stream-naming-title",
        desc_key: "memos-stream-naming-desc",
        keywords: "stream naming monthly yearly 流文件 命名", // i18n-allow-cjk: search keywords
        scroll_y: 120.0,
        open_qr: false,
    },
    SettingEntry {
        category: 5,
        icon: "arrows-sort",
        title_key: "memos-todo-scope",
        desc_key: "memos-todo-scope-desc",
        keywords: "todo scope scan core vault 待办 扫描范围", // i18n-allow-cjk: search keywords
        scroll_y: 220.0,
        open_qr: false,
    },
    SettingEntry {
        category: 5,
        icon: "cloud",
        title_key: "memos-remote-enhancement",
        desc_key: "memos-remote-enable-hint",
        keywords: "memos server token url remote 远端 同步 令牌", // i18n-allow-cjk: search keywords
        scroll_y: 360.0,
        open_qr: false,
    },
    // 6: 订阅阅读 (Miniflux)
    SettingEntry {
        category: settings::CAT_MINIFLUX,
        icon: "rss",
        title_key: "miniflux-set-enable",
        desc_key: "miniflux-set-enable-desc",
        keywords: "miniflux rss feed subscribe atom 订阅 阅读 订阅源", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_MINIFLUX,
        icon: "globe",
        title_key: "miniflux-set-url",
        desc_key: "miniflux-set-token-desc",
        keywords: "miniflux server url token api key 服务地址 令牌 密钥", // i18n-allow-cjk: search keywords
        scroll_y: 90.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_MINIFLUX,
        icon: "file-plus",
        title_key: "miniflux-set-folder",
        desc_key: "miniflux-set-folder-desc",
        keywords: "miniflux clip folder rss markdown 剪藏 目录 归档", // i18n-allow-cjk: search keywords
        scroll_y: 260.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_MINIFLUX,
        icon: "refresh",
        title_key: "miniflux-set-interval",
        desc_key: "miniflux-set-interval-desc",
        keywords: "miniflux refresh interval sync 自动刷新 间隔 轮询", // i18n-allow-cjk: search keywords
        scroll_y: 400.0,
        open_qr: false,
    },
    // 7: 快捷键 (individual bindings are indexed dynamically from keymap::SPECS)
    SettingEntry {
        category: settings::CAT_KEYMAP,
        icon: "keyboard",
        title_key: "keymap-reset-all",
        desc_key: "keymap-reset-all-confirm-desc",
        keywords: "shortcut keymap hotkey reset default 快捷键 重置 恢复默认", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    // 8: 笔记库
    SettingEntry {
        category: settings::CAT_LIBRARY,
        icon: "book-2",
        title_key: "settings-vault-name",
        desc_key: "settings-vault-name-desc",
        keywords: "vault name rename library 笔记库 名称 重命名", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_LIBRARY,
        icon: "folder-open",
        title_key: "settings-vault-path",
        desc_key: "settings-vault-path-desc",
        keywords: "vault path folder location explorer 笔记库 位置 路径 文件夹", // i18n-allow-cjk: search keywords
        scroll_y: 120.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_LIBRARY,
        icon: "folder-open",
        title_key: "settings-vault-open-other",
        desc_key: "settings-cat-desc-vaults",
        keywords: "open create switch vault new 打开 新建 切换 笔记库", // i18n-allow-cjk: search keywords
        scroll_y: 160.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_LIBRARY,
        icon: "clock",
        title_key: "settings-vault-recent-title",
        desc_key: "settings-cat-desc-vaults",
        keywords: "recent vaults history 最近打开 笔记库", // i18n-allow-cjk: search keywords
        scroll_y: 260.0,
        open_qr: false,
    },
    // 9: 安全与隐私
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "shield",
        title_key: "sec-set-lock-enable",
        desc_key: "sec-set-lock-enable-desc",
        keywords: "lock screen app lock privacy 锁屏 应用锁 隐私 保护", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "hash",
        title_key: "sec-set-primary-secret",
        desc_key: "sec-set-pin-len-desc",
        keywords: "pin password passphrase backup 口令 密码 备用", // i18n-allow-cjk: search keywords
        scroll_y: 90.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "sliders",
        title_key: "sec-set-default-method",
        desc_key: "sec-set-default-method-desc",
        keywords: "default unlock method 默认解锁方式", // i18n-allow-cjk: search keywords
        scroll_y: 180.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "sparkles",
        title_key: "sec-set-fun-methods",
        desc_key: "sec-set-fun-methods-desc",
        keywords: "pattern gesture picture arrow rhythm 九宫格 手势 图片点击 方向键 敲击节奏 无键盘", // i18n-allow-cjk: search keywords
        scroll_y: 260.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "clock",
        title_key: "sec-set-cover-style",
        desc_key: "sec-set-cover-style-desc",
        keywords: "cover style clock boss key privacy 遮罩 时钟 老板键", // i18n-allow-cjk: search keywords
        scroll_y: 380.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "clock",
        title_key: "sec-set-idle-timeout",
        desc_key: "sec-set-blur-timeout-desc",
        keywords: "idle blur timeout auto lock 空闲 失焦 自动锁定 超时", // i18n-allow-cjk: search keywords
        scroll_y: 480.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "bolt",
        title_key: "sec-set-lock-startup",
        desc_key: "sec-set-lock-sleep-desc",
        keywords: "startup sleep wake auto lock 启动 休眠 自动锁定", // i18n-allow-cjk: search keywords
        scroll_y: 560.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "eye",
        title_key: "sec-set-allow-bio",
        desc_key: "sec-set-allow-bio-desc",
        keywords: "biometric windows hello touch id face 生物识别 指纹 面容", // i18n-allow-cjk: search keywords
        scroll_y: 640.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "qrcode",
        title_key: "sec-set-allow-qr",
        desc_key: "sec-set-allow-qr-desc",
        keywords: "lan qr remote phone unlock 局域网 扫码解锁 手机解锁", // i18n-allow-cjk: search keywords
        scroll_y: 700.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "shield",
        title_key: "sec-set-enc-section",
        desc_key: "sec-set-enc-cache-desc",
        keywords: "content block encrypt decrypt cache 内容块加密 加解密 缓存", // i18n-allow-cjk: search keywords
        scroll_y: 820.0,
        open_qr: false,
    },
    SettingEntry {
        category: settings::CAT_SECURITY,
        icon: "database",
        title_key: "sec-set-enc-keychain",
        desc_key: "sec-set-enc-keychain-desc",
        keywords: "keychain credential manager keyring 密钥链 凭据管理器 记住口令", // i18n-allow-cjk: search keywords
        scroll_y: 900.0,
        open_qr: false,
    },
    // 10: 关于
    SettingEntry {
        category: 10,
        icon: "download",
        title_key: "update-card-title",
        desc_key: "settings-cat-desc-about",
        keywords: "about version update check github release 关于 版本 更新 检查更新", // i18n-allow-cjk: search keywords
        scroll_y: 0.0,
        open_qr: false,
    },
];

/// A ranked search hit ready for rendering and activation.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    pub category: usize,
    pub icon: &'static str,
    pub title: String,
    pub desc: String,
    pub scroll_y: f32,
    pub open_qr: bool,
    pub is_shortcut: bool,
    pub shortcut_chips: Vec<String>,
    pub keymap_filter: Option<String>,
    pub score: u32,
}

fn score_token(token: &str, title: &str, keywords: &str, cat: &str, desc: &str) -> u32 {
    let s_title = pinyin_match::match_score(title, token).saturating_mul(3);
    let s_kw = pinyin_match::match_score(keywords, token).saturating_mul(2);
    let s_cat = pinyin_match::match_score(cat, token).saturating_mul(2);
    let s_desc = pinyin_match::match_score(desc, token);
    s_title.max(s_kw).max(s_cat).max(s_desc)
}

/// Searches all static settings entries and live keymap specs.
/// Supports whitespace-separated AND tokens across Chinese, English, pinyin, and shortcuts.
pub fn search(query: &str) -> Vec<SearchHit> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|s| s.to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }

    let mut hits = Vec::new();
    let cat_labels: Vec<String> = (0..CATEGORY_COUNT).map(settings::category_label).collect();

    for entry in ENTRIES {
        let title = crate::i18n::translate(entry.title_key, None);
        let desc = crate::i18n::translate(entry.desc_key, None);
        let cat_label = cat_labels
            .get(entry.category)
            .map(String::as_str)
            .unwrap_or("");
        let mut total = 0u32;
        let mut ok = true;
        for tok in &tokens {
            let s = score_token(tok, &title, entry.keywords, cat_label, &desc);
            if s == 0 {
                ok = false;
                break;
            }
            total = total.saturating_add(s);
        }
        if ok {
            hits.push(SearchHit {
                category: entry.category,
                icon: entry.icon,
                title,
                desc,
                scroll_y: entry.scroll_y,
                open_qr: entry.open_qr,
                is_shortcut: false,
                shortcut_chips: Vec::new(),
                keymap_filter: None,
                score: total,
            });
        }
    }

    let km = keymap::current();
    let km_cat_label = cat_labels.get(CAT_KEYMAP).map(String::as_str).unwrap_or("");
    for spec in keymap::SPECS {
        let title = spec.display_label();
        let chords = km.chords(spec.id);
        let chips: Vec<String> = chords.iter().map(|c| c.format()).collect();
        let desc = if chips.is_empty() {
            crate::t!("settings-search-shortcut-unbound")
        } else {
            crate::t!("settings-search-shortcut-desc", keys = chips.join(" / "))
        };
        let keywords = format!(
            "{} {} {} {}",
            spec.label,
            spec.id,
            spec.category.display_label(),
            chips.join(" ")
        );
        let mut total = 0u32;
        let mut ok = true;
        for tok in &tokens {
            let s = score_token(tok, &title, &keywords, km_cat_label, &desc);
            if s == 0 {
                ok = false;
                break;
            }
            total = total.saturating_add(s);
        }
        if ok {
            hits.push(SearchHit {
                category: CAT_KEYMAP,
                icon: "keyboard",
                title: title.clone(),
                desc,
                scroll_y: 0.0,
                open_qr: false,
                is_shortcut: true,
                shortcut_chips: chips,
                keymap_filter: Some(spec.label.to_string()),
                score: total,
            });
        }
    }

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.is_shortcut.cmp(&b.is_shortcut))
            .then_with(|| a.category.cmp(&b.category))
    });
    hits.truncate(MAX_HITS);
    hits
}

/// Counts hits per category index (`0..=9`).
pub fn category_hit_counts(hits: &[SearchHit]) -> [usize; CATEGORY_COUNT] {
    let mut counts = [0usize; CATEGORY_COUNT];
    for hit in hits {
        if let Some(slot) = counts.get_mut(hit.category) {
            *slot += 1;
        }
    }
    counts
}

/// True when the settings search box has a non-whitespace query.
pub fn has_query(app: &RustdianApp) -> bool {
    !app.settings.search_query.trim().is_empty()
}

/// Clears the settings search query, resets highlight and scroll, and empties the `LineInput`.
pub fn clear_search(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.settings.search_query.clear();
    app.settings.search_highlight = 0;
    app.settings
        .search_scroll
        .set_offset(gpui::point(px(0.0), px(0.0)));
    if let Some(input) = &app.settings.search_input {
        input.update(cx, |i, cx| {
            if !i.text().is_empty() {
                i.set_text("", cx);
            }
        });
    }
}

/// Focuses the settings search input and selects any existing text.
pub fn focus_search(app: &RustdianApp, window: &mut Window, cx: &mut Context<RustdianApp>) {
    if let Some(input) = &app.settings.search_input {
        input.update(cx, |i, cx| {
            i.focus(window, cx);
            i.select_all(cx);
        });
    }
}

/// Jumps directly to the target setting category/offset and clears the search query.
pub fn activate_hit(app: &mut RustdianApp, hit: SearchHit, cx: &mut Context<RustdianApp>) {
    clear_search(app, cx);
    settings::close_submodals(app);
    app.settings.category = hit.category;
    if hit.open_qr {
        app.settings.export_qr_open = true;
    }
    if hit.category == CAT_DAILY
        && let Some(inp) = &app.settings.attach_folder_input
    {
        let name = crate::ui::attach_ui::settings::folder_name(&app.ext.attach.settings.folder);
        inp.update(cx, |i, cx| i.set_text(&name, cx));
    }
    if let Some(filter_text) = hit.keymap_filter {
        app.keymap_ui.query = filter_text.clone();
        if let Some(inp) = &app.keymap_ui.filter {
            inp.update(cx, |i, cx| i.set_text(&filter_text, cx));
        }
    }
    app.settings
        .scroll
        .set_offset(gpui::point(px(0.0), px(-hit.scroll_y)));
    cx.notify();
}

fn any_submodal_open(app: &RustdianApp) -> bool {
    app.settings.fonts.picker.is_some()
        || app.settings.template_picker.is_some()
        || app.settings.export_qr_open
        || app.keymap_ui.capturing.is_some()
        || app.keymap_ui.confirm_reset_all
        || app.ext.security.settings.wizard.is_some()
        || app.ext.ai.settings.editing.is_some()
}

/// Capture-phase keyboard handler for Settings Search (`Ctrl+F`, `↑↓`, `Enter`, `Esc`).
pub fn handle_key(
    app: &mut RustdianApp,
    ev: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<RustdianApp>,
) -> bool {
    if !app.settings.open || any_submodal_open(app) {
        return false;
    }
    let key = ev.keystroke.key.as_str();
    let mods = ev.keystroke.modifiers;
    if keymap::primary_held(&mods) && key == "f" {
        focus_search(app, window, cx);
        window.prevent_default();
        cx.notify();
        return true;
    }
    if !has_query(app) || mods.control || mods.alt || mods.platform {
        return false;
    }
    match key {
        "down" | "up" => {
            let hits = search(&app.settings.search_query);
            let total = hits.len();
            if total > 0 {
                let cur = app.settings.search_highlight.min(total - 1);
                let next = if key == "down" {
                    (cur + 1) % total
                } else {
                    (cur + total - 1) % total
                };
                app.settings.search_highlight = next;
                app.settings.search_scroll.scroll_to_item(next);
            }
            window.prevent_default();
            cx.notify();
            true
        }
        "enter" if !ev.is_held => {
            let hits = search(&app.settings.search_query);
            if let Some(hit) = hits
                .get(
                    app.settings
                        .search_highlight
                        .min(hits.len().saturating_sub(1)),
                )
                .cloned()
            {
                activate_hit(app, hit, cx);
            }
            window.prevent_default();
            true
        }
        "escape" => {
            clear_search(app, cx);
            window.prevent_default();
            cx.notify();
            true
        }
        _ => false,
    }
}

/// Renders the scrollable search results pane replacing the active settings category body.
pub fn render_results(
    app: &RustdianApp,
    hits: &[SearchHit],
    cx: &mut Context<RustdianApp>,
) -> AnyElement {
    let t = app.theme;
    if hits.is_empty() {
        return div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .child(empty_state(
                &t,
                "search",
                &crate::t!("settings-search-empty-title"),
                &crate::t!("settings-search-empty-desc"),
            ))
            .child(button_sized(
                &t,
                &crate::t!("settings-search-clear"),
                ButtonKind::Secondary,
                ButtonSize::Small,
                Some("x"),
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    clear_search(this, cx);
                    cx.notify();
                }),
            ))
            .into_any_element();
    }

    let hl = app.settings.search_highlight.min(hits.len() - 1);
    let mut list = div()
        .id("settings_search_results")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap(px(4.0))
        .pr(px(8.0))
        .pb(px(20.0))
        .overflow_y_scroll()
        .track_scroll(&app.settings.search_scroll);

    for (idx, hit) in hits.iter().enumerate() {
        let on = idx == hl;
        let cat_label = settings::category_label(hit.category);
        let hit_clone = hit.clone();

        let mut right = div().flex().flex_none().items_center().gap(px(6.0));
        if hit.is_shortcut {
            for chip in &hit.shortcut_chips {
                right = right.child(kbd(&t, chip));
            }
        }
        right = right
            .child(badge(&t, &cat_label, BadgeKind::Neutral))
            .child(icon("chevron-right", 14.0, if on { t.ac } else { t.tx3 }));

        let mut row = selectable_row(&t, on)
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .w_full()
            .px(px(12.0))
            .py(px(10.0))
            .border_1()
            .border_color(if on { t.ac_line } else { t.border_subtle })
            .when(!on, |d| d.bg(t.elevated))
            .rounded(px(RADIUS_M))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    activate_hit(this, hit_clone.clone(), cx);
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(10.0))
                    .child(icon_badge_box(
                        &t,
                        hit.icon,
                        if on {
                            BadgeKind::Accent
                        } else if hit.is_shortcut {
                            BadgeKind::Ok
                        } else {
                            BadgeKind::Neutral
                        },
                        30.0,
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
                                    .truncate()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if on { t.ac } else { t.tx })
                                    .child(SharedString::from(hit.title.clone())),
                            )
                            .when(!hit.desc.is_empty(), |d| {
                                d.child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.0))
                                        .text_color(t.tx3)
                                        .child(SharedString::from(hit.desc.clone())),
                                )
                            }),
                    ),
            )
            .child(right);
        if on {
            row = row.shadow(t.shadow_control());
        }
        list = list.child(row);
    }

    list.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n;

    #[test]
    fn all_entries_have_valid_category_and_translations() {
        for loc in [i18n::LOCALE_ZH_CN, i18n::LOCALE_EN_US] {
            i18n::with_locale(loc, || {
                for entry in ENTRIES {
                    assert!(
                        entry.category < CATEGORY_COUNT,
                        "category out of range for {}",
                        entry.title_key
                    );
                    let title = i18n::translate(entry.title_key, None);
                    assert!(
                        !title.is_empty() && title != entry.title_key,
                        "missing title key {} in {loc}",
                        entry.title_key
                    );
                    if !entry.desc_key.is_empty() {
                        let desc = i18n::translate(entry.desc_key, None);
                        assert!(
                            !desc.is_empty() && desc != entry.desc_key,
                            "missing desc key {} in {loc}",
                            entry.desc_key
                        );
                    }
                }
            });
        }
    }

    #[test]
    fn search_matches_chinese_english_pinyin_multiword_and_shortcuts() {
        i18n::with_locale(i18n::LOCALE_ZH_CN, || {
            let zh = search("正文字号");
            assert!(!zh.is_empty());
            assert_eq!(zh[0].category, 1);

            let en = search("webdav");
            assert!(!en.is_empty());
            assert_eq!(en[0].category, 3);

            let py = search("zwzh");
            assert!(
                py.iter().any(|h| h.category == 1),
                "expected pinyin initial match in appearance, got {py:?}"
            );

            let multi = search("同步 加密");
            assert!(!multi.is_empty());
            assert_eq!(multi[0].category, 3);

            let sc = search("ctrl+s");
            assert!(
                sc.iter().any(|h| h.is_shortcut && h.category == CAT_KEYMAP),
                "expected shortcut hit for ctrl+s, got {sc:?}"
            );

            let counts = category_hit_counts(&zh);
            assert!(counts[1] >= 1);
            assert!(search("   ").is_empty());
        });
    }
}

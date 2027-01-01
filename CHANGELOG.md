# 更新日志 · Changelog

版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。每个版本的说明同时用中文和英文书写。
Versions follow [Semantic Versioning](https://semver.org/). Every entry is written in Chinese and English.

## [0.7.2] - 2027-01-02

### 中文

**iOS 平台完整支持、无签名 IPA 发布流水线与桌面端主题速切卡优化**
- **iOS 平台完整支持与无签名 IPA 发布流水线**：
  - 新增 `scripts/build-ios-ffi.py` 与本地 CocoaPod `mobile/ios/JiyueFfi`（含防 Release 裁剪符号表 `JiyueFfiKeepAlive.c`、`-Wl,-export_dynamic` 及 `STRIP_STYLE = non-global`），确保全部 25 个 `jiyue_*` C-ABI 符号完整导出供 `DynamicLibrary.process()` 调用。
  - 补齐 iOS 原生桥接（`AppDelegate.swift` 实现 Security-Scoped Bookmarks 持久化、`UIDocumentPickerViewController`、`PHPickerViewController` 含 HEIC 转 JPEG、`UIActivityViewController` 含 iPad popover 及外部文件分享接入），支持 iOS 15.0+。
  - 补齐 Dart 端 iOS 适配（`Platform.isIOS` 通道启用、BGRA8888 实时扫码解码、iOS 默认同步设备名与更新跳转逻辑）。
  - GitHub Release 流水线新增 `ios` 构建任务（自动执行 `nm -gU` 与 `dyld_info -exports` 25 符号双重校验），随正式版同步产出 `Jiyue-<version>-ios-unsigned.ipa`（可使用 AltStore / SideStore / Sideloadly / TrollStore 侧载）。
- **桌面端调色盘主题速切卡与上下文菜单优化**：
  - 左下角调色盘按钮升级为 244px 专属主题速切卡片：顶部内嵌「跟随系统 / 浅色 / 深色」分段切换、双色主题色卡圆点、支持点击连续试色与 `↑`/`↓` 方向键实时预览；打开期间暂停每帧配置落盘并在关闭时一次性保存，消除切换卡顿。
  - `MenuItem` 统一支持 `.selected(bool)` 选中态高亮，短上下文菜单移除冗余滚动容器，笔记库切换菜单同步启用统一选中态。

---

### English

**Full iOS Support, Unsigned IPA Release Pipeline & Desktop Theme Quick-Switcher Polish**
- **Full iOS support & unsigned IPA release pipeline**:
  - Added `scripts/build-ios-ffi.py` and the local `mobile/ios/JiyueFfi` CocoaPod (`JiyueFfiKeepAlive.c`, `-Wl,-export_dynamic`, and `STRIP_STYLE = non-global`) so all 25 exported `jiyue_*` C-ABI symbols stay intact for `DynamicLibrary.process()` in Release builds.
  - Implemented native iOS bridges in `AppDelegate.swift` (persistent Security-Scoped Bookmarks, `UIDocumentPickerViewController`, `PHPickerViewController` with HEIC-to-JPEG conversion, `UIActivityViewController` with iPad popover support, and incoming file sharing), targeting iOS 15.0+.
  - Enabled Dart-side iOS support (`Platform.isIOS` channels, BGRA8888 QR decoding, iOS default sync device name, and release-page update routing).
  - Added the `ios` job to the GitHub Release workflow (with dual `nm -gU` and `dyld_info -exports` checks for all 25 FFI symbols) to publish `Jiyue-<version>-ios-unsigned.ipa` alongside other platforms (sideloadable via AltStore / SideStore / Sideloadly / TrollStore).
- **Desktop theme quick-switcher card & context menu refinements**:
  - Replaced the sidebar palette menu with a 244px theme quick-switcher card featuring a top System / Light / Dark segmented control, dual-tone color swatches, continuous click preview, and `↑`/`↓` live keyboard navigation; deferred config disk writes until the card closes to eliminate jank.
  - Added unified `.selected(bool)` highlighting to `MenuItem`, removed redundant scroll wrappers on short context menus, and adopted the selected state in the vault switcher menu.

---

## [0.7.1] - 2027-01-02

### 中文

**移动端知识图谱、独立浅/深色首选主题、富文本悬停预览与全端 UI SSOT 全面收口**
- **移动端知识图谱**：
  - `jiyue-ffi` 新增 C-ABI `jiyue_vault_graph` 接口（`mobile/` 同时提供纯 Dart 兜底），支持全局图谱与当前笔记 1–2 跳局部视图、标签与孤立节点筛选、双指缩放/拖拽平移与点击节点直达阅读页。
- **桌面端外观模式与主题快捷切换**：
  - 新增「跟随系统 / 浅色 / 深色」外观模式，并支持分别指定浅色首选主题（纸 / 雾）与深色首选主题（墨 / 苔 / 石墨），随配置持久化。
  - 左下角调色盘按钮升级为 SSOT 主题速切菜单（直选跟随系统或全部 5 套主题，支持键盘导航），快捷键 `Ctrl+T` 恢复按顺序轮换全部 5 套主题。
- **富文本悬停预览、行内格式与表格体验打磨**：
  - 双链悬停浮窗升级为富文本结构化预览（支持标题、列表、引用、表格、代码块与加密块安全胶囊，隐藏密文）；加入寡行规则（≤ 4 行直接展示，避免出现多余「还有 1 行…」）并自动剔除截断末尾的孤儿标题。
  - 行内解析器补齐 `*斜体*`、`~~删除线~~` 与 `==高亮==` 渲染（避免 `a * b * c` 数学乘号误判），副窗格与预览表格同步受益。
  - 主编辑器、副窗格、悬停预览与 Miniflux 阅读器四处表格统一复用 `text_input::table` 解析、列宽分配与列对齐，并统一使用 `ActiveTheme::table_header_bg()` / `table_zebra_bg()` 自适应 5 套主题（修复斑马纹脏灰）；主编辑器表格支持单元格内双链悬停预览与点击跳转。
- **编辑器与侧栏细节修复**：
  - 修复侧栏内联重命名时输入框失去焦点后未能自动提交保存的问题（空名取消、非法或重名报错提示、按 `Esc` 取消）。
  - 空笔记在编辑态与只读副窗格中显示淡灰占位提示，避免首次打开空文档误以为白屏。
- **双端 UI SSOT 全面收口与防回归门禁**：
  - 下沉 `ActiveTheme::with_alpha` 与表格色阶辅助方法；知识图谱卡片收口至 `choice_chip` / `slider`；新增 `segmented_icons` 统一顶栏与底栏模式切换器；新增 `floating_banner` 与 `scrim_shell` 统一 3 处底部悬浮通知条与 5 处全屏遮罩（清理 7 条 `ui-ssot-allow` 白名单豁免）；局域网远程解锁页 CSS 令牌改为直接从 `theme_tokens::{PAPER, INK}` 生成。
  - 移动端 `jiyue_controls.dart` 新增 `JiyueProgressBar` 与 `showJiyueSnackBar` 并扩展多行 `JiyueTextField`，替换 14 个文件中的 49 处裸 `SnackBar` 与多行原生输入框；升级 `scripts/check-ui-ssot.py` 与 `mobile/test/ui_ssot_test.dart` 防止回归。

---

### English

**Mobile Knowledge Graph, Independent Light/Dark Themes, Rich Hover Previews & Full UI SSOT Consolidation**
- **Mobile knowledge graph**:
  - Exposed `jiyue_vault_graph` in `jiyue-ffi` (with a pure-Dart fallback in `mobile/`), adding global and 1–2 hop local graph views, tag and isolated-node filters, pinch-to-zoom/pan gestures, and tap-to-open navigation.
- **Desktop appearance modes & quick theme switcher**:
  - Added System / Light / Dark appearance modes with independent persisted preferred Light (Paper / Fog) and Dark (Ink / Moss / Graphite) themes.
  - Upgraded the sidebar palette button to an SSOT quick-switch menu covering Follow System and all 5 themes with keyboard navigation, and restored `Ctrl+T` to cycle through all 5 themes.
- **Rich hover previews, inline formatting & table polish**:
  - Upgraded wikilink hover previews to structured rich blocks (headings, lists, quotes, tables, code blocks, and safe encrypted-block pills with ciphertext hidden), applying a widow rule (≤ 4 rows shown in full instead of "+1 more row…") and dropping trailing orphan headings when truncated.
  - Added `*italic*`, `~~strikethrough~~`, and `==highlight==` inline parsing (ignoring `a * b * c` spacing) across previews and secondary panes.
  - Unified all four table renderers (editor, secondary pane, hover preview, and Miniflux reader) on `text_input::table` parsing/sizing/alignment and theme-adaptive `ActiveTheme::table_header_bg()` / `table_zebra_bg()` tokens; enabled wikilink hover and click navigation inside editor table cells.
- **Editor & sidebar fixes**:
  - Fixed sidebar inline rename to auto-commit on blur (empty names cancel silently, invalid/duplicate names report an error, `Esc` cancels).
  - Added muted empty-note placeholders in both editing and read-only secondary panes so blank notes no longer appear like white screens.
- **Full dual-platform UI SSOT consolidation & regression gates**:
  - Sunk `ActiveTheme::with_alpha` and table header/zebra helpers; migrated graph controls to `choice_chip` / `slider`; added `segmented_icons`, `floating_banner`, and `scrim_shell` (removing 7 `ui-ssot-allow` exemptions); generated LAN remote-unlock CSS variables directly from `theme_tokens::{PAPER, INK}`.
  - Added `JiyueProgressBar` and `showJiyueSnackBar` plus multiline `JiyueTextField` options on Android (replacing 49 raw `SnackBar` calls and a raw multiline field), and tightened `scripts/check-ui-ssot.py` and `mobile/test/ui_ssot_test.dart`.

## [0.7.0] - 2027-01-02

### 中文

**Miniflux RSS 订阅与剪藏、原生独立更新进度窗口、智能平台字体与全端 UI SSOT 加固（#12）**
- **自托管 Miniflux RSS 订阅阅读与一键剪藏（#12）**：
  - 新增默认关闭的 `jiyue-miniflux` 薄客户端与独立安静阅读视图（未开启时完全隐藏侧栏入口且零网络请求），API Token 仅保存在用户级 `credentials.toml`，支持 `env:` / `cmd:` 引用。
  - 支持分类/订阅源筛选、关键词搜索、分页加载、已读/星标切换、全文抓取、按需 AI 摘要（受 AI 开关门控）、键盘 `j`/`k` 切篇与配图磁盘缓存渲染。
  - 支持一键全部标为已读（按当前订阅源、分类或全账号调用对应 Miniflux v1 接口，带二次确认弹窗防误触）。
  - 一键剪藏为带 frontmatter 的 Markdown 笔记，默认启用「剪藏时本地保存图片」——后台异步下载/复用缓存并将远端配图落盘到笔记库附件目录（兼容 `${note}.assets` 动态子文件夹），自动改写为本地链接。
- **原生 GPUI 独立更新进度窗口与自更新加固**：
  - 点击「立即重启安装」改为自复制 `jiyue-updater` 独立进度窗口，主进程在握手就绪后安全退出并释放锁，窗口实时展示「等待退出 → 解压 → 逐文件复制 → 完成 / 失败恢复」（含重试、查看日志与启动原版本）。
  - 后台检测到新版本或下载就绪后，主界面活动栏设置图标与设置「关于」行显示常驻圆点角标，Toast 附带「前往更新」按钮直达；支持 HTTP `Range` 断点续传与取消下载（保留 `.part`）。
  - Windows 便携版切换为纯 Rust `zip` 解压（防 Zip Slip、逐文件进度），覆盖前备份并在中途失败时自动回滚；安装进行中拦截窗口关闭防误关；修复 Linux AppImage 下优先取 `APPIMAGE` 真实路径；升级重启后自动清理历史安装包缓存（保留 `update.log`）。
- **跨平台智能默认字体优选链**：按 Windows / macOS / Linux 自动依次匹配已安装的系统界面、衬线标题与等宽代码字体，启动即枚举并在「外观 → 字体族」直接显示实际解析到的系统字体，收口全仓 12 处残留硬编码字体。
- **全功能细节打磨与双端 UI SSOT 加固**：
  - 可选模块统一收口为「未开启即隐藏」（AI / 同步状态栏、锁屏按钮、Miniflux 入口与摘要按钮）；修复切标签/非编辑器模式下分屏与状态栏错位、工具栏与快捷键越界等问题。
  - 重构 AI 选区操作浮窗为紧凑双列分组面板，支持动态锚点翻转、键盘方向键导航与结果卡动态避让。
  - 双端补齐内容块加密「忘记口令无法找回、本地不存储口令」警示横幅。
  - 升级桌面端 `scripts/check-ui-ssot.py`（新增语义软底色、裸动画与裸遮罩门禁）及移动端 `ui_ssot_test.dart`（新增禁裸 Material 控件与 `JiyueSpinner` 统一），收编多处手写弹窗、横幅与加载环。

---

### English

**Miniflux RSS Reader & Clipper, Native Standalone Updater Window, Smart Platform Fonts & Full-Stack UI SSOT Hardening (#12)**
- **Self-hosted Miniflux RSS reader & Markdown clipper (#12)**:
  - Added the opt-in `jiyue-miniflux` client and calm reader view (hidden with zero network calls when disabled). API tokens live exclusively in user-level `credentials.toml` with `env:` / `cmd:` support.
  - Supports category/feed filtering, search, pagination, read/starred toggles, full-content fetching, on-demand AI summaries (gated on AI being enabled), `j`/`k` navigation, and disk-cached remote images.
  - Added one-click mark-all-as-read scoped to the active feed, category, or full account with a confirmation modal.
  - Clip articles into frontmatter-rich Markdown notes; defaults to downloading remote images locally into the vault attachment folder (compatible with `${note}.assets`) and rewriting links locally.
- **Native GPUI standalone updater window & self-update hardening**:
  - Replaced headless exit-and-wait updates with a self-copied standalone GPUI updater window showing live waiting/extracting/copying/done/error stages, retry, log viewing, and relaunch-previous recovery.
  - Added persistent update badge dots on the sidebar settings icon and About category plus an actionable Toast button jumping straight to Settings → About; added HTTP `Range` resume and cancellable downloads (preserving `.part` files).
  - Replaced Windows portable `Expand-Archive` with pure-Rust `zip` extraction (Zip Slip protection, per-file progress) plus backup/rollback on copy failure; blocked accidental window close during installation; resolved real Linux AppImage path via `APPIMAGE`; cleaned stale cached installers after successful upgrades while preserving `update.log`.
- **Smart cross-platform default font fallback chain**: Automatically selects the best installed UI, heading serif, and monospace code faces for Windows, macOS, and Linux at startup, displays the resolved system face in Appearance settings, and removes 12 remaining hardcoded font sites.
- **UX polish & dual-platform UI SSOT hardening**:
  - Optional integrations now hide cleanly when disabled (AI/sync status items, lock button, Miniflux entry & summary action); fixed viewport/toolbar/statusbar mismatches when switching between notes, graph, and RSS views.
  - Redesigned the AI selection menu as a compact two-column grouped popover with smart viewport positioning, arrow-key navigation, and result-card avoidance.
  - Added explicit irrecoverable-passphrase warnings for encrypted content blocks on both desktop and Android.
  - Strengthened desktop `scripts/check-ui-ssot.py` and mobile `ui_ssot_test.dart`, consolidating custom banners, modals, and `JiyueSpinner` loaders.

## [0.6.4] - 2027-01-01

### 中文

**内容块加密、应用锁屏、全端 UI SSOT 升级与设置搜索（#11）**
- **内容块加密（Argon2id + XChaCha20-Poly1305，#11）**：支持对笔记内任意内容块独立加密，密文以 `jiyue-enc` 代码块保存；锁屏或切后台自动清空内存明文与会话密钥；AI 上下文、全文检索、HTML 静态站导出、预览摘要与历史版本均严防密文与明文泄漏。
- **桌面端应用锁屏与多样化解锁**：支持数字 PIN、口令、九宫格拖拽手势（含共线中点补全）、图片点击位置、方向键暗码、敲击节奏、系统生物识别（Windows Hello / Touch ID）以及局域网手机扫码一次性确认解锁，并修复多处锁屏绕过隐患。
- **桌面端全仓 UI 单一真实来源（SSOT）升级与门禁**：
  - 统一按钮、输入框、选择框、徽标、弹窗与状态横幅语义色与圆角，新增 CI 门禁 `scripts/check-ui-ssot.py`（并禁止业务页新增裸 `deferred()` 浮动下拉）。
  - 将字体选择器、模板选择器、快捷键录制、安全凭据录入向导、AI 服务商编辑表单统一升格为居中 SSOT 弹窗（`overlay::modal`）；日记日期格式改为所见即所得预设条；修复快捷键捕获阶段被搜索框抢键问题。
  - 修复全仓滚动列表行缺 `.flex_none()` 压扁腰斩及 5 处 `overflow_hidden` 截断滚不动的问题；滑块改为仅按住 `Shift + 滚轮` 微调，避免滚动设置页误调数值。
  - 「外观 → 字号与排版」预览升级为多行 Rust 语法高亮代码块（带语言顶栏与当前代码字体/字号标示），修复阅读模式代码块字号未跟随外观设置的问题。
  - **设置页全分类实时搜索**：左侧导航顶部新增搜索框（`Ctrl+F` 聚焦，`↑↓` 选择、`Enter` 直达、`Esc` 清空），支持中文、英文、拼音首字母/全拼、多词组合与全部可配置快捷键检索。
- **HTML / 静态站导出与局域网扫码解锁页升级**：对齐 Paper / Ink 配色与响应式排版、浅深色原生 UI 自适应及安全区适配；修复静态站 `search-index.json` 泄漏 `jiyue-enc` 密文的隐患，并升级加密块占位卡片样式。
- **Flutter 移动端升级（`mobile/` + `jiyue-ffi`）**：暴露 C-ABI 内容块加解密接口并剥离预览/搜索密文；新增阅读器加密安全卡（仅内存解密查看/编辑/改密重加密/永久解密，切后台自动清除）、编辑器加密选区入口、桌面端局域网扫码确认解锁、5 套主题轮换修复与 SSOT 控件对齐。
- **其他修复与改进**：修复侧栏内联重命名失焦自动提交与 Linux 窗口句柄回退隐患；GitHub Bug 反馈模板切换为必填 Issue Form（要求平台与版本号）。

---

### English

**Content-Block Encryption, App Lock, Full-Stack UI SSOT Overhaul & Settings Search (#11)**
- **Content-block encryption (Argon2id + XChaCha20-Poly1305, #11)**: Encrypt individual note blocks stored as `jiyue-enc` fenced blocks. Plaintext and cached session keys live only in zeroized memory and clear on lock/background. AI context, search snippets, HTML static site export, previews, and version history prevent ciphertext and plaintext leaks.
- **Desktop app lock with multiple unlock methods**: Supports PIN, passphrase, swipeable 3×3 pattern pad (with collinear midpoint auto-fill), picture-click points, arrow-key code, tap rhythm, OS biometrics (Windows Hello / Touch ID), and one-time LAN phone QR unlock confirmation, along with lock-bypass fixes.
- **Desktop UI Single Source of Truth (SSOT) overhaul & CI gate**:
  - Consolidated controls, badges, modals, and semantic theme tokens; added `scripts/check-ui-ssot.py` (including a ban on raw `deferred()` floating popovers outside `widgets/`).
  - Promoted font pickers, template pickers, shortcut capture, security enrollment wizards, and AI provider editing into centered `overlay::modal` dialogs; switched daily date format presets to an inline option rail; moved shortcut capture into the capture phase so search inputs cannot swallow keys.
  - Fixed row squashing (`flex_none()`) and `overflow_hidden` clipping across scrollable lists/menus; restricted slider wheel adjustments to `Shift + Wheel` so scrolling settings never changes values accidentally.
  - Upgraded the Appearance typography preview to a multi-line syntax-highlighted Rust code block reflecting active theme, font family, and size, and fixed reading-mode code blocks to follow configured font metrics.
  - **Live cross-category Settings search**: Added a sidebar search box (`Ctrl+F` to focus, `↑↓` select, `Enter` jump, `Esc` clear) matching Chinese, English, pinyin initials/full pinyin, multi-word AND queries, and live keyboard shortcuts.
- **HTML / static site export & LAN QR unlock page upgrade**: Aligned with Paper / Ink palettes, responsive typography, native `color-scheme` support, and safe-area insets; fixed `search-index.json` leaking `jiyue-enc` ciphertext and upgraded encrypted block placeholder cards.
- **Flutter mobile upgrade (`mobile/` + `jiyue-ffi`)**: Exposed C-ABI encrypt/decrypt helpers and stripped ciphertext from previews/search; added inline reader security cards (RAM-only decrypt/edit/re-encrypt/permanent decrypt with auto-wipe on background), editor encrypt-block actions, LAN desktop QR unlock confirmation, 5-theme cycling fix, and SSOT control alignment.
- **Other fixes**: Committed sidebar inline rename on blur with window-handle fallback (helping Linux Wayland/X11 focus edge cases); switched the GitHub bug report template to a required issue form.

## [0.5.7] - 2026-12-29

### 中文

**附件子文件夹模板变量与笔记重命名/移动联动（#4）**
- **支持 `SubfolderOfNote` 模板变量（Typora 风格）**：在附件子文件夹配置中新增 `${note}`（笔记名，不含扩展名）、`${noteExt}`（含扩展名的笔记文件名）与 `${date}`（`YYYYMMDD`）变量展开，变量值按单段路径安全清洗后插入；未知 `${...}` 变量按原样保留，并在保存设置时通过 `ToastKind::Warn` 提醒。
- **笔记重命名/移动自动联动专属附件目录与 Markdown 相对链接**：
  - 仅当模板包含 `${note}` 或 `${noteExt}` 且不含 `${date}` 时触发联动（`plan_subfolder_move`），避免误移共享目录或按日期拆分的目录。
  - 桌面端（`rename_step` / `undo_rename`）在笔记重命名或移动成功后自动迁移专属附件目录，并通过 `rewrite_md_folder_links` 同步改写自身及其他笔记中指向旧目录的 Markdown 相对链接（跳过双链、外链及同前缀兄弟目录如 `foo.assets2/`）；撤销重命名时同步移回目录并恢复原文。目标冲突或移动失败仅发出警告，不阻塞笔记重命名/移动。
  - 移动端 FFI（`jiyue-ffi` `rename_note`）复用同一套 `plan_subfolder_move` 与 `rewrite_md_folder_links` 逻辑，同步搬移专属附件目录并原子写回受影响笔记。
- **更新设置提示与配置模板说明**：同步更新附件设置弹窗说明文案与 `config/templates.rs` 注释，注明支持的三个模板变量。

---

### English

**Per-Note Attachment Subfolder Template Variables & Rename/Move Sync (#4)**
- **Support template variables in `SubfolderOfNote` (Typora-style)**: Added `${note}` (note stem without extension), `${noteExt}` (full note filename), and `${date}` (`YYYYMMDD`) expansion with path-component sanitization. Unknown `${...}` placeholders are left intact and trigger a `ToastKind::Warn` toast on save.
- **Sync dedicated attachment folders and Markdown relative links on note rename/move**:
  - Added `plan_subfolder_move`, triggering only when the template uses `${note}` or `${noteExt}` and does **not** use `${date}` so shared and date-based folders are never moved accidentally.
  - On desktop (`rename_step` / `undo_rename`), moving or renaming a single note now moves its dedicated attachment folder and updates relative Markdown links across the vault via `rewrite_md_folder_links` (leaving wikilinks, external URLs, and shared-prefix siblings like `foo.assets2/` untouched). Undo moves the folder back and restores original note text. Conflicts or folder-move failures warn without blocking the note rename/move.
  - In `jiyue-ffi` (`rename_note`), reused `plan_subfolder_move` and `rewrite_md_folder_links` to move the dedicated attachment folder and atomically rewrite affected notes.
- **Update settings hint and config template comment**: Documented `${note}`, `${noteExt}`, and `${date}` in the attachment settings modal and `config/templates.rs`.

## [0.5.6] - 2026-12-28

### 中文

**WebDAV 同步兼容修复、安卓端按文件夹浏览及正式版合入主题卡修复**
- **修复 WebDAV 同步解析非 UTF-8 `content-disposition` 响应头报错（#5）**：在 `jiyue-sync` 的 HTTP 传输层新增 `SanitizingTransport`，在响应进入 OpenDAL 元数据解析前自动移除含非 ASCII / 非 UTF-8 字节的 `content-disposition` 头（保留合法 ASCII 头与 `etag`、`content-type` 等核心元数据），桌面端与 Android 移动端同步生效。
- **修复安卓端笔记库不按文件夹展示（#7）并新增目录侧边栏（#8）**：
  - 默认按文件夹层级展示 Obsidian 风格多级目录（显示子文件夹卡片与递归篇数 + 当前目录直属笔记），支持面包屑跳转根目录与任意上级目录、Android 系统返回键逐级回退（`PopScope`）。
  - 新增 Obsidian 风格左侧可折叠目录树侧边栏（`FolderDrawer`，支持左上角按钮及边缘滑动打开），可直接展开多级文件夹、快速跳转目录、点击直达笔记并支持底部一键切换笔记库与新建笔记。
  - 提供「文件夹 / 平铺」模式切换；搜索、筛选或平铺模式下自动为子目录笔记显示所属文件夹徽章。
  - 修复 `JiyueSectionHeader` 长标题窄屏溢出问题（补齐 `Expanded` 与单行省略号）。
- **补齐移动端 SVG 图标资产**：同步桌面端 `cloud` / `cpu` / `database` / `globe` / `server` / `shield` / `sliders` 7 个图标至 `mobile/assets/icons/`，修复资产一致性测试。
- **正式发布 v0.5.5 累积修复（#3）**：此前 `v0.5.5` 因 macOS arm64 runner 排队超时被标为 Pre-release 导致 `/releases/latest` 未推送给 `v0.5.4` 用户；本版本已启用单机 `macos-latest` 顺序构建双架构，正式包含「设置 → 外观 → 主题」预览卡布局修复与 Windows 自更新重启链路加固。

---

### English

**WebDAV Header Compatibility Fix, Mobile Folder Navigation & Stable Rollout of Theme Card Fix**
- **Fix WebDAV sync failing on non-UTF-8 `content-disposition` headers (#5)**: Added `SanitizingTransport` in `jiyue-sync` to strip `content-disposition` response headers containing non-ASCII / invalid UTF-8 bytes before OpenDAL parses response metadata (keeping valid ASCII headers and metadata such as `etag` and `content-type`), fixing both desktop and Android sync.
- **Fix Android vault view not grouping notes by folder (#7) & add sidebar folder drawer (#8)**:
  - Added folder-hierarchy browsing by default for nested vaults (subfolder cards with recursive note counts plus direct notes), clickable breadcrumbs, and `PopScope` system-back navigation up one folder level.
  - Added an Obsidian-style slide-out `FolderDrawer` (opened via the top-left sidebar button or edge swipe) with an expandable multi-level folder/note tree, quick folder jumps, direct note opening, and vault-switcher/new-note actions.
  - Added a Folder / Flat toggle; search, filtered, and flat views show a folder badge on nested notes.
  - Prevented narrow-screen overflow in `JiyueSectionHeader` with `Expanded` and ellipsis truncation.
- **Sync missing mobile SVG icons**: Copied `cloud`, `cpu`, `database`, `globe`, `server`, `shield`, and `sliders` icons into `mobile/assets/icons/` so mobile and desktop icon sets match.
- **Ship v0.5.5 fixes as a full stable release (#3)**: Because `v0.5.5` was marked as a Pre-release after a macOS arm64 runner queue timeout, `v0.5.4` users could not receive it via `/releases/latest`. With single-runner sequential macOS builds in place, `v0.5.6` formally ships the Settings theme card fix and Windows auto-update hardening.

## [0.5.5] - 2026-12-02

### 中文

**设置页主题预览卡布局修复与 Windows 自更新重启链路加固**
- **修复「设置 → 外观 → 主题」色卡被挤压成细竖条的问题（#3）**：为 `setting_card`、`form_block`、`form_row`、`form_row_with_extra`、设置滚动区与 `appearance_section` 补齐全宽约束（`.w_full()`），并为 `theme_card` 预览框补充最小宽度兜底与独立居中标题布局，确保 5 张主题预览卡始终等宽铺满。
- **加固应用内自更新与重启链路**：
  - 触发更新重启前先调用 `prepare_exit` 落盘未保存笔记、恢复日志与快照，并在退出前清理当前 PID 的单实例锁文件（`instance.lock`），避免跳过 `Drop` 导致的重启竞态。
  - Windows 便携版 ZIP 升级改为先解压至独立临时目录再带最长 10 秒重试覆盖安装目录，避免原地覆盖冲突导致程序文件不完整；MSI 静默升级增加详细安装日志（`%LOCALAPPDATA%\Jiyue\cache\updates\update.log`）、退出码记录与注册表 `InstallFolder` 路径回退，并在重启时显式指定工作目录。

---

### English

**Settings Theme Card Layout Fix & Windows Auto-Update Restart Hardening**
- **Fix Settings → Appearance → Theme preview cards collapsing into narrow vertical bars (#3)**: Added explicit full-width constraints (`.w_full()`) across `setting_card`, `form_block`, `form_row`, `form_row_with_extra`, the settings scroll body, and `appearance_section`, plus a minimum preview width fallback and centered label container in `theme_card` so all five theme swatches always render evenly at full width.
- **Harden in-app auto-update and restart flow**:
  - Call `prepare_exit` before launching the updater so dirty notes, recovery journals, and snapshots flush cleanly, and remove the current PID's `instance.lock` before exiting to prevent single-instance restart races.
  - Stage Windows portable ZIP extraction into a dedicated temporary directory before retrying file copies (up to 10 s) into the install directory, and add MSI verbose logging (`%LOCALAPPDATA%\Jiyue\cache\updates\update.log`), exit-code logging, `HKCU\Software\Jiyue\Install\InstallFolder` fallback, and explicit `-WorkingDirectory` on relaunch.

## [0.5.4] - 2026-12-02

### 中文

**Linux 无合成器 X11 黑屏修复与首次启动界面英文国际化完善**
- **修复无合成器 X11 环境下窗口纯黑的问题**：通过 `[patch.crates-io]` 引入 `gpui 0.2.2` X11 修复补丁（检测 `_NET_WM_CM_S*` 是否存在活跃合成器；无合成器时自动回退至 24-bit root visual，有合成器时保持 32-bit 透明 visual），修复无合成器窗口管理器（IceWM / i3 / dwm 等）与无头 `Xvfb` 环境下渲染黑屏问题。
- **补全首次启动笔记库选择界面（`VaultChooser`）双语文案**：将标题、副标题、操作按钮与缺失文件夹徽章全部接入 `i18n`（`zh-CN` / `en-US`），确保英文及 `C.UTF-8` 环境下无中文硬编码残留。

---

### English

**Linux Compositeless X11 Black-Window Fix & First-Run Vault Chooser i18n**
- **Fix black windows under compositeless X11 environments**: Patched `gpui 0.2.2` via `[patch.crates-io]` to check `_NET_WM_CM_S*` for an active compositor and fall back to the 24-bit root visual when none is running (while keeping 32-bit transparent visuals under compositors), fixing black rendering on compositeless WMs (IceWM, i3, dwm) and headless `Xvfb`.
- **Complete `VaultChooser` English/Chinese localization**: Moved the remaining hardcoded Chinese title, subtitle, buttons, and missing-folder badge onto `i18n` keys so `en-US` and `C.UTF-8` locales render purely in English.

## [0.5.3] - 2026-12-02

### 中文

**Linux x86_64 AppImage 打包与发布流水线修复**
- **修复新版 `appimagetool` 权限检查导致 `x86_64.AppImage` 缺失的问题**：`cargo-packager 0.11.8` 会以 `0744` 模式写入 `AppRun`，新版 `appimagetool` 会在打包前直接拒绝生成产物；现改为在 `cargo-packager` 通过 `linuxdeploy` 部署完 `jiyue.AppDir` 后直接修正权限（`AppRun` `0755` / 全目录 `a+rX`）、嵌入 `com.limitcool.jiyue.appdata.xml` 并调用 `appimagetool` 封包与二次校验，确保 `x86_64` 与 `aarch64` AppImage 稳定产出。
- **CI 缓存与构建环境优化**：缓存 Linux APT 系统依赖并对齐 `clippy` 运行环境至 `ubuntu-22.04`。

---

### English

**Linux x86_64 AppImage Packaging & Release Pipeline Fixes**
- **Fix missing `x86_64.AppImage` with newer `appimagetool` permission checks**: Newer `appimagetool` builds reject `cargo-packager 0.11.8`'s `0744` `AppRun` before creating an AppImage. The release workflow now fixes permissions (`0755` on `AppRun` and `a+rX` across `jiyue.AppDir`), embeds `com.limitcool.jiyue.appdata.xml`, validates metadata, and packs/verifies directly from the `linuxdeploy`-populated `AppDir` so both `x86_64` and `aarch64` AppImages are produced reliably.
- **CI caching & environment alignment**: Cached Linux APT packages and aligned `clippy` runner to `ubuntu-22.04`.

## [0.5.2] - 2026-12-02

### 中文

**三套工作台界面风格、禅模式、设置中心与排版升级，以及 Linux 集成与欢迎页修复**
- **新增三套界面风格与首次引导体验**：
  - 新增「悬浮纸张（`paper_float`）」「极简阅读（`minimal`）」「经典工作台（`classic`）」三套界面风格，支持与 5 套配色主题自由组合并实时预览；首次启动提供风格引导弹窗，后续可在「设置 → 外观」中随时切换。
- **禅模式与编辑器/状态栏体验升级**：
  - 新增禅模式（`Alt+Z` 一键进入/退出）及右上角悬浮极简视图切换条；支持 `Ctrl+M` 循环切换源码/实时/阅读模式与 `Ctrl+Shift+M` 快速进入阅读模式。
  - 状态栏新增字数统计、选区字数与预计阅读时长显示。
- **设置中心与字体排版全面改版**：
  - 重构设置页分类说明、视觉控件与分组布局，覆盖外观、字体排版（新增实时排版预览、代码字号自动跟随正文字号/独立调节与一键恢复默认，默认行高调整为 `1.6`）、日记/收集箱/待办/附件核心目录与一键生成标准模板、同步、AI、随手记与手机扫码同步。
- **Linux 桌面集成与默认语言回退修复**：
  - 在笔记库选择窗口与主窗口的 `WindowOptions` 中设置 `app_id = "jiyue"`（写入 X11 `WM_CLASS` / Wayland `app_id`），使 `xwininfo` 可正确识别窗口并让 Linux 桌面环境匹配 `jiyue.desktop`。
  - 新增 `locale_from_env_value` 解析环境变量语言：将 `C` / `C.*` / `POSIX` / `POSIX.*` 与 `en*` 正确映射为 `en-US`（`zh*` 映射为 `zh-CN`），修复无语言环境时默认语言判定问题并补充单元测试。
- **修复欢迎页「最近打开」长名称重叠（#3）**：
  - 右侧精简为仅显示笔记所在父目录，左右文本均支持宽度限制与单行省略号截断，并在鼠标悬停时通过 tooltip 显示完整相对路径，彻底解决长标题与路径重叠问题。

---

### English

**Three Workspace UI Styles, Zen Mode, Settings & Typography Overhaul, Linux Integration & Welcome Page Fix**
- **Three switchable UI styles & onboarding guide**:
  - Added **Paper Float** (`paper_float`), **Minimal** (`minimal`), and **Classic** (`classic`) workspace styles that combine freely with all 5 color themes, accompanied by an interactive first-run style onboarding modal and live previews in Settings → Appearance.
- **Zen Mode & editor/status bar upgrades**:
  - Added Zen Mode (`Alt+Z`) with a compact floating top-right view-mode switcher, plus `Ctrl+M` mode cycling (Source / Live / Read) and `Ctrl+Shift+M` quick Reading Mode.
  - Added live word count, selection word count, and estimated reading time to the status bar.
- **Settings center & typography overhaul**:
  - Redesigned settings sections, controls, and descriptions across Appearance, Typography (live font preview, auto-following or independent code font size, one-click reset, updated `1.6` default line height), Daily/Inbox/Todo/Attachments folders with standard template scaffolding, Sync, AI, Memos, and mobile QR sync.
- **Linux desktop integration & POSIX locale fallback fix**:
  - Set `app_id: Some("jiyue".to_string())` on both the vault chooser and main window `WindowOptions` (populating X11 `WM_CLASS` and Wayland `app_id`) so `xwininfo` identifies the window and Linux desktop environments match `jiyue.desktop`.
  - Added `locale_from_env_value` to map `C` / `C.*` / `POSIX` / `POSIX.*` and `en*` to `en-US` (`zh*` to `zh-CN`) with unit tests, fixing locale detection in minimal/unconfigured environments.
- **Fix Welcome page "Recent Notes" text overlap (#3)**:
  - Simplified the trailing metadata to show only the parent folder, applied flex truncation with ellipsis to both title and folder labels, and added a hover tooltip showing the full relative path.

## [0.5.1] - 2026-12-01

### 中文

**Windows 自定义安装路径与便携版发布、macOS 顶栏交通灯避让修复**
- **Windows MSI 支持自定义安装路径**：
  - 安装向导由极简模式切换为支持路径选择的 `WixUI_InstallDir` 流程（跳过协议页直接进入目录选择），可直接安装到任意盘符与目录；同时为 `INSTALLFOLDER` 启用 `Secure="yes"` 并补全许可证与第三方声明文件的卸载清理项。
- **Windows 新增免安装便携版与原地自更新**：
  - Release 同步构建并发布 `Jiyue-<version>-x64-portable.zip` 与 `Jiyue-<version>-arm64-portable.zip`，解压即可运行。
  - 桌面端自动比对 `HKCU\Software\Jiyue\Install\InstallFolder` 与当前程序所在目录以识别便携版安装，检查更新时自动匹配并下载便携版压缩包，重启时原地解压覆盖升级。
- **修复 macOS 左上角交通灯重叠问题**：
  - 将主窗口原生交通灯在 `38px` 顶栏内垂直居中定位（`12, 11`），并在非全屏状态下于活动栏顶部预留空拖动槽、同时于侧边栏顶栏及收起侧边栏后的标签栏左侧自动避让安全间距，彻底解决红黄绿按钮遮挡应用 Logo、笔记库标题及活动栏右边框竖线穿灯问题。

---

### English

**Custom Windows Install Path, Portable ZIP Releases & macOS Traffic-Light Layout Fix**
- **Custom install directory in Windows MSI**:
  - Switched the WiX v6 installer wizard from `WixUI_Minimal` to `WixUI_InstallDir` (with `LicenseAgreementDlg` skipped) so users can choose any installation drive and folder directly in the GUI, marked `INSTALLFOLDER` as `Secure="yes"`, and added `RemoveFile` entries for license and notice files on uninstall.
- **Windows portable ZIP releases & in-place auto-update**:
  - Enabled building and publishing `Jiyue-<version>-x64-portable.zip` and `Jiyue-<version>-arm64-portable.zip` alongside the MSI installers.
  - Added automatic MSI-vs-portable detection (`HKCU\Software\Jiyue\Install\InstallFolder` vs. executable directory) so portable builds fetch `-portable.zip` updates and extract in-place on restart.
- **macOS traffic-light overlap fix**:
  - Centered macOS window traffic lights in the 38 px header (`(12, 11)`), reserved a frameless drag strip at the top of the activity bar, and added adaptive left drag spacers to the sidebar header and collapsed tab bar when not in fullscreen—eliminating overlap with the app logo, vault title, and activity bar right border.

## [0.5.0] - 2026-11-29

### 中文

**端到端加密同步、中文拼音检索、单二进制 MCP 与编辑器体验升级**
- **端到端加密同步（E2EE）、并发同步与 WebDAV 加固**：
  - 在 `jiyue-sync` 新增内容级加密包装 `EncryptedStore<S>`（Argon2id 主密钥 + BLAKE3 单文件子密钥 + XChaCha20-Poly1305 AEAD，`JYE2EE01` 魔数头），自动兼容既有明文桶、保留远端路径结构与 S3 版本历史，并通过配置导出二维码与 `jiyue-ffi` 透传至 Android 移动端。
  - 新增批内并发同步（默认 `concurrency = 6`）与冲突单文件重规划；加固 WebDAV 自动逐级创建缺失目录（`MKCOL`）与不支持条件写时的 `stat` 预检；新增 Cloudflare R2 / 阿里云 OSS / 腾讯云 COS / AWS S3 / MinIO / 坚果云 / Nextcloud / 群晖 NAS 一键预设与同步增量热重载。
- **单实例 IPC、`jiyue://` 深度链接与跨平台交互打磨**：
  - 新增本地单实例锁与 TCP Token 认证唤醒转发，支持 `jiyue://open`、`jiyue://daily`、`jiyue://new`、`jiyue://search` 协议链接在已运行窗口直接响应。
  - 补全非 Windows 平台多行 `file://` 剪贴板图片路径解析与 macOS 标题栏窗口拖动交互。
- **中文拼音检索、嵌套标签树、出链面板、孤立附件清理与单二进制 `jiyue mcp`**：
  - 快速切换（`Ctrl+K`）、命令面板（`Ctrl+P`）与行内 `[[` / `![[` / `#` 补全全面支持中文全拼与首字母模糊匹配（含中英混拼）。
  - 侧边栏升级为可折叠多级标签树，全文检索 `#parent` 自动匹配 `#parent/...` 子级嵌套标签。
  - 右侧检查器反向链接标签页新增当前笔记的「出链」与「未创建链接」列表（点击即可新建并打开）；命令面板新增「清理孤立附件」扫描并将未引用附件安全移入 `.trash/`。
  - 保留单桌面二进制架构，恢复并内嵌 `jiyue mcp` stdio 子命令，支持 AI 客户端通过标准 MCP 协议直接读写笔记库。
- **代码块高亮升级与标题/列表折叠**：
  - 代码块语法高亮升级为纯 Rust `syntect`（支持多行块注释与多行字符串上下文状态、HTML/CSS/Markdown/Diff/Java/C# 等多语种扩展，并保留 TOML 轻量高亮兜底）。
  - 新增 ATX 标题（H1–H6）与缩进列表内存态折叠（不修改 `.md` 原文）：支持左侧折叠箭头、折叠后行尾 `… N 行` 药丸徽标、点击切换、快捷键（`Ctrl+Shift+[` 切换当前折叠、`Ctrl+Alt+[` 全部折叠、`Ctrl+Alt+]` 全部展开）及命令面板入口。

---

### English

**End-to-End Encrypted Sync, Pinyin Search, Embedded MCP & Editor Enhancements**
- **E2EE sync, parallel batches, and WebDAV hardening**:
  - Added content-level encryption wrapper `EncryptedStore<S>` in `jiyue-sync` (Argon2id + BLAKE3 per-file keys + XChaCha20-Poly1305 with `JYE2EE01` header), staying backwards-compatible with existing plaintext buckets while preserving object paths and S3 version history; synced across desktop, `jiyue-ffi`, QR export, and Android.
  - Added concurrent transfer batches (`concurrency = 6` by default) with single-file conflict replanning, WebDAV recursive `MKCOL` directory creation and `stat` fallback when conditional `PUT` is unsupported, one-click presets (Cloudflare R2, Aliyun OSS, Tencent COS, AWS S3, MinIO, Nutstore, Nextcloud, Synology), and incremental vault reload on sync changes.
- **Single-instance IPC, `jiyue://` deep links & cross-platform polish**:
  - Added loopback single-instance forwarding with token authentication and `jiyue://open|daily|new|search` URI handling.
  - Added multi-line `file://` clipboard image URI parsing on non-Windows platforms and macOS titlebar window dragging.
- **Chinese pinyin fuzzy matching, nested tags, outgoing links, orphan cleaner & embedded `jiyue mcp`**:
  - Added full-pinyin, initial-letter, and mixed CJK/ASCII fuzzy matching to Quick Switcher, Command Palette, and inline `[[` / `![[` / `#` completions.
  - Upgraded the sidebar tag view to a collapsible hierarchy tree and made `#parent` search filters match `#parent/...` sub-tags.
  - Added Outgoing Links and Unresolved Links sections to the right inspector (with one-click note creation), added an Orphan Attachments cleaner via Command Palette moving unused files safely to `.trash/`, and embedded `jiyue mcp` as a subcommand inside the single desktop binary.
- **Syntect multi-line code highlighting & heading/list folding**:
  - Replaced the lightweight tokenizer with pure-Rust `syntect` for stateful multi-line code block highlighting across languages (with a dedicated TOML fallback).
  - Added in-memory folding for ATX headings (H1–H6) and indented lists with gutter chevrons, trailing `… N 行` pill badges, click/command-palette toggles, and `Ctrl+Shift+[` / `Ctrl+Alt+[` / `Ctrl+Alt+]` bindings.

## [0.4.2] - 2026-11-24

### 中文

**Linux AppImage 兼容性与打包修复**
- **Linux 发布环境切换至 Ubuntu 22.04**：将 Release 流水线的 Linux x86_64 与 ARM64 构建环境切换为 `ubuntu-22.04` / `ubuntu-22.04-arm`，使生成的二进制与 AppImage 兼容 `glibc >= 2.35`（支持 Ubuntu 22.04、Debian 12 等主流发行版）。
- **修复 AppImage 权限并补充 AppStream 元数据**：在 `cargo-packager` 打包后使用 `appimagetool` 重打包，将 `AppRun` 权限由 `0744` 修正为 `0755`（修复 `firejail` 等沙箱下的 `Permission denied` 启动失败），并嵌入 `com.limitcool.jiyue.appdata.xml`（包含 `desktop-file-validate` 与 `appstreamcli validate-tree` 校验）。

---

### English

**Linux AppImage Compatibility & Packaging Fixes**
- **Build Linux releases on Ubuntu 22.04**: Switched Linux x86_64 and ARM64 release runners to `ubuntu-22.04` / `ubuntu-22.04-arm` so binaries and AppImages stay compatible with `glibc >= 2.35` (Ubuntu 22.04, Debian 12, and newer distributions).
- **Fix AppImage permissions & embed AppStream metadata**: Repack the `cargo-packager` output with `appimagetool` to fix `AppRun` permissions from `0744` to `0755` (resolving `Permission denied` under firejail/sandboxes), embed `com.limitcool.jiyue.appdata.xml`, and validate with `desktop-file-validate` and `appstreamcli validate-tree`.

## [0.4.1] - 2026-11-20

### 中文

**移动端「速记 · 笔记待办」闭环与 Android 系统分享入库**
- **Rust FFI 收件箱与附件原子导入（`jiyue-ffi`）**：
  - 复用 `jiyue-core::inbox` 与 `jiyue-md::attach`，新增 `jiyue_inbox_summary`、`jiyue_inbox_append`、`jiyue_inbox_toggle_todo`、`jiyue_inbox_delete_entry` 与 `jiyue_inbox_import_file` C-ABI 接口，使移动端与桌面端共用同一套 `Inbox/随手记.md`、`## 记录` 日记节与附件导入规则。
- **Android 移动端「速记」一级视图与系统分享接收**：
  - 将底部「速记」标签升级为完整收件箱页面（`InboxPage`）：支持在「随手记 / 待办 `- [ ]` / 今日日记」三种模式间一键切换录入、相册图片直导入库、随手记时间线浏览/复制/移除，以及笔记内 `- [ ]` 待办汇总与原地勾选。
  - 注册并打通 Android 系统 `ACTION_SEND`（纯文本 / 图片 / 任意文件）与 `ACTION_SEND_MULTIPLE`（多图）分享接收链路，支持冷启动与热启动弹出确认弹窗（`ShareImportSheet`），将外部分享内容直接沉淀到笔记库并参与 S3 / WebDAV 跨端同步。

---

### English

**Mobile Quick Capture, Vault Todo Dashboard & Android System Share Ingestion**
- **Rust FFI Inbox & Atomic Attachment Import (`jiyue-ffi`)**:
  - Exposed `jiyue_inbox_summary`, `jiyue_inbox_append`, `jiyue_inbox_toggle_todo`, `jiyue_inbox_delete_entry`, and `jiyue_inbox_import_file` atop `jiyue-core::inbox` and `jiyue-md::attach`, aligning mobile capture streams (`Inbox/随手记.md`), daily `## 记录` entries, and attachment imports with desktop.
- **Android Mobile Inbox Tab & System Share Receiver**:
  - Upgraded the mobile Quick Capture tab into a full `InboxPage` supporting mode switching (Fleeting Note / `- [ ]` Todo / Daily Note), gallery image import, chronological capture timeline (copy, delete, jump to source note), and vault todo aggregation with inline checkbox toggling.
  - Added Android `ACTION_SEND` (`text/plain`, `image/*`, `*/*`) and `ACTION_SEND_MULTIPLE` (`image/*`) share sheet integration with `ShareImportSheet`, letting external text, images, and files land directly in the vault for S3 / WebDAV sync.

## [0.4.0] - 2026-11-18

### 中文

**单二进制架构收敛与桌面端核心写作、双链、局部图谱全面打磨**
- **架构精简与单二进制收敛**：
  - 彻底移除 `jiyue-mcp` 与 `jiyue-query` 自定义查询方言，回归纯本地 `.md` 目录作为唯一事实来源，AI Agent 可直接原生读写笔记目录，零方言心智负担；安装包、第三方许可声明与全平台 CI 流水线同步收敛为单二进制架构。
- **浮动格式条、内联自动补全与流式表格编辑**：
  - 新增**选中文本浮动格式条（Bubble Toolbar）**与双向智能格式切换：支持加粗 `**`、斜体 `*`、删除线 `~~`、高亮 `==`、行内代码 `` ` ``、转为双链 `[[...]]` 及 AI 选区操作入口，配齐 `Ctrl+Shift+B`、`Ctrl+I`、`Ctrl+Shift+X`、`Ctrl+Shift+H`、`Ctrl+E`、`Ctrl+Shift+K` 编辑器快捷键与命令面板项。
  - 新增**原生内联自动补全**：输入 `[[`、`![[`、`[[笔记#` / `[[#`、`#标签` 时在光标处弹出不抢焦点的实时候选浮窗，支持标题、相对路径、`aliases` 别名消歧与 H1–H6 标题锚点，并完整兼容自动配对括号与中文输入法。
  - 升级 **GFM 表格源码流式编辑辅助**：在表格内按 `Tab` / `Shift+Tab` 智能跨格跳转并自动跳过分隔行，表尾末格按 `Tab` 或数据行按 `Enter` 自动在下方插入同列数空行，在空数据行再次按 `Enter` 自动清理并退出表格。
  - 扩展**代码块多语言语法高亮**：覆盖 Rust、Python、JS/TS、Go、C/C++/C#/Java/Kotlin/Swift/Dart、Shell/PowerShell、TOML/YAML/JSON/INI 与 SQL。
- **双链悬停预览、右侧栏局部图谱与反链转双链**：
  - 新增主编辑区**双链悬停预览卡片（Hover Page Preview）**：悬停 `[[双链]]` 即时展示跳过 YAML Frontmatter 的目标摘要，支持 `#标题` 与 `#^块` 精准切片预览。
  - 右侧检查器新增**局部图谱（Local Graph）**页签：支持查看当前活动笔记 `1 跳` / `2 跳` 连通子图，基于力导向居中布局、悬停高亮、点击打开笔记（按住 `Ctrl`/`Cmd` 或中键后台新标签打开）与一键进入全局图谱。
  - 升级右侧栏**反向链接精准跳行**，并为「未链接的提及」新增**一键转为 `[[双链]]`**（自动跳过 Frontmatter、代码块、行内代码与已有链接，支持版本快照与撤销）。
- **桌面端热路径与增量重载性能优化**：
  - 新增 `ZedBuffer::replace_range_raw`、笔记 `aliases` 缓存、`disk_stamp` 与 `Vault::reload_from_disk` 增量索引刷新，拆分 Vault 修订号消除打字与滚动时的冗余重算，并修正撤销/同步/AI 底部提示条的对齐坐标。

---

### English

**Single-Binary Convergence & Desktop Writing, Linking, and Local Graph Overhaul**
- **Single-binary architecture convergence**:
  - Removed `jiyue-mcp` and `jiyue-query` custom query DSL, doubling down on plain local Markdown directories as the single source of truth without external protocol layers or query syntax overhead. Converged installers, third-party notices, and cross-platform CI workflows into a clean single-binary setup.
- **Floating format toolbar, inline completions, and fluid table editing**:
  - Added a **floating selection format bubble toolbar** and smart bidirectional inline toggle (`**bold**`, `*italic*`, `~~strike~~`, `==highlight==`, `` `code` ``, `[[wikilink]]`, plus quick AI selection actions) with `Ctrl+Shift+B`, `Ctrl+I`, `Ctrl+Shift+X`, `Ctrl+Shift+H`, `Ctrl+E`, and `Ctrl+Shift+K` bindings and command palette commands.
  - Added **native inline autocompletion** at the caret for `[[`, `![[`, `[[Note#` / `[[#`, and `#tag` with note titles, path disambiguation, frontmatter `aliases`, and H1–H6 heading anchors while remaining compatible with auto-paired brackets and IME composition.
  - Added **fluid GFM table source editing**: `Tab` / `Shift+Tab` navigates across cells while skipping delimiter rows and appending new rows at the tail; `Enter` continues with a matching empty row and pressing `Enter` on an empty row exits the table cleanly.
  - Expanded **multi-language fenced code highlighting** across Rust, Python, JS/TS, Go, C/C++/C#/Java/Kotlin/Swift/Dart, Shell/PowerShell, TOML/YAML/JSON/INI, and SQL.
- **Hover page preview, right-panel Local Graph & one-click unlinked mentions**:
  - Added **hover page preview cards** on `[[wikilinks]]` in the main editor, skipping YAML frontmatter and supporting `#heading` and `#^block` targeted excerpts.
  - Added a **Local Graph** tab to the right inspector panel displaying `1-hop` / `2-hop` neighborhoods centered on the active note with force-directed layout, hover emphasis, click-to-open (or background tab via `Ctrl`/`Cmd`/middle click), and full graph navigation.
  - Added **precise jump-to-line** for backlinks and **one-click linking** for unlinked mentions (safely skipping frontmatter, code blocks, inline code, URLs, and existing links with undo/history snapshots).
- **Desktop hot-path & incremental reload optimizations**:
  - Added incremental `ZedBuffer::replace_range_raw`, `Note` alias/stamp caching, `Vault::reload_from_disk` incremental refresh, split vault revision tracking to eliminate typing/scroll recomputation stalls, and aligned bottom overlay banner offsets with sidebar width.

## [0.3.8] - 2026-11-16

### 中文

**本地优先「随手记 · 待办 · 日记」闭环与 Memos 可选增强化**
- **无需 Memos 即可开箱即用的本地随手记与待办工作流**：
  - 新增本地随手记与待办核心引擎（配置存于 `<vault>/.jiyue/config.toml` 的 `[inbox]` 段）：默认采用「单文件时间流」（写入 `Inbox/随手记.md`，按 `## YYYY-MM-DD` 日期分段且最新条目置顶），同时支持「追加到今日日记」与「每条新建独立卡片」。
  - 侧边栏「随手记与待办」面板全面切换为纯本地 Markdown 实时读写并与已打开的编辑器无感同步（保留光标位置）：支持快速记录随手记或待办、原地勾选完成状态、点击跳转对应笔记行与删除条目；Memos 降级为可选远端增强服务，未启用时完全静默。
  - 待办聚合默认扫描「核心目录」（日记 + 随手记 + 待办目录），自动排除模板目录与空 `- [ ]` 占位行，并支持按需切换全库扫描。

**五大核心目录一站式设置与统一模板体系**
- **「目录与模板」统一配置页**：
  - 设置面板将「日记」升级为「目录与模板」，集中管理**日记、随手记、待办、模板、附件**五大核心目录；自动扫描并展示库内现有顶层目录芯片（兼容 Obsidian `_templates` 等命名）供一键选配。
- **统一标准模板与目录模板联动**：
  - 内置标准模板（日记、待办清单、随手记卡片）并支持一键生成（不覆盖已有文件）；模板变量新增支持 `{{cursor}}` 光标定位、`{{datetime}}` 与 `{{date-1d}}` / `{{date+1d:FORMAT}}` 日期偏移；在待办/随手记/自定义映射目录下新建笔记时自动套用对应模板。

**剪贴板粘贴与拖拽导入图片/附件**
- **Windows 原生剪贴板 `Ctrl+V` 粘贴与编辑器智能分流**：
  - 支持读取剪贴板中的 `PNG` / `GIF` / `JFIF` / `SVG`、将 `CF_DIB` 截图位图转为 PNG（并修复 32bpp GDI 零 Alpha 透明问题）以及复制的本地文件（`CF_HDROP`）；在编辑器按 `Ctrl+V` 时，若剪贴板包含图片则直接导入并插入链接，纯文本时正常粘贴文字。
- **Windows 原生 `IDropTarget` 外部拖拽与库内文件树拖拽**：
  - 替换 GPUI 在 Windows 平台对外部拖拽路径的处理实现，支持从资源管理器、浏览器或聊天软件将本地文件或图片数据直接拖入正文按鼠标落点插入链接；同时支持从左侧文件树拖拽笔记进入编辑器插入 `[[WikiLink]]` 或嵌入链接。

**S3 删除权限探测与桌面端交互细节修复**
- **解耦 S3 删除探测与桶级版本列举**：修复 S3 兼容存储开启版本控制但受限策略未授予 `s3:ListBucketVersions` 时连接测试误报「不可删除」的问题，普通 `DeleteObject` 探测通过即可正常识别为可删除并给出清晰指引。
- **多项桌面端交互与主题问题修复**：
  - 修复标签输入框未聚焦时误拦截全局 `Backspace` 导致编辑器与单行输入框退格键失灵的问题。
  - 修复嵌套子目录（如 `笔记/日记`）下日记移入回收站时报名称不可用的问题。
  - 修复浅色主题下单行输入框暗色背景、欢迎页显示右侧检查器栏、设置弹窗右侧圆角被遮挡，并将外观页字体选择器改造为带遮罩的浮动下拉列表。

---

### English

**Local-First Captures, Todos & Daily Workflow (Optional Memos)**
- **Out-of-the-box local captures and todo aggregation without Memos**:
  - Added a local capture & todo engine (`[inbox]` in `<vault>/.jiyue/config.toml`) defaulting to a chronological stream file (`Inbox/随手记.md` grouped by `## YYYY-MM-DD`, newest first), with options to append into today's daily note or create standalone card notes.
  - Upgraded the sidebar capture/todo panel to read and write local Markdown directly while keeping open editor buffers synchronized in place (quick capture, inline todo checkbox toggle, jump-to-line navigation, and entry deletion). Memos is now strictly optional and silent when disabled.
  - Default todo aggregation scopes to core workflow folders (daily + inbox + todo) to reduce noise, skips template folders and empty `- [ ]` placeholders, and supports toggling to all vault notes.

**One-Stop Core Folders & Unified Templates**
- **Unified Folders & Templates settings tab**:
  - Consolidated **Daily, Inbox, Todo, Templates, and Attachments** folder settings in one place, featuring clickable chips discovered from existing top-level vault folders (including Obsidian `_templates` detection).
- **Standard templates & folder-aware note creation**:
  - Added built-in standard templates (Daily, Todo Checklist, Inbox Card) with non-destructive one-click generation, extended template variables with `{{cursor}}`, `{{datetime}}`, and `{{date-1d}}` / `{{date+1d:FORMAT}}` offsets, and auto-applied matching folder templates when creating notes.

**Clipboard Paste (`Ctrl+V`) & Drag-and-Drop Media Import**
- **Native Windows clipboard media & `Ctrl+V` routing**:
  - Reads clipboard `PNG` / `GIF` / `JFIF` / `SVG`, converts `CF_DIB` screenshots to PNG (fixing 32bpp zero-alpha bitmaps), and imports `CF_HDROP` files; pressing `Ctrl+V` in the editor automatically imports clipboard images or falls back to text paste.
- **Native Windows `IDropTarget` & file-tree drag-and-drop**:
  - Replaced GPUI's broken Windows external drop path handling so local files and dragged image payloads from browsers/chat apps insert at the drop position; dragging notes from the sidebar tree into the editor inserts `[[WikiLink]]` or embed links.

**S3 Probe & Desktop Polish**
- **Decoupled S3 delete probe from bucket versioning**: S3 connection testing no longer flags deletion as unsupported when `DeleteObject` works under strict IAM policies without `s3:ListBucketVersions`.
- **Desktop UX fixes**: Restored `Backspace` across editor and inputs when the tag input is unfocused, fixed trashing daily notes inside nested subfolders, fixed light-theme single-line input backgrounds, hid the right inspector on the empty welcome state, restored right-side rounded corners on the settings modal, and turned the font selector into a proper floating dropdown with backdrop dismissal.

## [0.3.7] - 2026-11-16

### 中文

**移动端多笔记库架构与原生 Rust S3 / WebDAV 同步打通**
- **交叉编译并内嵌 `libjiyue_ffi.so`（三架构）**：
  - 修复 Android 平台 `jiyue-sync` TLS 根证书配置（针对 `target_os = "android"` 注入 `webpki-roots`），新增 `scripts/build-android-ffi.py` 在发布流程中自动交叉编译 `arm64-v8a`、`armeabi-v7a`、`x86_64` 的 `libjiyue_ffi.so`。
  - 移动端全面接入真实 Rust FFI 引擎（通过独立后台 `Isolate` 调用 `jiyue_sync_run_path` / `jiyue_sync_test`），替代原有假同步占位逻辑，真正实现双向增量同步与三路合并。
- **多笔记库模型、Obsidian 兼容与首次引导重构**：
  - 废除默认创建隐藏 `Jiyue` 目录与写入示例笔记的逻辑，推出清爽的首次引导页：支持**扫码/粘贴代码导入 PC 笔记库**（PC 导出配置新增 `vault_name`）、**打开手机现有文件夹**（兼容手机端同步好的 Obsidian 目录）与**新建纯本地空白笔记库**。
  - 升级 `VaultService` 为多笔记库注册表，支持通过顶栏切换与管理多个笔记库，每库独立保存本地目录、S3/WebDAV 配置与前缀隔离、收藏列表，纯本地库明确区分状态并引导绑定同步。

**移动端阅读页与主页功能真实化**
- **清理阅读页全部占位提示框，落地真实功能**：
  - 右上角 `⋮` 改为真实的「笔记详情与操作」面板：实时统计总字符数、有效字符数、行数、预计阅读时长与库内路径，支持复制全文、调用系统分享导出 `.md` 文件、保留父目录结构的笔记重命名与二次确认删除。
  - 底栏与正文升级为真实标题大纲抽屉点击滚动定位、库级持久化收藏、正反双向链接面板与子目录/目录索引（`README.md` / `index.md` / `_indexes/`）智能跳转。
- **主页列表与筛选优化**：
  - 修复纯 Dart 回退层为递归子目录扫描并忽略 `.obsidian`、`.jiyue`、`.git`、`.trash` 等隐藏目录；快速标签栏从库内真实 `#标签` 与「已收藏」动态聚合，接入全文内容检索。

**F-Droid 纯净开源合规与双风味发布**
- **移除闭源二维码组件**：下线依赖 Google ML Kit 的 `mobile_scanner`，切换为纯开源 CameraX (`camera`) + `zxing2` + `image`，支持相机实时扫码、相册二维码图片识别及剪贴板粘贴配置代码。
- **拆分 `github` / `foss` 双构建风味**：在 Gradle 中关闭签名块 `dependenciesInfo`、锁定目标 ABI 架构；将 `REQUEST_INSTALL_PACKAGES` 权限与 APK 安装器隔离至 `github` 风味，`foss` 风味彻底移除自更新代码与入口；Release 自动同步产出 `Jiyue-0.3.7-android.apk` 与 `Jiyue-0.3.7-android-foss.apk`，并配套完善 Fastlane 元数据与 F-Droid 构建配方（`docs/fdroid/`）。

**工程与版本管理体系优化**
- **Workspace 单一事实来源版本管理**：全工作区 Rust crate 收敛至根 `Cargo.toml` 的 `[workspace.package]`，新增 `scripts/bump-version.py` 一键联动同步 Rust、Android 与 Flutter 版本号。

---

### English

**Mobile Multi-Vault Architecture & Native Rust S3 / WebDAV Sync**
- **Native `libjiyue_ffi.so` Bundling for Android (`arm64-v8a`, `armeabi-v7a`, `x86_64`)**:
  - Configured `webpki-roots` TLS verification for `jiyue-sync` on `target_os = "android"` and added `scripts/build-android-ffi.py` to compile and package `libjiyue_ffi.so` in release builds.
  - Replaced the mock sync stub with real Rust FFI execution in background Dart `Isolate`s (`jiyue_sync_run_path` and `jiyue_sync_test`) for genuine three-way merge and connection probing.
- **Multi-Vault Registry, Obsidian Folder Support & Clean Onboarding**:
  - Removed the hidden private `Jiyue` folder and hardcoded sample notes on fresh install; added an onboarding flow to scan/paste PC export configs (now carrying `vault_name`), open existing device folders (such as Obsidian vaults), or create clean empty local vaults.
  - Added multi-vault switching with isolated per-vault S3/WebDAV prefixes, bookmarks, and clear local vs. remote sync status badges.

**Reader & Vault Page Overhaul**
- **Replaced All Reader Placeholder SnackBars with Real Capabilities**:
  - The top-right more menu now opens a full details & actions sheet with character/word/line/reading-time statistics, copy Markdown, native `.md` file export/share, folder-preserving note rename, and confirmed deletion.
  - Implemented real Markdown heading outline navigation, persistent bookmarks, a bidirectional links sheet (outgoing wikilinks + extracted backlinks), real subfolder breadcrumbs, and subdirectory/folder-index link resolution.
- **Home Feed & Indexing Fixes**:
  - Fixed recursive subdirectory scanning in the Dart fallback layer (ignoring `.obsidian`, `.jiyue`, `.git`, `.trash`), added dynamic `#tag` and bookmark filters from vault notes, and wired full-text search.

**F-Droid Compliance & Dual-Flavor Release**
- **Removed Proprietary QR Blobs**: Replaced `mobile_scanner` (Google ML Kit) with open-source `camera` (CameraX) + `zxing2` + `image`, adding gallery QR image decoding alongside live scanning and clipboard import.
- **Split `github` and `foss` Flavors**: Disabled `dependenciesInfo` signing blocks, restricted native ABIs, and isolated `REQUEST_INSTALL_PACKAGES` and the self-updater to the `github` flavor while shipping a clean `Jiyue-0.3.7-android-foss.apk`, Fastlane store metadata, and F-Droid build recipe (`docs/fdroid/`).

**Workspace Version Centralization**
- Centralized crate versions under root `Cargo.toml` `[workspace.package]` and added `scripts/bump-version.py` to keep Rust, `Cargo.lock`, and Flutter versions in sync.

## [0.3.6] - 2026-11-16

### 中文

**链接导航与库内路径解析重构**
- **实时预览折叠态蓝链免 Ctrl 单击直达与精确字形命中**：
  - 在实时预览（Live）模式下，处于折叠状态的双链 `[[...]]`、Markdown 链接 `[文本](...)` 及脚注引用悬停即显示手型光标，左键单击即可直接跳转；按住 `Alt + 单击` 可绕过跳转直接进入源码编辑，已展开链接与源码模式仍保持 `Ctrl + 单击` 跳转。
  - 链接点击与悬停改用字形包围盒（`hit_index_at`）精确判定，彻底消除中文蓝链末尾字符边缘滑向后续标点（如 `:`）导致的点击失灵，同时确保点击行尾空白处正常放置光标。
- **相对子目录、YAML 别名（`aliases`）、文件夹与索引页智能解析**：
  - 放开带 `/` 相对路径双链限制并接入全库 `resolve_link`（支持相对路径、`aliases` / `alias` 前置属性），对面向文件夹的入口链接（如知识库主页的一级主题目录）智能匹配 `<目录>/<同名>.md`、`README.md`、`index.md`、`_indexes/<名称>.md` 及去序号前缀的 `_indexes/01-xxx.md`；纯文件夹则在左侧栏自动展开并滚动定位，缺失子目录双链支持安全新建。
  - 新增库内相对路径 Markdown 链接 `[文本](路径.md)` 点击跳转支持（含 `%20` 编码还原、中文/Emoji 含空格路径与 `<...>` 包裹格式），并打通 `Live` / `Read` / `Source` 三种视图模式的 `#标题` 与 `#^块ID` 锚点跳转。

**大型知识库跟手度与渲染帧率深度优化**
- **消除渲染期同步读盘 `.jiyue/config.toml` 风暴**：
  - 为 `Vault::is_daily_note` 新增内存配置缓存 `daily_settings_cache`，仅在加载知识库、修改设置或配置文件热重载时刷新，消除文件树遍历每篇笔记产生的海量同步磁盘 I/O。
- **侧栏文件树与长标签列表虚拟化**：
  - 左侧栏文件树（无内联创建/重命名行时）与超 20 项的标签列表全面切换为 `gpui::uniform_list` 虚拟滚动，仅构建并绘制视口可见行；保留 `reveal_path` 定位自动居中滚动，显著降低大型 Obsidian 知识库下的悬停与滚动延迟。
- **右侧栏检查器缓存、编辑器零拷贝与非编辑帧直通快路径**：
  - 为右侧大纲与 YAML 属性面板（基于笔记路径与 `Arc::ptr_eq` $O(1)$ 校验）及正文元数据“创建于”日期标签增加内存缓存，消除侧栏悬停触发顶层重绘时的重复全文扫描与 `fs::metadata` 调用。
  - 将 `TextEditor` 鼠标悬停探测优化为二分 `style_at` $O(\log N)$ 查询 + `HoverMemo` 同字形 $O(1)$ 早退，并将裸链接检测改为无堆分配字节扫描；新增 `EditorState::text_arc()` 与 `state_id()` 快照，在 `TextElement::prepaint` 中为 500ms 光标闪烁/悬停/侧栏联动等非编辑帧建立全量布局直通快路径与视口二分裁剪。

---

### English

**Link Navigation & Vault Path Resolution Overhaul**
- **Direct Plain Click on Collapsed Links in Live Preview & Glyph-Exact Hit Testing**:
  - Collapsed wikilinks `[[...]]`, Markdown links `[text](...)`, and footnote references in Live preview now show a pointer cursor on hover and navigate on a plain left click (`Alt + click` enters source editing; revealed links and Source mode retain `Ctrl + click`).
  - Added glyph-bounds hit testing (`hit_index_at`) so clicking the trailing edge of CJK link text no longer slips onto adjacent punctuation (such as `:`) and clicking trailing line whitespace places the caret normally.
- **Subdirectory Paths, Frontmatter `aliases`, Folder & Index Resolution**:
  - Removed the `safe_note_title` restriction on `/` paths and wired wikilink navigation and hover previews through `resolve_link` with cached `aliases`/`alias` frontmatter metadata.
  - Links targeting vault directories fall back cleanly to `<dir>/<dir>.md`, `README.md`, `index.md`, `_indexes/<name>.md`, or numeric-prefixed index notes before revealing and scrolling to the folder in the sidebar; missing subdirectory targets are created cleanly via `create_link_note_at`.
  - Enabled clicking vault-relative Markdown links (`[text](path.md)`, percent-encoded URLs, `<...>` destinations, and spaces in CJK/Emoji folder names) and cross-mode `#Heading` / `#^block` anchor scrolling across `Live`, `Read`, and `Source` views.

**Large Vault Responsiveness & Frame-Time Optimization**
- **Eliminated Per-Note `.jiyue/config.toml` Synchronous Disk I/O**:
  - Cached daily note settings in memory on `Vault` (`daily_settings_cache`), refreshed only on vault load, settings update, or config reload.
- **Virtualized Sidebar File Tree & Long Tag Lists**:
  - Switched the sidebar file tree (when no inline rename/create input is active) and long tag lists (> 20 tags) to `gpui::uniform_list` virtual scrolling with cached flattened rows and center-aligned `reveal_path` scrolling.
- **Inspector/Metadata Caching & Zero-Copy Editor Fast Paths**:
  - Cached right-panel outline headings and YAML frontmatter blocks keyed by `(note.path, content_arc)` via `Arc::ptr_eq`, and cached file creation labels to remove repeated `fs::metadata` calls.
  - Optimized editor `on_mouse_move` with binary-searched `StyleCache::style_at` ($O(\log N)$), allocation-free `bare_url_at` scanning, and `HoverMemo` $O(1)$ glyph-level early return; added `EditorState::text_arc()`/`state_id()` and a full layout bypass fast path plus viewport `partition_point` culling in `TextElement::prepaint` for non-editing repaints (cursor blink, hover, sidebar hover).

## [0.3.5] - 2026-11-16

### 中文

**大型笔记库性能与内存专项治理**
- **流式搜索索引与按需写入器管理**：
  - 将 `jiyue-search` 中的 Tantivy `IndexWriter` 改为按需创建单线程写入器（15 MB 堆预算），并在提交与全库重建完成后立即释放，避免闲置常驻内存占用。
  - 索引构建改为分块流式读取与写入，移除建库前将整库全文一次性囤积在内存队列中的行为。
- **文本缓冲与双链缓存轻量化**：
  - 移除 `gpui_sum_tree` 依赖，将 `ZedBuffer` 重构为不可变共享 `Arc<str>` 与紧凑统计摘要（字节数、字符数、换行数），消除海量行级堆碎片分配。
  - 在 `Note` 解析时预提取并缓存双链目标，避免反链检索时对未命中笔记执行全文小写转换与重复正则扫描。
- **并行加载、修订号门控与渲染热路径去重**：
  - `Vault` 新增确定性多线程并行加载与 `revision` 修订号追踪，并新增零正文拷贝图谱构建链路（`GraphLinkSource`）。
  - 为 `LiveContext`、侧边栏文件树与标签列表、右侧栏反链面板引入按修订号缓存；大纲页签切换时跳过无意义的反链预计算，彻底消除每帧全库对比与冗余分配。

**Android 正式发布签名与应用内自更新闭环**
- **正式发布签名与跨版本覆盖安装体系**：
  - 在 [`build.gradle.kts`](mobile/android/app/build.gradle.kts) 与发布流水线中完整接入 Android 正式发布签名证书（注：从 `v0.3.4` 及更早测试签名版升级至 `v0.3.5` 时需最后一次卸载重装以切换签名证书，自 `v0.3.5` 起后续版本均可直接覆盖更新）。
- **应用内流式下载与原生系统安装器拉起**：
  - 新增 `FileProvider` 与 `MainActivity` 原生更新通道，支持读取真实已安装版本号、未知来源安装权限检查与引导，并在应用的 `updates/` 缓存目录中流式分块下载 APK，自动复用已校验缓存与清理未完成 `.part` 文件。
  - 重构 [`UpdateDialog`](mobile/lib/widgets/update_dialog.dart) 与设置页版本卡片：支持实时进度条、取消保护与内联错误/网页兜底展示（解决原先 `SnackBar` 被设置抽屉遮挡的问题）。
  - 为移动端版本检查增加 12 秒请求超时与 GitHub API `403`/`429` 限流时的网页端发布资产回退解析，并补齐 `<queries>` 协议声明。

**桌面端设置中心重构与 Windows 静默更新优化**
- **设置中心组件布局与交互精修**：
  - 重构桌面端设置中心卡片分组、字体与行高步进器（防止文字溢出），完善下拉选择器浮动层级、滚动与文本截断表现，并统一 AI、同步、附件、模板、知识库、快捷键与微记面板的表单控件排布及中英双语文案。
- **Windows 无黑框子进程与更新弹窗文案清理**：
  - 在 Windows 桌面端自动更新静默安装（[`update.rs`](crates/jiyue-app/src/update.rs)）及外部凭据命令调用（[`secret.rs`](crates/jiyue-core/src/config/secret.rs)）中注入 `CREATE_NO_WINDOW` 标志，消除更新或读取凭据时弹出黑色控制台窗口的问题。
  - 清理桌面端更新说明弹窗中的原始 Markdown 语法标记，提升阅读整洁度。

---

### English

**Large Vault Memory & Performance Optimization**
- **On-Demand Tantivy Writer & Streamed Indexing**:
  - Converted `jiyue-search`'s Tantivy `IndexWriter` to an on-demand single-threaded writer (15 MB budget) that is dropped immediately after `commit()` and rebuild completion.
  - Replaced full-vault in-memory document buffering with chunked streaming indexing during search index rebuilds.
- **Lightweight Text Buffer & Link Caching**:
  - Removed the `gpui_sum_tree` dependency and redesigned `ZedBuffer` around shared `Arc<str>` slices with compact `TextSummary` metrics, eliminating per-line heap fragmentation.
  - Pre-extracted and cached wikilink targets on `Note` to skip full-body lowercasing and repeated scans on non-matching notes during backlink lookups.
- **Parallel Loading, Revision Gating & Render Loop Caching**:
  - Added deterministic multi-threaded vault loading (`load_notes_parallel`), `Vault.revision` tracking, and zero-body-copy graph building (`GraphLinkSource`).
  - Gated `LiveContext` snapshot syncs, sidebar file-tree/tag caches, and right-panel backlink computations on `vault.revision`, and stopped computing backlinks unconditionally when viewing the outline tab.

**Android Release Signing & In-App Updater**
- **Release Signing Pipeline**:
  - Configured proper Android release keystore signing in [`build.gradle.kts`](mobile/android/app/build.gradle.kts) and CI/CD workflows (upgrading from `v0.3.4` or earlier debug-signed builds requires a one-time uninstall/reinstall to switch certificates; upgrades from `v0.3.5` onward support seamless in-place installation).
- **In-App Streaming APK Download & Native Installer**:
  - Added Android `FileProvider` configuration and a native `MethodChannel` bridge in [`MainActivity.kt`](mobile/android/app/src/main/kotlin/cool/jiyue/jiyue_mobile/MainActivity.kt) for reading installed package versions, checking/requesting unknown-source install permissions, and launching the system package installer.
  - Upgraded [`UpdateService`](mobile/lib/services/update_service.dart), [`UpdateDialog`](mobile/lib/widgets/update_dialog.dart), and [`SettingsSheet`](mobile/lib/widgets/settings_sheet.dart) with 12-second timeouts, GitHub API `403`/`429` web-fallback asset parsing, chunked APK download with progress tracking, cancellation cleanup (`.part` removal), cache reuse, and inline update error/status feedback inside the settings sheet.

**Desktop Settings Polish & Windows Silent Update**
- **Desktop Settings Refinement**:
  - Refined settings section grouping, font/line-height stepper layouts, and floating dropdown menus (`occlude`, scrolling, text truncation), and standardized control layouts and zh-CN/en-US localization across AI, Sync, Attachments, Templates, Vaults, Keymaps, and Memos settings.
- **Windowless Windows Subprocesses & Clean Release Notes**:
  - Added `CREATE_NO_WINDOW` flags to Windows silent MSI updates ([`update.rs`](crates/jiyue-app/src/update.rs)) and secret command execution ([`secret.rs`](crates/jiyue-core/src/config/secret.rs)) to eliminate flashing console windows, and stripped raw Markdown markers in the desktop update prompt.

## [0.3.4] - 2026-11-15

### 中文

**核心重构与视觉升级**
- **跨端单一事实来源设计系统（Jiyue Design System v3.0 & SSOT Tokens）**：
  - 建立跨桌面端（GPUI）与移动端（Flutter）的统一设计令牌工程体系，自动同步生成 [`theme_tokens.rs`](crates/jiyue-app/src/theme_tokens.rs) 与 [`jiyue_theme.dart`](mobile/lib/theme/jiyue_theme.dart)。
  - 全面规范雾白（Fog）、宣纸（Paper）、苔影（Moss）、玄墨（Ink）、深夜（Dusk）5 套内置主题的表面层级（Canvas / Chrome / Elevated / Floating / Scrim）、高对比文本色阶、`1px` 细腻边框、圆角、间距与字阶令牌。
- **桌面端 Linear / Zed 克制现代工具风重构**：
  - 彻底移除外层冗余留白与悬浮套娃卡片，重构为零间隙（0px gap）平铺分栏与 `1px border_subtle` 精准分割的现代工作区架构。
  - 统一 `40px` 顶栏（面包屑与动作区）与 `24px` 底部状态栏视觉节奏；将左侧栏多模式切换收敛整合为高辨识度的分段控制器。
  - 扩充 `controls.rs` 母版组件库（新增 `segmented`、`segmented_full`、`badge_tag`、`kbd_hint` 等标准件），全量清理 `ai_ui`、`memos_ui`、`settings`、`export_config`、`bookmarks`、`history_ui`、`search_ui` 等面板中的硬编码色值与手写裸 `div`。
- **移动端母版控件库落成与全页面重构**：
  - 新建 [`jiyue_controls.dart`](mobile/lib/widgets/jiyue_controls.dart)，统一封装 16 个高频标准控件（`JiyueButton`、`JiyueIconButton`、`JiyueBadge`、`JiyueChoiceChip`、`JiyueTagChip`、`JiyueSegmented`、`JiyueSwitch`、`JiyueSwitchRow`、`JiyueTextField`、`JiyueSectionHeader`、`JiyueSectionCard`、`JiyueDivider`、`JiyueBanner`、`JiyueEmptyState`、`JiyueModalSheet`、`JiyueDialog`）。
  - 全量重构知识库主页、阅读页、编辑页、扫码页以及设置抽屉、S3/Memos/AI 配置抽屉、AI 润色面板与版本自更新弹窗，消除散落的硬编码 `Color(...)`、未封装原生 Material 表单控件与非规范 Emoji 装饰。
- **双端 Tabler SVG 图标同步与自动化防回归审计**：
  - 在桌面端与移动端同步补齐并注册 `layout-sidebar`、`bolt`、`camera-rotate`、`download`、`qrcode`、`refresh`、`sparkles` 7 枚标准 SVG 图标，根除历史幽灵图标引用问题。
  - 新增 [`ui_ssot_test.dart`](mobile/test/ui_ssot_test.dart) 静态红线测试并对齐 [`unit_test.dart`](mobile/test/unit_test.dart) 全主题令牌断言，防止未来引入硬编码色值或失效图标资源。

---

### English

**Design System & Cross-Platform UI Overhaul**
- **Single Source of Truth Design System (Jiyue Design System v3.0 & SSOT Tokens)**:
  - Established a unified design token pipeline syncing both desktop (GPUI) and mobile (Flutter) themes via [`theme_tokens.rs`](crates/jiyue-app/src/theme_tokens.rs) and [`jiyue_theme.dart`](mobile/lib/theme/jiyue_theme.dart).
  - Standardized surface layering (Canvas / Chrome / Elevated / Floating / Scrim), typography scales, spacing, radii, and `1px` crisp borders across all 5 built-in themes: Fog, Paper, Moss, Ink, and Dusk.
- **Desktop Linear / Zed Modern Workspace Overhaul**:
  - Replaced nested floating cards and excess outer margins with a zero-gap tiled workspace separated by crisp `1px border_subtle` hairlines.
  - Unified the `40px` header/breadcrumb bar and `24px` bottom status bar rhythm, and consolidated sidebar view switching into a segmented control.
  - Expanded the shared `controls.rs` primitive library (`segmented`, `segmented_full`, `badge_tag`, `kbd_hint`, etc.) and eliminated ad-hoc styled divs and hardcoded colors across AI, Memos, Settings, Export, Bookmarks, History, and Search panels.
- **Mobile Shared Component Library & Full View Refactor**:
  - Introduced [`jiyue_controls.dart`](mobile/lib/widgets/jiyue_controls.dart) with 16 standardized UI primitives (`JiyueButton`, `JiyueIconButton`, `JiyueBadge`, `JiyueChoiceChip`, `JiyueTagChip`, `JiyueSegmented`, `JiyueSwitchRow`, `JiyueTextField`, `JiyueSectionCard`, `JiyueModalSheet`, `JiyueDialog`, etc.).
  - Refactored Vault, Reader, Editor, and QR Scanner pages along with Settings, S3/Memos/AI config sheets, AI Polish sheet, and Update dialog to eliminate hardcoded colors, unstyled Material form widgets, and emoji decorations.
- **Cross-Platform Tabler SVG Sync & Automated SSOT Guardrails**:
  - Synced and registered 7 missing standard SVG icons (`layout-sidebar`, `bolt`, `camera-rotate`, `download`, `qrcode`, `refresh`, `sparkles`) across both desktop and mobile asset bundles, fixing broken icon references.
  - Added [`ui_ssot_test.dart`](mobile/test/ui_ssot_test.dart) static audit tests and updated [`unit_test.dart`](mobile/test/unit_test.dart) to enforce SSOT color, radius, and asset integrity.

## [0.3.3] - 2026-11-15

### 中文

**优化与改进**
- **FigCraft 驱动的统一设计系统与全量组件库重构（Design System v2.0）**：
  - 基于 FigCraft 规范落成全项目统一的基础控件系统，覆盖默认（Default）、悬浮（Hover）、按压（Active）、聚焦（Focus）与禁用（Disabled）5 大标准交互状态。
  - **基础按钮分级收敛**：补齐 `ButtonSize::Large` (36px)，统一全项目按钮尺寸标准为 Large 36px、Medium 28px、Small 22px，Primary / Secondary 按钮默认注入 `.shadow_sm()` 抗混叠微羽化边缘，消除硬边缘切边感。
  - **公共选择与切换控件**：全面引入 `choice_chip`（胶囊选项）、`checkbox_toggle`（带说明复选框）、`toggle_view`（图表/表格/源文本视图分段切换）等高级公共组件。
  - **输入框与表单控件升级**：`LineInput` 基准高度统一提升至 32px，内边距规范化为 8px，极大提升点击感与视觉舒适度；新增 `error: bool` 状态 API，聚焦时自动附加高辨识度 `.shadow_sm()` 聚焦光晕环（Focus Ring），提供清晰明确的操作反馈。
- **外观主题卡片四角锯齿感彻底消除**：
  - 深度重构 `AppearanceView` 的主题预览卡片，根除因内部双色侧边栏直角切边暴露导致的四个圆角锯齿断裂缺陷；
  - 采用内外双层高精度圆角匹配与平滑抗混叠边框，无论明亮还是暗色主题，卡片边缘与高亮蓝框圆滑无瑕。
- **Memos、设置与导出面板样式彻底统一**：
  - 彻底拔除全项目历史散落的手写裸 `div`、内联自定义状态切换器，全量收敛替换为统一的 controls 与 choice_chip。
  - 标签过滤区（微记/全部微记/Tag 筛选）与视图切换器风格完全契合现代化设计规范。
- **CI / CD 构建效能诊断与优化**：
  - 针对 GitHub Actions 构建耗时展开深度诊断，查明 macOS x64 与 Windows arm64 历史耗时较长的核心瓶颈在于缺少跨构建缓存命中；
  - 优化 Actions 依赖版本（升级 `actions/setup-java@v5` 等），确保发布构建稳定高速运行。

---

### English

**Improvements**
- **FigCraft-driven Design System v2.0 & Component Unification**:
  - Unified project-wide controls with full interactive states: Default, Hover, Active, Focus, and Disabled.
  - **Button System Standardization**: Added `ButtonSize::Large` (36px), standardizing on Large 36px, Medium 28px, and Small 22px. Primary and Secondary buttons now feature `.shadow_sm()` anti-aliased micro-feathering to eliminate harsh aliasing.
  - **Shared Choice & Toggle Widgets**: Introduced `choice_chip`, `checkbox_toggle`, and `toggle_view` widgets across settings, memos, and export dialogues.
  - **Input & Form Enhancements**: Raised `LineInput` standard height to 32px with 8px padding; added `error: bool` state and `.shadow_sm()` glowing focus rings.
- **Theme Preview Card Anti-Aliasing**:
  - Fixed corner aliasing on theme preview cards by matching interior split panes to outer rounded borders with anti-aliased outlines.
- **Memos, Settings & Export Panels Cleanup**:
  - Replaced inline ad-hoc divs and raw buttons with standardized design system controls across Memos filters, AI settings, and export options.
- **CI/CD Optimization**:
  - Diagnosed GitHub Actions workflow bottlenecks, verified cross-run compiler cache hits for macOS x64 and Windows arm64, and upgraded workflow dependencies (`actions/setup-java@v5`).

## [0.3.2] - 2026-11-15

### 中文

**新增**
- **跨端配置一键导出与手机扫码同步**：
  - PC 端设置新增「📱 手机扫码同步」面板，原生渲染高精度配置二维码，并支持一键导出剪贴板加密/脱敏配置载荷（覆盖 S3 云同步、Memos 及 AI 服务）。
  - 移动端引入扫码镜头与剪贴板识别器，扫码或读取剪贴板即可一键预览并持久化双端配置，彻底告别移动端繁琐手动录入。
- **全端 AI 智能润色与速记工具箱**：
  - PC 端编辑器：文本选区上方自动浮现呼吸态快捷胶囊（`✨ AI 润色 / 助手`），支持全局快捷键 `Ctrl+J` 唤起。
  - PC 端 AI 侧边栏：新增「当前笔记快捷工具箱」，提供智能润色、提炼摘要、提取核心标签、智能命名建议与一键内容替换。
  - 移动端：实现统一的 `AiPolishSheet` 润色交互面板，预置智能润色、学术专业、生动通俗、提炼摘要四种专业风格，完美融入系统长按选区上下文菜单（`contextMenuBuilder`）与阅读态顶栏入口。
  - 适配 Anthropic Messages 协议与 DeepSeek 思考模型，实现思考链（thinking）与回答内容的高效解耦分离。
- **移动端应用内版本自更新 (In-App Updates)**：
  - 移动端实现自动对接 GitHub Releases 最新发布接口，智能挑选适配当前移动端架构的 APK 安装包（优先识别 arm64-v8a）。
  - 精美自更新弹窗：支持 Markdown 格式更新日志原生渲染、版本对照徽章、安装包体积显示与一键唤起系统下载。
  - 侧边栏设置新增「软件版本与自更新」模块，带动态加载状态与友好限流容错。

---

### English

**Added**
- **Cross-device config export & mobile QR scanner sync**:
  - Added "📱 Mobile QR Sync" panel on desktop with native QR matrix rendering and clipboard JSON export for S3, Memos, and AI configurations.
  - Implemented mobile QR camera scanner and clipboard reader for instant configuration preview and persistence across devices.
- **Cross-platform AI smart polish & note assistant toolbox**:
  - Desktop editor: Floating selection pill (`✨ AI Polish / Assistant`) and `Ctrl+J` shortcut trigger for instantaneous context actions.
  - Desktop AI side panel: Dedicated "Current Note Toolbox" featuring smart polish, executive summary, tag extraction, title generation, and in-place replacement.
  - Mobile app: Complete `AiPolishSheet` modal supporting Smart, Academic, Casual, and Summary modes, seamlessly integrated into Android native text selection context menus and reader view.
  - Full support for Anthropic Messages API and DeepSeek reasoning models with thinking/answer block separation.
- **Mobile In-App update checker**:
  - Implemented automatic GitHub Releases update check with semantic version comparison and mobile APK asset matching (prioritizing arm64-v8a).
  - Rich update dialog featuring native Markdown changelog rendering, version badge diffs, download sizes, and one-tap external browser download triggers.
  - Added dedicated "Updates & About" card in mobile settings with animated loading indicators.

## [0.3.1] - 2026-11-15

### 中文

**优化与变更**
- **默认启动进入纯净欢迎页并剥离 demo-vault**：
  - 彻底移除以往打开空笔记库时自动在磁盘注入的 5 篇示例笔记及写死的默认打开标签页，避免污染用户文件夹。
  - 从源码仓库中完全清理移除 `demo-vault` 目录。
  - 启动应用且上次未保留打开笔记时，主工作区直接呈现精美欢迎页（Welcome Page），并新增“切换笔记库”快捷操作。
- **Android 移动端应用体验升级**：
  - 应用名称正式更新为“霁月”，告别默认工程名。
  - 全面配置高清官方自适应与圆形桌面启动图标（支持 Android 8.0+ Adaptive Icons 及各类启动器规范）。
- **Release 构建流智能增量复用**：
  - 优化 GitHub Actions 发布流水线，在移动端代码无变更时自动复用已发布的 Android APK，大幅缩减发布打包耗时；同时支持手动强制重构选项。

---

### English

**Improvements & Changes**
- **Default to clean Welcome Page & remove demo-vault**:
  - Completely removed automatic sample note injection into empty vaults and hardcoded restore tabs, ensuring user directories remain untainted.
  - Fully removed the `demo-vault` directory from the repository.
  - When starting the app without open tabs, the central workspace directly displays the clean Welcome Page, complete with a new "Switch Vault" quick action.
- **Android mobile experience enhancement**:
  - Standardized application display label to "霁月 (Jiyue)".
  - Added official high-resolution standard and circular adaptive launcher icons across all mipmap densities (Android 8.0+ adaptive icon support).
- **Smart Release workflow asset caching**:
  - Optimized the GitHub Actions release workflow to automatically detect changes and reuse previous Android APK assets when mobile sources are untouched, dramatically reducing build times while retaining manual force-rebuild capabilities.

## [0.3.0] - 2026-11-14

### 中文

**新增**
- **Memos 待办与微记系统（桌面与移动灵感收件箱）**：
  - 全新独立核心库 `crates/jiyue-memos`，完整封装 Memos v1 REST API 服务。
  - 左侧栏原生 GPUI 待办看板：支持待办清单（过滤 Markdown 中的 `- [ ]`）与全部微记时间线视图，支持直接点击勾选框切换完成状态（带划线完成视觉反馈）。
  - 顶部快速记事栏：输入文字或任务回车直接推送到 Memos 服务，无需打开浏览器。
  - 今日日记联动（Daily Notes Digest）：面板工具栏提供一键归档按钮，将今日的所有闪念与待办格式化追加到今日日记末尾。
  - 一键插入笔记：卡片支持一键将微记正文直接插入到当前光标所在笔记。
  - 安全凭据隔离：设置面板提供专用 Memos 实例与 Access Token 配置，密钥独立保存在本机的 `credentials.toml` 中，保障隐私安全。
- **Android APK 自动化构建与发布**：
  - 将移动端 Android APK 打包无缝整合至主发布工作流（`.github/workflows/release.yml`），由 `v*` 标签或手动触发。
  - 构建产物直接作为独立的 `Jiyue-0.3.0-android.apk` 安装包并入 GitHub Releases，免解压缩，安卓手机或浏览器直接一键下载安装。
  - 环境采用与工程完全匹配的 Flutter 3.29.2 与 Java 17，并在 CI 环境中自动直连官方源保障构建稳定性。

---

### English

**Added**
- **Memos & Todo Dashboard (Capture & Inbox System)**:
  - New standalone crate `crates/jiyue-memos` wrapping the Memos v1 REST API.
  - Native GPUI sidebar panel: Filter pending todo tasks (`- [ ]`) or browse full timeline memos; interactive checkbox toggling with optimistic strike-through visual feedback.
  - Quick capture bar: Instantly post thoughts or tasks directly to Memos from the sidebar without opening a browser.
  - Daily Notes integration: One-click action to format and append today's memos and tasks into the active daily note.
  - Insert to note: One-click action to insert memo markdown content directly into the active editor at the cursor.
  - Secure credentials isolation: Dedicated Memos settings page; access tokens are safely stored in local `credentials.toml`, preventing accidental git leaks.
- **Android APK Build & Unified Release Workflow**:
  - Integrated Android APK packaging directly into the main release workflow (`.github/workflows/release.yml`), triggered alongside desktop releases on tags.
  - Releases uncompressed `Jiyue-0.3.0-android.apk` binary alongside desktop packages on GitHub Releases for fast, direct downloading on mobile devices.
  - Pinned Flutter 3.29.2 and Java 17 with CI official Maven/Google repository connectivity for reliable unattended builds.

## [0.2.0] - 2026-11-07

### 中文

**新增**
- **自动检查更新系统**：在“关于”页面支持检测 GitHub 最新版本，显示版本号、更新日志与各平台安装包（Windows MSI、macOS DMG、Linux AppImage），支持 SHA-256 校验；内置智能回退机制，在遇到 GitHub API 403 匿名访问限流时自动从 Releases 网页兜底解析，确保更新检测始终可用。
- **全新欢迎引导页**：在首次打开笔记库或未打开任何笔记时展示优雅的欢迎页，提供“新建笔记”、“快速切换”、“每日笔记”、“知识图谱”等核心快捷入口，并展示最近访问的笔记卡片与常用快捷键指引。
- **全量多语言国际化（i18n）**：基于 Fluent 引擎支持简体中文（zh-CN）与英语（en-US）实时热切换，完整覆盖编辑器、外观、每日笔记、同步、AI、快捷键、笔记库与关于等全部设置面板、操作按钮与输入框占位符；设置弹窗左侧导航栏底部新增常驻中英快速切换条，语言偏好持久化保存。
- **主题明暗模式设置**：外观面板支持将主题指定为“跟随主题”、“暗色 (Dark)”或“浅色 (Light)”模式，并在切换后即时刷新界面且落盘保存。

**优化与修复**
- **分屏（Split View）分割线与交互重构**：修复左右/上下分屏时中间没有清晰分割线的视觉缺陷；重构为自适应主题色的 1px 贯通分割线与 6px 舒适鼠标拖拽命中区，并新增鼠标悬浮与拖拽时的主题强调色高亮反馈；顶栏标签组同步加入对齐分隔线。
- **下拉菜单交互与宽度修复**：修复设置页中字体选择等下拉菜单宽度对齐问题，并支持点击下拉菜单外部区域直接关闭。
- **设置面板 UI 细节排版**：修复设置页单选按钮组、开关、文本输入框在不同语言与缩放下的对齐与挤压问题。

---

### English

**Added**
- **Automatic update checking**: Check for the latest releases from GitHub directly in the About page, showing version details, changelogs, and platform-specific installers (Windows MSI, macOS DMG, Linux AppImage) with SHA-256 checksums; includes a resilient fallback parser that gracefully recovers from GitHub API HTTP 403 anonymous rate limits.
- **Welcome onboarding page**: A clean and helpful welcome screen displayed on empty states or initial launch, featuring quick actions (New Note, Quick Switcher, Daily Notes, Knowledge Graph), recent note cards, and keyboard shortcut tips.
- **Comprehensive internationalization (i18n)**：Full bilingual support (Simplified Chinese & English) powered by Fluent with instant live-reloading across all settings dialogs (Editor, Appearance, Daily Notes, Sync, AI, Shortcuts, Vaults, About), control buttons, and input placeholders; persistent locale settings and a quick language toggle in the settings sidebar.
- **Theme mode preference**: Explicitly configure appearance to match the theme default, Force Dark, or Force Light, with instant UI refresh and persistent storage.

**Improved & Fixed**
- **Split view divider & interaction overhaul**: Fixed the missing visual divider between panes; engineered a 1px theme-adaptive visible line centered inside a 6px comfortable drag hit target with dynamic hover/drag accent highlighting; synchronized tab strips with aligned dividers.
- **Dropdown menus & layout fixes**: Fixed dropdown width alignment (e.g. font pickers) and added click-outside-to-dismiss behavior.
- **Settings UI refinements**: Fixed flex-shrink squishing and height alignment on radio buttons, toggles, and inputs across languages.

## [0.1.1] - 2026-11-06

感谢 ZoftTy 在 [#1](https://github.com/limitcool/jiyue/issues/1) 中提交的详细反馈，这个版本修复了其中的全部问题。
Thanks to ZoftTy for the detailed report in [#1](https://github.com/limitcool/jiyue/issues/1); this release fixes everything in it.

### 中文

**新增**
- 字体与字号设置：界面字体、正文字体、代码字体，正文字号、代码字号和行高，带实时预览，改动立即生效；找不到的字体会自动回退并提示。
- 鼠标前进、后退键，以及 `Alt+←`、`Alt+→`，在访问过的笔记之间导航。
- 文件树支持 `Shift`、`Ctrl` 多选，并可对选中的文件批量移动、删除到回收站、加入书签、复制路径，也可以整体拖动。
- 点击侧栏里的标签会搜索该标签，按住 `Ctrl` 点击可以叠加多个标签。
- 笔记库可以重命名：显示名称，以及磁盘上的文件夹名称。
- 属性的名称现在可以修改。
- 一篇笔记可以添加多个标签：回车连续添加，逗号或空格一次添加多个，空输入框按退格删除最后一个。
- 知识图谱支持鼠标滚轮缩放，双击空白处恢复适应窗口。
- 窗口大小和位置、侧栏显示状态会被记住。
- 笔记里的 `[文字](网址)` 链接和直接写出的 http、https、mailto 地址可以打开，用系统浏览器打开：阅读模式下直接点击；实时预览和源码模式下按住 `Ctrl`（macOS 为 `Cmd`）点击。

**修复**
- 主题每次退出后都会恢复成默认值，现在会被保存；侧栏显示、实时预览开关也一并修复。保存某一部分配置时不再丢掉其他设置。
- 历史版本之间切换时不再闪烁。
- 统一了圆角、图标间距和输入框获得焦点时的样式，弹窗和设置页的圆角不再被直角背景盖住。
- 标签页很多时，标签栏会自动滚动到当前标签，两端有箭头按钮。
- 点击知识图谱中的节点，现在在新标签页打开（`Ctrl` 点击或中键在后台标签页打开）。
- 知识图谱右下角的节点数和连接数现在按当前筛选后实际显示的内容计算，不再重复计数。
- 阅读模式下鼠标移到链接上会变成手形指针。
- 批量移动文件现在作为一次操作撤销，撤销会还原全部项目。

### English

**Added**
- Font settings: interface font, body font and code font, body size, code size and line height, with a live preview. Changes apply at once, and a font that is not installed falls back to the default with a note.
- Mouse back and forward buttons, and `Alt+Left` / `Alt+Right`, to move between visited notes.
- Multi-select in the file tree with `Shift` and `Ctrl`, and batch move, delete to the trash, bookmark and copy path on the selection. A selection can also be dragged as a whole.
- Clicking a tag in the sidebar searches for it; `Ctrl`+click adds the tag to the current search.
- A vault can be renamed: its display name, and its folder on disk.
- Property names can now be renamed.
- A note can have several tags: Enter adds one after another, commas or spaces add several at once, and Backspace in an empty field removes the last one.
- The knowledge graph zooms with the mouse wheel; double-click on empty space fits it to the window.
- The window size and position and the sidebar visibility are remembered.
- Links in notes can be opened: `[text](url)` links and bare http, https or mailto addresses open in the system browser. In reading mode a click opens them; in live preview and source mode, hold `Ctrl` (`Cmd` on macOS) and click.

**Fixed**
- The theme went back to the default every time the app quit. It is now saved, together with the sidebar and live preview switches. Saving one part of the configuration no longer drops other settings.
- No more flicker when switching between versions in the history dialog.
- Consistent corners, icon spacing and focus style for inputs; dialogs and the settings page no longer have square backgrounds showing through rounded corners.
- With many tabs open, the tab strip scrolls to the active tab, with arrow buttons at the ends.
- A node clicked in the knowledge graph now opens in a new tab (`Ctrl`+click or middle click opens it in a background tab).
- The node and link counts at the bottom right of the graph now match what is shown after filters, without double counting.
- In reading mode the pointer becomes a hand over links.
- A batch move is one undo step: undo puts back every moved item.

## [0.1.0] - 2026-11-06

### 中文

第一个版本。
- 本地优先的 Markdown 笔记：笔记就是你选的文件夹里的普通 `.md` 文件，兼容 Obsidian 笔记库。
- 实时预览：光标所在的内容显示源码，其余渲染；支持表格、提示块、代码块、图片和笔记嵌入、公式、Mermaid 图表、脚注；另有阅读模式和源码模式。
- 双链、反向链接、知识图谱、标签、属性、每日笔记、模板、书签、标签页和分屏、`/` 插入菜单。
- 全文搜索（支持中文）、本地历史版本、导出 HTML。
- 可选的 S3 同步（三方合并、冲突副本、版本历史）、自带密钥的 AI 助手、供外部工具使用的 MCP 服务。
- 原子保存和崩溃恢复，五套主题，可自定义快捷键。
- 安装包：Windows（x64、ARM64 的 MSI）、macOS（Apple 芯片、Intel 的 dmg）、Linux（x86_64、ARM64 的 deb 和 AppImage）。

### English

First release.
- Local-first Markdown notes: a note is a plain `.md` file in a folder you choose, and Obsidian vaults open as they are.
- Live preview: the content under the caret shows its source and the rest is rendered; tables, callouts, code blocks, images and note embeds, math, Mermaid diagrams and footnotes; plus reading and source modes.
- Wikilinks, backlinks, the knowledge graph, tags, properties, daily notes, templates, bookmarks, tabs and split view, and the `/` insert menu.
- Full-text search with Chinese support, local version history, and export to HTML.
- Optional S3 sync (three-way merge, conflict copies, version history), a bring-your-own-key AI assistant, and an MCP server for external tools.
- Atomic saves and crash recovery, five themes, and customisable shortcuts.
- Installers: Windows (MSI for x64 and ARM64), macOS (dmg for Apple silicon and Intel), Linux (deb and AppImage for x86_64 and ARM64).

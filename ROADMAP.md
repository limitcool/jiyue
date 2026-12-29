# Roadmap · 路线图

[English](#english) | [简体中文](#简体中文)

---

## English

Jiyue is currently in **beta** across Windows, macOS, Linux and Android. This page lists what is planned and what is not. It is a statement of intent, not a promise of dates; items are listed roughly in the order we expect to do them.

### Next

Milestone tracking: [GitHub Milestones](https://github.com/limitcool/jiyue/milestones)

- **`v0.6.0` — GPUI 0.3.0 upgrade & stability.** Upgrade the desktop client from `gpui 0.2.2` to standalone `zed-industries/gpui 0.3.0`, evaluate removing the `gpui-0.2.2-x11-fix` patch, and verify Windows/macOS/Linux (including macOS tab-bar dragging and Linux edge resizing/shadows). Also reload open notes automatically after sync (warning on unsaved edits).
- **`v0.7.0` — Privacy & encrypted content blocks.** Add per-block Markdown encryption (self-describing fenced blocks reusing the existing `Argon2id` + `XChaCha20-Poly1305` primitives), keeping plaintext strictly out of search indexes, AI context, history/recovery snapshots, and HTML exports.
- **`v0.8.0` — Optional ecosystem connectors.** Add a thin, opt-in `jiyue-miniflux` client (mirroring `jiyue-memos`) to browse Miniflux RSS feeds and clip articles directly into Markdown notes with frontmatter.
- **More real-server sync testing.** S3 sync has been tested end to end on RustFS and WebDAV header compatibility (`#5`) has been fixed; keep verifying across additional S3 providers and WebDAV servers.
- **Signed installers.** Code-signed Windows installers, and a signed and notarised macOS build. The build scripts already have an optional signing step; a certificate is the missing piece.
- **Smaller improvements.** A Shift+Enter line break in text inputs; a second launch that opens in the running window instead of a new one; opening `.txt` and `.markdown` files; sync uploads in parallel (500 notes take about 14 seconds on the first sync today); a lower typing cost when editing the frontmatter of a very large note.

### Later

- **PDF export** without going through a browser. Today a note is exported as HTML and printed to PDF from a browser.
- **Bundled fonts**, so the interface looks the same on every system.
- **Whole-interface scaling (all sizes).** Scale menus, sidebars and widgets together with the text. Today the font sizes in the settings change the note text and code only.
- **iOS support.** Consider iOS support atop `jiyue-ffi` (Android already covers local captures/todos, image attachment import, and system share capture).

### Done

Live preview with rendered tables, callouts, multi-language code blocks, images, note embeds, math, Mermaid and footnotes · Read and Source modes · floating selection format bubble toolbar and smart GFM table `Tab`/`Enter` editing · wikilinks, backlinks, one-click unlinked mention linking, hover link previews, local & global graph, tags and properties · inline `[[link]]` / `![[embed]]` / `[[Note#heading]]` / `#tag` completions · full-text search with Chinese support · daily notes, local captures/todos stream with optional self-hosted Memos sync, templates and bookmarks · tabs with drag reordering and split view · the `/` insert menu · local version history and export to HTML · attachments via clipboard paste & drag-and-drop plus Typora-style `${note}.assets` subfolder variables with rename/move sync · S3/WebDAV sync with three-way merge, conflict copies and optional `Argon2id` + `XChaCha20-Poly1305` E2EE · bring-your-own-key AI assistant · atomic saves and crash recovery · customisable shortcuts · five themes · bilingual UI (`zh-CN` / `en-US`) · Android client (`Flutter` + `jiyue-ffi`) with folder browsing, slide-out folder drawer and desktop-to-mobile QR pairing · switching and remembering vaults · Windows installer and CI for Windows, macOS, Linux and Android.

### Not planned

- A **plugin system**. Features are built into the app.
- A **canvas** or whiteboard.
- A **block-based document model**. Notes stay plain Markdown files.
- **Database or query views** (Dataview-style tables over notes). Jiyue is a notes app, not a database.
- **Real-time co-editing.** Sync merges changes between devices; it does not edit live with other people.

---

## 简体中文

霁月目前已覆盖 Windows、macOS、Linux 桌面端与 Android 移动端，处于**公开测试版**阶段。这一页写计划做什么、不做什么。它说明方向，不承诺日期；条目大致按我们预计的先后顺序排列。

### 接下来

里程碑跟踪：[GitHub Milestones](https://github.com/limitcool/jiyue/milestones)

- **`v0.6.0` — 升级 GPUI 0.3.0 与稳定性回归。** 将桌面端从 `gpui 0.2.2` 迁移至独立版 `zed-industries/gpui 0.3.0`，评估移除 `gpui-0.2.2-x11-fix` 补丁，并回归 Windows / macOS / Linux 三端体验（含 macOS 标签栏拖动与 Linux 边缘缩放/阴影）；同步改动磁盘后自动重载已打开笔记（有未保存修改时给出提示）。
- **`v0.7.0` — 隐私与内容块加密。** 基于现有 `Argon2id` + `XChaCha20-Poly1305` 原语支持 Markdown 自描述加密块，确保明文不进入搜索索引、AI 上下文、本地历史/恢复副本及 HTML 导出。
- **`v0.8.0` — 可选生态连接。** 参照 `jiyue-memos` 的薄客户端模式新增默认关闭的 `jiyue-miniflux`，支持浏览 Miniflux RSS 订阅流并一键剪藏为带 frontmatter 的 Markdown 笔记。
- **更多真实服务器同步验证。** S3 同步已在 RustFS 上做过端到端测试，WebDAV 非 UTF-8 响应头兼容问题（`#5`）已修复；继续在更多 S3 服务商与 WebDAV 服务器上验证。
- **签名的安装包。** 为 Windows 安装包做代码签名，为 macOS 构建做签名和公证。构建脚本里已经有可选的签名步骤，缺的是证书。
- **较小的改进。** 输入框里的 Shift+Enter 换行；第二次启动时在已运行的窗口里打开，而不是新开窗口；打开 `.txt` 和 `.markdown` 文件；同步上传改为并行（目前首次同步 500 篇笔记约需 14 秒）；降低在超大笔记里编辑 frontmatter 时的输入开销。

### 以后

- **不经过浏览器的 PDF 导出。** 现在是导出 HTML，再用浏览器打印成 PDF。
- **随应用附带字体，**让界面在各个系统上看起来一致。
- **整个界面的缩放（所有尺寸统一缩放）。** 菜单、侧栏和控件与文字一起缩放。现在设置里的字号只改变笔记正文和代码。
- **iOS 端支持。** Android 端已对齐桌面端本地随手记/待办、图片附件导入与系统分享入库，后续在 `jiyue-ffi` 之上评估 iOS 支持。

### 已完成

实时预览（表格、提示块、多语言高亮代码、图片、嵌入笔记、公式、Mermaid 和脚注都渲染）· 阅读和源码模式 · 选中文本浮动格式条与 GFM 表格智能 `Tab`/`Enter` 跳格续行 · 双链、反链、未链接提及一键转双链、双链悬停预览、局部与全局图谱、标签和属性 · 内联 `[[双链]]` / `![[嵌入]]` / `[[笔记#标题]]` / `#标签` 自动补全 · 支持中文的全文搜索 · 每日笔记、纯本地随手记/待办流及可选自托管 Memos 同步、模板和书签 · 可拖动排序的标签页和分屏 · `/` 插入菜单 · 本地历史版本和导出 HTML · 剪贴板粘贴与外部拖拽导入附件，支持 Typora 风格 `${note}.assets` 动态子文件夹及重命名/移动联动 · 带三方合并、冲突副本与可选 `Argon2id` + `XChaCha20-Poly1305` 端到端加密的 S3/WebDAV 同步 · 自带密钥的 AI 助手 · 原子保存和崩溃恢复 · 可自定义的快捷键 · 五套主题与中英双语切换 · Android 客户端（`Flutter` + `jiyue-ffi`）、文件夹层级浏览与目录侧边栏抽屉及桌面扫码配对 · 切换并记住笔记库 · Windows 安装包，以及 Windows、macOS、Linux 和 Android 的 CI。

### 不计划做

- **插件系统。** 功能直接做进应用里。
- **画布**或白板。
- **基于块的文档模型。** 笔记始终是普通的 Markdown 文件。
- **数据库或查询视图**（类似 Dataview 的笔记表格）。霁月是笔记应用，不是数据库。
- **实时多人协作编辑。** 同步是在设备之间合并改动，不是和别人实时一起编辑。

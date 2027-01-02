<div align="center">

<img src="docs/images/logo.png" width="112" alt="Jiyue logo">

# Jiyue 霁月

**A local-first Markdown notes app: native Desktop (Windows / macOS / Linux) built with Rust and GPUI, and mobile clients (Android / iOS) built with Flutter sharing the Rust core.**
Your notes stay plain `.md` files in a folder you choose.

[English](README.en.md) | [简体中文](README.md)

[![CI](https://github.com/limitcool/jiyue/actions/workflows/ci.yml/badge.svg)](https://github.com/limitcool/jiyue/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/limitcool/jiyue)](https://github.com/limitcool/jiyue/releases/latest)
[![Licence: MIT OR Apache-2.0](https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue.svg)](#licence)
[![Platforms: Windows | macOS | Linux | Android | iOS](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android%20%7C%20iOS-lightgrey.svg)](https://github.com/limitcool/jiyue/releases/latest)
![Rust 1.101.0](https://img.shields.io/badge/Rust-1.101.0-orange.svg)

<img src="docs/images/hero-ink.png" alt="Jiyue showing a note in live preview, with a table, callouts, a sidebar and the right panel" width="860">

<img src="docs/images/demo.gif" alt="Jiyue demo: live preview, typing, the slash menu, search and the graph view" width="860">

</div>

## About the name

**霁月** (pinyin *jì yuè*, written **Jiyue**, pronounced roughly "jee-yweh") means "the moon after the rain clears". 霁 (*jì*) describes rain stopping and the sky clearing; 月 (*yuè*) is the moon.

The Song-dynasty poet Huang Tingjian praised the philosopher Zhou Dunyi as having a mind "like a bright breeze and a clear moon after rain" (光风霁月). The phrase became an idiom for an open, clear and upright character, and also for fine, clear weather after rain.

We chose it because we want a notes app that feels like that sky: calm, clear and not in the way. The app icon is a full moon coming out from behind the clouds.

## Why Jiyue

- **Local first.** A note is a `.md` file in a normal folder. There is no account, no database and no proprietary format. Remove Jiyue and your notes are still readable.
- **Works with Obsidian vaults.** Open an existing vault folder as it is. `[[wikilinks]]`, `![[embeds]]`, `^block` references and YAML properties are understood. Jiyue does not read or change `.obsidian`.
- **Native across desktop and mobile.** On desktop, the interface is built on GPUI (the GPU-accelerated UI framework from Zed) as a single standalone binary with no embedded browser. On mobile (Android / iOS), the Flutter client shares the same Rust core via `jiyue-ffi` and the `design/tokens.json` design tokens, and pairs with desktop settings over QR code.
- **Chinese first, bilingual UI.** Switch between Simplified Chinese and English on the fly. Pinyin input works in every text field, the full-text index handles Chinese without a dictionary, and the sample notes are written in Simplified Chinese.

## Features

### Writing

- **Live preview.** The note is shown rendered. The line under the caret shows its Markdown source, and markers elsewhere stay hidden. Switch between Live, Read (rendered only) and Source in the bottom bar.
- **Rendered blocks.** Tables, callouts (note, tip, warning, danger, and foldable ones), code blocks with a copy button, task lists, images, note embeds and footnotes are drawn in the preview.
- **Math and diagrams.** LaTeX formulas are rendered without a browser (inline and block). Mermaid flowcharts and sequence diagrams are drawn in the preview.
- **Slash menu.** Type `/` at the start of a line to insert headings, lists, tasks, quotes, dividers, code blocks, tables, callouts, links, footnotes, images, math, Mermaid diagrams, the date, a template or a property block. Chinese names and pinyin match.
- **Properties.** YAML frontmatter is shown as editable properties in the right panel.
- **Typewriter scrolling & daily writing goals.** Keep the active line centred as you type and track progress against a daily writing goal.
- **One-click rich-text copy for WeChat / Zhihu.** Copy the current note as formatted rich text compatible with WeChat Official Accounts and Zhihu editors.

### Knowledge

- **Wikilinks and backlinks.** `[[Note]]` links open with Ctrl+click. The right panel lists backlinks, unlinked mentions and an outline of headings.
- **Knowledge graph.** Notes and their links as a graph, with tag filters and an option to hide orphan notes (Ctrl+G); also available on mobile.
- **Graph zoom.** Scroll the mouse wheel over the graph to zoom about the pointer; the buttons in the bottom-left corner zoom in, zoom out or fit the view.
- **Tags.** Tags in the body or in properties are listed in the sidebar with their counts.
- **Daily notes and calendar.** Today's note with Ctrl+Shift+D, a calendar in the sidebar, and previous and next day commands.
- **Tasks and Memos.** The sidebar brings together vault-wide checklists and self-hosted Memos notes, with tag filters, quick posting and one-click insertion into the active note.
- **Templates.** Insert a template into a note, or create a new note from one.
- **Bookmarks.** Star a note, or a heading, to keep it in a sidebar section.
- **Lightweight property table view.** Browse and filter notes by YAML frontmatter fields in a compact table view.
- **Writing stats & review.** Includes a writing activity heatmap, vault health checks, "On This Day", and random note walks.
- **General URL web clipping.** Clip web pages into Markdown notes with frontmatter.

### Search and navigation

- **Full-text search** of the whole vault (Ctrl+Shift+F). Chinese is indexed by character pairs, so no word list is needed. Queries support phrases, `-exclusion`, `OR`, and the filters `tag:`, `path:`, `file:` and `title:`. Results show highlighted snippets.
- **Large vault performance.** Search indexing runs incrementally in background threads, while file trees and note lists use virtualized rendering and on-demand parsing so large vaults stay responsive with low memory usage.
- **Find and replace** inside the open note (Ctrl+F, Ctrl+H).
- **Quick switcher** (Ctrl+K) and **command palette** (Ctrl+P), which lists every command, including the ones without a shortcut.
- **Tabs and split view.** Several notes in tabs, and a note split beside another (Ctrl+\).
- **Tab strip auto-scroll.** With many tabs open, dragging a tab to the edge of the strip scrolls it, and switching tabs scrolls the active one into view.
- **Multi-select in the file tree.** Ctrl+click adds or removes a row, Shift+click selects a range, and the selection can then be moved or deleted together (deleting asks for confirmation).
- **Back and forward.** Alt+Left and Alt+Right, or the mouse back and forward buttons, move through the notes you have visited.

### Safety and history

- **Atomic saves.** A note is written to a temporary file and renamed over the old one, so a failed write keeps the old text.
- **Recovery.** Unsaved text is kept in a recovery copy while you edit, and offered back after a crash. A panic is logged to `.jiyue/crash.log`.
- **Local version history.** Each save keeps a version under `.jiyue/history`. You can compare any version with the current text and restore it; the current text is saved as a version first.
- **Trash.** Deleted notes go to `.trash`, and can be restored from there.
- **Export.** A note becomes a self-contained HTML page, and a whole vault becomes a static HTML site. For PDF, print the HTML from a browser.
- **Encrypted content blocks & app lock.** Supports self-describing `Argon2id` + `XChaCha20-Poly1305` encrypted Markdown blocks (plaintext stays strictly out of search indexes, AI context, history/recovery snapshots, and HTML exports). On desktop, an optional app lock screen supports Windows Hello / Touch ID, PIN, picture click, pattern, arrow keys, rhythm tap, LAN QR unlock, and passphrase.

### Optional features (off by default)

- **Sync and mobile QR pairing.** Sync to an S3-compatible bucket (with optional remote version history) or to a WebDAV folder, with three-way merge and conflict copies. In Settings, open "手机扫码同步" (QR Sync) to generate a pairing QR code so the Android client imports S3, AI and Memos settings in one scan. See [docs/sync.md](docs/sync.md).
- **AI assistant, bring your own key.** OpenAI-compatible and Anthropic providers, with streaming Markdown replies in the side panel and line-diff previews for selection actions (Ctrl+J). Keys are stored in plain text in a local `credentials.toml` (owner-only), or read from an environment variable or a command. Nothing is sent until you turn AI on and ask for something. See [docs/ai.md](docs/ai.md).
- **Miniflux RSS reader & clipper.** Disabled and hidden by default. When enabled, browse unread/starred feeds in the sidebar, mark scopes as read in one click, generate optional AI summaries, and clip articles to Markdown notes with frontmatter and locally saved images.
- **Native standalone updater window.** Background update checks surface a persistent sidebar badge and actionable toast, with resumable and cancellable downloads, pure-Rust ZIP extraction, backup/rollback on copy failure, and post-update cache cleanup.
- **Local MCP Server (`jiyue mcp`).** Launch an on-demand local stdio MCP server with `jiyue mcp` so MCP-compatible AI clients can connect to your vault.

### Look and feel

- **Five themes:** Paper, Ink, Moss, Graphite and Fog.
- **Instant bilingual UI.** Switch between System default, Simplified Chinese (`zh-CN`), and English (`en-US`) under Appearance settings with immediate effect.
- **Fonts and sizes.** Choose a font for the interface, the note text and code separately, and adjust the text size, code size and line height. Changes apply at once.
- **Customisable shortcuts.** Change any command's keys in Settings. See [docs/shortcuts.md](docs/shortcuts.md).

## Screenshots

<p align="center"><img src="docs/images/themes.png" width="860" alt="The Ink and Paper themes side by side"><br><sub>Ink (left) and Paper (right).</sub></p>

<table>
  <tr>
    <td align="center"><a href="docs/images/hero-paper.png"><img src="docs/images/hero-paper.png" width="420" alt="Paper theme"></a><br><sub>Paper theme, live preview of a note.</sub></td>
    <td align="center"><a href="docs/images/widgets.png"><img src="docs/images/widgets.png" width="420" alt="Callouts, formula and Mermaid flowchart in the preview"></a><br><sub>Callouts, a formula and a Mermaid flowchart in the preview.</sub></td>
  </tr>
  <tr>
    <td align="center"><a href="docs/images/graph.png"><img src="docs/images/graph.png" width="420" alt="Knowledge graph view"></a><br><sub>The knowledge graph, built from wikilinks and tags.</sub></td>
    <td align="center"><a href="docs/images/search.png"><img src="docs/images/search.png" width="420" alt="Full-text search with a Chinese query"></a><br><sub>Full-text search with a Chinese query and highlighted results.</sub></td>
  </tr>
  <tr>
    <td align="center"><a href="docs/images/slash-menu.png"><img src="docs/images/slash-menu.png" width="420" alt="Slash insert menu"></a><br><sub>The <code>/</code> insert menu.</sub></td>
    <td align="center"><a href="docs/images/split-view.png"><img src="docs/images/split-view.png" width="420" alt="Split view with two notes"></a><br><sub>Split view: two notes side by side.</sub></td>
  </tr>
  <tr>
    <td align="center"><a href="docs/images/palette.png"><img src="docs/images/palette.png" width="420" alt="Command palette"></a><br><sub>The command palette (Ctrl+P).</sub></td>
    <td align="center"><a href="docs/images/history.png"><img src="docs/images/history.png" width="420" alt="Version history diff"></a><br><sub>Local version history: compare any snapshot line by line and restore.</sub></td>
  </tr>
  <tr>
    <td align="center"><a href="docs/images/sync-settings.png"><img src="docs/images/sync-settings.png" width="420" alt="Sync settings page"></a><br><sub>S3 / WebDAV sync settings and automatic sync controls.</sub></td>
    <td align="center"><a href="docs/images/bookmarks.png"><img src="docs/images/bookmarks.png" width="420" alt="Bookmarks in the sidebar"></a><br><sub>Bookmarks section in the sidebar.</sub></td>
  </tr>
  <tr>
    <td align="center"><a href="docs/images/settings.png"><img src="docs/images/settings.png" width="420" alt="Appearance settings and QR pairing"></a><br><sub>Appearance settings: five themes, bilingual switcher and mobile QR pairing.</sub></td>
    <td align="center"><a href="docs/images/memos.png"><img src="docs/images/memos.png" width="420" alt="Tasks and Memos sidebar"></a><br><sub>Tasks &amp; Memos sidebar: tag filters, quick notes and insertion into notes.</sub></td>
  </tr>
</table>

<p align="center"><a href="docs/images/mobile.png"><img src="docs/images/mobile.png" width="860" alt="Jiyue Android client showing Ink vault home, Paper reader view, and settings sheet"></a><br><sub>Android client: Ink vault home (left), Paper reader view (centre) and appearance &amp; QR sync settings (right).</sub></p>

## Install

- **Windows 10 and 11 (x64 / ARM64).** Install via WinGet (`winget install limitcool.Jiyue`, manifest PR pending), or download the MSI installer from [Releases](https://github.com/limitcool/jiyue/releases/latest) (`Jiyue-<version>-x64.msi` or `Jiyue-<version>-arm64.msi`), which installs per user without administrator rights and lets you choose a custom install folder in the wizard. A portable zip (`Jiyue-<version>-x64-portable.zip` or `Jiyue-<version>-arm64-portable.zip`) is also available for extracting anywhere. You can also build from source (below). The installers are not code-signed by default, so SmartScreen may warn.
- **macOS (Apple silicon and Intel).** Download the `.dmg` from [Releases](https://github.com/limitcool/jiyue/releases/latest) (`Jiyue_<version>_aarch64.dmg` or `Jiyue_<version>_x64.dmg`), drag `Jiyue.app` to Applications, and **eject the disk image**. Because the app is not signed or notarised with an Apple Developer ID, if macOS reports `"Jiyue" is damaged and can't be opened`, run the following in Terminal and then launch it from Applications:
  ```bash
  xattr -dr com.apple.quarantine /Applications/Jiyue.app
  # If Apple silicon still rejects the signature, apply an ad-hoc signature:
  codesign --force --deep --sign - /Applications/Jiyue.app
  ```
- **Linux (x86_64 / ARM64).** Download the `.deb` or AppImage (`chmod +x` and run) from [Releases](https://github.com/limitcool/jiyue/releases/latest). Arch Linux (`x86_64`) users can subscribe to the self-hosted `[jiyue]` pacman repository (`https://limitcool.github.io/jiyue/arch/$arch`, setup in [packaging/aur](packaging/aur/README.md)) or run `makepkg -si` with the repository's `PKGBUILD` (AUR submission is waiting for new account registration to reopen). Flatpak and `archlinuxcn/repo` recipes live in [packaging/flatpak](packaging/flatpak/README.md) and [packaging/archlinuxcn](packaging/archlinuxcn/README.md). For how the builds are made and tested, see [docs/ci.md](docs/ci.md).
- **Android (ARM64 / ARMv7 / x86_64).** Download the signed universal APK (`Jiyue-<version>-android.apk`) from [Releases](https://github.com/limitcool/jiyue/releases/latest) for in-place upgrades and in-app update checking, or use the clean F-Droid/IzzyOnDroid flavor `Jiyue-<version>-android-foss.apk` (see [docs/fdroid/README.md](docs/fdroid/README.md)). You can also track releases with [Obtainium](https://github.com/ImranR98/Obtainium) ([FOSS flavor deep link](https://apps.obtainium.imranr.dev/redirect?r=obtainium://app/%7B%22id%22%3A%22cool.jiyue.jiyue_mobile%22%2C%22url%22%3A%22https%3A%2F%2Fgithub.com%2Flimitcool%2Fjiyue%22%2C%22author%22%3A%22limitcool%22%2C%22name%22%3A%22Jiyue%20Notes%20%28FOSS%29%22%2C%22additionalSettings%22%3A%22%7B%5C%22apkFilterRegEx%5C%22%3A%5C%22Jiyue-.%2A-android-foss%5C%5C%5C%5C.apk%24%5C%22%2C%5C%22autoApkFilterByArch%5C%22%3Afalse%7D%22%7D)). See [mobile/README.md](mobile/README.md) for details and building from source.

<p><a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://app/%7B%22id%22%3A%22cool.jiyue.jiyue_mobile%22%2C%22url%22%3A%22https%3A%2F%2Fgithub.com%2Flimitcool%2Fjiyue%22%2C%22author%22%3A%22limitcool%22%2C%22name%22%3A%22Jiyue%20Notes%22%2C%22additionalSettings%22%3A%22%7B%5C%22apkFilterRegEx%5C%22%3A%5C%22Jiyue-.%2A-android%5C%5C%5C%5C.apk%24%5C%22%2C%5C%22autoApkFilterByArch%5C%22%3Afalse%7D%22%7D"><img src="docs/images/badge_obtainium.png" height="44" alt="Get it on Obtainium"></a></p>

## Quick start

```powershell
jiyue.exe --vault "D:\Notes"
```

- `--vault <folder>` opens a vault. The folder is created if it does not exist.
- Without `--vault`, Jiyue opens the vault you used last, or shows a chooser on the first run.
- Create a note with Ctrl+N and open one with Ctrl+K. Today's note is Ctrl+Shift+D.
- Notes autosave after a short pause; Ctrl+S saves at once.

Options: `--theme <paper|ink|moss|graphite|fog>` (default `ink`), and `--open <screen>` to start with a screen open (for example `palette`, `settings`, `graph`).

## Build from source

Desktop builds target Windows, macOS and Linux using the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml) (1.101.0; `rustup` installs it on first use). The code uses edition 2024.

```powershell
cargo run --release -p jiyue -- --vault "D:\Notes"
```

On Windows, the binary is `target\release\jiyue.exe`. On Linux, the system packages used by CI are listed in [docs/ci.md](docs/ci.md#linux-system-packages). For building, testing and signing the Android client (Flutter + `jiyue-ffi`), see [mobile/README.md](mobile/README.md).

## Keyboard shortcuts

Defaults. Every command can be given other keys in Settings (Ctrl+,, page 快捷键). The full list is in [docs/shortcuts.md](docs/shortcuts.md).

| Action | Keys |
| --- | --- |
| Quick switcher | Ctrl+K (or Ctrl+O) |
| Command palette | Ctrl+P |
| New note / today's daily note | Ctrl+N / Ctrl+Shift+D |
| Save | Ctrl+S |
| Search the vault | Ctrl+Shift+F |
| Find / replace in the note | Ctrl+F / Ctrl+H |
| Knowledge graph | Ctrl+G |
| Toggle the sidebar | Ctrl+B |
| Split right | Ctrl+\ |
| Cycle theme | Ctrl+T |
| Settings | Ctrl+, |
| AI assistant panel / selection actions | Ctrl+Shift+A / Ctrl+J |

## Your data and privacy

- Notes are `.md` files in the vault folder. Jiyue keeps its own data in a hidden `.jiyue` folder inside the vault. You can delete it at any time; you lose the history, recovery copies, search index and sync state, but not your notes.
- `.jiyue` holds the search index (`index/`), local history (`history/`), recovery copies (`recovery/`), the crash log (`crash.log`), the settings files for AI, sync, attachments, daily notes and templates (no secrets), and sync state (`sync/`). Deleted notes are in `.trash/`.
- Passwords and API keys are stored in `credentials.toml` in your user configuration folder, in plain text, readable only by your user account. They are never written to the vault, never synced and never logged. See [docs/configuration.md](docs/configuration.md).
- The network is used only for sync and AI, and only when you turn them on. There is no telemetry and no crash reporting. AI sends only what you ask for, and you see a preview of a question before it is sent. Folders and tags you exclude are never sent.

## Configuration

Settings live in TOML files: `config.toml` and `state.toml` in your user configuration folder, and `.jiyue/config.toml` inside each vault. Shortcuts are the `[keys]` section of `config.toml`. API keys and sync secrets go to `credentials.toml` (plain text, owner-only). Errors are shown with their file, line and column, and the app keeps running on defaults. Full reference: [docs/configuration.md](docs/configuration.md).

## Sync

Sync is optional. S3 is the preferred backend, and WebDAV is also supported. Changes on both sides are merged line by line where possible; overlapping edits create a conflict copy next to the note, and both versions are kept. Remote version history needs bucket versioning on S3, which Jiyue checks but never changes.

WebDAV is implemented and includes the fix for non-UTF-8 response headers (`#5`), while testing across additional real-world WebDAV servers continues. Test sync with a copy of your vault first. Details: [docs/sync.md](docs/sync.md).

## AI assistant

The AI assistant is off by default. You bring the provider, the base URL, the model names and the key. The side panel chats about the current note, the selection or the whole vault; the selection menu (Ctrl+J) rewrites, shortens, expands, translates, fixes or summarises the selected text. Results are shown as a diff, and nothing is written into a note until you accept it. Details: [docs/ai.md](docs/ai.md).

## Project status

Jiyue is currently in **beta** across Windows, macOS, Linux and Android. The editor, live preview, incremental vault indexing, search, wikilinks, knowledge graph, local version history, HTML export, S3/WebDAV sync, Memos and desktop-to-mobile QR pairing are implemented, while sync, AI and mobile workflows continue to be refined. See the [roadmap](ROADMAP.md) for what is planned.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for building, testing and the layout of the repository. Report security problems privately, as described in [SECURITY.md](SECURITY.md).

## Licence

Jiyue is dual-licensed under the [MIT licence](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your option. Third-party components and their licences are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Acknowledgements

Jiyue is built on the work of many open-source projects, among them:

- GPUI, the user interface framework from the [Zed](https://github.com/zed-industries/zed) editor.
- [tantivy](https://github.com/quickwit-oss/tantivy), the full-text search engine.
- [opendal](https://github.com/apache/opendal), the S3 and WebDAV storage layer.
- [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark), the Markdown parser.
- mermaid-rs-renderer, which draws Mermaid diagrams, and latex-rust, which renders formulas.
- [similar](https://github.com/mitsuhiko/similar) for diffs, [toml](https://github.com/toml-rs/toml) and [toml_edit](https://github.com/toml-rs/toml) for configuration, and [notify](https://github.com/notify-rs/notify) for file watching.
- [Tabler Icons](https://tabler.io/icons) (MIT), the icon set used in the interface.

The full list of crates and licences is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

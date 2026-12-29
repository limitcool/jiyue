# Flatpak / Flathub 打包清单 (`io.github.limitcool.jiyue`)

Flathub App ID 选用 **`io.github.limitcool.jiyue`**：零域名依赖，直接使用 GitHub 账号即可在 Flathub 领取 Verified 徽章，也不会影响 Android 包名（`cool.jiyue.jiyue_mobile`）、F-Droid、Obtainium、WinGet 或 macOS/Windows 安装包。

## 文件说明

- [io.github.limitcool.jiyue.yml](io.github.limitcool.jiyue.yml)：Flathub 离线源码构建清单（`org.freedesktop.Platform` `26.08` + `rust-stable` + `llvm23` SDK 扩展）。
- [io.github.limitcool.jiyue.desktop](io.github.limitcool.jiyue.desktop)：与 App ID 对齐的桌面入口文件。
- [../linux/io.github.limitcool.jiyue.metainfo.xml](../linux/io.github.limitcool.jiyue.metainfo.xml)：AppStream 元数据（含中英双语简介、截图、分类与 release 记录）。
- [cargo-sources.json](cargo-sources.json)：由 `flatpak-cargo-generator.py` 从 `Cargo.lock` 生成的离线 crate 清单（含 `[patch.crates-io]` 里的 `gpui-0.2.2-x11-fix`）。
- `../../.github/workflows/flatpak.yml`：CI 重新生成 `cargo-sources.json`、执行 `flatpak-builder-lint` 校验、离线构建并产出 `.flatpak` 测试包。

`cargo-sources.json` 会随 `Cargo.lock` 变化而变：改了依赖就在 Linux/CI 里重跑

```bash
uv run https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/master/cargo/flatpak-cargo-generator.py Cargo.lock -o packaging/flatpak/cargo-sources.json
```

## SDK 扩展为何是 `llvm23`

`Cargo.lock` 里 `gpui` / `gpui_media` 把 `bindgen` / `clang-sys` 声明在 **macOS 专属**的 `[target.'cfg(target_os = "macos")'.build-dependencies]` 下，Linux 构建不会调用 `libclang`；但 `cargo --offline build --locked` 仍会把它们写进 vendor 目录，因此保留 `llvm23` 扩展并把 `LIBCLANG_PATH` 指向它，避免任何间接 `clang-sys` 探测失败。

## 沙箱权限理由（提交 Flathub PR 时使用）

- `--socket=wayland` / `--socket=fallback-x11`：原生 GPUI 窗口渲染（优先 Wayland，回退 X11）。
- `--share=ipc`：X11/MIT-SHM 共享内存渲染。
- `--device=dri`：Vulkan GPU 加速渲染（GPUI / `blade-graphics`）。
- `--share=network`：可选功能使用（S3/WebDAV 同步、自选密钥 AI 助手、自托管 Memos 同步）。
- `--filesystem=home`：本地优先 Markdown 笔记库（Vault）可能位于用户家目录任意文件夹，双链、相对路径附件与 Git/外部编辑器需直接读写真实目录。

## 验证与提交步骤

1. 在 GitHub Actions 手动运行 **Flatpak Check & Bundle**（`.github/workflows/flatpak.yml`），确认离线构建与 `flatpak-builder-lint` 通过。
2. 下载 `flatpak-bundle-x86_64` artifact 在 Linux 桌面实测：
   ```bash
   flatpak install --user -y jiyue.flatpak
   flatpak run io.github.limitcool.jiyue
   ```
3. Fork [`flathub/flathub`](https://github.com/flathub/flathub)（fork 时**取消勾选** "Copy the master branch only"，否则没有 `new-pr` 分支），切到 `new-pr`。
4. 把 `io.github.limitcool.jiyue.yml` 与 `cargo-sources.json` 放到仓库根目录；`.desktop` 与 `metainfo.xml` 已在本仓的构建 commit 内，无需放进 PR。
5. 目标分支必须是 **`new-pr`**，标题 `Add io.github.limitcool.jiyue`。
6. **PR 描述里必须写两件事**：`--filesystem=home` 的理由（见上），以及按 [Generative AI Policy](https://docs.flathub.org/docs/for-app-authors/requirements#generative-ai-policy) 如实披露应用代码/文档中已知的 AI 生成范围与比例。
7. 合并后按 [Flathub Verification](https://docs.flathub.org/docs/for-app-authors/verification) 用 GitHub 账号完成 Verified 认证。
8. 后续发版只需在 `flathub/io.github.limitcool.jiyue` 更新 `commit`（`Cargo.lock` 变动时一并更新 `cargo-sources.json`），**不必**再走提交流程。

## 已知注意事项

- manifest 的 `sources` 目前钉在包含 `.desktop` / `metainfo.xml` 的 commit `9796c79`（`v0.5.7` tag 早于这两个文件）。切下一个 tag 后改回 `tag` + `commit` 即可。
- `Cargo.toml` 通过 `[patch.crates-io]` 引用固定 `rev` 的 `gpui-0.2.2-x11-fix`，`flatpak-cargo-generator.py` 会把它写进 `cargo-sources.json`（含 `git` 源 + 拷入 `cargo/vendor/gpui` 的 shell 步骤）。待升级 GPUI 0.3.0 移除补丁后重新生成。
- 在 **Windows** 上生成 `cargo-sources.json` 时，脚本会把 `git` 源的拷贝命令写成反斜杠路径（`flatpak-cargo/git\...\.`），在 Linux 容器里会失败；CI 在 Linux 上生成即无此问题，本仓这份已改成斜杠。
- `rust-toolchain.toml` 钉死了 `1.99.1`；SDK 的 `rust-stable` 版本与之不同，`build-commands` 会先 `rm -f rust-toolchain.toml` 再离线构建。
- 检测到 `FLATPAK_ID` 环境变量时，桌面端会跳过启动 10 秒后的后台更新检查，交由 `flatpak update` 管理。

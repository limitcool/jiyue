# Flatpak / Flathub 本地验证与参考指南 (`io.github.limitcool.jiyue`)

> [!CAUTION]
> **Flathub 强制禁止 AI 生成/辅助的 manifest 与 PR 流程**（参见 `flathub/flathub` 的 `AGENTS.md` 与 [Generative AI Policy](https://docs.flathub.org/docs/for-app-authors/requirements#generative-ai-policy)）：
> - 提交到 `flathub/flathub` 的 manifest **不得包含 AI 生成或 AI 辅助的内容**（即使披露也不允许）。
> - **不得**使用 AI 代理打开/自动化提交 Flathub PR、生成 commit message、PR 描述或评审回复；违者可能被拒稿或永久封禁。
> - 本目录文件仅供本地 / CI 打包测试与参考。正式向 `flathub/flathub` 提交时，请**由本人手动编写 manifest 并手动提交 PR**，并在 PR 中如实披露应用代码或文档中已知的 AI 生成范围与比例。

Flathub App ID 选用 **`io.github.limitcool.jiyue`**：零域名依赖，直接使用 GitHub 账号即可在 Flathub 领取 Verified 徽章，也不会影响 Android 包名（`cool.jiyue.jiyue_mobile`）、F-Droid、Obtainium、WinGet 或 macOS/Windows 安装包。

## 文件说明

- [io.github.limitcool.jiyue.yml](io.github.limitcool.jiyue.yml)：Flathub 离线源码构建清单（`org.freedesktop.Platform` `25.08` + `rust-stable` + `llvm20` SDK 扩展，供 `bindgen` / `clang-sys` 使用）。
- [io.github.limitcool.jiyue.desktop](io.github.limitcool.jiyue.desktop)：与 App ID 对齐的桌面入口文件。
- [../linux/io.github.limitcool.jiyue.metainfo.xml](../linux/io.github.limitcool.jiyue.metainfo.xml)：AppStream 元数据（含中英双语简介、截图、分类与 release 记录）。
- `../../.github/workflows/flatpak.yml`：CI 自动生成离线 `cargo-sources.json`、执行 `flatpak-builder-lint` 校验、离线构建并产出 `.flatpak` 测试包。

> 仓库内不提交体积较大的 `cargo-sources.json`；在 Linux 或 CI 中运行 `flatpak-cargo-generator.py Cargo.lock -o cargo-sources.json` 即可生成。

## 沙箱权限理由（提交 Flathub PR 时使用）

- `--socket=wayland` / `--socket=fallback-x11`：原生 GPUI 窗口渲染（优先 Wayland，回退 X11）。
- `--share=ipc`：X11/MIT-SHM 共享内存渲染。
- `--device=dri`：Vulkan GPU 加速渲染（GPUI / `blade-graphics`）。
- `--share=network`：可选功能使用（S3/WebDAV 同步、自选密钥 AI 助手、自托管 Memos 同步）。
- `--filesystem=home`：本地优先 Markdown 笔记库（Vault）可能位于用户家目录的任意文件夹，且双链、相对路径附件、Git/外部编辑器需直接读写真实目录，无法长期限定于单文件 portal。

## 验证与提交步骤

1. 在 GitHub Actions 手动运行 **Flatpak Check & Bundle** 工作流（`.github/workflows/flatpak.yml`），确认 `cargo-sources.json` 生成、`flatpak-builder-lint` 和离线构建全部通过。
2. 下载生成的 `.flatpak` artifact 在 Linux 桌面实测：
   ```bash
   flatpak install --user -y jiyue.flatpak
   flatpak run io.github.limitcool.jiyue
   ```
3. Fork [`flathub/flathub`](https://github.com/flathub/flathub)（切到 `new-pr` 分支）。
4. 放入 `io.github.limitcool.jiyue.yml` 与 CI artifact 中生成的 `cargo-sources.json`（若 `metainfo.xml` 与 `.desktop` 尚未进 release tarball，也可一并放入或在下一个 tag 发版后直接引用 release tarball）。
5. 发起 Pull Request（标题：`Add io.github.limitcool.jiyue`），审核通过后按 [Flathub Verification](https://docs.flathub.org/docs/for-app-authors/verification) 用 GitHub 账号完成 Verified 认证。

## 已知注意事项

- `Cargo.toml` 当前通过 `[patch.crates-io]` 引用了固定 `rev` 的 `gpui-0.2.2-x11-fix`，`flatpak-cargo-generator.py` 会一并写入 `cargo-sources.json`。待 `v0.6.0` 升级 GPUI 0.3.0 移除补丁后重新生成 `cargo-sources.json` 即可。
- `rust-toolchain.toml` 固定了 `1.99.1`；若与 `org.freedesktop.Sdk.Extension.rust-stable` 版本不一致，manifest 的 `build-commands` 会先 `rm -f rust-toolchain.toml` 再执行离线 `cargo build`。
- 检测到 `FLATPAK_ID` 环境变量时，桌面端会自动跳过启动 10 秒后的后台更新检测，交由 Flathub / `flatpak update` 管理升级。

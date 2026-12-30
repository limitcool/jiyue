# `archlinuxcn/repo` 提交指南 (`jiyue-bin`)

> 说明：`archlinuxcn/repo` 是中文 Arch Linux 社区维护的**第三方二进制源**，**不是** Arch 官方仓库，也**不是** AUR 官方镜像。合并后仅配置了 `[archlinuxcn]` 的用户可以通过 `pacman -S jiyue-bin` 安装，AUR 中不会同步出现；未来 AUR 恢复注册后两者互不冲突。

## 目录内容

- [jiyue/](jiyue/PKGBUILD)（**当前提交给 `archlinuxcn/repo` PR #5095 的源码包**）：从上游源码离线构建（`cargo fetch --locked` + `cargo build --frozen --release -p jiyue`），含 `PKGBUILD`、`jiyue.desktop` 与 `lilac.yaml`，已在 `archlinux:base-devel` 容器实测编译通过并经 `namcap` 校验。
- [jiyue-bin/](jiyue-bin/PKGBUILD)（备用二进制配方）：面向 `x86_64` 解包 GitHub Release `jiyue_<ver>_amd64.deb`。

## 提交 PR 步骤

1. 若你希望在 `archlinuxcn/repo` 中使用其他 GitHub 用户名维护，先改好 `jiyue-bin/lilac.yaml` 中的 `maintainers`。
2. 在 Arch Linux 环境本地干净验证（可选但强烈推荐）：
   ```bash
   cd packaging/archlinuxcn/jiyue-bin
   extra-x86_64-build
   namcap PKGBUILD jiyue-bin-*.pkg.tar.zst
   ```
3. Fork [`archlinuxcn/repo`](https://github.com/archlinuxcn/repo)，将 `packaging/archlinuxcn/jiyue-bin/` 整个目录复制到仓库根目录的 `archlinuxcn/jiyue-bin/`（如该仓库当前目录结构为根目录则按其 `CONTRIBUTING.md` 放）。
4. 发起 Pull Request（标题：`New package: jiyue-bin`），在描述中注明上游为 `https://github.com/limitcool/jiyue` 且因 AUR 暂关新账号注册而直接追踪 GitHub Release。

## 版本同步

每次发布新版本后，可运行 `scripts/update-packaging.py <x.y.z>` 同步 `packaging/aur/jiyue-bin/PKGBUILD`，并同步更新 `packaging/archlinuxcn/jiyue-bin/PKGBUILD`（或合并进 `archlinuxcn/repo` 后由 Lilac 自动跟进）。

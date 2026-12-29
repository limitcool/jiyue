# AUR / 自建 Arch 安装指南 (`jiyue-bin`)

> [!NOTE]
> Arch Linux 官方 AUR 目前暂停新账号注册（无恢复时间表）。在重新开放前，提供两种立即可用的 Arch 安装方式：
>
> 1. **直接用本目录的 `PKGBUILD` 安装（零门槛）**：
>    ```bash
>    git clone https://github.com/limitcool/jiyue.git --depth 1
>    cd jiyue/packaging/aur/jiyue-bin
>    makepkg -si
>    ```
> 2. **自建 GitHub Pages pacman 源（已上线，发版自动更新）**（工作流见 `.github/workflows/pacman-repo.yml`，每次发布 Release 自动从 `SHA256SUMS` 生成 `PKGBUILD` 并发布到 `gh-pages` 分支，与 AUR / `archlinuxcn` 均无关）：
>    ```ini
>    # /etc/pacman.conf
>    [jiyue]
>    SigLevel = Optional TrustAll
>    Server = https://limitcool.github.io/jiyue/arch/$arch
>    ```
>    然后执行 `sudo pacman -Syu jiyue-bin`。
>
> 面向中文 Arch 用户的第三方源 `archlinuxcn/repo` 提交配置见 [../archlinuxcn/README.md](../archlinuxcn/README.md)（独立社区源，非 AUR 镜像）。

[PKGBUILD](jiyue-bin/PKGBUILD) 与 [.SRCINFO](jiyue-bin/.SRCINFO) 基于 GitHub Releases 中的 `.deb` 二进制产物构建，支持 `x86_64` 与 `aarch64`。

## 前置准备（待 AUR 恢复新账号注册后）

1. 注册 [AUR 账号](https://aur.archlinux.org/register) 并在 Account Settings 中绑定你的 SSH 公钥。
2. 配置 `~/.ssh/config`（若使用非默认私钥）：
   ```sshconfig
   Host aur.archlinux.org
     IdentityFile ~/.ssh/id_ed25519
     User aur
   ```

## 推送 / 更新到 AUR

在任意装有 `git` 的环境（Windows / Linux / WSL 均可，因 `.SRCINFO` 已由本仓维护并随 `scripts/update-packaging.py` 自动同步）：

```bash
git clone ssh://aur@aur.archlinux.org/jiyue-bin.git
cp packaging/aur/jiyue-bin/PKGBUILD packaging/aur/jiyue-bin/.SRCINFO jiyue-bin/
cd jiyue-bin
git add PKGBUILD .SRCINFO
git commit -m "chore: release 0.4.0"
git push
```

若你在 Arch Linux 本机测试，也可在提交前验证：
```bash
makepkg --printsrcinfo > .SRCINFO
namcap PKGBUILD
```

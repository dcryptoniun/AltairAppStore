<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store 图标" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>使用 Rust 与 GPUI 构建的高速原生 Windows 应用商店与包管理器。</strong></p>
  <p>在一个 GPU 加速的桌面应用中发现、安装、更新、整理并备份桌面应用和全局开发工具 — 零 Electron、零 WebView2、零遥测。</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="下载最新版本" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair 官网" /></a>
  </p>
  <p>
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <a href="README.fr-FR.md">Français</a> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <strong>简体中文</strong>
  </p>
</div>

---

## 核心功能

- **精选发现与多源搜索** — 支持自动轮换的精选入门组合包（含暂停/播放与圆点指示器）、每日自动刷新的 4 款 **今日精选** 应用、SHA-256 校验远程目录（[`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)）、SQLite FTS5 即时搜索、可选 `source2.msix` 索引，以及 WinGet、Microsoft Store、Scoop、Chocolatey、GitHub Releases 和开发工具实时搜索。
- **详情页与独立安装选项** — 可选安装源、用户/系统作用域、架构（`x64`/`arm64`）、安装目录、便携模式及自定义参数，支持批量安装。
- **统一收藏列表** — 在 **发现**、**浏览**、**已安装库** 与 **应用详情** 中使用 `★` 收藏，独立于版本固定，支持一键安装缺失收藏及 `.toml` 导出。
- **统一库、忽略列表与清理** — 整合 Windows 注册表 ARP 与受管包源，内置 **忽略列表**、**重复应用检测** 与 **深度卸载残留扫描**。
- **安全更新中心与智能守护** — 默认 **仅通知**，提供 **审查更新计划** 预览，默认跳过自更新应用与 `Microsoft.Edge`，并尊重全屏/游戏、按流量计费网络、省电模式与免打扰时段。
- **活动队列与实时终端** — 支持并发（`1`–`5`）、暂停/继续、取消、管理员重试与智能自动滚动日志终端。
- **Windows 启动项管理** — 管理注册表 Run 项、启动文件夹、计划任务与 MSIX 启动项。
- **Windows 去臃肿与隐私优化** — 基于受校验 TOML 规则（`assets/debloat/*.toml`）的 5 个标签页，三级安全徽章、快照、`.reg` 回滚与单次 UAC `altair-elevator.exe` 执行。
- **系统还原点与恢复** — 在 Altair 内列出、创建与删除系统还原点，并可一键打开 `rstrui.exe`。
- **备份、配置同步与组合包** — 支持 `.toml`、UniGetUI `.ubundle`、WinGet JSON 与 `.ps1` 导入导出及可选 GitHub Secret Gist 同步。
- **原生定制、快捷键与 8 种语言** — 6 套内置主题 + `.toml` 导入、Mica/Acrylic/Solid、统一密度（`紧凑`/`舒适`/`宽松`）、命令面板（`Ctrl+K`）、`Alt+Left` 返回、**按住 `Ctrl`（或自定义键）在界面直接显示快捷键徽章**、每 15 天礼貌提醒一次的独立开发赞助横幅（可在设置中永久隐藏）及 8 种语言。
- **最小权限安全架构** — 默认以普通用户运行，仅系统级操作通过 `altair-elevator.exe` 请求 UAC；Scoop 用户级安装永不提权；SHA-256 校验采用 fail-closed 机制。

## 下载与安装

前往 [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) 获取最新版本：

| 分发形式 | 适用场景 | 说明 |
| :--- | :--- | :--- |
| **Setup 安装包** (`altair-vX.Y.Z-windows-x64-setup.exe`) | 大多数用户 | 开始菜单集成、可选开机自启与 `PATH` CLI 注册。 |
| **便携版 ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | 便携 / 隔离使用 | 内含 `altair.portable`，配置与缓存存放在 `./data` 与 `./cache`。 |

> [!NOTE]
> 发布二进制暂未进行 Authenticode 签名，Windows SmartScreen 可能会弹出提示。可通过 `SHA256SUMS.txt`、ClamAV/VirusTotal 报告或 `gh attestation verify <file> --repo dcryptoniun/AltairAppStore` 验证完整性。

## 支持的包源

- **桌面与商店：** **WinGet**、**Microsoft Store**、**Scoop**（免管理员）、**Chocolatey**（UAC）、**GitHub Releases**
- **全局开发工具：** **npm**、**pipx**、**uv tool**、**.NET Global Tools**、**Cargo**、**PowerShell Gallery**、**Bun**、**pip** *(默认关闭)*、**vcpkg** *(默认关闭)*
- **仅盘点：** **Windows Registry (ARP)**

## 命令行工具 (CLI)

```powershell
altair ui                                       # 启动或聚焦 GUI 窗口
altair sync                                     # 同步远程目录与 Scoop 仓库
altair check                                    # 检查可用更新
altair list [--updates] [--source <p>] [--json] # 列出已安装应用或待更新项
altair favorites [--export favorites.toml]      # 查看或导出收藏列表
altair update --all                             # 无头执行全部更新
altair export --format toml --out apps.toml     # 导出 (toml | winget-json | ps1)
altair debloat status [--json]                  # 查看精简评分与系统版本
altair debloat plan --preset safe-recommended   # 预览更改（不写入）
altair debloat apply --preset safe-recommended  # 创建快照、应用并校验
altair debloat undo --latest                    # 回滚最近一次快照
```

退出码：`0` 成功 · `1` 失败 · `2` 参数无效 · `3` 提供程序不可用 · `4` 部分失败。

## 从源码构建

需要 Windows 10/11、[rustup](https://rustup.rs/)、Visual Studio Build Tools（C++ 与 Windows SDK）及 WinGet：

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
```

## 项目结构

| Crate | 职责 |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | 领域模型、设置、主题、Fluent 国际化与组合包 |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5 目录数据库、`source2.msix` 解析与 SHA-256 同步 |
| [`altair-pm`](crates/altair-pm) | 包源提供程序、注册表盘点、提权助手、清理与守护 |
| [`altair-app`](crates/altair-app) | GPUI 桌面界面、CLI (`altair.com`)、托盘与 `altair-elevator.exe` |

## 贡献、安全与许可

- 请阅读 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [SECURITY.md](SECURITY.md)。
- 支持 Altair：[GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena)。
- 采用 [MIT](LICENSE-MIT) 与 [Apache-2.0](LICENSE-APACHE) 双重开源许可。

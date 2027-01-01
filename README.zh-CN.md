<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store 图标" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>基于 Rust 和 GPUI 构建的快速、原生 Windows 应用商店与包管理器。</strong></p>
  <p>在一个 GPU 加速的桌面应用中发现、安装、更新、整理和备份桌面应用与全局开发工具 — 零 Electron、零 WebView2、零遥测。</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="下载最新版本" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair 官网" /></a>
  </p>
  <p>
    <a href="https://github.com/sponsors/dcryptoniun"><img src="https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://buymeacoffee.com/mayankmeena"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="CI 状态" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="总下载量" /></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img src="https://img.shields.io/sourceforge/dt/altairappstore.svg" alt="Download AltairAppStore" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="GitHub 星标" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 与 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="使用 Rust 和 GPUI 构建" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="MIT 与 Apache 2.0 许可证" /></a>
    <a href="https://rustyard.store/apps/altair/"><img src="https://rustyard.store/badge.svg" alt="已收录于 Rustyard" /></a>
  </p>
  <p>
    <a href="https://www.producthunt.com/products/altair-app-store?embed=true&amp;utm_source=badge-featured&amp;utm_medium=badge&amp;utm_campaign=badge-altair-app-store" target="_blank" rel="noopener noreferrer"><img alt="Altair App Store - Native Windows App Store in Pure Rust | Product Hunt" width="250" height="54" src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1388975&amp;theme=light&amp;t=1798546574707"></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img alt="Download AltairAppStore" src="https://a.fsdn.com/con/app/sf-download-button" /></a>
  </p>
  <p>
    <a href="README.uk-UA.md">Українська</a> ·
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <a href="README.fr-FR.md">Français</a> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <strong>简体中文</strong> ·
    <a href="README.zh-TW.md">繁體中文</a> ·
    <a href="README.th-TH.md">ไทย</a>
  </p>
</div>

---

## 界面截图

<p align="center">
  <img src="screenshots/home.png" alt="展示精选 Windows 应用与入门包合集的 Altair 发现主页" width="880" />
</p>

| 浏览与搜索 | 入门包合集 |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="使用筛选器浏览应用并搜索多个包源" width="430" /> | <img src="screenshots/starter-packs.png" alt="精选入门包与自定义 TOML 合集包" width="430" /> |

| 已安装应用库 | 更新中心 |
| :---: | :---: |
| <img src="screenshots/library.png" alt="带有快捷操作与溢出菜单的已安装应用库" width="430" /> | <img src="screenshots/updates.png" alt="显示版本差异、安全徽章与源健康状态的更新中心" width="430" /> |

| 启动项管理 | 设置与个性化 |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Windows 启动项管理器" width="430" /> | <img src="screenshots/settings.png" alt="Altair 设置、包源、主题与备份控制" width="430" /> |

## 核心功能

- **精选发现与多源搜索** — 探索专题合集、分类、自动轮播的精选入门包（支持暂停/播放与圆点指示）、每日更新的 4 款 **今日精选**、经 SHA-256 校验的远程目录（[`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)）、极速 SQLite FTS5 搜索、可选的 WinGet `source2.msix` 索引，以及横跨 WinGet、Microsoft Store、Scoop、Chocolatey、GitHub Releases 和开发工具仓库的实时搜索。
- **丰富应用详情与单应用安装选项** — 查看简介、图标、截图、发行说明、版本与发布者信息。支持选择安装源、用户/系统作用域、架构（`x64`/`arm64`）、安装目录、便携模式、自定义参数，以及批量安装。
- **统一收藏夹列表** — 在 **发现**、**浏览**、**应用库** 和 **应用详情** 中独立于版本锁定为应用标星（`★`），在发现页查看可折叠的 **你的收藏** 栏目，使用 **收藏优先** 筛选，一键安装缺失收藏，并导出为可复用的 `.toml` 包。
- **统一应用库、多盘符检测与深度清理** — 整合 Windows 注册表 ARP 清单与托管包源，支持 **外部发行源**（**GitLab**、**Gitea / Forgejo / Codeberg**、仅浏览器跟踪的 **itch.io**，以及支持直接下载 Windows 版与保留数据 `.zip` 更新的 **Dolphin Emulator**）、**公平多盘符自动检测**（所有固定磁盘 + 可选 USB/可移动设备、多盘符 Scoop 根目录、`PortableApps`、散落便携 `.exe` 及带每根扫描状态与重叠检测的 `altair-portable.json` 回执）、**自定义扫描目录** 与 **固定应用目录**（原生文件夹选择器、每目录深度、盘符筛选标签、排除项、启发式目录仅安全隐藏的置信徽章）、**更新后位置校验** 与 **清单驱动的更新前备份**、每行一个主操作加溢出/右键菜单、专属 **收藏** 标签页、**忽略列表**（与版本锁定独立）、**重复项查找**（保护共享 `%AppData%`）以及 **彻底卸载** 残留检查。
- **安全更新中心、路径保留与智能守护** — 默认 **仅通知我**（可选 **静默自动更新**），在 WinGet（`--location`）、全新升级、UAC 提权升级和 GitHub 便携版原地更新中 **保留自定义安装位置**（含可配置数据保留规则、更新前安全快照、位置锁定与全局默认安装根目录），在 **审阅更新计划** 中预览批量升级（版本、来源、作用域、保留/锁定目标目录、UAC、运行中应用、安装器宿主变化），默认跳过自更新应用和系统托管的 `Microsoft.Edge`，并遵守游戏/全屏、按流量计费网络、省电模式与免打扰时段守护。
- **活动队列与实时终端** — 进行中的更新会从 **更新** 干净地移至 **活动队列**，分为 *进行中与排队*、*需要关注* 和 *已完成* 三组，提供 **全部取消**、单项 **取消**、并发数（`1`–`5`）、暂停/继续、重试/管理员重试/全新升级、队列安全的自更新重启，以及智能自动滚动的终端输出抽屉。
- **包源健康状态、Hooks 工作台与设置搜索** — 在线检查时自动刷新 Scoop 仓库，提供可折叠健康摘要与 **高级运行时路径** 面板、分包源重试、WinGet 源修复、WinGet 锁定同步、自定义工具路径覆盖、实时 **设置搜索** 以及 **PowerShell Hooks 工作台**（环境变量标签、操作作用域、快速失败中止、超时和演练测试预览）。
- **Windows 启动项管理器** — 查看、启停、固定并移除注册表 Run 键（含 `WOW6432Node`）、启动文件夹、登录/开机计划任务和 MSIX 启动任务，支持清理失效目标。
- **真实应用存储占用追踪** — 直接在 **应用库** 内将每个已安装应用的真实磁盘占用拆分为 **应用二进制**、**用户数据** 与 **缓存与临时**（通过父子目录相减杜绝重复统计），采用共享 `app_paths` 解析器（WinGet/Win32、跳过 `current` 联接的 Scoop、Chocolatey、GitHub 便携版及 AppX/MSIX）与非阻塞 Win32 `FindFirstFileExW` 后台线程池（`THREAD_MODE_BACKGROUND_BEGIN`、重解析点/云占位符防护及 `WindowsApps` 部分访问优雅提示）。结果缓存于 SQLite（`app_footprint_cache`，24h TTL + `~EstimatedSize` 回退实现秒开），提供 **摘要栏**（`应用 · 总计 · 可清理缓存` + **重新扫描大小** + **打开清理器**）、`大小 ↓` / `大小 ↑` / `缓存 ↓` 排序、`大缓存` 筛选（`> 250 MB` 或 `> 30%`）、琥珀色膨胀徽章，以及含三段堆叠条、置信度标签、已排除 *"可能相关"* 路径、**在资源管理器中打开**、单应用 **清理缓存**（自动刷新并生成回执）和 **深度卸载** 的 **存储明细** 抽屉。
- **存储与维护清理器** — 专属手动操作、预览优先的 **存储清理器** 侧栏页面，涵盖 **层级 1（包与商店）：** Altair 缓存/日志、WinGet 临时目录、Scoop/Chocolatey 缓存和孤立应用残留；**层级 2（安全 Windows 垃圾）：** 用户临时文件（`>24h`）、系统临时文件（`UAC`）、崩溃转储与 WER（`部分 UAC`）、缩略图与 GPU 着色器缓存、Windows 更新与传递优化（`UAC` 下暂停/重启 `wuauserv`）以及回收站；**层级 3（可选高级与开发缓存）：** 浏览器 HTTP/GPU 缓存（绝不触碰 Cookie/登录态，运行中自动跳过）、开发包缓存（`cargo`、`npm`、`pnpm`、`yarn`、`pip`、`NuGet`、`Gradle`）与应用媒体缓存（`Discord`、`Slack`、`VS Code`、`Spotify`、`Steam`）。每个分类提供清晰说明、信任/提权徽章（`推荐`、`安全清理`、`先审阅`、`可选`、`管理员 / UAC`、`部分 UAC`、`运行中`）、可展开单项勾选预览、锁定文件跳过、`altair-elevator.exe` 内共享受保护路径复核、明确排除（无注册表清理、`Prefetch`、内存加速、Cookie 或 `下载` 目录）和本地 JSON **历史与回执**。
- **Windows 精简与隐私优化器** — 5 标签页（*概览与预设*、*冗余应用*、*隐私与 AI*、*系统与界面*、*快照与回滚*）的专属 **Debloater** 页面，由通过模式校验的声明式 TOML 规则（`assets/debloat/*.toml`）驱动。支持实时搜索应用/优化项/注册表/服务/任务、三级安全徽章（`安全`/`适中`/`高级`）、带 Store/WinGet 一键重装（含快照恢复）的三类 AppX 分级、受保护组件不可变锁定、Win10/11 版本与 MDM 检测、更新后漂移检测、应用前差异预览、应用后校验与结果弹窗、故障关闭（fail-closed）JSON + 双击可还原的 UTF-16LE `.reg` 快照（覆盖注册表、服务、计划任务、可选功能及还原点序列号）、单次 UAC `altair-elevator.exe` 执行、`.toml` **配置导入/导出** 以及一键回滚。
- **还原点与恢复管理器** — 专属 **恢复** 侧栏页面与命令面板操作，可列出、创建和删除 Windows 系统还原点（通过 `altair-elevator.exe` 调用 `srclient.dll` + `Get-ComputerRestorePoint`），启动微软官方系统还原向导（`rstrui.exe`）与系统保护设置（`SystemPropertiesProtection.exe`），并直达卸载隔离备份或 `Program Files` 孤立目录审计。
- **备份、设置同步与合集包** — 导入/导出已安装应用（`.toml`、UniGetUI `.ubundle`/`.json`、WinGet JSON、PowerShell `.ps1`），定时本地备份并可选同步至 GitHub Secret Gist，支持 **备份、导出或导入应用设置**（`.toml`，导入前自动备份且排除凭据管理器令牌）。
- **原生个性化与多语言** — 14 套内置主题（含 **Glass**、**Milk**、**Chai**、**Coffee**、**Retro**、**CRT**、**Cyberpunk** 和 **Hacker**）以及自定义 `.toml` 预设导入/导出；预设会锁定推荐强调色与背景，编辑后自动分叉为本机 **Custom** 主题（支持 **保存至主题**、**导出 .toml** 和 **重置**）；Mica/Acrylic/Solid 背景、Windows 强调色同步、90%–115% 缩放、**应用库**/**更新**/**队列**/**启动项** 统一的 `紧凑` / `舒适` / `宽松` 密度、分组侧栏（**商店**、**管理**、**系统**、**应用**）、命令面板（`Ctrl+K`）快捷操作、可重绑快捷键（含 `Alt+Left` 返回）、按住 `Ctrl`（或自定义键）显示快捷键提示覆盖层、**关于** 页跨仓库 **社区贡献者**（涵盖应用、目录与官网的等级、印章与维护者徽章）、可选独立开发者支持提醒（每 15 天，可在设置中永久隐藏）、减少动态效果支持及 12 种语言（`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `it-IT`, `ja-JP`, `pt-BR`, `th-TH`, `uk-UA`, `zh-CN`, `zh-TW`）。
- **最小权限提权与本地优先安全** — 日常以普通用户无特权运行，仅系统级操作通过白名单辅助程序 `altair-elevator.exe` 经 UAC 执行。Scoop 用户级安装永不提权。目录与自更新的 SHA-256 校验采用 fail-closed（故障关闭）机制（校验失败即拒绝更新），令牌安全保存于 Windows 凭据管理器。

## 下载与安装

请从 [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) 下载最新版本：

| 分发格式 | 适用场景 | 说明 |
| :--- | :--- | :--- |
| **安装程序** (`altair-vX.Y.Z-windows-x64-setup.exe`) | 大多数用户 | 开始菜单集成、可选开机自启与 `PATH` 命令行注册、标准卸载。 |
| **便携 ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | 便携 / 隔离使用 | 内含 `altair.portable` 标记；配置、目录与缓存保存在 `./data` 和 `./cache`。 |

> [!NOTE]
> 发行二进制文件未进行 Authenticode 代码签名，因此新构建可能会触发 Windows SmartScreen 提示。请通过 `SHA256SUMS.txt`（`Get-FileHash <file> -Algorithm SHA256`）、发行页的 ClamAV/VirusTotal 扫描报告或 `gh attestation verify <file> --repo dcryptoniun/AltairAppStore` 验证完整性。

## 支持的包源

| 类别 | 来源 |
| :--- | :--- |
| **桌面与商店** | **WinGet**、**Microsoft Store** (`msstore`，排除框架)、**Scoop** (无提权)、**Chocolatey** (UAC)、**GitHub Releases** (安装包/便携版及未托管应用追踪) |
| **全局开发工具** | **npm**、**pipx**、**uv tool**、**.NET Global Tools**、**Cargo**、**PowerShell Gallery** (`CurrentUser`)、**Bun**、**pip** *(默认关闭)*、**vcpkg** *(默认关闭)* |
| **仅清单展示** | **Windows 注册表 (ARP)** 与托管包源并列展示现有桌面应用 |

开发工具包源仅管理 **全局** 工具链，不会修改任何项目本地虚拟环境或锁文件。

## 命令行工具 (CLI)

Windows CLI（`altair.com` / `altair.exe`）支持脚本化操作与定时后台检查（通过安装程序或 **设置 → 快捷键** 加入 `PATH`）：

```powershell
altair ui                                       # 启动或聚焦图形界面
altair --version                                # 输出 Altair 版本
altair doctor [--json]                          # 检查路径、提权、目录与包源健康状况
altair sync                                     # 同步远程目录与 Scoop 仓库
altair check [--source <p>] [--json]            # 检查已启用包源的待更新项
altair list [--updates] [--source <p>] [--json] # 统一本地清单或待更新列表
altair search <query> [--source <p>] [--limit <n>] [--json] # 离线搜索本地目录
altair clean scan [--age-hours <n>] [--json]    # 只读预览可回收的垃圾与缓存
altair clean receipts [--limit <n>] [--json]    # 查看已保存的本地存储清理回执
altair favorites [--json] [--export f.toml] [--force] # 查看或导出统一收藏夹
altair release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--json] # 检查外部发行宿主
altair update --all                             # 无界面执行所有可更新项目
altair update --id Git.Git                      # 更新指定 WinGet 包
altair update --id npm:@typescript/native-preview
altair export --format toml --out apps.toml     # 导出 (toml | winget-json | ps1)
altair debloat status [--json]                  # 清洁度评分、系统版本与冗余项数量
altair debloat presets                          # 列出精选精简预设
altair debloat plan --preset safe-recommended   # 演练差异预览 (或 --profile file.toml)
altair debloat apply --preset safe-recommended  # 创建快照、应用并验证 (--no-restore-point, --yes)
altair debloat import profile.toml [--apply]    # 校验/预览 (或应用) 已保存配置
altair debloat undo --latest                    # 回滚最新快照 (单次 UAC)
altair debloat export profile.toml              # 导出已应用优化配置
```

退出码：`0` 成功/已是最新 · `1` 失败 · `2` 参数/ID 无效 · `3` 包源不可用 · `4` 批量部分失败。  
窗口参数：`--minimized`、`--open-window`、`--background-check`、`--open-uri altair://updates`（支持 `updates`、`queue`、`home`、`app/<slug>`、`install?id=<id>&source=<provider>`）。

## 开发者徽章

如果您的应用已收录于 [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)，可在 README、文档或网站中嵌入 **Listed on Altair** 或 **Install with Altair** 徽章。访问 **[altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges)** 使用交互式生成器，一键复制 7 种配色（`sky`、`indigo`、`emerald`、`slate`、`violet`、`amber`、`rose`）的 Markdown、HTML、reStructuredText、AsciiDoc 或 BBCode 片段。

<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-sky.svg" alt="Listed on Altair (sky)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-indigo.svg" alt="Listed on Altair (indigo)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-emerald.svg" alt="Listed on Altair (emerald)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-slate.svg" alt="Listed on Altair (slate)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-violet.svg" alt="Listed on Altair (violet)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-amber.svg" alt="Listed on Altair (amber)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-rose.svg" alt="Listed on Altair (rose)" height="20" /></a>
</p>
<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-sky.svg" alt="Install with Altair (sky)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo.svg" alt="Install with Altair (indigo)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-emerald.svg" alt="Install with Altair (emerald)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-slate.svg" alt="Install with Altair (slate)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-violet.svg" alt="Install with Altair (violet)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-amber.svg" alt="Install with Altair (amber)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-rose.svg" alt="Install with Altair (rose)" height="20" /></a>
</p>

<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-sky-md.svg" alt="Install with Altair (medium, sky)" height="36" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo-md.svg" alt="Install with Altair (medium, indigo)" height="36" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-emerald-md.svg" alt="Install with Altair (medium, emerald)" height="36" /></a>
</p>
<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-sky-lg.svg" alt="Listed on Altair App Store (large, sky)" height="54" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo-lg.svg" alt="Install with Altair App Store (large, indigo)" height="54" /></a>
</p>

```markdown
<!-- Large button badge (54px) -->
[![Install with Altair](https://altair.gerstudio.com/badges/install-indigo-lg.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Medium button badge (36px) -->
[![Listed on Altair](https://altair.gerstudio.com/badges/listed-sky-md.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Listed on Altair (default sky blue, compact 20px) -->
[![Listed on Altair](https://altair.gerstudio.com/badge.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Install with Altair (pick any color: sky | indigo | emerald | slate | violet | amber | rose) -->
[![Install with Altair](https://altair.gerstudio.com/badges/install-indigo.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)
```

- 带有 `?launch=1` 的链接在 GitHub/GitLab/PyPI 上保持 HTTPS 安全，会尝试直接在 Altair 中打开您的应用（v0.6.3+ 支持 `altair://app/<slug>`），若未安装则平滑回退至应用网页。
- 静态 SVG 地址：`/badge.svg`（默认 sky 紧凑版，`102×20`）、`/badges/listed-<color>.svg`（`102×20`）、`/badges/install-<color>.svg`（`114×20`）、`/badges/listed-<color>-md.svg`（`152×36`）、`/badges/install-<color>-md.svg`（`164×36`）、`/badges/listed-<color>-lg.svg`（`220×54`）与 `/badges/install-<color>-lg.svg`（`236×54`）。
- 提交至 [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) 的外部应用 PR 在合并后也会自动收到可选的可折叠 README 徽章片段。
- 尚未收录？欢迎在 [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) 中 [提交 PR](https://github.com/dcryptoniun/altair-catalog/blob/main/CONTRIBUTING.md) 或 [推荐您的应用](https://github.com/dcryptoniun/altair-catalog/issues/new/choose)。

## 从源码构建

需要 Windows 10/11、[rustup](https://rustup.rs/)（通过 [`rust-toolchain.toml`](rust-toolchain.toml) 固定版本）、Visual Studio Build Tools（C++ 工作负载 + Windows SDK）以及 WinGet。

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
# 构建安装程序 (需要 Inno Setup): .\packaging\windows\build-installer.ps1
```

## 项目结构

| Crate | 职责 |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | 领域模型、设置（`.toml` 备份/导入/导出）、主题、Fluent 国际化、合集包 |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5 目录数据库、`source2.msix` 解析器、SHA-256 目录同步 |
| [`altair-pm`](crates/altair-pm) | 包源实现、注册表清单、提权助手、清理、守护、备份 |
| [`altair-app`](crates/altair-app) | GPUI 桌面界面、状态、CLI (`altair.com`)、系统托盘、`altair-elevator.exe` |

## 贡献、安全与许可

- 请阅读 [CONTRIBUTING.md](CONTRIBUTING.md) 了解开发环境与 PR 规范，阅读 [SECURITY.md](SECURITY.md) 了解安全架构及私密漏洞报告方式。
- 可在 [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) 提交精选应用，或在 [`assets/locales/`](assets/locales/) 贡献翻译、在 [`assets/themes/`](assets/themes/) 贡献主题。
- 支持 Altair：[GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena)。
- 基于 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 双重许可。

---

<p align="center">
  <a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
      <img alt="Altair App Store GitHub 星标历史" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
    </picture>
  </a>
</p>

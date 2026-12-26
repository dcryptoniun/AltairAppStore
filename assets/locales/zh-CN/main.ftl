# Altair App Store — 简体中文翻译 (zh-CN)

## Navigation & Shell
nav-section-store = 商店
nav-section-manage = 管理
nav-section-system = 系统
nav-section-app = 应用
nav-discover = 发现
nav-browse = 浏览全部
nav-packs = 装机必备包
nav-library = 已装应用
nav-updates = 应用更新
nav-queue = 任务队列
nav-startup = 开机自启
nav-logs = 活动日志
nav-settings = 设置
nav-support = 帮助与支持
nav-about = 关于

## TitleBar & Common Actions
tb-search-placeholder = 搜索应用名称、工具或 WinGet ID...
tb-commands = 快捷指令 ({ $shortcut })
tb-sponsor = 赞助支持
tb-star-github = 在 GitHub 点赞
tb-whats-new = 更新日志
tb-check-updates = 检查更新
action-get = 获取
action-install = 安装
action-update = 更新
action-installed = 已安装
action-uninstall = 卸载
action-details = 详情
action-launch = 打开
action-cancel = 取消
action-retry = 重试
action-retry-admin = 以管理员重试
action-pin = 锁定版本
action-unpin = 取消锁定
action-ignore = 忽略
action-unignore = 取消忽略
action-refresh = 刷新
action-save = 保存
action-clear = 清空
action-select-all = 全选
action-select-visible = 选择当前可见
action-install-selected = 安装已选 ({ $count })
action-update-selected = 更新已选 ({ $count })
action-ignore-selected = 忽略已选 ({ $count })
action-add-to-pack = 存入合集包

## Discover & Browse
discover-stats = 精选 { $curated } 款应用 • 本机已装 { $installed } 款
discover-updates-pill = { $count } 个更新可用
browse-title-all = 全部应用
browse-summary = 匹配 { $matched } 款应用（精选 { $curated } • 总索引 { $total }）
browse-rescan = 重新扫描
browse-sync-index = 同步 WinGet 索引

## Updates
updates-all-up-to-date = 所有应用都已是最新版本
updates-available-heading = 有 { $count } 个更新可用
updates-subtitle = 自动遵守已锁定版本、忽略列表、跳过版本以及支持自更新的应用规则。
updates-check-now = 立即检查
updates-checking = 正在检查...
updates-update-all = 全部更新 ({ $count })

## Settings
settings-title = 设置
settings-subtitle = 自定义界面外观、更新策略、默认安装参数、显示语言与快捷键。
settings-tab-general = 常规与托盘
settings-tab-appearance = 界面外观
settings-tab-updates = 更新与安全防护
settings-tab-packages = 包管理器与脚本
settings-tab-logs = 日志与队列
settings-tab-backup = 备份
settings-tab-ignore = 忽略列表
settings-tab-shortcuts = 快捷键
settings-language-section = 语言与本地化
settings-language-label = 界面显示语言
settings-language-auto = 跟随系统 ({ $resolved })
settings-language-hint = 采用 Fluent (.ftl) 本地化文件，缺失词条会自动回退为英文。将自定义 .ftl 放入 %LocalAppData% 即可实时生效。
settings-language-open-folder = 打开语言目录
settings-language-reload = 重新加载语言包


## 已装应用库
library-title = 已安装应用
library-summary = 当前显示 { $shown } 项（本机共检测到 { $total } 个应用）
library-rescan = 刷新应用列表
library-rescanning = 正在刷新...
library-export-bundle = 导出应用包
library-show-all = 显示全部 ({ $count })
library-collapse = 仅显示前 150 项
library-cleanup-title = 干净卸载助手 — 发现 { $app } 的 { $count } 个残留目录（共 { $mb } MB）

## 任务队列
queue-title = 任务队列与日志
queue-subtitle = 实时安装更新进度、底部常驻终端输出流以及自动清理设置。
queue-empty = 当前队列空闲。安装或更新任意应用即可在此查看实时进度与命令行输出。
queue-clear-completed = 清除已完成
queue-copy-diag = 复制诊断信息
queue-terminal-title = 实时终端输出流

## 开机自启
startup-title = Windows 开机启动项
startup-rescan = 重新扫描启动项

## 审计日志
logs-title = 活动日志与操作历史
logs-export = 导出日志
logs-clear = 清空历史
logs-empty = 当前筛选条件下没有匹配的活动记录。

## 合集包、支持与更新日志
packs-title = 装机必备与自定义合集包
packs-subtitle = 自由创建专属装机包、分享 .toml 配置文件，或一键导入并补全缺失应用。
support-title = 帮助、问题反馈与功能建议
support-subtitle = 遇到报错或有好点子？欢迎直接在 GitHub 提交反馈，每条建议都会认真查看与跟进。
changelog-title = Altair 在线更新与更新日志

## 关于页面
about-subtitle = 基于纯 Rust 与 GPUI 开发的开源 Windows 应用商店，作者：
about-free-forever = 所有核心功能永久免费 — 无付费墙，零遥测隐私采集。
about-tile-build = 构建与运行环境
about-tile-license = 许可与隐私
about-tile-catalog = 目录与安全校验
about-tile-help = 帮助与反馈
about-changelog-heading = 版本历史与更新日志
about-libs-heading = 第三方开源库与 SDK
about-libs-subtitle = 支撑 Altair App Store 运行的开源 Rust 库、原生 Windows API 与包管理工具。
about-expand = 展开
about-collapse = 收起

## 详细设置项
settings-stored-at = 保存路径：{ $path }
settings-stored-portable = 保存路径：{ $path }（便携模式）
settings-profile-debug = 配置档案：调试隔离模式
settings-profile-release = 配置档案：正式发行版
settings-help-translate = 协助翻译
settings-startup-section = 启动、托盘与通知
settings-autostart = 登录 Windows 时自动启动 Altair
settings-startup-mode = 启动方式
settings-start-window = 打开主窗口
settings-start-tray = 静默最小化到系统托盘
settings-close-tray = 关闭窗口时最小化到系统托盘
settings-tray-dots = 在托盘图标上显示状态小圆点
settings-enable-desktop-notifications = 启用桌面通知
settings-enable-inapp-notifications = 启用应用内通知
settings-toast-placement = 提示位置
settings-toast-duration = 提示停留时间
settings-banner-timer = 顶部横幅倒计时
settings-manual-only = 仅手动关闭
settings-startup-registered = Windows 开机启动：已开启
settings-startup-not-registered = Windows 开机启动：未注册
settings-priv-admin = 当前权限：管理员（UIPI 已启用）
settings-priv-user = 当前权限：标准用户
settings-relaunch-admin = 以管理员身份重启
settings-test-notification = 测试通知
settings-hide-tray = 隐藏到托盘
settings-quit-altair = 退出 Altair
settings-storefront-section = 目录与商店展示
settings-show-installed-discover = 在“发现”页面显示已安装的应用
settings-show-installed-browse = 在“浏览全部”列表显示已安装的应用
settings-skip-self-updaters = 更新检测时跳过自带更新器的应用（Discord、VS Code、Chrome 等）
settings-check-edge-updates = 通过 WinGet 检查 Microsoft Edge 更新（系统预装版不建议开启）
settings-appearance-section = 外观、配色与动画
settings-themes-label = 内置与自定义 .toml 主题
settings-import-theme = 导入 .toml 主题
settings-backdrop-label = 窗口背景材质
settings-backdrop-mica = 云母 Mica (Win11)
settings-backdrop-acrylic = 亚克力 Acrylic
settings-backdrop-solid = 纯色背景
settings-density-label = 卡片紧凑度
settings-density-compact = 紧凑
settings-density-comfortable = 舒适
settings-density-spacious = 宽松
settings-search-width-label = 顶部搜索框
settings-font-scale-label = 界面字体缩放
settings-accent-label = 自定义主题色
settings-accent-default = 跟随主题默认
settings-accent-apply = 应用色值
settings-reduced-motion = 减弱动态效果（禁用过渡动画）
settings-os-motion = 遵循 Windows“动画效果”辅助功能设置
settings-sync-win-accent = 与 Windows 个性化主题色同步
settings-fetch-icons = 自动抓取并缓存应用高清图标
settings-fetch-shots = 查看应用详情时自动缓存截图
settings-updates-section = 自动更新、定时检查与智能保护
settings-auto-update-detect = 检测到新版本后立即自动更新
settings-update-policy-label = 更新策略
settings-policy-manual = 仅手动
settings-policy-notify = 仅通知提醒
settings-policy-silent = 静默自动更新
settings-check-schedule-label = 检查周期
settings-bg-scheduler = 启用 Windows 任务计划程序后台自动检测（关闭主程序也能检查）
settings-self-update-label = Altair 自身更新
settings-btn-check-altair = 检查 Altair 更新
settings-guard-gaming = 运行游戏或全屏应用时暂停更新
settings-guard-metered = 在按流量计费的 Wi-Fi/热点下暂停更新
settings-guard-battery = 低电量省电模式（<30%）时暂停更新
settings-guard-quiet = 免打扰时段 ({ $start }–{ $end })
settings-quiet-window-label = 免打扰时间
settings-auto-elevate = 需要管理员权限的安装/更新自动合并请求 UAC
settings-recheck-now = 立即重新评估
settings-ignored-section = 已忽略更新与跳过版本
settings-providers-deps-section = 软件源、实时状态与系统依赖
settings-providers-deps-subtitle = 一站管理软件包源开关、实时扫描健康状态、打开工具所在文件夹，以及安装/更新 WinGet、PowerShell、Scoop、Chocolatey 和 Git。
settings-btn-rescan-inventory = 重新扫描已装应用
settings-btn-repair-winget = 修复 WinGet 源
settings-btn-repairing = 正在修复...
settings-btn-sync-pins = 同步 WinGet 锁定项
settings-btn-syncing = 正在同步...
settings-btn-check-deps = 检测系统依赖
settings-btn-checking = 正在检测...
settings-source-github = GitHub Releases 直连（更新日志与独立开源软件）
settings-install-defaults-section = 安装默认值与存储
settings-network-catalog-section = 网络与目录源
settings-hooks-workbench-section = PowerShell 钩子与运行环境
settings-scope-label = 默认安装范围
settings-scope-user = 当前用户（尽可能免 UAC）
settings-scope-machine = 本机所有用户（Machine）
settings-arch-label = 目标架构
settings-arch-auto = 自动检测
settings-prefer-scoop = 优先使用便携版（Scoop）
settings-no-desktop-lnk = 安装后自动清理桌面快捷方式
settings-no-startmenu-lnk = 安装后自动清理开始菜单快捷方式
settings-interactive-installs = 默认以交互向导模式运行安装程序
settings-skip-hash = 跳过自定义/直链资源的 SHA-256 校验
settings-clean-uninstall = 卸载软件后扫描并清理残留目录
settings-parallel-queue-label = 并发队列数
settings-btn-clear-cache = 清理缓存
settings-cache-limit-label = 缓存上限
settings-proxy-label = HTTP 代理地址
settings-btn-apply-proxy = 应用代理
settings-catalog-url-label = 远程目录源 URL
settings-btn-check-catalog = 检查目录更新
settings-prefer-pwsh7 = 提权任务与脚本优先使用 PowerShell 7 (pwsh.exe)
settings-auto-sync-catalog = 启动时自动同步远程扩展目录 (altair-catalog)
settings-enable-hooks = 启用安装/更新前后的 PowerShell 钩子脚本
settings-btn-save-hooks = 保存脚本配置
settings-queue-section = 队列终端与自动清理
settings-always-show-terminal = 在任务队列中默认展开底部终端输出面板
settings-queue-autoremove-desc = 在设定时间后自动清理已完成的任务记录，持久活动日志会完整保留。
settings-auto-remove-label = 自动清理时间
settings-removal-scope-label = 清理范围
settings-btn-clear-queue-now = 立即清理已完成项
settings-audit-section = 持久活动日志
settings-audit-summary = 当前已在 { $path } 记录 { $count } 条事件（涵盖设置修改、安装、更新、卸载与错误）。
settings-btn-open-logs-page = 打开活动日志
settings-btn-export-audit = 导出活动日志
settings-btn-clear-audit = 清空活动历史
settings-shortcuts-section = 快捷键设置
settings-shortcuts-hint = 点击“Rebind”并按下新组合键（如 Ctrl+B）。内置快捷键：Ctrl+1–Ctrl+9、Ctrl+0、Ctrl+L 切换页面，Esc 返回，F5 刷新。
settings-shortcut-sidebar = 折叠或展开侧边栏
settings-shortcut-refresh = 手动刷新已装应用与更新
settings-shortcut-palette = 打开快捷命令面板
settings-shortcut-search = 聚焦顶部搜索框
settings-btn-reset-shortcuts = 恢复默认快捷键
settings-cli-section = 命令行 CLI 与自动化指南
settings-btn-add-path = 添加到 Windows PATH
settings-btn-remove-path = 从 PATH 移除
settings-btn-copy = 复制

logs-subtitle = 已记录 { $count } 条活动事件 — 涵盖安装、更新与设置变更（与队列终端输出及崩溃诊断日志分开保存）。
support-activity-logs-title = 活动日志
support-activity-logs-desc = 持久保存的应用安装、更新、卸载、设置变更及报错记录（与队列实时终端日志及系统诊断文件分开存储）。
support-activity-logs-open = 打开活动日志
about-tile-help-sub = 反馈、活动日志与诊断
settings-btn-open-folder = 打开文件夹
settings-audit-retention-label = 日志自动清理周期
support-faq-title = 常见问题解答 (FAQ)
support-faq-subtitle = 关于 SmartScreen 提示、UAC 管理员权限、GitHub Releases 追踪、未托管应用更新与干净卸载的常见说明。
about-repos-heading = 相关代码仓库
about-repos-subtitle = 支撑 Altair App Store 的官方网站与社区应用目录仓库。
about-repo-website-title = Altair 官方网站
about-repo-website-desc = 基于 Astro 的官方下载门户、CLI 文档与更新日志站 (altair.gerstudio.com)。
about-repo-catalog-title = 社区应用目录
about-repo-catalog-desc = 精选 Windows 应用清单、装机组合包及每日 SHA-256 校验的 SQLite 目录源。
about-repo-open-btn = 打开仓库

browse-sort-popular = 排序：热门
browse-sort-az = 排序：A–Z
browse-sort-updated = 排序：最近更新
browse-cat-all = 全部
browse-flt-foss = 开源软件
browse-flt-portable = 便携版
browse-flt-noadmin = 无需管理员
browse-flt-verified = 已验证
browse-flt-notelemetry = 无遥测
browse-flt-selfupdate = 支持自动更新
browse-flt-raw = 全部来源 (WinGet)
browse-status-default = 状态：默认
browse-status-not-installed = 状态：未安装
browse-status-installed = 状态：已安装
browse-src-curated = 来源：精选推荐
browse-src-all = 来源：全部
browse-reset-filters = 重置筛选
browse-select-visible = 全选当前

## 软件包源、全局开发工具与 GitHub PAT
settings-sources-section = 已启用的软件源与 GitHub 认证
settings-sources-subtitle = 切换桌面软件源与全局开发工具链，并查看实时扫描状态。
settings-dev-tools-heading = 全局开发工具提供程序
settings-dev-tools-scope-note = 仅限全局用户范围 — Altair 绝不会读取或修改项目本地虚拟环境、node_modules 或 .config/dotnet-tools.json。默认无需管理员权限。
settings-github-pat-heading = GitHub API 身份验证（可选，推荐）
settings-github-pat-info = 未认证的 GitHub 检查每 IP 每小时共享 60 次请求。添加仅含公开仓库只读权限的个人访问令牌（可选但强烈推荐 — 加密保存于 Windows 凭据管理器）可将配额提升至 5,000 次/小时。


## Empty States & Contextual Feedback
empty-filtered-title = 没有符合当前筛选条件的内容。
empty-clear-filters-cta = 清除筛选
empty-clear-search-cta = 清空搜索
empty-provider-unavailable-title = 该软件源当前不可用。
empty-offline-title = 当前处于离线状态。
empty-offline-desc = 网络恢复后将自动重新连接并检查更新。
empty-scan-failed-title = 无法完成本次扫描。
empty-scan-failed-desc = 一个或多个已启用的软件源扫描失败。请展开上方的软件源健康状态或重试扫描。
empty-scan-failed-cta = 重试扫描

loading-initial-title = 正在准备就绪...
loading-initial-desc = 正在准备您的应用列表与软件包信息。
loading-sources-title = 正在检查软件源
loading-sources-desc = 正在检查已启用软件源中的可用更新。
loading-catalog-title = 正在刷新软件目录
loading-catalog-desc = 正在更新应用信息与搜索索引。
loading-startup-desc = 正在扫描 Windows 注册表、启动文件夹、计划任务与打包应用。

empty-queue-status = 队列空闲
empty-queue-idle-title = 任务队列一片宁静。
empty-queue-idle-desc = 当前没有进行中的任务。安装或更新应用时，进度与命令行输出会显示在此处。
empty-queue-idle-cta = 浏览应用
empty-queue-filtered-title = 当前视图下没有匹配的任务。
empty-queue-filtered-desc = 没有符合当前状态筛选条件的队列任务。
empty-queue-filtered-cta = 显示全部任务

empty-updates-clean-title = 已全部更新到最新版本。
empty-updates-clean-desc = 您安装的应用状态良好。有新版本发布时我们会第一时间通知您。
empty-updates-clean-cta = 检查更新
empty-updates-filtered-desc = 清除当前软件源或分类筛选以查看所有可用更新。
empty-updates-filtered-cta = 显示全部软件源
empty-updates-queued-title = 所有待处理更新均已移至活动队列
empty-updates-queued-desc = 正在下载和安装的实时进度请在活动队列中查看。
empty-updates-queued-cta = 打开活动队列
empty-updates-suppressed-title = 当前没有可执行更新
empty-updates-suppressed-desc = 有 { $count } 个已忽略的应用或已跳过的版本在此列表中隐藏。
empty-updates-suppressed-cta = 管理排除项 ({ $count })

empty-library-title = 您的软件库从这里开始。
empty-library-desc = Altair 完成系统扫描后，已安装的应用将显示在此处。
empty-library-cta = 扫描已安装应用
empty-library-filtered-desc = 请尝试清除软件库筛选条件或调整搜索关键词。
empty-duplicates-title = 未检测到重复安装。
empty-duplicates-filtered-desc = 没有符合当前搜索条件的重复安装分组。
empty-duplicates-desc = 并存运行库（VC++、.NET SDK、Python）与 Insiders/Canary 测试通道已自动排除。

empty-discover-title = 精彩软件触手可及。
empty-discover-desc = 探索实用应用、发现新工具，打造您的理想工作环境。
empty-discover-cta = 浏览应用目录

empty-browse-title = 未找到相关搜索结果。
empty-browse-desc = 请尝试更换应用名称、包 ID 或关键词，也可以清除部分筛选条件。
empty-browse-filtered-desc = 没有应用符合当前选中的分类或属性筛选条件。

empty-startup-title = 清爽的 Windows 启动体验。
empty-startup-desc = 未在此系统中检测到启动项。
empty-startup-filtered-desc = 没有符合当前视图的启动项。
empty-startup-cta = 重新扫描启动项

empty-ignore-overview-title = 暂无排除的应用。
empty-ignore-overview-desc = 您在更新中忽略的应用或跳过的具体版本将显示在此处。
empty-ignore-apps-title = 当前没有已忽略的应用。
empty-ignore-apps-filtered-title = 没有符合当前搜索的已忽略应用。
empty-ignore-apps-desc = 在“已安装”或“更新”列表中打开任意应用行的 (…) 菜单并选择“忽略更新”，即可隐藏该应用的后续更新提示。
empty-ignore-skipped-title = 暂无已跳过版本。
empty-ignore-skipped-filtered-title = 没有符合当前搜索的已跳过版本。
empty-ignore-skipped-desc = 在“更新”列表中打开待更新行的 (…) 菜单并选择“跳过此版本”，即可暂缓安装该版本。
empty-ignore-search-desc = 清空或修改顶部搜索框即可查看所有排除项。

empty-logs-title = 暂无活动记录。
empty-logs-desc = 安装、更新、卸载及设置更改记录将显示在此处。
empty-logs-filtered-desc = 没有符合当前分类或搜索条件的日志记录。

empty-backup-title = 您的首次备份尚未创建。
empty-backup-desc = 随时将已安装应用与偏好设置保存为本地 .toml 或 .ubundle 快照文件。
empty-backup-cta = 立即备份
# Deep Uninstaller & Quarantine
uninst-confirm-cancel = 取消
uninst-confirm-start = 开始卸载
uninst-confirm-dry-run = 运行模拟扫描
uninst-confirm-force = 扫描并强制移除
uninst-opt-restore-point = 创建 Windows 系统还原点
uninst-opt-silent-fallback = 静默卸载（失败时回退到交互模式）
uninst-opt-close-running = 自动关闭正在运行的应用进程
uninst-opt-scan-leftovers = 卸载后扫描残留文件
uninst-opt-dry-run = 仅模拟 / 演练（不删除任何文件）
uninst-quarantine-title = 卸载安全备份与隔离区
uninst-quarantine-restore = 恢复
uninst-quarantine-purge = 清理过期项
uninst-audit-program-files = 审计 Program Files
nav-recovery = 还原点
recovery-title = 系统还原点与恢复
recovery-subtitle = 创建、查看并安全管理 Windows 系统还原点及 Altair 卸载隔离区备份。
recovery-open-rstrui = 打开系统还原
recovery-create-title = 创建手动还原点
recovery-create-cta = 创建还原点

# Windows Debloater
nav-debloater = 精简优化
debloat-title = Windows 精简与隐私优化
debloat-subtitle = 通过实时差异预览与一键回滚，安全精简遥测、广告、AI 组件和预装推广应用。

# --- v0.7.0 Localization Expansion ---
common-cancel = 取消
common-clear = 清除
common-details = 详情
common-installed = 已安装
common-not-installed = 未安装
common-selected-count = 已选 { $count } 项
discover-browse-all = 浏览全部应用
discover-explore-pack = 查看组合包
discover-favorites-title = 我的收藏 ({ $count })
discover-favorites-view-all = 在浏览中查看全部 →
discover-featured-pack-badge = 精选入门组合包
discover-featured-today-badge = 每日更新
discover-featured-today-subtitle = 每天自动轮换的 4 款精选应用
discover-featured-today-title = 今日精选
discover-install-all = 全部安装 ({ $count })
discover-install-selected = 安装所选 ({ $count })
discover-save-as-pack = 保存为组合包
discover-scanning-banner = 正在扫描已安装的 Windows 应用并检查更新...
donation-banner-dismiss = 暂不提示
donation-banner-donate = 支持赞助
donation-banner-message = Altair 由独立开发者维护 — 免费且无广告。如果它为你节省了时间，欢迎小额赞助支持持续开发！
donation-banner-never = 不再提醒
palette-apps-header = 应用（精选 + 实时 WinGet）
palette-apps-searching = 应用（正在实时搜索 WinGet...）
palette-check-updates = 检查 / 执行更新
palette-density-comfortable = 密度：舒适
palette-density-compact = 密度：紧凑
palette-density-spacious = 密度：宽松
palette-favorites = ★ 收藏 ({ $count })
palette-footer-hint = Enter: 打开首项 • Alt+左: 返回 • Esc: 关闭
palette-go-library = 前往已安装库
palette-ignore-list = 忽略列表
palette-open-settings = 打开设置
palette-quick-actions = 快捷操作
sc-hud-back = 返回 / 关闭
sc-hud-close = 关闭 / 返回
sc-hud-hold-hint = 按住 { $key } 显示 • Esc 隐藏
sc-hud-logs = 活动日志
sc-hud-palette = 命令面板
sc-hud-refresh = 刷新
sc-hud-screens = 切换页面
sc-hud-search = 聚焦搜索
sc-hud-sidebar = 折叠侧边栏
sc-hud-title = 键盘快捷键
settings-btn-copy-diag = 复制诊断信息
settings-btn-open-logs-folder = 打开日志文件夹
settings-donation-disable-hint = 默认关闭，每 15 天礼貌提醒一次独立开发赞助。开启后将永久隐藏。
settings-donation-disable-label = 不再提醒赞助
settings-logs-privacy-badge = 仅限本地
settings-logs-privacy-desc = 所有活动日志、队列输出和本地诊断数据仅保留在你的电脑上，绝不会自动上传。自动清理（默认：15 天 / 14 天）可保持磁盘占用精简。
settings-logs-privacy-title = 100% 本地隐私与问题反馈
settings-nav-shortcuts-desc = 内置页面快捷键与侧边栏顺序一致。按住快捷键提示键即可直接在界面上显示按键徽章：
settings-nav-shortcuts-section = 页面导航快捷键
settings-shortcut-back = 返回上一页
settings-shortcut-overlay-custom = 自定义按键
settings-shortcut-overlay-desc = 按住此键（默认：Ctrl）即可在侧边栏、标题栏和底部提示栏中显示所有快捷键。
settings-shortcut-overlay-key = 按住按键：
settings-shortcut-overlay-press = 请按任意键... (Esc 取消)
settings-shortcut-overlay-section = 界面快捷键提示
settings-support-section = 支持与提醒
support-card-all-cta = 查看全部 GitHub Issues
support-card-all-desc = 提交前可在 GitHub 查看已有讨论、已知问题与计划修复。
support-card-all-title = 浏览开放 Issue
support-card-app-cta = 提交应用推荐
support-card-app-desc = 为 Altair 精选目录推荐优秀的免费/开源 Windows 应用。
support-card-app-title = 推荐精选应用
support-card-bug-cta = 打开 Bug 反馈表单
support-card-bug-desc = 使用模板报告崩溃、WinGet/Scoop 解析错误、界面异常或启动问题。
support-card-bug-title = 报告 Bug / 问题
support-card-feat-cta = 打开功能建议表单
support-card-feat-desc = 提出新的商店功能、键盘工作流、包管理器选项或组合包改进建议。
support-card-feat-title = 请求新功能
support-header-badge = GITHUB ISSUES • 社区支持
about-contributors-heading = 社区贡献者
about-contributors-subtitle = 感谢每一位通过代码、翻译和应用精选帮助改进 Altair App Store 的贡献者。
about-contributors-empty = 成为第一位出现在这里的人！欢迎在 GitHub 上提交修复、应用收录或翻译 PR。
about-contributors-cta = 参与贡献

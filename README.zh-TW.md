<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store 圖示" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>以 Rust 與 GPUI 打造的快速、原生 Windows 應用程式商店與套件管理器。</strong></p>
  <p>在一個 GPU 加速的應用程式中探索、安裝、更新、整理與備份桌面應用程式及全域開發者工具 — 零 Electron、零 WebView2、零遙測。</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="下載最新版本" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair 官方網站" /></a>
  </p>
  <p>
    <a href="https://github.com/sponsors/dcryptoniun"><img src="https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://buymeacoffee.com/mayankmeena"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="CI 狀態" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="總下載次數" /></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img src="https://img.shields.io/sourceforge/dt/altairappstore.svg" alt="Download AltairAppStore" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="GitHub 星標" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 與 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="以 Rust 與 GPUI 打造" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="MIT 與 Apache 2.0 授權" /></a>
    <a href="https://rustyard.store/apps/altair/"><img src="https://rustyard.store/badge.svg" alt="已收錄於 Rustyard" /></a>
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
    <a href="README.zh-CN.md">简体中文</a> ·
    <strong>繁體中文</strong> ·
    <a href="README.th-TH.md">ไทย</a>
  </p>
</div>

---

## 螢幕截圖

<p align="center">
  <img src="screenshots/home.png" alt="Altair 探索首頁，展示精選 Windows 應用程式與入門套件" width="880" />
</p>

| 瀏覽與搜尋 | 入門套件 |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="使用篩選器瀏覽應用程式並搜尋套件來源" width="430" /> | <img src="screenshots/starter-packs.png" alt="精選入門套件與自訂 TOML 套件包" width="430" /> |

| 已安裝的應用程式庫 | 更新中心 |
| :---: | :---: |
| <img src="screenshots/library.png" alt="已安裝應用程式庫，提供操作與更多選單" width="430" /> | <img src="screenshots/updates.png" alt="更新中心，顯示版本差異、安全徽章與來源健康狀態" width="430" /> |

| 開機啟動項 | 設定與自訂 |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Windows 開機啟動項管理器" width="430" /> | <img src="screenshots/settings.png" alt="Altair 設定、來源、佈景主題與備份控制" width="430" /> |

## 主要功能

- **精選探索與多來源搜尋** — 探索合集、分類、自動輪播的精選入門套件（支援暫停/播放與圓點指示）、每日更新的 4 款 **今日精選**、經 SHA-256 驗證的遠端目錄（[`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)）、即時 SQLite FTS5 搜尋、選用的 WinGet `source2.msix` 索引，以及跨 WinGet、Microsoft Store、Scoop、Chocolatey、GitHub Releases 與開發者工具登錄檔的即時搜尋。
- **豐富的應用程式詳情與個別安裝選項** — 檢視說明、圖示、螢幕截圖、版本說明、版本與發行者資訊。可選擇安裝來源、使用者/本機範圍、架構（`x64`/`arm64`）、安裝目錄、可攜模式與自訂參數，或批次安裝所選應用程式。
- **統一的收藏清單** — 在 **探索**、**瀏覽**、**應用程式庫** 與 **應用程式詳情** 中為應用程式加星（`★`），且與版本鎖定互相獨立；在探索頁瀏覽可摺疊的 **我的收藏** 欄位、使用 **收藏優先** 篩選、一鍵安裝缺少的收藏項目，並將收藏匯出為可重複使用的 `.toml` 套件包。
- **統一的應用程式庫、多磁碟機偵測與清理** — 結合 Windows 登錄檔 ARP 清單與受管理的套件來源、**外部發行來源**（**GitLab**、**Gitea / Forgejo / Codeberg**、僅以瀏覽器追蹤的 **itch.io**，以及可直接下載 Windows 版並以保留資料的 `.zip` 更新的 **Dolphin Emulator**）、**公平的多磁碟機自動偵測**（所有固定磁碟 + 選用的 USB/抽取式磁碟、多磁碟機 Scoop 根目錄、`PortableApps`、散落的可攜 `.exe`，以及具備各根目錄掃描狀態與重疊偵測的 `altair-portable.json` 回執）、**自訂掃描資料夾** 與 **釘選的應用程式資料夾**（原生資料夾選擇器、個別資料夾深度、磁碟機篩選標籤、排除項目，以及對啟發式資料夾僅提供安全隱藏的來源/信心徽章）、**更新後位置驗證** 與 **以清單為基礎的更新前備份**、每列一個主要操作加上更多選單與右鍵選單、專屬的 **收藏** 分頁、**忽略清單**（已忽略的應用程式與已略過的版本，與釘選的應用程式分開）、**重複項目尋找工具**（保留共用的 `%AppData%`）以及 **乾淨解除安裝** 的殘留檔案檢查。
- **安全的更新中心、位置保留與智慧防護** — 預設為 **僅通知我**（可選用 **靜默自動更新**），在 WinGet（`--location`）、乾淨升級、UAC 提權升級與原地更新的 GitHub 可攜版中 **更新時保留自訂安裝位置**（含可設定的資料保留規則、更新前安全快照、位置鎖定與全域預設安裝根目錄），在 **審閱更新計畫** 中預覽批次升級（版本、來源、範圍、保留/鎖定的目標資料夾、UAC、執行中的應用程式、安裝程式宿主變更），預設略過自我更新的應用程式與系統管理的 `Microsoft.Edge` 更新，並遵守遊戲/全螢幕、按流量計費的網路、省電模式與勿擾時段等防護。
- **任務佇列與即時終端機** — 進行中的更新會從 **更新** 乾淨地移至 **任務佇列**，分為 *進行中與排隊中*、*需要注意* 與 *已完成* 三組，提供 **全部取消**、單項 **取消**、並行數（`1`–`5`）、暫停/繼續、重試/以管理員重試/乾淨升級、佇列安全的自我更新重新啟動，以及會自動捲動的智慧終端機輸出面板。
- **套件來源健康狀態、Hooks 工作台與設定搜尋** — 線上檢查時自動重新整理 Scoop 儲存區（自動掃描有 30 分鐘 TTL 與 30 秒逾時）、顯示各提供者的更新狀態標籤（`Last ok`、`Unavailable (cached ...)`、`Disabled`）、包含可摺疊的健康摘要與 **進階執行期路徑** 面板、各提供者重試、WinGet 來源修復、WinGet 釘選同步、自訂工具路徑覆寫、即時的 **設定搜尋** 列，以及 **PowerShell Hooks 工作台**（使用者鉤子使用 `-ExecutionPolicy Bypass`、環境變數參考標籤、操作範圍、快速失敗中止、逾時與演練測試預覽）。
- **Windows 開機啟動項管理器** — 檢視、切換、釘選並移除登錄檔 Run 鍵（含 `WOW6432Node`）、啟動資料夾、登入/開機排程工作與 MSIX 啟動工作，並可清理已失效的目標。
- **真實的應用程式儲存佔用追蹤** — 直接在 **應用程式庫** 內追蹤每個已安裝應用程式的實際磁碟佔用，並拆分為 **應用程式本體**、**使用者資料** 與 **快取與臨時檔案**（以父子目錄相減避免重複計算），採用共用的 `app_paths` 解析器（WinGet/Win32、略過 `current` 連結的 Scoop、Chocolatey、GitHub 可攜版與 AppX/MSIX）以及非阻塞的 Win32 `FindFirstFileExW` 背景執行緒集區（`THREAD_MODE_BACKGROUND_BEGIN`、重新解析點/雲端預留位置防護，以及 `WindowsApps` 部分存取的優雅回報）。結果快取於 SQLite（`app_footprint_cache`，24 小時 TTL + `~EstimatedSize` 後備以達成即時首次繪製），並提供 **摘要列**（`應用程式 · 總計 · 可清理快取` + **重新掃描大小** + **開啟清理工具**）、`大小 ↓` / `大小 ↑` / `快取 ↓` 排序、`大快取` 篩選（`> 250 MB` 或 `> 30%`）、琥珀色膨脹徽章，以及可點擊的 **儲存佔用明細** 面板（含三段堆疊長條、信心度標籤、已排除的 *"可能相關"* 路徑、**在檔案總管中開啟**、限定範圍的 **清理快取**（自動重新整理並寫入回執）與 **深度解除安裝** 整合）。
- **儲存與維護清理器** — 專屬、僅手動觸發且預覽優先的 **儲存清理** 側邊欄頁面，涵蓋 **第 1 層（套件與應用程式商店）：** Altair 快取/記錄、WinGet 臨時檔案、Scoop/Chocolatey 快取與孤立的應用程式殘留；**第 2 層（安全的 Windows 垃圾檔案）：** 使用者臨時檔案（`>24h`）、系統臨時檔案（`UAC`）、崩潰傾印與 WER（`部分 UAC`）、縮圖與 GPU 著色器快取、Windows Update 與傳遞最佳化（於 `UAC` 下暫停/重新啟動 `wuauserv`）以及資源回收筒；**第 3 層（選用的進階與開發快取）：** 瀏覽器 HTTP/GPU 快取（絕不觸碰 Cookie/登入資訊，執行中自動略過）、開發套件快取（`cargo`、`npm`、`pnpm`、`yarn`、`pip`、`NuGet`、`Gradle`）與應用程式媒體快取（`Discord`、`Slack`、`VS Code`、`Spotify`、`Steam`）。預設為可復原的 **移至資源回收筒** 切換開關（`SHFileOperationW(FOF_ALLOWUNDO)` — 可切換為永久刪除）、強制執行不會溢位的時間門檻與 TOCTOU 根目錄/重新解析點複查、記錄不同的回執計數（`recent`、`missing`、`locked`、`access denied`、`blocked`、`failed` 與 `partial` 狀態）、略過執行中的應用程式、在 `altair-elevator.exe` 內重新驗證受保護路徑允許清單、明確排除登錄檔清理工具、`Prefetch`、記憶體加速工具、Cookie 與 `Downloads`，並儲存本機 JSON **歷史與回執**。
- **Windows 精簡與隱私最佳化** — 專屬的 **精簡最佳化** 側邊欄頁面（5 個分頁：*概覽與預設集*、*預裝應用程式*、*隱私與 AI*、*系統與介面*、*快照與回滾*），由宣告式且經結構描述驗證的 TOML 規則（`assets/debloat/*.toml`）驅動。包含跨應用程式、調整項、登錄檔機碼、服務與工作的即時搜尋；三級安全徽章（`安全`/`適中`/`進階`）；三類 AppX 分級並提供可點擊的 Store/WinGet 重新安裝操作（亦可從快照還原）；受保護元件的不可變鎖定；Win10/11 版本與 MDM 偵測；更新後的漂移偵測；套用前差異預覽（含系統還原點前置警告、相容性警告、已略過項目與重新開機建議）；套用後驗證與結果摘要對話方塊；fail-closed JSON 與可雙擊還原的 UTF-16LE `.reg` 快照（涵蓋登錄檔、服務、排程工作與選用功能 + 還原點序號追蹤）；單次 UAC 的 `altair-elevator.exe` 執行；`.toml` **匯入/匯出設定檔**；以及一鍵回滾。
- **還原點與復原管理器** — 專屬的 **還原點** 側邊欄頁面與命令面板操作，可列出、建立與刪除 Windows 系統還原點（透過 `altair-elevator.exe` 使用 `srclient.dll` + `Get-ComputerRestorePoint`）、在系統保護已停用或處於 24 小時節流視窗時顯示非阻塞的前置警告、啟動微軟官方的系統還原精靈（`rstrui.exe`）與系統保護設定（`SystemPropertiesProtection.exe`），並可直接前往解除安裝隔離區備份或 Program Files 孤立目錄稽核。
- **備份、設定同步與套件包** — 匯出/匯入已安裝的應用程式（`.toml`、UniGetUI `.ubundle`/`.json`、WinGet JSON、PowerShell `.ps1`）、排程本機備份並可選同步至 GitHub Secret Gist，以及 **備份、匯出或匯入應用程式設定**（`.toml`，匯入前自動備份並排除認證管理員權杖）。
- **原生自訂、首次使用導覽與在地化** — 3 步驟的 **首次啟動導覽精靈**（語言/佈景主題、來源與安全預設值、更新模式 — 可隨時透過 **設定 → 重新執行設定精靈** 重播）；14 套內建佈景主題（含 **Glass**、**Milk**、**Chai**、**Coffee**、**Retro**、**CRT**、**Cyberpunk** 與 **Hacker**）以及自訂 `.toml` 預設集的匯入/匯出；預設集會鎖定其建議的強調色與背景，編輯後會自動分岔為裝置本機的 **Custom** 佈景主題（支援 **儲存至佈景主題**、**匯出 .toml** 與 **重置**）；Mica/Acrylic/Solid 背景材質、Windows 強調色同步、90%–115% 縮放、**應用程式庫**/**更新**/**佇列**/**啟動項** 統一的 `緊湊` / `舒適` / `寬鬆` 密度、分組側邊欄（**商店**、**管理**、**系統**、**應用程式**）、命令面板（`Ctrl+K`）快捷操作、可重新繫結的快速鍵（含 `Alt+Left` 返回導覽）、按住 `Ctrl`（或自訂鍵）顯示的畫面快速鍵提示、依設定檔區隔的 Windows 具名管道 `altair://` 單一執行個體 IPC、**關於** 頁面的跨倉庫 **社群貢獻者**（涵蓋應用程式、目錄與網站的團隊階級、印章與維護者徽章）、選用的獨立開發者贊助提醒（每 15 天一次，可在設定中永久隱藏）、減弱動態效果支援，以及 12 種語言（`en-US`、`de-DE`、`es-ES`、`fr-FR`、`hi-IN`、`it-IT`、`ja-JP`、`pt-BR`、`th-TH`、`uk-UA`、`zh-CN`、`zh-TW`）。
- **最小權限提權與本機優先安全** — 日常以標準使用者身分無特權執行；僅本機範圍的操作會透過允許清單中的 `altair-elevator.exe` 輔助程式經由 UAC 執行。Scoop 的使用者範圍安裝永不提權。目錄與自我更新的 SHA-256 驗證採 fail-closed 機制（驗證失敗即拒絕），權杖則儲存在 Windows 認證管理員中。

## 下載與安裝

請從 [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) 取得最新版本：

| 發行形式 | 適合對象 | 說明 |
| :--- | :--- | :--- |
| **安裝程式** (`altair-vX.Y.Z-windows-x64-setup.exe`) | 多數使用者 | 開始功能表整合、選用的開機啟動與 `PATH` CLI 註冊、標準解除安裝。 |
| **可攜 ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | 可攜 / 隔離使用 | 內含 `altair.portable` 標記；設定、目錄與快取保存在 `./data` 與 `./cache`。 |

> [!NOTE]
> 發行版二進位檔未經 Authenticode 簽章，因此新版本可能會觸發 Windows SmartScreen 警告。請使用 `SHA256SUMS.txt`（`Get-FileHash <file> -Algorithm SHA256`）、發行頁面上的 ClamAV/VirusTotal 掃描報告，或 `gh attestation verify <file> --repo dcryptoniun/AltairAppStore` 驗證完整性。

## 支援的套件來源

| 類別 | 來源 |
| :--- | :--- |
| **桌面與商店** | **WinGet**、**Microsoft Store**（`msstore`，排除框架）、**Scoop**（免提權）、**Chocolatey**（UAC）、**GitHub Releases**（安裝程式/可攜版資產與未受管理應用程式追蹤） |
| **全域開發者工具** | **npm**、**pipx**、**uv tool**、**.NET Global Tools**、**Cargo**、**PowerShell Gallery**（`CurrentUser`）、**Bun**、**pip** *(預設關閉)*、**vcpkg** *(預設關閉)* |
| **僅清單顯示** | **Windows 登錄檔 (ARP)** 與受管理的提供者並列顯示現有的桌面應用程式 |

開發者工具提供者僅管理 **全域** 工具鏈，絕不會觸碰專案本機的虛擬環境或鎖定檔案。

## 命令列介面 (CLI)

Windows CLI（`altair.com` / `altair.exe`）支援腳本化操作與排程的背景檢查（可透過安裝程式或 **設定 → 快速鍵** 加入 `PATH`）：

```powershell
altair ui                                       # 啟動或聚焦圖形介面
altair install <id-or-slug> [--source <p>] [--version <v>] [--gui | --headless] [--focus] [--json]
                                                # 安裝套件（若 GUI 執行中則排入佇列，否則以無介面模式執行）
altair install gui [--silent|--yes] [--version <v>] [--json]
                                                # 下載（經 SHA-256 驗證）並安裝桌面圖形介面
altair status [--json]                          # 透過 ControlPipe 顯示執行中的 Altair GUI 狀態
altair refresh [--check-updates] [--json]       # 觸發執行中 GUI 的清單/更新重新整理
altair queue <list|pause|resume|cancel <id>> [--json]
                                                # 檢視或控制執行中 GUI 的任務佇列
altair --version                                # 輸出 Altair 版本
altair doctor [--json]                          # 檢查路徑、提權、目錄與提供者健康狀態
altair sync                                     # 同步遠端目錄與 Scoop 儲存區
altair check [--source <p>] [--json]            # 檢查已啟用來源中的待更新項目
altair list [--updates] [--source <p>] [--json] # 統一的本機清單或待更新清單
altair search <query> [--source <p>] [--limit <n>] [--json] # 搜尋本機目錄（離線）
altair clean scan [--age-hours <n>] [--json]    # 唯讀預覽可回收的垃圾檔案與快取
altair clean apply [--age-hours <n>] [--category <id>] [--nobin] --yes [--json]
                                                # 清理符合條件的項目（除非使用 --nobin，否則預設移至資源回收筒）
altair clean receipts [--limit <n>] [--json]    # 檢視已儲存的本機儲存清理回執
altair favorites [--json] [--export f.toml] [--force] # 檢視或匯出統一的收藏
altair favorites add <id> [--source <p>] [--name <n>] [--json] # 加入收藏
altair favorites remove <id> [--json]           # 從收藏移除
altair uninstall <id> [--source <p>] --yes [--json] # 以無介面模式解除安裝套件
altair startup <list|enable|disable|remove> [id] [--yes] [--json] # 管理 Windows 開機啟動項
altair pack <list|create|import|install|delete> ... [--json] # 管理與安裝自訂應用程式套件包
altair duplicates [--json]                      # 偵測重複安裝的應用程式
altair restore-points <list|create|delete <seq>> [--desc <d>] [--yes] [--json] # 管理系統還原點
altair settings <list|get <k>|set <k> <v>> [--json] # 檢視或更新安全的設定
altair release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--json] # 檢查外部發行宿主
altair update --all [--gui | --headless] [--focus] [--json] # 執行或排入所有可執行的更新
altair update --id Git.Git                      # 更新指定的 WinGet 套件
altair update --id npm:@typescript/native-preview
altair export --format toml --out apps.toml     # 匯出 (toml | winget-json | ps1)
altair debloat status [--json]                  # 潔淨度評分、系統版本與預裝項目數量
altair debloat presets                          # 列出精選的精簡預設集
altair debloat plan --preset safe-recommended   # 演練差異預覽（或 --profile file.toml）
altair debloat apply --preset safe-recommended  # 建立快照、套用並驗證（--no-restore-point, --yes）
altair debloat import profile.toml [--apply]    # 驗證/預覽（或套用）已儲存的設定檔
altair debloat undo --latest                    # 回滾最近的快照（單次 UAC）
altair debloat export profile.toml              # 匯出已套用的調整設定檔
```

結束代碼：`0` 成功/已是最新 · `1` 失敗 · `2` 參數/ID 無效 · `3` 提供者無法使用 · `4` 批次部分失敗。  
視窗參數：`--minimized`、`--open-window`、`--background-check`、`--open-uri altair://updates`（支援 `updates`、`queue`、`home`、`app/<slug>`、`install?id=<id>&source=<provider>`）。

## 開發者徽章

如果您的應用程式已收錄於 [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)，可在 README、文件或網站中嵌入 **Listed on Altair** 或 **Install with Altair** 徽章。前往 **[altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges)** 使用互動式產生器，複製 7 種配色（`sky`、`indigo`、`emerald`、`slate`、`violet`、`amber`、`rose`）的 Markdown、HTML、reStructuredText、AsciiDoc 或 BBCode 片段。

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

- 帶有 `?launch=1` 的連結在 GitHub/GitLab/PyPI 上仍保持 HTTPS 安全，會嘗試直接在 Altair 中開啟您的應用程式（v0.6.3+ 支援 `altair://app/<slug>`），若未安裝 Altair 則會自動改為開啟應用程式的網頁。
- 靜態 SVG 網址：`/badge.svg`（預設 sky 精簡版，`102×20`）、`/badges/listed-<color>.svg`（`102×20`）、`/badges/install-<color>.svg`（`114×20`）、`/badges/listed-<color>-md.svg`（`152×36`）、`/badges/install-<color>-md.svg`（`164×36`）、`/badges/listed-<color>-lg.svg`（`220×54`）與 `/badges/install-<color>-lg.svg`（`236×54`）。
- 提交至 [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) 的外部應用程式 PR 在合併後也會自動收到選用的可摺疊 README 徽章片段。
- 尚未收錄？歡迎在 [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) 中 [提交 PR](https://github.com/dcryptoniun/altair-catalog/blob/main/CONTRIBUTING.md) 或 [推薦您的應用程式](https://github.com/dcryptoniun/altair-catalog/issues/new/choose)。

## 從原始碼建置

需要 Windows 10/11、[rustup](https://rustup.rs/)（版本由 [`rust-toolchain.toml`](rust-toolchain.toml) 固定）、Visual Studio Build Tools（C++ 工作負載 + Windows SDK）與 WinGet。

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
# 建置安裝程式 (需要 Inno Setup): .\packaging\windows\build-installer.ps1
```

## 專案結構

| Crate | 職責 |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | 領域模型、設定（`.toml` 備份/匯出/匯入）、佈景主題、Fluent 國際化、套件包 |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5 目錄資料庫、`source2.msix` 解析器、SHA-256 目錄同步 |
| [`altair-pm`](crates/altair-pm) | 提供者、登錄檔清單、提權輔助程式、清理、防護、備份 |
| [`altair-app`](crates/altair-app) | GPUI 桌面介面、狀態、CLI (`altair.com`)、系統匣、`altair-elevator.exe` |

## 貢獻、安全與授權

- 請閱讀 [CONTRIBUTING.md](CONTRIBUTING.md) 了解設定與 PR 指引，並閱讀 [SECURITY.md](SECURITY.md) 了解架構與私密漏洞回報方式。
- 可將精選應用程式提交至 [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)，或在 [`assets/locales/`](assets/locales/) 貢獻翻譯、在 [`assets/themes/`](assets/themes/) 貢獻佈景主題。
- 支持 Altair：[GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena)。
- 採用 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 雙重授權。

---

<p align="center">
  <a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
      <img alt="Altair App Store 星標歷史" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
    </picture>
  </a>
</p>

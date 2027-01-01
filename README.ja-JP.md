<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store アイコン" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Rust と GPUI で構築された、高速でネイティブな Windows アプリストア＆パッケージマネージャー。</strong></p>
  <p>デスクトップアプリとグローバル開発ツールを 1 つの GPU アクセラレーション対応アプリから検索・インストール・更新・整理・バックアップ — Electron なし、WebView2 なし、テレメトリなし。</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="最新リリースをダウンロード" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair 公式サイト" /></a>
  </p>
  <p>
    <a href="https://github.com/sponsors/dcryptoniun"><img src="https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://buymeacoffee.com/mayankmeena"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="CI ステータス" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="総ダウンロード数" /></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img src="https://img.shields.io/sourceforge/dt/altairappstore.svg" alt="Download AltairAppStore" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="GitHub スター数" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 / 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="Rust + GPUI で構築" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="MIT / Apache 2.0 ライセンス" /></a>
    <a href="https://rustyard.store/apps/altair/"><img src="https://rustyard.store/badge.svg" alt="Rustyard に掲載" /></a>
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
    <strong>日本語</strong> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <a href="README.zh-CN.md">简体中文</a> ·
    <a href="README.zh-TW.md">繁體中文</a> ·
    <a href="README.th-TH.md">ไทย</a>
  </p>
</div>

---

## スクリーンショット

<p align="center">
  <img src="screenshots/home.png" alt="厳選 Windows アプリとスターターパックを表示する Altair Discover ホーム画面" width="880" />
</p>

| 参照・検索 | スターターパック |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="フィルター付きでアプリを参照しパッケージソースを検索" width="430" /> | <img src="screenshots/starter-packs.png" alt="厳選スターターパックとカスタム TOML バンドル" width="430" /> |

| インストール済みライブラリ | アップデートセンター |
| :---: | :---: |
| <img src="screenshots/library.png" alt="アクションとオーバーフローメニューを備えたインストール済みライブラリ" width="430" /> | <img src="screenshots/updates.png" alt="バージョン差分・安全性バッジ・ソース正常性を表示するアップデートセンター" width="430" /> |

| スタートアップアプリ | 設定とカスタマイズ |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Windows スタートアップアプリマネージャー" width="430" /> | <img src="screenshots/settings.png" alt="Altair の設定・プロバイダー・テーマ・バックアップ管理" width="430" /> |

## 主な機能

- **厳選ディスカバリー & マルチソース検索** — コレクション、カテゴリ、自動ローテーションするスターターパック（一時停止/再生・ドットインジケーター付き）、毎日更新される 4 つの **今日のおすすめ**、SHA-256 検証済みのリモートカタログ（[`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)）、高速な SQLite FTS5 検索、任意の WinGet `source2.msix` インデックス、WinGet / Microsoft Store / Scoop / Chocolatey / GitHub Releases / 開発ツールレジストリ横断のライブ検索。
- **詳細なアプリ情報と個別インストール設定** — 説明、アイコン、スクリーンショット、リリースノート、バージョン、発行元を表示。ソース、ユーザー/マシン範囲、アーキテクチャ（`x64`/`arm64`）、インストール先、ポータブルモード、カスタム引数の選択や一括インストールに対応。
- **統合お気に入りリスト** — バージョン固定とは独立して **Discover**・**Browse**・**Library**・**アプリ詳細**で `★` 登録が可能。Discover の折りたたみ可能な **あなたのお気に入り** シェルフ、**お気に入り優先**フィルター、未導入お気に入りのワンクリック導入、再利用可能な `.toml` エクスポートに対応。
- **統合ライブラリ・マルチドライブ検出・クリーンアップ** — Windows レジストリ ARP と管理済みパッケージソースに加え、**外部リリースソース**（**GitLab**、**Gitea / Forgejo / Codeberg**、ブラウザ専用 **itch.io** 追跡、Windows 直接ダウンロードとデータ保持 `.zip` 更新対応の **Dolphin Emulator**）、**公平なマルチドライブ自動検出**（全固定ドライブ＋任意の USB/リムーバブルドライブ、複数ドライブの Scoop ルート、`PortableApps`、単体ポータブル `.exe`、ルート別スキャン状態と重複検出付き `altair-portable.json` レシート）、**カスタムスキャンフォルダ** & **固定アプリフォルダ**（ネイティブ選択ダイアログ、フォルダ別深さ、ドライブフィルター、除外設定、ヒューリスティックフォルダの安全な非表示のみ操作付き信頼バッジ）、**更新後の場所検証** & **マニフェストベースの更新前バックアップ**、行ごとの主要アクション＋オーバーフロー/右クリックメニュー、**お気に入り**タブ、**無視リスト**（ピン留めとは分離）、**重複検出**（共有 `%AppData%` を保護）、**クリーンアンインストール**残留検査を統合。
- **安全なアップデートセンター・インストール先保持・スマートガード** — 既定は **通知のみ**（任意の **サイレント自動更新**）。WinGet（`--location`）、クリーンアップグレード、UAC 昇格アップグレード、GitHub Portable のインプレース更新で **カスタムインストール先を保持**（データ保持パターン、更新前安全スナップショット、場所ロック、既定インストールルート設定付き）。**更新プランの確認**で事前プレビュー（バージョン、ソース、範囲、保持/ロック先、UAC、実行中アプリ、インストーラー変更）を表示し、自己更新アプリや OS 管理の `Microsoft.Edge` を既定でスキップ。ゲーム/フルスクリーン、従量制課金、バッテリー節約、静寂時間帯のガードを尊重。
- **アクティビティキュー & ライブターミナル** — 実行中の更新は **Updates** から **Activity Queue** へ移り、*実行中/待機中*・*要確認*・*完了* に分類。**すべてキャンセル**、個別 **キャンセル**、同時実行数（`1`–`5`）、一時停止/再開、再試行/管理者再試行/クリーンアップグレード、キュー安全な自己更新再起動、自動スクロール対応ターミナルドロワーを搭載。
- **パッケージソース正常性・Hooks ワークベンチ・設定検索** — オンライン確認時に Scoop バケットを自動更新。折りたたみ可能な正常性サマリーと **高度なランタイムパス**、プロバイダー別再試行、WinGet ソース修復、WinGet ピン同期、ツールパス上書き、リアルタイム **設定検索**、**PowerShell Hooks ワークベンチ**（環境変数チップ、操作スコープ、fail-fast 中断、タイムアウト、ドライランプレビュー）を搭載。
- **Windows スタートアップマネージャー** — レジストリ Run キー（`WOW6432Node` 含む）、スタートアップフォルダ、ログオン/起動タスクスケジューラー、MSIX スタートアップタスクの確認・切替・固定・削除と無効ターゲットの掃除に対応。
- **実測アプリストレージ使用量トラッカー** — **Library** 内で各インストール済みアプリの実ディスク使用量を **アプリ本体**・**ユーザーデータ**・**キャッシュ/一時** に分割表示（親子差し引きで二重計上なし）。共通 `app_paths` リゾルバー（WinGet/Win32、`current` ジャンクションを除外する Scoop、Chocolatey、GitHub Portable、AppX/MSIX）とノンブロッキングな Win32 `FindFirstFileExW` バックグラウンドプール（`THREAD_MODE_BACKGROUND_BEGIN`、リパース/クラウドプレースホルダー保護、`WindowsApps` 部分アクセス報告）を使用。SQLite キャッシュ（`app_footprint_cache`、24h TTL + `~EstimatedSize` フォールバック）、**サマリーバー**（`アプリ数 · 合計 · 削除可能キャッシュ` + **サイズ再スキャン** + **クリーナーを開く**）、`サイズ ↓`/`サイズ ↑`/`キャッシュ ↓` 並べ替え、`大容量キャッシュ` フィルター（`> 250 MB` または `> 30%`）、警告ピル、3 分割スタックバー・信頼度ピル・除外済み *"関連の可能性"* パス・**エクスプローラーで開く**・スコープ限定 **キャッシュ削除**（レシート出力）・**詳細アンインストール**付きの **ストレージ内訳**ドロワーを提供。
- **ストレージ & メンテナンスクリーナー** — 手動・プレビュー優先の専用 **Storage Cleaner** 画面。**Tier 1（パッケージ/ストア）:** Altair キャッシュ/ログ、WinGet 一時、Scoop/Chocolatey キャッシュ、孤立残骸。**Tier 2（安全な Windows 不要ファイル）:** ユーザー一時（`>24h`）、システム一時（`UAC`）、クラッシュダンプ/WER（`部分 UAC`）、サムネイル/GPU シェーダーキャッシュ、Windows Update/配信最適化（`UAC` 下で `wuauserv` 停止/再開）、ごみ箱。**Tier 3（オプトインの上級/開発キャッシュ）:** ブラウザ HTTP/GPU キャッシュ（Cookie/ログイン不可侵、実行中は自動スキップ）、開発キャッシュ（`cargo`、`npm`、`pnpm`、`yarn`、`pip`、`NuGet`、`Gradle`）、アプリメディアキャッシュ（`Discord`、`Slack`、`VS Code`、`Spotify`、`Steam`）。各カテゴリに説明・信頼/昇格バッジ、個別チェック付き展開プレビュー、ロックファイルスキップ、`altair-elevator.exe` 内保護パス再検証、明確な除外（レジストリクリーナー・`Prefetch`・RAM ブースター・Cookie・`Downloads` なし）、ローカル JSON **履歴 & レシート**を搭載。
- **Windows デブローター & プライバシー最適化** — 5 タブ構成（*概要/プリセット*・*不要アプリ*・*プライバシー/AI*・*システム/UI*・*スナップショット/ロールバック*）の専用 **Debloater** 画面。スキーマ検証済み TOML ルール（`assets/debloat/*.toml`）に基づき、ライブ検索、3 段階安全性バッジ（`安全`/`中程度`/`高度`）、Store/WinGet 再導入付き 3 区分 AppX 分類、保護コンポーネントのロック、Win10/11 ビルド & MDM 検出、更新後ドリフト検出、適用前差分プレビュー、適用後検証 & 結果モーダル、fail-closed JSON + ダブルクリック可能な UTF-16LE `.reg` スナップショット（レジストリ/サービス/タスク/オプション機能 + 復元ポイント連番）、単一 UAC の `altair-elevator.exe` 実行、`.toml` **プロファイル入出力**、ワンクリックロールバックを提供。
- **復元ポイント & リカバリーマネージャー** — 専用 **Recovery** 画面およびコマンドパレット操作で Windows システム復元ポイントの一覧・作成・削除（`srclient.dll` + `Get-ComputerRestorePoint` via `altair-elevator.exe`）、公式ウィザード（`rstrui.exe`）やシステム保護設定（`SystemPropertiesProtection.exe`）の起動、アンインストール隔離バックアップや `Program Files` 孤立監査への移動が可能。
- **バックアップ・設定同期・パック** — インストール済みアプリの入出力（`.toml`、UniGetUI `.ubundle`/`.json`、WinGet JSON、PowerShell `.ps1`）、任意の GitHub Secret Gist 同期付きスケジュールバックアップ、**アプリ設定のバックアップ/エクスポート/インポート**（`.toml`、インポート前自動バックアップ、資格情報マネージャートークン除外）に対応。
- **ネイティブカスタマイズ & 多言語対応** — 14 種の内蔵テーマ（**Glass**、**Milk**、**Chai**、**Coffee**、**Retro**、**CRT**、**Cyberpunk**、**Hacker** 含む）＋ `.toml` カスタムプリセット入出力（推奨アクセント/背景はロックされ、編集時は端末ローカルの **Custom** テーマへ自動分岐）。Mica/Acrylic/Solid 背景、Windows アクセント同期、90%–115% スケール、**Library**/**Updates**/**Queue**/**Startup** 統一の `Compact`/`Comfortable`/`Spacious` 密度、グループ化サイドバー、コマンドパレット（`Ctrl+K`）、キー再割り当て（`Alt+Left` 戻る含む）、`Ctrl` 長押しショートカットオーバーレイ、**About** 画面でのクロスリポジトリ **Community Contributors**（アプリ/カタログ/Web のランク・スタンプ・メンテナーバッジ）、任意の支援リマインダー（15 日毎・永久非表示可）、視差効果抑制、12 言語（`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `it-IT`, `ja-JP`, `pt-BR`, `th-TH`, `uk-UA`, `zh-CN`, `zh-TW`）に対応。
- **最小権限昇格 & ローカルファーストセキュリティ** — 通常は非特権ユーザーで動作し、マシン範囲の操作のみ許可済みヘルパー `altair-elevator.exe` 経由で UAC 実行。Scoop のユーザー範囲インストールは一切昇格しません。カタログおよび自己更新の SHA-256 検証は fail-closed（検証失敗時は更新を拒否）で動作し、トークンは Windows 資格情報マネージャーに保存されます。

## ダウンロードとインストール

[GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) から最新ビルドを入手してください。

| 配布形式 | 推奨用途 | 詳細 |
| :--- | :--- | :--- |
| **インストーラー** (`altair-vX.Y.Z-windows-x64-setup.exe`) | ほとんどのユーザー | スタートメニュー統合、任意の自動起動と `PATH` CLI 登録、標準アンインストール。 |
| **ポータブル ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | ポータブル / 分離利用 | `altair.portable` マーカーを同梱し、設定・カタログ・キャッシュを `./data` と `./cache` に保存。 |

> [!NOTE]
> リリースバイナリは Authenticode 未署名のため、新しいビルドで Windows SmartScreen の警告が表示される場合があります。`SHA256SUMS.txt`（`Get-FileHash <file> -Algorithm SHA256`）、リリースページの ClamAV/VirusTotal スキャンレポート、または `gh attestation verify <file> --repo dcryptoniun/AltairAppStore` で整合性を確認してください。

## 対応パッケージソース

| カテゴリ | ソース |
| :--- | :--- |
| **デスクトップ & ストア** | **WinGet**、**Microsoft Store** (`msstore`、フレームワーク除外)、**Scoop** (非昇格)、**Chocolatey** (UAC)、**GitHub Releases** (セットアップ/ポータブルおよび非管理アプリ追跡) |
| **グローバル開発ツール** | **npm**、**pipx**、**uv tool**、**.NET Global Tools**、**Cargo**、**PowerShell Gallery** (`CurrentUser`)、**Bun**、**pip** *(既定で無効)*、**vcpkg** *(既定で無効)* |
| **インベントリのみ** | **Windows レジストリ (ARP)** が既存のデスクトップアプリを管理済みプロバイダーと並べて表示 |

開発ツールプロバイダーは **グローバル** 環境のみを管理し、プロジェクト固有の仮想環境やロックファイルには一切触れません。

## コマンドライン (CLI)

Windows CLI（`altair.com` / `altair.exe`）はスクリプト実行と定期バックグラウンドチェックに対応します（インストーラーまたは **設定 → ショートカット** から `PATH` に追加してください）。

```powershell
altair ui                                       # GUI を起動または前面に表示
altair --version                                # Altair バージョンを表示
altair doctor [--json]                          # パス・昇格・カタログ・プロバイダー正常性を診断
altair sync                                     # リモートカタログと Scoop バケットを同期
altair check [--source <p>] [--json]            # 有効ソースの更新を確認
altair list [--updates] [--source <p>] [--json] # 統合ローカル一覧または保留中アップデート
altair search <query> [--source <p>] [--limit <n>] [--json] # ローカルカタログをオフライン検索
altair clean scan [--age-hours <n>] [--json]    # 削除可能な不要ファイル/キャッシュを読み取り専用プレビュー
altair clean receipts [--limit <n>] [--json]    # 保存済み Storage Cleaner レシートを表示
altair favorites [--json] [--export f.toml] [--force] # 統合お気に入りを表示またはエクスポート
altair release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--json] # 外部リリースホストを確認
altair update --all                             # 実行可能な全アップデートをヘッドレス実行
altair update --id Git.Git                      # 指定 WinGet パッケージを更新
altair update --id npm:@typescript/native-preview
altair export --format toml --out apps.toml     # エクスポート (toml | winget-json | ps1)
altair debloat status [--json]                  # クリーン度スコア・OS ビルド・不要項目数
altair debloat presets                          # 厳選デブロートプリセット一覧
altair debloat plan --preset safe-recommended   # ドライラン差分プレビュー (--profile file.toml 可)
altair debloat apply --preset safe-recommended  # スナップショット作成・適用・検証 (--no-restore-point, --yes)
altair debloat import profile.toml [--apply]    # 保存プロファイルの検証/プレビュー (または適用)
altair debloat undo --latest                    # 最新スナップショットをロールバック (単一 UAC)
altair debloat export profile.toml              # 適用済みプロファイルをエクスポート
```

終了コード: `0` 成功/最新 · `1` 失敗 · `2` 引数/ID 不正 · `3` プロバイダー利用不可 · `4` 一部失敗。  
ウィンドウオプション: `--minimized`, `--open-window`, `--background-check`, `--open-uri altair://updates` (`updates`, `queue`, `home`, `app/<slug>`, `install?id=<id>&source=<provider>`)。

## 開発者向けバッジ

アプリが [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) に掲載されている場合、README・ドキュメント・Web サイトに **Listed on Altair** または **Install with Altair** バッジを埋め込めます。**[altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges)** のジェネレーターから 7 色（`sky`, `indigo`, `emerald`, `slate`, `violet`, `amber`, `rose`）の Markdown / HTML / reStructuredText / AsciiDoc / BBCode スニペットをコピーできます。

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

- `?launch=1` リンクは GitHub/GitLab/PyPI 上で HTTPS 安全なまま Altair での直接オープン（`altair://app/<slug>`、v0.6.3+）を試み、未導入の場合は Web ページへフォールバックします。
- 静的 SVG URL: `/badge.svg` (既定 sky コンパクト、`102×20`)、`/badges/listed-<color>.svg` (`102×20`)、`/badges/install-<color>.svg` (`114×20`)、`/badges/listed-<color>-md.svg` (`152×36`)、`/badges/install-<color>-md.svg` (`164×36`)、`/badges/listed-<color>-lg.svg` (`220×54`)、`/badges/install-<color>-lg.svg` (`236×54`)。
- [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) への外部アプリ追加 PR は、マージ後に折りたたみ可能な README バッジスニペットが自動で案内されます。
- 未掲載の場合は [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) で [PR を提出](https://github.com/dcryptoniun/altair-catalog/blob/main/CONTRIBUTING.md) または [アプリを提案](https://github.com/dcryptoniun/altair-catalog/issues/new/choose) してください。

## ソースからのビルド

Windows 10/11、[rustup](https://rustup.rs/)（[`rust-toolchain.toml`](rust-toolchain.toml) で固定）、Visual Studio Build Tools（C++ ワークロード + Windows SDK）、WinGet が必要です。

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
# インストーラーのビルド (Inno Setup が必要): .\packaging\windows\build-installer.ps1
```

## プロジェクト構成

| クレート | 役割 |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | ドメインモデル、設定（`.toml` バックアップ/入出力）、テーマ、Fluent i18n、バンドル |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5 カタログ DB、`source2.msix` パーサー、SHA-256 カタログ同期 |
| [`altair-pm`](crates/altair-pm) | プロバイダー、レジストリ一覧、昇格ヘルパー、クリーンアップ、ガード、バックアップ |
| [`altair-app`](crates/altair-app) | GPUI デスクトップ UI、状態管理、CLI (`altair.com`)、トレイ、`altair-elevator.exe` |

## 貢献・セキュリティ・ライセンス

- セットアップ/PR ガイドは [CONTRIBUTING.md](CONTRIBUTING.md)、アーキテクチャおよび脆弱性の非公開報告は [SECURITY.md](SECURITY.md) を参照してください。
- 厳選アプリの登録は [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)、翻訳は [`assets/locales/`](assets/locales/)、テーマは [`assets/themes/`](assets/themes/) へ貢献できます。
- Altair を支援: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena)。
- [MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) のデュアルライセンスです。

---

<p align="center">
  <a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
      <img alt="Altair App Store GitHub スター履歴" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
    </picture>
  </a>
</p>

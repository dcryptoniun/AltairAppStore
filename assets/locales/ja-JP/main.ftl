# Altair App Store — 日本語ローカライズ (ja-JP)

## Navigation & Shell
nav-section-store = ストア
nav-section-manage = 管理
nav-section-system = システム
nav-section-app = アプリ
nav-discover = 見つける
nav-browse = 一覧から探す
nav-packs = スターターパック
nav-library = ライブラリ
nav-updates = アップデート
nav-queue = 実行キュー
nav-startup = スタートアップ
nav-logs = アクティビティログ
nav-settings = 設定
nav-support = サポート
nav-about = このアプリについて

## TitleBar & Common Actions
tb-search-placeholder = アプリ名・ツール・WinGet IDを検索...
tb-commands = コマンド ({ $shortcut })
tb-sponsor = スポンサー
tb-star-github = GitHubでスター
tb-whats-new = 新着情報
tb-check-updates = 更新を確認
action-get = 入手
action-install = インストール
action-update = 更新
action-installed = インストール済み
action-uninstall = アンインストール
action-details = 詳細
action-launch = 開く
action-cancel = キャンセル
action-retry = 再試行
action-retry-admin = 管理者として再試行
action-pin = 固定
action-unpin = 固定解除
action-ignore = 無視
action-unignore = 無視を解除
action-refresh = 更新
action-save = 保存
action-clear = クリア
action-select-all = すべて選択
action-select-visible = 表示中を選択
action-install-selected = 選択をインストール ({ $count })
action-update-selected = 選択を更新 ({ $count })
action-ignore-selected = 選択を無視 ({ $count })
action-add-to-pack = パックに保存

## Discover & Browse
discover-stats = 厳選アプリ { $curated }件 • このPCに { $installed }件導入済み
discover-updates-pill = { $count }件の更新があります
browse-title-all = すべてのアプリ
browse-summary = { $matched }件一致（厳選 { $curated }件 • 総インデックス { $total }件）
browse-rescan = 再スキャン
browse-sync-index = WinGetインデックス同期

## Updates
updates-all-up-to-date = すべてのアプリが最新です
updates-available-heading = { $count }件のアップデートがあります
updates-subtitle = バージョン固定・無視リスト・スキップ済みバージョン・自動更新アプリを自動で考慮します。
updates-check-now = 今すぐ確認
updates-checking = 確認中...
updates-update-all = すべて更新 ({ $count })

## Settings
settings-title = 設定
settings-subtitle = 外観・アップデート方針・インストール設定・表示言語・ショートカットを調整できます。
settings-tab-general = 一般・トレイ
settings-tab-appearance = 外観
settings-tab-updates = 更新と保護ガード
settings-tab-packages = パッケージ・フック
settings-tab-logs = ログ・キュー
settings-tab-backup = バックアップ
settings-tab-ignore = 無視リスト
settings-tab-shortcuts = ショートカット
settings-language-section = 言語・ローカライズ
settings-language-label = 表示言語
settings-language-auto = システム自動 ({ $resolved })
settings-language-hint = Fluent (.ftl) 翻訳を使用し、未翻訳の項目は英語にフォールバックします。%LocalAppData% に独自の .ftl を置くと再ビルドなしで反映されます。
settings-language-open-folder = 言語フォルダを開く
settings-language-reload = 翻訳を再読み込み


## ライブラリ
library-title = インストール済みアプリ
library-summary = { $shown }件表示中（Windows上で合計{ $total }件検出）
library-rescan = 一覧を再読み込み
library-rescanning = 更新中...
library-export-bundle = バンドルを書き出す
library-show-all = すべて表示 ({ $count })
library-collapse = 上位150件に戻す
library-cleanup-title = クリーンアンインストール — { $app } の残留フォルダ { $count }件（合計 { $mb } MB）

## 実行キュー
queue-title = 実行キュー・ログ
queue-subtitle = パッケージ処理のリアルタイム進捗、下部固定ターミナル、完了項目の自動整理。
queue-empty = キューは空です。アプリをインストールまたは更新すると、ここに進捗とコマンド出力が表示されます。
queue-clear-completed = 完了済みを消去
queue-copy-diag = 診断情報をコピー
queue-terminal-title = リアルタイム端末ログ

## スタートアップ
startup-title = Windowsスタートアップアプリ
startup-rescan = スタートアップ再スキャン

## 操作ログ
logs-title = アクティビティログと履歴
logs-export = ログを書き出す
logs-clear = 履歴を消去
logs-empty = 条件に一致するアクティビティ履歴はありません。

## パック・サポート・更新履歴
packs-title = スターターパック・カスタムバンドル
packs-subtitle = よく使うアプリをまとめて .toml で保存・共有したり、ワンクリックで一括導入できます。
support-title = ヘルプ・不具合報告・機能リクエスト
support-subtitle = 不具合や改善アイデアがあればGitHubからお気軽にお知らせください。すべての報告に目を通しています。
changelog-title = Altair 本体アップデート・変更履歴

## アプリ情報
about-subtitle = RustとGPUIで作られたオープンソースのWindows向けアプリストア — 作者:
about-free-forever = 基本機能はずっと無料。課金要素やテレメトリ（情報収集）は一切ありません。
about-tile-build = ビルドと実行環境
about-tile-license = ライセンスとプライバシー
about-tile-catalog = カタログと安全性
about-tile-help = ヘルプと連絡先
about-changelog-heading = 更新履歴と新機能
about-libs-heading = 利用ライブラリ・SDK一覧
about-libs-subtitle = Altair App Storeを支えるオープンソースのRustクレート、Windows API、パッケージ管理ツール。
about-expand = 開く
about-collapse = 閉じる

## 詳細設定
settings-stored-at = 保存先: { $path }
settings-stored-portable = 保存先: { $path }（ポータブル版）
settings-profile-debug = プロファイル: デバッグ分離モード
settings-profile-release = プロファイル: リリース版
settings-help-translate = 翻訳に協力する
settings-startup-section = 起動・トレイ・通知
settings-autostart = Windowsログイン時にAltairを自動起動する
settings-startup-mode = 起動時の表示
settings-start-window = 通常ウィンドウで開く
settings-start-tray = トレイに最小化して起動
settings-close-tray = ウィンドウを閉じてもシステムトレイに常駐する
settings-tray-dots = トレイアイコンにステータスバッジを表示する
settings-enable-desktop-notifications = デスクトップ通知を有効にする
settings-enable-inapp-notifications = アプリ内通知を有効にする
settings-toast-placement = 通知の表示位置
settings-toast-duration = 通知の表示時間
settings-banner-timer = 上部バナーの自動消去
settings-manual-only = 手動のみ
settings-startup-registered = Windowsスタートアップ: 登録済み
settings-startup-not-registered = Windowsスタートアップ: 未登録
settings-priv-admin = 実行権限: 管理者（UIPI有効）
settings-priv-user = 実行権限: 標準ユーザー
settings-relaunch-admin = 管理者として再起動
settings-test-notification = テスト通知を送る
settings-hide-tray = トレイへしまう
settings-quit-altair = Altairを終了
settings-storefront-section = ストア表示と一覧設定
settings-show-installed-discover = 「見つける」にもインストール済みアプリを表示する
settings-show-installed-browse = 「一覧から探す」にもインストール済みアプリを表示する
settings-skip-self-updaters = 自動更新機能を持つアプリをスキップ（Discord、VS Code、Chromeなど）
settings-check-edge-updates = WinGet経由でMicrosoft Edgeの更新を確認する（標準搭載Edgeでは非推奨）
settings-appearance-section = 外観・カラー・アニメーション
settings-themes-label = 標準・カスタム (.toml) テーマ
settings-import-theme = .tomlテーマを読み込む
settings-backdrop-label = ウィンドウ背景効果
settings-backdrop-mica = Mica (Win11)
settings-backdrop-acrylic = アクリル
settings-backdrop-solid = 単色
settings-density-label = カード表示密度
settings-density-compact = コンパクト
settings-density-comfortable = 標準
settings-density-spacious = ゆったり
settings-search-width-label = 検索バー幅
settings-font-scale-label = 文字サイズ倍率
settings-accent-label = アクセントカラー
settings-accent-default = テーマ標準
settings-accent-apply = Hexを適用
settings-reduced-motion = モーションを軽減（アニメーションを無効化）
settings-os-motion = Windowsのアニメーション設定に従う
settings-sync-win-accent = Windowsのテーマカラーと連動する
settings-fetch-icons = アプリアイコンを自動取得してキャッシュする
settings-fetch-shots = 詳細画面のスクリーンショットを自動で取得する
settings-updates-section = 自動更新・スケジュール・スマートガード
settings-auto-update-detect = 更新が見つかり次第自動でアップデートする
settings-update-policy-label = 更新ポリシー
settings-policy-manual = 手動のみ
settings-policy-notify = 通知を受け取る
settings-policy-silent = 自動バックグラウンド更新
settings-check-schedule-label = 確認間隔
settings-bg-scheduler = Windowsタスクスケジューラで定期確認を実行する（アプリ終了中も動作）
settings-self-update-label = Altair本体の更新
settings-btn-check-altair = 本体の更新を確認
settings-guard-gaming = ゲームや全画面アプリ起動中は自動更新を一時停止
settings-guard-metered = 従量制課金ネットワーク（テザリング等）では停止
settings-guard-battery = バッテリー節約中（残量30%未満）は停止
settings-guard-quiet = サイレント時間帯（{ $start }–{ $end }）
settings-quiet-window-label = 時間帯の指定
settings-auto-elevate = 管理者権限が必要なパッケージをまとめて一括UAC許可する
settings-recheck-now = 状態を今すぐ再確認
settings-ignored-section = 無視したアプリ・スキップ中のバージョン
settings-providers-deps-section = プロバイダ・ソース・システム依存ツール
settings-providers-deps-subtitle = 取得元の有効化、ライブスキャン状態の確認、ツールフォルダ表示、WinGet・PowerShell・Scoop・Chocolatey・Gitの導入・更新をまとめて管理します。
settings-btn-rescan-inventory = 在庫・更新を再スキャン
settings-btn-repair-winget = WinGetソースを修復
settings-btn-repairing = 修復中...
settings-btn-sync-pins = WinGetピンを同期
settings-btn-syncing = 同期中...
settings-btn-check-deps = ツールを再確認
settings-btn-checking = 確認中...
settings-source-github = GitHub Releases直接取得（リリースノート＆個人開発OSS）
settings-install-defaults-section = インストール設定とストレージ
settings-network-catalog-section = ネットワークとカタログソース
settings-hooks-workbench-section = PowerShell フックと実行環境
settings-scope-label = 既定のスコープ
settings-scope-user = ユーザー（可能な限りUAC不要）
settings-scope-machine = マシン全体（全ユーザー）
settings-arch-label = アーキテクチャ
settings-arch-auto = 自動
settings-prefer-scoop = 利用可能ならポータブル版（Scoop）を優先する
settings-no-desktop-lnk = インストール後にデスクトップへショートカットを作らない
settings-no-startmenu-lnk = インストール後にスタートメニューへ登録しない
settings-interactive-installs = 既定でインストーラ画面を表示する（非サイレント）
settings-skip-hash = カスタム/直接パッケージのSHA-256検証をスキップする
settings-clean-uninstall = アンインストール後に残存フォルダの掃除を確認する
settings-parallel-queue-label = 同時実行数
settings-btn-clear-cache = キャッシュ削除
settings-cache-limit-label = キャッシュ上限
settings-proxy-label = HTTPプロキシURL
settings-btn-apply-proxy = プロキシ適用
settings-catalog-url-label = カタログURL
settings-btn-check-catalog = カタログ更新を確認
settings-prefer-pwsh7 = 昇格実行やフックにPowerShell 7 (pwsh.exe)を優先使用する
settings-auto-sync-catalog = 起動時に外部カタログ（altair-catalog）を自動同期する
settings-enable-hooks = インストール・更新前後にPowerShellフックスクリプトを実行する
settings-btn-save-hooks = フックを保存
settings-queue-section = 実行キューのターミナルと自動整理
settings-always-show-terminal = 実行キュー画面でターミナル出力欄を常に表示する
settings-queue-autoremove-desc = 完了したキュー履歴を指定時間後に自動消去します（アクティビティログ自体は消えません）。
settings-auto-remove-label = 自動消去まで
settings-removal-scope-label = 消去対象
settings-btn-clear-queue-now = 完了分を今すぐ消去
settings-audit-section = 永続アクティビティログ
settings-audit-summary = { $path } に { $count } 件の履歴を保存中（設定変更・導入・更新・削除・エラーを記録）。
settings-btn-open-logs-page = アクティビティログを開く
settings-btn-export-audit = アクティビティを保存
settings-btn-clear-audit = アクティビティ履歴を消去
settings-shortcuts-section = キーボードショートカット
settings-shortcuts-hint = 「Rebind」を押してからキー入力（例: Ctrl+B）。標準操作: Ctrl+1〜9、Ctrl+0、Ctrl+L で画面切替、Escで戻る、F5で更新。
settings-shortcut-sidebar = サイドバーを開閉
settings-shortcut-refresh = アプリ一覧と更新を手動リフレッシュ
settings-shortcut-palette = コマンドパレットを開く
settings-shortcut-search = 検索バーにフォーカス
settings-btn-reset-shortcuts = ショートカットを初期値に戻す
settings-cli-section = ヘッドレスCLIと自動化ガイド
settings-btn-add-path = WindowsのPATHに追加
settings-btn-remove-path = PATHから削除
settings-btn-copy = コピー

logs-subtitle = { $count } 件の操作イベント — インストール・更新・設定変更の記録（キュー端末出力や診断ログとは別管理）。
support-activity-logs-title = アクティビティログ
support-activity-logs-desc = アプリの導入・更新・削除・設定変更・エラーなどの永続的な操作履歴です（リアルタイムのキュー出力や障害診断ログとは別に保存されます）。
support-activity-logs-open = アクティビティログを開く
about-tile-help-sub = 不具合報告・操作履歴・診断
settings-btn-open-folder = フォルダを開く
settings-audit-retention-label = ログの自動削除期間
support-faq-title = よくある質問 (FAQ)
support-faq-subtitle = SmartScreen、管理者権限(UAC)、GitHub Releases 追跡、未管理アプリの更新確認、クリーンアンインストールについての解説です。
about-repos-heading = 関連リポジトリ
about-repos-subtitle = Altair App Store を支える公式サイトとコミュニティカタログのリポジトリです。
about-repo-website-title = Altair 公式サイト
about-repo-website-desc = Astro 製ダウンロードポータル、CLI ドキュメント、更新履歴 (altair.gerstudio.com)。
about-repo-catalog-title = コミュニティカタログ
about-repo-catalog-desc = 厳選された Windows アプリ定義、スターターパック、SHA-256 検証済み SQLite フィード。
about-repo-open-btn = リポジトリを開く

browse-sort-popular = 並び順: 人気
browse-sort-az = 並び順: A–Z
browse-sort-updated = 並び順: 更新順
browse-cat-all = すべて
browse-flt-foss = オープンソース
browse-flt-portable = ポータブル
browse-flt-noadmin = 管理者権限不要
browse-flt-verified = 検証済み
browse-flt-notelemetry = テレメトリなし
browse-flt-selfupdate = 自動更新あり
browse-flt-raw = すべてのソース (WinGet)
browse-status-default = 状態: デフォルト
browse-status-not-installed = 状態: 未インストール
browse-status-installed = 状態: インストール済み
browse-src-curated = ソース: おすすめ
browse-src-all = ソース: すべて
browse-reset-filters = フィルターをリセット
browse-select-visible = 表示中を選択

## パッケージソース・開発ツール・GitHub PAT
settings-sources-section = 有効なパッケージソースと GitHub 認証
settings-sources-subtitle = デスクトップ用ソースやグローバル開発ツールを切り替え、スキャン状態を確認します。
settings-dev-tools-heading = グローバル開発ツールプロバイダー
settings-dev-tools-scope-note = グローバル領域のみ — Altair はプロジェクト固有の virtualenv、node_modules、.config/dotnet-tools.json を一切読み書きしません。原則として管理者権限不要です。
settings-github-pat-heading = GitHub API 認証 (任意・推奨)
settings-github-pat-info = 未認証の GitHub チェックは IP ごとに 60 回/時です。公開リポジトリ読み取り専用の PAT（任意ですが強く推奨 — Windows 資格情報マネージャーに暗号化保存）を設定すると 5,000 回/時に拡張されます。


## Empty States & Contextual Feedback
empty-filtered-title = この条件に一致する項目はありません。
empty-clear-filters-cta = フィルターを解除
empty-clear-search-cta = 検索をクリア
empty-provider-unavailable-title = このソースは現在利用できません。
empty-offline-title = オフラインです。
empty-offline-desc = ネットワーク接続が戻ると自動的に再接続します。
empty-scan-failed-title = スキャンを完了できませんでした。
empty-scan-failed-desc = 有効なソースの1つ以上でスキャンに失敗しました。上の「パッケージソースの状態」を確認するか、再スキャンしてください。
empty-scan-failed-cta = 再スキャン

loading-initial-title = 準備しています...
loading-initial-desc = アプリとパッケージ情報を読み込んでいます。
loading-sources-title = ソフトウェアソースを確認中
loading-sources-desc = 有効なプロバイダー全体で利用可能な更新を確認しています。
loading-catalog-title = カタログを更新中
loading-catalog-desc = アプリ情報と検索インデックスを更新しています。
loading-startup-desc = Windowsレジストリ、スタートアップ、タスクスケジューラ、パッケージアプリをスキャンしています。

empty-queue-status = キュー待機中
empty-queue-idle-title = インストールキューは静かです。
empty-queue-idle-desc = 現在アクティブなタスクはありません。アプリをインストールまたは更新すると、進行状況とコマンド出力がここに表示されます。
empty-queue-idle-cta = アプリを探す
empty-queue-filtered-title = この表示に一致するタスクはありません。
empty-queue-filtered-desc = アクティブなステータスフィルターに一致するタスクがありません。
empty-queue-filtered-cta = すべてのタスクを表示

empty-updates-clean-title = すべて最新です。
empty-updates-clean-desc = インストール済みのアプリは最新の状態です。新しい更新が見つかるとお知らせします。
empty-updates-clean-cta = 更新を確認
empty-updates-filtered-desc = すべての更新を表示するには、プロバイダーまたは種別フィルターを解除してください。
empty-updates-filtered-cta = すべてのプロバイダーを表示
empty-updates-queued-title = 保留中の更新はアクティビティキューに移動しました
empty-updates-queued-desc = 進行中のダウンロードとインストールの状況はアクティビティキューに表示されます。
empty-updates-queued-cta = アクティビティキューを開く
empty-updates-suppressed-title = 現在対応が必要な更新はありません
empty-updates-suppressed-desc = { $count } 件の除外アプリまたはスキップ済みバージョンが非表示になっています。
empty-updates-suppressed-cta = 除外設定を管理 ({ $count })

empty-library-title = コレクションはここから始まります。
empty-library-desc = Altairがシステムをスキャンすると、インストール済みアプリがここに表示されます。
empty-library-cta = アプリをスキャン
empty-library-filtered-desc = ライブラリフィルターを解除するか、検索語を変更してみてください。
empty-duplicates-title = 重複インストールは見つかりませんでした。
empty-duplicates-filtered-desc = 現在の検索条件に一致する重複グループはありません。
empty-duplicates-desc = ランタイム（VC++、.NET SDK、Python）および Insiders/Canary 版は誤検出防止のため自動的に除外されます。

empty-discover-title = すばらしいソフトが待っています。
empty-discover-desc = 便利なアプリや新しいツールを見つけて、理想の環境を整えましょう。
empty-discover-cta = アプリを閲覧

empty-browse-title = 検索結果が見つかりませんでした。
empty-browse-desc = 別の名前、パッケージID、またはキーワードを試すか、フィルターを解除してみてください。
empty-browse-filtered-desc = 選択したカテゴリまたは属性フィルターに一致するアプリはありません。

empty-startup-title = 静かな Windows スタートアップ。
empty-startup-desc = このシステムではスタートアップ項目が検出されませんでした。
empty-startup-filtered-desc = この条件に一致するスタートアップ項目はありません。
empty-startup-cta = スタートアップを再スキャン

empty-ignore-overview-title = 除外設定は空です。
empty-ignore-overview-desc = 更新チェックから除外したアプリやスキップしたバージョンがここに表示されます。
empty-ignore-apps-title = 無視されたアプリはありません。
empty-ignore-apps-filtered-title = 検索に一致する無視アプリはありません。
empty-ignore-apps-desc = ライブラリまたは更新の行の (…) メニューから「更新を無視」を選ぶと、今後の更新が非表示になります。
empty-ignore-skipped-title = スキップされたバージョンはありません。
empty-ignore-skipped-filtered-title = 検索に一致するスキップ済みバージョンはありません。
empty-ignore-skipped-desc = 更新画面の (…) メニューから「このバージョンをスキップ」を選ぶと、特定のリリースを見送れます。
empty-ignore-search-desc = すべての除外項目を表示するには、上の検索欄をクリアまたは変更してください。

empty-logs-title = まだ記録はありません。
empty-logs-desc = インストール、更新、アンインストール、設定変更の履歴がここに記録されます。
empty-logs-filtered-desc = アクティブなカテゴリや検索条件に一致するログイベントはありません。

empty-backup-title = 最初のバックアップを作成できます。
empty-backup-desc = インストール済みアプリと設定のローカル .toml / .ubundle スナップショットをいつでも保存できます。
empty-backup-cta = 今すぐバックアップ
# Deep Uninstaller & Quarantine
uninst-confirm-cancel = キャンセル
uninst-confirm-start = アンインストール開始
uninst-confirm-dry-run = ドライランスキャンを実行
uninst-confirm-force = スキャンして強制削除
uninst-opt-restore-point = Windows システムの復元ポイントを作成
uninst-opt-silent-fallback = サイレントでアンインストール（必要時に対話モードへ）
uninst-opt-close-running = 実行中のプロセスを自動的に終了
uninst-opt-scan-leftovers = アンインストール後に残留ファイルをスキャン
uninst-opt-dry-run = シミュレーションのみ（ファイルは削除しません）
uninst-quarantine-title = アンインストール安全バックアップと検疫
uninst-quarantine-restore = 復元
uninst-quarantine-purge = 期限切れを削除
uninst-audit-program-files = Program Files を監査
nav-recovery = 復元ポイント
recovery-title = 復元ポイントとリカバリ
recovery-subtitle = Altair のアンインストール検疫バックアップとともに Windows システムの復元ポイントを作成・管理します。
recovery-open-rstrui = システムの復元を開く
recovery-create-title = 手動で復元ポイントを作成
recovery-create-cta = 復元ポイント作成

# Windows Debloater
nav-debloater = デブローター
debloat-title = Windows デブローターとプライバシー
debloat-subtitle = ライブ差分プレビューと即時ロールバックで、テレメトリ・広告・AI・プリインストールアプリを安全に整理します。

# --- v0.7.0 Localization Expansion ---
common-cancel = キャンセル
common-clear = クリア
common-details = 詳細
common-installed = インストール済み
common-not-installed = 未インストール
common-selected-count = { $count } 件選択中
discover-browse-all = すべてのアプリを見る
discover-explore-pack = パックを見る
discover-favorites-title = お気に入り ({ $count })
discover-favorites-view-all = 閲覧ですべて表示 →
discover-featured-pack-badge = 注目のスターターパック
discover-featured-today-badge = 毎日更新
discover-featured-today-subtitle = 毎日自動で入れ替わる厳選アプリ4選
discover-featured-today-title = 本日のピックアップ
discover-install-all = すべてインストール ({ $count })
discover-install-selected = 選択をインストール ({ $count })
discover-save-as-pack = パックとして保存
discover-scanning-banner = インストール済み Windows アプリと更新を確認中...
donation-banner-dismiss = 閉じる
donation-banner-donate = 寄付する
donation-banner-message = Altair は個人開発者が無料・広告なしで開発しています。お役に立ったら、少しのご支援が励みになります！
donation-banner-never = 今後表示しない
palette-apps-header = アプリ (厳選 + WinGet ライブ)
palette-apps-searching = アプリ (WinGet を検索中...)
palette-check-updates = 更新を確認 / 実行
palette-density-comfortable = 密度: 標準
palette-density-compact = 密度: コンパクト
palette-density-spacious = 密度: ゆったり
palette-favorites = ★ お気に入り ({ $count })
palette-footer-hint = Enter: 先頭を開く • Alt+左: 戻る • Esc: 閉じる
palette-go-library = ライブラリを開く
palette-ignore-list = 無視リスト
palette-open-settings = 設定を開く
palette-quick-actions = クイック操作
sc-hud-back = 戻る / 閉じる
sc-hud-close = 閉じる / 戻る
sc-hud-hold-hint = { $key } を長押しして表示 • Esc で非表示
sc-hud-logs = アクティビティログ
sc-hud-palette = コマンドパレット
sc-hud-refresh = 更新
sc-hud-screens = 画面切替
sc-hud-search = 検索にフォーカス
sc-hud-sidebar = サイドバー切替
sc-hud-title = キーボードショートカット
settings-btn-copy-diag = 診断情報をコピー
settings-btn-open-logs-folder = ログフォルダーを開く
settings-donation-disable-hint = 既定ではオフのため、15日ごとに控えめな支援リマインダーが表示されます。完全に非表示にする場合はオンにしてください。
settings-donation-disable-label = 寄付のリマインダーを表示しない
settings-logs-privacy-badge = ローカル保存のみ
settings-logs-privacy-desc = アクティビティログ、キュー出力、診断情報はすべてお使いの PC 内のみに保存され、自動送信されることはありません。自動整理（既定: 15日 / 14日）で容量を抑えます。
settings-logs-privacy-title = 100% ローカル保護と不具合報告
settings-nav-shortcuts-desc = 画面ショートカットはサイドバーの順序に対応しています。オーバーレイキーを長押しすると UI 上に直接表示されます:
settings-nav-shortcuts-section = 画面ナビゲーションショートカット
settings-shortcut-back = 戻る
settings-shortcut-overlay-custom = カスタムキー設定
settings-shortcut-overlay-desc = このキー（既定: Ctrl）を長押しすると、サイドバー・タイトルバー・下部バーにショートカットが表示されます。
settings-shortcut-overlay-key = 長押しキー:
settings-shortcut-overlay-press = キーを押してください... (Escで中止)
settings-shortcut-overlay-section = 画面内ショートカット表示
settings-support-section = 支援とリマインダー
support-card-all-cta = すべての GitHub Issues を見る
support-card-all-desc = 投稿前に既存の議論、既知の問題、予定されている修正を確認できます。
support-card-all-title = オープンな Issue を確認
support-card-app-cta = アプリの提案を送る
support-card-app-desc = Altair カタログに追加したい無料/オープンソースの Windows アプリをおすすめできます。
support-card-app-title = おすすめアプリを提案
support-card-bug-cta = バグ報告フォームを開く
support-card-bug-desc = クラッシュ、WinGet/Scoop 解析エラー、表示崩れや起動障害を報告できます。
support-card-bug-title = バグ・不具合を報告
support-card-feat-cta = 機能リクエストを開く
support-card-feat-desc = 新機能、キーボード操作、パッケージ管理オプションやパック改善を提案できます。
support-card-feat-title = 機能をリクエスト
support-header-badge = GITHUB ISSUES • コミュニティサポート
about-contributors-heading = コミュニティ貢献者
about-contributors-subtitle = コード・翻訳・キュレーションを通じて Altair App Store の改善に貢献してくださる皆さまに感謝します。
about-contributors-empty = 最初の貢献者になりませんか？GitHub でバグ修正、アプリ追加、翻訳の PR を送ってみましょう。
about-contributors-cta = 貢献する

# Altair App Store — 日本語ローカライズ (ja-JP)

## Navigation & Shell
nav-section-store = ストア
nav-section-manage = 管理
nav-section-app = アプリ
nav-discover = 見つける
nav-browse = 一覧から探す
nav-packs = スターターパック
nav-library = ライブラリ
nav-updates = アップデート
nav-queue = 実行キュー
nav-startup = スタートアップ
nav-logs = 操作ログ
nav-settings = 設定
nav-support = サポート
nav-sponsor = スポンサー
nav-changelog = 新着情報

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
logs-title = 監査ログと履歴
logs-export = ログを書き出す
logs-clear = 履歴を消去
logs-empty = 条件に一致する監査ログはありません。

## パック・サポート・更新履歴
packs-title = スターターパック・カスタムバンドル
packs-subtitle = よく使うアプリをまとめて .toml で保存・共有したり、ワンクリックで一括導入できます。
support-title = ヘルプ・不具合報告・機能リクエスト
support-subtitle = 不具合や改善アイデアがあればGitHubからお気軽にお知らせください。すべての報告に目を通しています。
changelog-title = Altair 本体アップデート・変更履歴

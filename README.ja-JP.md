<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store アイコン" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Rust と GPUI で構築された、高速でネイティブな Windows アプリストア＆パッケージマネージャー。</strong></p>
  <p>GPU アクセラレーション対応の単一アプリから、デスクトップアプリとグローバル開発ツールを検索・インストール・更新・整理・バックアップできます。Electron なし、WebView2 なし、テレメトリなし。</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="最新リリースをダウンロード" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair 公式サイト" /></a>
  </p>
  <p>
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <a href="README.fr-FR.md">Français</a> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <strong>日本語</strong> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <a href="README.zh-CN.md">简体中文</a>
  </p>
</div>

---

## 主な機能

- **厳選ディスカバリー & マルチソース検索** — 自動ローテーションするスターターパック（一時停止／再生・ドットインジケーター付き）、毎日更新される4件の **本日のピックアップ**、SHA-256 検証済みリモートカタログ（[`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)）、SQLite FTS5 高速検索、WinGet `source2.msix` インデックス、WinGet / Microsoft Store / Scoop / Chocolatey / GitHub Releases のライブ検索。
- **詳細なアプリ情報と個別インストール設定** — ソース、ユーザー/マシン範囲、アーキテクチャ（`x64`/`arm64`）、保存先、ポータブルモード、カスタム引数の指定や一括インストールに対応。
- **統合お気に入りリスト** — **ディスカバー**、**閲覧**、**ライブラリ**、**アプリ詳細** で `★` 登録し、ワンクリック導入や `.toml` エクスポートが可能。
- **統合ライブラリ・除外・クリーンアップ** — Windows レジストリ ARP と管理対象パッケージを統合し、**無視リスト**、**重複検出**、**クリーンアンインストール** を搭載。
- **安全な更新センター & スマートガード** — 既定は **通知のみ**。**更新プランの確認** プレビュー、`Microsoft.Edge` / 自己更新アプリの既定スキップ、フルスクリーン/ゲーム・従量制回線・省電力・おやすみ時間ガードに対応。
- **アクティビティキュー & ライブターミナル** — 並列実行（`1`–`5`）、一時停止/再開、キャンセル、管理者リトライ、自動スクロールターミナル。
- **Windows スタートアップ管理** — Registry Run キー、スタートアップフォルダー、タスクスケジューラ、MSIX スタートアップを管理。
- **Windows デブロート & プライバシー最適化** — 検証済み TOML ルール（`assets/debloat/*.toml`）による 5 タブ構成、3 段階の安全性バッジ、スナップショット、`.reg` ロールバック、単一 UAC の `altair-elevator.exe` 実行。
- **復元ポイント & リカバリ** — Altair からシステム復元ポイントを作成・削除し、`rstrui.exe` を直接起動。
- **バックアップ・設定同期・パック** — `.toml` / UniGetUI `.ubundle` / WinGet JSON / `.ps1` の入出力、GitHub Secret Gist 同期に対応。
- **カスタマイズ・ショートカット・8言語対応** — 6 種の内蔵テーマ＋ `.toml` インポート、Mica/Acrylic/Solid、密度切替（`コンパクト`/`標準`/`ゆったり`）、コマンドパレット（`Ctrl+K`）、`Alt+Left` 戻る操作、**`Ctrl`（またはカスタムキー）長押しで画面上にショートカットを表示**、15日ごとの控えめな個人開発支援リマインダー（設定で永久オフ可能）、8 言語対応。
- **最小権限セキュリティ** — 標準ユーザーで動作し、マシン範囲のみ `altair-elevator.exe` で UAC 昇格。Scoop ユーザー範囲は昇格不要。SHA-256 検証は fail-closed。

## ダウンロードとインストール

最新ビルドは [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) から入手できます:

| 配布形式 | 推奨用途 | 詳細 |
| :--- | :--- | :--- |
| **Setup インストーラー** (`altair-vX.Y.Z-windows-x64-setup.exe`) | 一般ユーザー | スタートメニュー統合、自動起動・`PATH` CLI 登録（任意）。 |
| **ポータブル ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | 持ち運び / 分離環境 | `altair.portable` 同梱。設定とキャッシュは `./data` と `./cache`。 |

> [!NOTE]
> バイナリは Authenticode 未署名のため Windows SmartScreen の警告が出る場合があります。`SHA256SUMS.txt`、ClamAV/VirusTotal レポート、または `gh attestation verify <file> --repo dcryptoniun/AltairAppStore` で検証してください。

## 対応パッケージソース

- **デスクトップ & ストア:** **WinGet**、**Microsoft Store**、**Scoop**（非管理者）、**Chocolatey**（UAC）、**GitHub Releases**
- **グローバル開発ツール:** **npm**、**pipx**、**uv tool**、**.NET Global Tools**、**Cargo**、**PowerShell Gallery**、**Bun**、**pip**（既定オフ）、**vcpkg**（既定オフ）
- **インベントリのみ:** **Windows Registry (ARP)**

## コマンドライン (CLI)

```powershell
altair ui                                       # GUI を起動・フォーカス
altair sync                                     # リモートカタログと Scoop を同期
altair check                                    # 更新を確認
altair list [--updates] [--source <p>] [--json] # 導入済みアプリ・更新一覧
altair favorites [--export favorites.toml]      # お気に入り表示・エクスポート
altair update --all                             # 全更新をヘッドレス実行
altair export --format toml --out apps.toml     # エクスポート (toml | winget-json | ps1)
altair debloat status [--json]                  # デブロート状態・OS ビルド
altair debloat plan --preset safe-recommended   # ドライラン差分表示
altair debloat apply --preset safe-recommended  # スナップショット・適用・検証
altair debloat undo --latest                    # 最新スナップショットを復元
```

終了コード: `0` 成功 · `1` 失敗 · `2` 引数エラー · `3` 利用不可 · `4` 一部失敗。

## ソースからのビルド

Windows 10/11、[rustup](https://rustup.rs/)、Visual Studio Build Tools（C++ / Windows SDK）、WinGet が必要です:

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
```

## プロジェクト構成

| Crate | 役割 |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | ドメインモデル、設定、テーマ、Fluent i18n、バンドル |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5 カタログ、`source2.msix` 解析、SHA-256 同期 |
| [`altair-pm`](crates/altair-pm) | プロバイダー、Registry ARP、昇格、クリーンアップ、ガード |
| [`altair-app`](crates/altair-app) | GPUI UI、CLI (`altair.com`)、トレイ、`altair-elevator.exe` |

## 貢献・セキュリティ・ライセンス

- [CONTRIBUTING.md](CONTRIBUTING.md) と [SECURITY.md](SECURITY.md) をご覧ください。
- 支援: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena)。
- [MIT](LICENSE-MIT) / [Apache-2.0](LICENSE-APACHE) デュアルライセンス。

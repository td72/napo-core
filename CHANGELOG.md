# Changelog

このプロジェクトの全ての変更を記録する。フォーマットは [Keep a Changelog](https://keepachangelog.com/ja/1.1.0/) に従い、
バージョニングは [Semantic Versioning](https://semver.org/lang/ja/) に従う。

## [Unreleased]

### Added
- 型付きエラー型 `Error` を `thiserror` で実装。`Result<()>` 型エイリアスを公開
- `Card::from_str` 実装（`"♠A"` / `"SA"` / `"spade-ace"` 等の表記揺れに対応）
- `examples/` ディレクトリ（アプリ着手用テンプレ）
- 主要型の `Send + Sync` をコンパイル時に保証する静的アサーション
- `Cargo.toml` メタ情報（description / license / repository / keywords / categories）

### Changed
- `Game::apply` などの戻り値が `Result<(), String>` から `Result<()>` (= `Result<(), Error>`) に
- `Match` モジュールを `r#match` から `match_set` に改名（キーワード回避）

## [0.1.0] - 2026-05-05

### Added

#### コアロジック
- 5人制ナポレオンの状態機械（Bidding → DeclareAdjutant → WidowExchange → Playing → Finished）
- 特殊カード処理：マイティ（♠A）、よろめき（♥Q）、正J / 裏J
- same2 ルール（2周目以降、全員同スートかつ役札なしのとき J もしくは 2 が逆転勝ち）
- 配点：基本点 = 宣言 - 12、ナポ ±2B / 副官 ±B / 連合各 ∓B、一人立ち ±4B、全取り（20宣言以外）でナポ郡負け
- 捨て札の絵札は連合軍に算入（公開）
- 配り直し（全員パス時）

#### API
- `Game::new` / `Game::with_first_bidder` / `Game::apply` / `Game::legal_actions`
- `Game::observation(player)` で情報秘匿付きビュー
- `Game::action_log` で全行動履歴
- `Game::replay` / `Game::step_iter` で局のリプレイ
- `Match` 型で複数局のセッション管理（累積スコア、ビッダー回転、各局の決定論的 seed）
- `napo_core::SCHEMA_VERSION` で永続化フォーマット版

#### Feature flags
- `serde`：`Serialize` / `Deserialize` の派生（`Game` / `Match` 全状態の JSON ラウンドトリップ可）

#### 開発インフラ
- mise によるツール管理（rust stable, prek）とタスクランナー
- prek （pre-commit 互換）の `.pre-commit-config.yaml`
- GitHub Actions CI（fmt / clippy / test、`-D warnings`）
- README、rustdoc、ライセンス（MIT）

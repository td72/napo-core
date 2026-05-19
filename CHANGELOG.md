# Changelog

このプロジェクトの全ての変更を記録する。フォーマットは [Keep a Changelog](https://keepachangelog.com/ja/1.1.0/) に従い、
バージョニングは [Semantic Versioning](https://semver.org/lang/ja/) に従う。

## [Unreleased]

(no changes since 0.3.0)

## [0.3.0] - 2026-05-19

### Added

- `Game::skip_bidding(declarer, bid)` / `Match::skip_bidding(...)`: Bidding phase を
  スキップして指定 declarer + bid で DeclareAdjutant phase に直接遷移する API。
  チャット相談 → host が立ちを決める manual bidding モード(napo-online 側)向け。
  バリデーション: 現 phase が Bidding、declarer < num_players、bid.tricks が
  rules.min..=max 範囲。action_log には記録されないので replay 再現はできない
  (Match 自体の serde snapshot で復元する想定)。
- `Error::InvalidAction(String)`: skip_bidding 等の meta 操作の汎用エラー variant。

## [0.2.1] - 2026-05-08

### Fixed

- ノートランプ + 全員 lead suit の trick に ♥Q (yoromeki) が混じると、
  mighty が居なくても yoromeki が役札判定されて same2 が発動しないバグを修正。
  yoromeki は mighty と同 trick に居るときだけ役札的に振る舞う札なので、
  単一カードしか見ない `trick::is_yakufuda` からは外し、純粋に mighty / 正J / 裏J
  のみが役札判定に残るようにした。
  (`winner` の same2 ブロックは mighty が居るときには到達しないため、
  yoromeki を役札扱いする経路は構造的に不要。)

## [0.2.0] - 2026-05-07

### Fixed

- マスト・フォロー判定を **常に lead カードの表面スート** で行うよう統一(#1)。
  従来は裏J/正Jを切り札スート扱いしていたため、
  - lead = 通常のトランプ ♦ で ♥J(裏J) が follow できてしまう
  - 裏J/正J が lead すると lead suit がトランプスートに補正される

  という二重のバグが発生していた。修正後は:
  - `Game::is_playable` は `card.suit == lead_card.suit` で判定
  - `trick::lead_suit` は常に `played[0].card.suit` を返す

  なお裏J/正Jの **勝敗強度** (`trump_strength`)は据え置きで、切り札最強2枚扱いは維持。
- 同2(same2)ルールから J の特別勝ち分岐を削除(#2)。
  従来 `trick::winner` は same2 条件下で J を 2 より先に勝者扱いしていたが、
  仕様上 same2 が逆転勝ちさせるのは **2 のみ**。J は通常のランク比較で勝敗が決まる。
  - all_lead + 役札なし + 2 あり → ♦2 などが逆転勝ち
  - 同条件で 2 がない場合 → 最高ランクが通常通り勝つ(same2 は何も発動しない)

### Changed (breaking)

- `trick::lead_suit` のシグネチャを `(played, trump, rules)` →
  `(played)` に簡素化(public API)。ダウンストリーム(napo-online 等)が直接呼んでいた
  場合は引数を削るだけで済む。

## [0.1.2] - 2026-05-06

### Fixed

- `Game::observation` が `Phase::Finished` のとき declarer / bid / adjutant_card /
  adjutant_player / tricks を返さず、すべて None / 空 Vec を返していた。
  局終了後の UI で declarer 情報を取り出せず終局スコアボードが描画できない
  問題があったため、Phase::Finished からこれらを公開するよう修正した。
  - declarer: 公開
  - adjutant_card: declarer のみ閲覧可、ただし adjutant_player が確定していたら
    (副官公開済み)他プレイヤーにも閲覧可
  - completed tricks: そのまま公開

## [0.1.1] - 2026-05-06

### Added

- `Game::abandon()` で進行中の局を強制終了(scores=全0、`Phase::Finished` に遷移)。
  Bidding/DeclareAdjutant 中など未確定の値は placeholder で埋まり、
  `Game::was_abandoned()` で判定できる。
- `Match::abandon_current_hand()`(`Game::abandon` のショートカット)。
- 上記 4 ユニットテスト(Bidding 中 / Playing 中 / 二重 abandon / Match 経由)。

### Notes

- 内部 `Game` 構造体に隠しフィールド `abandoned: bool` (#[serde(default)]) を追加。
  既存 JSON は false で読み込まれ、シリアライズ後方互換は保たれる。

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
- `Match` 型（`match_set` モジュール）で複数局のセッション管理（累積スコア、ビッダー回転、各局の決定論的 seed）
- `napo_core::SCHEMA_VERSION` で永続化フォーマット版
- 型付きエラー `Error` (thiserror) と `Result<T>` 型エイリアス
- `Card` / `Suit` / `Rank` に `FromStr` 実装（Unicode記号 / 1文字略号 / 英語 / 区切り対応）
- 主要型の `Send + Sync` をコンパイル時に保証する静的アサーション

#### Feature flags
- `serde`：`Serialize` / `Deserialize` の派生（`Game` / `Match` 全状態の JSON ラウンドトリップ可）

#### サンプル
- `examples/random_self_play` : ランダム戦略で1局打ち切り
- `examples/match_session` : 5局セッションの累積スコア
- `examples/replay_dump` : action_log の JSON ラウンドトリップ + リプレイ一致確認

#### 開発インフラ
- mise によるツール管理（rust stable, prek）とタスクランナー
- prek（pre-commit 互換）の `.pre-commit-config.yaml`
- GitHub Actions CI（fmt / clippy / test、`-D warnings`）
- README / rustdoc / `Cargo.toml` メタ情報 / MIT ライセンス

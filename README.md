# napo-core

5人制ナポレオン（トランプゲーム）のコアロジックを実装する Rust ライブラリ。
オンライン対戦サーバ・機械学習シミュレータの共通基盤として使うことを想定して設計されている。

## 設計指針

- **決定論的**: 同じ `(Rules, seed, Action 列)` から同一の局面・スコアが完全に再現される。
- **アクション駆動 API**: チェスエンジン風に `legal_actions()` → `apply(action)` のループで進行。不正手は legal リストから除外することで型レベルに排除する。
- **情報秘匿対応**: `Game::observation(player)` でプレイヤー視点のビューを取り出せる（自分の手札・公開済み履歴のみ）。
- **完全な履歴保持**: `Game::action_log()` で全 Action 履歴、`Phase::Finished` で終局時の trick 一覧・宣言・副官情報を保持。`feature = "serde"` で全状態を JSON 永続化可能。

## 採用ローカルルール

- 5人固定 / 52枚（ジョーカーなし）/ 各10枚 + 場札2枚
- 宣言 13〜20、ノートランプあり、同枚数はスート強さでタイブレーク
- 全員パスで配り直し
- 副官: 任意のカード指定可（自己副官 OK）。指名カードがプレイされた瞬間に発覚
- 場札交換: 2枚を非公開で捨てる。**ただし絵札は公開され、連合軍に算入される**
- 絵札 = A, K, Q, J, **10**（5ランク × 4スート = 20枚）

### 特殊カード

| カード | 役 | 効果 |
|---|---|---|
| ♠A | マイティ | 常時最強 |
| ♥Q | よろめき | マイティと同トリックの場合のみマイティに勝つ |
| 切り札のJ | 正J | 切り札の最強カード扱い |
| 切り札と同色他スートのJ | 裏J | 切り札の2番目の強さ |

ノートランプ時は正J・裏Jの概念は無効。マイティ・よろめきは機能継続。

### same2

2周目以降のトリックで、**全員がリードスートを出し**、かつ **役札（マイティ・正J・裏J・よろめき）が1枚も登場しない**場合：

- そのトリックに普通の J があれば → J が勝つ
- J もなければ → 2 が勝つ（A, K, Q, 10 を逆転）

### 配点（基本点 B = 宣言 - 12、ゼロサム）

| 結果 | ナポ | 副官 | 連合各 |
|---|---|---|---|
| ナポ側勝利（副官あり） | +2B | +B | -B |
| 連合側勝利（副官あり） | -2B | -B | +B |
| 一人立ちナポ側勝利 | +4B | -- | -B |
| 一人立ち連合側勝利 | -4B | -- | +B |
| 全取り（20宣言以外）でナポ郡負け | 連合側勝利と同じ | | |

## クイックスタート

```rust
use napo_core::card::{Card, Rank, Suit};
use napo_core::{Action, Bid, Game, Rules, Trump};

let mut game = Game::new(Rules::default(), 42);

// ビッドフェーズ
game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade)))).unwrap();
for _ in 0..4 { game.apply(Action::Pass).unwrap(); }

// 副官指定
game.apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace))).unwrap();

// 場札交換 → プレイ
while !game.is_finished() {
    let actions = game.legal_actions();
    game.apply(actions[0].clone()).unwrap();
}

let scores = game.scores().unwrap();
assert_eq!(scores.iter().sum::<i32>(), 0);
```

## 主な公開 API

### `Game`（1局）

| 型 / 関数 | 役割 |
|---|---|
| `Game::new(rules, seed)` | ゲーム開始（最初のビッダー = seat 0） |
| `Game::with_first_bidder(rules, seed, seat)` | 最初のビッダー指定でゲーム開始 |
| `Game::replay(rules, seed, actions)` | Action 列から局を再構築 |
| `Game::step_iter(rules, seed, actions)` | 1手ずつ (snapshot, action) を返す Iterator（リプレイUI用） |
| `Game::legal_actions()` | 現在のフェーズで適法な Action 一覧 |
| `Game::apply(action)` | Action を1つ適用 |
| `Game::observation(player)` | 指定プレイヤー視点のビュー（情報秘匿あり） |
| `Game::action_log()` | これまでの全 Action 履歴 |
| `Game::phase()` | 現在のフェーズ |
| `Game::scores()` | 終局後のプレイヤー別スコア |
| `Game::schema_version()` | 永続化フォーマットのスキーマバージョン |

### `Match`（複数局のセッション）

| 型 / 関数 | 役割 |
|---|---|
| `Match::new(rules, base_seed)` | セッション開始（累積スコア = 0） |
| `Match::current_hand_mut()` | 進行中の局を操作（`apply` 等） |
| `Match::start_next_hand()` | 終了した局のスコアを累積し、次の局を開始（最初のビッダーは1ずつ回転） |
| `Match::cumulative_scores()` | プレイヤー別の累積スコア |
| `Match::completed_hands()` | 過去のすべての完了局（リプレイ可能） |

### スキーマバージョン

`napo_core::SCHEMA_VERSION` 定数で公開。`Game` / `Match` の serde フィールドに同梱され、
古い JSON を読むときの互換チェックに使える（破壊的変更時に bump）。

### エラー型

`apply` などの戻り値は `napo_core::Result<T>` (= `Result<T, Error>`) で、`Error` は thiserror の enum。
バリアント例：

```rust
use napo_core::Error;
match game.apply(action) {
    Err(Error::IllegalBid(b)) => /* 不正な宣言 */ unreachable!(),
    Err(Error::MustFollowSuit) => /* マスト・フォロー違反 */ unreachable!(),
    Err(Error::GameFinished) => /* 終局済み */ unreachable!(),
    Err(_) => unreachable!(),
    Ok(()) => {}
}
```

### カード文字列パース

`Card` / `Suit` / `Rank` は `FromStr` を実装：

```rust
use napo_core::card::Card;
let card: Card = "♠A".parse().unwrap();        // Unicode 記号
let card: Card = "SA".parse().unwrap();        // 1文字スート
let card: Card = "spade-ace".parse().unwrap(); // 区切り付き英語
```

## Feature flags

| feature | 説明 |
|---|---|
| `serde` | 公開型に `Serialize` / `Deserialize` を実装。`Game` 全体の JSON ラウンドトリップが可能 |

```toml
[dependencies]
napo-core = { version = "0.1", features = ["serde"] }
```

## 開発

ツール管理とタスクランナーは [mise](https://mise.jdx.dev) を使用する。

```bash
mise install        # rust / prek をインストール
mise trust          # 初回のみ mise.toml を信頼
mise tasks          # 利用可能なタスク一覧
```

### よく使うタスク

| コマンド | 内容 |
|---|---|
| `mise run test` | 全テスト実行（serde feature 含む） |
| `mise run fmt` | rustfmt 適用 |
| `mise run fmt:check` | フォーマット差分チェック |
| `mise run clippy` | clippy（`-D warnings`） |
| `mise run doc` / `doc:open` | rustdoc 生成 |
| `mise run ci` | CI と同じ検査（fmt:check + clippy + test） |
| `mise run hooks` | prek の commit / pre-push フックをインストール |

### pre-commit フック (prek)

[prek](https://github.com/j178/prek) は pre-commit 互換の Rust 実装。
`mise install` で rust と一緒に入るので、フックを有効化するだけで commit 時に fmt / clippy、push 時に test が走る:

```bash
mise run hooks
```

`.pre-commit-config.yaml` は pre-commit と同形式で共有可能。

### サンプル

`examples/` にアプリ着手用のテンプレートがある:

```bash
cargo run --example random_self_play              # ランダム戦略で1局打ち切り
cargo run --example match_session                 # 5局のセッション
cargo run --example replay_dump --features serde  # action_log を JSON で書き出し → リプレイで一致確認
```

### CI

GitHub Actions で fmt / clippy / test の3ジョブが PR と main への push で実行される
（`.github/workflows/ci.yml`）。

## ライセンス

MIT — 詳細は `LICENSE` を参照。

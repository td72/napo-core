//! # napo-core
//!
//! 5人制ナポレオン（トランプゲーム）のコアロジックを実装するライブラリ。
//! オンライン対戦サーバ・ML シミュレータの共通基盤として使うことを想定し、
//! **決定論的（同じ seed と Action 列で完全再現）** かつ
//! **アクション駆動API**（`legal_actions()` → `apply(action)`）で設計されている。
//!
//! ## クイックスタート
//!
//! ```no_run
//! use napo_core::{Action, Bid, Game, Rules, Trump};
//! use napo_core::card::{Card, Rank, Suit};
//!
//! let mut game = Game::new(Rules::default(), 42);
//! game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade)))).unwrap();
//! for _ in 0..4 { game.apply(Action::Pass).unwrap(); }
//! game.apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace))).unwrap();
//!
//! while !game.is_finished() {
//!     let action = game.legal_actions()[0].clone();
//!     game.apply(action).unwrap();
//! }
//! ```
//!
//! ## モジュール構成
//!
//! - [`card`] : カード・スート・ランク（[`Card`] / [`Suit`] / [`Rank`]、`FromStr` 対応）
//! - [`deck`] : 52枚デッキ + シード可シャッフル
//! - [`rules`] : ルールパラメータ（[`Rules`]）
//! - [`bid`] : 宣言（[`Bid`] / [`Trump`]）
//! - [`trick`] : トリック勝者判定
//! - [`action`] : プレイヤー行動（[`Action`]）
//! - [`state`] : ゲームフェーズ（[`Phase`]）
//! - [`score`] : 配点
//! - [`game`] : 1局の公開API（[`Game`] / [`Observation`]）
//! - [`match_set`] : 複数局のセッション（[`Match`]）
//! - [`error`] : 型付きエラー（[`Error`] / [`Result`]）
//!
//! ## Feature flags
//!
//! - `serde` : 公開型に `Serialize`/`Deserialize` を実装。[`Game`] / [`Match`] 全体の JSON ラウンドトリップが可能。

pub mod action;
pub mod bid;
pub mod card;
pub mod deck;
pub mod error;
pub mod game;
pub mod match_set;
pub mod rules;
pub mod score;
pub mod state;
pub mod trick;

/// 永続化フォーマットのスキーマバージョン。`Game` / `Match` 等に埋め込まれ、
/// 古い JSON を読むときの互換チェックに使う。破壊的変更時に bump する。
pub const SCHEMA_VERSION: u32 = 1;

pub use action::Action;
pub use bid::{Bid, Trump};
pub use card::{Card, Rank, Suit};
pub use error::{Error, Result};
pub use game::{Game, Observation};
pub use match_set::Match;
pub use rules::Rules;
pub use state::Phase;

#[cfg(test)]
mod send_sync_assertions {
    /// 主要型がスレッド境界を越えられることをコンパイル時に保証する。
    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_are_send_sync() {
        assert_send_sync::<super::Game>();
        assert_send_sync::<super::Match>();
        assert_send_sync::<super::Observation>();
        assert_send_sync::<super::Action>();
        assert_send_sync::<super::Rules>();
        assert_send_sync::<super::Phase>();
        assert_send_sync::<super::Error>();
    }
}

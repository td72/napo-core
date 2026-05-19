use crate::action::Action;
use crate::bid::Bid;
use crate::card::Card;

/// napo-core が返すエラー。`Game::apply` 等の戻り型 `Result<_, Error>` で利用。
#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("invalid rules: {0}")]
    InvalidRules(String),

    #[error("game already finished")]
    GameFinished,

    #[error("expected {expected} action, got {actual:?}")]
    UnexpectedAction {
        expected: &'static str,
        actual: Action,
    },

    #[error("illegal bid: tricks={} trump={:?}", .0.tricks, .0.trump)]
    IllegalBid(Bid),

    #[error("bid must exceed current bid")]
    BidNotHighEnough,

    #[error("must discard exactly {expected} cards (got {actual})")]
    WrongDiscardSize { expected: usize, actual: usize },

    #[error("declarer does not hold {0}")]
    DeclarerDoesNotHold(Card),

    #[error("duplicate cards in discard")]
    DuplicateDiscard,

    #[error("player {player} does not hold {card}")]
    PlayerDoesNotHold { player: usize, card: Card },

    #[error("must follow lead suit")]
    MustFollowSuit,

    #[error("current hand is not finished")]
    CurrentHandNotFinished,

    /// 想定外の状態で呼ばれた meta 操作(skip_bidding 等)に使う汎用エラー。
    #[error("invalid action: {0}")]
    InvalidAction(String),
}

/// `napo_core` の標準 Result 型。
pub type Result<T> = std::result::Result<T, Error>;

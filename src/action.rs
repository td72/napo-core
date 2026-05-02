use crate::bid::Bid;
use crate::card::Card;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Action {
    Bid(Bid),
    Pass,
    DeclareAdjutant(Card),
    /// Picks up the widow and discards `discard` (length must equal widow_size).
    ExchangeWidow {
        discard: Vec<Card>,
    },
    PlayCard(Card),
}

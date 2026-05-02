use crate::bid::Bid;
use crate::card::Card;
use crate::trick::PlayedCard;

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CompletedTrick {
    pub plays: Vec<PlayedCard>,
    pub winner: usize,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Phase {
    Bidding {
        current_bid: Option<(usize, Bid)>,
        passed: Vec<bool>,
        next: usize,
    },
    DeclareAdjutant {
        declarer: usize,
        bid: Bid,
    },
    WidowExchange {
        declarer: usize,
        bid: Bid,
        adjutant_card: Card,
    },
    Playing {
        declarer: usize,
        bid: Bid,
        adjutant_card: Card,
        adjutant_player: Option<usize>,
        next: usize,
        current_trick: Vec<PlayedCard>,
        completed: Vec<CompletedTrick>,
    },
    Finished {
        scores: Vec<i32>,
    },
}

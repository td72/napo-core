use crate::bid::Bid;
use crate::card::Card;
use crate::trick::PlayedCard;

/// 完了したトリック（5プレイ + 勝者）。
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CompletedTrick {
    pub plays: Vec<PlayedCard>,
    pub winner: usize,
}

/// ゲームの進行フェーズ。状態機械の各ノード。
///
/// 進行: `Bidding` → `DeclareAdjutant` → `WidowExchange` → `Playing` → `Finished`。
/// Bidding で全員パスなら配り直しで `Bidding` に戻る。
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
        declarer: usize,
        bid: Bid,
        adjutant_card: Card,
        adjutant_player: Option<usize>,
        tricks: Vec<CompletedTrick>,
    },
}

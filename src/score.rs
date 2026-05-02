use crate::bid::Bid;
use crate::state::CompletedTrick;

/// Number of face cards (J, Q, K, A) won across all the given tricks by the given players.
pub fn face_cards_taken(tricks: &[CompletedTrick], players: &[usize]) -> u8 {
    let mut count = 0u8;
    for t in tricks {
        if !players.contains(&t.winner) {
            continue;
        }
        for p in &t.plays {
            if p.card.is_face() {
                count += 1;
            }
        }
    }
    count
}

/// Total face cards in the deck (A, K, Q, J across all 4 suits).
pub const TOTAL_FACE_CARDS: u8 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Outcome {
    NapoSide,
    AlliedSide,
}

/// Compute the per-player scores for a finished hand.
///
/// `num_players` is taken from rules. `declarer` is the napoleon's seat index;
/// `adjutant_player` is `None` for one-man napoleon (self-adjutant). The
/// adjutant_player should reflect *who held* the adjutant card after all plays
/// (which is the player who actually played the named card, or the declarer
/// if the declarer held it themselves).
pub fn settle(
    num_players: usize,
    declarer: usize,
    adjutant_player: Option<usize>,
    bid: Bid,
    tricks: &[CompletedTrick],
) -> Vec<i32> {
    let one_man = adjutant_player.is_none() || adjutant_player == Some(declarer);
    let napo_side: Vec<usize> = if one_man {
        vec![declarer]
    } else {
        vec![declarer, adjutant_player.unwrap()]
    };

    let napo_face = face_cards_taken(tricks, &napo_side);
    let napo_won_all = napo_face == TOTAL_FACE_CARDS;
    let bid_was_for_all = bid.tricks >= 20;

    // ナポ側が勝つ条件: 宣言枚数以上を獲得。ただし全取り(20宣言以外で20)はナポ側負けに上書き。
    let met_bid = napo_face >= bid.tricks;
    let napo_wins = met_bid && (!napo_won_all || bid_was_for_all);

    let base = (bid.tricks as i32) - 12;
    let mut scores = vec![0i32; num_players];

    if one_man {
        // 一人立ち: ナポ ±4B、他 ±B
        let sign = if napo_wins { 1 } else { -1 };
        for (p, score) in scores.iter_mut().enumerate() {
            *score = if p == declarer {
                4 * base * sign
            } else {
                -base * sign
            };
        }
    } else {
        // 副官あり: ナポ ±2B、副官 ±B、連合各 ∓B
        let adj = adjutant_player.unwrap();
        let sign = if napo_wins { 1 } else { -1 };
        for (p, score) in scores.iter_mut().enumerate() {
            *score = if p == declarer {
                2 * base * sign
            } else if p == adj {
                base * sign
            } else {
                -base * sign
            };
        }
    }

    scores
}

/// Convenience: which side won, given a finished hand.
pub fn outcome(
    declarer: usize,
    adjutant_player: Option<usize>,
    bid: Bid,
    tricks: &[CompletedTrick],
) -> Outcome {
    let one_man = adjutant_player.is_none() || adjutant_player == Some(declarer);
    let napo_side: Vec<usize> = if one_man {
        vec![declarer]
    } else {
        vec![declarer, adjutant_player.unwrap()]
    };
    let napo_face = face_cards_taken(tricks, &napo_side);
    let napo_won_all = napo_face == TOTAL_FACE_CARDS;
    let bid_was_for_all = bid.tricks >= 20;
    let met_bid = napo_face >= bid.tricks;
    let napo_wins = met_bid && (!napo_won_all || bid_was_for_all);
    if napo_wins {
        Outcome::NapoSide
    } else {
        Outcome::AlliedSide
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bid::Trump;
    use crate::card::{Card, Rank, Suit};
    use crate::trick::PlayedCard;

    fn trick(winner: usize, cards: &[Card]) -> CompletedTrick {
        CompletedTrick {
            plays: cards
                .iter()
                .enumerate()
                .map(|(i, c)| PlayedCard {
                    player: i,
                    card: *c,
                })
                .collect(),
            winner,
        }
    }

    fn filler() -> Card {
        Card::new(Suit::Club, Rank::Two)
    }

    fn trick_with_face(winner: usize, face: Card) -> CompletedTrick {
        // 1 face card + 4 non-face fillers, all to winner
        trick(winner, &[face, filler(), filler(), filler(), filler()])
    }

    #[test]
    fn zero_sum_with_adjutant_napo_wins() {
        let bid = Bid::new(13, Trump::Suit(Suit::Spade));
        let mut tricks = Vec::new();
        let face_ranks = [Rank::Ten, Rank::Jack, Rank::Queen, Rank::King, Rank::Ace];
        let mut faces_added = 0;
        for &suit in &[Suit::Spade, Suit::Heart, Suit::Diamond, Suit::Club] {
            for &rank in &face_ranks {
                if faces_added >= 13 {
                    break;
                }
                tricks.push(trick_with_face(0, Card::new(suit, rank)));
                faces_added += 1;
            }
        }
        let scores = settle(5, 0, Some(1), bid, &tricks);
        assert_eq!(scores.iter().sum::<i32>(), 0);
        assert_eq!(scores[0], 2);
        assert_eq!(scores[1], 1);
        for &s in &scores[2..] {
            assert_eq!(s, -1);
        }
    }

    #[test]
    fn one_man_napo_loses() {
        let bid = Bid::new(13, Trump::Suit(Suit::Spade));
        // No face cards taken by napo
        let face_card = Card::new(Suit::Spade, Rank::Ace);
        let tricks: Vec<_> = (0..1).map(|_| trick(2, &[face_card; 5])).collect();
        let scores = settle(5, 0, None, bid, &tricks);
        assert_eq!(scores.iter().sum::<i32>(), 0);
        assert_eq!(scores[0], -4);
        for &s in &scores[1..] {
            assert_eq!(s, 1);
        }
    }

    #[test]
    fn full_sweep_without_20_bid_is_napo_loss() {
        let bid = Bid::new(13, Trump::Suit(Suit::Spade));
        let face_ranks = [Rank::Ten, Rank::Jack, Rank::Queen, Rank::King, Rank::Ace];
        let mut tricks = Vec::new();
        for &suit in &[Suit::Spade, Suit::Heart, Suit::Diamond, Suit::Club] {
            for &rank in &face_ranks {
                tricks.push(trick_with_face(0, Card::new(suit, rank)));
            }
        }
        let scores = settle(5, 0, Some(1), bid, &tricks);
        assert_eq!(scores.iter().sum::<i32>(), 0);
        assert_eq!(scores[0], -2);
        assert_eq!(scores[1], -1);
    }
}

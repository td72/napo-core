use crate::bid::Trump;
use crate::card::{Card, Rank, Suit};
use crate::rules::Rules;

/// 1プレイの記録（誰がどのカードを出したか）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayedCard {
    pub player: usize,
    pub card: Card,
}

pub fn seijack(trump: Trump) -> Option<Card> {
    trump.as_suit().map(|s| Card::new(s, Rank::Jack))
}

pub fn urajack(trump: Trump) -> Option<Card> {
    trump
        .as_suit()
        .map(|s| Card::new(s.same_color_partner(), Rank::Jack))
}

pub fn is_trump_card(card: Card, trump: Trump) -> bool {
    match trump {
        Trump::Suit(s) => card.suit == s || Some(card) == urajack(trump),
        Trump::NoTrump => false,
    }
}

pub fn is_yakufuda(card: Card, trump: Trump, rules: &Rules) -> bool {
    if card.is_mighty() {
        return true;
    }
    if rules.yoromeki && card.is_yoromeki() {
        return true;
    }
    if rules.seijack_urajack {
        if Some(card) == seijack(trump) {
            return true;
        }
        if Some(card) == urajack(trump) {
            return true;
        }
    }
    false
}

/// Lead suit considering seijack/urajack: when a special-J leads, the lead suit is the trump suit.
pub fn lead_suit(played: &[PlayedCard], trump: Trump, rules: &Rules) -> Suit {
    let first = played[0].card;
    if rules.seijack_urajack
        && (Some(first) == seijack(trump) || Some(first) == urajack(trump))
        && let Some(s) = trump.as_suit()
    {
        return s;
    }
    first.suit
}

/// Strength of a trump-acting card (higher wins). Mighty / yoromeki are handled separately.
fn trump_strength(card: Card, trump: Trump, rules: &Rules) -> Option<u32> {
    if rules.seijack_urajack {
        if Some(card) == seijack(trump) {
            return Some(10_000);
        }
        if Some(card) == urajack(trump) {
            return Some(9_000);
        }
    }
    match trump {
        Trump::Suit(s) if card.suit == s => Some(card.rank as u32),
        _ => None,
    }
}

pub fn winner(played: &[PlayedCard], trump: Trump, trick_index: usize, rules: &Rules) -> usize {
    assert!(!played.is_empty(), "trick has no plays");
    let lead = lead_suit(played, trump, rules);

    let mighty_pos = played.iter().position(|p| p.card.is_mighty());
    let yoromeki_pos = if rules.yoromeki {
        played.iter().position(|p| p.card.is_yoromeki())
    } else {
        None
    };

    if let (Some(_), Some(yi)) = (mighty_pos, yoromeki_pos) {
        return played[yi].player;
    }
    if let Some(mi) = mighty_pos {
        return played[mi].player;
    }

    if rules.same2 && trick_index >= 1 {
        let all_lead = played.iter().all(|p| p.card.suit == lead);
        let any_yakufuda = played.iter().any(|p| is_yakufuda(p.card, trump, rules));
        if all_lead && !any_yakufuda {
            if let Some(j) = played.iter().find(|p| p.card.rank == Rank::Jack) {
                return j.player;
            }
            if let Some(t) = played.iter().find(|p| p.card.rank == Rank::Two) {
                return t.player;
            }
        }
    }

    let best_trump = played
        .iter()
        .filter_map(|p| trump_strength(p.card, trump, rules).map(|s| (s, p.player)))
        .max_by_key(|&(s, _)| s);
    if let Some((_, player)) = best_trump {
        return player;
    }

    played
        .iter()
        .filter(|p| p.card.suit == lead)
        .max_by_key(|p| p.card.rank as u8)
        .map(|p| p.player)
        .unwrap_or(played[0].player)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trick(cards: &[(usize, Card)]) -> Vec<PlayedCard> {
        cards
            .iter()
            .map(|&(p, c)| PlayedCard { player: p, card: c })
            .collect()
    }

    #[test]
    fn mighty_wins_alone() {
        let r = Rules::default();
        let t = trick(&[
            (0, Card::new(Suit::Heart, Rank::King)),
            (1, Card::mighty()),
            (2, Card::new(Suit::Heart, Rank::Three)),
            (3, Card::new(Suit::Heart, Rank::Five)),
            (4, Card::new(Suit::Heart, Rank::Seven)),
        ]);
        assert_eq!(winner(&t, Trump::Suit(Suit::Spade), 0, &r), 1);
    }

    #[test]
    fn yoromeki_beats_mighty_same_trick() {
        let r = Rules::default();
        let t = trick(&[
            (0, Card::new(Suit::Heart, Rank::King)),
            (1, Card::mighty()),
            (2, Card::yoromeki()),
            (3, Card::new(Suit::Heart, Rank::Three)),
            (4, Card::new(Suit::Heart, Rank::Five)),
        ]);
        assert_eq!(winner(&t, Trump::Suit(Suit::Spade), 0, &r), 2);
    }

    #[test]
    fn seijack_beats_trump_ace() {
        let r = Rules::default();
        // trump = club, seijack = ♣J, urajack = ♠J
        let t = trick(&[
            (0, Card::new(Suit::Club, Rank::Ace)),
            (1, Card::new(Suit::Club, Rank::Jack)),
            (2, Card::new(Suit::Club, Rank::King)),
            (3, Card::new(Suit::Club, Rank::Two)),
            (4, Card::new(Suit::Club, Rank::Five)),
        ]);
        assert_eq!(winner(&t, Trump::Suit(Suit::Club), 0, &r), 1);
    }

    #[test]
    fn urajack_beats_trump_ace_below_seijack() {
        let r = Rules::default();
        // trump = club, urajack = ♠J. lead is club.
        // ♠J is the same-color partner J, acts as a trump card.
        let t = trick(&[
            (0, Card::new(Suit::Club, Rank::Ace)),
            (1, Card::new(Suit::Spade, Rank::Jack)),
            (2, Card::new(Suit::Club, Rank::King)),
            (3, Card::new(Suit::Heart, Rank::Two)),
            (4, Card::new(Suit::Club, Rank::Five)),
        ]);
        assert_eq!(winner(&t, Trump::Suit(Suit::Club), 0, &r), 1);
    }

    #[test]
    fn same2_2_wins_when_no_yakufuda() {
        let r = Rules::default();
        // trump = club, lead = diamond. No mighty/yoromeki/seijack/urajack.
        // All diamond, no J, has 2 → 2 wins.
        let t = trick(&[
            (0, Card::new(Suit::Diamond, Rank::Ace)),
            (1, Card::new(Suit::Diamond, Rank::King)),
            (2, Card::new(Suit::Diamond, Rank::Two)),
            (3, Card::new(Suit::Diamond, Rank::Ten)),
            (4, Card::new(Suit::Diamond, Rank::Nine)),
        ]);
        assert_eq!(winner(&t, Trump::Suit(Suit::Club), 1, &r), 2);
    }

    #[test]
    fn same2_disabled_on_first_trick() {
        let r = Rules::default();
        let t = trick(&[
            (0, Card::new(Suit::Diamond, Rank::Ace)),
            (1, Card::new(Suit::Diamond, Rank::King)),
            (2, Card::new(Suit::Diamond, Rank::Two)),
            (3, Card::new(Suit::Diamond, Rank::Ten)),
            (4, Card::new(Suit::Diamond, Rank::Nine)),
        ]);
        // 1st trick → ♦A wins normally
        assert_eq!(winner(&t, Trump::Suit(Suit::Club), 0, &r), 0);
    }

    #[test]
    fn same2_jack_beats_2() {
        let r = Rules::default();
        // trump = club, lead = diamond. ♦J is not seijack/urajack so not yakufuda.
        let t = trick(&[
            (0, Card::new(Suit::Diamond, Rank::Ace)),
            (1, Card::new(Suit::Diamond, Rank::Jack)),
            (2, Card::new(Suit::Diamond, Rank::Two)),
            (3, Card::new(Suit::Diamond, Rank::Ten)),
            (4, Card::new(Suit::Diamond, Rank::Nine)),
        ]);
        assert_eq!(winner(&t, Trump::Suit(Suit::Club), 1, &r), 1);
    }

    #[test]
    fn same2_disabled_when_off_suit_present() {
        let r = Rules::default();
        let t = trick(&[
            (0, Card::new(Suit::Diamond, Rank::Ace)),
            (1, Card::new(Suit::Heart, Rank::King)),
            (2, Card::new(Suit::Diamond, Rank::Two)),
            (3, Card::new(Suit::Diamond, Rank::Ten)),
            (4, Card::new(Suit::Diamond, Rank::Nine)),
        ]);
        // not all same suit → ♦A wins normally
        assert_eq!(winner(&t, Trump::Suit(Suit::Club), 1, &r), 0);
    }

    #[test]
    fn no_trump_lead_suit_wins() {
        let r = Rules::default();
        let t = trick(&[
            (0, Card::new(Suit::Diamond, Rank::Three)),
            (1, Card::new(Suit::Diamond, Rank::Ace)),
            (2, Card::new(Suit::Heart, Rank::Ace)),
            (3, Card::new(Suit::Club, Rank::Ace)),
            (4, Card::new(Suit::Diamond, Rank::King)),
        ]);
        assert_eq!(winner(&t, Trump::NoTrump, 0, &r), 1);
    }

    #[test]
    fn no_trump_jacks_are_normal() {
        let r = Rules::default();
        // No-trump: J has no special status
        let t = trick(&[
            (0, Card::new(Suit::Diamond, Rank::King)),
            (1, Card::new(Suit::Diamond, Rank::Jack)),
            (2, Card::new(Suit::Spade, Rank::Jack)),
            (3, Card::new(Suit::Heart, Rank::Two)),
            (4, Card::new(Suit::Diamond, Rank::Ace)),
        ]);
        assert_eq!(winner(&t, Trump::NoTrump, 0, &r), 4);
    }

    #[test]
    fn no_trump_mighty_still_wins() {
        let r = Rules::default();
        let t = trick(&[
            (0, Card::new(Suit::Heart, Rank::King)),
            (1, Card::mighty()),
            (2, Card::new(Suit::Heart, Rank::Three)),
            (3, Card::new(Suit::Heart, Rank::Five)),
            (4, Card::new(Suit::Heart, Rank::Seven)),
        ]);
        assert_eq!(winner(&t, Trump::NoTrump, 0, &r), 1);
    }
}

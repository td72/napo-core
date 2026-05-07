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

/// 役札 (yakufuda) 判定。
///
/// yoromeki(♥Q)は **mighty と同 trick に居るときだけ役札的に振る舞う** 札なので
/// 単体では役札ではない。本関数は単一カードのみを受け取るため yoromeki は含めない。
/// 唯一の呼び出し元である `winner()` の same2 ブロックは mighty が trick に居れば
/// その前段で mighty 勝ちを返してしまうため、ここで yoromeki を役札扱いする必要はない。
pub fn is_yakufuda(card: Card, trump: Trump, rules: &Rules) -> bool {
    if card.is_mighty() {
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

/// リードスートは **常に lead カードの表面スート**。
/// 裏J/正Jが lead してもその face suit (♥/♣など) を返す。
/// must-follow は表面スート判定で統一される(切り札としての強度は `trump_strength` 側で別途管理)。
pub fn lead_suit(played: &[PlayedCard]) -> Suit {
    played[0].card.suit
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
    let lead = lead_suit(played);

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
        if all_lead
            && !any_yakufuda
            && let Some(t) = played.iter().find(|p| p.card.rank == Rank::Two)
        {
            return t.player;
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
    fn same2_two_wins_even_with_jack_present() {
        let r = Rules::default();
        // trump = club, lead = diamond. ♦J は seijack/urajack ではないので yakufuda 扱いにならない。
        // J は同2 では何の特別扱いも受けず、2 が逆転勝ちする。
        let t = trick(&[
            (0, Card::new(Suit::Diamond, Rank::Ace)),
            (1, Card::new(Suit::Diamond, Rank::Jack)),
            (2, Card::new(Suit::Diamond, Rank::Two)),
            (3, Card::new(Suit::Diamond, Rank::Ten)),
            (4, Card::new(Suit::Diamond, Rank::Nine)),
        ]);
        assert_eq!(winner(&t, Trump::Suit(Suit::Club), 1, &r), 2);
    }

    #[test]
    fn same2_does_not_fire_without_two() {
        let r = Rules::default();
        // trump = club, lead = diamond, all-diamond, no yakufuda, no 2.
        // → 同2 は発動せず、通常通り最高ランクの ♦K が勝つ。
        let t = trick(&[
            (0, Card::new(Suit::Diamond, Rank::Five)),
            (1, Card::new(Suit::Diamond, Rank::Jack)),
            (2, Card::new(Suit::Diamond, Rank::Queen)),
            (3, Card::new(Suit::Diamond, Rank::Ten)),
            (4, Card::new(Suit::Diamond, Rank::King)),
        ]);
        assert_eq!(winner(&t, Trump::Suit(Suit::Club), 1, &r), 4);
    }

    /// ノートランプ・全員 lead suit・♥Q (yoromeki) は trick に居るが mighty は不在
    /// → yoromeki は単体では役札にならず、same2 が普通に発動して ♥2 が勝つ。
    /// (napo-online playtest 2026-05-08 の再現)
    #[test]
    fn same2_fires_in_no_trump_with_yoromeki_but_no_mighty() {
        let r = Rules::default();
        let t = trick(&[
            (0, Card::new(Suit::Heart, Rank::King)),
            (1, Card::new(Suit::Heart, Rank::Queen)), // yoromeki, ただし mighty 不在
            (2, Card::new(Suit::Heart, Rank::Two)),
            (3, Card::new(Suit::Heart, Rank::Jack)),
            (4, Card::new(Suit::Heart, Rank::Ten)),
        ]);
        assert_eq!(winner(&t, Trump::NoTrump, 1, &r), 2);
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

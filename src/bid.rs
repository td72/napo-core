use crate::card::Suit;
use crate::rules::Rules;

/// 切り札の選択。Suit のいずれか、またはノートランプ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Trump {
    Suit(Suit),
    NoTrump,
}

impl Trump {
    pub fn as_suit(self) -> Option<Suit> {
        match self {
            Trump::Suit(s) => Some(s),
            Trump::NoTrump => None,
        }
    }
}

/// 宣言（ビッド）。「切り札 X で Y 枚以上取る」という主張。
///
/// 強さの比較は `tricks` を主軸とし、同枚数なら `trump` のスート強さでタイブレーク
/// （[`Rules::suit_tiebreak_order`] 参照、ノートランプは最強扱い）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Bid {
    /// 宣言する獲得絵札枚数（13〜20）。
    pub tricks: u8,
    /// 切り札の選択。
    pub trump: Trump,
}

impl Bid {
    pub fn new(tricks: u8, trump: Trump) -> Self {
        Self { tricks, trump }
    }

    pub fn strength(self, rules: &Rules) -> u32 {
        let suit_strength = match self.trump {
            Trump::NoTrump => {
                if rules.no_trump_strongest {
                    rules.suit_tiebreak_order.len() as u32
                } else {
                    0
                }
            }
            Trump::Suit(s) => rules
                .suit_tiebreak_order
                .iter()
                .position(|&x| x == s)
                .expect("suit must appear in tiebreak order") as u32,
        };
        let bands = rules.suit_tiebreak_order.len() as u32 + 1;
        (self.tricks as u32) * bands + suit_strength
    }

    pub fn beats(self, other: Bid, rules: &Rules) -> bool {
        self.strength(rules) > other.strength(rules)
    }

    pub fn is_legal(self, rules: &Rules) -> bool {
        if self.tricks < rules.min_declared_tricks || self.tricks > rules.max_declared_tricks {
            return false;
        }
        if matches!(self.trump, Trump::NoTrump) && !rules.allow_no_trump {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn higher_tricks_beats_lower() {
        let r = Rules::default();
        let a = Bid::new(14, Trump::Suit(Suit::Club));
        let b = Bid::new(13, Trump::Suit(Suit::Spade));
        assert!(a.beats(b, &r));
    }

    #[test]
    fn same_tricks_suit_tiebreak() {
        let r = Rules::default();
        let club = Bid::new(13, Trump::Suit(Suit::Club));
        let spade = Bid::new(13, Trump::Suit(Suit::Spade));
        assert!(spade.beats(club, &r));
    }

    #[test]
    fn no_trump_beats_any_suit_at_same_tricks() {
        let r = Rules::default();
        let nt = Bid::new(13, Trump::NoTrump);
        let spade = Bid::new(13, Trump::Suit(Suit::Spade));
        assert!(nt.beats(spade, &r));
    }

    #[test]
    fn min_declared_is_13() {
        let r = Rules::default();
        assert!(!Bid::new(12, Trump::Suit(Suit::Spade)).is_legal(&r));
        assert!(Bid::new(13, Trump::Suit(Suit::Spade)).is_legal(&r));
        assert!(Bid::new(20, Trump::Suit(Suit::Spade)).is_legal(&r));
        assert!(!Bid::new(21, Trump::Suit(Suit::Spade)).is_legal(&r));
    }
}

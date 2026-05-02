use std::fmt;

/// トランプの4スート。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Suit {
    Club,
    Diamond,
    Heart,
    Spade,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Spade, Suit::Heart, Suit::Diamond, Suit::Club];

    pub fn is_red(self) -> bool {
        matches!(self, Suit::Heart | Suit::Diamond)
    }

    pub fn is_black(self) -> bool {
        !self.is_red()
    }

    pub fn same_color(self, other: Suit) -> bool {
        self.is_red() == other.is_red()
    }

    pub fn same_color_partner(self) -> Suit {
        match self {
            Suit::Spade => Suit::Club,
            Suit::Club => Suit::Spade,
            Suit::Heart => Suit::Diamond,
            Suit::Diamond => Suit::Heart,
        }
    }
}

/// カードのランク。数値は強さ順（2 が最弱、A が最強）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum Rank {
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
    Nine = 9,
    Ten = 10,
    Jack = 11,
    Queen = 12,
    King = 13,
    Ace = 14,
}

impl Rank {
    pub const ALL: [Rank; 13] = [
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
    ];

    /// ナポレオンの絵札（点札）。通常の face card に 10 を加えた5ランク（A, K, Q, J, 10）。
    pub fn is_face(self) -> bool {
        matches!(
            self,
            Rank::Ten | Rank::Jack | Rank::Queen | Rank::King | Rank::Ace
        )
    }
}

/// 1枚のカード（スート + ランク）。
///
/// `Card::mighty()` = ♠A、`Card::yoromeki()` = ♥Q が特殊カードのコンスト。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Card {
    pub suit: Suit,
    pub rank: Rank,
}

impl Card {
    pub const fn new(suit: Suit, rank: Rank) -> Self {
        Self { suit, rank }
    }

    pub const fn mighty() -> Self {
        Card::new(Suit::Spade, Rank::Ace)
    }

    pub const fn yoromeki() -> Self {
        Card::new(Suit::Heart, Rank::Queen)
    }

    pub fn is_mighty(self) -> bool {
        self == Self::mighty()
    }

    pub fn is_yoromeki(self) -> bool {
        self == Self::yoromeki()
    }

    pub fn is_face(self) -> bool {
        self.rank.is_face()
    }
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Suit::Spade => "♠",
            Suit::Heart => "♥",
            Suit::Diamond => "♦",
            Suit::Club => "♣",
        };
        f.write_str(s)
    }
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Rank::Two => "2",
            Rank::Three => "3",
            Rank::Four => "4",
            Rank::Five => "5",
            Rank::Six => "6",
            Rank::Seven => "7",
            Rank::Eight => "8",
            Rank::Nine => "9",
            Rank::Ten => "10",
            Rank::Jack => "J",
            Rank::Queen => "Q",
            Rank::King => "K",
            Rank::Ace => "A",
        };
        f.write_str(s)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.suit, self.rank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mighty_constants() {
        assert!(Card::mighty().is_mighty());
        assert_eq!(Card::mighty(), Card::new(Suit::Spade, Rank::Ace));
    }

    #[test]
    fn yoromeki_constants() {
        assert!(Card::yoromeki().is_yoromeki());
        assert_eq!(Card::yoromeki(), Card::new(Suit::Heart, Rank::Queen));
    }

    #[test]
    fn same_color_partner_pairs() {
        assert_eq!(Suit::Spade.same_color_partner(), Suit::Club);
        assert_eq!(Suit::Club.same_color_partner(), Suit::Spade);
        assert_eq!(Suit::Heart.same_color_partner(), Suit::Diamond);
        assert_eq!(Suit::Diamond.same_color_partner(), Suit::Heart);
    }

    #[test]
    fn face_detection() {
        assert!(Card::new(Suit::Heart, Rank::Jack).is_face());
        assert!(Card::new(Suit::Heart, Rank::Ace).is_face());
        assert!(Card::new(Suit::Heart, Rank::Ten).is_face());
        assert!(!Card::new(Suit::Heart, Rank::Nine).is_face());
        assert!(!Card::new(Suit::Heart, Rank::Two).is_face());
    }
}

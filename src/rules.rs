use crate::card::Suit;

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rules {
    pub num_players: usize,
    pub hand_size: usize,
    pub widow_size: usize,
    pub min_declared_tricks: u8,
    pub max_declared_tricks: u8,
    pub suit_tiebreak_order: [Suit; 4],
    pub no_trump_strongest: bool,
    pub allow_no_trump: bool,
    pub allow_self_adjutant: bool,
    pub yoromeki: bool,
    pub same2: bool,
    pub seijack_urajack: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            num_players: 5,
            hand_size: 10,
            widow_size: 2,
            min_declared_tricks: 13,
            max_declared_tricks: 20,
            suit_tiebreak_order: [Suit::Club, Suit::Diamond, Suit::Heart, Suit::Spade],
            no_trump_strongest: true,
            allow_no_trump: true,
            allow_self_adjutant: true,
            yoromeki: true,
            same2: true,
            seijack_urajack: true,
        }
    }
}

impl Rules {
    pub fn validate(&self) -> Result<(), String> {
        if self.num_players * self.hand_size + self.widow_size != 52 {
            return Err(format!(
                "deck size mismatch: {} players * {} hand + {} widow != 52",
                self.num_players, self.hand_size, self.widow_size
            ));
        }
        Ok(())
    }
}

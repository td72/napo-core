use crate::card::{Card, Rank, Suit};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

pub fn full_deck() -> Vec<Card> {
    let mut cards = Vec::with_capacity(52);
    for &suit in &Suit::ALL {
        for &rank in &Rank::ALL {
            cards.push(Card::new(suit, rank));
        }
    }
    cards
}

pub fn shuffled_deck(seed: u64) -> Vec<Card> {
    let mut deck = full_deck();
    let mut rng = StdRng::seed_from_u64(seed);
    deck.shuffle(&mut rng);
    deck
}

#[derive(Debug, Clone)]
pub struct Deal {
    pub hands: Vec<Vec<Card>>,
    pub widow: Vec<Card>,
}

pub fn deal(seed: u64, num_players: usize, hand_size: usize, widow_size: usize) -> Deal {
    assert_eq!(num_players * hand_size + widow_size, 52);
    let deck = shuffled_deck(seed);
    let mut iter = deck.into_iter();
    let mut hands = Vec::with_capacity(num_players);
    for _ in 0..num_players {
        let hand: Vec<Card> = (&mut iter).take(hand_size).collect();
        hands.push(hand);
    }
    let widow: Vec<Card> = iter.collect();
    Deal { hands, widow }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_deck_has_52_unique() {
        let deck = full_deck();
        assert_eq!(deck.len(), 52);
        let mut sorted = deck.clone();
        sorted.sort_by_key(|c| (c.suit as u8, c.rank as u8));
        sorted.dedup();
        assert_eq!(sorted.len(), 52);
    }

    #[test]
    fn deal_5x10_plus_2() {
        let deal = deal(42, 5, 10, 2);
        assert_eq!(deal.hands.len(), 5);
        for h in &deal.hands {
            assert_eq!(h.len(), 10);
        }
        assert_eq!(deal.widow.len(), 2);
    }

    #[test]
    fn shuffle_is_deterministic_per_seed() {
        let a = shuffled_deck(123);
        let b = shuffled_deck(123);
        let c = shuffled_deck(124);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}

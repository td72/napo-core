//! Match で複数局を続けて打ち、累積スコアを表示する例。
//!
//! ```sh
//! cargo run --example match_session
//! ```

use napo_core::card::{Card, Rank, Suit};
use napo_core::{Action, Bid, Match, Rules, Trump};
use rand::SeedableRng;
use rand::seq::IndexedRandom;

const HANDS: usize = 5;

fn main() {
    let mut rng = rand::rngs::StdRng::seed_from_u64(99);
    let mut session = Match::new(Rules::default(), 1000);

    for hand_idx in 0..HANDS {
        play_one_hand(&mut session, &mut rng);
        // 累積スコアは start_next_hand で集計される。最終局の前にも呼ぶことで集計を確定させる。
        session.start_next_hand().unwrap();
        println!(
            "after hand {}: cumulative = {:?}",
            hand_idx + 1,
            session.cumulative_scores()
        );
    }

    println!("\n=== final ===");
    for (seat, score) in session.cumulative_scores().iter().enumerate() {
        println!("  seat {}: {:+}", seat, score);
    }
    println!("hands played = {}", session.hand_count());
}

fn play_one_hand(session: &mut Match, rng: &mut rand::rngs::StdRng) {
    // ランダムだとビッドが通らないことがあるので最低宣言を強制
    session
        .apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
        .unwrap();
    for _ in 0..4 {
        session.apply(Action::Pass).unwrap();
    }
    session
        .apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace)))
        .unwrap();
    while !session.current_hand().is_finished() {
        let actions = session.current_hand().legal_actions();
        let chosen = actions.choose(rng).unwrap().clone();
        session.apply(chosen).unwrap();
    }
}

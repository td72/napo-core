//! ランダム戦略で1局を最後まで打つ最小例。
//!
//! ```sh
//! mise run -- cargo run --example random_self_play
//! # or
//! cargo run --example random_self_play
//! ```

use napo_core::card::{Card, Rank, Suit};
use napo_core::{Action, Bid, Game, Rules, Trump};
use rand::SeedableRng;
use rand::seq::IndexedRandom;

fn main() {
    let mut rng = rand::rngs::StdRng::seed_from_u64(2026);
    let mut game = Game::new(Rules::default(), 42);

    // 配り直しを避けるため最低宣言を強制（ランダムビッドだとパスばかりで決まらないことがある）
    game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
        .unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }
    game.apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace)))
        .unwrap();

    while !game.is_finished() {
        let actions = game.legal_actions();
        let chosen = actions.choose(&mut rng).unwrap().clone();
        game.apply(chosen).unwrap();
    }

    println!("scores = {:?}", game.scores().unwrap());
    println!("actions taken = {}", game.action_log().len());
}

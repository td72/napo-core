//! 1局打ち切り、action_log を JSON でダンプし、再パース → replay で
//! 同一スコアに到達することを確認する例。
//!
//! 実行: `cargo run --example replay_dump --features serde`

#[cfg(not(feature = "serde"))]
fn main() {
    eprintln!("This example requires --features serde");
    std::process::exit(1);
}

#[cfg(feature = "serde")]
fn main() {
    use napo_core::card::{Card, Rank, Suit};
    use napo_core::{Action, Bid, Game, Rules, Trump};
    use rand::SeedableRng;
    use rand::seq::IndexedRandom;

    let mut rng = rand::rngs::StdRng::seed_from_u64(7);
    let rules = Rules::default();
    let seed = 1234;
    let mut game = Game::new(rules.clone(), seed);

    game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
        .unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }
    game.apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace)))
        .unwrap();
    while !game.is_finished() {
        let actions = game.legal_actions();
        game.apply(actions.choose(&mut rng).unwrap().clone())
            .unwrap();
    }

    let actions: Vec<Action> = game.action_log().iter().map(|(_, a)| a.clone()).collect();
    let json = serde_json::to_string_pretty(&actions).unwrap();
    println!("--- action log JSON ({} bytes) ---", json.len());
    println!("{}", &json[..json.len().min(500)]);
    if json.len() > 500 {
        println!("... (truncated)");
    }

    // パース → リプレイ
    let restored: Vec<Action> = serde_json::from_str(&json).unwrap();
    let replayed = Game::replay(rules, seed, &restored).unwrap();

    println!("\noriginal scores = {:?}", game.scores().unwrap());
    println!("replayed scores = {:?}", replayed.scores().unwrap());
    assert_eq!(game.scores(), replayed.scores());
    println!("OK: scores match");
}

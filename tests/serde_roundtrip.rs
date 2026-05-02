#![cfg(feature = "serde")]

use napo_core::card::{Card, Rank, Suit};
use napo_core::{Action, Bid, Game, Phase, Rules, Trump};

#[test]
fn card_roundtrip() {
    let card = Card::new(Suit::Heart, Rank::Queen);
    let s = serde_json::to_string(&card).unwrap();
    let back: Card = serde_json::from_str(&s).unwrap();
    assert_eq!(card, back);
}

#[test]
fn action_roundtrip() {
    let actions = vec![
        Action::Pass,
        Action::Bid(Bid::new(15, Trump::NoTrump)),
        Action::DeclareAdjutant(Card::mighty()),
        Action::ExchangeWidow {
            discard: vec![Card::new(Suit::Club, Rank::Two)],
        },
        Action::PlayCard(Card::yoromeki()),
    ];
    let s = serde_json::to_string(&actions).unwrap();
    let back: Vec<Action> = serde_json::from_str(&s).unwrap();
    assert_eq!(actions, back);
}

#[test]
fn rules_roundtrip() {
    let r = Rules::default();
    let s = serde_json::to_string(&r).unwrap();
    let back: Rules = serde_json::from_str(&s).unwrap();
    assert_eq!(r.num_players, back.num_players);
    assert_eq!(r.suit_tiebreak_order, back.suit_tiebreak_order);
    assert_eq!(r.same2, back.same2);
    assert_eq!(r.seijack_urajack, back.seijack_urajack);
}

#[test]
fn observation_roundtrip_after_bidding() {
    let mut game = Game::new(Rules::default(), 21);
    game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
        .unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }
    let obs = game.observation(0);
    let s = serde_json::to_string(&obs).unwrap();
    let back: napo_core::game::Observation = serde_json::from_str(&s).unwrap();
    assert_eq!(obs.hand, back.hand);
    assert_eq!(obs.declarer, back.declarer);
    assert_eq!(obs.bid_history.len(), back.bid_history.len());
}

#[test]
fn phase_roundtrip() {
    let game = Game::new(Rules::default(), 5);
    let s = serde_json::to_string(game.phase()).unwrap();
    let back: Phase = serde_json::from_str(&s).unwrap();
    matches!(back, Phase::Bidding { .. });
}

/// Game そのものを JSON でラウンドトリップできる（フル状態の永続化）。
#[test]
fn game_full_roundtrip() {
    let mut game = Game::new(Rules::default(), 33);
    game.apply(Action::Bid(Bid::new(14, Trump::Suit(Suit::Heart))))
        .unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }
    game.apply(Action::DeclareAdjutant(Card::new(Suit::Diamond, Rank::Ace)))
        .unwrap();

    let s = serde_json::to_string(&game).unwrap();
    let back: Game = serde_json::from_str(&s).unwrap();

    assert_eq!(game.action_log().len(), back.action_log().len());
    assert_eq!(game.seed(), back.seed());
    assert_eq!(game.current_player(), back.current_player());
}

/// 一度プレイし切ったゲームを (rules, seed, action_log) から再生して同一状態を得られる。
#[test]
fn replay_reconstructs_identical_game() {
    use rand::SeedableRng;
    use rand::seq::IndexedRandom;
    let mut rng = rand::rngs::StdRng::seed_from_u64(7);

    let rules = Rules::default();
    let seed = 555;
    let mut game = Game::new(rules.clone(), seed);

    // 配り直しを避けるためビッドを強制
    game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
        .unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }
    game.apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace)))
        .unwrap();

    // 場札交換: legal_actions から1つ選ぶ
    let actions = game.legal_actions();
    let chosen = actions.choose(&mut rng).unwrap().clone();
    game.apply(chosen).unwrap();

    while !game.is_finished() {
        let actions = game.legal_actions();
        let chosen = actions.choose(&mut rng).unwrap().clone();
        game.apply(chosen).unwrap();
    }

    // action_log だけから再生
    let actions_only: Vec<Action> = game.action_log().iter().map(|(_, a)| a.clone()).collect();
    let replayed = Game::replay(rules, seed, &actions_only).unwrap();

    assert!(replayed.is_finished());
    assert_eq!(game.scores(), replayed.scores());
    assert_eq!(game.action_log().len(), replayed.action_log().len());
}

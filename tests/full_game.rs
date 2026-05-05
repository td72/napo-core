use napo_core::card::{Card, Rank, Suit};
use napo_core::{Action, Bid, Game, Phase, Rules, Trump};

/// 全員パスから配り直しが発生し、最終的にプレイ可能になることを確認。
#[test]
fn all_pass_redeals() {
    let mut game = Game::new(Rules::default(), 1);
    for _ in 0..5 {
        game.apply(Action::Pass).unwrap();
    }
    // 配り直された後はビッドフェーズで誰かが next になっている
    assert!(matches!(game.phase(), Phase::Bidding { .. }));
    assert_eq!(game.current_player(), Some(0));
}

/// 1人だけ宣言→残り全員パス→宣言者が確定し副官指定フェーズへ進む。
#[test]
fn lone_bidder_becomes_declarer() {
    let mut game = Game::new(Rules::default(), 7);
    let bid = Bid::new(13, Trump::Suit(Suit::Spade));
    game.apply(Action::Bid(bid)).unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }
    match game.phase() {
        Phase::DeclareAdjutant { declarer, bid: b } => {
            assert_eq!(*declarer, 0);
            assert_eq!(*b, bid);
        }
        other => panic!("expected DeclareAdjutant, got {:?}", other),
    }
}

/// 完全なゲーム1局: ランダム legal_actions で最後まで進められること。
#[test]
fn random_full_game_finishes() {
    use rand::SeedableRng;
    use rand::seq::IndexedRandom;
    let mut rng = rand::rngs::StdRng::seed_from_u64(42);

    let mut game = Game::new(Rules::default(), 99);
    // 配り直しを避けるため、最初のプレイヤーに最低宣言を強制
    game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
        .unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }

    // 副官指定 (任意のカード)
    game.apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace)))
        .unwrap();

    // 場札交換: 場札2枚を取り、ランダムに2枚捨てる
    // 公開APIから widow を直接読めないので、observation で declarer の手札を見て決める
    // ※ 場札交換後の手札は declarer が見られる
    // ここでは無効でない discard を構築するため、legal_actions では出ないので手札確認
    // observation から declarer (0) の手札を確認
    let obs = game.observation(0);
    // declarer の手札は 10枚 + 場札2枚 = 12枚（場札交換APIで吸収）になる
    // ただし「場札を吸収する前」の状態なので、場札を含まない 10枚しか見えない
    // よって、捨てるカードを 10枚の中から選ぶしかないのが現状API。
    // → API改善の余地あり: 場札を declarer に公開する手段が必要
    let discard: Vec<Card> = obs.hand.iter().take(2).copied().collect();
    game.apply(Action::ExchangeWidow { discard }).unwrap();

    // プレイフェーズ: ランダムに legal action を選び続ける
    let mut steps = 0;
    while !game.is_finished() {
        steps += 1;
        assert!(steps < 200, "stuck in game loop");
        let actions = game.legal_actions();
        assert!(!actions.is_empty(), "no legal actions");
        let chosen = actions.choose(&mut rng).unwrap().clone();
        game.apply(chosen).unwrap();
    }

    let scores = game.scores().unwrap();
    assert_eq!(scores.len(), 5);
    assert_eq!(scores.iter().sum::<i32>(), 0);
}

/// 絵札を捨てると連合軍の取り分になり、全取りペナルティを回避できる。
#[test]
fn discarded_face_cards_go_to_allied() {
    // declarer の捨て札に絵札が含まれていれば、それは連合軍に算入される。
    // → declarer 側が絵札を全部取った状態でも napo_face != 20 となり、ナポ側の通常勝利として判定される。
    use napo_core::card::Rank;

    // ゲーム本体は使わず、score::settle と「捨て札 = 連合算入」の合成トリック構造を直接検証する。
    // game.rs の finish と同等の構造を組み立てる。
    use napo_core::state::CompletedTrick;
    use napo_core::trick::PlayedCard;

    fn trick_one(winner: usize, c: Card) -> CompletedTrick {
        CompletedTrick {
            plays: vec![PlayedCard { player: 0, card: c }],
            winner,
        }
    }

    let bid = Bid::new(13, Trump::Suit(Suit::Spade));
    // declarer (0) が「全取り＋場札に絵札を捨てた」状況を再現
    // 場の絵札 20枚: 19枚は declarer 取得、1枚 (♠A) は捨てた → 連合軍へ
    let face_ranks = [Rank::Ten, Rank::Jack, Rank::Queen, Rank::King, Rank::Ace];
    let mut tricks: Vec<CompletedTrick> = Vec::new();
    for &suit in &[Suit::Spade, Suit::Heart, Suit::Diamond, Suit::Club] {
        for &rank in &face_ranks {
            let c = Card::new(suit, rank);
            if c == Card::new(Suit::Spade, Rank::Ace) {
                continue;
            }
            tricks.push(trick_one(0, c));
        }
    }
    // 捨て札の絵札: ♠A → 連合員 (player 2) の取りとして合成
    tricks.push(trick_one(2, Card::new(Suit::Spade, Rank::Ace)));

    let scores = napo_core::score::settle(5, 0, Some(1), bid, &tricks);
    // declarer の絵札数 = 19、bid = 13 → met_bid = true
    // napo_won_all = (19 == 20) = false → 全取り例外なし → ナポ側通常勝ちでよい
    assert_eq!(scores.iter().sum::<i32>(), 0);
    assert_eq!(scores[0], 2);
    assert_eq!(scores[1], 1);
    for &s in &scores[2..] {
        assert_eq!(s, -1);
    }
}

/// step_iter は適用前のスナップショットと action を1ペアずつ返す。
#[test]
fn step_iter_yields_pre_action_snapshots() {
    let rules = Rules::default();
    let seed = 11;
    let mut game = Game::new(rules.clone(), seed);
    game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
        .unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }

    let actions: Vec<Action> = game.action_log().iter().map(|(_, a)| a.clone()).collect();
    let mut count = 0;
    for step in Game::step_iter(rules, seed, &actions) {
        let (snapshot, action) = step.unwrap();
        // スナップショットは action を適用する直前の状態
        // 最初のスナップショットは Bidding フェーズで誰もまだ動いていない
        if count == 0 {
            assert_eq!(snapshot.action_log().len(), 0);
            assert!(matches!(action, Action::Bid(_)));
        }
        count += 1;
    }
    assert_eq!(count, actions.len());
}

/// マスト・フォロー: lead suit を持っているなら lead suit を出さなければならない。
/// マイティ(♠A) も同じく ♠ として扱われ、「マイティはいつでも出せる」変則は採用していない。
///
/// 注意: 裏J（切り札と同色他スートのJ）は切り札扱いなので、ビジュアルスートと
/// must-follow 上のスートが食い違う。テストでは Heart/Diamond リード時のみ判定し、
/// ♠ リード（マイティ自身が follow 対象）と ♣ リード（裏J=♣J が Spade 扱いになる）
/// は除外する。
#[test]
fn mighty_obeys_must_follow_suit() {
    use napo_core::card::Card;
    use rand::SeedableRng;
    use rand::seq::IndexedRandom;

    let mut rng = rand::rngs::StdRng::seed_from_u64(2026);
    let rules = Rules::default();

    let mut total_checks = 0u32;

    for seed in 0u64..50 {
        let mut game = Game::new(rules.clone(), seed);
        if game
            .apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
            .is_err()
        {
            continue;
        }
        for _ in 0..4 {
            let _ = game.apply(Action::Pass);
        }
        if game
            .apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace)))
            .is_err()
        {
            continue;
        }
        let acts = game.legal_actions();
        if let Some(a) = acts.choose(&mut rng) {
            let _ = game.apply(a.clone());
        }

        while !game.is_finished() {
            let actor = game.current_player().unwrap();
            let obs = game.observation(actor);
            let actions = game.legal_actions();

            if !obs.current_trick.is_empty() {
                let lead_card = obs.current_trick[0].card;
                // 純粋なビジュアル lead を信頼できるのは Heart / Diamond のみ
                // （Spade は trump、Club は urajack=♣J が紛れる可能性）
                let pure_lead = matches!(lead_card.suit, Suit::Heart | Suit::Diamond)
                    && lead_card.rank != Rank::Jack;
                if pure_lead {
                    let canonical = lead_card.suit;
                    let has_lead_suit = obs.hand.iter().any(|c| c.suit == canonical);
                    if has_lead_suit && obs.hand.contains(&Card::mighty()) {
                        let mighty_legal = actions
                            .iter()
                            .any(|a| matches!(a, Action::PlayCard(c) if *c == Card::mighty()));
                        total_checks += 1;
                        assert!(
                            !mighty_legal,
                            "Mighty was legal but {:?} is in hand and is the lead suit (seed={})",
                            canonical, seed
                        );
                    }
                }
            }

            let chosen = actions.choose(&mut rng).unwrap().clone();
            game.apply(chosen).unwrap();
        }
    }

    assert!(
        total_checks > 0,
        "no relevant trick was sampled — test did not exercise the constraint"
    );
}

/// schema_version が新規ゲームにセットされる。
#[test]
fn schema_version_is_set_on_new() {
    let game = Game::new(Rules::default(), 0);
    assert_eq!(game.schema_version(), napo_core::SCHEMA_VERSION);
}

/// 観測APIは自分以外の手札を見せない。
#[test]
fn observation_hides_other_hands() {
    let mut game = Game::new(Rules::default(), 17);
    game.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
        .unwrap();
    for _ in 0..4 {
        game.apply(Action::Pass).unwrap();
    }

    let obs0 = game.observation(0);
    let obs1 = game.observation(1);
    assert_eq!(obs0.hand.len(), 10);
    assert_eq!(obs1.hand.len(), 10);
    // 異なるプレイヤーは異なる手札を見る
    assert_ne!(obs0.hand, obs1.hand);

    // 副官指定前なので、いずれの観測にも adjutant_card は出ていない
    assert!(obs0.adjutant_card.is_none());
    assert!(obs1.adjutant_card.is_none());

    // 副官カードを指定した直後、declarer だけが見える
    game.apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace)))
        .unwrap();
    let obs0 = game.observation(0);
    let obs2 = game.observation(2);
    assert_eq!(obs0.adjutant_card, Some(Card::new(Suit::Heart, Rank::Ace)));
    assert!(obs2.adjutant_card.is_none());
}

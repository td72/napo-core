//! 複数局のセッション管理。`Match` で累積スコア・配り直し用 seed 進行・
//! 最初のビッダー回転を扱う。

use crate::action::Action;
use crate::error::{Error, Result};
use crate::game::Game;
use crate::rules::Rules;

/// 同じプレイヤーで複数局を続けて打つときのセッション。
///
/// - 1局終わるごとに `start_next_hand` で次局を開始
/// - 各プレイヤーの累積スコアを保持
/// - 各局の seed は `base_seed + hand_index` から導出（決定論的）
/// - 最初のビッダー seat は局ごとに +1 で回転
/// - すべての完了局を `completed_hands` に保持（リプレイ可能）
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Match {
    #[cfg_attr(feature = "serde", serde(default))]
    schema_version: u32,
    rules: Rules,
    base_seed: u64,
    /// 累積スコア（プレイヤー数長の Vec）。
    cumulative_scores: Vec<i32>,
    /// 完了済みの局（古い順）。
    completed_hands: Vec<Game>,
    /// 進行中の局。
    current_hand: Game,
}

impl Match {
    /// 新しいセッションを開始する。最初の局の seed は `base_seed`、
    /// 最初のビッダーは seat 0。
    pub fn new(rules: Rules, base_seed: u64) -> Self {
        rules.validate().expect("invalid rules");
        let n = rules.num_players;
        let current_hand = Game::with_first_bidder(rules.clone(), base_seed, 0);
        Self {
            schema_version: crate::SCHEMA_VERSION,
            rules,
            base_seed,
            cumulative_scores: vec![0; n],
            completed_hands: Vec::new(),
            current_hand,
        }
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    pub fn base_seed(&self) -> u64 {
        self.base_seed
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// 累積スコア（プレイヤー別）。
    pub fn cumulative_scores(&self) -> &[i32] {
        &self.cumulative_scores
    }

    /// これまでに完了した局の数。
    pub fn hand_count(&self) -> usize {
        self.completed_hands.len()
    }

    /// 完了済みの局へのアクセス（古い順）。
    pub fn completed_hands(&self) -> &[Game] {
        &self.completed_hands
    }

    /// 進行中の局への参照。
    pub fn current_hand(&self) -> &Game {
        &self.current_hand
    }

    /// 進行中の局を直接操作する。`apply` を呼ぶ場合はこちら経由。
    pub fn current_hand_mut(&mut self) -> &mut Game {
        &mut self.current_hand
    }

    /// 進行中の局に Action を適用する（`current_hand_mut().apply(...)` のショートカット）。
    pub fn apply(&mut self, action: Action) -> Result<()> {
        self.current_hand.apply(action)
    }

    /// 進行中の局を強制終了する(`current_hand_mut().abandon()` のショートカット)。
    /// 呼び出し後は `start_next_hand()` で次の局へ進める。
    pub fn abandon_current_hand(&mut self) -> Result<()> {
        self.current_hand.abandon()
    }

    /// 現局の Bidding phase をスキップして declarer + bid を直接確定する
    /// (`current_hand_mut().skip_bidding(...)` のショートカット)。manual bidding 向け。
    pub fn skip_bidding(&mut self, declarer: usize, bid: crate::bid::Bid) -> Result<()> {
        self.current_hand.skip_bidding(declarer, bid)
    }

    /// 現在の局が完了していれば次の局を開始する。
    /// 累積スコアに加算し、完了局を保存し、配り直し seed と
    /// 最初のビッダー seat を進める。
    pub fn start_next_hand(&mut self) -> Result<()> {
        if !self.current_hand.is_finished() {
            return Err(Error::CurrentHandNotFinished);
        }
        let scores = self
            .current_hand
            .scores()
            .expect("finished hand has scores");
        for (i, s) in scores.iter().enumerate() {
            self.cumulative_scores[i] += *s;
        }
        let next_index = self.completed_hands.len() as u64 + 1;
        let next_seed = self.base_seed.wrapping_add(next_index);
        let next_first_bidder = (next_index as usize) % self.rules.num_players;

        let finished = std::mem::replace(
            &mut self.current_hand,
            Game::with_first_bidder(self.rules.clone(), next_seed, next_first_bidder),
        );
        self.completed_hands.push(finished);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bid::{Bid, Trump};
    use crate::card::{Card, Rank, Suit};
    use rand::SeedableRng;
    use rand::seq::IndexedRandom;

    fn play_one_hand_to_completion(m: &mut Match, rng: &mut rand::rngs::StdRng) {
        // 配り直しを避けるため確実にビッドを通す
        m.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
            .unwrap();
        for _ in 0..4 {
            m.apply(Action::Pass).unwrap();
        }
        m.apply(Action::DeclareAdjutant(Card::new(Suit::Heart, Rank::Ace)))
            .unwrap();
        let actions = m.current_hand().legal_actions();
        let chosen = actions.choose(rng).unwrap().clone();
        m.apply(chosen).unwrap();
        while !m.current_hand().is_finished() {
            let actions = m.current_hand().legal_actions();
            let chosen = actions.choose(rng).unwrap().clone();
            m.apply(chosen).unwrap();
        }
    }

    #[test]
    fn match_starts_clean() {
        let m = Match::new(Rules::default(), 1);
        assert_eq!(m.cumulative_scores(), &[0; 5]);
        assert_eq!(m.hand_count(), 0);
        assert!(matches!(
            m.current_hand().phase(),
            crate::state::Phase::Bidding { .. }
        ));
    }

    #[test]
    fn skip_bidding_transitions_to_declare_adjutant() {
        let mut m = Match::new(Rules::default(), 1);
        let bid = Bid::new(15, Trump::Suit(Suit::Spade));
        m.skip_bidding(2, bid).unwrap();
        match m.current_hand().phase() {
            crate::state::Phase::DeclareAdjutant {
                declarer,
                bid: phase_bid,
            } => {
                assert_eq!(*declarer, 2);
                assert_eq!(phase_bid.tricks, 15);
            }
            other => panic!("expected DeclareAdjutant, got {other:?}"),
        }
    }

    #[test]
    fn skip_bidding_rejects_when_not_in_bidding() {
        let mut m = Match::new(Rules::default(), 1);
        let bid = Bid::new(13, Trump::Suit(Suit::Spade));
        m.skip_bidding(0, bid).unwrap();
        // 2 回目は Bidding 抜けてるので reject
        assert!(m.skip_bidding(0, bid).is_err());
    }

    #[test]
    fn skip_bidding_rejects_out_of_range() {
        let mut m = Match::new(Rules::default(), 1);
        let too_low = Bid::new(12, Trump::Suit(Suit::Spade));
        assert!(m.skip_bidding(0, too_low).is_err());
        let too_high = Bid::new(21, Trump::Suit(Suit::Spade));
        assert!(m.skip_bidding(0, too_high).is_err());
        let bad_seat = Bid::new(13, Trump::Suit(Suit::Spade));
        assert!(m.skip_bidding(5, bad_seat).is_err());
    }

    #[test]
    fn cumulative_scores_accumulate_across_hands() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(99);
        let mut m = Match::new(Rules::default(), 100);

        play_one_hand_to_completion(&mut m, &mut rng);
        let first_scores: Vec<i32> = m.current_hand().scores().unwrap().to_vec();
        m.start_next_hand().unwrap();

        assert_eq!(m.hand_count(), 1);
        assert_eq!(m.cumulative_scores(), first_scores.as_slice());

        play_one_hand_to_completion(&mut m, &mut rng);
        let second_scores: Vec<i32> = m.current_hand().scores().unwrap().to_vec();
        m.start_next_hand().unwrap();

        let expected: Vec<i32> = first_scores
            .iter()
            .zip(second_scores.iter())
            .map(|(a, b)| a + b)
            .collect();
        assert_eq!(m.cumulative_scores(), expected.as_slice());
        assert_eq!(m.hand_count(), 2);
    }

    #[test]
    fn first_bidder_rotates_each_hand() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let mut m = Match::new(Rules::default(), 200);

        // 初回は seat 0 が最初のビッダー
        match m.current_hand().phase() {
            crate::state::Phase::Bidding { next, .. } => assert_eq!(*next, 0),
            _ => panic!("expected Bidding"),
        }
        play_one_hand_to_completion(&mut m, &mut rng);
        m.start_next_hand().unwrap();

        // 2局目は seat 1 が最初のビッダー
        match m.current_hand().phase() {
            crate::state::Phase::Bidding { next, .. } => assert_eq!(*next, 1),
            _ => panic!("expected Bidding"),
        }
    }

    #[test]
    fn cannot_advance_if_current_hand_unfinished() {
        let mut m = Match::new(Rules::default(), 1);
        let r = m.start_next_hand();
        assert!(r.is_err());
    }
}

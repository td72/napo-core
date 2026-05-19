use crate::action::Action;
use crate::bid::{Bid, Trump};
use crate::card::Card;
use crate::deck::deal;
use crate::error::{Error, Result};
use crate::rules::Rules;
use crate::score::settle;
use crate::state::{CompletedTrick, Phase};
use crate::trick::{self, PlayedCard};

fn combinations<T: Copy>(pool: &[T], k: usize) -> Vec<Vec<T>> {
    let mut out = Vec::new();
    let n = pool.len();
    if k > n {
        return out;
    }
    let mut idx: Vec<usize> = (0..k).collect();
    loop {
        out.push(idx.iter().map(|&i| pool[i]).collect());
        let mut i = k;
        while i > 0 {
            i -= 1;
            if idx[i] != i + n - k {
                idx[i] += 1;
                for j in (i + 1)..k {
                    idx[j] = idx[j - 1] + 1;
                }
                break;
            }
            if i == 0 {
                return out;
            }
        }
        if idx[0] > n - k {
            return out;
        }
    }
}

/// ナポレオン1局のフル状態。`Game::new` で配り → ビッドから始まり、`apply` で進行する。
///
/// シード固定で完全に決定論的。`feature = "serde"` を有効にすると JSON 等での
/// 永続化／復元が可能。`Game::action_log` で全履歴を取り出し、`Game::replay`
/// で同一の局を再構築できる。
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Game {
    /// 永続化フォーマットのスキーマバージョン。`crate::SCHEMA_VERSION` と一致する想定。
    /// 古い JSON を読むときの互換チェックに使う。
    #[cfg_attr(feature = "serde", serde(default))]
    schema_version: u32,
    rules: Rules,
    hands: Vec<Vec<Card>>,
    widow: Vec<Card>,
    discarded: Vec<Card>,
    phase: Phase,
    bid_history: Vec<(usize, Option<Bid>)>,
    seed: u64,
    deal_attempts: u32,
    /// 配り開始のビッダー seat（rotation 用に外部から指定可）。
    first_bidder: usize,
    /// 適用された全 Action の履歴（各エントリは (actor, action)）。
    /// `Game::replay` で同一手順を再構築できるよう、apply のたびに追記される。
    action_log: Vec<(usize, Action)>,
    /// `abandon()` で強制終了された場合 true。Phase::Finished の各フィールドは
    /// (Bidding 中等で確定していなかった場合) placeholder の可能性がある。
    /// scores は常に全 0 で記録される。
    #[cfg_attr(feature = "serde", serde(default))]
    abandoned: bool,
}

/// プレイヤー視点の局面ビュー。情報秘匿が必要な場で AI / UI に渡す対象。
///
/// 自分の手札・公開済み履歴・場の進行状況のみを含み、他プレイヤーの手札や
/// declarer の捨て札（非絵札）は含まれない。場札（widow）は WidowExchange
/// フェーズの declarer にのみ可視。
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Observation {
    pub player: usize,
    pub num_players: usize,
    pub hand: Vec<Card>,
    pub bid_history: Vec<(usize, Option<Bid>)>,
    pub current_bid: Option<(usize, Bid)>,
    pub declarer: Option<usize>,
    pub adjutant_card: Option<Card>,
    pub adjutant_player: Option<usize>,
    pub completed: Vec<CompletedTrick>,
    pub current_trick: Vec<PlayedCard>,
    pub trick_index: usize,
    pub to_act: Option<usize>,
    /// 場札（ウィドウ）。WidowExchange フェーズの declarer のみ閲覧可能。
    pub visible_widow: Option<Vec<Card>>,
    /// declarer が捨てた札のうち絵札のみ。場札交換以降、全プレイヤーに公開される。
    /// この絵札は連合軍の獲得分として算入される。
    pub revealed_face_discards: Vec<Card>,
}

impl Game {
    pub fn new(rules: Rules, seed: u64) -> Self {
        Self::with_first_bidder(rules, seed, 0)
    }

    /// 最初のビッダー seat を指定してゲーム開始。Match での回転用。
    pub fn with_first_bidder(rules: Rules, seed: u64, first_bidder: usize) -> Self {
        rules.validate().expect("invalid rules");
        assert!(
            first_bidder < rules.num_players,
            "first_bidder must be < num_players"
        );
        let mut g = Game {
            schema_version: crate::SCHEMA_VERSION,
            rules,
            hands: Vec::new(),
            widow: Vec::new(),
            discarded: Vec::new(),
            phase: Phase::Bidding {
                current_bid: None,
                passed: Vec::new(),
                next: first_bidder,
            },
            bid_history: Vec::new(),
            seed,
            deal_attempts: 0,
            first_bidder,
            action_log: Vec::new(),
            abandoned: false,
        };
        g.deal_new_hand();
        g
    }

    /// 進行中の局を強制終了する。すべての player のスコアは 0、
    /// `was_abandoned()` が true を返すようになる。
    /// 呼び出し時のフェーズで確定済みの値(declarer / bid / adjutant_card / completed tricks)は
    /// `Phase::Finished` に保存され、未確定のものは placeholder で埋まる。
    /// 既に終局済み(Phase::Finished)で呼ぶと `Error::GameFinished`。
    pub fn abandon(&mut self) -> Result<()> {
        use crate::bid::Trump;
        use crate::card::{Rank, Suit};
        if matches!(self.phase, Phase::Finished { .. }) {
            return Err(Error::GameFinished);
        }
        let scores = vec![0; self.rules.num_players];
        let placeholder_card = Card::new(Suit::Spade, Rank::Ace);
        let placeholder_bid = Bid::new(self.rules.min_declared_tricks, Trump::Suit(Suit::Spade));
        let (declarer, bid, adjutant_card, adjutant_player, tricks) = match &self.phase {
            Phase::Bidding { next, .. } => {
                (*next, placeholder_bid, placeholder_card, None, Vec::new())
            }
            Phase::DeclareAdjutant { declarer, bid } => {
                (*declarer, *bid, placeholder_card, None, Vec::new())
            }
            Phase::WidowExchange {
                declarer,
                bid,
                adjutant_card,
            } => (*declarer, *bid, *adjutant_card, None, Vec::new()),
            Phase::Playing {
                declarer,
                bid,
                adjutant_card,
                adjutant_player,
                completed,
                ..
            } => (
                *declarer,
                *bid,
                *adjutant_card,
                *adjutant_player,
                completed.clone(),
            ),
            Phase::Finished { .. } => unreachable!(),
        };
        self.phase = Phase::Finished {
            scores,
            declarer,
            bid,
            adjutant_card,
            adjutant_player,
            tricks,
        };
        self.abandoned = true;
        Ok(())
    }

    /// 直近の `abandon()` 呼び出しで強制終了されたかどうか。
    pub fn was_abandoned(&self) -> bool {
        self.abandoned
    }

    /// このゲームのスキーマバージョン。`crate::SCHEMA_VERSION` と一致するか検証用。
    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// 同一の (rules, seed, actions) からゲームを再構築する。決定論性のテストや
    /// 試合のリプレイに使う。各 Action は呼び出し時点で legal でなければエラー。
    pub fn replay(rules: Rules, seed: u64, actions: &[Action]) -> Result<Self> {
        let mut game = Self::new(rules, seed);
        for action in actions {
            game.apply(action.clone())?;
        }
        Ok(game)
    }

    /// (rules, seed, actions) からゲームを1手ずつ再生する Iterator。
    /// 各要素は「Action を適用する直前の Game」と「適用される Action」のペア。
    /// 全走査で O(n) 1パスなので、リプレイ UI の前進アニメーションに最適。
    ///
    /// ```no_run
    /// # use napo_core::{Action, Bid, Game, Rules, Trump};
    /// # use napo_core::card::Suit;
    /// # let rules = Rules::default();
    /// # let actions: Vec<Action> = vec![Action::Pass];
    /// for step in Game::step_iter(rules, 42, &actions) {
    ///     let (snapshot, action) = step.unwrap();
    ///     // snapshot は action 適用前の状態
    /// }
    /// ```
    pub fn step_iter(
        rules: Rules,
        seed: u64,
        actions: &[Action],
    ) -> impl Iterator<Item = Result<(Game, Action)>> + '_ {
        let mut game = Some(Self::new(rules, seed));
        actions.iter().map(move |action| {
            let mut g = game.take().expect("step_iter game state");
            let snapshot = g.clone();
            g.apply(action.clone())?;
            game = Some(g);
            Ok((snapshot, action.clone()))
        })
    }

    /// これまでに apply された Action の履歴 (actor, Action)。配り直しを跨いで保持される。
    pub fn action_log(&self) -> &[(usize, Action)] {
        &self.action_log
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    fn deal_new_hand(&mut self) {
        let attempt_seed = self.seed.wrapping_add(self.deal_attempts as u64);
        self.deal_attempts += 1;
        let d = deal(
            attempt_seed,
            self.rules.num_players,
            self.rules.hand_size,
            self.rules.widow_size,
        );
        self.hands = d.hands;
        self.widow = d.widow;
        self.discarded.clear();
        self.bid_history.clear();
        self.phase = Phase::Bidding {
            current_bid: None,
            passed: vec![false; self.rules.num_players],
            next: self.first_bidder,
        };
    }

    /// 現在適用されているルール。
    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// Bidding phase を完全にスキップして、指定 declarer + bid で DeclareAdjutant phase に
    /// 直接遷移する。manual bidding(チャット相談で host が立ちを決めるモード)向け。
    ///
    /// バリデーション:
    /// - 現在 Phase::Bidding でなければ `Error::InvalidAction`(他の遷移を踏むことが期待)
    /// - declarer >= num_players → `Error::InvalidAction`
    /// - bid.tricks が rules.min_declared_tricks..=max_declared_tricks の外 → `Error::InvalidAction`
    ///
    /// 注: action_log には記録されない。`Game::replay` 経由の再現はできず、Match 自体を
    /// serde で snapshot した状態を保存して復元する想定。
    pub fn skip_bidding(&mut self, declarer: usize, bid: crate::bid::Bid) -> Result<()> {
        if !matches!(self.phase, Phase::Bidding { .. }) {
            return Err(Error::InvalidAction(
                "skip_bidding requires current phase to be Bidding".into(),
            ));
        }
        if declarer >= self.rules.num_players {
            return Err(Error::InvalidAction(format!(
                "declarer {} out of range (num_players={})",
                declarer, self.rules.num_players
            )));
        }
        let min = self.rules.min_declared_tricks;
        let max = self.rules.max_declared_tricks;
        if bid.tricks < min || bid.tricks > max {
            return Err(Error::InvalidAction(format!(
                "bid.tricks {} out of range ({min}..={max})",
                bid.tricks
            )));
        }
        self.phase = Phase::DeclareAdjutant { declarer, bid };
        Ok(())
    }

    /// 現在のフェーズ（ビッド中・プレイ中・終了済み 等）。
    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// 現在行動すべきプレイヤー。終局時は `None`。
    pub fn current_player(&self) -> Option<usize> {
        match &self.phase {
            Phase::Bidding { next, .. } => Some(*next),
            Phase::DeclareAdjutant { declarer, .. } => Some(*declarer),
            Phase::WidowExchange { declarer, .. } => Some(*declarer),
            Phase::Playing { next, .. } => Some(*next),
            Phase::Finished { .. } => None,
        }
    }

    pub fn is_finished(&self) -> bool {
        matches!(self.phase, Phase::Finished { .. })
    }

    /// 終局後のプレイヤー別スコア（ゼロサム）。終局前は `None`。
    pub fn scores(&self) -> Option<&[i32]> {
        match &self.phase {
            Phase::Finished { scores, .. } => Some(scores),
            _ => None,
        }
    }

    /// 現在のフェーズで適法な Action 一覧。AI/UI はこの中から選んで `apply` に渡す。
    pub fn legal_actions(&self) -> Vec<Action> {
        match &self.phase {
            Phase::Bidding {
                current_bid,
                passed,
                next,
            } => self.legal_bidding_actions(*next, current_bid.as_ref(), passed),
            Phase::DeclareAdjutant { declarer, .. } => self.legal_adjutant_actions(*declarer),
            Phase::WidowExchange { declarer, .. } => self.legal_widow_actions(*declarer),
            Phase::Playing {
                next,
                current_trick,
                ..
            } => self.legal_play_actions(*next, current_trick),
            Phase::Finished { .. } => Vec::new(),
        }
    }

    fn legal_bidding_actions(
        &self,
        next: usize,
        current_bid: Option<&(usize, Bid)>,
        _passed: &[bool],
    ) -> Vec<Action> {
        let mut out = vec![Action::Pass];
        for tricks in self.rules.min_declared_tricks..=self.rules.max_declared_tricks {
            for trump in self.candidate_trumps() {
                let b = Bid::new(tricks, trump);
                if !b.is_legal(&self.rules) {
                    continue;
                }
                if let Some((bidder, current)) = current_bid {
                    if *bidder == next {
                        // 自分が現在のビッダーなら上乗せのみ
                        if !b.beats(*current, &self.rules) {
                            continue;
                        }
                    } else if !b.beats(*current, &self.rules) {
                        continue;
                    }
                }
                out.push(Action::Bid(b));
            }
        }
        out
    }

    fn candidate_trumps(&self) -> Vec<Trump> {
        let mut v: Vec<Trump> = crate::card::Suit::ALL
            .iter()
            .map(|&s| Trump::Suit(s))
            .collect();
        if self.rules.allow_no_trump {
            v.push(Trump::NoTrump);
        }
        v
    }

    fn legal_adjutant_actions(&self, _declarer: usize) -> Vec<Action> {
        // 副官は52枚のうち任意のカードを指定可能
        crate::deck::full_deck()
            .into_iter()
            .map(Action::DeclareAdjutant)
            .collect()
    }

    fn legal_widow_actions(&self, declarer: usize) -> Vec<Action> {
        // declarer の手札 + 場札 から widow_size 枚の組み合わせを列挙
        let mut pool: Vec<Card> = self.hands[declarer].clone();
        pool.extend(self.widow.iter().copied());
        let k = self.rules.widow_size;
        let mut out = Vec::new();
        let combos = combinations(&pool, k);
        for combo in combos {
            out.push(Action::ExchangeWidow { discard: combo });
        }
        out
    }

    fn legal_play_actions(&self, next: usize, current_trick: &[PlayedCard]) -> Vec<Action> {
        let hand = &self.hands[next];
        let playable: Vec<Card> = hand
            .iter()
            .copied()
            .filter(|&c| self.is_playable(c, current_trick, hand))
            .collect();
        playable.into_iter().map(Action::PlayCard).collect()
    }

    /// マスト・フォロー判定。lead カードの **表面スート** を持っていれば同スートを出す義務がある。
    /// 裏J/正J もここでは表面スートそのまま(切り札としての勝敗強度は `trick::trump_strength` 側で別管理)。
    fn is_playable(&self, card: Card, current_trick: &[PlayedCard], hand: &[Card]) -> bool {
        if current_trick.is_empty() {
            return true;
        }
        let lead = trick::lead_suit(current_trick);
        if card.suit == lead {
            return true;
        }
        !hand.iter().any(|c| c.suit == lead)
    }

    /// Action を1つ適用してフェーズを進める。
    /// 不正手は `Err` を返す（成功時のみ `action_log` に追記）。
    pub fn apply(&mut self, action: Action) -> Result<()> {
        let actor = self.current_player().ok_or(Error::GameFinished)?;
        let result = match self.phase.clone() {
            Phase::Bidding {
                current_bid,
                mut passed,
                next,
            } => self.apply_bid(action.clone(), current_bid, &mut passed, next),
            Phase::DeclareAdjutant { declarer, bid } => {
                self.apply_adjutant(action.clone(), declarer, bid)
            }
            Phase::WidowExchange {
                declarer,
                bid,
                adjutant_card,
            } => self.apply_widow(action.clone(), declarer, bid, adjutant_card),
            Phase::Playing {
                declarer,
                bid,
                adjutant_card,
                adjutant_player,
                next,
                current_trick,
                completed,
            } => self.apply_play(
                action.clone(),
                declarer,
                bid,
                adjutant_card,
                adjutant_player,
                next,
                current_trick,
                completed,
            ),
            Phase::Finished { .. } => Err(Error::GameFinished),
        };
        if result.is_ok() {
            self.action_log.push((actor, action));
        }
        result
    }

    fn apply_bid(
        &mut self,
        action: Action,
        current_bid: Option<(usize, Bid)>,
        passed: &mut [bool],
        next: usize,
    ) -> Result<()> {
        match action {
            Action::Pass => {
                passed[next] = true;
                self.bid_history.push((next, None));
                self.advance_bidding(current_bid, passed.to_vec(), next)
            }
            Action::Bid(b) => {
                if !b.is_legal(&self.rules) {
                    return Err(Error::IllegalBid(b));
                }
                if let Some((_, current)) = current_bid
                    && !b.beats(current, &self.rules)
                {
                    return Err(Error::BidNotHighEnough);
                }
                self.bid_history.push((next, Some(b)));
                let new_bid = Some((next, b));
                self.advance_bidding(new_bid, passed.to_vec(), next)
            }
            other => Err(Error::UnexpectedAction {
                expected: "Bid or Pass",
                actual: other,
            }),
        }
    }

    fn advance_bidding(
        &mut self,
        current_bid: Option<(usize, Bid)>,
        passed: Vec<bool>,
        last_actor: usize,
    ) -> Result<()> {
        let n = self.rules.num_players;
        let active: Vec<usize> = (0..n).filter(|i| !passed[*i]).collect();

        // 全員パス → 配り直し
        if current_bid.is_none() && passed.iter().all(|&p| p) {
            self.deal_new_hand();
            return Ok(());
        }

        // 現在のビッダーだけが active なら確定
        if let Some((bidder, bid)) = current_bid
            && active.len() == 1
            && active[0] == bidder
        {
            self.phase = Phase::DeclareAdjutant {
                declarer: bidder,
                bid,
            };
            return Ok(());
        }

        // 次のアクター（パス済みは飛ばす）
        let mut nx = (last_actor + 1) % n;
        while passed[nx] {
            nx = (nx + 1) % n;
        }
        self.phase = Phase::Bidding {
            current_bid,
            passed,
            next: nx,
        };
        Ok(())
    }

    fn apply_adjutant(&mut self, action: Action, declarer: usize, bid: Bid) -> Result<()> {
        match action {
            Action::DeclareAdjutant(card) => {
                self.phase = Phase::WidowExchange {
                    declarer,
                    bid,
                    adjutant_card: card,
                };
                Ok(())
            }
            other => Err(Error::UnexpectedAction {
                expected: "DeclareAdjutant",
                actual: other,
            }),
        }
    }

    fn apply_widow(
        &mut self,
        action: Action,
        declarer: usize,
        bid: Bid,
        adjutant_card: Card,
    ) -> Result<()> {
        match action {
            Action::ExchangeWidow { discard } => {
                if discard.len() != self.rules.widow_size {
                    return Err(Error::WrongDiscardSize {
                        expected: self.rules.widow_size,
                        actual: discard.len(),
                    });
                }
                // 場札を手札に追加
                let widow = std::mem::take(&mut self.widow);
                self.hands[declarer].extend(widow);
                // discard が手札にあるか確認
                for c in &discard {
                    if !self.hands[declarer].contains(c) {
                        return Err(Error::DeclarerDoesNotHold(*c));
                    }
                }
                // 重複指定の検出
                let mut seen = discard.clone();
                seen.sort_by_key(|c| (c.suit as u8, c.rank as u8));
                seen.dedup();
                if seen.len() != discard.len() {
                    return Err(Error::DuplicateDiscard);
                }
                // 手札から discard を取り除き、捨て札へ
                for c in &discard {
                    let pos = self.hands[declarer].iter().position(|x| x == c).unwrap();
                    self.hands[declarer].remove(pos);
                }
                self.discarded = discard;

                self.phase = Phase::Playing {
                    declarer,
                    bid,
                    adjutant_card,
                    adjutant_player: None,
                    next: declarer,
                    current_trick: Vec::new(),
                    completed: Vec::new(),
                };
                Ok(())
            }
            other => Err(Error::UnexpectedAction {
                expected: "ExchangeWidow",
                actual: other,
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_play(
        &mut self,
        action: Action,
        declarer: usize,
        bid: Bid,
        adjutant_card: Card,
        mut adjutant_player: Option<usize>,
        next: usize,
        mut current_trick: Vec<PlayedCard>,
        mut completed: Vec<CompletedTrick>,
    ) -> Result<()> {
        let card = match action {
            Action::PlayCard(c) => c,
            other => {
                return Err(Error::UnexpectedAction {
                    expected: "PlayCard",
                    actual: other,
                });
            }
        };
        let hand = &self.hands[next];
        if !hand.contains(&card) {
            return Err(Error::PlayerDoesNotHold { player: next, card });
        }
        if !self.is_playable(card, &current_trick, hand) {
            return Err(Error::MustFollowSuit);
        }
        let pos = self.hands[next].iter().position(|c| *c == card).unwrap();
        self.hands[next].remove(pos);
        current_trick.push(PlayedCard { player: next, card });
        if card == adjutant_card && adjutant_player.is_none() {
            adjutant_player = Some(next);
        }

        let n = self.rules.num_players;
        if current_trick.len() == n {
            // トリック完了
            let trick_index = completed.len();
            let winner = trick::winner(&current_trick, bid.trump, trick_index, &self.rules);
            completed.push(CompletedTrick {
                plays: current_trick,
                winner,
            });
            if completed.len() == self.rules.hand_size {
                // 全トリック終了 → スコアリング
                self.finish(declarer, bid, adjutant_card, adjutant_player, completed);
                return Ok(());
            }
            self.phase = Phase::Playing {
                declarer,
                bid,
                adjutant_card,
                adjutant_player,
                next: winner,
                current_trick: Vec::new(),
                completed,
            };
        } else {
            self.phase = Phase::Playing {
                declarer,
                bid,
                adjutant_card,
                adjutant_player,
                next: (next + 1) % n,
                current_trick,
                completed,
            };
        }
        Ok(())
    }

    fn finish(
        &mut self,
        declarer: usize,
        bid: Bid,
        adjutant_card: Card,
        adjutant_player: Option<usize>,
        completed: Vec<CompletedTrick>,
    ) {
        let mut for_score = completed.clone();

        // 捨て札の絵札は連合軍に算入する。ナポ側 (declarer + adjutant) ではない player を勝者とする
        // 合成トリックを追加することで、face_cards_taken のロジックを変えずに反映できる。
        let allied_face_cards: Vec<Card> = self
            .discarded
            .iter()
            .filter(|c| c.is_face())
            .copied()
            .collect();
        if !allied_face_cards.is_empty() {
            let one_man = adjutant_player.is_none() || adjutant_player == Some(declarer);
            let napo_side: Vec<usize> = if one_man {
                vec![declarer]
            } else {
                vec![declarer, adjutant_player.unwrap()]
            };
            let allied_winner = (0..self.rules.num_players)
                .find(|p| !napo_side.contains(p))
                .expect("at least one allied player exists");
            let plays: Vec<PlayedCard> = allied_face_cards
                .iter()
                .map(|c| PlayedCard {
                    player: declarer,
                    card: *c,
                })
                .collect();
            for_score.push(CompletedTrick {
                plays,
                winner: allied_winner,
            });
        }

        let scores = settle(
            self.rules.num_players,
            declarer,
            adjutant_player,
            bid,
            &for_score,
        );
        self.phase = Phase::Finished {
            scores,
            declarer,
            bid,
            adjutant_card,
            adjutant_player,
            tricks: completed,
        };
    }

    /// 指定プレイヤーから見える局面を返す（情報秘匿あり）。AI / クライアントに渡す対象。
    pub fn observation(&self, player: usize) -> Observation {
        let (
            current_bid,
            declarer,
            adjutant_card_for_player,
            adjutant_player,
            completed,
            current_trick,
            trick_index,
        ) = match &self.phase {
            Phase::Bidding { current_bid, .. } => {
                (*current_bid, None, None, None, Vec::new(), Vec::new(), 0)
            }
            Phase::DeclareAdjutant { declarer, bid } => (
                Some((*declarer, *bid)),
                Some(*declarer),
                None,
                None,
                Vec::new(),
                Vec::new(),
                0,
            ),
            Phase::WidowExchange {
                declarer,
                bid,
                adjutant_card,
            } => {
                let adj = if player == *declarer {
                    Some(*adjutant_card)
                } else {
                    None
                };
                (
                    Some((*declarer, *bid)),
                    Some(*declarer),
                    adj,
                    None,
                    Vec::new(),
                    Vec::new(),
                    0,
                )
            }
            Phase::Playing {
                declarer,
                bid,
                adjutant_card,
                adjutant_player,
                current_trick,
                completed,
                ..
            } => {
                let adj = if player == *declarer || adjutant_player.is_some() {
                    Some(*adjutant_card)
                } else {
                    None
                };
                (
                    Some((*declarer, *bid)),
                    Some(*declarer),
                    adj,
                    *adjutant_player,
                    completed.clone(),
                    current_trick.clone(),
                    completed.len(),
                )
            }
            Phase::Finished {
                declarer,
                bid,
                adjutant_card,
                adjutant_player,
                tricks,
                ..
            } => {
                // 局終了後も declarer / bid / completed tricks / 副官カードを観測可能にしておく。
                // 副官カードは declarer か、副官が公開されたなら全員が見える。
                let adj = if player == *declarer || adjutant_player.is_some() {
                    Some(*adjutant_card)
                } else {
                    None
                };
                (
                    Some((*declarer, *bid)),
                    Some(*declarer),
                    adj,
                    *adjutant_player,
                    tricks.clone(),
                    Vec::new(),
                    tricks.len(),
                )
            }
        };

        let visible_widow = match &self.phase {
            Phase::WidowExchange { declarer, .. } if player == *declarer => {
                Some(self.widow.clone())
            }
            _ => None,
        };

        let revealed_face_discards: Vec<Card> = match &self.phase {
            Phase::Playing { .. } | Phase::Finished { .. } => self
                .discarded
                .iter()
                .copied()
                .filter(|c| c.is_face())
                .collect(),
            _ => Vec::new(),
        };

        Observation {
            player,
            num_players: self.rules.num_players,
            hand: self.hands.get(player).cloned().unwrap_or_default(),
            bid_history: self.bid_history.clone(),
            current_bid,
            declarer,
            adjutant_card: adjutant_card_for_player,
            adjutant_player,
            completed,
            current_trick,
            trick_index,
            to_act: self.current_player(),
            visible_widow,
            revealed_face_discards,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bid::Trump;
    use crate::card::{Rank, Suit};

    #[test]
    fn abandon_from_bidding_finishes_with_zero_scores() {
        let mut g = Game::new(Rules::default(), 42);
        assert!(matches!(g.phase(), Phase::Bidding { .. }));
        assert!(!g.was_abandoned());

        g.abandon().unwrap();
        assert!(g.is_finished());
        assert!(g.was_abandoned());
        assert_eq!(g.scores().unwrap(), &[0, 0, 0, 0, 0]);
    }

    #[test]
    fn abandon_from_playing_keeps_completed_tricks() {
        let mut g = Game::new(Rules::default(), 42);
        // Bid 13S, 4 pass → DeclareAdjutant, Adjutant, ExchangeWidow → Playing
        g.apply(Action::Bid(Bid::new(13, Trump::Suit(Suit::Spade))))
            .unwrap();
        for _ in 0..4 {
            g.apply(Action::Pass).unwrap();
        }
        let adj = Card::new(Suit::Heart, crate::card::Rank::Ace);
        g.apply(Action::DeclareAdjutant(adj)).unwrap();
        // exchange widow with first 2 legal
        let widow_actions = g.legal_actions();
        g.apply(widow_actions.into_iter().next().unwrap()).unwrap();
        assert!(matches!(g.phase(), Phase::Playing { .. }));

        g.abandon().unwrap();
        assert!(g.is_finished());
        assert!(g.was_abandoned());
        assert_eq!(g.scores().unwrap(), &[0, 0, 0, 0, 0]);
    }

    #[test]
    fn abandon_after_finished_errors() {
        let mut g = Game::new(Rules::default(), 42);
        g.abandon().unwrap();
        let r = g.abandon();
        assert!(matches!(r, Err(Error::GameFinished)));
    }

    /// 裏J(切り札と同色他スートのJ)は must-follow 上は **表面スート扱い**。
    /// trump=♦ / lead=♦ で ♥J(=裏J)は ♦ ではないので、♦ を持っているなら出せない。
    #[test]
    fn urajack_does_not_satisfy_trump_lead_for_must_follow() {
        let g = Game::new(Rules::default(), 0);
        let urajack = Card::new(Suit::Heart, Rank::Jack);
        let trick = vec![PlayedCard {
            player: 0,
            card: Card::new(Suit::Diamond, Rank::Five),
        }];
        let hand = vec![Card::new(Suit::Diamond, Rank::Seven), urajack];
        assert!(
            !g.is_playable(urajack, &trick, &hand),
            "urajack must not be playable when player has the lead suit"
        );
        assert!(g.is_playable(Card::new(Suit::Diamond, Rank::Seven), &trick, &hand));
    }

    /// 正J(切り札スートのJ)は当然 trump 自スート。lead が他スートなら、
    /// 表面スートが一致しないので must-follow 違反として弾かれる。
    #[test]
    fn seijack_does_not_satisfy_offsuit_lead_for_must_follow() {
        let g = Game::new(Rules::default(), 0);
        let seijack = Card::new(Suit::Diamond, Rank::Jack);
        let trick = vec![PlayedCard {
            player: 0,
            card: Card::new(Suit::Heart, Rank::Five),
        }];
        let hand = vec![Card::new(Suit::Heart, Rank::Three), seijack];
        assert!(
            !g.is_playable(seijack, &trick, &hand),
            "seijack (♦) must not satisfy a ♥ lead"
        );
        assert!(g.is_playable(Card::new(Suit::Heart, Rank::Three), &trick, &hand));
    }

    /// 裏J/正J が **lead** したときも、follower は表面スートで follow 判定する。
    /// trump=♦ で ♥J(urajack) lead → lead=♥。手札 ♥3 + ♦K のとき、
    /// ♦K(=トランプ)は出せず、♥3 を出す義務がある。
    #[test]
    fn urajack_lead_must_be_followed_by_face_suit() {
        let g = Game::new(Rules::default(), 0);
        let trick = vec![PlayedCard {
            player: 0,
            card: Card::new(Suit::Heart, Rank::Jack),
        }];
        let hand = vec![
            Card::new(Suit::Heart, Rank::Three),
            Card::new(Suit::Diamond, Rank::King),
        ];
        assert!(
            g.is_playable(Card::new(Suit::Heart, Rank::Three), &trick, &hand),
            "♥3 must be playable as lead-suit follow"
        );
        assert!(
            !g.is_playable(Card::new(Suit::Diamond, Rank::King), &trick, &hand),
            "♦K must not be playable: hand has ♥3 (= lead suit)"
        );
    }

    /// must-follow の不変条件を全コンビネーションで網羅する property テスト。
    /// すべての (lead_card, lead-suit-matching card, off-suit card) について、
    /// 手札に lead suit を持つなら off-suit は **必ず** illegal、lead suit は legal。
    /// 裏J/正J が lead するケースも例外なく表面スート follow を要求する。
    #[test]
    fn must_follow_invariant_holds_exhaustively() {
        let g = Game::new(Rules::default(), 0);
        let deck = crate::deck::full_deck();
        let mut checks = 0u32;
        for &lead_card in &deck {
            let current_trick = vec![PlayedCard {
                player: 0,
                card: lead_card,
            }];
            let lead = trick::lead_suit(&current_trick);
            assert_eq!(
                lead, lead_card.suit,
                "lead_suit must always equal the lead card's face suit"
            );
            let lead_match_pool: Vec<Card> = deck
                .iter()
                .copied()
                .filter(|c| c.suit == lead && *c != lead_card)
                .collect();
            let off_suit_pool: Vec<Card> = deck
                .iter()
                .copied()
                .filter(|c| c.suit != lead && *c != lead_card)
                .collect();
            for &lead_match in &lead_match_pool {
                for &off_suit in &off_suit_pool {
                    let hand = vec![lead_match, off_suit];
                    assert!(
                        g.is_playable(lead_match, &current_trick, &hand),
                        "lead_card={lead_card:?} lead={lead:?} hand={hand:?}: \
                         lead-matching {lead_match:?} should be playable",
                    );
                    assert!(
                        !g.is_playable(off_suit, &current_trick, &hand),
                        "lead_card={lead_card:?} lead={lead:?} hand={hand:?}: \
                         off-suit {off_suit:?} should be illegal because \
                         hand contains lead-suit card {lead_match:?}",
                    );
                    checks += 1;
                }
            }
        }
        assert!(checks > 10_000, "too few combinations exercised: {checks}");
    }

    /// 裏Jは表面スートが lead と一致するなら逆に follow 義務の対象。
    /// trump=♦ / lead=♥ / 手札に ♥J(=裏J) のみ → ♥J を出さなければならない。
    #[test]
    fn urajack_must_follow_when_face_suit_matches_lead() {
        let g = Game::new(Rules::default(), 0);
        let urajack = Card::new(Suit::Heart, Rank::Jack);
        let trick = vec![PlayedCard {
            player: 0,
            card: Card::new(Suit::Heart, Rank::Five),
        }];
        let hand = vec![urajack, Card::new(Suit::Spade, Rank::Three)];
        assert!(
            g.is_playable(urajack, &trick, &hand),
            "urajack is the only ♥ in hand and ♥ was led, so it must be playable"
        );
        assert!(
            !g.is_playable(Card::new(Suit::Spade, Rank::Three), &trick, &hand),
            "off-suit ♠ must be rejected when player has a ♥"
        );
    }

    #[test]
    fn match_abandon_then_start_next_hand() {
        use crate::Match;
        let mut m = Match::new(Rules::default(), 1);
        m.abandon_current_hand().unwrap();
        assert!(m.current_hand().is_finished());
        assert!(m.current_hand().was_abandoned());
        m.start_next_hand().unwrap();
        // hand_count が 1 増える、cumulative_scores は 0 のまま
        assert_eq!(m.hand_count(), 1);
        assert_eq!(m.cumulative_scores(), &[0, 0, 0, 0, 0]);
    }
}

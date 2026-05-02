use crate::bid::Bid;
use crate::card::Card;

/// プレイヤーが取れる行動。各フェーズで legal な variant が異なる。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Action {
    /// 宣言（ビッド）。Bidding フェーズのみ。
    Bid(Bid),
    /// パス。Bidding フェーズのみ。1度パスすると以後そのラウンドではビッドできない。
    Pass,
    /// 副官カード指定。DeclareAdjutant フェーズの declarer のみ。
    /// 任意のカードを指定可能（自己副官 OK）。
    DeclareAdjutant(Card),
    /// 場札を取り込み、`discard` を捨てる。WidowExchange フェーズの declarer のみ。
    /// 捨て札の枚数は `Rules::widow_size` と一致する必要がある。捨てた絵札は連合軍に算入。
    ExchangeWidow { discard: Vec<Card> },
    /// カードを場に出す。Playing フェーズで current_player のみ。
    /// マスト・フォロー（リードスートを持つなら同スートを出す）に従う必要がある。
    PlayCard(Card),
}

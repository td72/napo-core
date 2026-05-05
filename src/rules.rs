use crate::card::Suit;

/// ゲームのルールパラメータ。`Default::default()` がプロジェクト採用の標準ローカルルール。
///
/// 各フラグでルール変種を切り替えられるようにしてあり、ML 実験や別流派のサポートを意図している。
/// 詳細は各フィールドの doc を参照。
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rules {
    /// プレイヤー人数（標準: 5）。
    pub num_players: usize,
    /// 配り手札枚数（標準: 10）。
    pub hand_size: usize,
    /// 場札（widow）の枚数（標準: 2）。
    pub widow_size: usize,
    /// 最低宣言枚数（標準: 13）。
    pub min_declared_tricks: u8,
    /// 最高宣言枚数（標準: 20）。
    pub max_declared_tricks: u8,
    /// 宣言タイブレーク順。配列の若いインデックスほど弱い。
    pub suit_tiebreak_order: [Suit; 4],
    /// 同枚数比較でノートランプを最強扱いするか（標準: true）。
    pub no_trump_strongest: bool,
    /// ノートランプ宣言を許可するか（標準: true）。
    pub allow_no_trump: bool,
    /// 自己副官（自分の手にあるカードを副官指名）を許可するか（標準: true）。
    pub allow_self_adjutant: bool,
    /// よろめき（マイティと同トリックでマイティに勝つ ♥Q）有効化（標準: true）。
    pub yoromeki: bool,
    /// same2（2周目以降、全員同スートかつ役札なしのとき2が逆転勝ち）有効化（標準: true）。
    pub same2: bool,
    /// 正J（切り札のJ）/ 裏J（切り札と同色他スートのJ）を切り札の最強2枚として扱う（標準: true）。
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
    pub fn validate(&self) -> crate::error::Result<()> {
        if self.num_players * self.hand_size + self.widow_size != 52 {
            return Err(crate::error::Error::InvalidRules(format!(
                "deck size mismatch: {} players * {} hand + {} widow != 52",
                self.num_players, self.hand_size, self.widow_size
            )));
        }
        Ok(())
    }
}

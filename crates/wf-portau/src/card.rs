use serde::{Serialize, Serializer};

pub const PORTAU_SLOTS: usize = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(
        export,
        type = r#""A" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "10" | "J" | "Q" | "K""#
    )
)]
pub enum PortauRank {
    Ace,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
}

const RANK_LABELS: [&str; PORTAU_SLOTS] = [
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
];

impl PortauRank {
    pub(crate) const ALL: [Self; PORTAU_SLOTS] = [
        PortauRank::Ace,
        PortauRank::Two,
        PortauRank::Three,
        PortauRank::Four,
        PortauRank::Five,
        PortauRank::Six,
        PortauRank::Seven,
        PortauRank::Eight,
        PortauRank::Nine,
        PortauRank::Ten,
        PortauRank::Jack,
        PortauRank::Queen,
        PortauRank::King,
    ];

    pub fn slot(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        RANK_LABELS[self.slot()]
    }
}

impl Serialize for PortauRank {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(
        export,
        type = r#""A" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "10" | "J" | "Q" | "K" | "joker""#
    )
)]
pub enum PortauCard {
    Rank(PortauRank),
    Joker,
}

impl PortauCard {
    pub fn from_game_id(id: u8) -> Option<Self> {
        match id {
            1..=52 => Some(Self::Rank(PortauRank::ALL[usize::from((id - 1) % 13)])),
            53..=56 => Some(Self::Joker),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rank(rank) => rank.label(),
            Self::Joker => "joker",
        }
    }
}

impl Serialize for PortauCard {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PortauSuit {
    Moons,
    Blooms,
    Suns,
    Cores,
}

impl PortauSuit {
    const ALL: [Self; 4] = [Self::Moons, Self::Blooms, Self::Suns, Self::Cores];

    pub fn from_game_id(id: u8) -> Option<Self> {
        let index = id.checked_sub(1)? / 13;
        Self::ALL.get(usize::from(index)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_ids() {
        let ace = Some(PortauCard::Rank(PortauRank::Ace));
        let king = Some(PortauCard::Rank(PortauRank::King));
        assert_eq!(
            [0, 1, 26, 40, 53, 56, 57].map(PortauCard::from_game_id),
            [
                None,
                ace,
                king,
                ace,
                Some(PortauCard::Joker),
                Some(PortauCard::Joker),
                None
            ]
        );

        assert_eq!(
            (PortauRank::Ten.label(), PortauCard::Joker.label()),
            ("10", "joker")
        );

        let (moons, blooms, cores) = (PortauSuit::Moons, PortauSuit::Blooms, PortauSuit::Cores);
        assert_eq!(
            [0, 1, 13, 14, 52, 53].map(PortauSuit::from_game_id),
            [
                None,
                Some(moons),
                Some(moons),
                Some(blooms),
                Some(cores),
                None
            ]
        );
    }
}

use std::collections::HashMap;

use serde::Deserialize;

use crate::dictionary::Dictionary;
use crate::error::{DataError, Result};
use crate::markup::title_name;

#[derive(Debug, Deserialize)]
struct RawBounty {
    name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BountyReward {
    #[serde(rename = "type")]
    pub store_item: String,
    pub item_count: u32,
    pub probability: f64,
}

#[derive(Debug, Clone, Default)]
pub struct BountyTables {
    names: HashMap<String, String>,
    reward_stages: HashMap<String, Vec<Vec<BountyReward>>>,
}

const BOUNTY_REWARD_DECKS: [&str; 3] = [
    "/Lotus/Types/Game/MissionDecks/EidolonJobMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/",
    "/Lotus/Types/Game/MissionDecks/DeimosMissionRewards/",
];

fn tier(reward_deck: &str) -> Option<&str> {
    reward_deck.rsplit_once("Table").map(|(tier, _)| tier)
}

fn is_bounty_reward_deck(deck: &str) -> bool {
    BOUNTY_REWARD_DECKS
        .iter()
        .any(|directory| deck.starts_with(directory))
}

impl BountyTables {
    pub const BOUNTIES_FILE: &str = "ExportBounties.json";
    pub const REWARDS_FILE: &str = "ExportRewards.json";

    pub fn from_json(bounties: &str, rewards: &str, dictionary: &Dictionary) -> Result<Self> {
        let bounties: HashMap<String, RawBounty> =
            serde_json::from_str(bounties).map_err(|source| DataError::Parse("bounty", source))?;
        let decks: HashMap<String, serde_json::Value> = serde_json::from_str(rewards)
            .map_err(|source| DataError::Parse("reward deck", source))?;

        let names = bounties
            .into_iter()
            .filter_map(|(job_type, bounty)| {
                Some((job_type, title_name(dictionary.get(&bounty.name)?)))
            })
            .collect();
        let reward_stages = decks
            .into_iter()
            .filter(|(deck, _)| is_bounty_reward_deck(deck))
            .map(|(deck, stages)| Ok((deck, serde_json::from_value(stages)?)))
            .collect::<serde_json::Result<_>>()
            .map_err(|source| DataError::Parse("bounty reward deck", source))?;

        Ok(Self {
            names,
            reward_stages,
        })
    }

    pub fn name(&self, job_type: &str) -> Option<&str> {
        self.names.get(job_type).map(String::as_str)
    }

    pub fn names(&self) -> impl Iterator<Item = (&str, &str)> {
        self.names
            .iter()
            .map(|(job_type, name)| (job_type.as_str(), name.as_str()))
    }

    pub fn reward_stages(&self, reward_deck: &str) -> &[Vec<BountyReward>] {
        self.reward_stages
            .get(reward_deck)
            .map_or(&[], Vec::as_slice)
    }

    pub fn is_only_table_of_tier(&self, reward_deck: &str) -> bool {
        self.reward_stages
            .keys()
            .filter(|deck| tier(deck) == tier(reward_deck))
            .eq([reward_deck])
    }

    pub fn rewards(&self) -> impl Iterator<Item = &BountyReward> {
        self.reward_stages.values().flatten().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNTIES: &str = r#"{
        "/Lotus/Types/Gameplay/Eidolon/Jobs/Narmer/AssassinateBountyAss": {
            "name": "/Lotus/Language/Narmer/AssassinateBountyAssTitle"
        },
        "/Lotus/Types/Gameplay/Eidolon/Jobs/Untranslated": {"name": "/Lotus/Language/Missing"}
    }"#;
    const REWARDS: &str = r#"{
        "/Lotus/Types/Game/MissionDecks/EidolonJobMissionRewards/TierATableBRewards": [
            [{"type": "/Lotus/StoreItems/Types/Items/MiscItems/Cryotic", "itemCount": 100, "probability": 0.2}]
        ],
        "/Lotus/Types/Game/MissionDecks/EidolonJobMissionRewards/TierBTableARewards": [],
        "/Lotus/Types/Game/MissionDecks/EidolonJobMissionRewards/TierBTableBRewards": [],
        "/Lotus/Types/Game/MissionDecks/OrokinVoidRewards": [
            [{"type": "/Lotus/StoreItems/Types/Items/MiscItems/Cryotic", "itemCount": 100, "rarity": "COMMON"}]
        ]
    }"#;
    const DICTIONARY: &str =
        r#"{"/Lotus/Language/Narmer/AssassinateBountyAssTitle": "RISE AND FALL (NARMER)"}"#;

    fn tables() -> BountyTables {
        let dictionary = Dictionary::from_json(DICTIONARY).unwrap();
        BountyTables::from_json(BOUNTIES, REWARDS, &dictionary).unwrap()
    }

    #[test]
    fn translated_names_only() {
        let tables = tables();
        let names: Vec<_> = tables.names().collect();

        assert_eq!(
            names,
            [(
                "/Lotus/Types/Gameplay/Eidolon/Jobs/Narmer/AssassinateBountyAss",
                "Rise And Fall (Narmer)"
            )]
        );
    }

    #[test]
    fn bounty_decks_only() {
        let tables = tables();
        let rewards: Vec<_> = tables.rewards().collect();

        assert_eq!(rewards.len(), 1);
    }

    #[test]
    fn only_table_of_a_known_tier() {
        let tables = tables();
        let deck = |name: &str| {
            format!("/Lotus/Types/Game/MissionDecks/EidolonJobMissionRewards/{name}Rewards")
        };

        assert!(tables.is_only_table_of_tier(&deck("TierATableB")));
        assert!(!tables.is_only_table_of_tier(&deck("TierATableC")));
        assert!(!tables.is_only_table_of_tier(&deck("TierBTableA")));
    }
}

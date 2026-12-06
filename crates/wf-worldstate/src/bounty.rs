use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::syndicate::SyndicateMission;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawBountyJob {
    job_type: Option<String>,
    rewards: String,
    min_enemy_level: u32,
    max_enemy_level: u32,
    xp_amounts: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BountyKind {
    Job(String),
    IsolationVault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bounty {
    pub kind: BountyKind,
    pub reward_deck: String,
    pub reward_rotation: Option<char>,
    pub levels: (u32, u32),
    pub standing: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BountyBoard {
    pub syndicate_tag: String,
    pub expiry: DateTime<Utc>,
    pub bounties: Vec<Bounty>,
}

fn reward_rotation(reward_deck: &str) -> Option<char> {
    let (_, letter) = reward_deck.strip_suffix("Rewards")?.rsplit_once("Table")?;
    match letter.as_bytes() {
        [letter @ b'A'..=b'Z'] => Some(char::from(*letter)),
        _ => None,
    }
}

impl From<&RawBountyJob> for Bounty {
    fn from(job: &RawBountyJob) -> Self {
        Self {
            kind: job
                .job_type
                .clone()
                .map_or(BountyKind::IsolationVault, BountyKind::Job),
            reward_rotation: reward_rotation(&job.rewards),
            reward_deck: job.rewards.clone(),
            levels: (job.min_enemy_level, job.max_enemy_level),
            standing: job.xp_amounts.iter().sum(),
        }
    }
}

pub fn bounty_boards(missions: &[SyndicateMission], now: DateTime<Utc>) -> Vec<BountyBoard> {
    missions
        .iter()
        .filter(|mission| !mission.jobs.is_empty() && mission.window.contains(now))
        .map(|mission| BountyBoard {
            syndicate_tag: mission.tag.clone(),
            expiry: mission.window.expiry.into(),
            bounties: mission.jobs.iter().map(Bounty::from).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_letter_of_reward_deck() {
        let deck = |name: &str| reward_rotation(&format!("/Lotus/Types/Game/MissionDecks/{name}"));

        assert_eq!(
            deck("VenusJobMissionRewards/VenusTierATableBRewards"),
            Some('B')
        );
        assert_eq!(
            deck("DeimosMissionRewards/VaultBountyTierCTableCRewards"),
            Some('C')
        );
        assert_eq!(
            deck("EidolonJobMissionRewards/PlagueStarTableRewards"),
            None
        );
        assert_eq!(
            deck("EidolonJobMissionRewards/PlagueStarTableSteelPathRewards"),
            None
        );
    }

    #[test]
    fn vault_without_job_type() {
        let job: RawBountyJob = serde_json::from_value(serde_json::json!({
            "rewards": "/Lotus/Types/Game/MissionDecks/DeimosMissionRewards/VaultBountyTierATableCRewards",
            "masteryReq": 5,
            "minEnemyLevel": 30,
            "maxEnemyLevel": 40,
            "xpAmounts": [2, 2, 2, 4],
            "locationTag": "ChamberB",
            "isVault": true
        }))
        .unwrap();
        let bounty = Bounty::from(&job);

        assert_eq!(bounty.kind, BountyKind::IsolationVault);
        assert_eq!(bounty.standing, 10);
    }
}

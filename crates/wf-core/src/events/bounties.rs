use std::collections::HashMap;

use chrono::{DateTime, Utc};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use wf_data::{BountyReward, BountyTables, store_item_to_type};
use wf_worldstate::{Bounty, BountyBoard, BountyKind, WorldState};

use super::CoreEvent;
use super::rewards::counted_label;
use crate::account::{Account, WorldOfferOwnership};
use crate::catalog::{Catalog, display_name_from_path, is_part};
use crate::identity::{ItemKind, ItemRecord, ItemTable};
use crate::text::thousands;

pub(super) struct BountySyndicate {
    pub(super) tag: &'static str,
    pub(super) job_directory: &'static str,
    paid_in: &'static str,
    pub(super) isolation_vaults: bool,
}

pub(super) const BOUNTY_SYNDICATES: [BountySyndicate; 3] = [
    BountySyndicate {
        tag: "CetusSyndicate",
        job_directory: "/Lotus/Types/Gameplay/Eidolon/Jobs/",
        paid_in: "Standing",
        isolation_vaults: false,
    },
    BountySyndicate {
        tag: "SolarisSyndicate",
        job_directory: "/Lotus/Types/Gameplay/Venus/Jobs/",
        paid_in: "Standing",
        isolation_vaults: false,
    },
    BountySyndicate {
        tag: "EntratiSyndicate",
        job_directory: "/Lotus/Types/Gameplay/InfestedMicroplanet/Jobs/",
        paid_in: "Mother Tokens",
        isolation_vaults: true,
    },
];

const ENDO_BUNDLES: [(&str, u32); 2] = [
    (
        "/Lotus/Upgrades/Mods/FusionBundles/UncommonFusionBundle",
        50,
    ),
    ("/Lotus/Upgrades/Mods/FusionBundles/RareFusionBundle", 80),
];

pub(super) const ISOLATION_VAULT: &str = "Isolation Vault";

const CREDITS_DIRECTORY: &str = "/Lotus/Types/PickUps/Credits/";

pub(super) fn endo_per_bundle(item_type: &str) -> Option<u32> {
    ENDO_BUNDLES
        .iter()
        .find(|(bundle, _)| *bundle == item_type)
        .map(|(_, endo)| *endo)
}

fn credits_per_pickup(item_type: &str) -> Option<u32> {
    item_type
        .strip_prefix(CREDITS_DIRECTORY)?
        .strip_suffix("Credits")?
        .parse()
        .ok()
}

pub(super) fn reward_label(record: &ItemRecord, count: u32) -> String {
    let amount = |per_reward: u32| thousands(i64::from(count * per_reward));
    if let Some(endo) = endo_per_bundle(&record.unique_name) {
        format!("{} Endo", amount(endo))
    } else if let Some(credits) = credits_per_pickup(&record.unique_name) {
        format!("{} Credits", amount(credits))
    } else {
        counted_label(i64::from(count), &record.name)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct BountyAlertFilter {
    pub bounty: Option<String>,
    pub reward: Option<String>,
}

impl BountyAlertFilter {
    fn wants_reward(&self, reward: &BountyReward) -> bool {
        self.reward
            .as_ref()
            .is_some_and(|wanted| *wanted == store_item_to_type(&reward.store_item))
    }

    fn matches(&self, bounty: &Bounty, reward_stages: &[Vec<BountyReward>]) -> bool {
        if self.bounty.is_none() && self.reward.is_none() {
            return false;
        }

        let bounty_matches = self.bounty.as_ref().is_none_or(
            |wanted| matches!(&bounty.kind, BountyKind::Job(job_type) if job_type == wanted),
        );
        let reward_matches = self.reward.is_none()
            || reward_stages
                .iter()
                .flatten()
                .any(|reward| self.wants_reward(reward));
        bounty_matches && reward_matches
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct BountyRotationAlertFilter {
    pub syndicate: String,
    pub isolation_vaults: bool,
    pub rotation: char,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct WorldBountyRotation {
    pub label: String,
    pub alerting: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct WorldBountyReward {
    pub label: String,
    pub image_name: Option<String>,
    pub chance: f64,
    pub wanted: bool,
    pub ownership: Option<WorldOfferOwnership>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct WorldBounty {
    pub key: String,
    pub name: String,
    pub level_range: String,
    pub payout: String,
    pub reward_rotation: Option<char>,
    pub rewards: Vec<WorldBountyReward>,
    pub alerting: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct WorldBountyBoard {
    pub syndicate_tag: String,
    pub syndicate: String,
    pub expiry: DateTime<Utc>,
    pub rotations: Vec<WorldBountyRotation>,
    pub bounties: Vec<WorldBounty>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WorldBountyAlert {
    pub syndicate: String,
    pub bounties: Vec<String>,
    pub rewards: Vec<String>,
    pub rotations: Vec<String>,
    pub expiry: DateTime<Utc>,
    pub remaining_secs: i64,
}

pub(super) fn syndicate_name(catalog: &Catalog, tag: &str) -> String {
    catalog
        .data()
        .syndicates()
        .iter()
        .find(|syndicate| syndicate.tag == tag)
        .map_or_else(|| tag.to_owned(), |syndicate| syndicate.name.clone())
}

fn bounty_name(tables: &BountyTables, kind: &BountyKind) -> String {
    match kind {
        BountyKind::Job(job_type) => tables
            .name(job_type)
            .map_or_else(|| display_name_from_path(job_type), str::to_owned),
        BountyKind::IsolationVault => ISOLATION_VAULT.to_owned(),
    }
}

pub(super) fn reward_image_name(record: &ItemRecord) -> Option<String> {
    if record.unique_name.starts_with(CREDITS_DIRECTORY) {
        return Some("game/credits.png".to_owned());
    }

    record.image_name.clone()
}

struct Holdings<'a> {
    catalog: &'a Catalog,
    items: &'a ItemTable,
    account: Option<&'a Account>,
}

impl Holdings<'_> {
    fn ownership(&self, record: &ItemRecord) -> Option<WorldOfferOwnership> {
        let account = self.account?;
        let built_item = self
            .catalog
            .component_for_stock(&record.unique_name)
            .filter(|(_, component)| is_part(component))
            .map(|(item, _)| item)
            .or_else(|| self.catalog.item(&record.unique_name))
            .filter(|item| item.masterable());
        match (built_item, &record.kind) {
            (Some(item), _) => Some(account.world_offer_ownership(&item.unique_name, self.catalog)),
            (None, ItemKind::Upgrade { .. }) => {
                Some(account.world_offer_ownership(&record.unique_name, self.catalog))
            }
            (None, _) => None,
        }
    }
}

fn world_bounty_rewards(
    reward_stages: &[Vec<BountyReward>],
    holdings: &Holdings,
    matching: &[&BountyAlertFilter],
) -> Vec<WorldBountyReward> {
    let mut listed: IndexMap<(&str, u32), &BountyReward> = IndexMap::new();
    for reward in reward_stages.iter().rev().flatten() {
        listed
            .entry((&reward.store_item, reward.item_count))
            .or_insert(reward);
    }

    let mut listed: Vec<&BountyReward> = listed.into_values().collect();
    listed.sort_by(|a, b| a.probability.total_cmp(&b.probability));

    listed
        .into_iter()
        .map(|reward| {
            let record = holdings.items.resolve(&reward.store_item);
            WorldBountyReward {
                label: reward_label(&record, reward.item_count),
                image_name: reward_image_name(&record),
                chance: reward.probability,
                wanted: matching.iter().any(|filter| filter.wants_reward(reward)),
                ownership: holdings.ownership(&record),
            }
        })
        .collect()
}

fn world_bounty(
    board: &BountyBoard,
    bounty: &Bounty,
    group_rotation: Option<char>,
    holdings: &Holdings,
    filters: &[BountyAlertFilter],
) -> WorldBounty {
    let tables = holdings.catalog.data().bounty_tables();
    let reward_stages = tables.reward_stages(&bounty.reward_deck);
    let matching: Vec<&BountyAlertFilter> = filters
        .iter()
        .filter(|filter| filter.matches(bounty, reward_stages))
        .collect();
    let (min_level, max_level) = bounty.levels;
    let paid_in = BOUNTY_SYNDICATES
        .iter()
        .find(|syndicate| syndicate.tag == board.syndicate_tag)
        .map_or("Standing", |syndicate| syndicate.paid_in);

    WorldBounty {
        key: format!(
            "{}:{}:{min_level}@{}",
            board.syndicate_tag,
            bounty.reward_deck,
            board.expiry.timestamp()
        ),
        name: bounty_name(tables, &bounty.kind),
        level_range: if min_level == max_level {
            min_level.to_string()
        } else {
            format!("{min_level}-{max_level}")
        },
        payout: format!("{} {paid_in}", thousands(i64::from(bounty.standing))),
        reward_rotation: rotating_letter(tables, bounty)
            .filter(|rotation| Some(*rotation) != group_rotation),
        rewards: world_bounty_rewards(reward_stages, holdings, &matching),
        alerting: !matching.is_empty(),
    }
}

fn rotating_letter(tables: &BountyTables, bounty: &Bounty) -> Option<char> {
    bounty
        .reward_rotation
        .filter(|_| !tables.is_only_table_of_tier(&bounty.reward_deck))
}

fn is_vault(bounty: &Bounty) -> bool {
    bounty.kind == BountyKind::IsolationVault
}

fn group_rotation(
    tables: &BountyTables,
    bounties: &[Bounty],
    isolation_vaults: bool,
) -> Option<char> {
    let mut counts: IndexMap<char, usize> = IndexMap::new();
    let group = bounties
        .iter()
        .filter(|bounty| is_vault(bounty) == isolation_vaults);
    for rotation in group.filter_map(|bounty| rotating_letter(tables, bounty)) {
        *counts.entry(rotation).or_default() += 1;
    }

    counts
        .into_iter()
        .rev()
        .max_by_key(|&(_, count)| count)
        .map(|(rotation, _)| rotation)
}

pub(crate) fn world_bounty_boards(
    world: &WorldState,
    catalog: &Catalog,
    items: &ItemTable,
    account: Option<&Account>,
    filters: &[BountyAlertFilter],
    rotation_filters: &[BountyRotationAlertFilter],
    now: DateTime<Utc>,
) -> Vec<WorldBountyBoard> {
    let holdings = Holdings {
        catalog,
        items,
        account,
    };
    let position = |board: &BountyBoard| {
        BOUNTY_SYNDICATES
            .iter()
            .position(|syndicate| syndicate.tag == board.syndicate_tag)
            .unwrap_or(BOUNTY_SYNDICATES.len())
    };
    let mut boards = world.bounty_boards(now);
    boards.sort_by_key(position);
    let tables = catalog.data().bounty_tables();

    boards
        .iter()
        .map(|board| {
            let group_rotations = [false, true]
                .map(|isolation_vaults| group_rotation(tables, &board.bounties, isolation_vaults));
            let bounties: Vec<WorldBounty> = board
                .bounties
                .iter()
                .map(|bounty| {
                    let group_rotation = group_rotations[usize::from(is_vault(bounty))];
                    world_bounty(board, bounty, group_rotation, &holdings, filters)
                })
                .collect();
            let rotations: Vec<WorldBountyRotation> = [false, true]
                .into_iter()
                .zip(group_rotations)
                .filter_map(|(isolation_vaults, rotation)| {
                    let rotation = rotation?;
                    Some(WorldBountyRotation {
                        label: if isolation_vaults {
                            format!("{ISOLATION_VAULT} rotation {rotation}")
                        } else {
                            format!("Rotation {rotation}")
                        },
                        alerting: rotation_filters.iter().any(|filter| {
                            filter.syndicate == board.syndicate_tag
                                && filter.isolation_vaults == isolation_vaults
                                && filter.rotation == rotation
                        }),
                    })
                })
                .collect();

            WorldBountyBoard {
                syndicate_tag: board.syndicate_tag.clone(),
                syndicate: syndicate_name(catalog, &board.syndicate_tag),
                expiry: board.expiry,
                rotations,
                bounties,
            }
        })
        .collect()
}

impl WorldBountyAlert {
    fn of(
        board: &WorldBountyBoard,
        bounties: &[&WorldBounty],
        rotations: Vec<String>,
        now: DateTime<Utc>,
    ) -> Self {
        let rewards: IndexSet<String> = bounties
            .iter()
            .flat_map(|bounty| &bounty.rewards)
            .filter(|reward| reward.wanted)
            .map(|reward| reward.label.clone())
            .collect();

        Self {
            syndicate: board.syndicate.clone(),
            bounties: bounties
                .iter()
                .map(|bounty| format!("{} ({})", bounty.name, bounty.level_range))
                .collect(),
            rewards: rewards.into_iter().collect(),
            rotations,
            expiry: board.expiry,
            remaining_secs: board.expiry.signed_duration_since(now).num_seconds(),
        }
    }
}

#[derive(Default)]
pub(crate) struct BountyAnnouncer {
    announced_until: HashMap<String, DateTime<Utc>>,
}

impl BountyAnnouncer {
    fn first_sight(&mut self, key: String, until: DateTime<Utc>) -> bool {
        self.announced_until.insert(key, until).is_none()
    }

    pub(crate) fn announce(
        &mut self,
        boards: &[WorldBountyBoard],
        first_poll: bool,
        now: DateTime<Utc>,
    ) -> Vec<CoreEvent> {
        self.announced_until.retain(|_, until| *until > now);

        let mut alerts = Vec::new();
        for board in boards {
            let unseen: Vec<&WorldBounty> = board
                .bounties
                .iter()
                .filter(|bounty| bounty.alerting)
                .filter(|bounty| self.first_sight(bounty.key.clone(), board.expiry))
                .collect();
            let rotations: Vec<String> = board
                .rotations
                .iter()
                .filter(|rotation| rotation.alerting)
                .filter(|rotation| {
                    let key = format!(
                        "{}:{}@{}",
                        board.syndicate_tag,
                        rotation.label,
                        board.expiry.timestamp()
                    );
                    self.first_sight(key, board.expiry)
                })
                .map(|rotation| rotation.label.clone())
                .collect();
            if !first_poll && (!unseen.is_empty() || !rotations.is_empty()) {
                alerts.push(CoreEvent::WorldBountyAlert {
                    alert: WorldBountyAlert::of(board, &unseen, rotations, now),
                });
            }
        }

        alerts
    }
}

#[cfg(test)]
pub(super) mod tests {
    use wf_data::{Dictionary, GameData};

    use super::*;
    use crate::catalog::fixtures::{self, at};

    const SPY: &str = "/Lotus/Types/Gameplay/Venus/Jobs/VenusIntelJobSpy";
    const WISP: &str = "/Lotus/Types/Items/MiscItems/CetusWispItem";
    const WORLD: &str = r#"{"SyndicateMissions":[
        {"_id":{"$oid":"6a9f07790000000000000002"},"Tag":"EntratiSyndicate",
         "Activation":{"$date":{"$numberLong":"1000"}},"Expiry":{"$date":{"$numberLong":"5000"}},
         "Jobs":[{"rewards":"/Lotus/Types/Game/MissionDecks/DeimosMissionRewards/VaultBountyTierATableCRewards",
                  "masteryReq":5,"minEnemyLevel":30,"maxEnemyLevel":40,"xpAmounts":[2,2,2,4]}]},
        {"_id":{"$oid":"6a9f07790000000000000033"},"Tag":"SolarisSyndicate",
         "Activation":{"$date":{"$numberLong":"1000"}},"Expiry":{"$date":{"$numberLong":"5000"}},
         "Jobs":[{"jobType":"/Lotus/Types/Gameplay/Venus/Jobs/VenusIntelJobSpy",
                  "rewards":"/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/VenusTierBTableBRewards",
                  "masteryReq":1,"minEnemyLevel":10,"maxEnemyLevel":30,"xpAmounts":[720,720,720]},
                 {"jobType":"/Lotus/Types/Gameplay/Venus/Jobs/Unlisted",
                  "rewards":"/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/VenusTierBTableBRewards",
                  "masteryReq":10,"minEnemyLevel":100,"maxEnemyLevel":100,"xpAmounts":[840]},
                 {"jobType":"/Lotus/Types/Gameplay/Venus/Jobs/Unlisted",
                  "rewards":"/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/VenusTierCTableARewards",
                  "masteryReq":2,"minEnemyLevel":20,"maxEnemyLevel":40,"xpAmounts":[600]}]}
    ]}"#;
    const REWARDS: &str = r#"{
        "/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/VenusTierBTableBRewards": [
            [{"type":"/Lotus/StoreItems/Types/Items/MiscItems/Cryotic","itemCount":100,"probability":0.5}],
            [{"type":"/Lotus/StoreItems/Types/Items/MiscItems/Cryotic","itemCount":100,"probability":0.3},
             {"type":"/Lotus/StoreItems/Types/Items/MiscItems/CetusWispItem","itemCount":2,"probability":0.2},
             {"type":"/Lotus/StoreItems/Upgrades/Mods/FusionBundles/UncommonFusionBundle","itemCount":30,"probability":0.5}]
        ],
        "/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/VenusTierBTableARewards": [],
        "/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/VenusTierCTableBRewards": [],
        "/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/VenusTierCTableARewards": [
            [{"type":"/Lotus/StoreItems/Types/PickUps/Credits/1500Credits","itemCount":3,"probability":1.0}]
        ]
    }"#;
    const BOUNTIES: &str = r#"{
        "/Lotus/Types/Gameplay/Venus/Jobs/VenusIntelJobSpy": {"name":"/Lotus/Language/SolarisJobs/IntelJobSpyTitle"},
        "/Lotus/Types/Gameplay/Zariman/Jobs/Elsewhere": {"name":"/Lotus/Language/SolarisJobs/IntelJobSpyTitle"}
    }"#;
    const DICTIONARY: &str =
        r#"{"/Lotus/Language/SolarisJobs/IntelJobSpyTitle":"FINANCIAL LIBERATION"}"#;

    pub(in crate::events) fn catalog() -> Catalog {
        let dictionary = Dictionary::from_json(DICTIONARY).unwrap();
        let tables = BountyTables::from_json(BOUNTIES, REWARDS, &dictionary).unwrap();
        Catalog::new(
            GameData::from_json("[]", "[]", "[]")
                .unwrap()
                .with_bounty_tables(tables),
        )
    }

    fn boards_with(
        filters: &[BountyAlertFilter],
        rotation_filters: &[BountyRotationAlertFilter],
    ) -> Vec<WorldBountyBoard> {
        let world = WorldState::parse(WORLD).unwrap();
        world_bounty_boards(
            &world,
            &catalog(),
            &ItemTable::default(),
            None,
            filters,
            rotation_filters,
            at(2000),
        )
    }

    fn boards(filters: &[BountyAlertFilter]) -> Vec<WorldBountyBoard> {
        boards_with(filters, &[])
    }

    fn filter(bounty: Option<&str>, reward: Option<&str>) -> BountyAlertFilter {
        BountyAlertFilter {
            bounty: bounty.map(str::to_owned),
            reward: reward.map(str::to_owned),
        }
    }

    #[test]
    fn named_boards_in_hub_order() {
        let boards = boards(&[]);
        let [spy, unlisted, credits] = &boards[0].bounties[..] else {
            panic!("three Solaris bounties expected");
        };
        let vault = &boards[1].bounties[0];

        assert_eq!(boards[0].syndicate_tag, "SolarisSyndicate");
        assert_eq!(spy.name, "Financial Liberation");
        assert_eq!(spy.level_range, "10-30");
        assert_eq!(spy.payout, "2,160 Standing");
        assert_eq!(unlisted.name, "Unlisted");
        assert_eq!(unlisted.level_range, "100");
        assert_ne!(unlisted.key, spy.key);
        assert_eq!(credits.rewards[0].label, "4,500 Credits");
        assert_eq!(
            credits.rewards[0].image_name.as_deref(),
            Some("game/credits.png")
        );
        assert_eq!(vault.name, "Isolation Vault");
        assert_eq!(vault.payout, "10 Mother Tokens");
    }

    #[test]
    fn rotation_per_group_and_own_letter_only_when_it_differs() {
        let boards = boards(&[]);
        let [spy, _, other_rotation] = &boards[0].bounties[..] else {
            panic!("three Solaris bounties expected");
        };
        let vault = &boards[1].bounties[0];

        assert_eq!(boards[0].rotations[0].label, "Rotation B");
        assert_eq!(spy.reward_rotation, None);
        assert_eq!(other_rotation.reward_rotation, Some('A'));
        assert_eq!(boards[1].rotations[0].label, "Isolation Vault rotation C");
        assert_eq!(vault.reward_rotation, None);
    }

    #[test]
    fn rewards_once_rarest_first_with_latest_stage_chance() {
        let boards = boards(&[filter(None, Some(WISP))]);
        let rewards: Vec<_> = boards[0].bounties[0]
            .rewards
            .iter()
            .map(|reward| (reward.label.as_str(), reward.chance, reward.wanted))
            .collect();

        assert_eq!(
            rewards,
            [
                ("2 x Cetus Wisp Item", 0.2, true),
                ("100 x Cryotic", 0.3, false),
                ("1,500 Endo", 0.5, false)
            ]
        );
    }

    #[test]
    fn alerting_rows() {
        let alerting = |filters: &[BountyAlertFilter]| -> Vec<bool> {
            boards(filters)
                .iter()
                .flat_map(|board| &board.bounties)
                .map(|bounty| bounty.alerting)
                .collect()
        };

        assert_eq!(alerting(&[filter(None, None)]), [false; 4]);
        assert_eq!(
            alerting(&[filter(Some(SPY), None)]),
            [true, false, false, false]
        );
        assert_eq!(
            alerting(&[filter(None, Some(WISP))]),
            [true, true, false, false]
        );
        assert_eq!(
            alerting(&[filter(Some(SPY), Some(WISP))]),
            [true, false, false, false]
        );
        assert_eq!(
            alerting(&[filter(Some("/Lotus/Other"), Some(WISP))]),
            [false; 4]
        );
    }

    #[test]
    fn alerting_bounties_announced_once_per_rotation() {
        let wisp = boards(&[filter(None, Some(WISP))]);
        let mut announcer = BountyAnnouncer::default();
        let mut alerted = |first_poll, now_ms| -> Vec<Vec<String>> {
            announcer
                .announce(&wisp, first_poll, at(now_ms))
                .into_iter()
                .map(|event| match event {
                    CoreEvent::WorldBountyAlert { alert } => {
                        assert_eq!(alert.rewards, ["2 x Cetus Wisp Item"]);
                        alert.bounties
                    }
                    other => panic!("unexpected event {other:?}"),
                })
                .collect()
        };

        assert_eq!(
            alerted(false, 2000),
            [["Financial Liberation (10-30)", "Unlisted (100)"]]
        );
        assert!(alerted(false, 3000).is_empty());
        assert!(alerted(true, 12_000).is_empty());
    }

    #[test]
    fn rotation_alert_for_the_letter_of_one_group() {
        let boards_for = |syndicate: &str, isolation_vaults, rotation| {
            let filter = BountyRotationAlertFilter {
                syndicate: syndicate.to_owned(),
                isolation_vaults,
                rotation,
            };
            boards_with(&[], &[filter])
        };
        let alerting = |syndicate, isolation_vaults, rotation| -> Vec<bool> {
            boards_for(syndicate, isolation_vaults, rotation)
                .iter()
                .map(|board| board.rotations.iter().any(|rotation| rotation.alerting))
                .collect()
        };
        let solaris_b = boards_for("SolarisSyndicate", false, 'B');
        let mut announcer = BountyAnnouncer::default();

        assert_eq!(alerting("SolarisSyndicate", false, 'B'), [true, false]);
        assert_eq!(alerting("SolarisSyndicate", false, 'A'), [false, false]);
        assert_eq!(alerting("EntratiSyndicate", true, 'C'), [false, true]);
        assert_eq!(alerting("EntratiSyndicate", false, 'C'), [false, false]);

        match &announcer.announce(&solaris_b, false, at(2000))[..] {
            [CoreEvent::WorldBountyAlert { alert }] => {
                assert_eq!(alert.rotations, ["Rotation B"]);
                assert!(alert.bounties.is_empty(), "{:?}", alert.bounties);
            }
            other => panic!("unexpected events {other:?}"),
        }

        assert!(announcer.announce(&solaris_b, false, at(3000)).is_empty());
    }

    #[test]
    fn group_rotation_tie_goes_to_the_lowest_tier() {
        let bounty = |kind, rotation| Bounty {
            kind,
            reward_deck: String::new(),
            reward_rotation: Some(rotation),
            levels: (5, 15),
            standing: 0,
        };
        let job = |rotation| bounty(BountyKind::Job(SPY.to_owned()), rotation);
        let board = [
            job('B'),
            job('A'),
            job('A'),
            job('B'),
            bounty(BountyKind::IsolationVault, 'A'),
        ];

        assert_eq!(
            group_rotation(&BountyTables::default(), &board, false),
            Some('B')
        );
    }

    #[test]
    fn ownership_of_what_a_reward_builds() {
        let catalog = fixtures::catalog();
        let items = ItemTable::build(&catalog);
        let account = Account::new(fixtures::inventory_with(|_| {}), &catalog, &items);
        let excalibur = catalog.item(fixtures::EXCALIBUR).unwrap();
        let part = excalibur
            .components
            .iter()
            .flatten()
            .find(|component| component.unique_name.ends_with("Component"))
            .unwrap();
        let part = &part.unique_name.replace("Component", "Blueprint");
        let ownership = |account, item_type: &str| {
            Holdings {
                catalog: &catalog,
                items: &items,
                account,
            }
            .ownership(&items.resolve(item_type))
        };

        assert_eq!(
            ownership(Some(&account), part),
            Some(WorldOfferOwnership::Mastered)
        );
        assert_eq!(ownership(Some(&account), WISP), None);
        assert_eq!(ownership(None, part), None);
    }
}

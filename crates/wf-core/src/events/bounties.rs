use std::collections::{BTreeSet, HashMap};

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

struct BountySyndicate {
    tag: &'static str,
    job_directory: &'static str,
    paid_in: &'static str,
}

const BOUNTY_SYNDICATES: [BountySyndicate; 3] = [
    BountySyndicate {
        tag: "CetusSyndicate",
        job_directory: "/Lotus/Types/Gameplay/Eidolon/Jobs/",
        paid_in: "Standing",
    },
    BountySyndicate {
        tag: "SolarisSyndicate",
        job_directory: "/Lotus/Types/Gameplay/Venus/Jobs/",
        paid_in: "Standing",
    },
    BountySyndicate {
        tag: "EntratiSyndicate",
        job_directory: "/Lotus/Types/Gameplay/InfestedMicroplanet/Jobs/",
        paid_in: "Mother Tokens",
    },
];

const ENDO_BUNDLES: [(&str, u32); 2] = [
    (
        "/Lotus/Upgrades/Mods/FusionBundles/UncommonFusionBundle",
        50,
    ),
    ("/Lotus/Upgrades/Mods/FusionBundles/RareFusionBundle", 80),
];

const CREDITS_DIRECTORY: &str = "/Lotus/Types/PickUps/Credits/";

fn endo_per_bundle(item_type: &str) -> Option<u32> {
    ENDO_BUNDLES
        .iter()
        .find(|(bundle, _)| *bundle == item_type)
        .map(|(_, endo)| *endo)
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
    pub reward_rotation: Option<char>,
    pub bounties: Vec<WorldBounty>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WorldBountyAlert {
    pub syndicate: String,
    pub bounties: Vec<String>,
    pub rewards: Vec<String>,
    pub expiry: DateTime<Utc>,
    pub remaining_secs: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct BountyAlertOption {
    pub value: String,
    pub name: String,
    pub image_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct BountyAlertOptions {
    pub bounties: Vec<BountyAlertOption>,
    pub rewards: Vec<BountyAlertOption>,
}

fn syndicate_name(catalog: &Catalog, tag: &str) -> String {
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
        BountyKind::IsolationVault => "Isolation Vault".to_owned(),
    }
}

fn reward_image_name(record: &ItemRecord) -> Option<String> {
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
            let label = match endo_per_bundle(&record.unique_name) {
                Some(endo) => format!("{} Endo", thousands(i64::from(reward.item_count * endo))),
                None => counted_label(i64::from(reward.item_count), &record.name),
            };
            WorldBountyReward {
                label,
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
        reward_rotation: bounty.reward_rotation,
        rewards: world_bounty_rewards(reward_stages, holdings, &matching),
        alerting: !matching.is_empty(),
    }
}

fn most_common_rotation(bounties: &[Bounty]) -> Option<char> {
    let mut counts: IndexMap<char, usize> = IndexMap::new();
    for rotation in bounties.iter().filter_map(|bounty| bounty.reward_rotation) {
        *counts.entry(rotation).or_default() += 1;
    }

    counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(rotation, _)| rotation)
}

pub(crate) fn world_bounty_boards(
    world: &WorldState,
    catalog: &Catalog,
    items: &ItemTable,
    account: Option<&Account>,
    filters: &[BountyAlertFilter],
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

    boards
        .iter()
        .map(|board| {
            let reward_rotation = most_common_rotation(&board.bounties);
            let mut bounties: Vec<WorldBounty> = board
                .bounties
                .iter()
                .map(|bounty| world_bounty(board, bounty, &holdings, filters))
                .collect();
            for bounty in &mut bounties {
                if bounty.reward_rotation == reward_rotation {
                    bounty.reward_rotation = None;
                }
            }

            WorldBountyBoard {
                syndicate_tag: board.syndicate_tag.clone(),
                syndicate: syndicate_name(catalog, &board.syndicate_tag),
                expiry: board.expiry,
                reward_rotation,
                bounties,
            }
        })
        .collect()
}

impl WorldBountyAlert {
    fn of(board: &WorldBountyBoard, bounties: &[&WorldBounty], now: DateTime<Utc>) -> Self {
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
                .filter(|bounty| {
                    self.announced_until
                        .insert(bounty.key.clone(), board.expiry)
                        .is_none()
                })
                .collect();
            if !first_poll && !unseen.is_empty() {
                alerts.push(CoreEvent::WorldBountyAlert {
                    alert: WorldBountyAlert::of(board, &unseen, now),
                });
            }
        }

        alerts
    }
}

fn sorted_by_name(mut options: Vec<BountyAlertOption>) -> Vec<BountyAlertOption> {
    options.sort_by(|a, b| a.name.cmp(&b.name));
    options
}

pub(crate) fn bounty_alert_options(catalog: &Catalog, items: &ItemTable) -> BountyAlertOptions {
    let tables = catalog.data().bounty_tables();
    let bounties = tables
        .names()
        .filter_map(|(job_type, name)| {
            let syndicate = BOUNTY_SYNDICATES
                .iter()
                .find(|syndicate| job_type.starts_with(syndicate.job_directory))?;
            Some(BountyAlertOption {
                value: job_type.to_owned(),
                name: format!("{}: {name}", syndicate_name(catalog, syndicate.tag)),
                image_name: None,
            })
        })
        .collect();
    let rewards = tables
        .rewards()
        .map(|reward| store_item_to_type(&reward.store_item))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|item_type| {
            let record = items.resolve(&item_type);
            BountyAlertOption {
                name: match endo_per_bundle(&item_type) {
                    Some(endo) => format!("Endo ({endo} per bundle)"),
                    None => record.name.clone(),
                },
                image_name: reward_image_name(&record),
                value: item_type,
            }
        })
        .collect();

    BountyAlertOptions {
        bounties: sorted_by_name(bounties),
        rewards: sorted_by_name(rewards),
    }
}

#[cfg(test)]
mod tests {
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
        "/Lotus/Types/Game/MissionDecks/VenusJobMissionRewards/VenusTierCTableARewards": [
            [{"type":"/Lotus/StoreItems/Types/PickUps/Credits/1500Credits","itemCount":1,"probability":1.0}]
        ]
    }"#;
    const BOUNTIES: &str = r#"{
        "/Lotus/Types/Gameplay/Venus/Jobs/VenusIntelJobSpy": {"name":"/Lotus/Language/SolarisJobs/IntelJobSpyTitle"},
        "/Lotus/Types/Gameplay/Zariman/Jobs/Elsewhere": {"name":"/Lotus/Language/SolarisJobs/IntelJobSpyTitle"}
    }"#;
    const DICTIONARY: &str =
        r#"{"/Lotus/Language/SolarisJobs/IntelJobSpyTitle":"FINANCIAL LIBERATION"}"#;

    fn catalog() -> Catalog {
        let dictionary = Dictionary::from_json(DICTIONARY).unwrap();
        let tables = BountyTables::from_json(BOUNTIES, REWARDS, &dictionary).unwrap();
        Catalog::new(
            GameData::from_json("[]", "[]", "[]")
                .unwrap()
                .with_bounty_tables(tables),
        )
    }

    fn boards_at(filters: &[BountyAlertFilter], now_ms: i64) -> Vec<WorldBountyBoard> {
        let world = WorldState::parse(WORLD).unwrap();
        world_bounty_boards(
            &world,
            &catalog(),
            &ItemTable::default(),
            None,
            filters,
            at(now_ms),
        )
    }

    fn boards(filters: &[BountyAlertFilter]) -> Vec<WorldBountyBoard> {
        boards_at(filters, 2000)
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
        let [spy, unlisted, other_rotation] = &boards[0].bounties[..] else {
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
        assert_eq!(boards[0].reward_rotation, Some('B'));
        assert_eq!(spy.reward_rotation, None);
        assert_eq!(other_rotation.reward_rotation, Some('A'));
        assert_eq!(
            other_rotation.rewards[0].image_name.as_deref(),
            Some("game/credits.png")
        );
        assert_eq!(vault.name, "Isolation Vault");
        assert_eq!(vault.payout, "10 Mother Tokens");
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

    #[test]
    fn alert_options_of_the_three_hubs() {
        let options = bounty_alert_options(&catalog(), &ItemTable::default());
        let names = |options: &[BountyAlertOption]| -> Vec<String> {
            options.iter().map(|option| option.name.clone()).collect()
        };

        assert_eq!(
            names(&options.bounties),
            ["SolarisSyndicate: Financial Liberation"]
        );
        assert_eq!(
            names(&options.rewards),
            [
                "1500 Credits",
                "Cetus Wisp Item",
                "Cryotic",
                "Endo (50 per bundle)"
            ]
        );
    }
}

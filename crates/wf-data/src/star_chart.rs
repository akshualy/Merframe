use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Deserialize;

use crate::error::{DataError, Result};

const JUNCTION_NODE_TYPE: u32 = 7;
const COUNTED_NODE_TYPES: [u32; 2] = [0, 4];
const LAST_COUNTED_SYSTEM: u32 = 18;
const RAILJACK_MISSION: &str = "MT_RAILJACK";
const JUNCTION_MASTERY_XP: u32 = 1000;

const NEVER_COUNTED: [&str; 9] = [
    "NokkoColony",
    "SolNode701",
    "SolNode705",
    "SolNode715",
    "SolNode716",
    "SolNode717",
    "SolNode718",
    "SolNode719",
    "SolNode721",
];

const QUEST_NAMES: [(&str, &str); 7] = [
    (
        "/Lotus/Types/Keys/Chimera/ChimeraKeyChain",
        "Chimera Prologue",
    ),
    (
        "/Lotus/Types/Keys/GlassQuest/GlassQuestKeyChain",
        "Saya's Vigil",
    ),
    (
        "/Lotus/Types/Keys/InfestedMicroplanetQuest/InfestedMicroplanetQuestKeyChain",
        "Heart of Deimos",
    ),
    (
        "/Lotus/Types/Keys/OrokinMoonQuest/OrokinMoonQuestKeyChain",
        "The Second Dream",
    ),
    (
        "/Lotus/Types/Keys/SentientQuest/SentientQuestKeyChain",
        "Natah",
    ),
    (
        "/Lotus/Types/Keys/TauFornaxQuest/TauFornaxQuestKeyChain",
        "Tau",
    ),
    (
        "/Lotus/Types/Keys/WarWithinQuest/WarWithinQuestKeyChain",
        "The War Within",
    ),
];

const UNLISTED_QUESTS: [(&str, &str); 2] = [
    (
        "SolNode451",
        "/Lotus/Types/Keys/GlassQuest/GlassQuestKeyChain",
    ),
    ("SolNode740", "/Lotus/Types/Keys/Chimera/ChimeraKeyChain"),
];

const UNLISTED_UNLOCKERS: [(&str, &str); 9] = [
    ("CeresToJupiterJunction", "SolNode710"),
    ("ClanNode8", "SolNode14"),
    ("SolNode113", "EarthToMarsJunction"),
    ("SolNode126", "SolNode100"),
    ("SolNode239", "EarthToVenusJunction"),
    ("SolNode26", "SolNode63"),
    ("SolNode59", "SolNode26"),
    ("SolNode66", "SolNode107"),
    ("SolNode87", "SolNode53"),
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRegionNode {
    system_index: u32,
    node_type: u32,
    mastery_req: u32,
    mission_type: String,
    mastery_exp: u32,
    quest_req: Option<String>,
    misc_item_fee: Option<RawEntryFee>,
    next_nodes: Vec<String>,
    #[serde(default)]
    hidden: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawEntryFee {
    item_type: String,
    item_count: u32,
}

impl RawRegionNode {
    fn junction(&self) -> bool {
        self.node_type == JUNCTION_NODE_TYPE
    }

    fn counted(&self, node_id: &str) -> bool {
        COUNTED_NODE_TYPES.contains(&self.node_type)
            && self.system_index <= LAST_COUNTED_SYSTEM
            && !self.hidden
            && self.mission_type != RAILJACK_MISSION
            && !NEVER_COUNTED.contains(&node_id)
    }

    fn listed(&self, node_id: &str) -> bool {
        self.junction() || self.mastery_exp > 0 || self.counted(node_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarChartQuest {
    pub key: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarChartEntryFee {
    pub item: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarChartNode {
    pub junction: bool,
    pub counted: bool,
    pub mastery_xp: u32,
    pub unlocked_by: Vec<String>,
    pub mastery_rank: Option<u32>,
    pub quest: Option<StarChartQuest>,
    pub entry_fee: Option<StarChartEntryFee>,
}

impl StarChartNode {
    pub fn masterable(&self) -> bool {
        !self.junction && self.mastery_xp > 0
    }
}

struct RegionLinks<'a> {
    regions: &'a HashMap<String, RawRegionNode>,
    leading_to: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> RegionLinks<'a> {
    fn new(regions: &'a HashMap<String, RawRegionNode>) -> Self {
        let mut leading_to: HashMap<&str, Vec<&str>> = HashMap::new();
        for (node_id, node) in regions {
            for next in &node.next_nodes {
                leading_to.entry(next).or_default().push(node_id);
            }
        }

        Self {
            regions,
            leading_to,
        }
    }

    fn listed(&self, node_id: &str) -> bool {
        self.regions
            .get(node_id)
            .is_some_and(|node| node.listed(node_id))
    }

    fn collect_unlockers(
        &self,
        node_id: &str,
        passed: &mut BTreeSet<&'a str>,
        found: &mut BTreeSet<&'a str>,
    ) {
        for unlocker in self.leading_to.get(node_id).into_iter().flatten() {
            if self.listed(unlocker) {
                found.insert(unlocker);
            } else if passed.insert(unlocker) {
                self.collect_unlockers(unlocker, passed, found);
            }
        }
    }

    fn unlockers(&self, node_id: &str) -> BTreeSet<&'a str> {
        let mut found = BTreeSet::new();
        self.collect_unlockers(node_id, &mut BTreeSet::new(), &mut found);
        found
    }
}

fn quest(node_id: &str, node: &RawRegionNode) -> Option<StarChartQuest> {
    let key = UNLISTED_QUESTS
        .iter()
        .find(|(listed, _)| *listed == node_id)
        .map(|(_, key)| *key)
        .or(node.quest_req.as_deref())?;
    QUEST_NAMES
        .iter()
        .find(|(known, _)| *known == key)
        .map(|&(key, name)| StarChartQuest { key, name })
}

#[derive(Debug, Clone, Default)]
pub struct StarChart {
    nodes: BTreeMap<String, StarChartNode>,
}

impl StarChart {
    pub const EXPORT_FILE: &str = "ExportRegions.json";

    pub fn from_json(export: &str) -> Result<Self> {
        let regions: HashMap<String, RawRegionNode> = serde_json::from_str(export)
            .map_err(|source| DataError::Parse("star chart region", source))?;
        let links = RegionLinks::new(&regions);

        let nodes = regions
            .iter()
            .filter(|(node_id, node)| node.listed(node_id))
            .map(|(node_id, node)| {
                let unlisted: BTreeSet<&str> = UNLISTED_UNLOCKERS
                    .iter()
                    .filter(|(unlocked, _)| unlocked == node_id)
                    .map(|(_, unlocker)| *unlocker)
                    .collect();
                let unlocked_by = if unlisted.is_empty() {
                    links.unlockers(node_id)
                } else {
                    unlisted
                };

                let listed_node = StarChartNode {
                    junction: node.junction(),
                    counted: node.counted(node_id),
                    mastery_xp: if node.junction() {
                        JUNCTION_MASTERY_XP
                    } else {
                        node.mastery_exp
                    },
                    unlocked_by: unlocked_by.into_iter().map(str::to_owned).collect(),
                    mastery_rank: Some(node.mastery_req).filter(|rank| *rank > 0),
                    quest: quest(node_id, node),
                    entry_fee: node.misc_item_fee.as_ref().map(|fee| StarChartEntryFee {
                        item: fee.item_type.clone(),
                        count: fee.item_count,
                    }),
                };
                (node_id.clone(), listed_node)
            })
            .collect();
        Ok(Self { nodes })
    }

    pub fn node(&self, node_id: &str) -> Option<&StarChartNode> {
        self.nodes.get(node_id)
    }

    pub fn nodes(&self) -> impl Iterator<Item = (&str, &StarChartNode)> {
        self.nodes
            .iter()
            .map(|(node_id, node)| (node_id.as_str(), node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGIONS: &str = include_str!("../tests/fixtures/regions.json");

    fn unlockers<'a>(chart: &'a StarChart, node_id: &str) -> &'a [String] {
        &chart.node(node_id).unwrap().unlocked_by
    }

    #[test]
    fn listed_nodes() {
        let chart = StarChart::from_json(REGIONS).unwrap();
        let counted = |node_id: &str| chart.node(node_id).is_some_and(|node| node.counted);
        assert_eq!(chart.nodes().filter(|(_, node)| node.counted).count(), 238);
        assert!(counted("ClanNode0"));
        assert!(counted("SolNode300"));
        for left_out in ["SolNode705", "SolNode230", "SolNode715", "NokkoColony"] {
            assert!(chart.node(left_out).is_none(), "{left_out}");
        }

        let junction = chart.node("EarthToVenusJunction").unwrap();
        assert!(junction.junction && !junction.counted);
        assert_eq!(junction.mastery_xp, 1000);
        assert_eq!(chart.nodes().filter(|(_, node)| node.junction).count(), 13);

        let masterable: Vec<u32> = chart
            .nodes()
            .filter(|(_, node)| node.masterable())
            .map(|(_, node)| node.mastery_xp)
            .collect();
        assert_eq!(masterable.len(), 169);
        assert_eq!(masterable.iter().sum::<u32>(), 14_569);
        assert_eq!(chart.node("SolNode28").unwrap().mastery_xp, 0);
    }

    #[test]
    fn unlockers_and_requirements() {
        let chart = StarChart::from_json(REGIONS).unwrap();
        assert_eq!(unlockers(&chart, "SolNode89"), ["SolNode27"]);
        assert_eq!(unlockers(&chart, "SolNode228"), ["SolNode63"]);
        assert_eq!(unlockers(&chart, "SolNode26"), ["SolNode63"]);
        assert_eq!(unlockers(&chart, "SolNode79"), ["SolNode26", "SolNode85"]);
        for entry_point in ["SolNode27", "SolNode746"] {
            assert!(unlockers(&chart, entry_point).is_empty(), "{entry_point}");
        }

        let oro = chart.node("SolNode24").unwrap();
        assert_eq!(oro.mastery_rank, Some(5));
        let quest = |node_id: &str| {
            chart
                .node(node_id)
                .unwrap()
                .quest
                .as_ref()
                .map(|quest| quest.name)
        };
        assert_eq!(quest("SolNode300"), Some("The Second Dream"));
        assert_eq!(quest("SolNode740"), Some("Chimera Prologue"));
        assert_eq!(quest("SolNode451"), Some("Saya's Vigil"));
        assert_eq!(quest("SolNode27"), None);
        let hades = chart.node("SolNode51").unwrap().entry_fee.as_ref().unwrap();
        assert_eq!(hades.count, 5);
    }
}

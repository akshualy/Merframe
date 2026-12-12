use std::collections::{HashMap, HashSet, VecDeque};

use wf_data::{StarChart, StarChartNode};
use wf_inventory::Inventory;
use wf_worldstate::node_and_planet;

use crate::identity::ItemTable;

use super::{
    CategoryTotals, LevelUpRoute, LevelUpRouteListing, StarChartNodeRequirement,
    StarChartNodeState, StarChartOpenNode, StarChartOpenRegion, StarChartOverview,
    StarChartRouteFilter,
};

const ARBITRATIONS_INTRO: &str = "EliteAlert";
const STEEL_PATH_INTRO: &str = "TeshinHardModeUnlocked";

type ClearedNodes<'a> = (HashSet<&'a str>, HashSet<&'a str>);

fn is_junction(tag: &str) -> bool {
    tag.ends_with("Junction") && tag.contains("To")
}

fn beaten_junctions(inventory: &Inventory) -> ClearedNodes<'_> {
    let mut normal = HashSet::new();
    let mut steel = HashSet::new();
    let junctions = inventory
        .missions
        .iter()
        .filter(|mission| is_junction(&mission.tag));
    for mission in junctions {
        if mission.finished() {
            normal.insert(mission.tag.as_str());
        }

        if mission.completes == 2 || mission.steel_path_finished() {
            steel.insert(mission.tag.as_str());
        }
    }

    (normal, steel)
}

fn mastery_xp(chart: &StarChart, node_id: &str) -> u64 {
    chart
        .node(node_id)
        .map_or_default(|node| u64::from(node.mastery_xp))
}

fn cleared_nodes<'a>(inventory: &'a Inventory, chart: &StarChart) -> ClearedNodes<'a> {
    let mut normal = HashSet::new();
    let mut steel = HashSet::new();
    for mission in &inventory.missions {
        if !chart
            .node(&mission.tag)
            .is_some_and(StarChartNode::masterable)
        {
            continue;
        }

        if mission.finished() {
            normal.insert(mission.tag.as_str());
        }

        if mission.steel_path_finished() {
            steel.insert(mission.tag.as_str());
        }
    }

    (normal, steel)
}

fn cleared_xp(chart: &StarChart, cleared: &HashSet<&str>) -> u64 {
    cleared
        .iter()
        .map(|node_id| mastery_xp(chart, node_id))
        .sum()
}

pub(super) fn star_chart(
    inventory: &Inventory,
    chart: &StarChart,
) -> (
    CategoryTotals,
    CategoryTotals,
    CategoryTotals,
    CategoryTotals,
) {
    let total_junctions = chart.nodes().filter(|(_, node)| node.junction).count();
    let total_nodes = chart.nodes().filter(|(_, node)| node.masterable()).count();
    let (normal, steel) = cleared_nodes(inventory, chart);
    let (junction_normal, junction_steel) = beaten_junctions(inventory);
    (
        CategoryTotals::counted(normal.len(), total_nodes),
        CategoryTotals::counted(steel.len(), total_nodes),
        CategoryTotals::counted(junction_normal.len(), total_junctions),
        CategoryTotals::counted(junction_steel.len(), total_junctions),
    )
}

pub(super) fn star_chart_xp(inventory: &Inventory, chart: &StarChart) -> u64 {
    let (normal, steel) = cleared_nodes(inventory, chart);
    let (junction_normal, junction_steel) = beaten_junctions(inventory);
    [normal, steel, junction_normal, junction_steel]
        .iter()
        .map(|cleared| cleared_xp(chart, cleared))
        .sum()
}

fn open_route(
    kind: &'static str,
    label: &'static str,
    unit: &'static str,
    filter: StarChartRouteFilter,
    open_xp: impl Iterator<Item = u64>,
) -> LevelUpRoute {
    let (count, xp_available) = open_xp.fold((0, 0), |(count, total), xp| (count + 1, total + xp));
    LevelUpRoute {
        kind,
        label,
        unit,
        count,
        xp_available,
        listing: LevelUpRouteListing::StarChart(filter),
    }
}

fn uncleared<'a>(
    chart: &'a StarChart,
    junctions: bool,
    cleared: &'a HashSet<&str>,
) -> impl Iterator<Item = u64> + 'a {
    chart
        .nodes()
        .filter(move |(_, node)| node.junction == junctions && node.mastery_xp > 0)
        .filter(|(node_id, _)| !cleared.contains(node_id))
        .map(|(_, node)| u64::from(node.mastery_xp))
}

pub(super) fn routes(inventory: &Inventory, chart: &StarChart) -> [LevelUpRoute; 4] {
    let (cleared_normal, cleared_steel) = cleared_nodes(inventory, chart);
    let (beaten_normal, beaten_steel) = beaten_junctions(inventory);
    [
        open_route(
            "star_chart",
            "Clear the rest of the star chart",
            "node",
            StarChartRouteFilter::Mastery,
            uncleared(chart, false, &cleared_normal),
        ),
        open_route(
            "steel_path",
            "Clear the star chart on the Steel Path",
            "node",
            StarChartRouteFilter::SteelPathMastery,
            uncleared(chart, false, &cleared_steel),
        ),
        open_route(
            "junctions",
            "Beat the junction specters",
            "junction",
            StarChartRouteFilter::Mastery,
            uncleared(chart, true, &beaten_normal),
        ),
        open_route(
            "steel_path_junctions",
            "Beat the junctions on the Steel Path",
            "junction",
            StarChartRouteFilter::SteelPathMastery,
            uncleared(chart, true, &beaten_steel),
        ),
    ]
}

struct Progress<'a> {
    chart: &'a StarChart,
    played: HashSet<&'a str>,
    completed_quests: HashSet<&'a str>,
    rank: u32,
    steel_path_unlocked: bool,
    table: &'a ItemTable,
}

fn chain_towards<'a>(
    target: &str,
    from: &'a str,
    unlocks: &HashMap<&'a str, &'a str>,
) -> Vec<&'a str> {
    std::iter::successors(Some(from), |node_id| unlocks.get(node_id).copied())
        .take_while(|node_id| *node_id != target)
        .collect()
}

impl<'a> Progress<'a> {
    fn unlockers(&self, node_id: &str) -> &'a [String] {
        self.chart
            .node(node_id)
            .map_or(&[], |node| &node.unlocked_by)
    }

    fn clear_first(&self, target: &'a str) -> Vec<&'a str> {
        let mut unlocks: HashMap<&str, &str> = HashMap::new();
        let mut queue = VecDeque::from([target]);
        let mut dead_end = None;
        while let Some(node_id) = queue.pop_front() {
            let unlocked_by = self.unlockers(node_id);
            if unlocked_by
                .iter()
                .any(|unlocker| self.played.contains(unlocker.as_str()))
            {
                return chain_towards(target, node_id, &unlocks);
            }

            if unlocked_by.is_empty() {
                dead_end.get_or_insert(node_id);
            }

            for unlocker in unlocked_by {
                if unlocker != target && !unlocks.contains_key(unlocker.as_str()) {
                    unlocks.insert(unlocker, node_id);
                    queue.push_back(unlocker);
                }
            }
        }

        dead_end.map_or_default(|node_id| chain_towards(target, node_id, &unlocks))
    }

    fn requirements(
        &self,
        target: &StarChartNode,
        clear_first: &[&str],
    ) -> Vec<StarChartNodeRequirement> {
        let on_the_way: Vec<&StarChartNode> = clear_first
            .iter()
            .filter_map(|node_id| self.chart.node(node_id))
            .chain([target])
            .collect();
        let rank = on_the_way
            .iter()
            .filter_map(|node| node.mastery_rank)
            .max()
            .filter(|rank| *rank > self.rank);
        let mut quests: Vec<&str> = on_the_way
            .iter()
            .filter_map(|node| node.quest.as_ref())
            .filter(|quest| !self.completed_quests.contains(quest.key))
            .map(|quest| quest.name)
            .collect();
        quests.sort_unstable();
        quests.dedup();
        let fee = target
            .entry_fee
            .as_ref()
            .map(|fee| StarChartNodeRequirement::EntryFee {
                name: self.table.resolve(&fee.item).name.clone(),
                count: fee.count,
            });

        rank.map(StarChartNodeRequirement::MasteryRank)
            .into_iter()
            .chain(quests.into_iter().map(StarChartNodeRequirement::Quest))
            .chain(fee)
            .collect()
    }
}

fn place_seen_from(region: &str, node_id: &str) -> Option<String> {
    let (name, other) = wf_worldstate::node_name(node_id).and_then(node_and_planet)?;
    Some(if other == region {
        name.to_owned()
    } else {
        format!("{other}, {name}")
    })
}

struct PlacedNode {
    region: &'static str,
    level: Option<u32>,
    node: StarChartOpenNode,
}

impl PlacedNode {
    fn new(
        node_id: &str,
        listed: &StarChartNode,
        cleared: &ClearedNodes,
        progress: &Progress,
    ) -> Option<Self> {
        let info = wf_worldstate::node_info(node_id)?;
        let (name, region) = node_and_planet(info.value)?;
        let xp_left = |done: &HashSet<&str>| {
            if done.contains(node_id) {
                0
            } else {
                u64::from(listed.mastery_xp)
            }
        };
        let (normal, steel) = cleared;

        let unplayed = !progress.played.contains(node_id);
        let (clear_first, requirements) = if unplayed {
            let clear_first = progress.clear_first(node_id);
            let requirements = progress.requirements(listed, &clear_first);
            (clear_first, requirements)
        } else {
            (Vec::new(), Vec::new())
        };

        let gated = requirements
            .iter()
            .any(|requirement| !matches!(requirement, StarChartNodeRequirement::EntryFee { .. }));
        let state = if !unplayed {
            StarChartNodeState::Played
        } else if clear_first.is_empty() && !gated {
            StarChartNodeState::ClearNext
        } else {
            StarChartNodeState::Blocked
        };

        Some(Self {
            region,
            level: info.levels.map(|(lowest, _)| lowest),
            node: StarChartOpenNode {
                name: name.to_owned(),
                mission: (!listed.junction).then_some(info.kind),
                unlocks_steel_path: listed.counted && unplayed && !progress.steel_path_unlocked,
                xp: xp_left(normal),
                steel_path_xp: xp_left(steel),
                state,
                requirements,
                clear_first: clear_first
                    .iter()
                    .filter_map(|node_id| place_seen_from(region, node_id))
                    .collect(),
            },
        })
    }

    fn open(&self) -> bool {
        self.node.unlocks_steel_path || self.node.xp > 0 || self.node.steel_path_xp > 0
    }
}

fn placed_nodes(inventory: &Inventory, progress: &Progress) -> Vec<PlacedNode> {
    let cleared = cleared_nodes(inventory, progress.chart);
    let beaten = beaten_junctions(inventory);
    progress
        .chart
        .nodes()
        .filter_map(|(node_id, listed)| {
            let done = if listed.junction { &beaten } else { &cleared };
            PlacedNode::new(node_id, listed, done, progress)
        })
        .collect()
}

pub(super) fn star_chart_overview(
    inventory: &Inventory,
    chart: &StarChart,
    table: &ItemTable,
) -> StarChartOverview {
    let has_intro = |tag: &str| {
        inventory
            .node_intros_completed
            .iter()
            .any(|intro| intro == tag)
    };
    let steel_path_unlocked = has_intro(STEEL_PATH_INTRO);
    let progress = Progress {
        chart,
        played: inventory
            .missions
            .iter()
            .filter(|mission| mission.finished())
            .map(|mission| mission.tag.as_str())
            .collect(),
        completed_quests: inventory.completed_quests(),
        rank: inventory.player_level,
        steel_path_unlocked,
        table,
    };
    let placed = placed_nodes(inventory, &progress);

    let mut region_levels: HashMap<&str, u32> = HashMap::new();
    for (region, level) in placed
        .iter()
        .filter_map(|placed| Some((placed.region, placed.level?)))
    {
        region_levels
            .entry(region)
            .and_modify(|lowest| *lowest = level.min(*lowest))
            .or_insert(level);
    }

    let mut open: Vec<PlacedNode> = placed.into_iter().filter(PlacedNode::open).collect();
    open.sort_by(|left, right| {
        let key = |placed: &PlacedNode| {
            (
                region_levels[placed.region],
                placed.region,
                placed.node.state,
                placed.node.clear_first.len(),
                placed.level,
            )
        };
        key(left)
            .cmp(&key(right))
            .then_with(|| left.node.name.cmp(&right.node.name))
    });

    let mut regions: Vec<StarChartOpenRegion> = Vec::new();
    for placed in open {
        match regions.last_mut() {
            Some(region) if region.name == placed.region => region.nodes.push(placed.node),
            _ => regions.push(StarChartOpenRegion {
                name: placed.region,
                nodes: vec![placed.node],
            }),
        }
    }

    StarChartOverview {
        arbitrations_unlocked: has_intro(ARBITRATIONS_INTRO),
        steel_path_unlocked,
        regions,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::catalog::fixtures::{self, entries, inventory_with};
    use crate::mastery::support::{fixture, mission};

    fn overview_of(inventory: Inventory) -> StarChartOverview {
        let fixture = fixture(inventory);
        star_chart_overview(
            &fixture.account.inventory,
            fixture.catalog.data().star_chart(),
            &fixture.items,
        )
    }

    fn open_node(
        overview: &StarChartOverview,
        region: &str,
        name: &str,
    ) -> Option<StarChartOpenNode> {
        overview
            .regions
            .iter()
            .find(|open| open.name == region)?
            .nodes
            .iter()
            .find(|node| node.name == name)
            .cloned()
    }

    #[test]
    fn open_nodes_by_region() {
        let overview = overview_of(inventory_with(|value| {
            entries(value, "Missions").retain(|entry| {
                entry.get("Tag").and_then(serde_json::Value::as_str) != Some("SolNode27")
            });
            mission(value, "SolNode103")["Tier"] = json!(0);
            mission(value, "EarthToVenusJunction")["Completes"] = json!(1);
            mission(value, "EarthToVenusJunction")["Tier"] = json!(0);
        }));
        let regions: Vec<&str> = overview
            .regions
            .iter()
            .map(|region| region.name)
            .filter(|name| ["Void", "Mercury", "Earth"].contains(name))
            .collect();
        assert_eq!(regions, ["Earth", "Mercury", "Void"]);
        assert_eq!(
            open_node(&overview, "Earth", "E Prime"),
            Some(StarChartOpenNode {
                name: "E Prime".to_owned(),
                mission: Some("Extermination"),
                unlocks_steel_path: true,
                xp: 24,
                steel_path_xp: 24,
                state: StarChartNodeState::ClearNext,
                requirements: Vec::new(),
                clear_first: Vec::new(),
            })
        );
        let steel_only = open_node(&overview, "Mercury", "M Prime").unwrap();
        assert_eq!((steel_only.xp, steel_only.steel_path_xp), (0, 3));
        assert!(!steel_only.unlocks_steel_path);
        let unplayed = open_node(&overview, "Void", "Teshub").unwrap();
        assert!(unplayed.unlocks_steel_path);
        assert_eq!((unplayed.xp, unplayed.steel_path_xp), (0, 0));
        let junction = open_node(&overview, "Earth", "Venus Junction").unwrap();
        assert!(!junction.unlocks_steel_path);
        assert_eq!(junction.mission, None);
        assert_eq!((junction.xp, junction.steel_path_xp), (0, 1000));
        assert_eq!(junction.state, StarChartNodeState::Played);
    }

    #[test]
    fn unlocked_modes() {
        let overview = overview_of(inventory_with(|value| {
            value["NodeIntrosCompleted"] = json!(["EliteAlert", "TeshinHardModeUnlocked"]);
        }));
        assert!(overview.steel_path_unlocked);
        assert!(overview.arbitrations_unlocked);
        assert!(overview.regions.is_empty(), "{:?}", overview.regions);
    }

    #[test]
    fn complete_star_chart() {
        let inventory = fixtures::inventory();
        let chart = fixtures::mastery_catalog();
        let chart = chart.data().star_chart();
        let (normal, steel, junction, steel_junction) = star_chart(&inventory, chart);
        assert_eq!(normal.current, 169);
        assert_eq!(normal.max, 169);
        assert_eq!(steel.current, 169);
        assert_eq!(steel.max, 169);
        assert_eq!(junction.current, 13);
        assert_eq!(junction.max, 13);
        assert_eq!(steel_junction.current, 13);
        assert_eq!(steel_junction.max, 13);
        assert_eq!(star_chart_xp(&inventory, chart), 55_138);
    }

    #[test]
    fn record_without_completes() {
        let inventory = inventory_with(|value| {
            for tag in ["SolNode27", "EarthToVenusJunction"] {
                let record = mission(value, tag).as_object_mut().unwrap();
                record.remove("Completes");
            }
        });

        let chart = fixtures::mastery_catalog();
        let (normal, steel, junction, steel_junction) =
            star_chart(&inventory, chart.data().star_chart());
        assert_eq!((normal.current, steel.current), (168, 169));
        assert_eq!((junction.current, steel_junction.current), (12, 13));

        let e_prime = open_node(&overview_of(inventory), "Earth", "E Prime").unwrap();
        assert_eq!(e_prime.state, StarChartNodeState::ClearNext);
    }

    #[test]
    fn requirements_along_the_way() {
        let overview = overview_of(inventory_with(|value| {
            value["PlayerLevel"] = json!(3);
            value["QuestKeys"] = json!([]);
            entries(value, "Missions").retain(|entry| {
                !matches!(
                    entry.get("Tag").and_then(serde_json::Value::as_str),
                    Some("SolNode903" | "SolNode24")
                )
            });
        }));

        let oro = open_node(&overview, "Earth", "Oro").unwrap();
        assert_eq!(oro.clear_first, ["Erpo"]);
        assert_eq!(oro.requirements, [StarChartNodeRequirement::MasteryRank(5)]);
        let tikal = open_node(&overview, "Earth", "Tikal").unwrap();
        assert_eq!(tikal.clear_first, ["Erpo", "Oro"]);
        assert_eq!(
            tikal.requirements,
            [
                StarChartNodeRequirement::MasteryRank(5),
                StarChartNodeRequirement::Quest("Saya's Vigil"),
            ]
        );
        let copernicus = open_node(&overview, "Lua", "Copernicus").unwrap();
        assert_eq!(copernicus.clear_first, ["Plato"]);
        assert_eq!(
            copernicus.requirements,
            [StarChartNodeRequirement::Quest("The Second Dream")]
        );
        let earth: Vec<(&str, StarChartNodeState)> = overview
            .regions
            .iter()
            .filter(|region| region.name == "Earth")
            .flat_map(|region| &region.nodes)
            .filter(|node| ["Erpo", "Oro", "Tikal"].contains(&node.name.as_str()))
            .map(|node| (node.name.as_str(), node.state))
            .collect();
        assert_eq!(
            earth,
            [
                ("Erpo", StarChartNodeState::ClearNext),
                ("Oro", StarChartNodeState::Blocked),
                ("Tikal", StarChartNodeState::Blocked),
            ]
        );
        let plato = open_node(&overview, "Lua", "Plato").unwrap();
        assert!(plato.clear_first.is_empty(), "{:?}", plato.clear_first);
        assert_eq!(plato.state, StarChartNodeState::Blocked);
    }
}

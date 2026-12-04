mod intrinsics;
mod items;
mod routes;
mod star_chart;
mod tab;
mod xp;

use serde::{Deserialize, Serialize};
use wf_data::Item;
use wf_inventory::Inventory;

pub(crate) use items::{includes_founders, kind_of, masterable, unmastered_types};
pub(crate) use tab::tab;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MasteryOrdering {
    #[default]
    Closest,
    FromRelics,
    ByPlatinum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct MasteryOptions {
    pub ordering: MasteryOrdering,
    pub include_founders_items: Option<bool>,
    pub include_forma_ranks: bool,
}

impl Default for MasteryOptions {
    fn default() -> Self {
        Self {
            ordering: MasteryOrdering::Closest,
            include_founders_items: None,
            include_forma_ranks: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MasteryGroup {
    Warframes,
    Weapons,
    Companions,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct MasteryGate {
    pub required: Option<u32>,
    pub met: bool,
}

impl MasteryGate {
    pub(crate) fn of(item: &Item, inventory: &Inventory) -> Self {
        Self {
            required: item.mastery_req,
            met: inventory.player_level >= item.mastery_req.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct MasteryComponent {
    pub unique_name: String,
    pub name: String,
    pub image_name: Option<String>,
    pub owned: i64,
    pub required: i64,
    pub enough: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct Level {
    pub current: u32,
    pub max: u32,
    pub xp_remaining: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct Acquisition {
    pub missing_parts: usize,
    pub plat_cost: u64,
    pub purchasable: bool,
    pub relic_probability: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct MasteryItem {
    pub unique_name: String,
    pub name: String,
    pub kind: &'static str,
    pub group: MasteryGroup,
    pub image_name: Option<String>,
    pub owned: bool,
    pub mastered: bool,
    pub level: Level,
    pub acquisition: Acquisition,
    pub mastery: MasteryGate,
    pub favourite: bool,
    pub components: Vec<MasteryComponent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct CategoryTotals {
    pub current: u32,
    pub max: u32,
    pub percent: f64,
}

impl CategoryTotals {
    fn new(current: u32, max: u32) -> Self {
        Self {
            current,
            max,
            percent: percent(u64::from(current), u64::from(max)),
        }
    }

    #[allow(
        clippy::cast_possible_truncation,
        reason = "catalog and star chart counts fit in u32"
    )]
    fn counted(current: usize, max: usize) -> Self {
        Self::new(current as u32, max as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct MasterySummary {
    pub warframes: CategoryTotals,
    pub weapons: CategoryTotals,
    pub companions: CategoryTotals,
    pub star_normal: CategoryTotals,
    pub star_steel: CategoryTotals,
    pub star_junctions: CategoryTotals,
    pub star_steel_junctions: CategoryTotals,
    pub intrinsic_railjack: CategoryTotals,
    pub intrinsic_duviri: CategoryTotals,
    pub prime_collection: CategoryTotals,
    pub content_percent: f64,
    pub star_percent: f64,
    pub intrinsic_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct RouteMember {
    pub name: String,
    pub detail: String,
    pub xp: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct LevelUpRoute {
    pub kind: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub count: u32,
    pub xp_available: u64,
    pub listing: LevelUpRouteListing,
}

#[cfg(test)]
impl LevelUpRoute {
    fn members(&self) -> &[RouteMember] {
        match &self.listing {
            LevelUpRouteListing::Members(members) => members,
            LevelUpRouteListing::StarChart(_) => &[],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LevelUpRouteListing {
    Members(Vec<RouteMember>),
    StarChart(StarChartRouteFilter),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StarChartRouteFilter {
    Mastery,
    SteelPathMastery,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct StarChartOpenNode {
    pub name: String,
    pub mission: Option<&'static str>,
    pub unlocks_steel_path: bool,
    pub xp: u64,
    pub steel_path_xp: u64,
    pub state: StarChartNodeState,
    pub requirements: Vec<StarChartNodeRequirement>,
    pub clear_first: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StarChartNodeState {
    ClearNext,
    Blocked,
    Played,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StarChartNodeRequirement {
    MasteryRank(u32),
    Quest(&'static str),
    EntryFee { name: String, count: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct StarChartOpenRegion {
    pub name: &'static str,
    pub nodes: Vec<StarChartOpenNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct StarChartOverview {
    pub arbitrations_unlocked: bool,
    pub steel_path_unlocked: bool,
    pub regions: Vec<StarChartOpenRegion>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct MasteryTab {
    pub rank: u32,
    pub founder: bool,
    pub include_founders: bool,
    pub percent: f64,
    pub rank_xp_earned: u64,
    pub rank_xp_span: u64,
    pub summary: MasterySummary,
    pub plat_total: u64,
    pub favourite_xp: u64,
    pub favourite_percent: f64,
    pub recommended: Vec<MasteryItem>,
    pub routes: Vec<LevelUpRoute>,
    pub star_chart: StarChartOverview,
}

#[allow(
    clippy::cast_precision_loss,
    reason = "mastery XP stays far below 2^53"
)]
pub(crate) fn percent(numerator: u64, denominator: u64) -> f64 {
    if denominator == 0 {
        return 0.0;
    }
    100.0 * (numerator as f64 / denominator as f64)
}

#[cfg(test)]
mod support {
    use serde_json::{Value, json};
    use wf_inventory::Inventory;

    use super::MasteryOptions;
    use crate::catalog::fixtures::{self, entries};
    use crate::prices::FixedPrices;
    use crate::view::Fixture;

    pub(super) fn prices() -> FixedPrices {
        FixedPrices::new([("trinity_prime_systems_blueprint", 14)])
    }

    pub(super) fn fixture(inventory: Inventory) -> Fixture {
        Fixture::new(fixtures::mastery_catalog(), inventory).with_prices(prices())
    }

    pub(super) fn excluding_founders() -> MasteryOptions {
        MasteryOptions {
            include_founders_items: Some(false),
            ..MasteryOptions::default()
        }
    }

    pub(super) fn set_affinity(value: &mut Value, unique_name: &str, xp: u64) {
        for entry in entries(value, "XPInfo") {
            if entry.get("ItemType").and_then(Value::as_str) == Some(unique_name) {
                entry["XP"] = json!(xp);
            }
        }
    }

    pub(super) fn mission<'a>(value: &'a mut Value, tag: &str) -> &'a mut Value {
        entries(value, "Missions")
            .iter_mut()
            .find(|entry| entry.get("Tag").and_then(Value::as_str) == Some(tag))
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_percentages() {
        assert!((percent(0, 0) - 0.0).abs() < f64::EPSILON);
        assert!((percent(1, 2) - 50.0).abs() < f64::EPSILON);
        assert!((percent(604, 607) - 99.505_766).abs() < 1e-6);
    }
}

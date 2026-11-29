use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::catalog::VaultStatus;
use crate::mastery::MasteryGate;

mod acquisition;
mod incarnon;
mod progenitor;
mod stock;
mod tab;
mod tree;

pub use incarnon::FoundryIncarnon;
pub use progenitor::{FoundryProgenitorBonus, FoundryProgenitorCopy, ProgenitorElement};
pub(crate) use stock::FoundryStock;
pub(crate) use tab::{items, tab};
pub(crate) use tree::{details, farmed_resource, is_blueprint, recipe_tree};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct PendingBuild {
    pub item_type: String,
    pub name: String,
    pub image_name: Option<String>,
    pub completes_at: DateTime<Utc>,
    pub remaining_secs: i64,
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NodeDrop {
    Relic {
        unique_name: String,
        name: String,
        image_name: Option<String>,
        owned: i64,
        chance: f64,
        vaulted: bool,
    },
    Purchase {
        credits: u32,
    },
    Location {
        location: String,
        chance: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct NodeMarket {
    pub slug: String,
    pub sell: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct OwnedRelic {
    pub unique_name: String,
    pub name: String,
    pub image_name: Option<String>,
    pub owned: i64,
    pub chance: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct CraftNode {
    pub unique_name: String,
    pub name: String,
    pub image_name: Option<String>,
    pub wiki_url: Option<String>,
    pub required: i64,
    pub owned: i64,
    pub per_craft: i64,
    pub short_by: i64,
    pub crafts_queued: i64,
    pub craftable: bool,
    pub stocked: bool,
    pub covered: bool,
    pub drops: Vec<NodeDrop>,
    pub market: Option<NodeMarket>,
    pub children: Vec<CraftNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct NeededItem {
    pub unique_name: String,
    pub name: String,
    pub image_name: Option<String>,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct FoundryComponent {
    pub unique_name: String,
    pub name: String,
    pub image_name: Option<String>,
    pub owned: i64,
    pub required: i64,
    pub enough: bool,
    pub favourite: bool,
    pub owned_relics: Vec<OwnedRelic>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct Prime {
    pub vault: VaultStatus,
    pub resurgence: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct Progress {
    pub owned: bool,
    pub pending: bool,
    pub ready_to_build: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct Helminth {
    pub ability: String,
    pub subsumed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct FoundryItem {
    pub unique_name: String,
    pub name: String,
    pub kind: &'static str,
    pub type_name: String,
    pub image_name: Option<String>,
    pub wiki_url: Option<String>,
    pub prime: Option<Prime>,
    pub mastered: Option<bool>,
    pub progress: Progress,
    pub crafts_into: Option<Vec<String>>,
    pub mastery: MasteryGate,
    pub incarnon: Option<FoundryIncarnon>,
    pub helminth: Option<Helminth>,
    pub archon_shards: Option<u32>,
    pub adversary: Option<bool>,
    pub progenitor_copies: Vec<FoundryProgenitorCopy>,
    pub favourite: bool,
    pub any_favourite: bool,
    pub components: Vec<FoundryComponent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct WorldTimer {
    pub name: String,
    pub state: String,
    pub ends_at: DateTime<Utc>,
    pub remaining_secs: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct CraftDetails {
    pub incarnon: Option<FoundryIncarnon>,
    pub progenitor_copies: Vec<FoundryProgenitorCopy>,
    pub recipe: Option<CraftRecipeTree>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct CraftRecipeTree {
    pub nodes: Vec<CraftNode>,
    pub summary: CraftSummary,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct CraftSummary {
    pub credits: i64,
    pub build_secs: i64,
    pub shortest_secs: i64,
    pub blueprints_needed: Vec<NeededItem>,
    pub resources_needed: Vec<NeededItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct FoundryTab {
    pub pending: Vec<PendingBuild>,
    pub items: Vec<FoundryItem>,
    pub timers: Vec<WorldTimer>,
}

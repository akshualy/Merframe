use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::Serialize;
use wf_inventory::{Inventory, VendorOfferPurchase};
use wf_worldstate::game_week_count;

use crate::reset_checklist::cadence::ResetCadence;
use crate::reset_checklist::context::ResetChecklistContext;
use crate::reset_checklist::trackers::tally;
use crate::reset_checklist::unlocks::{self, Quest, ResetChecklistRequirement, SyndicateRank};
use crate::reset_checklist::vendor_shop::VendorOfferItem;
use crate::resources::archon_shard_type;

const AMBER_SHARD_WEEK: i64 = 665;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ArchonShardColour {
    Azure,
    Amber,
    Crimson,
}

impl ArchonShardColour {
    fn of_week(now: DateTime<Utc>) -> Self {
        match (game_week_count(now) - AMBER_SHARD_WEEK).rem_euclid(3) {
            0 => Self::Amber,
            1 => Self::Crimson,
            _ => Self::Azure,
        }
    }

    fn item_type(self) -> String {
        archon_shard_type(match self {
            Self::Azure => "Boreal",
            Self::Amber => "Nira",
            Self::Crimson => "Amar",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VendorWeeklyOffer {
    Kuva {
        amount: u32,
        bought: u32,
        limit: u32,
        locked: bool,
    },
    Vosfor {
        amount: u32,
        bought: u32,
        limit: u32,
    },
    ArchonShard {
        colour: ArchonShardColour,
        image_name: Option<String>,
        bought: u32,
        limit: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ResetChecklistVendor {
    pub name: &'static str,
    pub place: Option<&'static str>,
    pub locked: bool,
    pub offers_bought: u32,
    pub weekly_offers: Vec<VendorWeeklyOffer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct KuvaWeeklySummary {
    pub bought: u32,
    pub available: u32,
}

#[derive(Clone, Copy)]
enum VendorNamedOffer {
    Kuva {
        amount: u32,
        limit: u32,
        only_weekly_offer: bool,
        requirements: &'static [ResetChecklistRequirement],
    },
    Vosfor {
        amount: u32,
        limit: u32,
    },
    ArchonShard {
        limit: u32,
    },
}

struct ResetChecklistVendorDefinition {
    manifest: &'static str,
    requirements: &'static [ResetChecklistRequirement],
    name: &'static str,
    place: Option<&'static str>,
    offers: &'static [VendorNamedOffer],
}

const VENDORS: [ResetChecklistVendorDefinition; 13] = [
    ResetChecklistVendorDefinition {
        manifest: "Hubs/TeshinHardModeVendorManifest",
        requirements: &[ResetChecklistRequirement::SteelPathMissionCompleted],
        name: "Teshin",
        place: Some("The Steel Path Honors"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 10_000,
            limit: 25,
            only_weekly_offer: false,
            requirements: &[],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "Hubs/IronwakeDondaVendorManifest",
        requirements: &[ResetChecklistRequirement::Quest(Quest::ChainsOfHarrow)],
        name: "Palladino",
        place: Some("Iron Wake"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 35_000,
            limit: 1,
            only_weekly_offer: false,
            requirements: &[],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "Zariman/ArchimedeanVendorManifest",
        requirements: &[ResetChecklistRequirement::Quest(Quest::AngelsOfTheZariman)],
        name: "Archimedean Yonta",
        place: Some("Chrysalith"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 35_000,
            limit: 1,
            only_weekly_offer: true,
            requirements: &[],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "EntratiLabs/EntratiLabVendorManifest",
        requirements: &[ResetChecklistRequirement::Quest(Quest::WhispersInTheWalls)],
        name: "Bird 3",
        place: Some("Sanctum Anatomica"),
        offers: &[VendorNamedOffer::ArchonShard { limit: 1 }],
    },
    ResetChecklistVendorDefinition {
        manifest: "Duviri/AcrithisVendorManifest",
        requirements: &[ResetChecklistRequirement::Quest(Quest::DuviriParadox)],
        name: "Acrithis",
        place: Some("Dormizone"),
        offers: &[],
    },
    ResetChecklistVendorDefinition {
        manifest: "Events/DuviriMurmurPostEventVendorManifest",
        requirements: &[
            ResetChecklistRequirement::Quest(Quest::DuviriParadox),
            ResetChecklistRequirement::Quest(Quest::TheHex),
        ],
        name: "Acrithis",
        place: Some("Dormizone (Scuttler Husks)"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 14_000,
            limit: 3,
            only_weekly_offer: true,
            requirements: &[],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "Solaris/NightcapVendorManifest",
        requirements: &[],
        name: "Nightcap",
        place: Some("Fortuna"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 14_000,
            limit: 3,
            only_weekly_offer: false,
            requirements: &[ResetChecklistRequirement::SyndicateRank(
                SyndicateRank::NIGHTCAP_3,
            )],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "TheHex/Temple1999VendorManifest",
        requirements: &[ResetChecklistRequirement::Quest(Quest::TheHex)],
        name: "Flare",
        place: Some("Hollvania"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 14_000,
            limit: 3,
            only_weekly_offer: true,
            requirements: &[ResetChecklistRequirement::SyndicateRank(
                SyndicateRank::HEX_4,
            )],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "Hubs/AspirantZorbaVendorManifest",
        requirements: &[ResetChecklistRequirement::Quest(Quest::ChainsOfHarrow)],
        name: "Aspirant Zorba",
        place: Some("Relays"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 6_000,
            limit: 7,
            only_weekly_offer: true,
            requirements: &[],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "Hubs/MelicaVendorManifest",
        requirements: &[
            ResetChecklistRequirement::Quest(Quest::AngelsOfTheZariman),
            ResetChecklistRequirement::Quest(Quest::WhispersInTheWalls),
        ],
        name: "Cephalon Melica",
        place: Some("Yuvan Peak"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 10_500,
            limit: 4,
            only_weekly_offer: true,
            requirements: &[],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "Hubs/HunhowVendorManifest",
        requirements: &[ResetChecklistRequirement::Quest(
            Quest::JadeShadowsConstellations,
        )],
        name: "Hunhow",
        place: Some("Pontis Tower"),
        offers: &[VendorNamedOffer::Kuva {
            amount: 17_000,
            limit: 3,
            only_weekly_offer: true,
            requirements: &[],
        }],
    },
    ResetChecklistVendorDefinition {
        manifest: "Tau/HighMoon/HMCatulastAyaVendorManifest",
        requirements: &[ResetChecklistRequirement::Quest(Quest::Tau)],
        name: "Catulast",
        place: Some("World-Seeder Oasis"),
        offers: &[],
    },
    ResetChecklistVendorDefinition {
        manifest: "Tau/TauFornax/TauFornaxEvergreensManifest",
        requirements: &[ResetChecklistRequirement::SyndicateRank(
            SyndicateRank::FORNAX_ALLIANCE_5,
        )],
        name: "Natahgasa",
        place: Some("Tau System"),
        offers: &[
            VendorNamedOffer::Kuva {
                amount: 100_000,
                limit: 1,
                only_weekly_offer: false,
                requirements: &[],
            },
            VendorNamedOffer::Vosfor {
                amount: 1_000,
                limit: 1,
            },
        ],
    },
];

fn weekly_purchases<'a>(
    inventory: &'a Inventory,
    manifest: &'static str,
    now: DateTime<Utc>,
) -> impl Iterator<Item = &'a VendorOfferPurchase> {
    let expiry = ResetCadence::Weekly.window(now).expiry;
    inventory
        .recent_vendor_purchases
        .iter()
        .filter(move |history| history.vendor_type.ends_with(manifest))
        .flat_map(move |history| history.active_purchases(now))
        .filter(move |purchase| purchase.expiry.datetime() == expiry)
}

pub(crate) fn vendors(context: &ResetChecklistContext) -> Vec<ResetChecklistVendor> {
    VENDORS
        .iter()
        .map(|vendor| vendor_this_week(vendor, context))
        .collect()
}

fn vendor_this_week(
    vendor: &ResetChecklistVendorDefinition,
    context: &ResetChecklistContext,
) -> ResetChecklistVendor {
    let weekly: Vec<_> =
        weekly_purchases(context.inventory, vendor.manifest, context.now).collect();
    let offers: HashSet<&str> = weekly
        .iter()
        .map(|purchase| purchase.item_id.as_str())
        .collect();

    ResetChecklistVendor {
        name: vendor.name,
        place: vendor.place,
        locked: weekly.is_empty() && unlocks::locked(vendor.requirements, context),
        offers_bought: tally(offers),
        weekly_offers: vendor
            .offers
            .iter()
            .map(|&offer| weekly_offer(offer, &weekly, context))
            .collect(),
    }
}

fn weekly_offer(
    offer: VendorNamedOffer,
    weekly: &[&VendorOfferPurchase],
    context: &ResetChecklistContext,
) -> VendorWeeklyOffer {
    let bought_of = |item| {
        weekly
            .iter()
            .filter(|purchase| context.stored.vendor_offers.get(&purchase.item_id) == Some(&item))
            .map(|purchase| purchase.num_purchased)
            .sum()
    };
    let bought_in_total = || weekly.iter().map(|purchase| purchase.num_purchased).sum();

    match offer {
        VendorNamedOffer::Kuva {
            amount,
            limit,
            only_weekly_offer,
            requirements,
        } => {
            let bought = if only_weekly_offer {
                bought_in_total()
            } else {
                bought_of(VendorOfferItem::Kuva)
            };
            VendorWeeklyOffer::Kuva {
                amount,
                bought,
                limit,
                locked: bought == 0 && unlocks::locked(requirements, context),
            }
        }
        VendorNamedOffer::Vosfor { amount, limit } => VendorWeeklyOffer::Vosfor {
            amount,
            bought: bought_of(VendorOfferItem::Vosfor),
            limit,
        },
        VendorNamedOffer::ArchonShard { limit } => {
            let colour = ArchonShardColour::of_week(context.now);
            VendorWeeklyOffer::ArchonShard {
                colour,
                image_name: context
                    .items
                    .lookup(&colour.item_type())
                    .and_then(|shard| shard.image_name.clone()),
                bought: bought_in_total(),
                limit,
            }
        }
    }
}

pub(crate) fn kuva_summary(vendors: &[ResetChecklistVendor]) -> KuvaWeeklySummary {
    let mut summary = KuvaWeeklySummary {
        bought: 0,
        available: 0,
    };

    let offers = vendors
        .iter()
        .filter(|vendor| !vendor.locked)
        .flat_map(|vendor| &vendor.weekly_offers);
    for offer in offers {
        let &VendorWeeklyOffer::Kuva {
            amount,
            bought,
            limit,
            locked: false,
        } = offer
        else {
            continue;
        };

        summary.bought += amount * bought.min(limit);
        summary.available += amount * limit;
    }

    summary
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use serde_json::{Value, json};

    use super::*;
    use crate::catalog::fixtures::{self, at};
    use crate::reset_checklist::context::fixtures::{context, synced_at};

    const VENDOR_QUESTS: [Quest; 6] = [
        Quest::ChainsOfHarrow,
        Quest::AngelsOfTheZariman,
        Quest::DuviriParadox,
        Quest::TheHex,
        Quest::JadeShadowsConstellations,
        Quest::Tau,
    ];

    fn inventory_with_vendors_unlocked(edit: impl FnOnce(&mut Value)) -> Inventory {
        fixtures::inventory_with(|value| {
            for quest in VENDOR_QUESTS {
                fixtures::entries(value, "QuestKeys")
                    .push(json!({"ItemType": quest.key_chain(), "Completed": true}));
            }
            fixtures::entries(value, "Affiliations")
                .push(json!({"Tag": "TauFornaxSyndicate", "Title": 5, "Standing": 0}));
            edit(value);
        })
    }

    #[test]
    fn weekly_purchases_only() {
        let inventory = inventory_with_vendors_unlocked(|_| {});
        let vendors = vendors(&context(&inventory, synced_at()));

        let named = |name| vendors.iter().find(|vendor| vendor.name == name).unwrap();

        assert_eq!(named("Teshin").offers_bought, 1);
        assert_eq!(named("Palladino").offers_bought, 0);
        assert_eq!(
            named("Bird 3").weekly_offers,
            [VendorWeeklyOffer::ArchonShard {
                colour: ArchonShardColour::Amber,
                image_name: Some("ArchonShardNira.png".to_owned()),
                bought: 0,
                limit: 1,
            }]
        );
        assert_eq!(
            named("Archimedean Yonta").weekly_offers,
            [VendorWeeklyOffer::Kuva {
                amount: 35_000,
                bought: 1,
                limit: 1,
                locked: false,
            }]
        );
        assert_eq!(
            kuva_summary(&vendors),
            KuvaWeeklySummary {
                bought: 35_000,
                available: 681_000,
            }
        );
    }

    #[test]
    fn offers_seen_in_the_shop() {
        let inventory = inventory_with_vendors_unlocked(|value| {
            let purchase = |offer_id, bought| {
                json!({
                    "Expiry": {"$date": {"$numberLong": "1789344000000"}},
                    "NumPurchased": bought,
                    "ItemId": offer_id
                })
            };
            fixtures::entries(value, "RecentVendorPurchases").push(json!({
                "VendorType": "/Lotus/Types/Game/VendorManifests/Tau/TauFornax/TauFornaxEvergreensManifest",
                "PurchaseHistory": [purchase("kuva", 1), purchase("vosfor", 1), purchase("unseen", 1)]
            }));
        });
        let mut context = context(&inventory, synced_at());
        let natahgasa = |context: &ResetChecklistContext| {
            let vendor = vendors(context).pop().unwrap();
            let [
                VendorWeeklyOffer::Kuva { bought: kuva, .. },
                VendorWeeklyOffer::Vosfor { bought: vosfor, .. },
            ] = vendor.weekly_offers[..]
            else {
                unreachable!()
            };
            (vendor.offers_bought, kuva, vosfor)
        };

        assert_eq!(natahgasa(&context), (3, 0, 0));

        context.stored.vendor_offers = [
            ("kuva".to_owned(), VendorOfferItem::Kuva),
            ("vosfor".to_owned(), VendorOfferItem::Vosfor),
        ]
        .into();

        assert_eq!(natahgasa(&context), (3, 1, 1));
        assert_eq!(kuva_summary(&vendors(&context)).bought, 135_000);
    }

    #[test]
    fn kuva_bought_capped_at_limit() {
        let inventory = inventory_with_vendors_unlocked(|value| {
            fixtures::entries(value, "RecentVendorPurchases").push(json!({
                "VendorType": "/Lotus/Types/Game/VendorManifests/Hubs/MelicaVendorManifest",
                "PurchaseHistory": [{
                    "Expiry": {"$date": {"$numberLong": "1789344000000"}},
                    "NumPurchased": 5,
                    "ItemId": "6a9a2f60000000000000f205"
                }]
            }));
        });

        let vendors = vendors(&context(&inventory, synced_at()));

        assert_eq!(kuva_summary(&vendors).bought, 35_000 + 4 * 10_500);
    }

    #[test]
    fn locked_vendors_leave_the_summary() {
        let inventory = fixtures::inventory();
        let vendors = vendors(&context(&inventory, synced_at()));

        let locked: Vec<_> = vendors
            .iter()
            .filter(|vendor| vendor.locked)
            .map(|vendor| vendor.name)
            .collect();

        assert_eq!(
            locked,
            [
                "Palladino",
                "Acrithis",
                "Acrithis",
                "Flare",
                "Aspirant Zorba",
                "Cephalon Melica",
                "Hunhow",
                "Catulast",
                "Natahgasa"
            ]
        );
        assert_eq!(
            kuva_summary(&vendors),
            KuvaWeeklySummary {
                bought: 35_000,
                available: 250_000 + 35_000 + 42_000,
            }
        );
    }

    #[test]
    fn steel_path_locks_teshin_until_a_purchase() {
        let without_steel_path = |value: &mut Value| {
            for mission in fixtures::entries(value, "Missions") {
                mission.as_object_mut().unwrap().remove("Tier");
            }
        };
        let never_bought = fixtures::inventory_with(|value| {
            without_steel_path(value);
            fixtures::entries(value, "RecentVendorPurchases").remove(0);
        });
        let bought = fixtures::inventory_with(without_steel_path);

        assert!(vendors(&context(&never_bought, synced_at()))[0].locked);
        assert!(!vendors(&context(&bought, synced_at()))[0].locked);
    }

    #[test]
    fn kuva_offer_locked_by_rank() {
        let inventory = inventory_with_vendors_unlocked(|value| {
            for affiliation in fixtures::entries(value, "Affiliations") {
                if affiliation["Tag"] == "NightcapJournalSyndicate" {
                    affiliation["Title"] = 2.into();
                } else if affiliation["Tag"] == "HexSyndicate" {
                    affiliation["Title"] = 3.into();
                }
            }
        });
        let vendors = vendors(&context(&inventory, synced_at()));

        let kuva_locked: Vec<_> = vendors
            .iter()
            .filter(|vendor| {
                matches!(
                    vendor.weekly_offers[..],
                    [VendorWeeklyOffer::Kuva { locked: true, .. }]
                )
            })
            .map(|vendor| (vendor.name, vendor.locked))
            .collect();

        assert_eq!(kuva_locked, [("Nightcap", false), ("Flare", false)]);
        assert_eq!(kuva_summary(&vendors).available, 681_000 - 84_000);
    }

    #[test]
    fn archon_shard_rotation() {
        let monday = at(1_794_182_400_000);

        let colours: Vec<_> = (0..3)
            .map(|week| ArchonShardColour::of_week(monday + TimeDelta::weeks(week)))
            .collect();

        assert_eq!(
            colours,
            [
                ArchonShardColour::Amber,
                ArchonShardColour::Crimson,
                ArchonShardColour::Azure
            ]
        );
    }
}

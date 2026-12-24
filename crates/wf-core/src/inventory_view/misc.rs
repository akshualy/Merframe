use std::collections::BTreeMap;

use wf_data::{catch_grade, catch_size};
use wf_inventory::{EquipmentItem, Inventory};

use super::parts::is_parts_tab_item;
use super::valuation::set_liquidation_values;
use super::{ItemIndex, ItemSummary, MiscRow, SculptureStars};
use crate::identity::{ItemKind, ItemRecord, ItemTable, LEGENDARY_CORE};
use crate::view::View;

const SCULPTURE_SOCKETS: [(&str, u32, u32); 11] = [
    ("A", 3, 0b010),
    ("B", 3, 0b000),
    ("C", 4, 0b0010),
    ("D", 3, 0b100),
    ("E", 3, 0b001),
    ("F", 4, 0b0101),
    ("G", 3, 0b001),
    ("H", 3, 0b010),
    ("I", 3, 0b010),
    ("J", 3, 0b010),
    ("Entrati", 5, 0b00010),
];

fn sculpture_stars(item_type: &str, sockets: Option<u32>) -> Option<SculptureStars> {
    let suffix = item_type.strip_prefix("/Lotus/Types/Items/FusionTreasures/OroFusex")?;
    let (_, sockets_total, amber_mask) = SCULPTURE_SOCKETS
        .into_iter()
        .find(|(name, _, _)| *name == suffix)?;
    let filled = sockets.unwrap_or_default();
    Some(SculptureStars {
        amber_filled: (filled & amber_mask).count_ones(),
        cyan_filled: (filled & !amber_mask).count_ones(),
        amber_sockets: amber_mask.count_ones(),
        cyan_sockets: sockets_total - amber_mask.count_ones(),
    })
}

fn unranked_equipment(inventory: &Inventory) -> impl Iterator<Item = &EquipmentItem> {
    [
        inventory.long_guns.as_slice(),
        &inventory.pistols,
        &inventory.melee,
        &inventory.space_guns,
        &inventory.space_melee,
        &inventory.space_suits,
        &inventory.sentinels,
        &inventory.sentinel_weapons,
    ]
    .into_iter()
    .flat_map(<[EquipmentItem]>::iter)
    .filter(|owned| owned.xp == 0)
}

pub(crate) struct MarketStock<'a> {
    pub(crate) item_type: &'a str,
    pub(crate) sockets: Option<u32>,
    pub(crate) count: i64,
}

pub(crate) fn market_stock(inventory: &Inventory) -> impl Iterator<Item = MarketStock<'_>> {
    let legendary_cores = inventory
        .raw_upgrades
        .iter()
        .filter(|upgrade| upgrade.item_type == LEGENDARY_CORE);
    let stacks = inventory
        .misc_items
        .iter()
        .chain(&inventory.recipes)
        .chain(&inventory.consumables)
        .chain(&inventory.level_keys)
        .chain(&inventory.fusion_treasures)
        .chain(legendary_cores)
        .map(|item| MarketStock {
            item_type: &item.item_type,
            sockets: item.sockets,
            count: item.item_count,
        });
    let cosmetics = inventory
        .weapon_skins
        .iter()
        .chain(&inventory.flavour_items)
        .map(|cosmetic| cosmetic.item_type.as_str());
    let singles = cosmetics
        .chain(unranked_equipment(inventory).map(|owned| owned.item_type.as_str()))
        .map(|item_type| MarketStock {
            item_type,
            sockets: None,
            count: 1,
        });
    stacks.chain(singles)
}

fn misc_record<'a>(items: &'a ItemTable, item_type: &str) -> Option<&'a ItemRecord> {
    let listing = match catch_grade(item_type) {
        Some((base, _)) => items.by_game_ref(&base),
        None => items.by_game_ref(item_type),
    }?;
    let on_another_tab = match listing.kind {
        ItemKind::Set { .. } | ItemKind::Relic { .. } => true,
        ItemKind::Part { .. } => is_parts_tab_item(listing, item_type),
        _ => false,
    };
    if on_another_tab {
        return None;
    }

    items.lookup(item_type)
}

pub(crate) fn misc(view: &View, index: &mut ItemIndex) -> Vec<MiscRow> {
    let mut rows = listed_rows(view, index);
    rows.extend(pet_print_rows(view, index));
    rows.sort_by(|a, b| index[a.item].name.cmp(&index[b.item].name));
    set_liquidation_values(&mut rows, index, view.prices);
    rows
}

fn record_row(view: &View, index: &mut ItemIndex, record: &ItemRecord, count: i64) -> MiscRow {
    MiscRow {
        item: index.add_marked(
            ItemSummary::from(record),
            view.favourites.contains(&record.unique_name),
        ),
        count,
        plat: record
            .market_slug
            .as_deref()
            .and_then(|slug| view.prices.plat(slug)),
        liquidation_value: None,
        market_subtype: None,
        stars: None,
    }
}

fn listed_rows(view: &View, index: &mut ItemIndex) -> Vec<MiscRow> {
    let mut counted: BTreeMap<(&str, Option<SculptureStars>), i64> = BTreeMap::new();
    for stock in market_stock(&view.account.inventory) {
        let stars = sculpture_stars(stock.item_type, stock.sockets);
        *counted.entry((stock.item_type, stars)).or_insert(0) += stock.count;
    }

    counted
        .into_iter()
        .filter_map(|((item_type, stars), held)| {
            let record = misc_record(view.items, item_type)?;
            let count = match record.kind {
                ItemKind::Part { .. } => view.part_owned(&record.unique_name),
                _ => held,
            };
            (count > 0).then(|| MiscRow {
                market_subtype: catch_size(item_type),
                stars,
                ..record_row(view, index, &record.held_as(item_type), count)
            })
        })
        .collect()
}

fn pet_print_rows(view: &View, index: &mut ItemIndex) -> Vec<MiscRow> {
    let mut counted: BTreeMap<&str, i64> = BTreeMap::new();
    for print in &view.account.inventory.kubrow_pet_prints {
        *counted
            .entry(print.dominant_traits.personality.as_str())
            .or_insert(0) += 1;
    }

    counted
        .into_iter()
        .filter_map(|(unique_name, count)| {
            let imprint = view.items.by_game_ref(unique_name)?;
            Some(record_row(view, index, imprint, count))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::tests::priced;
    use super::*;
    use crate::catalog::Catalog;
    use crate::catalog::fixtures::{self, BRATON_PRIME, BRATON_PRIME_BARREL, FERRITE, market_item};
    use crate::view::Fixture;

    const ITZAL_WINGS: &str =
        "/Lotus/Types/Recipes/ArchwingRecipes/StealthArchwing/StealthArchwingWingsComponent";

    fn misc_fixture() -> Fixture {
        priced(fixtures::misc_catalog(), fixtures::inventory())
            .with_market(&fixtures::misc_listings())
    }

    fn listed_counts(
        catalog: Catalog,
        inventory: Inventory,
        listings: &[wf_market::Item],
    ) -> Vec<(String, i64)> {
        let fixture = priced(catalog, inventory).with_market(listings);
        let (rows, index) = fixture.rows(misc);
        rows.iter()
            .map(|row| (index[row.item].name.clone(), row.count))
            .collect()
    }

    #[test]
    fn items_of_other_tabs_stay_out() {
        const RELIC: &str = "/Lotus/Types/Game/Projections/T1VoidProjectionSevagothPrimeD";
        const ENERGIZE: &str =
            "/Lotus/Upgrades/CosmeticEnhancers/Utility/GolemArcaneRadialEnergyOnEnergyPickup";
        let inventory = fixtures::inventory_stocked(
            &[("LongGuns", BRATON_PRIME)],
            &[
                ("MiscItems", FERRITE, 5),
                ("MiscItems", RELIC, 1),
                ("MiscItems", BRATON_PRIME_BARREL, 1),
                ("RawUpgrades", ENERGIZE, 1),
            ],
        );
        let listings = [
            market_item("lith_g12_relic", "Lith G12 Relic", RELIC, &["relic"]),
            market_item(
                "braton_prime_barrel",
                "Braton Prime Barrel",
                BRATON_PRIME_BARREL,
                &[],
            ),
            market_item(
                "braton_prime_set",
                "Braton Prime Set",
                BRATON_PRIME,
                &["set"],
            ),
            market_item("arcane_energize", "Arcane Energize", ENERGIZE, &["arcane"]),
        ];
        let rows = listed_counts(fixtures::catalog(), inventory, &listings);
        assert!(rows.is_empty(), "{rows:?}");
    }

    #[test]
    fn listed_imprints_are_grouped() {
        const VASCA: &str = "/Lotus/Types/Game/CatbrowPet/VampireCatbrowPetPowerSuit";
        const PANZER: &str =
            "/Lotus/Types/Friendly/Pets/CreaturePets/ArmoredInfestedCatbrowPetPowerSuit";
        let inventory = fixtures::inventory_with(|value| {
            let prints = [PANZER, VASCA, PANZER]
                .map(|pet| json!({ "DominantTraits": { "Personality": pet } }));
            *fixtures::entries(value, "KubrowPetPrints") = prints.to_vec();
        });
        let panzer = market_item("panzer", "Panzer Vulpaphyla Imprint", PANZER, &["imprint"]);
        let rows = listed_counts(fixtures::misc_catalog(), inventory, &[panzer]);
        assert_eq!(rows, [("Panzer Vulpaphyla Imprint".to_owned(), 2)]);
    }

    #[test]
    fn spare_hound_blueprint_is_misc() {
        let inventory = fixtures::inventory_with(|value| {
            fixtures::push_counted(value, "Recipes", fixtures::HINTA_BLUEPRINT, 2);
            fixtures::push_counted(value, "MiscItems", fixtures::HINTA, 1);
            fixtures::entries(value, "PendingRecipes").push(json!({
                "ItemType": fixtures::HINTA_BLUEPRINT,
                "CompletionDate": { "$date": { "$numberLong": "1700000000000" } },
                "ItemId": { "$oid": "000000000000000000000000" }
            }));
        });
        let hinta = market_item("hinta_stabilizer", "Hinta Stabilizer", fixtures::HINTA, &[]);
        let rows = listed_counts(fixtures::hound_catalog(), inventory, &[hinta]);
        assert_eq!(rows, [("Hinta Stabilizer Blueprint".to_owned(), 1)]);
    }

    #[test]
    fn built_archwing_part_trades() {
        let catalog = Catalog::from_json(
            &json!([{
                "uniqueName": "/Lotus/Powersuits/Archwing/StealthJetPack/StealthJetPack",
                "name": "Itzal", "category": "Archwing", "type": "Archwing", "tradable": false,
                "components": [{ "uniqueName": ITZAL_WINGS, "itemCount": 1 }]
            }])
            .to_string(),
            fixtures::RELICS,
            &json!([{ "uniqueName": ITZAL_WINGS, "name": "Wings", "tradable": false }]).to_string(),
        )
        .unwrap();
        let inventory = fixtures::inventory_stocked(
            &[],
            &[
                ("MiscItems", ITZAL_WINGS, 2),
                ("Recipes", &ITZAL_WINGS.replace("Component", "Blueprint"), 5),
            ],
        );
        let wings = market_item("itzal_wings", "Itzal Wings", ITZAL_WINGS, &["component"]);
        let rows = listed_counts(catalog, inventory, &[wings]);
        assert_eq!(rows, [("Itzal Wings".to_owned(), 2)]);
    }

    #[test]
    fn unranked_weapon_trades() {
        const ANGSTRUM: &str = "/Lotus/Weapons/Corpus/Pistols/CrpHandRL/PrismaAngstrum";
        let angstrum = market_item("prisma_angstrum", "Prisma Angstrum", ANGSTRUM, &["weapon"]);
        let rows = listed_counts(fixtures::misc_catalog(), fixtures::inventory(), &[angstrum]);
        assert_eq!(
            rows,
            [("Prisma Angstrum".to_owned(), 1)],
            "the account owns two, one of them ranked"
        );
    }

    #[test]
    fn fish_sizes_share_one_market_item() {
        let fixture = misc_fixture();
        let (rows, index) = fixture.rows(misc);
        let market = |unique_name: &str| {
            rows.iter()
                .find(|row| index[row.item].unique_name == unique_name)
                .map(|row| {
                    (
                        index[row.item].market_slug.as_deref().unwrap(),
                        row.market_subtype.as_deref(),
                    )
                })
        };
        assert_eq!(
            market("/Lotus/Types/Items/Fish/Eidolon/DayUncommonFishBItem"),
            Some(("mortus_lungfish", Some("small")))
        );
        assert_eq!(
            market("/Lotus/Types/Items/Fish/Eidolon/DayUncommonFishBItemLarge"),
            Some(("mortus_lungfish", Some("large")))
        );
        assert_eq!(
            market("/Lotus/Types/Items/Fish/Deimos/HybridRareAFishItemLarge"),
            Some(("aquapulmo", Some("magnificent")))
        );
        assert_eq!(
            market("/Lotus/Types/Items/Fish/Duviri/DuviriFishAItem"),
            Some(("inaak", None)),
            "Duviri fish have one size and no subtype"
        );
    }

    #[test]
    fn fish_names() {
        let fixture = misc_fixture();
        let (rows, index) = fixture.rows(misc);
        let name = |unique_name: &str| {
            rows.iter()
                .find(|row| index[row.item].unique_name == unique_name)
                .map(|row| index[row.item].name.as_str())
        };
        assert_eq!(
            name("/Lotus/Types/Items/Fish/Eidolon/DayUncommonFishBItem"),
            Some("Mortus Lungfish")
        );
        assert_eq!(
            name("/Lotus/Types/Items/Fish/Eidolon/DayUncommonFishBItemLarge"),
            Some("Mortus Lungfish (Large)")
        );
        assert_eq!(
            name("/Lotus/Types/Items/Fish/Deimos/InfestedCommonDFishItemMedium"),
            Some("Amniophysi (Medium)")
        );
        assert_eq!(
            name("/Lotus/Types/Items/Fish/Deimos/HybridRareAFishItemLarge"),
            Some("Aquapulmo (Magnificent)")
        );
        assert_eq!(
            name("/Lotus/Types/Items/Fish/Solaris/OrokinCoolRareFishAMediumItem"),
            Some("Tromyzon (Adorned)")
        );
        assert_eq!(
            name("/Lotus/Types/Items/Fish/Duviri/DuviriFishAItem"),
            Some("Inaak")
        );
    }

    #[test]
    fn sculptures_split_by_filled_stars() {
        let fixture = misc_fixture();
        let (rows, index) = fixture.rows(misc);
        let sah: Vec<_> = rows
            .iter()
            .filter(|row| {
                index[row.item].unique_name == "/Lotus/Types/Items/FusionTreasures/OroFusexA"
            })
            .map(|row| (row.stars, row.count))
            .collect();
        let sah_stars = |amber_filled, cyan_filled| {
            Some(SculptureStars {
                amber_filled,
                cyan_filled,
                amber_sockets: 1,
                cyan_sockets: 2,
            })
        };
        assert_eq!(sah, vec![(sah_stars(0, 0), 9), (sah_stars(1, 2), 27)]);
        let star = rows
            .iter()
            .find(|row| index[row.item].unique_name.ends_with("OroFusexOrnamentA"))
            .expect("Ayatan Cyan Star");
        assert_eq!(star.stars, None, "loose stars have no sockets");
    }

    #[test]
    fn sculpture_sockets_from_bitmask() {
        let kitha = sculpture_stars(
            "/Lotus/Types/Items/FusionTreasures/OroFusexEntrati",
            Some(0b1_0101),
        )
        .expect("Kitha");
        assert_eq!(
            kitha,
            SculptureStars {
                amber_filled: 0,
                cyan_filled: 3,
                amber_sockets: 1,
                cyan_sockets: 4,
            }
        );
        let ayr =
            sculpture_stars("/Lotus/Types/Items/FusionTreasures/OroFusexB", None).expect("Ayr");
        assert_eq!(
            ayr,
            SculptureStars {
                amber_filled: 0,
                cyan_filled: 0,
                amber_sockets: 0,
                cyan_sockets: 3,
            }
        );
        let vaya = sculpture_stars("/Lotus/Types/Items/FusionTreasures/OroFusexD", Some(0b100))
            .expect("Vaya");
        assert_eq!((vaya.amber_filled, vaya.cyan_filled), (1, 0));
        let anasa = sculpture_stars("/Lotus/Types/Items/FusionTreasures/OroFusexF", Some(0b0110))
            .expect("Anasa");
        assert_eq!((anasa.amber_filled, anasa.cyan_filled), (1, 1));
        assert_eq!(
            sculpture_stars(
                "/Lotus/Types/Items/FusionTreasures/OroFusexOrnamentB",
                Some(1)
            ),
            None
        );
    }
}

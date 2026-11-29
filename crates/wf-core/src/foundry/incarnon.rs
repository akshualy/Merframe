use std::collections::HashSet;

use serde::Serialize;
use wf_data::Item;

use crate::identity::takes_incarnon_genesis;

const INNATE_TAG: &str = "Incarnon";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FoundryIncarnon {
    Innate,
    GenesisInstalled,
    GenesisCompatible,
}

pub(crate) fn incarnon_of(item: &Item, adapted: &HashSet<&str>) -> Option<FoundryIncarnon> {
    let innate = item.tags.iter().flatten().any(|tag| tag == INNATE_TAG);
    if innate {
        return Some(FoundryIncarnon::Innate);
    }

    takes_incarnon_genesis(&item.unique_name).then(|| {
        if adapted.contains(item.unique_name.as_str()) {
            FoundryIncarnon::GenesisInstalled
        } else {
            FoundryIncarnon::GenesisCompatible
        }
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wf_inventory::Inventory;

    use super::*;
    use crate::catalog::Catalog;
    use crate::catalog::fixtures::{entries, inventory, inventory_with};

    const PRISMA_SKANA: &str = "/Lotus/Weapons/VoidTrader/PrismaSkana";
    const CATALOG: &str = r#"[
        {"uniqueName":"/Lotus/Weapons/VoidTrader/PrismaSkana","name":"Prisma Skana",
         "category":"Melee","type":"Melee","tradable":false,"masterable":true},
        {"uniqueName":"/Lotus/Weapons/Syndicates/PerrinSequence/Pistols/PSDualCestra",
         "name":"Secura Dual Cestra",
         "category":"Secondary","type":"Pistol","tradable":false,"masterable":true},
        {"uniqueName":"/Lotus/Weapons/Tenno/Zariman/Pistols/HeavyPistol/ZarimanHeavyPistol","name":"Laetum",
         "category":"Secondary","type":"Pistol","tradable":false,"masterable":true,
         "tags":["Zariman","Incarnon"]}
    ]"#;

    fn incarnon(inventory: &Inventory, name: &str) -> Option<FoundryIncarnon> {
        let catalog = Catalog::from_json(CATALOG, "[]", "[]").unwrap();
        let item = catalog.items().find(|item| item.name == name).unwrap();
        incarnon_of(item, &inventory.adapted_incarnons())
    }

    #[test]
    fn genesis_fits_listed_weapons_only() {
        let inventory = inventory();
        assert_eq!(
            incarnon(&inventory, "Prisma Skana"),
            Some(FoundryIncarnon::GenesisCompatible)
        );
        assert_eq!(incarnon(&inventory, "Secura Dual Cestra"), None);
    }

    #[test]
    fn innate_and_installed() {
        assert_eq!(
            incarnon(&inventory(), "Laetum"),
            Some(FoundryIncarnon::Innate)
        );

        let installed = inventory_with(|value| {
            entries(value, "Melee").push(json!({
                "ItemType": PRISMA_SKANA,
                "ItemId": { "$oid": "00000000000000000000beef" },
                "XP": 0,
                "SkillTree": "0121",
            }));
        });
        assert_eq!(
            incarnon(&installed, "Prisma Skana"),
            Some(FoundryIncarnon::GenesisInstalled)
        );
    }
}

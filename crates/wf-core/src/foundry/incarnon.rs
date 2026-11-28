use std::collections::HashSet;

use serde::Serialize;
use wf_data::Item;

use crate::identity::ItemTable;
use crate::view::View;

const INNATE_TAG: &str = "Incarnon";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FoundryIncarnon {
    Innate,
    GenesisInstalled,
    GenesisCompatible,
}

pub(crate) struct IncarnonWeapons<'a> {
    items: &'a ItemTable,
    adapted: HashSet<&'a str>,
}

impl<'a> IncarnonWeapons<'a> {
    pub(crate) fn new(view: &View<'a>) -> Self {
        Self {
            items: view.items,
            adapted: view.account.inventory.adapted_incarnons(),
        }
    }

    pub(crate) fn incarnon_of(&self, item: &Item) -> Option<FoundryIncarnon> {
        let innate = item
            .tags
            .iter()
            .flatten()
            .any(|tag| tag.eq_ignore_ascii_case(INNATE_TAG));
        if innate {
            return Some(FoundryIncarnon::Innate);
        }

        self.items.incarnon_genesis(&item.unique_name)?;
        Some(if self.adapted.contains(item.unique_name.as_str()) {
            FoundryIncarnon::GenesisInstalled
        } else {
            FoundryIncarnon::GenesisCompatible
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wf_inventory::Inventory;

    use super::*;
    use crate::catalog::Catalog;
    use crate::catalog::fixtures::{entries, inventory, inventory_with};
    use crate::view::Fixture;

    const CATALOG: &str = r#"[
        {"uniqueName":"/Lotus/Powersuits/Loki/LokiPrime","name":"Loki Prime",
         "category":"Warframes","type":"Warframe","tradable":false,"masterable":true},
        {"uniqueName":"/Lotus/Weapons/VoidTrader/PrismaSkana","name":"Prisma Skana",
         "category":"Melee","type":"Melee","tradable":false,"masterable":true},
        {"uniqueName":"/Lotus/Weapons/Tenno/Melee/DualShortSword/DualShortSword","name":"Dual Skana",
         "category":"Melee","type":"Melee","tradable":false,"masterable":true},
        {"uniqueName":"/Lotus/Weapons/Syndicates/PerrinSequence/Pistols/PSDualCestra",
         "name":"Secura Dual Cestra",
         "category":"Secondary","type":"Pistol","tradable":false,"masterable":true},
        {"uniqueName":"/Lotus/Weapons/Tenno/Zariman/Pistols/HeavyPistol/ZarimanHeavyPistol","name":"Laetum",
         "category":"Secondary","type":"Pistol","tradable":false,"masterable":true,
         "tags":["Zariman","Incarnon"]},
        {"uniqueName":"/Lotus/Types/Items/MiscItems/IncarnonAdapters/Melee/SkanaIncarnonUnlocker",
         "name":"Skana Incarnon Genesis","category":"Misc","type":"Equipment Adapter","tradable":false},
        {"uniqueName":"/Lotus/Types/Items/MiscItems/IncarnonAdapters/Secondary/CestraIncarnonUnlocker",
         "name":"Cestra Incarnon Genesis","category":"Misc","type":"Equipment Adapter","tradable":false}
    ]"#;

    fn incarnon(inventory: Inventory, name: &str) -> Option<FoundryIncarnon> {
        let fixture = Fixture::new(Catalog::from_json(CATALOG, "[]", "[]").unwrap(), inventory);
        let item = fixture
            .catalog
            .items()
            .find(|item| item.name == name)
            .unwrap();
        IncarnonWeapons::new(&fixture.view()).incarnon_of(item)
    }

    fn with_skill_tree(category: &str, name: &str) -> Inventory {
        let catalog = Catalog::from_json(CATALOG, "[]", "[]").unwrap();
        let item = catalog.items().find(|item| item.name == name).unwrap();
        inventory_with(|value| {
            entries(value, category).push(json!({
                "ItemType": item.unique_name,
                "ItemId": { "$oid": "00000000000000000000beef" },
                "XP": 0,
                "SkillTree": "0121",
            }));
        })
    }

    #[test]
    fn genesis_fits_weapons_named_after_the_adapter() {
        let compatible = Some(FoundryIncarnon::GenesisCompatible);
        assert_eq!(incarnon(inventory(), "Prisma Skana"), compatible);
        assert_eq!(incarnon(inventory(), "Secura Dual Cestra"), compatible);
        assert_eq!(incarnon(inventory(), "Dual Skana"), None);
        assert_eq!(incarnon(inventory(), "Loki Prime"), None);
    }

    #[test]
    fn innate_before_installed_before_compatible() {
        let innate = Some(FoundryIncarnon::Innate);
        assert_eq!(incarnon(inventory(), "Laetum"), innate);
        assert_eq!(
            incarnon(with_skill_tree("Pistols", "Laetum"), "Laetum"),
            innate
        );
        assert_eq!(
            incarnon(with_skill_tree("Melee", "Prisma Skana"), "Prisma Skana"),
            Some(FoundryIncarnon::GenesisInstalled)
        );
    }
}

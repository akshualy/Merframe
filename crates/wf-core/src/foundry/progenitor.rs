use std::collections::HashMap;

use serde::Serialize;
use wf_inventory::ProgenitorBuff;

use crate::view::View;

const MAX_ROLL: u32 = 0x3FFF_FFFF;
const LOWEST_PERCENT: f64 = 25.0;
const HIGHEST_PERCENT: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub enum ProgenitorElement {
    Impact,
    Heat,
    Cold,
    Electricity,
    Toxin,
    Magnetic,
    Radiation,
}

impl ProgenitorElement {
    fn of_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "InnateImpactDamage" => Self::Impact,
            "InnateHeatDamage" => Self::Heat,
            "InnateFreezeDamage" => Self::Cold,
            "InnateElectricityDamage" => Self::Electricity,
            "InnateToxinDamage" => Self::Toxin,
            "InnateMagDamage" => Self::Magnetic,
            "InnateRadDamage" => Self::Radiation,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct FoundryProgenitorBonus {
    pub element: ProgenitorElement,
    pub percent: f64,
    pub maxed: bool,
}

impl FoundryProgenitorBonus {
    pub(crate) fn of_buff(buff: &ProgenitorBuff) -> Option<Self> {
        let span = HIGHEST_PERCENT - LOWEST_PERCENT;
        let percent = LOWEST_PERCENT + span * f64::from(buff.value) / f64::from(MAX_ROLL);
        Some(Self {
            element: ProgenitorElement::of_tag(&buff.tag)?,
            percent: (percent * 10.0).round() / 10.0,
            maxed: buff.value == MAX_ROLL,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct FoundryProgenitorCopy {
    pub number: usize,
    pub custom_name: Option<String>,
    pub rank: u32,
    pub bonus: FoundryProgenitorBonus,
}

pub(crate) fn progenitor_copies<'a>(
    view: &View<'a>,
) -> HashMap<&'a str, Vec<FoundryProgenitorCopy>> {
    let mut owned: Vec<_> = view
        .account
        .inventory
        .equipment()
        .filter_map(|copy| {
            let bonus = FoundryProgenitorBonus::of_buff(&copy.progenitor_buff()?)?;
            Some((copy, view.catalog.item(&copy.item_type)?, bonus))
        })
        .collect();
    owned.sort_by_key(|(copy, ..)| copy.item_id.as_str());

    let mut copies: HashMap<&str, Vec<FoundryProgenitorCopy>> = HashMap::new();
    for (copy, item, bonus) in owned {
        let weapon = copies.entry(copy.item_type.as_str()).or_default();
        weapon.push(FoundryProgenitorCopy {
            number: weapon.len() + 1,
            custom_name: copy.custom_name().map(str::to_owned),
            rank: item.mastery_rank_at(copy.xp),
            bonus,
        });
    }

    copies
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::catalog::Catalog;
    use crate::catalog::fixtures::{entries, inventory_with};
    use crate::view::Fixture;

    const KUVA_KOHM: &str = "/Lotus/Weapons/Grineer/KuvaLich/LongGuns/Kohm/KuvaKohm";
    const CATALOG: &str = r#"[
        {"uniqueName":"/Lotus/Weapons/Grineer/KuvaLich/LongGuns/Kohm/KuvaKohm","name":"Kuva Kohm",
         "category":"Primary","type":"Shotgun","tradable":false,"masterable":true,"maxLevelCap":40}
    ]"#;

    fn kohm(oid: &str, xp: u64, tag: &str, roll: u32) -> serde_json::Value {
        let fingerprint = json!({ "buffs": [{ "Tag": tag, "Value": roll }] });
        json!({
            "ItemType": KUVA_KOHM,
            "ItemId": { "$oid": oid },
            "XP": xp,
            "UpgradeType": "/Lotus/Weapons/Grineer/KuvaLich/Upgrades/InnateDamageRandomMod",
            "UpgradeFingerprint": fingerprint.to_string(),
        })
    }

    #[test]
    fn bonus_per_copy_oldest_first() {
        let inventory = inventory_with(|value| {
            let guns = entries(value, "LongGuns");
            guns.retain(|gun| gun["ItemType"] != KUVA_KOHM);
            guns.push(kohm(
                "00000000000000000000beef",
                800_000,
                "InnateMagDamage",
                1_073_741_823,
            ));
            guns.push(kohm(
                "00000000000000000000beee",
                4_500,
                "InnateFreezeDamage",
                9_203_501,
            ));
            guns.push(kohm("00000000000000000000bef0", 0, "InnateFireRate", 5));
        });
        let fixture = Fixture::new(Catalog::from_json(CATALOG, "[]", "[]").unwrap(), inventory);
        let copies = progenitor_copies(&fixture.view());
        assert_eq!(
            copies[KUVA_KOHM],
            [
                FoundryProgenitorCopy {
                    number: 1,
                    custom_name: None,
                    rank: 3,
                    bonus: FoundryProgenitorBonus {
                        element: ProgenitorElement::Cold,
                        percent: 25.3,
                        maxed: false,
                    },
                },
                FoundryProgenitorCopy {
                    number: 2,
                    custom_name: None,
                    rank: 40,
                    bonus: FoundryProgenitorBonus {
                        element: ProgenitorElement::Magnetic,
                        percent: 60.0,
                        maxed: true,
                    },
                },
            ]
        );
    }
}

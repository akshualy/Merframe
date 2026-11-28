use std::collections::HashMap;

use wf_data::Item;

use crate::text::contains_word;

const GENESIS_ADAPTER_SUFFIX: &str = " Incarnon Genesis";
const GENESIS_WEAPON_CATEGORIES: [&str; 3] = ["Primary", "Secondary", "Melee"];
const NAMESAKES_WITHOUT_GENESIS: [&str; 1] = ["Dual Skana"];

pub(super) fn genesis_adapters(items: &[Item]) -> HashMap<String, String> {
    let adapters: Vec<(&str, &Item)> = items
        .iter()
        .filter_map(|item| Some((item.name.strip_suffix(GENESIS_ADAPTER_SUFFIX)?, item)))
        .collect();
    items
        .iter()
        .filter(|item| GENESIS_WEAPON_CATEGORIES.contains(&item.category.as_str()))
        .filter(|item| !NAMESAKES_WITHOUT_GENESIS.contains(&item.name.as_str()))
        .filter_map(|weapon| {
            let (_, adapter) = adapters
                .iter()
                .find(|(made_for, _)| contains_word(&weapon.name, made_for))?;
            Some((weapon.unique_name.clone(), adapter.unique_name.clone()))
        })
        .collect()
}

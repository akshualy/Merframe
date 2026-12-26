use std::collections::BTreeSet;
use std::iter;

use serde::Serialize;
use wf_data::store_item_to_type;

use super::bounties::{
    BOUNTY_SYNDICATES, ISOLATION_VAULT, endo_per_bundle, reward_image_name, reward_label,
    syndicate_name,
};
use crate::catalog::Catalog;
use crate::identity::ItemTable;

const BOUNTY_ROTATIONS: [char; 3] = ['A', 'B', 'C'];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct BountyAlertOption {
    pub value: String,
    pub name: String,
    pub image_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct BountyAlertOptions {
    pub bounties: Vec<BountyAlertOption>,
    pub rewards: Vec<BountyAlertOption>,
    pub rotation_groups: Vec<BountyRotationAlertGroup>,
    pub rotations: Vec<char>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct BountyRotationAlertGroup {
    pub syndicate: String,
    pub isolation_vaults: bool,
    pub name: String,
}

fn sorted_by_name(mut options: Vec<BountyAlertOption>) -> Vec<BountyAlertOption> {
    options.sort_by(|a, b| a.name.cmp(&b.name));
    options
}

pub(crate) fn bounty_alert_options(catalog: &Catalog, items: &ItemTable) -> BountyAlertOptions {
    let tables = catalog.data().bounty_tables();
    let bounties = tables
        .names()
        .filter_map(|(job_type, name)| {
            let syndicate = BOUNTY_SYNDICATES
                .iter()
                .find(|syndicate| job_type.starts_with(syndicate.job_directory))?;
            Some(BountyAlertOption {
                value: job_type.to_owned(),
                name: format!("{}: {name}", syndicate_name(catalog, syndicate.tag)),
                image_name: None,
            })
        })
        .collect();
    let rewards = tables
        .rewards()
        .map(|reward| store_item_to_type(&reward.store_item))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|item_type| {
            let record = items.resolve(&item_type);
            BountyAlertOption {
                name: match endo_per_bundle(&item_type) {
                    Some(endo) => format!("Endo ({endo} per bundle)"),
                    None => reward_label(&record, 1),
                },
                image_name: reward_image_name(&record),
                value: item_type,
            }
        })
        .collect();
    let rotation_groups = BOUNTY_SYNDICATES
        .iter()
        .flat_map(|syndicate| {
            let group = |isolation_vaults, name| BountyRotationAlertGroup {
                syndicate: syndicate.tag.to_owned(),
                isolation_vaults,
                name,
            };
            let vaults = syndicate
                .isolation_vaults
                .then(|| group(true, format!("{ISOLATION_VAULT}s")));
            iter::once(group(false, syndicate_name(catalog, syndicate.tag))).chain(vaults)
        })
        .collect();

    BountyAlertOptions {
        bounties: sorted_by_name(bounties),
        rewards: sorted_by_name(rewards),
        rotation_groups,
        rotations: BOUNTY_ROTATIONS.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::bounties::tests::catalog;

    #[test]
    fn alert_options_of_the_three_hubs() {
        let options = bounty_alert_options(&catalog(), &ItemTable::default());
        let names = |options: &[BountyAlertOption]| -> Vec<String> {
            options.iter().map(|option| option.name.clone()).collect()
        };

        assert_eq!(
            names(&options.bounties),
            ["SolarisSyndicate: Financial Liberation"]
        );
        assert_eq!(
            names(&options.rewards),
            [
                "1,500 Credits",
                "Cetus Wisp Item",
                "Cryotic",
                "Endo (50 per bundle)"
            ]
        );
        assert_eq!(
            options
                .rotation_groups
                .iter()
                .map(|group| (group.name.as_str(), group.isolation_vaults))
                .collect::<Vec<_>>(),
            [
                ("CetusSyndicate", false),
                ("SolarisSyndicate", false),
                ("EntratiSyndicate", false),
                ("Isolation Vaults", true)
            ]
        );
    }
}

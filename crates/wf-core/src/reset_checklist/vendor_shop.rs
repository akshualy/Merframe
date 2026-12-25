use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::reset_checklist::cadence::ResetCadence;
use crate::store::Store;

const VENDOR_OFFERS_SETTING: &str = "reset_checklist_vendor_offers";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedVendorOffer {
    pub offer_id: String,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VendorOfferItem {
    Kuva,
    Vosfor,
}

impl VendorOfferItem {
    fn from_description(description: &str) -> Option<Self> {
        match description {
            "/Lotus/Language/Items/KuvaDesc"
            | "/Lotus/Language/Duviri/DuviriCircuitSteelPathBIGKuvaRewardDesc" => Some(Self::Kuva),
            "/Lotus/Language/FiveFates/SyndicateVosforCacheDesc" => Some(Self::Vosfor),
            _ => None,
        }
    }
}

pub(crate) type VendorOfferItems = HashMap<String, VendorOfferItem>;

#[derive(Serialize, Deserialize)]
struct WeeklyVendorOffers {
    week_start: DateTime<Utc>,
    items: VendorOfferItems,
}

pub(super) fn known_vendor_offers(store: &Store, now: DateTime<Utc>) -> Result<VendorOfferItems> {
    let week_start = week_start(now);
    let stored: Option<WeeklyVendorOffers> = store.setting(VENDOR_OFFERS_SETTING)?;

    Ok(stored
        .filter(|offers| offers.week_start == week_start)
        .map_or_default(|offers| offers.items))
}

pub(crate) fn remember_vendor_offers(
    store: &Store,
    scanned: Vec<ScannedVendorOffer>,
    now: DateTime<Utc>,
) -> Result<bool> {
    let mut items = known_vendor_offers(store, now)?;
    let known = items.len();

    items.extend(scanned.into_iter().filter_map(|offer| {
        let item = VendorOfferItem::from_description(&offer.description)?;
        Some((offer.offer_id, item))
    }));
    if items.len() == known {
        return Ok(false);
    }

    store.set_setting(
        VENDOR_OFFERS_SETTING,
        &WeeklyVendorOffers {
            week_start: week_start(now),
            items,
        },
    )?;
    Ok(true)
}

fn week_start(now: DateTime<Utc>) -> DateTime<Utc> {
    ResetCadence::Weekly.window(now).activation
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;
    use crate::reset_checklist::context::fixtures::synced_at;

    fn offer(offer_id: &str, description: &str) -> ScannedVendorOffer {
        ScannedVendorOffer {
            offer_id: offer_id.to_owned(),
            description: format!("/Lotus/Language/{description}"),
        }
    }

    #[test]
    fn offers_of_several_shops_in_one_week() {
        let store = Store::in_memory().unwrap();
        let now = synced_at();
        let remember = |scanned| remember_vendor_offers(&store, scanned, now).unwrap();
        let teshin = vec![
            offer("relics", "Items/SyndicateRandomProjectionDesc"),
            offer("teshin", "Items/KuvaDesc"),
        ];
        let natahgasa = vec![
            offer("kuva", "Duviri/DuviriCircuitSteelPathBIGKuvaRewardDesc"),
            offer("vosfor", "FiveFates/SyndicateVosforCacheDesc"),
        ];

        assert!(remember(teshin.clone()));
        assert!(!remember(teshin));
        assert!(remember(natahgasa));

        assert_eq!(
            known_vendor_offers(&store, now).unwrap(),
            [
                ("teshin".to_owned(), VendorOfferItem::Kuva),
                ("kuva".to_owned(), VendorOfferItem::Kuva),
                ("vosfor".to_owned(), VendorOfferItem::Vosfor),
            ]
            .into()
        );
        assert_eq!(
            known_vendor_offers(&store, now + TimeDelta::weeks(1)).unwrap(),
            VendorOfferItems::new()
        );
    }
}

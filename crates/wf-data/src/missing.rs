use std::collections::HashMap;

use serde_json::value::RawValue;

use crate::error::{DataError, Result};
use crate::item::Drop;

pub(crate) const MISSING_DICTIONARY_ENTRIES: &str = include_str!("../data/missing/dict.en.json");
pub(crate) const MISSING_REGIONS: &str = include_str!("../data/missing/ExportRegions.json");
pub(crate) const MISSING_SYNDICATES: &str = include_str!("../data/missing/ExportSyndicates.json");
const MISSING_COMPONENT_DROPS: &str = include_str!("../data/missing/component_drops.json");

fn export_entries(json: &str) -> Result<HashMap<String, &RawValue>> {
    serde_json::from_str(json).map_err(|source| DataError::Parse("export", source))
}

pub(crate) fn with_missing_entries(export: &str, missing: &str) -> Result<String> {
    let mut entries = export_entries(missing)?;
    entries.extend(export_entries(export)?);
    serde_json::to_string(&entries).map_err(|source| DataError::Parse("export", source))
}

pub(crate) fn missing_component_drops() -> Result<HashMap<String, Vec<Drop>>> {
    serde_json::from_str(MISSING_COMPONENT_DROPS)
        .map_err(|source| DataError::Parse("component drop", source))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::Dictionary;
    use crate::star_chart::StarChart;
    use crate::syndicate::parse_syndicates;

    #[test]
    fn export_entries_win() {
        let merged = with_missing_entries(r#"{"a":1}"#, r#"{"a":2,"b":3}"#).unwrap();

        let entries: HashMap<String, u32> = serde_json::from_str(&merged).unwrap();
        assert_eq!(
            entries,
            HashMap::from([("a".to_owned(), 1), ("b".to_owned(), 3)])
        );
    }

    #[test]
    fn missing_tau_entries() {
        let dictionary = Dictionary::from_json(MISSING_DICTIONARY_ENTRIES).unwrap();
        let mut syndicates = parse_syndicates(MISSING_SYNDICATES, &dictionary).unwrap();
        syndicates.sort_by(|a, b| a.name.cmp(&b.name));
        let ranks: Vec<_> = syndicates
            .iter()
            .map(|syndicate| (syndicate.name.as_str(), syndicate.titles[4].name.as_str()))
            .collect();
        assert_eq!(
            ranks,
            [
                ("Cleaving Glaive", "Glaive-Friend"),
                ("Fornax Alliance", "Blockbuster")
            ]
        );

        let chart = StarChart::from_json(MISSING_REGIONS).unwrap();
        let quest = chart.node("TauNode102").unwrap().quest.as_ref().unwrap();
        assert_eq!(quest.name, "Tau");

        assert!(missing_component_drops().is_ok());
    }
}

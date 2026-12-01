use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SidebarPage {
    World,
    ResetChecklist,
    Arbitrations,
    Overlays,
    Inventory,
    Foundry,
    Resources,
    Mastery,
    Relics,
    Rivens,
    Market,
    Analytics,
    Stats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SidebarEntry {
    Page { page: SidebarPage, hidden: bool },
    Separator,
}

impl SidebarEntry {
    fn shown(page: SidebarPage) -> Self {
        Self::Page {
            page,
            hidden: false,
        }
    }

    fn is_page(self, wanted: SidebarPage) -> bool {
        matches!(self, Self::Page { page, .. } if page == wanted)
    }
}

const DEFAULT_GROUPS: [&[SidebarPage]; 3] = [
    &[
        SidebarPage::World,
        SidebarPage::ResetChecklist,
        SidebarPage::Arbitrations,
        SidebarPage::Overlays,
    ],
    &[
        SidebarPage::Inventory,
        SidebarPage::Foundry,
        SidebarPage::Resources,
        SidebarPage::Mastery,
        SidebarPage::Relics,
    ],
    &[
        SidebarPage::Rivens,
        SidebarPage::Market,
        SidebarPage::Analytics,
        SidebarPage::Stats,
    ],
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct SidebarSettings {
    pub sidebar: Vec<SidebarEntry>,
}

impl Default for SidebarSettings {
    fn default() -> Self {
        let groups: Vec<Vec<SidebarEntry>> = DEFAULT_GROUPS
            .iter()
            .map(|group| group.iter().copied().map(SidebarEntry::shown).collect())
            .collect();

        Self {
            sidebar: groups.join(&SidebarEntry::Separator),
        }
    }
}

impl SidebarSettings {
    fn with_new_pages(mut sidebar: Vec<SidebarEntry>) -> Self {
        let new_pages: Vec<SidebarEntry> = DEFAULT_GROUPS
            .concat()
            .into_iter()
            .filter(|&page| !sidebar.iter().any(|entry| entry.is_page(page)))
            .map(SidebarEntry::shown)
            .collect();
        sidebar.extend(new_pages);

        Self { sidebar }
    }

    fn without_stats() -> Self {
        let mut settings = Self::default();
        for entry in &mut settings.sidebar {
            if let SidebarEntry::Page { page, hidden } = entry {
                *hidden = *page == SidebarPage::Stats;
            }
        }

        settings
    }
}

#[derive(Deserialize)]
struct StoredSidebarSettings {
    sidebar: Option<Vec<serde_json::Value>>,
    stats_tab_enabled: Option<bool>,
}

impl<'de> Deserialize<'de> for SidebarSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let stored = StoredSidebarSettings::deserialize(deserializer)?;

        Ok(match (stored.sidebar, stored.stats_tab_enabled) {
            (Some(entries), _) => Self::with_new_pages(
                entries
                    .into_iter()
                    .filter_map(|entry| serde_json::from_value(entry).ok())
                    .collect(),
            ),
            (None, Some(false)) => Self::without_stats(),
            (None, _) => Self::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::settings::Settings;

    #[test]
    fn stored_layout_gains_new_pages() {
        let stored: SidebarSettings = serde_json::from_value(json!({
            "sidebar": [
                {"kind": "page", "page": "market", "hidden": true},
                {"kind": "separator"},
                {"kind": "page", "page": "page_of_a_later_version", "hidden": false},
                {"kind": "page", "page": "world", "hidden": false},
            ]
        }))
        .unwrap();

        assert_eq!(
            stored.sidebar[..3],
            [
                SidebarEntry::Page {
                    page: SidebarPage::Market,
                    hidden: true
                },
                SidebarEntry::Separator,
                SidebarEntry::shown(SidebarPage::World),
            ]
        );
        assert_eq!(
            stored.sidebar[3],
            SidebarEntry::shown(SidebarPage::ResetChecklist)
        );
    }

    #[test]
    fn disabled_stats_tab_is_hidden() {
        let old: Settings = serde_json::from_value(json!({"stats_tab_enabled": false})).unwrap();
        let hidden: Vec<&SidebarEntry> = old
            .sidebar
            .sidebar
            .iter()
            .filter(|entry| matches!(entry, SidebarEntry::Page { hidden: true, .. }))
            .collect();

        assert_eq!(
            hidden,
            [&SidebarEntry::Page {
                page: SidebarPage::Stats,
                hidden: true
            }]
        );
    }
}

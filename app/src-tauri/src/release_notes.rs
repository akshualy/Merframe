use anyhow::Context;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

const RELEASES: &str = "https://api.github.com/repos/akshualy/Merframe/releases/tags";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct MerframeReleaseNotes {
    pub version: String,
    pub url: String,
    pub changes: Vec<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    html_url: String,
    body: Option<String>,
}

pub async fn fetch(
    http: &reqwest::Client,
    version: &str,
) -> anyhow::Result<Option<MerframeReleaseNotes>> {
    let response = http
        .get(format!("{RELEASES}/v{version}"))
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .context("Fetching the release notes")?;

    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }

    let release: GithubRelease = response
        .error_for_status()
        .context("Fetching the release notes")?
        .json()
        .await
        .context("Reading the release notes")?;
    Ok(Some(MerframeReleaseNotes {
        version: version.to_owned(),
        url: release.html_url,
        changes: changes(release.body.as_deref().unwrap_or_default()),
    }))
}

fn changes(body: &str) -> Vec<String> {
    let mut changes = Vec::new();
    let mut new_contributors = false;
    for line in body.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            new_contributors = heading == "New Contributors";
            continue;
        }

        if new_contributors {
            continue;
        }

        let Some(item) = line.strip_prefix("* ").or_else(|| line.strip_prefix("- ")) else {
            continue;
        };

        let (title, author) = item.rsplit_once(" by @").unwrap_or((item, ""));
        let change = capitalised(title);
        if !author.contains("[bot]") && !changes.contains(&change) {
            changes.push(change);
        }
    }

    changes
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_from_generated_notes() {
        let body = "## What's Changed\r\n\
            * properly use plurals where possible by @someone in https://github.com/akshualy/Merframe/pull/169\r\n\
            * Add a \"safe to list\" marker on items by @someone in https://github.com/akshualy/Merframe/pull/199\r\n\
            - fix the relic overlay\r\n\
            * Update all non-major dependencies by @renovate[bot] in https://github.com/akshualy/Merframe/pull/200\r\n\
            * fix the relic overlay by @someone in https://github.com/akshualy/Merframe/pull/201\r\n\
            \r\n\
            ## New Contributors\r\n\
            * @someone made their first contribution in https://github.com/akshualy/Merframe/pull/169\r\n\
            \r\n\
            **Full Changelog**: https://github.com/akshualy/Merframe/compare/v0.9.1...v1.0.0";

        assert_eq!(
            changes(body),
            [
                "Properly use plurals where possible",
                "Add a \"safe to list\" marker on items",
                "Fix the relic overlay",
            ]
        );
    }
}

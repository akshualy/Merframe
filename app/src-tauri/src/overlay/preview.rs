use std::sync::Arc;

use anyhow::bail;
use chrono::Utc;
use tauri::{AppHandle, Runtime};
use wf_core::{Ducatering, ItemSummary, PendingRoll};

use super::larvling::{SAMPLE_WEAPON, on_larvling_weapon};
use super::portau::show_sample_portau;
use super::riven::show_riven;
use super::{Kind, RecommendationTrigger, enabled, hide, on_ducatering, show, show_rewards};
use crate::state::{AppState, lock, read};

pub fn toggle_preview<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    kind: Kind,
) -> anyhow::Result<()> {
    if !enabled(&read(&state.settings), kind) {
        bail!("The overlay is turned off");
    }

    let previewed = lock(&state.overlays.state).preview;
    if let Some(previewed) = previewed {
        hide(app, state, previewed);
    }
    if previewed == Some(kind) {
        return Ok(());
    }

    lock(&state.overlays.state).preview = Some(kind);
    let shown = show_sample(app, state, kind);
    if shown.is_err() {
        lock(&state.overlays.state).preview = None;
    }

    shown
}

fn show_sample<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    kind: Kind,
) -> anyhow::Result<()> {
    match kind {
        Kind::RelicReward => {
            let rewards = sample_parts(&ducatering_run(state)?)?;
            let screen = lock(&state.core).recommend(&rewards);
            show_rewards(app, state, None, screen);
        }
        Kind::RelicRecommendation => {
            let void_traces = lock(&state.core)
                .void_traces()
                .and_then(|traces| u32::try_from(traces).ok());
            show(app, state, kind, |slots| {
                slots.recommendation = Some(RecommendationTrigger {
                    tier: None,
                    void_traces,
                });
            });
        }
        Kind::Riven => {
            let tab = lock(&state.core).rivens_tab().ok_or_else(no_inventory)?;
            let Some(mut row) = tab.unveiled.into_iter().next() else {
                bail!("No unveiled riven in the inventory");
            };

            if read(&state.settings).overlays.riven.overlay_riven_split {
                row.pending = Some(PendingRoll::from(&row));
            }

            show_riven(app, state, row);
        }
        Kind::RivenOfferedRoll => bail!("The offered roll is tested with the Riven overlay"),
        Kind::Ducatering => {
            let progress = ducatering_run(state)?.progress();
            on_ducatering(app, state, Some(progress));
        }
        Kind::Notification => bail!("Notifications are tested from the settings page"),
        Kind::ArbitrationLive => {
            let Some(run) = lock(&state.core).arbitration_runs()?.into_iter().next() else {
                bail!("No arbitration run recorded yet");
            };
            super::show_arbitration_run(app, state, Box::new(run));
        }
        Kind::Portau => show_sample_portau(app, state),
        Kind::LarvlingWeapon => {
            if !on_larvling_weapon(app, state, SAMPLE_WEAPON) {
                return Err(no_inventory());
            }
        }
    }

    Ok(())
}

fn ducatering_run(state: &AppState) -> anyhow::Result<Ducatering> {
    let filter = read(&state.settings).overlays.ducatering.filter();
    lock(&state.core)
        .ducatering(Utc::now(), &filter)
        .ok_or_else(no_inventory)
}

fn no_inventory() -> anyhow::Error {
    anyhow::anyhow!("No inventory loaded yet")
}

fn sample_parts(run: &Ducatering) -> anyhow::Result<Vec<ItemSummary>> {
    let parts: Vec<ItemSummary> = run
        .progress()
        .items
        .into_iter()
        .take(4)
        .map(|entry| entry.item)
        .collect();
    if parts.is_empty() {
        bail!("No Prime parts match the Ducatering filters");
    }

    Ok(parts)
}

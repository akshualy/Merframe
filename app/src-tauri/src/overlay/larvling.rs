use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Runtime};
use tracing::debug;
use wf_core::is_adversary_weapon;

use super::{Kind, hide, show};
use crate::state::{AppState, lock};

pub(super) const SAMPLE_WEAPON: &str = "/Lotus/Weapons/Grineer/KuvaLich/LongGuns/Ogris/KuvaOgris";

const OFFER_LIFETIME: Duration = Duration::from_secs(30);

pub(super) fn on_larvling_weapon<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    item_type: &str,
) -> bool {
    let Some(weapon) = lock(&state.core).larvling_weapon(item_type) else {
        return false;
    };
    show(app, state, Kind::LarvlingWeapon, |slots| {
        slots.larvling = Some(weapon);
    });
    true
}

pub(super) fn on_store_weapon<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    item_type: &str,
    at: f64,
) {
    let adversary = lock(&state.core)
        .catalog()
        .item(item_type)
        .is_some_and(is_adversary_weapon);
    if !adversary {
        return;
    }

    let offered = lock(&state.overlays.screens).adversary_weapon_loaded(at);
    let Some(offer) = offered else {
        return;
    };

    debug!(item_type, "Larvling or Candidate offers a weapon");
    if !on_larvling_weapon(app, state, item_type) {
        return;
    }

    let app = app.clone();
    let state = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(OFFER_LIFETIME).await;
        let expired = lock(&state.overlays.screens).weapon_offer.expired(offer);
        if expired {
            hide(&app, &state, Kind::LarvlingWeapon);
        }
    });
}

pub(super) fn end_weapon_offer<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, at: f64) {
    let ended = lock(&state.overlays.screens).weapon_offer.mission_ended(at);
    if ended {
        hide(app, state, Kind::LarvlingWeapon);
    }
}

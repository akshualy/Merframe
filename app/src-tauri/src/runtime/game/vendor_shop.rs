use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Runtime};
use tracing::{debug, warn};
use wf_core::ScannedVendorOffer;
use wf_scan::VendorShopOffer;

use super::{ScreenWatch, settled, ticks, watch_openings};
use crate::runtime::{AppEvent, blocking, emit_with_reset_checklist};
use crate::state::{AppState, lock};

const VENDOR_SHOP_TICK: Duration = Duration::from_millis(250);

pub(crate) async fn vendor_shop_task<R: Runtime>(app: AppHandle<R>, state: Arc<AppState>) {
    watch_openings(
        &app,
        &state,
        &state.open_screens.vendor_shop,
        "Vendor shop not read, its Kuva and Vosfor purchases are not counted",
        &wf_scan::VENDOR_SHOP,
        watch_vendor_shop,
    )
    .await;
}

async fn watch_vendor_shop<R: Runtime>(mut screen: ScreenWatch<'_, R, Vec<VendorShopOffer>>) {
    let mut tick = ticks(VENDOR_SHOP_TICK);
    let mut last = None;
    let mut remembered = Vec::new();
    while screen.next_tick(&mut tick).await {
        let offers = screen.read().await;
        if let Some(offers) = settled(&mut last, offers)
            && *offers != remembered
        {
            remembered.clone_from(offers);
            remember_offers(screen.app, screen.state, offers).await;
        }
    }
}

async fn remember_offers<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    offers: &[VendorShopOffer],
) {
    debug!(offers = offers.len(), "Vendor shop read");

    let scanned = offers
        .iter()
        .map(|offer| ScannedVendorOffer {
            offer_id: offer.offer_id.clone(),
            description: offer.description.clone(),
        })
        .collect();
    let owned = Arc::clone(state);
    let changed = blocking("remember vendor offers", move || {
        lock(&owned.core).remember_vendor_offers(scanned, Utc::now())
    })
    .await;
    match changed {
        Some(Ok(true)) => {
            emit_with_reset_checklist(app, state, AppEvent::ResetChecklistUpdated);
        }
        Some(Err(error)) => warn!(%error, "Vendor offers not saved"),
        Some(Ok(false)) | None => {}
    }
}

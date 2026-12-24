use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Runtime};
use tracing::{debug, warn};
use wf_core::{CoreEvent, ScannedTrade, ScannedTradeItem};
use wf_scan::{TradeContents, TradeScreen};

use super::{ScreenWatch, core_events, dispatch, ticks, watch_openings};
use crate::state::AppState;

const TRADE_TICK: Duration = Duration::from_millis(50);
const TRADE_WATCH_LIFETIME: Duration = Duration::from_secs(600);

fn scanned_trade(trade: TradeContents) -> ScannedTrade {
    let items = |slots: Vec<wf_scan::TradeSlot>| {
        slots
            .into_iter()
            .map(|slot| ScannedTradeItem {
                name: slot.name,
                item_type: slot.item_type,
                count: i64::from(slot.count),
                fingerprint: slot.fingerprint,
            })
            .collect()
    };
    ScannedTrade {
        partner: trade.partner,
        offered: items(trade.offered),
        received: items(trade.received),
    }
}

pub(crate) async fn trade_task<R: Runtime>(app: AppHandle<R>, state: Arc<AppState>) {
    watch_openings(
        &app,
        &state,
        &state.open_screens.trade,
        "Trade screen not watched, the trade is not recorded",
        &wf_scan::TRADE_SCREEN,
        watch_trade,
    )
    .await;
}

async fn completed_trade<R: Runtime>(
    mut screen: ScreenWatch<'_, R, TradeScreen>,
    unreadable: &mut bool,
) -> Option<ScannedTrade> {
    let mut tick = ticks(TRADE_TICK);
    while screen.next_tick(&mut tick).await {
        let Some(trade) = screen.read().await.filter(|trade| trade.completed) else {
            continue;
        };

        if let Some(contents) = trade.contents {
            debug!(?contents, "Trade screen read");
            return Some(scanned_trade(contents));
        }

        *unreadable = true;
    }

    None
}

async fn watch_trade<R: Runtime>(screen: ScreenWatch<'_, R, TradeScreen>) {
    let app = screen.app;
    let state = screen.state;

    let mut unreadable = false;
    let completed = completed_trade(screen, &mut unreadable);
    let screen = match tokio::time::timeout(TRADE_WATCH_LIFETIME, completed).await {
        Ok(Some(screen)) => screen,
        _ if unreadable => {
            warn!("Completed trade could not be read, not recorded");
            dispatch(app, state, vec![CoreEvent::TradeNotRecorded]).await;
            return;
        }
        Ok(None) => {
            debug!("Trade screen closed without a completed trade");
            return;
        }
        Err(_) => {
            debug!(
                seconds = TRADE_WATCH_LIFETIME.as_secs(),
                "Trade screen watched to the limit without a completed trade"
            );
            return;
        }
    };

    let handled = core_events(app, state, "completed trade", move |core| {
        core.handle_trade_screen(&screen, Utc::now())
    })
    .await;
    if let Err(error) = handled {
        warn!(%error, "Core rejected the completed trade");
    }
}

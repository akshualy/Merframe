use std::sync::Arc;
use std::time::Instant;

use tauri::{AppHandle, Runtime};
use tokio::sync::watch;
use tracing::debug;
use wf_core::Ducatering;
use wf_log::{DialogButtons, Event as LogEvent};
use wf_scan::{
    DUCAT_KIOSK, GameScreen, GameScreenId, PORTAU_MATCH, RELIC_REWARDS, RELIC_SELECT, RIVEN_DIALOG,
    RIVEN_STATION, TRADE_SCREEN, VENDOR_SHOP,
};
use wf_worldstate::RelicTier;

use super::broken::{check_screen_script, overlay};
use super::larvling::{end_weapon_offer, on_store_weapon};
use super::relic::scan_recommendation;
use super::riven::{
    arm_station_answer, on_dialog_answer, riven_item_type, show_linked_riven,
    show_station_selection,
};
use super::{Kind, Screens, follow_game_screen, follow_game_window, hide, preload};
use crate::runtime;
use crate::state::{AppState, lock};

pub fn on_log_event<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    event: &LogEvent,
    at: f64,
) {
    let screens = &state.overlays.screens;
    let open = &state.open_screens;

    match event {
        LogEvent::SquadRewardInfoComplete | LogEvent::RelicRewardsShown => {
            lock(screens).reward.tiles_shown(at);
            check_screen_script(app, state, &RELIC_REWARDS);
            runtime::scan_rewards(app, state);
        }
        LogEvent::ConsoleOpened => {
            lock(screens).game.console_opened(at);
            preload(app, state, Kind::Riven);
        }
        LogEvent::StarChartOpened => preload(app, state, Kind::RelicRecommendation),
        LogEvent::RelicRewardScreenOpened => {
            preload(app, state, Kind::RelicReward);
            preload(app, state, Kind::RelicRecommendation);
        }
        LogEvent::MissionCleared => lock(screens).game.set_mission(None),
        LogEvent::MissionSet { void_tier, .. } => lock(screens)
            .game
            .set_mission(void_tier.as_deref().and_then(RelicTier::from_modifier)),
        LogEvent::RelicSelectScreenLoaded => relic_select(app, state, at),
        LogEvent::RelicRewardScreenClosed => {
            close_if(app, state, GameScreenId::RelicRewards, |s| {
                s.reward.screen_closed()
            });
        }
        LogEvent::InputMappingReset => close_if(app, state, GameScreenId::RelicSelect, |s| {
            s.recommendation.input_reset(at)
        }),
        LogEvent::PurchaseDialogHudVisibility { count } => {
            close_if(app, state, GameScreenId::RivenDialog, |s| {
                s.chat_link_layers(*count, at)
            });
        }
        LogEvent::RivenDialog { item_path } => riven_dialog(app, state, item_path, at),
        LogEvent::RivenRerollScreenLoaded => {
            lock(screens).cycling.screen_loaded(at);
            preload(app, state, Kind::RivenOfferedRoll);
            check_screen_script(app, state, &RIVEN_STATION);
            show_station_selection(app, state);
        }
        LogEvent::ConfirmDialog {
            buttons: DialogButtons::YesNo,
        } if lock(screens).cycling.is_open() => arm_station_answer(state, at),
        LogEvent::TradeScreen { visible } => {
            set_screen_open(app, state, &open.trade, &TRADE_SCREEN, *visible);
        }
        LogEvent::DucatKiosk { visible } => {
            set_screen_open(app, state, &open.kiosk, &DUCAT_KIOSK, *visible);
        }
        LogEvent::VendorShop { visible } => {
            set_screen_open(app, state, &open.vendor_shop, &VENDOR_SHOP, *visible);
        }
        LogEvent::PortauMatch { visible: true } => {
            preload(app, state, Kind::Portau);
            opened(&open.portau);
        }
        LogEvent::PortauMatch { visible: false } => {
            close_screen(state, &open.portau, GameScreenId::PortauMatch);
        }
        LogEvent::PortauMove => open_screen(app, state, &open.portau, &PORTAU_MATCH),
        LogEvent::WindowFocus { focused } => window_focus(app, state, *focused),
        LogEvent::DialogAnswered { accepted: true } => on_dialog_answer(app, state, at),
        LogEvent::DialogAnswered { accepted: false } => lock(screens).cycling.reject_answer(),
        LogEvent::AdversaryManifestLoaded => lock(screens).adversary_manifest_loaded(at),
        LogEvent::StoreWeaponLoaded { item_type } => on_store_weapon(app, state, item_type, at),
        LogEvent::MissionLocationUnlocked => end_weapon_offer(app, state, at),
        LogEvent::SceneTornDown => {
            close_if(app, state, GameScreenId::RivenStation, |s| {
                s.cycling.scene_torn_down(at)
            });
            end_weapon_offer(app, state, at);
        }
        LogEvent::InventorySynced | LogEvent::InventoryCommitted => runtime::capture(app, state),
        LogEvent::DucatSale => ducat_sale(state),
        _ => {}
    }
}

fn opened(open: &watch::Sender<Option<Instant>>) {
    open.send_if_modified(|since| {
        if since.is_some() {
            return false;
        }

        *since = Some(Instant::now());
        true
    });
}

fn open_screen<R: Runtime, T: 'static>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    open: &watch::Sender<Option<Instant>>,
    screen: &'static GameScreen<T>,
) {
    check_screen_script(app, state, screen);
    opened(open);
}

fn set_screen_open<R: Runtime, T: 'static>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    open: &watch::Sender<Option<Instant>>,
    screen: &'static GameScreen<T>,
    visible: bool,
) {
    if visible {
        open_screen(app, state, open, screen);
    } else {
        close_screen(state, open, screen.id);
    }
}

fn close_screen(state: &AppState, open: &watch::Sender<Option<Instant>>, screen: GameScreenId) {
    state.overlays.screen_closed(screen);
    open.send_replace(None);
}

fn close_if<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    screen: GameScreenId,
    transition: impl FnOnce(&mut Screens) -> bool,
) {
    let closed = transition(&mut lock(&state.overlays.screens));
    if !closed {
        return;
    }

    state.overlays.screen_closed(screen);
    if let Some(kind) = overlay(screen) {
        hide(app, state, kind);
    }
}

fn riven_dialog<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, item_path: &str, at: f64) {
    let Some(item_type) = riven_item_type(item_path) else {
        return;
    };

    check_screen_script(app, state, &RIVEN_DIALOG);
    let shown = lock(&state.overlays.screens).riven_line(at);
    if let Some(generation) = shown {
        show_linked_riven(app, state, item_type, generation);
    }
}

fn relic_select<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, at: f64) {
    check_screen_script(app, state, &RELIC_SELECT);
    let opened = lock(&state.overlays.screens).relic_select_loaded(at);
    if let Some(generation) = opened {
        scan_recommendation(app, state, generation);
    }

    runtime::watch_relic_picker(app, state);
}

fn ducat_sale(state: &AppState) {
    if state
        .ducatering
        .send_if_modified(|run| run.as_mut().is_some_and(Ducatering::sold))
    {
        debug!("Ducatering sale recorded");
    }
}

fn window_focus<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, focused: bool) {
    state.focus.changed(focused);
    if focused {
        follow_game_screen(app, state);
    } else {
        follow_game_window(app, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::OpenGameScreens;

    #[test]
    fn resume_after_late_game_detection() {
        let screens = OpenGameScreens::default();
        let mut trade = screens.trade.subscribe();
        let kiosk = screens.kiosk.subscribe();

        opened(&screens.trade);
        let since = *trade.borrow_and_update();
        opened(&screens.trade);
        assert!(!trade.has_changed().unwrap());

        screens.resume();
        assert!(trade.has_changed().unwrap());
        assert_eq!(*trade.borrow(), since);
        assert!(!kiosk.has_changed().unwrap());
    }
}

use std::sync::Arc;

use tauri::{AppHandle, Runtime};
use tracing::debug;
use wf_core::Ducatering;
use wf_log::{DialogButtons, Event as LogEvent};
use wf_worldstate::RelicTier;

use super::broken::{OverlayGameScreen, check_screen_script};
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
            check_screen_script(app, state, OverlayGameScreen::RelicRewards);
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
            close_if(app, state, Kind::RelicReward, |s| s.reward.screen_closed());
        }
        LogEvent::InputMappingReset => close_if(app, state, Kind::RelicRecommendation, |s| {
            s.recommendation.input_reset(at)
        }),
        LogEvent::PurchaseDialogHudVisibility { count } => {
            close_if(app, state, Kind::Riven, |s| s.chat_link_layers(*count, at));
        }
        LogEvent::RivenDialog { item_path } => riven_dialog(app, state, item_path, at),
        LogEvent::RivenRerollScreenLoaded => {
            lock(screens).cycling.screen_loaded(at);
            preload(app, state, Kind::RivenOfferedRoll);
            check_screen_script(app, state, OverlayGameScreen::RivenStation);
            show_station_selection(app, state);
        }
        LogEvent::ConfirmDialog {
            buttons: DialogButtons::YesNo,
        } if lock(screens).cycling.is_open() => arm_station_answer(state, at),
        LogEvent::TradeScreen { visible } => {
            open.trade.send_replace(*visible);
        }
        LogEvent::DucatKiosk { visible } => {
            if *visible {
                check_screen_script(app, state, OverlayGameScreen::DucatKiosk);
            }

            open.kiosk.send_replace(*visible);
        }
        LogEvent::PortauMatch { visible } => {
            if *visible {
                preload(app, state, Kind::Portau);
            }

            open.portau.send_replace(*visible);
        }
        LogEvent::PortauMove => {
            check_screen_script(app, state, OverlayGameScreen::PortauMatch);
            open.portau.send_replace(true);
        }
        LogEvent::WindowFocus { focused } => window_focus(app, state, *focused),
        LogEvent::DialogAnswered { accepted: true } => on_dialog_answer(app, state, at),
        LogEvent::DialogAnswered { accepted: false } => lock(screens).cycling.reject_answer(),
        LogEvent::SceneTornDown => {
            close_if(app, state, Kind::Riven, |s| s.cycling.scene_torn_down(at));
        }
        LogEvent::InventorySynced | LogEvent::InventoryCommitted => runtime::capture(app, state),
        LogEvent::DucatSale => ducat_sale(state),
        _ => {}
    }
}

fn close_if<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    kind: Kind,
    transition: impl FnOnce(&mut Screens) -> bool,
) {
    let closed = transition(&mut lock(&state.overlays.screens));
    if closed {
        hide(app, state, kind);
    }
}

fn riven_dialog<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, item_path: &str, at: f64) {
    let Some(item_type) = riven_item_type(item_path) else {
        return;
    };

    check_screen_script(app, state, OverlayGameScreen::RivenDialog);
    let shown = lock(&state.overlays.screens).riven_line(at);
    if let Some(generation) = shown {
        show_linked_riven(app, state, item_type, generation);
    }
}

fn relic_select<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, at: f64) {
    check_screen_script(app, state, OverlayGameScreen::RelicSelect);
    let opened = lock(&state.overlays.screens).relic_select_loaded(at);
    if let Some(generation) = opened {
        scan_recommendation(app, state, generation);
    }

    runtime::watch_relic_picker(state);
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

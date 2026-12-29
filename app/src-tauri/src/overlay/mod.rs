use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use tracing::{debug, info, warn};
use wf_core::{DucateringProgress, RewardScreen};

use crate::runtime::{self, AppEvent, emit};
use crate::settings::{OverlayPlacement, Settings};
use crate::state::{AppState, lock, read};

mod arbitration;
mod broken;
mod game_screen;
mod larvling;
mod log;
mod portau;
mod preview;
mod relic;
mod riven;
mod screens;
mod session;
mod state;
mod window;

pub use arbitration::{
    on_arbitration_run_recorded, on_arbitration_run_updated, show_arbitration_run,
};
use broken::BrokenScreens;
pub use game_screen::OverlayMonitor;
pub use log::on_log_event;
pub use portau::{advise_portau, on_portau, portau_trigger};
pub use preview::toggle_preview;
pub use riven::riven_item_type;
#[cfg(target_os = "linux")]
pub use session::adopt_xwayland;
#[cfg(target_os = "linux")]
pub use session::gdk_uses_x11;
use session::uses_windows;
pub use session::{OverlaySupport, probe};

use game_screen::{ScaledBounds, current_screen};
use screens::Screens;
pub use state::{
    NotificationTrigger, OverlayDisplay, OverlayState, PortauMatchView, PortauTrigger,
    RecommendationTrigger, RewardTrigger, RivenTrigger,
};
use window::{open, park, place, retire, reveal, window_bounds};

pub const KINDS: [Kind; 9] = [
    Kind::RelicReward,
    Kind::RelicRecommendation,
    Kind::Riven,
    Kind::RivenOfferedRoll,
    Kind::Ducatering,
    Kind::Notification,
    Kind::ArbitrationLive,
    Kind::Portau,
    Kind::LarvlingWeapon,
];

const NOTIFICATION_LIFETIME: Duration = Duration::from_millis(6500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "OverlayKind")
)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    RelicReward,
    RelicRecommendation,
    Riven,
    RivenOfferedRoll,
    Ducatering,
    Notification,
    ArbitrationLive,
    Portau,
    LarvlingWeapon,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::RelicReward => "overlay-relic",
            Self::RelicRecommendation => "overlay-recommend",
            Self::Riven => "overlay-riven",
            Self::RivenOfferedRoll => "overlay-riven-offered",
            Self::Ducatering => "overlay-ducatering",
            Self::Notification => "overlay-notify",
            Self::ArbitrationLive => "overlay-arbitration",
            Self::Portau => "overlay-portau",
            Self::LarvlingWeapon => "overlay-larvling",
        }
    }

    const fn permanent(self) -> bool {
        matches!(self, Self::Notification)
    }

    pub(super) const fn tested_with(self) -> Self {
        match self {
            Self::RivenOfferedRoll => Self::Riven,
            kind => kind,
        }
    }

    pub(super) const fn route(self) -> &'static str {
        match self {
            Self::RelicReward => "index.html#/overlay/relic",
            Self::RelicRecommendation => "index.html#/overlay/recommend",
            Self::Riven => "index.html#/overlay/riven",
            Self::RivenOfferedRoll => "index.html#/overlay/riven-offered",
            Self::Ducatering => "index.html#/overlay/ducatering",
            Self::Notification => "index.html#/overlay/notify",
            Self::ArbitrationLive => "index.html#/overlay/arbitration",
            Self::Portau => "index.html#/overlay/portau",
            Self::LarvlingWeapon => "index.html#/overlay/larvling",
        }
    }

    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::RelicReward => "Merframe relic rewards",
            Self::RelicRecommendation => "Merframe relic recommendation",
            Self::Riven => "Merframe riven",
            Self::RivenOfferedRoll => "Merframe offered riven roll",
            Self::Ducatering => "Merframe Ducatering",
            Self::Notification => "Merframe notification",
            Self::ArbitrationLive => "Merframe arbitration",
            Self::Portau => "Merframe Portau",
            Self::LarvlingWeapon => "Merframe Kuva Larvling",
        }
    }
}

pub fn enabled(settings: &Settings, kind: Kind) -> bool {
    settings.overlays.overlays_enabled
        && match kind {
            Kind::RelicReward => settings.overlays.shown.overlay_relic_reward,
            Kind::RelicRecommendation => settings.overlays.shown.overlay_relic_recommendation,
            Kind::Riven => settings.overlays.shown.overlay_riven,
            Kind::RivenOfferedRoll => {
                settings.overlays.shown.overlay_riven && settings.overlays.riven.overlay_riven_split
            }
            Kind::Ducatering => settings.overlays.ducatering.overlay_ducatering,
            Kind::Notification => settings.toasts.toasts_in_game,
            Kind::ArbitrationLive => settings.overlays.arbitration.overlay_arbitration,
            Kind::Portau => settings.overlays.portau.overlay_portau,
            Kind::LarvlingWeapon => settings.overlays.larvling.overlay_larvling,
        }
}

fn due(state: &AppState, settings: &Settings, slots: &OverlayState, kind: Kind) -> bool {
    enabled(settings, kind)
        && slots.shows(
            state,
            settings.overlays.overlay_only_while_game_active,
            kind,
        )
}

fn window_shows(only_while_game_active: bool, focused: Option<bool>, due: bool) -> bool {
    due && !(only_while_game_active && focused == Some(false))
}

fn windowed(state: &AppState, settings: &Settings) -> bool {
    uses_windows(
        settings.overlays.overlay_mode,
        &read(&state.status).overlay_support,
    )
}

fn placement_of(settings: &Settings, kind: Kind) -> OverlayPlacement {
    let placements = &settings.overlays.placements;
    match kind {
        Kind::RelicReward => placements.overlay_relic_reward_placement,
        Kind::RelicRecommendation => placements.overlay_relic_recommendation_placement,
        Kind::Riven if settings.overlays.riven.overlay_riven_split => OverlayPlacement::TopLeft,
        Kind::Riven => placements.overlay_riven_placement,
        Kind::RivenOfferedRoll => OverlayPlacement::TopRight,
        Kind::Ducatering => settings.overlays.ducatering.overlay_ducatering_placement,
        Kind::Notification => settings.toasts.toasts_in_game_position.into(),
        Kind::ArbitrationLive => settings.overlays.arbitration.overlay_arbitration_placement,
        Kind::Portau => settings.overlays.portau.overlay_portau_placement,
        Kind::LarvlingWeapon => settings.overlays.larvling.overlay_larvling_placement,
    }
}

#[derive(Default)]
pub struct Overlays {
    state: Mutex<OverlayState>,
    screens: Mutex<Screens>,
    broken_screens: Mutex<BrokenScreens>,
    notification_id: AtomicU64,
    notification_queue: Mutex<VecDeque<NotificationTrigger>>,
    windows: Mutex<HashMap<&'static str, WindowLife>>,
    placed_screen: Mutex<Option<ScaledBounds>>,
}

const IDLE_LIFETIME: Duration = Duration::from_secs(300);

struct WindowLife {
    requested: Instant,
    ready: bool,
    idle_since: Option<Instant>,
}

impl Overlays {
    pub fn snapshot(&self) -> OverlayState {
        lock(&self.state).clone()
    }
}

pub(crate) fn game_closed<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    let overlays = &state.overlays;
    lock(&overlays.screens).game_closed();
    lock(&overlays.broken_screens).close_all();

    let preview = lock(&overlays.state).preview;
    for kind in [
        Kind::RelicReward,
        Kind::RelicRecommendation,
        Kind::Riven,
        Kind::LarvlingWeapon,
    ] {
        if preview != Some(kind) {
            hide(app, state, kind);
        }
    }
}

pub fn on_relic_rewards<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    relic: Option<String>,
    screen: &RewardScreen,
) {
    if !lock(&state.overlays.screens).reward_shows() {
        return;
    }

    show_rewards(app, state, relic, screen.clone());
}

fn show_rewards<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    relic: Option<String>,
    mut screen: RewardScreen,
) {
    if !read(&state.settings).overlays.overlay_account_balance {
        screen.account = None;
    }

    let trigger = RewardTrigger { relic, screen };
    show(app, state, Kind::RelicReward, |slots| {
        slots.reward = Some(trigger);
    });
}

fn lua_read<T>(state: &AppState, screen: &wf_scan::GameScreen<T>) -> Option<T> {
    let game = match runtime::attached_game(state) {
        Ok(game) => game,
        Err(_) if read(&state.status).pid.is_none() => {
            debug!("Screen not read, the game is not running");
            return None;
        }
        Err(error) => {
            warn!(?error, "Screen not read from game memory");
            return None;
        }
    };

    game.reader.read(screen)
}

pub fn notify<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, title: String, body: String) {
    if !enabled(&read(&state.settings), Kind::Notification) {
        return;
    }
    let id = state
        .overlays
        .notification_id
        .fetch_add(1, Ordering::Relaxed)
        + 1;
    let idle = {
        let mut queue = lock(&state.overlays.notification_queue);
        queue.push_back(NotificationTrigger { id, title, body });
        queue.len() == 1
    };
    if idle {
        tauri::async_runtime::spawn(show_queued_notifications(app.clone(), Arc::clone(state)));
    }
}

async fn show_queued_notifications<R: Runtime>(app: AppHandle<R>, state: Arc<AppState>) {
    loop {
        let next = lock(&state.overlays.notification_queue).front().cloned();
        show(&app, &state, Kind::Notification, |slots| {
            slots.notification = next;
        });
        tokio::time::sleep(NOTIFICATION_LIFETIME).await;
        let mut queue = lock(&state.overlays.notification_queue);
        queue.pop_front();
        if queue.is_empty() {
            hide(&app, &state, Kind::Notification);
            break;
        }
    }
}

pub fn on_ducatering<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    progress: Option<DucateringProgress>,
) {
    match progress {
        Some(progress) => show(app, state, Kind::Ducatering, |slots| {
            slots.ducatering = Some(progress);
        }),
        None => hide(app, state, Kind::Ducatering),
    }
}

pub fn on_inventory_updated<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    update_slots(app, state, |slots| {
        slots
            .riven
            .as_ref()
            .is_some_and(|trigger| trigger.before.is_some())
    });
}

pub fn apply_from<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    place_overlays(app, state, current_screen(app, state));
}

fn place_overlays<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, screen: ScaledBounds) {
    if lock(&state.overlays.placed_screen).replace(screen) != Some(screen) {
        info!(?screen, "Overlay screen changed");
    }

    let (display, wanted, windowed, only_while_game_active) = {
        let settings = read(&state.settings);
        (
            OverlayDisplay::from(&*settings),
            KINDS.map(|kind| {
                (
                    enabled(&settings, kind),
                    window_bounds(screen, kind, &settings),
                )
            }),
            windowed(state, &settings),
            settings.overlays.overlay_only_while_game_active,
        )
    };

    update_slots(app, state, |slots| {
        let changed = slots.display != display;
        slots.display = display;
        changed
    });

    for (kind, (on, target)) in KINDS.into_iter().zip(wanted) {
        let keep = windowed && on;
        match (app.get_webview_window(kind.label()), keep) {
            (Some(_), false) => {
                lock(&state.overlays.windows).remove(kind.label());
                retire(app, kind);
            }
            (Some(window), true) => place(&window, target),
            (None, true) if kind.permanent() => open_tracked(app, state, kind, target),
            (None, _) => {}
        }

        if !on {
            hide(app, state, kind);
        } else if keep {
            let shows = lock(&state.overlays.state).shows(state, only_while_game_active, kind);
            settle(app, state, kind, shows);
        }
    }
}

fn update_slots<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    change: impl FnOnce(&mut OverlayState) -> bool,
) -> bool {
    let mut slots = lock(&state.overlays.state);
    let changed = change(&mut slots);
    if changed {
        slots.seq += 1;
    }
    drop(slots);

    if changed {
        broadcast(app, state);
    }

    changed
}

fn show<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    kind: Kind,
    fill: impl FnOnce(&mut OverlayState),
) {
    let (windowed, only_while_game_active) = {
        let settings = read(&state.settings);
        if !enabled(&settings, kind) {
            return;
        }

        (
            windowed(state, &settings),
            settings.overlays.overlay_only_while_game_active,
        )
    };

    update_slots(app, state, |slots| {
        fill(slots);
        true
    });
    if windowed && lock(&state.overlays.state).shows(state, only_while_game_active, kind) {
        surface(app, state, kind);
    }

    if kind == Kind::Riven {
        settle_offered_roll(app, state);
    }
}

fn settle_offered_roll<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    let kind = Kind::RivenOfferedRoll;

    let shows = {
        let settings = read(&state.settings);
        windowed(state, &settings) && due(state, &settings, &lock(&state.overlays.state), kind)
    };
    settle(app, state, kind, shows);
}

fn load<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, kind: Kind) {
    if app.get_webview_window(kind.label()).is_some() {
        return;
    }

    let screen = current_screen(app, state);
    let target = window_bounds(screen, kind, &read(&state.settings));
    open_tracked(app, state, kind, target);
}

fn open_tracked<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    kind: Kind,
    target: ScaledBounds,
) {
    lock(&state.overlays.windows).insert(
        kind.label(),
        WindowLife {
            requested: Instant::now(),
            ready: false,
            idle_since: None,
        },
    );
    open(app, kind, target);
}

fn surface<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, kind: Kind) {
    load(app, state, kind);
    let ready = lock(&state.overlays.windows)
        .get_mut(kind.label())
        .is_some_and(|life| {
            life.idle_since = None;
            life.ready
        });
    if ready {
        reveal(app, kind);
    }
}

fn settle<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, kind: Kind, shows: bool) {
    if shows {
        surface(app, state, kind);
    } else {
        rest(app, state, kind);
    }
}

fn rest<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, kind: Kind) {
    park(app, kind);
    if kind.permanent() {
        return;
    }
    let idle_since = Instant::now();
    match lock(&state.overlays.windows).get_mut(kind.label()) {
        Some(life) if life.idle_since.is_none() => life.idle_since = Some(idle_since),
        _ => return,
    }

    let app = app.clone();
    let owned = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(IDLE_LIFETIME).await;
        let expired = {
            let mut windows = lock(&owned.overlays.windows);
            let expired = windows
                .get(kind.label())
                .is_some_and(|life| life.idle_since == Some(idle_since));
            if expired {
                windows.remove(kind.label());
            }
            expired
        };
        if expired {
            debug!(label = kind.label(), "Idle overlay window closed");
            retire(&app, kind);
        }
    });
}

fn preload<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, kind: Kind) {
    let windowed = {
        let settings = read(&state.settings);
        enabled(&settings, kind) && windowed(state, &settings)
    };
    if !windowed || app.get_webview_window(kind.label()).is_some() {
        return;
    }
    load(app, state, kind);
    rest(app, state, kind);
}

pub fn on_page_ready<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, label: &str) {
    let Some(kind) = KINDS.into_iter().find(|kind| kind.label() == label) else {
        return;
    };
    let waited = {
        let mut windows = lock(&state.overlays.windows);
        let Some(life) = windows.get_mut(label) else {
            return;
        };
        life.ready = true;
        life.requested.elapsed()
    };
    info!(label, millis = waited.as_millis(), "Overlay page ready");
    let settings = read(&state.settings);
    if due(state, &settings, &lock(&state.overlays.state), kind) {
        reveal(app, kind);
    }
}

pub fn on_content_shrank<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    // NVIDIA keeps stale pixels in the vacated area until the window is resized.
    if !session::is_nvidia_driver_loaded() {
        return;
    }
    let label = window.label();
    let nudged = window.outer_size().and_then(|size| {
        let height = if size.height % 2 == 0 {
            size.height + 1
        } else {
            size.height - 1
        };
        window.set_size(tauri::PhysicalSize::new(size.width, height))
    });
    match nudged {
        Ok(()) => debug!(label, "Overlay window resized after its content shrank"),
        Err(error) => warn!(label, %error, "Overlay window resize failed"),
    }
}

fn hide<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>, kind: Kind) {
    let cleared = update_slots(app, state, |slots| {
        let occupied = slots.occupied(kind);
        slots.clear(kind);
        occupied
    });
    if cleared {
        rest(app, state, kind);
    }

    if kind == Kind::Riven {
        rest(app, state, Kind::RivenOfferedRoll);
    }
}

fn follow_game_window<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    let shown = {
        let settings = read(&state.settings);
        if !windowed(state, &settings) {
            return;
        }

        let slots = lock(&state.overlays.state);
        KINDS.map(|kind| due(state, &settings, &slots, kind))
    };

    for (kind, shows) in KINDS.into_iter().zip(shown) {
        settle(app, state, kind, shows);
    }
}

fn follow_game_screen<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    let screen = current_screen(app, state);
    if *lock(&state.overlays.placed_screen) == Some(screen) {
        follow_game_window(app, state);
    } else {
        place_overlays(app, state, screen);
    }
}

fn broadcast<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    emit(
        app,
        AppEvent::OverlayState(Box::new(state.overlays.snapshot())),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn enabled_needs_both_switches() {
        let settings = Settings::default();
        assert!(enabled(&settings, Kind::RelicReward));
        assert!(enabled(&settings, Kind::RelicRecommendation));
        assert!(enabled(&settings, Kind::Riven));
        assert!(enabled(&settings, Kind::Ducatering));
        assert!(!enabled(&settings, Kind::Notification));

        let notification_on: Settings = serde_json::from_str(r#"{"toasts_in_game":true}"#).unwrap();
        assert!(enabled(&notification_on, Kind::Notification));

        let master_off: Settings = serde_json::from_str(r#"{"overlays_enabled":false}"#).unwrap();
        assert!(!enabled(&master_off, Kind::RelicReward));
        assert!(!enabled(&master_off, Kind::RelicRecommendation));
        assert!(!enabled(&master_off, Kind::Riven));
        assert!(!enabled(&master_off, Kind::Ducatering));
        assert!(!enabled(&master_off, Kind::Notification));

        let one_toggle_off: Settings = serde_json::from_str(r#"{"overlay_riven":false}"#).unwrap();
        assert!(!enabled(&one_toggle_off, Kind::Riven));
        assert!(enabled(&one_toggle_off, Kind::RelicReward));
        assert!(enabled(&one_toggle_off, Kind::Ducatering));

        assert!(!enabled(&settings, Kind::RivenOfferedRoll));
        let split: Settings = serde_json::from_str(r#"{"overlay_riven_split":true}"#).unwrap();
        assert!(enabled(&split, Kind::RivenOfferedRoll));
    }

    #[test]
    fn background_hide_setting() {
        for due in [false, true] {
            assert_eq!(window_shows(true, None, due), due);
            assert_eq!(window_shows(true, Some(true), due), due);
            assert!(!window_shows(true, Some(false), due));

            assert_eq!(window_shows(false, None, due), due);
            assert_eq!(window_shows(false, Some(true), due), due);
            assert_eq!(window_shows(false, Some(false), due), due);
        }
    }

    #[test]
    fn clearing_a_slot_ends_its_preview() {
        let mut slots = OverlayState {
            preview: Some(Kind::Riven),
            ..OverlayState::default()
        };
        slots.clear(Kind::Ducatering);
        assert_eq!(slots.preview, Some(Kind::Riven));

        slots.clear(Kind::Riven);
        assert_eq!(slots.preview, None);
    }

    #[test]
    fn kind_label_and_route() {
        let labels: Vec<&str> = super::KINDS.iter().map(|kind| kind.label()).collect();
        assert_eq!(
            labels,
            vec![
                "overlay-relic",
                "overlay-recommend",
                "overlay-riven",
                "overlay-riven-offered",
                "overlay-ducatering",
                "overlay-notify",
                "overlay-arbitration",
                "overlay-portau",
                "overlay-larvling"
            ]
        );
        assert!(Kind::Notification.permanent());
        assert!(!Kind::Riven.permanent());
        for kind in super::KINDS {
            assert!(kind.route().starts_with("index.html#/overlay/"));
        }
    }
}

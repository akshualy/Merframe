use std::mem::DropGuard;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use chrono::Utc;
use tauri::{AppHandle, Runtime};
use tracing::{debug, warn};
use wf_core::{ScannedRelicReward, ScannedRewards};
use wf_scan::GameScreen;

use super::{core_events, settled};
use crate::runtime::{AttachedGame, attach_or_warn, blocking};
use crate::state::{AppState, lock};

const SCREEN_TICK: Duration = Duration::from_millis(100);
const REWARD_TICKS: usize = 50;
const REWARD_PICK_LIFETIME: Duration = Duration::from_secs(60);
const REWARD_PICK_GRACE: Duration = Duration::from_secs(1);
const PICKER_LIFETIME: Duration = Duration::from_secs(600);
const PICKER_GRACE: Duration = Duration::from_secs(2);

pub(crate) fn scan_rewards<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    if !lock(&state.core).start_reward_scan() {
        return;
    }

    let app = app.clone();
    let state = Arc::clone(state);
    tauri::async_runtime::spawn(async move { handle_reward_screen(&app, &state).await });
}

async fn handle_reward_screen<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    let generation = lock(&state.core).reward_screen_generation();
    let Some(game) = attach_or_warn(state, "Reward screen read from game memory failed").await
    else {
        return;
    };

    let Some(screen) = scan_reward_screen(app, state, &game).await else {
        return;
    };

    let handled = core_events(app, state, "scanned rewards", move |core| {
        core.handle_reward_screen(Utc::now(), generation, screen)
    })
    .await;
    if let Err(error) = handled {
        warn!(%error, generation, "Core rejected the scanned rewards");
        return;
    }

    let mut last = None;
    watch_screen(
        app,
        state,
        &game,
        &wf_scan::REWARD_PICK,
        REWARD_PICK_LIFETIME,
        REWARD_PICK_GRACE,
        |pick| {
            if last.as_ref() != Some(&pick) {
                debug!(
                    item_type = pick.item_type,
                    count = pick.count,
                    "Relic reward picked"
                );
                lock(&state.core).keep_relic_reward_pick(&pick.item_type, pick.count);
                last = Some(pick);
            }
        },
    )
    .await;
}

async fn watch_screen<R: Runtime, T: Send + 'static>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    game: &Arc<AttachedGame>,
    screen: &'static GameScreen<T>,
    lifetime: Duration,
    grace: Duration,
    mut seen: impl FnMut(T),
) {
    let started = Instant::now();
    let mut gone_since = None;

    while game.current(state) && started.elapsed() < lifetime {
        if let Some(value) = game.read_screen(app, state, screen).await {
            gone_since = None;
            seen(value);
        } else {
            let since = *gone_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= grace {
                break;
            }
        }

        tokio::time::sleep(SCREEN_TICK).await;
    }
}

pub(crate) fn watch_relic_picker<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    let app = app.clone();
    let state = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        let Some(game) = attach_or_warn(
            &state,
            "Relic pick not recorded since the picker was not found in memory",
        )
        .await
        else {
            return;
        };

        if game.watching_picker.swap(true, Ordering::SeqCst) {
            return;
        }

        let game = DropGuard::new(game, |game| {
            game.watching_picker.store(false, Ordering::SeqCst);
        });
        watch_screen(
            &app,
            &state,
            &game,
            &wf_scan::RELIC_PICKER,
            PICKER_LIFETIME,
            PICKER_GRACE,
            |picker| {
                if let Some(pick) = picker.selected
                    && lock(&game.relic_picks)
                        .insert(pick.handle, pick.relic_type.clone())
                        .is_none()
                {
                    debug!(relic_type = pick.relic_type, "Relic selected in the picker");
                }
            },
        )
        .await;
    });
}

fn reward_screen(game: &AttachedGame, tiles: Vec<wf_scan::RewardTile>) -> ScannedRewards {
    let own_relic_type = game
        .reader
        .confirmed_relic()
        .and_then(|handle| lock(&game.relic_picks).get(&handle).cloned());
    ScannedRewards {
        own_relic_type,
        rewards: tiles
            .into_iter()
            .map(|tile| ScannedRelicReward {
                store_item: tile.store_item,
                count: tile.count,
            })
            .collect(),
    }
}

async fn scan_reward_screen<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    game: &Arc<AttachedGame>,
) -> Option<ScannedRewards> {
    let mut seen = None;
    for _ in 0..REWARD_TICKS {
        let visible = match game.read_screen(app, state, &wf_scan::RELIC_REWARDS).await {
            Some(tiles) => {
                let reading = Arc::clone(game);
                blocking("read own relic", move || reward_screen(&reading, tiles)).await
            }
            None => None,
        };
        if !game.current(state) {
            return None;
        }

        if let Some(screen) = settled(&mut seen, visible) {
            if screen.own_relic_type.is_none() {
                debug!("Reward screen settled without a known relic for the local player");
            }

            return seen;
        }

        tokio::time::sleep(SCREEN_TICK).await;
    }

    debug!("Reward screen held no settled tiles");
    None
}

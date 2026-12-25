use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Runtime};
use tokio::sync::watch;
use tokio::time::Interval;
use wf_core::{Core, CoreEvent};
use wf_scan::GameScreen;

use super::{AttachedGame, attach_or_warn, blocking, dispatch};
use crate::state::{AppState, lock};

mod inventory;
mod kiosk;
mod log;
mod portau;
mod process;
mod rewards;
mod trade;
mod vendor_shop;

pub use inventory::acquire;
pub(crate) use inventory::capture;
pub(super) use inventory::inventory_task;
pub(super) use kiosk::{ducatering_task, kiosk_task};
pub(super) use log::log_task;
pub(super) use portau::portau_task;
pub(super) use process::process_task;
pub(crate) use rewards::{scan_rewards, watch_relic_picker};
pub(super) use trade::trade_task;
pub(super) use vendor_shop::vendor_shop_task;

async fn core_events<R, F>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    input: &'static str,
    call: F,
) -> wf_core::Result<()>
where
    R: Runtime,
    F: FnOnce(&mut Core) -> wf_core::Result<Vec<CoreEvent>> + Send + 'static,
{
    let owned = Arc::clone(state);
    if let Some(events) = blocking(input, move || call(&mut lock(&owned.core))).await {
        dispatch(app, state, events?).await;
    }

    Ok(())
}

pub(crate) fn ticks(period: Duration) -> Interval {
    let mut tick = tokio::time::interval(period);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    tick
}

struct ScreenWatch<'a, R: Runtime, T: 'static> {
    app: &'a AppHandle<R>,
    state: &'a Arc<AppState>,
    open: &'a mut watch::Receiver<Option<Instant>>,
    since: Instant,
    game: Arc<AttachedGame>,
    screen: &'static GameScreen<T>,
}

impl<'a, R: Runtime, T: Send + 'static> ScreenWatch<'a, R, T> {
    async fn opened(
        open: &'a mut watch::Receiver<Option<Instant>>,
        app: &'a AppHandle<R>,
        state: &'a Arc<AppState>,
        consequence: &'static str,
        screen: &'static GameScreen<T>,
    ) -> Option<Self> {
        while open.changed().await.is_ok() {
            let Some(since) = *open.borrow_and_update() else {
                continue;
            };

            if let Some(game) = attach_or_warn(state, consequence).await
                && *open.borrow() == Some(since)
            {
                return Some(Self {
                    app,
                    state,
                    open,
                    since,
                    game,
                    screen,
                });
            }
        }

        None
    }

    async fn next_tick(&mut self, tick: &mut Interval) -> bool {
        await_tick(self.open, self.since, tick).await
    }

    async fn read(&self) -> Option<T> {
        self.game
            .read_screen(self.app, self.state, self.screen)
            .await
    }

    fn current(&self) -> bool {
        *self.open.borrow() == Some(self.since)
    }
}

async fn watch_openings<R: Runtime, T: Send + 'static>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    screen_open: &watch::Sender<Option<Instant>>,
    consequence: &'static str,
    screen: &'static GameScreen<T>,
    watch: impl AsyncFn(ScreenWatch<'_, R, T>),
) {
    let mut open = screen_open.subscribe();
    while let Some(opened) = ScreenWatch::opened(&mut open, app, state, consequence, screen).await {
        watch(opened).await;
    }
}

fn settled<T: PartialEq>(last: &mut Option<T>, next: Option<T>) -> Option<&T> {
    let repeated = *last == next;
    *last = next;
    last.as_ref().filter(|_| repeated)
}

async fn await_tick(
    open: &mut watch::Receiver<Option<Instant>>,
    since: Instant,
    tick: &mut Interval,
) -> bool {
    tokio::select! {
        biased;
        _ = open.wait_for(|current| *current != Some(since)) => {}
        _ = tick.tick() => return true,
    }

    open.mark_changed();
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn reopened_before_next_tick() {
        let since = Instant::now();
        let (opened, mut watch) = watch::channel(Some(since));
        let mut tick = ticks(Duration::from_secs(1));

        opened.send_replace(None);
        opened.send_replace(Some(since + Duration::from_millis(10)));
        assert!(!await_tick(&mut watch, since, &mut tick).await);
        assert!(watch.has_changed().unwrap());
    }
}

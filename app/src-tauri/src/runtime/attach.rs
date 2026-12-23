use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use tauri::{AppHandle, Runtime};
use tracing::warn;
use wf_mem::{MemoryReader, open_pid};
use wf_scan::{GameScreen, ScreenReader};

use super::blocking;
use crate::state::{AppState, lock, read};

pub(crate) fn open_game(state: &AppState) -> anyhow::Result<(u32, Box<dyn MemoryReader>)> {
    let pid = read(&state.status).pid.context("The game is not running")?;
    let reader = open_pid(pid).context("Attaching to the game process")?;
    Ok((pid, reader))
}

pub(crate) struct AttachedGame {
    pid: u32,
    pub(crate) reader: ScreenReader,
    pub(super) relic_picks: Mutex<HashMap<u64, String>>,
    pub(super) watching_picker: AtomicBool,
}

impl AttachedGame {
    pub(super) fn current(&self, state: &AppState) -> bool {
        read(&state.status).pid == Some(self.pid)
    }

    pub(crate) async fn read_screen<R: Runtime, T: Send + 'static>(
        self: &Arc<Self>,
        app: &AppHandle<R>,
        state: &Arc<AppState>,
        screen: &'static GameScreen<T>,
    ) -> Option<T> {
        let check = state.overlays.screen_check(screen.id);
        let game = Arc::clone(self);
        let (value, shape) =
            blocking("read game screen", move || game.reader.sample(screen)).await?;
        if !self.current(state) {
            return None;
        }

        check.observe(app, state, shape);
        value
    }
}

pub(crate) fn attached_game(state: &AppState) -> anyhow::Result<Arc<AttachedGame>> {
    let mut cached = lock(&state.game);
    cached.take_if(|game| !game.current(state) || !game.reader.holds());
    if let Some(game) = &*cached {
        return Ok(Arc::clone(game));
    }

    let (pid, reader) = open_game(state)?;
    let game = Arc::new(AttachedGame {
        pid,
        reader: ScreenReader::attach(reader)?,
        relic_picks: Mutex::default(),
        watching_picker: AtomicBool::new(false),
    });
    *cached = Some(Arc::clone(&game));
    Ok(game)
}

pub(crate) async fn attach_or_warn(
    state: &Arc<AppState>,
    consequence: &'static str,
) -> Option<Arc<AttachedGame>> {
    let owned = Arc::clone(state);
    match blocking("attach to the game", move || attached_game(&owned)).await? {
        Ok(game) => Some(game),
        Err(error) => {
            warn!(?error, "{consequence}");
            None
        }
    }
}

use std::sync::Arc;

use anyhow::Context;
use tracing::warn;
use wf_mem::{MemoryReader, open_pid};
use wf_scan::LuaState;

use super::blocking;
use crate::state::{AppState, lock, read};

#[derive(Clone)]
pub(crate) struct Attached {
    pub(crate) reader: Arc<dyn MemoryReader>,
    pub(crate) lua: Arc<LuaState>,
}

impl Attached {
    fn holds(&self) -> bool {
        self.lua.holds(self.reader.as_ref())
    }
}

pub(crate) fn open_game(state: &AppState) -> anyhow::Result<(u32, Box<dyn MemoryReader>)> {
    let pid = read(&state.status).pid.context("The game is not running")?;
    let reader = open_pid(pid).context("Attaching to the game process")?;
    Ok((pid, reader))
}

fn attach(state: &AppState) -> anyhow::Result<Attached> {
    let (_, reader) = open_game(state)?;
    let reader: Arc<dyn MemoryReader> = Arc::from(reader);
    let lua = Arc::new(LuaState::locate(reader.as_ref())?);
    Ok(Attached { reader, lua })
}

pub(crate) fn attached_game(state: &AppState) -> anyhow::Result<Attached> {
    let mut cached = lock(&state.game);
    cached.take_if(|game| !game.holds());
    if let Some(game) = &*cached {
        return Ok(game.clone());
    }

    Ok(cached.insert(attach(state)?).clone())
}

pub(crate) async fn attach_or_warn(
    state: &Arc<AppState>,
    consequence: &'static str,
) -> Option<Attached> {
    let owned = Arc::clone(state);
    match blocking("attach to the game", move || attached_game(&owned)).await? {
        Ok(attached) => Some(attached),
        Err(error) => {
            warn!(?error, "{consequence}");
            None
        }
    }
}

pub(crate) async fn read_screen<T, F>(task: &'static str, game: &Attached, read: F) -> Option<T>
where
    T: Send + 'static,
    F: FnOnce(&dyn MemoryReader, &LuaState) -> T + Send + 'static,
{
    let game = game.clone();
    blocking(task, move || read(game.reader.as_ref(), &game.lua)).await
}

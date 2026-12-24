use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Runtime};
use tracing::{debug, warn};
use wf_core::PortauSession;
use wf_mem::{GAME_PROCESS, MemError};

use crate::overlay;
use crate::runtime::{blocking, emit_status};
use crate::state::{AppState, lock, write};

const PROCESS_POLL: Duration = Duration::from_secs(5);

pub(crate) async fn process_task<R: Runtime>(app: AppHandle<R>, state: Arc<AppState>) -> ! {
    loop {
        let found = match blocking("find game process", || wf_mem::find_process(GAME_PROCESS)).await
        {
            Some(Ok(pid)) => Some(pid),
            Some(Err(MemError::ProcessNotFound(_))) | None => None,
            Some(Err(error)) => {
                warn!(
                    %error,
                    "Process list was unreadable, treating the game as not running",
                );
                None
            }
        };
        let previous = {
            let mut status = write(&state.status);
            let previous = status.pid;
            status.game_detected = found.is_some();
            status.pid = found;
            previous
        };
        if previous != found {
            debug!(
                pid = found,
                detected = found.is_some(),
                "Game process changed"
            );
            emit_status(&app, &state);
            *lock(&state.portau_session) = PortauSession::default();
            if previous.is_some() {
                state.focus.forget();
                state.open_screens.close_all();
                overlay::game_closed(&app, &state);
                *lock(&state.game) = None;
            }

            if found.is_some() {
                state.open_screens.resume();
                state.rescan.notify_one();
            }
        }

        tokio::time::sleep(PROCESS_POLL).await;
    }
}

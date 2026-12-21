use std::sync::Arc;

use tauri::{AppHandle, Runtime};
use wf_portau::{
    PORTAU_SLOTS, PortauAdvice, PortauCard, PortauPosition, PortauRank, PortauSuit, portau_advice,
};

use super::{Kind, PortauMatchView, PortauTrigger, hide, show};
use crate::runtime::blocking;
use crate::state::{AppState, lock};

pub fn on_portau<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    trigger: Option<PortauTrigger>,
) {
    match trigger {
        Some(trigger) => show(app, state, Kind::Portau, |slots| {
            slots.portau = Some(trigger);
        }),
        None => hide(app, state, Kind::Portau),
    }
}

pub async fn advise_portau(position: PortauPosition) -> Option<PortauAdvice> {
    blocking("advise a Portau move", move || portau_advice(&position))
        .await
        .flatten()
}

pub fn portau_trigger(state: &AppState, view: PortauMatchView) -> PortauTrigger {
    let synced = lock(&state.core).synced_chips();
    let session = lock(&state.portau_session);
    PortauTrigger {
        balance: synced.map(|synced| session.balance(synced)),
        earned: session.earned(),
        view,
    }
}

pub(super) fn show_sample_portau<R: Runtime>(app: &AppHandle<R>, state: &Arc<AppState>) {
    let app = app.clone();
    let state = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        let Some(advice) = advise_portau(sample_position()).await else {
            return;
        };

        let previewed = lock(&state.overlays.state).preview == Some(Kind::Portau);
        if previewed {
            let view = PortauMatchView::Advised {
                suit: Some(PortauSuit::Suns),
                advice,
            };
            on_portau(&app, &state, Some(portau_trigger(&state, view)));
        }
    });
}

fn sample_position() -> PortauPosition {
    use PortauCard::{Joker, Rank};
    use PortauRank::{Ace, Eight, Five, King, Nine, Queen, Seven, Three, Two};

    let mut board = [None; PORTAU_SLOTS];
    board[Five.slot()] = Some(Rank(Five));
    board[Queen.slot()] = Some(Rank(Queen));
    PortauPosition {
        board,
        hand: vec![Rank(Ace), Rank(Seven), Joker, Rank(King)],
        opponent_hand: vec![Rank(Two), Rank(Three), Rank(Nine), Joker],
        score: 6,
        opponent_score: 4,
        discard_pile: vec![Rank(Eight)],
        trades_this_turn: 0,
    }
}

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Runtime};
use tokio::sync::watch;
use wf_core::PortauResult;
use wf_portau::{PortauCard, PortauPosition, PortauSuit};
use wf_scan::{PortauMatch, PortauMatchLookups, PortauOutcome};

use super::{opened, still_open, ticks};
use crate::overlay::{self, PortauMatchView};
use crate::runtime::attach::{Attached, attach_or_warn, read_screen};
use crate::state::{AppState, lock, read};

const PORTAU_TICK: Duration = Duration::from_millis(250);

enum PortauTurn {
    Theirs,
    Yours(PortauPosition),
    Over(PortauOutcome),
}

fn portau_turn(game: &PortauMatch) -> Option<PortauTurn> {
    game.opponent_hand.as_ref()?;

    if !game.playing {
        return game.outcome.map(PortauTurn::Over);
    }

    if !game.your_turn {
        return Some(PortauTurn::Theirs);
    }

    position(game).map(PortauTurn::Yours)
}

fn cards(ids: &[u8]) -> Option<Vec<PortauCard>> {
    ids.iter().map(|id| PortauCard::from_game_id(*id)).collect()
}

fn position(game: &PortauMatch) -> Option<PortauPosition> {
    Some(PortauPosition {
        board: game
            .board
            .map(|slot| slot.and_then(PortauCard::from_game_id)),
        hand: cards(&game.hand)?,
        opponent_hand: cards(game.opponent_hand.as_deref()?)?,
        score: game.score,
        opponent_score: game.opponent_score,
        discard_pile: cards(&game.discard_pile)?,
        trades_this_turn: game.trades_this_turn,
    })
}

#[derive(Default)]
struct SettledPortauMatch {
    last: Option<PortauMatch>,
    shown: Option<PortauMatch>,
}

impl SettledPortauMatch {
    fn next(&mut self, game: Option<PortauMatch>) -> Option<PortauMatch> {
        let settled = game
            .clone()
            .filter(|_| game == self.last && game != self.shown);
        self.last = game;

        if settled.is_some() {
            self.shown.clone_from(&settled);
        }

        settled
    }
}

struct PortauMatchReader {
    attached: Attached,
    lookups: PortauMatchLookups,
}

impl PortauMatchReader {
    async fn read(&mut self) -> Option<PortauMatch> {
        read_screen(
            "read Portau match",
            &self.attached.reader,
            self.attached.lua,
            &mut self.lookups,
            PortauMatch::read,
        )
        .await
        .flatten()
    }
}

pub(crate) async fn portau_task<R: Runtime>(app: AppHandle<R>, state: Arc<AppState>) {
    let mut open = state.open_screens.portau.subscribe();
    while opened(&mut open).await {
        watch_portau(&app, &state, &mut open).await;
    }
}

async fn watch_portau<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    open: &mut watch::Receiver<bool>,
) {
    let Some(attached) =
        attach_or_warn(state, "Portau match not watched, no move is advised").await
    else {
        return;
    };

    let mut reader = PortauMatchReader {
        attached,
        lookups: PortauMatchLookups::default(),
    };
    let mut matches = SettledPortauMatch::default();
    let mut tick = ticks(PORTAU_TICK);
    while still_open(open, &mut tick).await {
        let game = reader.read().await;
        if let Some(game) = &game {
            count_chips(state, game);
        }

        if !overlay::enabled(&read(&state.settings), overlay::Kind::Portau) {
            matches = SettledPortauMatch::default();
            continue;
        }

        let Some(game) = matches.next(game) else {
            continue;
        };

        let view = match portau_turn(&game) {
            Some(turn) => portau_view(state, &game, turn).await,
            None => None,
        };
        if reader.read().await.as_ref() == Some(&game) {
            let trigger = view.map(|view| overlay::portau_trigger(state, view));
            overlay::on_portau(app, state, trigger);
        } else {
            matches = SettledPortauMatch::default();
        }
    }

    lock(&state.portau_session).finish(PortauResult::Lost, Utc::now());
    overlay::on_portau(app, state, None);
}

fn count_chips(state: &AppState, game: &PortauMatch) {
    if game.opponent_hand.is_none() {
        return;
    }

    let mut session = lock(&state.portau_session);
    if game.playing {
        session.play(game.bet, Utc::now());
    } else if let Some(outcome) = game.outcome {
        session.finish(portau_result(outcome), Utc::now());
    }
}

fn portau_result(outcome: PortauOutcome) -> PortauResult {
    match outcome {
        PortauOutcome::Won => PortauResult::Won,
        PortauOutcome::Lost => PortauResult::Lost,
        PortauOutcome::Tied => PortauResult::Tied,
    }
}

async fn portau_view(
    state: &AppState,
    game: &PortauMatch,
    turn: PortauTurn,
) -> Option<PortauMatchView> {
    match turn {
        PortauTurn::Theirs => Some(PortauMatchView::HouseTurn),
        PortauTurn::Yours(position) => {
            let advice = overlay::advise_portau(position).await?;
            let card = advice.best.card();
            Some(PortauMatchView::Advised {
                suit: card.and_then(|card| suit_in_hand(&game.hand, card)),
                advice,
            })
        }
        PortauTurn::Over(outcome) => Some(PortauMatchView::Finished {
            result: portau_result(outcome),
            change: lock(&state.portau_session).last_change(),
        }),
    }
}

fn suit_in_hand(hand: &[u8], card: PortauCard) -> Option<PortauSuit> {
    let id = hand
        .iter()
        .find(|id| PortauCard::from_game_id(**id) == Some(card))?;
    PortauSuit::from_game_id(*id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running_match() -> PortauMatch {
        let mut board = [None; 13];
        board[4] = Some(5);
        PortauMatch {
            board,
            hand: vec![1, 53],
            opponent_hand: Some(vec![2, 54]),
            score: 2,
            opponent_score: 0,
            discard_pile: Vec::new(),
            deck_size: 49,
            your_turn: true,
            trades_this_turn: 0,
            playing: true,
            outcome: None,
            bet: Some(10_000),
        }
    }

    #[test]
    fn match_settles_once_two_reads_agree() {
        let first = running_match();
        let moved = PortauMatch {
            your_turn: false,
            ..running_match()
        };
        let mut matches = SettledPortauMatch::default();
        for (read, settled) in [
            (Some(&first), None),
            (Some(&first), Some(&first)),
            (Some(&first), None),
            (None, None),
            (None, None),
            (Some(&moved), None),
            (Some(&moved), Some(&moved)),
        ] {
            assert_eq!(matches.next(read.cloned()).as_ref(), settled);
        }
    }

    #[test]
    fn turn_needs_the_opponent_hand() {
        let game = running_match();
        assert!(matches!(portau_turn(&game), Some(PortauTurn::Yours(_))));

        let their_turn = PortauMatch {
            your_turn: false,
            ..running_match()
        };
        assert!(matches!(portau_turn(&their_turn), Some(PortauTurn::Theirs)));

        let over = PortauMatch {
            playing: false,
            outcome: Some(PortauOutcome::Won),
            ..running_match()
        };
        assert!(matches!(
            portau_turn(&over),
            Some(PortauTurn::Over(PortauOutcome::Won))
        ));

        for game in [game, over] {
            let hidden = PortauMatch {
                opponent_hand: None,
                ..game
            };
            assert!(portau_turn(&hidden).is_none());
        }
    }
}

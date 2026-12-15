use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Runtime};
use tracing::debug;
use wf_core::tier_name;
use wf_scan::{RelicScreen, RelicSelectScreen};
use wf_worldstate::RelicTier;

use super::screens::Game;
use super::{Kind, RecommendationTrigger, enabled, lua_read, show, update_slots};
use crate::runtime::{Attached, attach_or_warn, blocking, read_screen, ticks};
use crate::state::{AppState, lock, read};

const VOID_TRACES_TICK: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Recommendation {
    Hidden,
    AnyEra,
    Era(&'static str),
}

impl Recommendation {
    fn of(tier: Option<RelicTier>) -> Self {
        match tier {
            None | Some(RelicTier::Requiem) => Self::Hidden,
            Some(RelicTier::Omnia) => Self::AnyEra,
            Some(tier) => Self::Era(tier_name(tier)),
        }
    }
}

fn recommendation_for(game: &Game, screen: Option<RelicScreen>) -> Recommendation {
    match screen {
        Some(RelicScreen::Era(era)) => Recommendation::of(RelicTier::from_modifier(era)),
        Some(RelicScreen::AnyEra) => Recommendation::AnyEra,
        Some(RelicScreen::Orbiter) => Recommendation::Hidden,
        None => Recommendation::of(game.mission_tier),
    }
}

fn read_relic_screen(state: &Arc<AppState>) -> Option<RelicSelectScreen> {
    let screen = lua_read(state, |reader, lua| {
        RelicSelectScreen::read(reader, lua, &mut None)
    });
    debug!(?screen, "Relic screen read");
    screen
}

async fn follow_void_traces<R: Runtime>(app: AppHandle<R>, state: Arc<AppState>, generation: u64) {
    let consequence = "Relic screen not watched, void traces do not update";
    let Some(Attached { reader, lua }) = attach_or_warn(&state, consequence).await else {
        return;
    };

    let mut tick = ticks(VOID_TRACES_TICK);
    let mut script = None;
    loop {
        tick.tick().await;
        let screen = read_screen(
            "read void traces",
            &reader,
            lua,
            &mut script,
            RelicSelectScreen::read,
        )
        .await
        .flatten();
        let open = lock(&state.overlays.screens).recommendation_pending(generation);
        if !open || read(&state.status).pid.is_none() {
            return;
        }

        if let Some(void_traces) = screen.and_then(|screen| screen.void_traces) {
            update_slots(&app, &state, |slots| {
                slots.recommendation.as_mut().is_some_and(|trigger| {
                    trigger.void_traces.replace(void_traces) != Some(void_traces)
                })
            });
        }
    }
}

pub(super) fn scan_recommendation<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    generation: u64,
) {
    if !enabled(&read(&state.settings), Kind::RelicRecommendation) {
        return;
    }

    let app = app.clone();
    let owned = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        let scanning = Arc::clone(&owned);
        let screen = blocking("read relic screen", move || read_relic_screen(&scanning))
            .await
            .flatten();

        if lock(&owned.core).inventory().is_none() {
            debug!("No inventory yet, skipping relic recommendation");
            return;
        }
        let offered = screen.and_then(|screen| screen.offered);
        let recommendation = recommendation_for(&lock(&owned.overlays.screens).game, offered);
        let tier = match recommendation {
            Recommendation::Hidden => return,
            Recommendation::AnyEra => None,
            Recommendation::Era(era) => Some(era),
        };
        if !lock(&owned.overlays.screens).recommendation_pending(generation) {
            return;
        }
        let void_traces = screen.and_then(|screen| screen.void_traces);
        show(&app, &owned, Kind::RelicRecommendation, |slots| {
            slots.recommendation = Some(RecommendationTrigger { tier, void_traces });
        });
        follow_void_traces(app, owned, generation).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use wf_worldstate::RelicTier;

    #[test]
    fn recommendation_of_void_tier() {
        let of = |modifier| Recommendation::of(RelicTier::from_modifier(modifier));
        assert_eq!(of("VoidT1"), Recommendation::Era("Lith"));
        assert_eq!(of("VoidT4"), Recommendation::Era("Axi"));
        assert_eq!(of("VoidT6"), Recommendation::AnyEra);
        assert_eq!(of("VoidT5"), Recommendation::Hidden);
        assert_eq!(of("SolNode1"), Recommendation::Hidden);
        assert_eq!(Recommendation::of(None), Recommendation::Hidden);
    }

    #[test]
    fn screen_over_mission_tier() {
        let mut game = Game::default();
        game.set_mission(Some(RelicTier::Neo));
        assert_eq!(
            recommendation_for(&game, Some(RelicScreen::Era("VoidT1"))),
            Recommendation::Era("Lith")
        );
        assert_eq!(
            recommendation_for(&game, Some(RelicScreen::Era("VoidT5"))),
            Recommendation::Hidden
        );
        assert_eq!(
            recommendation_for(&game, Some(RelicScreen::AnyEra)),
            Recommendation::AnyEra
        );
        assert_eq!(
            recommendation_for(&game, Some(RelicScreen::Orbiter)),
            Recommendation::Hidden
        );
        assert_eq!(recommendation_for(&game, None), Recommendation::Era("Neo"));

        game.set_mission(None);
        assert_eq!(recommendation_for(&game, None), Recommendation::Hidden);

        game.set_mission(Some(RelicTier::Requiem));
        assert!(game.requiem_mission());
        assert_eq!(recommendation_for(&game, None), Recommendation::Hidden);
    }
}

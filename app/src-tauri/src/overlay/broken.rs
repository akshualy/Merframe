use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Runtime};
use tracing::{info, warn};
use wf_scan::{ScanError, ScreenReader, ScreenScriptShape};

use super::{KINDS, Kind, update_slots};
use crate::runtime::{attached_game, blocking};
use crate::state::{AppState, lock};

const CHECK_TICK: Duration = Duration::from_millis(100);
const CHECK_READS: usize = 10;
const CHANGED_READS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum OverlayGameScreen {
    RelicRewards,
    RelicSelect,
    RivenStation,
    RivenDialog,
    DucatKiosk,
    PortauMatch,
}

impl OverlayGameScreen {
    const fn overlay(self) -> Kind {
        match self {
            Self::RelicRewards => Kind::RelicReward,
            Self::RelicSelect => Kind::RelicRecommendation,
            Self::RivenStation | Self::RivenDialog => Kind::Riven,
            Self::DucatKiosk => Kind::Ducatering,
            Self::PortauMatch => Kind::Portau,
        }
    }

    fn shape(self, reader: &ScreenReader) -> ScreenScriptShape {
        match self {
            Self::RelicRewards => reader.shape(&wf_scan::RELIC_REWARDS),
            Self::RelicSelect => reader.shape(&wf_scan::RELIC_SELECT),
            Self::RivenStation => reader.shape(&wf_scan::RIVEN_STATION),
            Self::RivenDialog => reader.shape(&wf_scan::RIVEN_DIALOG),
            Self::DucatKiosk => reader.shape(&wf_scan::DUCAT_KIOSK),
            Self::PortauMatch => reader.shape(&wf_scan::PORTAU_MATCH),
        }
    }
}

#[derive(Default)]
pub(super) struct BrokenScreens(HashSet<OverlayGameScreen>);

impl BrokenScreens {
    fn set(&mut self, screen: OverlayGameScreen, broken: bool) -> bool {
        if broken {
            self.0.insert(screen)
        } else {
            self.0.remove(&screen)
        }
    }

    fn overlays(&self) -> Vec<Kind> {
        KINDS
            .into_iter()
            .filter(|kind| self.0.iter().any(|screen| screen.overlay() == *kind))
            .collect()
    }
}

fn script_shape(state: &AppState, screen: OverlayGameScreen) -> Option<ScreenScriptShape> {
    match attached_game(state) {
        Ok(game) => Some(screen.shape(&game.reader)),
        Err(error) => match error.downcast_ref()? {
            ScanError::LuaLayout(name) => Some(ScreenScriptShape::Changed(name)),
            _ => None,
        },
    }
}

pub(super) fn check_screen_script<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    screen: OverlayGameScreen,
) {
    let app = app.clone();
    let owned = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        let mut changed_reads = 0;
        for _ in 0..CHECK_READS {
            let reading = Arc::clone(&owned);
            let shape = blocking("read screen script shape", move || {
                script_shape(&reading, screen)
            })
            .await
            .flatten();
            match shape {
                Some(ScreenScriptShape::Intact) => return set_broken(&app, &owned, screen, false),
                Some(ScreenScriptShape::Changed(_)) => changed_reads += 1,
                Some(ScreenScriptShape::Absent | ScreenScriptShape::Pending) => changed_reads = 0,
                None => return,
            }
            if changed_reads == CHANGED_READS {
                return set_broken(&app, &owned, screen, true);
            }

            tokio::time::sleep(CHECK_TICK).await;
        }
    });
}

fn set_broken<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    screen: OverlayGameScreen,
    broken: bool,
) {
    if !lock(&state.overlays.broken_screens).set(screen, broken) {
        return;
    }

    let overlay = screen.overlay();
    if broken {
        warn!(?overlay, ?screen, "Overlay marked as broken");
    } else {
        info!(?overlay, ?screen, "Overlay no longer marked as broken");
    }

    update_slots(app, state, |slots| {
        let broken = lock(&state.overlays.broken_screens).overlays();
        let changed = slots.broken != broken;
        slots.broken = broken;
        changed
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_broken_until_each_of_its_screens_is_intact() {
        let mut screens = BrokenScreens::default();
        assert!(!screens.set(OverlayGameScreen::RivenDialog, false));

        assert!(screens.set(OverlayGameScreen::RivenStation, true));
        assert!(screens.set(OverlayGameScreen::RivenDialog, true));
        assert!(screens.set(OverlayGameScreen::DucatKiosk, true));
        assert_eq!(screens.overlays(), [Kind::Riven, Kind::Ducatering]);

        assert!(screens.set(OverlayGameScreen::RivenDialog, false));
        assert_eq!(screens.overlays(), [Kind::Riven, Kind::Ducatering]);

        assert!(screens.set(OverlayGameScreen::RivenStation, false));
        assert_eq!(screens.overlays(), [Kind::Ducatering]);
    }
}

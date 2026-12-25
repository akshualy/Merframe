use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Runtime};
use tracing::{info, warn};
use wf_scan::{GameScreen, GameScreenId, ScanError, ScreenScriptShape};

use super::{KINDS, Kind, Overlays, update_slots};
use crate::runtime::{attached_game, blocking};
use crate::state::{AppState, lock};

const CHECK_TICK: Duration = Duration::from_millis(100);
const CHECK_READS: u32 = 10;
const CHANGED_READS: u32 = 6;

pub(super) fn overlay(screen: GameScreenId) -> Option<Kind> {
    match screen {
        GameScreenId::RelicRewards | GameScreenId::RewardPick => Some(Kind::RelicReward),
        GameScreenId::RelicSelect | GameScreenId::RelicPicker => Some(Kind::RelicRecommendation),
        GameScreenId::RivenStation | GameScreenId::RivenDialog => Some(Kind::Riven),
        GameScreenId::DucatKiosk => Some(Kind::Ducatering),
        GameScreenId::PortauMatch => Some(Kind::Portau),
        GameScreenId::Trade | GameScreenId::VendorShop => None,
    }
}

fn script_shape<T>(state: &AppState, screen: &GameScreen<T>) -> Option<ScreenScriptShape> {
    match attached_game(state) {
        Ok(game) => Some(game.reader.shape(screen)),
        Err(error) => match error.downcast_ref()? {
            ScanError::LuaLayout(name) => Some(ScreenScriptShape::Changed(name)),
            _ => None,
        },
    }
}

struct RepeatedShape {
    shape: ScreenScriptShape,
    reads: u32,
}

#[derive(Default)]
struct ScreenStatus {
    generation: u64,
    open: Option<RepeatedShape>,
    missing: Option<&'static str>,
}

impl ScreenStatus {
    fn next_read(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }

    fn set_open(&mut self, open: bool) {
        self.generation += 1;
        self.open = open.then_some(RepeatedShape {
            shape: ScreenScriptShape::Pending,
            reads: 0,
        });
    }

    fn observe(&mut self, generation: u64, shape: ScreenScriptShape) -> bool {
        if self.generation != generation {
            return false;
        }

        let Some(last) = &mut self.open else {
            return false;
        };

        let reads = if last.shape == shape {
            last.reads + 1
        } else {
            1
        };
        *last = RepeatedShape { shape, reads };

        let missing = match shape {
            ScreenScriptShape::Intact => None,
            ScreenScriptShape::Changed(name) if reads >= CHANGED_READS => Some(name),
            _ => return false,
        };
        std::mem::replace(&mut self.missing, missing) != missing
    }
}

#[derive(Default)]
pub(super) struct BrokenScreens(BTreeMap<GameScreenId, ScreenStatus>);

impl BrokenScreens {
    fn status(&mut self, screen: GameScreenId) -> &mut ScreenStatus {
        self.0.entry(screen).or_default()
    }

    fn set_open(&mut self, screen: GameScreenId, open: bool) {
        let picker = match screen {
            GameScreenId::RelicRewards => Some(GameScreenId::RewardPick),
            GameScreenId::RelicSelect => Some(GameScreenId::RelicPicker),
            _ => None,
        };
        if let Some(picker) = picker {
            self.status(picker).set_open(open);
        }

        self.status(screen).set_open(open);
    }

    pub(super) fn close_all(&mut self) {
        for status in self.0.values_mut() {
            status.set_open(false);
        }
    }

    fn overlays(&self) -> Vec<Kind> {
        KINDS
            .into_iter()
            .filter(|kind| {
                self.0.iter().any(|(screen, status)| {
                    status.missing.is_some() && overlay(*screen) == Some(*kind)
                })
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ScreenCheck {
    screen: GameScreenId,
    generation: u64,
}

impl Overlays {
    pub(crate) fn screen_check(&self, screen: GameScreenId) -> ScreenCheck {
        let generation = lock(&self.broken_screens).status(screen).next_read();
        ScreenCheck { screen, generation }
    }

    pub(super) fn screen_closed(&self, screen: GameScreenId) {
        lock(&self.broken_screens).set_open(screen, false);
    }
}

impl ScreenCheck {
    fn is_latest(self, state: &AppState) -> bool {
        let mut screens = lock(&state.overlays.broken_screens);
        screens.status(self.screen).generation == self.generation
    }

    pub(crate) fn observe<R: Runtime>(
        self,
        app: &AppHandle<R>,
        state: &Arc<AppState>,
        shape: ScreenScriptShape,
    ) {
        let screen = self.screen;
        let missing = {
            let mut screens = lock(&state.overlays.broken_screens);
            let status = screens.status(screen);
            if !status.observe(self.generation, shape) {
                return;
            }

            status.missing
        };

        if let Some(name) = missing {
            warn!(?screen, name, "Could not read game screen field");
        } else {
            info!(?screen, "Game screen fields readable again");
        }

        update_slots(app, state, |slots| {
            let broken = lock(&state.overlays.broken_screens).overlays();
            let changed = slots.broken != broken;
            slots.broken = broken;
            changed
        });
    }
}

pub(super) fn check_screen_script<R: Runtime, T: 'static>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
    screen: &'static GameScreen<T>,
) {
    lock(&state.overlays.broken_screens).set_open(screen.id, true);
    let check = state.overlays.screen_check(screen.id);

    let app = app.clone();
    let state = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        for _ in 0..CHECK_READS {
            tokio::time::sleep(CHECK_TICK).await;
            if !check.is_latest(&state) {
                return;
            }

            let reading = Arc::clone(&state);
            let Some(shape) = blocking("read screen script shape", move || {
                script_shape(&reading, screen)
            })
            .await
            .flatten() else {
                return;
            };

            check.observe(&app, &state, shape);
            if shape == ScreenScriptShape::Intact {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use wf_scan::ScreenScriptShape::{Absent, Changed, Intact, Pending};

    use super::*;

    #[test]
    fn warning_needs_one_consistent_field() {
        let mut status = ScreenStatus::default();
        status.set_open(true);
        let read = status.next_read();

        for shape in [Pending, Changed("Name"), Absent] {
            for _ in 1..CHANGED_READS {
                assert!(!status.observe(read, Changed("Count")));
            }

            assert!(!status.observe(read, shape));
        }

        for _ in 1..CHANGED_READS {
            assert!(!status.observe(read, Changed("Count")));
        }

        assert!(status.observe(read, Changed("Count")));
        assert!(!status.observe(read, Pending));
        assert!(status.observe(read, Intact));
    }

    #[test]
    fn outdated_reads_are_ignored() {
        let mut screens = BrokenScreens::default();
        screens.set_open(GameScreenId::RelicRewards, true);
        let pick = screens.status(GameScreenId::RewardPick);
        pick.missing = Some("Id");
        let first = pick.next_read();
        let second = pick.next_read();
        assert!(!pick.observe(first, Intact));

        screens.set_open(GameScreenId::RelicRewards, false);
        let pick = screens.status(GameScreenId::RewardPick);
        assert!(!pick.observe(second, Intact));
        let closed = pick.next_read();
        assert!(!pick.observe(closed, Intact));

        screens.set_open(GameScreenId::RelicRewards, true);
        let pick = screens.status(GameScreenId::RewardPick);
        assert!(!pick.observe(closed, Intact));
        let reopened = pick.next_read();
        assert!(pick.observe(reopened, Intact));
    }

    #[test]
    fn riven_screens_recover_independently() {
        let mut screens = BrokenScreens::default();
        screens.status(GameScreenId::Trade).missing = Some("Slots");
        screens.status(GameScreenId::RivenStation).missing = Some("Choice");
        screens.status(GameScreenId::RivenDialog).missing = Some("Item");
        assert_eq!(screens.overlays(), [Kind::Riven]);

        screens.status(GameScreenId::RivenDialog).missing = None;
        assert_eq!(screens.overlays(), [Kind::Riven]);

        screens.status(GameScreenId::RivenStation).missing = None;
        assert_eq!(screens.overlays(), []);
    }
}

use serde::Serialize;
use wf_core::{
    ArbitrationRun, DucateringProgress, LarvlingWeapon, PortauResult, RewardScreen, RivenRow,
};
use wf_portau::{PortauAdvice, PortauSuit};

use super::{Kind, OverlayMonitor, window_shows};
use crate::settings::{
    Motion, OVERLAY_OPACITY_DEFAULT, RECOMMENDATION_COUNT_DEFAULT, RecommendationRefinement,
    RivenOverlaySettings, Settings, TextSize,
};
use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct RewardTrigger {
    pub relic: Option<String>,
    pub screen: RewardScreen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct RecommendationTrigger {
    pub tier: Option<&'static str>,
    pub void_traces: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct RivenTrigger {
    pub item_type: String,
    pub before: Option<RivenRow>,
    pub linked: Option<RivenRow>,
    pub attribution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct NotificationTrigger {
    pub id: u64,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct PortauTrigger {
    pub balance: Option<i64>,
    pub earned: i64,
    pub view: PortauMatchView,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PortauMatchView {
    HouseTurn,
    Advised {
        advice: PortauAdvice,
        suit: Option<PortauSuit>,
    },
    Finished {
        result: PortauResult,
        change: Option<i64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct OverlayDisplay {
    pub opacity: u8,
    pub text_size: TextSize,
    pub motion: Motion,
    pub ducatering_clipboard: bool,
    pub overlay_recommendation_refinement: RecommendationRefinement,
    pub overlay_recommendation_count: u8,
    #[serde(flatten)]
    pub riven: RivenOverlaySettings,
}

impl From<&Settings> for OverlayDisplay {
    fn from(settings: &Settings) -> Self {
        Self {
            opacity: settings.overlays.overlay_opacity,
            text_size: settings.text_size,
            motion: settings.motion,
            ducatering_clipboard: settings.overlays.ducatering.ducatering_clipboard,
            overlay_recommendation_refinement: settings.overlays.overlay_recommendation_refinement,
            overlay_recommendation_count: settings.overlays.overlay_recommendation_count,
            riven: settings.overlays.riven,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct OverlayState {
    pub seq: u64,
    #[serde(flatten)]
    pub display: OverlayDisplay,
    pub reward: Option<RewardTrigger>,
    pub recommendation: Option<RecommendationTrigger>,
    pub riven: Option<RivenTrigger>,
    pub ducatering: Option<DucateringProgress>,
    pub notification: Option<NotificationTrigger>,
    pub arbitration: Option<Box<ArbitrationRun>>,
    pub portau: Option<PortauTrigger>,
    pub larvling: Option<LarvlingWeapon>,
    pub preview: Option<Kind>,
    pub broken: Vec<Kind>,
    pub monitors: Vec<OverlayMonitor>,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self {
            seq: 0,
            display: OverlayDisplay {
                opacity: OVERLAY_OPACITY_DEFAULT,
                text_size: TextSize::default(),
                motion: Motion::default(),
                ducatering_clipboard: true,
                overlay_recommendation_refinement: RecommendationRefinement::default(),
                overlay_recommendation_count: RECOMMENDATION_COUNT_DEFAULT,
                riven: RivenOverlaySettings::default(),
            },
            reward: None,
            recommendation: None,
            riven: None,
            ducatering: None,
            notification: None,
            arbitration: None,
            portau: None,
            larvling: None,
            preview: None,
            broken: Vec::new(),
            monitors: Vec::new(),
        }
    }
}

impl OverlayState {
    pub(super) fn shows(&self, state: &AppState, only_while_game_active: bool, kind: Kind) -> bool {
        let focused = if self.preview == Some(kind.tested_with()) {
            None
        } else {
            state.focus.focused()
        };
        window_shows(only_while_game_active, focused, self.occupied(kind))
    }

    pub(super) fn occupied(&self, kind: Kind) -> bool {
        match kind {
            Kind::RelicReward => self.reward.is_some(),
            Kind::RelicRecommendation => self.recommendation.is_some(),
            Kind::Riven => self.riven.is_some(),
            Kind::RivenOfferedRoll => self.display.riven.overlay_riven_split && self.offers_roll(),
            Kind::Ducatering => self.ducatering.is_some(),
            Kind::Notification => self.notification.is_some(),
            Kind::ArbitrationLive => self.arbitration.is_some(),
            Kind::Portau => self.portau.is_some(),
            Kind::LarvlingWeapon => self.larvling.is_some(),
        }
    }

    fn offers_roll(&self) -> bool {
        self.riven
            .as_ref()
            .and_then(|trigger| trigger.before.as_ref())
            .is_some_and(|before| before.pending.is_some())
    }

    pub(super) fn clear(&mut self, kind: Kind) {
        self.preview.take_if(|preview| *preview == kind);
        match kind {
            Kind::RelicReward => self.reward = None,
            Kind::RelicRecommendation => self.recommendation = None,
            Kind::Riven => self.riven = None,
            Kind::RivenOfferedRoll => {}
            Kind::Ducatering => self.ducatering = None,
            Kind::Notification => self.notification = None,
            Kind::ArbitrationLive => self.arbitration = None,
            Kind::Portau => self.portau = None,
            Kind::LarvlingWeapon => self.larvling = None,
        }
    }
}

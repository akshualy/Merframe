use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

use crate::line::LogLine;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    LoggedIn {
        name: String,
    },
    LoggingIn,
    MissionSet {
        void_tier: Option<String>,
        node_id: Option<String>,
        elite: bool,
    },
    MissionStart {
        level_path: String,
    },
    MissionSucceeded,
    MissionRewardsGiven,
    ReturnedToShip,
    RelicRewardScreenOpened,
    OwnRelicReward {
        store_item: String,
    },
    SquadRewardInfoReceived {
        account_id: String,
    },
    SquadRewardInfoComplete,
    RelicRewardsShown,
    RelicRewardScreenClosed,
    RelicSelectScreenLoaded,
    StarChartOpened,
    MissionCleared,
    TradeScreen {
        visible: bool,
    },
    DucatKiosk {
        visible: bool,
    },
    DucatSale,
    VendorShop {
        visible: bool,
    },
    PortauMatch {
        visible: bool,
    },
    PortauMove,
    ConfirmDialog {
        buttons: DialogButtons,
    },
    DialogAnswered {
        accepted: bool,
    },
    ChatTabAdded {
        channel: String,
    },
    RivenDialog {
        item_path: String,
    },
    PurchaseDialogHudVisibility {
        count: u32,
    },
    RivenRerollScreenLoaded,
    AdversaryManifestLoaded,
    StoreWeaponLoaded {
        item_type: String,
    },
    SceneTornDown,
    ConsoleOpened,
    InputMappingReset,
    InventoryCommitted,
    InventorySynced,
    WindowFocus {
        focused: bool,
    },
    ClockAnchor {
        utc: String,
    },
    MissionPending {
        node_id: String,
        elite: bool,
    },
    MissionLoading {
        host: bool,
        node_id: String,
        elite: bool,
    },
    SessionStarted {
        host: bool,
    },
    MissionStateStarted {
        mission_type: String,
    },
    SurvivalStarted,
    SurvivalReward {
        elapsed_secs: f64,
    },
    DefenseWave {
        index: u32,
    },
    DefenseWaveCleared,
    RotationRewarded,
    AgentCreated {
        agent: String,
        live: u32,
        spawned: u32,
    },
    MissionFailed,
    MissionAborted,
    PlayersExtracting,
    MissionScore {
        node_id: String,
    },
    MissionLocationUnlocked,
    LevelLoaded {
        path: String,
    },
    HubReturned,
    HubBlessingPending {
        resource: bool,
    },
    HubBlessingsRequested,
    HubBlessingSent {
        resource: bool,
    },
    HubBlessingConfirmed {
        resource: bool,
        duration_secs: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogButtons {
    OkCancel,
    YesNo,
}

impl Event {
    pub fn label(&self) -> &'static str {
        match self {
            Self::LoggedIn { .. } => "LoggedIn",
            Self::LoggingIn => "LoggingIn",
            Self::MissionSet { .. } => "MissionSet",
            Self::MissionStart { .. } => "MissionStart",
            Self::MissionSucceeded => "MissionSucceeded",
            Self::MissionRewardsGiven => "MissionRewardsGiven",
            Self::ReturnedToShip => "ReturnedToShip",
            Self::RelicRewardScreenOpened => "RelicRewardScreenOpened",
            Self::OwnRelicReward { .. } => "OwnRelicReward",
            Self::SquadRewardInfoReceived { .. } => "SquadRewardInfoReceived",
            Self::SquadRewardInfoComplete => "SquadRewardInfoComplete",
            Self::RelicRewardsShown => "RelicRewardsShown",
            Self::RelicRewardScreenClosed => "RelicRewardScreenClosed",
            Self::RelicSelectScreenLoaded => "RelicSelectScreenLoaded",
            Self::StarChartOpened => "StarChartOpened",
            Self::MissionCleared => "MissionCleared",
            Self::TradeScreen { .. } => "TradeScreen",
            Self::DucatKiosk { .. } => "DucatKiosk",
            Self::DucatSale => "DucatSale",
            Self::VendorShop { .. } => "VendorShop",
            Self::PortauMatch { .. } => "PortauMatch",
            Self::PortauMove => "PortauMove",
            Self::ConfirmDialog { .. } => "ConfirmDialog",
            Self::DialogAnswered { .. } => "DialogAnswered",
            Self::ChatTabAdded { .. } => "ChatTabAdded",
            Self::RivenDialog { .. } => "RivenDialog",
            Self::PurchaseDialogHudVisibility { .. } => "PurchaseDialogHudVisibility",
            Self::RivenRerollScreenLoaded => "RivenRerollScreenLoaded",
            Self::AdversaryManifestLoaded => "AdversaryManifestLoaded",
            Self::StoreWeaponLoaded { .. } => "StoreWeaponLoaded",
            Self::SceneTornDown => "SceneTornDown",
            Self::ConsoleOpened => "ConsoleOpened",
            Self::InputMappingReset => "InputMappingReset",
            Self::InventoryCommitted => "InventoryCommitted",
            Self::InventorySynced => "InventorySynced",
            Self::WindowFocus { .. } => "WindowFocus",
            Self::ClockAnchor { .. } => "ClockAnchor",
            Self::MissionPending { .. } => "MissionPending",
            Self::MissionLoading { .. } => "MissionLoading",
            Self::SessionStarted { .. } => "SessionStarted",
            Self::MissionStateStarted { .. } => "MissionStateStarted",
            Self::SurvivalStarted => "SurvivalStarted",
            Self::SurvivalReward { .. } => "SurvivalReward",
            Self::DefenseWave { .. } => "DefenseWave",
            Self::DefenseWaveCleared => "DefenseWaveCleared",
            Self::RotationRewarded => "RotationRewarded",
            Self::AgentCreated { .. } => "AgentCreated",
            Self::MissionFailed => "MissionFailed",
            Self::MissionAborted => "MissionAborted",
            Self::PlayersExtracting => "PlayersExtracting",
            Self::MissionScore { .. } => "MissionScore",
            Self::MissionLocationUnlocked => "MissionLocationUnlocked",
            Self::LevelLoaded { .. } => "LevelLoaded",
            Self::HubReturned => "HubReturned",
            Self::HubBlessingPending { .. } => "HubBlessingPending",
            Self::HubBlessingsRequested => "HubBlessingsRequested",
            Self::HubBlessingSent { .. } => "HubBlessingSent",
            Self::HubBlessingConfirmed { .. } => "HubBlessingConfirmed",
        }
    }
}

pub(crate) fn compiled(pattern: &str) -> Regex {
    match Regex::new(pattern) {
        Ok(regex) => regex,
        Err(_) => unreachable!(),
    }
}

static LOGGED_IN: LazyLock<Regex> = LazyLock::new(|| compiled(r"Logged in\s+([^\s(]+)"));
static OWN_RELIC_REWARD: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"VoidProjections: local player gets reward (\S+)"));
static SQUAD_REWARD_INFO_RECEIVED: LazyLock<Regex> = LazyLock::new(|| {
    compiled(r"VoidProjections: (?:Client|Host) got reward info from ([0-9a-f]{24})$")
});
static CHAT_TAB_ADDED: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"Adding tab with channel name: (\S+) to index"));
static RIVEN_DIALOG: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"ThemedDetailedPurchaseDialog\.lua: PopulateInfo->(\S+)$"));
static PURCHASE_DIALOG_HUD_VIS: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"ThemedDetailedPurchaseDialog\.lua: DBG: HudVis (\d+)$"));

#[derive(Deserialize)]
struct MissionSetWire {
    #[serde(rename = "voidTier")]
    void_tier: Option<String>,
    name: Option<String>,
}

pub(crate) fn node_and_elite(name: &str) -> (String, bool) {
    let (node_id, suffix) = name.split_once('_').unwrap_or((name, ""));
    (node_id.to_owned(), suffix == "EliteAlert")
}

fn mission_set(message: &str) -> Option<Event> {
    let json_part = message.strip_prefix("Set squad mission:")?.trim();
    if json_part.is_empty() {
        return Some(Event::MissionCleared);
    }
    let wire: MissionSetWire = serde_json::from_str(json_part).ok()?;
    let (node_id, elite) = wire.name.as_deref().map_or((None, false), |name| {
        let (node_id, elite) = node_and_elite(name);
        (Some(node_id), elite)
    });
    Some(Event::MissionSet {
        void_tier: wire.void_tier,
        node_id,
        elite,
    })
}

fn host_start_match_path(message: &str) -> Option<String> {
    let (_, after) = message.split_once("launching level for ")?;
    let (_, inside) = after.split_once('(')?;
    let close = inside.rfind(')')?;
    Some(inside[..close].to_owned())
}

fn open_level_path(message: &str) -> Option<String> {
    let path = message.strip_prefix("FrameworkCmd::OpenLevel - ")?;
    if path.contains("PlayerShip") {
        return None;
    }
    Some(path.to_owned())
}

fn dialog(call: &str) -> Option<Event> {
    match call {
        "SendResult(4)" => Some(Event::DialogAnswered { accepted: true }),
        "SendResult(5)" => Some(Event::DialogAnswered { accepted: false }),
        _ => confirm_dialog(call),
    }
}

fn confirm_dialog(call: &str) -> Option<Event> {
    let (created, buttons) = call.rsplit_once(" leftItem=")?;
    if !created.starts_with("CreateOkCancel(") {
        return None;
    }
    let buttons = match buttons {
        "/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)" => DialogButtons::OkCancel,
        "/Menu/Confirm_Item_Yes, rightItem=/Menu/Confirm_Item_No)" => DialogButtons::YesNo,
        _ => return None,
    };
    Some(Event::ConfirmDialog { buttons })
}

const ADVERSARY_MANIFESTS: [&str; 2] = [
    "/Lotus/Types/Game/Nemesis/KuvaLich/KuvaLichManifest",
    "/Lotus/Types/Enemies/Corpus/Lawyers/LawyerManifest",
];

fn resource_load(load: &str) -> Option<Event> {
    let (_, load) = load.split_once(" (")?;
    let (path, _) = load.split_once(") Found ")?;
    if ADVERSARY_MANIFESTS
        .iter()
        .any(|manifest| path.starts_with(manifest))
    {
        return Some(Event::AdversaryManifestLoaded);
    }

    let weapon = path.strip_prefix("/Lotus/StoreItems/Weapons/")?;
    Some(Event::StoreWeaponLoaded {
        item_type: format!("/Lotus/Weapons/{weapon}"),
    })
}

fn interface_state(message: &str) -> Option<Event> {
    if let Some(state) = message.strip_prefix("WM_ACTIVATEAPP ") {
        return match state {
            "0" => Some(Event::WindowFocus { focused: false }),
            "1" => Some(Event::WindowFocus { focused: true }),
            _ => None,
        };
    }
    if message.contains("ytes of recycled effects")
        || message.contains("NpcManager::ClearAgents() ReadyToCreateAgents = false")
    {
        return Some(Event::SceneTornDown);
    }
    if message.contains("UIConsoleTrigger::Open()") {
        return Some(Event::ConsoleOpened);
    }
    if message.contains("InitMapping for all devices with bindings") {
        return Some(Event::InputMappingReset);
    }
    if message
        == "Subscribing for /Lotus/Interface/MapRedux.swf with input filter /EE/Types/Input/MapReduxInputFilter"
    {
        return Some(Event::StarChartOpened);
    }
    None
}

fn relic_rewards(message: &str) -> Option<Event> {
    if message.starts_with("VoidProjections: OpenVoidProjectionRewardScreen") {
        return Some(Event::RelicRewardScreenOpened);
    }
    if let Some(captures) = OWN_RELIC_REWARD.captures(message) {
        return Some(Event::OwnRelicReward {
            store_item: captures[1].to_owned(),
        });
    }
    if let Some(captures) = SQUAD_REWARD_INFO_RECEIVED.captures(message) {
        return Some(Event::SquadRewardInfoReceived {
            account_id: captures[1].to_owned(),
        });
    }
    if message.ends_with("has reward info for all players now") {
        return Some(Event::SquadRewardInfoComplete);
    }
    if message.ends_with("ProjectionRewardChoice.lua: Got rewards") {
        return Some(Event::RelicRewardsShown);
    }
    if message.ends_with("ProjectionRewardChoice.lua: Relic reward screen shut down") {
        return Some(Event::RelicRewardScreenClosed);
    }
    None
}

const PORTAU_MOVES: [&str; 5] = [
    "PLAY_CARD",
    "EXCHANGE_CARD",
    "CARD_DRAW",
    "DISCARD_CARD",
    "SKIP_TURN",
];

fn portau_match(message: &str) -> Option<Event> {
    if message == "Created /Lotus/Interface/TauPoker.swf" {
        return Some(Event::PortauMatch { visible: true });
    }
    if message.contains(".lua: [MinigameMatchmaking] Shutdown") {
        return Some(Event::PortauMatch { visible: false });
    }

    let text = ["TauPoker.lua: ", "NonDiegeticUITauPoker.lua: "]
        .iter()
        .find_map(|script| message.strip_prefix(script))?;
    if text.starts_with("TauPoker: spawned") || text == "TauPoker: your turn is first" {
        return Some(Event::PortauMatch { visible: true });
    }

    text.strip_prefix("Message: Out: ")
        .or_else(|| text.strip_prefix("Message: In: "))
        .and_then(|message| message.split_whitespace().next())
        .filter(|name| PORTAU_MOVES.contains(name))
        .map(|_| Event::PortauMove)
}

fn purchase_dialog(message: &str) -> Option<Event> {
    if let Some(captures) = PURCHASE_DIALOG_HUD_VIS.captures(message) {
        return captures[1]
            .parse()
            .ok()
            .map(|count| Event::PurchaseDialogHudVisibility { count });
    }
    if let Some(captures) = RIVEN_DIALOG.captures(message) {
        return Some(Event::RivenDialog {
            item_path: captures[1].to_owned(),
        });
    }
    None
}

fn hud_visible(message: &str, script: &str) -> Option<bool> {
    match message
        .strip_prefix(script)?
        .strip_prefix(": DBG: HudVis ")?
    {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

pub fn classify(line: &LogLine) -> Option<Event> {
    let message = line.message.as_str();

    if let Some(captures) = LOGGED_IN.captures(message) {
        return Some(Event::LoggedIn {
            name: captures[1].to_owned(),
        });
    }
    if message.starts_with("Logging in as") {
        return Some(Event::LoggingIn);
    }
    if message.starts_with("Set squad mission: ") {
        return mission_set(message);
    }
    if message.contains("Lobby::Host_StartMatch: launching level for") {
        return host_start_match_path(message).map(|level_path| Event::MissionStart { level_path });
    }
    if message.starts_with("FrameworkCmd::OpenLevel - ") {
        return open_level_path(message).map(|level_path| Event::MissionStart { level_path });
    }
    if let Some(call) = message.strip_prefix("Dialog.lua: Dialog::") {
        return dialog(call);
    }
    if let Some(load) = message.strip_prefix("ResourceLoader ") {
        return resource_load(load);
    }
    if message.ends_with("OmegaRerollSelection.lua: Diorama setup") {
        return Some(Event::RivenRerollScreenLoaded);
    }
    if let Some(visible) = hud_visible(message, "Trade.lua") {
        return Some(Event::TradeScreen { visible });
    }
    if message == "InventoryTest.lua: InventoryTest - CurrMode: Selling Prime Parts" {
        return Some(Event::DucatKiosk { visible: true });
    }
    if message == "InventoryTest.lua: OnSellCompleted(result=true, body={})" {
        return Some(Event::DucatSale);
    }
    if message == "InventoryTest.lua: DBG: HudVis 0" {
        return Some(Event::DucatKiosk { visible: false });
    }
    if let Some(visible) = hud_visible(message, "GenericVendor.lua") {
        return Some(Event::VendorShop { visible });
    }
    if let Some(event) = portau_match(message) {
        return Some(event);
    }
    if message.ends_with("Mission Succeeded") {
        return Some(Event::MissionSucceeded);
    }
    if message.ends_with("GiveMissionRewards. success=true") {
        return Some(Event::MissionRewardsGiven);
    }
    if message.ends_with("ReturnedToShip") {
        return Some(Event::ReturnedToShip);
    }
    if let Some(event) = relic_rewards(message) {
        return Some(event);
    }
    if message.ends_with("ThemedProjectionManager.lua: LoadingCompleteEnd") {
        return Some(Event::RelicSelectScreenLoaded);
    }
    if let Some(captures) = CHAT_TAB_ADDED.captures(message) {
        return Some(Event::ChatTabAdded {
            channel: captures[1].to_owned(),
        });
    }
    if let Some(event) = purchase_dialog(message) {
        return Some(event);
    }
    if let Some(event) = interface_state(message) {
        return Some(event);
    }
    if message.ends_with("CommitInventoryChangesToDB") {
        return Some(Event::InventoryCommitted);
    }
    if message.ends_with("SyncInventoryFromDB")
        || message.ends_with("Inventory sync done")
        || message.starts_with("OnInventoryResults completed in")
    {
        return Some(Event::InventorySynced);
    }
    crate::run::classify(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::sys_line;

    fn line(message: &str) -> LogLine {
        sys_line(0.0, message)
    }

    #[test]
    fn logged_in() {
        let event = classify(&line("Logged in TestTenno"));
        assert_eq!(
            event,
            Some(Event::LoggedIn {
                name: String::from("TestTenno")
            })
        );
    }

    #[test]
    fn logging_in() {
        let event = classify(&line("Logging in as "));
        assert_eq!(event, Some(Event::LoggingIn));
    }

    #[test]
    fn mission_set_with_void_tier() {
        let event = classify(&line(
            r#"Set squad mission: {"difficulty":"","voidTier":"VoidT1","quest":"","name":"SolNode14_ActiveMission"}"#,
        ));
        assert_eq!(
            event,
            Some(Event::MissionSet {
                void_tier: Some("VoidT1".to_owned()),
                node_id: Some("SolNode14".to_owned()),
                elite: false,
            })
        );
    }

    #[test]
    fn host_start_match() {
        let event = classify(&line(
            "ThemedSquadOverlay.lua: Lobby::Host_StartMatch: launching level for EventNode25_Event (/Lotus/Levels/GrineerBeach/GrineerBeachEvent.level)",
        ));
        assert_eq!(
            event,
            Some(Event::MissionStart {
                level_path: "/Lotus/Levels/GrineerBeach/GrineerBeachEvent.level".to_owned()
            })
        );
    }

    #[test]
    fn open_level_player_ship() {
        assert_eq!(
            classify(&line(
                "FrameworkCmd::OpenLevel - /Lotus/Levels/Proc/PlayerShip"
            )),
            None
        );
    }

    #[test]
    fn open_level_mission() {
        let event = classify(&line(
            "FrameworkCmd::OpenLevel - /Lotus/Levels/Proc/Corpus/CorpusIcePlanetExterminateCaves",
        ));
        assert_eq!(
            event,
            Some(Event::MissionStart {
                level_path: "/Lotus/Levels/Proc/Corpus/CorpusIcePlanetExterminateCaves".to_owned()
            })
        );
    }

    fn dialog_line(description: &str, buttons: &str) -> LogLine {
        line(&format!(
            "Dialog.lua: Dialog::CreateOkCancel(description={description}, title= {buttons})"
        ))
    }

    const OK_CANCEL: &str = "leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel";
    const YES_NO: &str = "leftItem=/Menu/Confirm_Item_Yes, rightItem=/Menu/Confirm_Item_No";

    #[test]
    fn confirmations_in_any_language() {
        for description in [
            "Are you sure you want to accept this trade? You are offering\nForma Blueprint x 2\nand will receive from TestSquadA\u{e000} the following:\nPlatinum x 45\n",
            "Bist du sicher, dass du diesen Handel annehmen willst? Du bietest:\nForma-Blaupause x 2\nund erhaeltst von TestSquadA Folgendes:\nPlatin x 45",
            "/Lotus/Language/Menu/ExitDojoConfirm",
        ] {
            assert_eq!(
                classify(&dialog_line(description, OK_CANCEL)),
                Some(Event::ConfirmDialog {
                    buttons: DialogButtons::OkCancel,
                })
            );
        }
        for description in [
            "Are you sure you want to cycle Kompressa Vexitis for \u{e071}3,500?",
            "Willst du Kompressa Vexitis wirklich fuer \u{e071}3.500 umwandeln?",
            "Cycle Riven into current selection?",
        ] {
            assert_eq!(
                classify(&dialog_line(description, YES_NO)),
                Some(Event::ConfirmDialog {
                    buttons: DialogButtons::YesNo,
                })
            );
        }
    }

    #[test]
    fn wait_dialogs_and_truncated_lines() {
        assert_eq!(
            classify(&dialog_line(
                "/Lotus/Language/Menu/NavBar_QuickMatchPleaseWait",
                "leftItem=nil, rightItem=nil"
            )),
            None
        );
        assert_eq!(
            classify(&line(
                "Dialog.lua: Dialog::CreateOkCancel(description=Bist du sicher, dass du diesen Handel annehmen willst? Du bietest:"
            )),
            None
        );
    }

    #[test]
    fn notice_dialogs_are_not_events() {
        assert_eq!(
            classify(&line(
                "Dialog.lua: Dialog::CreateOk(description=Der Handel war erfolgreich!, title= leftItem=/Menu/Confirm_Item_Ok)"
            )),
            None
        );
    }

    #[test]
    fn dialog_answers() {
        assert_eq!(
            classify(&line("Dialog.lua: Dialog::SendResult(4)")),
            Some(Event::DialogAnswered { accepted: true })
        );
        assert_eq!(
            classify(&line("Dialog.lua: Dialog::SendResult(5)")),
            Some(Event::DialogAnswered { accepted: false })
        );
        assert_eq!(classify(&line("Dialog.lua: Dialog::SendResult(3)")), None);
        assert_eq!(
            classify(&line("Dialog.lua: SendResult_MENU_SELECT()")),
            None
        );
    }

    #[test]
    fn trade_screen_visibility() {
        assert_eq!(
            classify(&line("Trade.lua: DBG: HudVis 1")),
            Some(Event::TradeScreen { visible: true })
        );
        assert_eq!(
            classify(&line("Trade.lua: DBG: HudVis 0")),
            Some(Event::TradeScreen { visible: false })
        );
    }

    #[test]
    fn ducat_sale() {
        assert_eq!(
            classify(&line(
                "InventoryTest.lua: OnSellCompleted(result=true, body={})"
            )),
            Some(Event::DucatSale)
        );
        assert_eq!(
            classify(&line(
                "InventoryTest.lua: OnSellCompleted(result=false, body={})"
            )),
            None
        );
    }

    #[test]
    fn vendor_shop_visibility() {
        for (value, visible) in [(0, false), (1, true)] {
            assert_eq!(
                classify(&line(&format!("GenericVendor.lua: DBG: HudVis {value}"))),
                Some(Event::VendorShop { visible })
            );
        }
    }

    #[test]
    fn ducat_kiosk_visibility() {
        assert_eq!(
            classify(&line(
                "InventoryTest.lua: InventoryTest - CurrMode: Selling Prime Parts"
            )),
            Some(Event::DucatKiosk { visible: true })
        );
        assert_eq!(
            classify(&line("InventoryTest.lua: DBG: HudVis 0")),
            Some(Event::DucatKiosk { visible: false })
        );
        assert_eq!(
            classify(&line(
                "InventoryTest.lua: InventoryTest - CurrMode: Inventory"
            )),
            None
        );
        assert_eq!(classify(&line("InventoryTest.lua: DBG: HudVis 1")), None);
    }

    #[test]
    fn portau_match_visibility() {
        for message in [
            "Created /Lotus/Interface/TauPoker.swf",
            "TauPoker.lua: TauPoker: spawned 13 slot hints",
            "TauPoker.lua: TauPoker: your turn is first",
        ] {
            assert_eq!(
                classify(&line(message)),
                Some(Event::PortauMatch { visible: true }),
                "{message}"
            );
        }
        assert_eq!(
            classify(&line(
                "MatchResultTauPoker.lua: [MinigameMatchmaking] Shutdown (step nil)"
            )),
            Some(Event::PortauMatch { visible: false })
        );
        for message in [
            "TauPoker.lua: Message: Out: PLAY_CARD",
            "NonDiegeticUITauPoker.lua: Message: In: EXCHANGE_CARD",
        ] {
            assert_eq!(
                classify(&line(message)),
                Some(Event::PortauMove),
                "{message}"
            );
        }
        for message in [
            "TauPoker.lua: Message: Out: OPPONENT_CARD_HOVER card: 7 slot: 7",
            "Created /Lotus/Interface/NonDiegeticUITauPoker.swf",
        ] {
            assert_eq!(classify(&line(message)), None, "{message}");
        }
    }

    #[test]
    fn mission_succeeded() {
        assert_eq!(
            classify(&line("EndOfMatch.lua: Mission Succeeded")),
            Some(Event::MissionSucceeded)
        );
    }

    #[test]
    fn mission_rewards_given() {
        assert_eq!(
            classify(&line(
                "EndOfMatch.lua: EndOfMatch.lua: GiveMissionRewards. success=true"
            )),
            Some(Event::MissionRewardsGiven)
        );
    }

    #[test]
    fn returned_to_ship() {
        assert_eq!(
            classify(&line("EndOfMatch.lua: ReturnedToShip")),
            Some(Event::ReturnedToShip)
        );
    }

    #[test]
    fn reward_screen_opened() {
        assert_eq!(
            classify(&line(
                "VoidProjections: OpenVoidProjectionRewardScreen - PostMigration: 0"
            )),
            Some(Event::RelicRewardScreenOpened)
        );
    }

    #[test]
    fn reward_screen_opened_rmi() {
        assert_eq!(
            classify(&line("VoidProjections: OpenVoidProjectionRewardScreenRMI")),
            Some(Event::RelicRewardScreenOpened)
        );
    }

    #[test]
    fn own_relic_reward() {
        let event = classify(&line(
            "VoidProjections: local player gets reward /Lotus/StoreItems/Types/Recipes/Weapons/PrimeDaikyuBlueprint",
        ));
        assert_eq!(
            event,
            Some(Event::OwnRelicReward {
                store_item: "/Lotus/StoreItems/Types/Recipes/Weapons/PrimeDaikyuBlueprint"
                    .to_owned(),
            })
        );
    }

    #[test]
    fn squad_reward_info_received() {
        for role in ["Client", "Host"] {
            let event = classify(&line(&format!(
                "VoidProjections: {role} got reward info from 5f0a1b2c3d4e5f6a7b8c9d0e"
            )));
            assert_eq!(
                event,
                Some(Event::SquadRewardInfoReceived {
                    account_id: "5f0a1b2c3d4e5f6a7b8c9d0e".to_owned()
                })
            );
        }
    }

    #[test]
    fn squad_reward_info_complete() {
        for role in ["Client", "Host"] {
            assert_eq!(
                classify(&line(&format!(
                    "VoidProjections: {role} has reward info for all players now"
                ))),
                Some(Event::SquadRewardInfoComplete)
            );
        }
    }

    #[test]
    fn relic_rewards_shown_and_closed() {
        assert_eq!(
            classify(&line("ProjectionRewardChoice.lua: Got rewards")),
            Some(Event::RelicRewardsShown)
        );
        assert_eq!(
            classify(&line(
                "ProjectionRewardChoice.lua: Relic reward screen shut down"
            )),
            Some(Event::RelicRewardScreenClosed)
        );
    }

    #[test]
    fn relic_select_screen_loaded() {
        assert_eq!(
            classify(&line("ThemedProjectionManager.lua: LoadingCompleteEnd")),
            Some(Event::RelicSelectScreenLoaded)
        );
    }

    #[test]
    fn star_chart_shown_and_hidden() {
        assert_eq!(
            classify(&line(
                "Subscribing for /Lotus/Interface/MapRedux.swf with input filter /EE/Types/Input/MapReduxInputFilter"
            )),
            Some(Event::StarChartOpened)
        );
        assert_eq!(classify(&line("MapRedux.lua: DBG: HudVis 0")), None);
        assert_eq!(
            classify(&line("Created /Lotus/Interface/RadialSolarMapLite.swf")),
            None
        );
    }

    #[test]
    fn empty_squad_mission() {
        assert_eq!(
            classify(&line("Set squad mission: ")),
            Some(Event::MissionCleared)
        );
    }

    #[test]
    fn chat_tab_added() {
        let event = classify(&line(
            "ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: Q_EN_EU to index 1",
        ));
        assert_eq!(
            event,
            Some(Event::ChatTabAdded {
                channel: String::from("Q_EN_EU")
            })
        );
    }

    #[test]
    fn riven_dialog() {
        let event = classify(&line(
            "ThemedDetailedPurchaseDialog.lua: PopulateInfo->/Lotus/StoreItems/Types/Recipes/Weapons/WeaponParts/FuraxWraithRightGauntlet",
        ));
        assert_eq!(
            event,
            Some(Event::RivenDialog {
                item_path:
                    "/Lotus/StoreItems/Types/Recipes/Weapons/WeaponParts/FuraxWraithRightGauntlet"
                        .to_owned()
            })
        );
    }

    #[test]
    fn reroll_station_loaded() {
        assert_eq!(
            classify(&line("OmegaRerollSelection.lua: Diorama setup")),
            Some(Event::RivenRerollScreenLoaded)
        );
    }

    #[test]
    fn adversary_manifest_loaded() {
        for message in [
            "ResourceLoader 0x1B215284A60 (/Lotus/Types/Game/Nemesis/KuvaLich/KuvaLichManifestVersionSeven) Found 179 items to load (0ms) [Heap: 1,176,359,776/1,451,491,328 Footprint: 6,421,786,624 Handles: 1,323]",
            "ResourceLoader 0x1B215284A60 (/Lotus/Types/Game/Nemesis/KuvaLich/KuvaLichManifestVersionEight) Found 185 items to load (0ms)",
            "ResourceLoader 0xACE19E20 (/Lotus/Types/Enemies/Corpus/Lawyers/LawyerManifestVersionFive) Found 179 items to load",
            "ResourceLoader 0xACE19E20 (/Lotus/Types/Enemies/Corpus/Lawyers/LawyerManifestVersionSix) Found 179 items to load",
        ] {
            assert_eq!(
                classify(&line(message)),
                Some(Event::AdversaryManifestLoaded),
                "{message}"
            );
        }
    }

    #[test]
    fn store_weapon_loaded() {
        for (store_item, item_type) in [
            (
                "/Lotus/StoreItems/Weapons/Grineer/KuvaLich/LongGuns/Quartakk/KuvaQuartakk",
                "/Lotus/Weapons/Grineer/KuvaLich/LongGuns/Quartakk/KuvaQuartakk",
            ),
            (
                "/Lotus/StoreItems/Weapons/Grineer/HeavyWeapons/GrnHeavyGrenadeLauncher",
                "/Lotus/Weapons/Grineer/HeavyWeapons/GrnHeavyGrenadeLauncher",
            ),
        ] {
            assert_eq!(
                classify(&line(&format!(
                    "ResourceLoader 0x1B2904CE150 ({store_item}) Found 2 items to load (0ms) [Heap: 1,176,341,024/1,451,491,328 Footprint: 6,421,786,624 Handles: 1,322]"
                ))),
                Some(Event::StoreWeaponLoaded {
                    item_type: item_type.to_owned()
                })
            );
        }
    }

    #[test]
    fn other_resource_lines_are_not_events() {
        for message in [
            "Resloader 0x1B2904CE150 (/Lotus/StoreItems/Weapons/Grineer/KuvaLich/LongGuns/Quartakk/KuvaQuartakk) starting",
            "Resource load completed 0x1B2904CE150 (/Lotus/StoreItems/Weapons/Grineer/KuvaLich/LongGuns/Quartakk/KuvaQuartakk) in one pass and 0.0s (I/O ~= 0.4%, inherited 0 of 2)",
            "Resource load completed 0x1B215284A60 (/Lotus/Types/Game/Nemesis/KuvaLich/KuvaLichManifestVersionSeven) in one pass and 0.0s (I/O ~= 0.0%, inherited 161 of 179)",
            "Spot-loading /Lotus/Scripts/Nemesis/SetupNemesis.lua (root-type: /Lotus/Types/Game/Nemesis/KuvaLich/KuvaLichManifestVersionSeven)",
            "ResourceLoader 0x1B21555E1C0 (/Lotus/Interface/Icons/StoreIcons/Currency/Kuva.png) Found 1 items to load (0ms) [Heap: 1,176,393,072/1,451,491,328 Footprint: 6,421,786,624 Handles: 1,322]",
            "ResourceLoader 0x1B1446EE2A0 spot-loaded in 614us",
        ] {
            assert_eq!(classify(&line(message)), None, "{message}");
        }
    }

    #[test]
    fn scene_teardown_lines() {
        for message in [
            "Flushed 160 bytes of recycled effects.",
            "Flushed 55,680 bytes of recycled effects.",
            "NpcManager::ClearAgents() ReadyToCreateAgents = false",
        ] {
            assert_eq!(
                classify(&line(message)),
                Some(Event::SceneTornDown),
                "{message}"
            );
        }
        assert_eq!(
            classify(&line(
                "NpcManager::ClearAgents() ReadyToCreateAgents = true"
            )),
            None
        );
    }

    #[test]
    fn input_mapping_reset() {
        for message in [
            "InitMapping for all devices with bindings  and filter ",
            "InitMapping for all devices with bindings /Configs/EE.cfg/LotusWindows_KeyBindings and filter /EE/Types/Input/InputFilter",
            "InitMapping for all devices with bindings /Configs/EE.cfg/LotusWindows_KeyBindings and filter /Lotus/Interface/ProgressInputFilter",
        ] {
            assert_eq!(
                classify(&line(message)),
                Some(Event::InputMappingReset),
                "{message}"
            );
        }
    }

    #[test]
    fn console_opened() {
        assert_eq!(
            classify(&line(
                "UIConsoleTrigger::Open() /Layer1/Layer2/UIConsoleTrigger4"
            )),
            Some(Event::ConsoleOpened)
        );
        assert_eq!(
            classify(&line("      20 /Lotus/Types/Game/UIConsoleTrigger")),
            None
        );
    }

    #[test]
    fn purchase_dialog_hud_vis() {
        assert_eq!(
            classify(&line("ThemedDetailedPurchaseDialog.lua: DBG: HudVis 2")),
            Some(Event::PurchaseDialogHudVisibility { count: 2 })
        );
        assert_eq!(
            classify(&line("ThemedDetailedPurchaseDialog.lua: DBG: HudVis 1")),
            Some(Event::PurchaseDialogHudVisibility { count: 1 })
        );
        assert_eq!(classify(&line("HudRedux.lua: DBG: HudVis 1")), None);
    }

    #[test]
    fn inventory_committed() {
        assert_eq!(
            classify(&line("CommitInventoryChangesToDB")),
            Some(Event::InventoryCommitted)
        );
    }

    #[test]
    fn inventory_sync_lines() {
        for message in [
            "SyncInventoryFromDB",
            "OnInventoryResults completed in 49ms",
            "Hub.lua: Inventory sync done",
        ] {
            assert_eq!(
                classify(&line(message)),
                Some(Event::InventorySynced),
                "{message}"
            );
        }
        assert_eq!(
            classify(&line("OnInventoryResults, body size=2059896")),
            None
        );
    }

    #[test]
    fn window_focus() {
        assert_eq!(
            classify(&line("WM_ACTIVATEAPP 1")),
            Some(Event::WindowFocus { focused: true })
        );
        assert_eq!(
            classify(&line("WM_ACTIVATEAPP 0")),
            Some(Event::WindowFocus { focused: false })
        );
        assert_eq!(classify(&line("WM_ACTIVATEAPP")), None);
        assert_eq!(classify(&line("WM_ACTIVATEAPP 2")), None);
    }

    #[test]
    fn unrelated_line() {
        assert_eq!(classify(&line("System Up-Time: 6d 13h 54m 20s")), None);
    }

    #[test]
    fn event_label() {
        let logged_in = Event::LoggedIn {
            name: "TestTenno".to_owned(),
        };
        assert_eq!(logged_in.label(), "LoggedIn");
        let received = Event::SquadRewardInfoReceived {
            account_id: "5f0a1b2c3d4e5f6a7b8c9d0e".to_owned(),
        };
        assert_eq!(received.label(), "SquadRewardInfoReceived");
        assert_eq!(Event::InventorySynced.label(), "InventorySynced");
    }
}

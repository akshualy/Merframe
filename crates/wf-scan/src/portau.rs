use wf_mem::MemoryReader;

use crate::lua::record::{FieldResult, LuaRecord};
use crate::lua::{LuaTable, LuaValue};
use crate::shape::{GameScreen, GameScreenId, ScreenScript};

const MATCH: &str = "mMatch";
const BOARD: &str = "board";
const PLAYERS: &str = "players";
const HAND_FACE_DOWN: &str = "mOpponentHandFaceDown";
const STANDARD_BET_INDEX: u32 = 1;
const PLAYING: u32 = 1;
const CARDS: usize = 56;
const STANDARD_BET: u32 = 10_000;
const BOARD_SLOTS: usize = 13;

pub static PORTAU_MATCH: GameScreen<PortauMatch> = GameScreen {
    id: GameScreenId::PortauMatch,
    function: "IsCardPlacementAnimating",
    decode: portau,
};

struct PortauCore {
    board: LuaTable,
    players: LuaTable,
    deck: LuaTable,
    discard: LuaTable,
    your_turn: bool,
    state: u32,
}

struct PortauPlayer {
    hand: LuaTable,
    score: u32,
}

impl PortauPlayer {
    fn from_record(player: &LuaRecord<'_>) -> FieldResult<Self> {
        Ok(Self {
            hand: player.get("hand")?,
            score: player.get("score")?,
        })
    }
}

fn match_core<'a>(
    reader: &'a dyn MemoryReader,
    locals: &[LuaTable],
) -> FieldResult<(PortauCore, LuaRecord<'a>)> {
    let mut missing = BOARD;
    for local in locals {
        let record = local.record(reader);
        match PortauCore::from_record(&record) {
            Ok(core) => return Ok((core, record)),
            Err(name) if name != BOARD => missing = name,
            Err(_) => {}
        }
    }

    Err(missing)
}

impl PortauCore {
    fn from_record(core: &LuaRecord<'_>) -> FieldResult<Self> {
        Ok(Self {
            board: core.get(BOARD)?,
            players: core.get(PLAYERS)?,
            deck: core.get("deck")?,
            discard: core.get("discard")?,
            your_turn: core.get("myTurn")?,
            state: core.get("state")?,
        })
    }

    fn players(
        &self,
        reader: &dyn MemoryReader,
    ) -> FieldResult<(PortauPlayer, PortauPlayer, usize)> {
        let [you, opponent] = self.players.tables(reader)[..] else {
            return Err(PLAYERS);
        };

        let player = you.record(reader);
        let you = PortauPlayer::from_record(&player)?;
        let opponent = PortauPlayer::from_record(&opponent.record(reader))?;
        let drawn = player.get("cardsDrawn")?;
        Ok((you, opponent, drawn))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortauOutcome {
    Won,
    Lost,
    Tied,
}

impl PortauOutcome {
    fn from_text(text: &str) -> Option<Self> {
        match text {
            "WIN" => Some(Self::Won),
            "LOSS" => Some(Self::Lost),
            "TIE" => Some(Self::Tied),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortauMatch {
    pub board: [Option<u8>; BOARD_SLOTS],
    pub hand: Vec<u8>,
    pub opponent_hand: Option<Vec<u8>>,
    pub score: u32,
    pub opponent_score: u32,
    pub discard_pile: Vec<u8>,
    pub deck_size: usize,
    pub your_turn: bool,
    pub trades_this_turn: usize,
    pub playing: bool,
    pub outcome: Option<PortauOutcome>,
    pub bet: Option<u32>,
}

fn portau(script: &mut ScreenScript<'_>) -> FieldResult<Option<PortauMatch>> {
    let reader = script.reader;
    let (live, locals) = script.shared_local(MATCH)?;
    let (core, fields) = match_core(reader, &locals)?;
    let (you, opponent, drawn) = core.players(reader)?;

    let (Some(board), Some(hand), Some(opponent_hand), Some(discard_pile)) = (
        board(reader, core.board),
        cards(reader, you.hand),
        cards(reader, opponent.hand),
        cards(reader, core.discard),
    ) else {
        return Ok(None);
    };

    let opponent_cards = opponent_hand.len();
    let shown = script.partial(opponent_hand_shown(reader, &fields, &locals));
    let outcome = script.partial(fields.optional::<String>("outcome"));
    let game = PortauMatch {
        board,
        hand,
        opponent_hand: shown.then_some(opponent_hand),
        score: you.score,
        opponent_score: opponent.score,
        discard_pile,
        deck_size: core.deck.items(reader).len(),
        your_turn: core.your_turn,
        trades_this_turn: drawn,
        playing: core.state == PLAYING,
        outcome: outcome.as_deref().and_then(PortauOutcome::from_text),
        bet: script.partial(bet(reader, live)),
    };
    Ok(game.adds_up(opponent_cards).then_some(game))
}

impl PortauMatch {
    fn adds_up(&self, opponent_cards: usize) -> bool {
        let placed = self.board.iter().flatten().count();
        !self.playing
            || placed + self.hand.len() + opponent_cards + self.discard_pile.len() + self.deck_size
                == CARDS
    }
}

fn bet(reader: &dyn MemoryReader, live: LuaTable) -> FieldResult<Option<u32>> {
    let Some(wager) = live.record(reader).optional::<LuaTable>("mWager")? else {
        return Ok(None);
    };

    let index = wager.record(reader).optional::<u32>("index")?;
    Ok((index == Some(STANDARD_BET_INDEX)).then_some(STANDARD_BET))
}

fn card(value: LuaValue) -> Option<u8> {
    u8::try_from(value.whole()?)
        .ok()
        .filter(|id| (1..=CARDS).contains(&usize::from(*id)))
}

fn cards(reader: &dyn MemoryReader, table: LuaTable) -> Option<Vec<u8>> {
    table.items(reader).into_iter().map(card).collect()
}

fn board(reader: &dyn MemoryReader, table: LuaTable) -> Option<[Option<u8>; BOARD_SLOTS]> {
    let slots = table.items(reader);
    if slots.len() != BOARD_SLOTS {
        return None;
    }

    let mut board = [None; BOARD_SLOTS];
    for (slot, value) in board.iter_mut().zip(slots) {
        if !matches!(value, LuaValue::Number(number) if number < 0.0) {
            *slot = Some(card(value)?);
        }
    }

    Some(board)
}

fn opponent_hand_shown(
    reader: &dyn MemoryReader,
    core: &LuaRecord<'_>,
    locals: &[LuaTable],
) -> FieldResult<bool> {
    if core.get::<u32>("playMode")? != 1 {
        return Ok(false);
    }

    for local in locals {
        let settings = local.record(reader);
        let Ok(defaults) = settings.nested("mDefaults") else {
            continue;
        };

        if let Some(custom) = settings.optional::<LuaTable>("mCustom")?
            && let Some(hidden) = custom.record(reader).optional::<bool>(HAND_FACE_DOWN)?
        {
            return Ok(!hidden);
        }

        return Ok(!defaults.get::<bool>(HAND_FACE_DOWN)?);
    }

    Err("mDefaults")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::Heap;
    use crate::{ScreenReader, ScreenScriptShape};

    const EMPTY: f32 = -1.0;
    const BOARD_CARDS: [f32; BOARD_SLOTS] = [
        EMPTY, EMPTY, EMPTY, EMPTY, 5.0, EMPTY, EMPTY, EMPTY, EMPTY, EMPTY, EMPTY, 25.0, EMPTY,
    ];
    const HAND_CARDS: [f32; 4] = [1.0, 20.0, 53.0, 40.0];
    const OPPONENT_CARDS: [f32; 4] = [2.0, 3.0, 30.0, 54.0];
    const DISCARDED: [f32; 1] = [7.0];
    const DECK_LEFT: usize = 45;

    struct Table {
        play_mode: f32,
        deck_size: usize,
        face_down: bool,
        custom_face_down: Option<bool>,
        outcome: Option<&'static str>,
    }

    const TABLE: Table = Table {
        play_mode: 1.0,
        deck_size: DECK_LEFT,
        face_down: false,
        custom_face_down: None,
        outcome: None,
    };

    fn player(heap: &mut Heap, hand: &[f32], score: f32, drawn: f32) -> u64 {
        let hand = heap.number_list(hand);
        let fields = [
            heap.table_field("hand", hand),
            heap.number_field("score", score),
            heap.number_field("cardsDrawn", drawn),
        ];
        heap.table(&fields)
    }

    fn core(heap: &mut Heap, table: &Table) -> u64 {
        let board = heap.number_list(&BOARD_CARDS);
        let you = player(heap, &HAND_CARDS, 6.0, 1.0);
        let opponent = player(heap, &OPPONENT_CARDS, 4.0, 0.0);
        let players = heap.list(&[you, opponent]);
        let deck = heap.number_list(&vec![9.0; table.deck_size]);
        let discard = heap.number_list(&DISCARDED);
        let mut fields = vec![
            heap.table_field(BOARD, board),
            heap.table_field(PLAYERS, players),
            heap.table_field("deck", deck),
            heap.table_field("discard", discard),
            heap.number_field("state", if table.outcome.is_some() { 4.0 } else { 1.0 }),
            heap.flag_field("myTurn", true),
            heap.number_field("playMode", table.play_mode),
        ];

        if let Some(outcome) = table.outcome {
            fields.push(heap.text_field("outcome", outcome));
        }

        heap.table(&fields)
    }

    fn match_table(heap: &mut Heap, bet_placed: bool) -> u64 {
        let mut bet = vec![heap.flag_field("starting", false)];
        if bet_placed {
            bet.push(heap.number_field("index", 1.0));
        }

        let bet = heap.table(&bet);
        let fields = [heap.table_field("mWager", bet)];
        heap.table(&fields)
    }

    fn screen(heap: &mut Heap, game: u64, table: &Table) -> u64 {
        let core = core(heap, table);
        let defaults = [heap.flag_field(HAND_FACE_DOWN, table.face_down)];
        let defaults = heap.table(&defaults);
        let mut settings = vec![heap.table_field("mDefaults", defaults)];

        if let Some(face_down) = table.custom_face_down {
            let custom = [heap.flag_field(HAND_FACE_DOWN, face_down)];
            let custom = heap.table(&custom);
            settings.push(heap.table_field("mCustom", custom));
        }

        let settings = heap.table(&settings);
        let owner = heap.function_field(PORTAU_MATCH.function, &[game, core, settings]);
        heap.table(&[owner])
    }

    fn publish(heap: &mut Heap, game: u64) {
        let live = heap.table_field(MATCH, game);
        heap.shared.push(live);
    }

    fn open(table: &Table) -> ScreenReader {
        Heap::with_scripts(|heap| {
            let game = match_table(heap, table.outcome.is_none());
            publish(heap, game);
            vec![screen(heap, game, table)]
        })
        .screens()
    }

    #[test]
    fn running_match() {
        let mut board = [None; BOARD_SLOTS];
        board[4] = Some(5);
        board[11] = Some(25);
        assert_eq!(
            open(&TABLE).read(&PORTAU_MATCH),
            Some(PortauMatch {
                board,
                hand: vec![1, 20, 53, 40],
                opponent_hand: Some(vec![2, 3, 30, 54]),
                score: 6,
                opponent_score: 4,
                discard_pile: vec![7],
                deck_size: DECK_LEFT,
                your_turn: true,
                trades_this_turn: 1,
                playing: true,
                outcome: None,
                bet: Some(10_000),
            })
        );
    }

    #[test]
    fn outcome_of_a_finished_match() {
        let table = Table {
            outcome: Some("LOSS"),
            ..TABLE
        };
        let (game, shape) = open(&table).sample(&PORTAU_MATCH);
        let game = game.unwrap();
        assert_eq!(shape, ScreenScriptShape::Intact);
        assert_eq!(
            (game.playing, game.outcome, game.bet),
            (false, Some(PortauOutcome::Lost), None)
        );
    }

    #[test]
    fn hidden_hand_is_not_read() {
        for (play_mode, face_down, custom_face_down) in [
            (1.0, true, None),
            (1.0, false, Some(true)),
            (2.0, false, None),
        ] {
            let table = Table {
                play_mode,
                face_down,
                custom_face_down,
                ..TABLE
            };
            let game = open(&table).read(&PORTAU_MATCH).unwrap();
            assert_eq!(
                game.opponent_hand, None,
                "{play_mode} {face_down} {custom_face_down:?}"
            );
        }
    }

    #[test]
    fn cards_that_do_not_add_up_are_read_again() {
        let table = Table {
            deck_size: DECK_LEFT - 1,
            ..TABLE
        };
        assert_eq!(
            open(&table).sample(&PORTAU_MATCH),
            (None, ScreenScriptShape::Intact)
        );
    }

    #[test]
    fn previous_instance_after_a_replay() {
        let reader = Heap::with_scripts(|heap| {
            let emptied = Table {
                deck_size: 0,
                ..TABLE
            };
            let replaced = match_table(heap, true);
            let live = match_table(heap, true);
            publish(heap, live);
            let previous = screen(heap, replaced, &emptied);
            vec![previous, screen(heap, live, &TABLE)]
        })
        .screens();
        assert_eq!(reader.read(&PORTAU_MATCH).unwrap().deck_size, DECK_LEFT);
        assert_eq!(reader.shape(&PORTAU_MATCH), ScreenScriptShape::Intact);
    }

    #[test]
    fn closed_screen() {
        let reader = Heap::with_scripts(|heap| {
            let game = match_table(heap, true);
            vec![screen(heap, game, &TABLE)]
        })
        .screens();
        assert_eq!(
            reader.sample(&PORTAU_MATCH),
            (None, ScreenScriptShape::Changed(MATCH))
        );
    }
}

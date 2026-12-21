use wf_mem::MemoryReader;

use crate::lua::{LuaState, LuaTable, LuaValue};
use crate::shape::ScreenScript;

const MATCH_SCRIPT: &str = "IsCardPlacementAnimating";
const LIVE_MATCH: &str = "mMatch";
const BOARD: &str = "board";
const PLAYERS: &str = "players";
const DECK: &str = "deck";
const DISCARD: &str = "discard";
const CORE: [&str; 4] = [BOARD, PLAYERS, DECK, DISCARD];
const HAND: &str = "hand";
const SCORE: &str = "score";
const CARDS_DRAWN: &str = "cardsDrawn";
const STATE: &str = "state";
const YOUR_TURN: &str = "myTurn";
const PLAY_MODE: &str = "playMode";
const OUTCOME: &str = "outcome";
const BET: &str = "mWager";
const BET_INDEX: &str = "index";
const STANDARD_BET_INDEX: u32 = 1;
const DEFAULTS: &str = "mDefaults";
const CUSTOM: &str = "mCustom";
const HAND_FACE_DOWN: &str = "mOpponentHandFaceDown";
const PLAYING: u32 = 1;
const CARDS: usize = 56;
const STANDARD_BET: u32 = 10_000;
const BOARD_SLOTS: usize = 13;
pub const PORTAU_MATCH_SCRIPT: ScreenScript = ScreenScript {
    function: MATCH_SCRIPT,
    locals: &[&CORE],
    global: Some(LIVE_MATCH),
};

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PortauMatchLookups {
    shared: Option<LuaTable>,
    script: Option<LuaTable>,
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

impl PortauMatch {
    pub fn read<R: MemoryReader + ?Sized>(
        reader: &R,
        state: &LuaState,
        lookups: &mut PortauMatchLookups,
    ) -> Option<Self> {
        let (live, locals) = live_match(reader, state, lookups)?;
        let core = locals
            .iter()
            .copied()
            .find(|local| CORE.iter().all(|key| local.field(reader, key).is_some()))?;
        let [you, opponent] = core.field(reader, PLAYERS)?.table()?.tables(reader)[..] else {
            return None;
        };

        let opponent_hand = cards(reader, opponent, HAND)?;
        let opponent_cards = opponent_hand.len();
        let game = Self {
            board: board(reader, core)?,
            hand: cards(reader, you, HAND)?,
            opponent_hand: opponent_hand_shown(reader, core, &locals).then_some(opponent_hand),
            score: you.field(reader, SCORE)?.whole()?,
            opponent_score: opponent.field(reader, SCORE)?.whole()?,
            discard_pile: cards(reader, core, DISCARD)?,
            deck_size: core.field(reader, DECK)?.table()?.items(reader).len(),
            your_turn: core.field(reader, YOUR_TURN)?.boolean()?,
            trades_this_turn: usize::try_from(you.field(reader, CARDS_DRAWN)?.whole()?).ok()?,
            playing: core.field(reader, STATE)?.whole()? == PLAYING,
            outcome: core
                .text(reader, OUTCOME)
                .and_then(|outcome| PortauOutcome::from_text(&outcome)),
            bet: bet(reader, live),
        };
        game.adds_up(opponent_cards).then_some(game)
    }

    fn adds_up(&self, opponent_cards: usize) -> bool {
        let placed = self.board.iter().flatten().count();
        !self.playing
            || placed + self.hand.len() + opponent_cards + self.discard_pile.len() + self.deck_size
                == CARDS
    }
}

fn live_match<R: MemoryReader + ?Sized>(
    reader: &R,
    state: &LuaState,
    lookups: &mut PortauMatchLookups,
) -> Option<(LuaTable, Vec<LuaTable>)> {
    let live = state
        .cached_global_table(reader, LIVE_MATCH, &mut lookups.shared)?
        .field(reader, LIVE_MATCH)?
        .table()?;
    let holds_live = |script: LuaTable| {
        let locals = script.locals(reader);
        locals.contains(&live).then_some((live, locals))
    };

    let scripts = state.scripts(reader);
    let cached = lookups
        .script
        .filter(|script| scripts.contains(script))
        .and_then(holds_live);
    if cached.is_some() {
        return cached;
    }

    let (script, found) = scripts
        .into_iter()
        .filter(|script| script.field(reader, MATCH_SCRIPT).is_some())
        .find_map(|script| Some((script, holds_live(script)?)))?;
    lookups.script = Some(script);
    Some(found)
}

fn bet<R: MemoryReader + ?Sized>(reader: &R, live: LuaTable) -> Option<u32> {
    let index = live
        .field(reader, BET)?
        .table()?
        .field(reader, BET_INDEX)?
        .whole()?;
    (index == STANDARD_BET_INDEX).then_some(STANDARD_BET)
}

fn card(value: LuaValue) -> Option<u8> {
    u8::try_from(value.whole()?)
        .ok()
        .filter(|id| (1..=CARDS).contains(&usize::from(*id)))
}

fn cards<R: MemoryReader + ?Sized>(reader: &R, table: LuaTable, key: &str) -> Option<Vec<u8>> {
    table
        .field(reader, key)?
        .table()?
        .items(reader)
        .into_iter()
        .map(card)
        .collect()
}

fn board<R: MemoryReader + ?Sized>(
    reader: &R,
    core: LuaTable,
) -> Option<[Option<u8>; BOARD_SLOTS]> {
    let slots = core.field(reader, BOARD)?.table()?.items(reader);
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

fn opponent_hand_shown<R: MemoryReader + ?Sized>(
    reader: &R,
    core: LuaTable,
    locals: &[LuaTable],
) -> bool {
    locals
        .iter()
        .find_map(|local| {
            let defaults = local.field(reader, DEFAULTS)?.table()?;
            let custom = local
                .field(reader, CUSTOM)
                .and_then(LuaValue::table)
                .and_then(|custom| custom.field(reader, HAND_FACE_DOWN))
                .and_then(LuaValue::boolean);
            custom.or_else(|| defaults.field(reader, HAND_FACE_DOWN)?.boolean())
        })
        .is_some_and(|face_down| !face_down)
        && core.field(reader, PLAY_MODE).and_then(LuaValue::whole) == Some(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeReader;
    use crate::lua::tests::{Heap, located};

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
            heap.table_field(HAND, hand),
            heap.number_field(SCORE, score),
            heap.number_field(CARDS_DRAWN, drawn),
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
            heap.table_field(DECK, deck),
            heap.table_field(DISCARD, discard),
            heap.number_field(STATE, if table.outcome.is_some() { 4.0 } else { 1.0 }),
            heap.flag_field(YOUR_TURN, true),
            heap.number_field(PLAY_MODE, table.play_mode),
        ];
        if let Some(outcome) = table.outcome {
            fields.push(heap.text_field(OUTCOME, outcome));
        }

        heap.table(&fields)
    }

    fn match_table(heap: &mut Heap) -> u64 {
        let bet = [heap.number_field(BET_INDEX, 1.0)];
        let bet = heap.table(&bet);
        let fields = [heap.table_field(BET, bet)];
        heap.table(&fields)
    }

    fn screen(heap: &mut Heap, game: u64, table: &Table) -> u64 {
        let core = core(heap, table);
        let defaults = [heap.flag_field(HAND_FACE_DOWN, table.face_down)];
        let defaults = heap.table(&defaults);
        let mut settings = vec![heap.table_field(DEFAULTS, defaults)];
        if let Some(face_down) = table.custom_face_down {
            let custom = [heap.flag_field(HAND_FACE_DOWN, face_down)];
            let custom = heap.table(&custom);
            settings.push(heap.table_field(CUSTOM, custom));
        }

        let settings = heap.table(&settings);
        let owner = heap.function_field(MATCH_SCRIPT, &[game, core, settings]);
        heap.table(&[owner])
    }

    fn publish(heap: &mut Heap, game: u64) {
        let live = heap.table_field(LIVE_MATCH, game);
        heap.shared.push(live);
    }

    fn open(table: &Table) -> FakeReader {
        Heap::with_scripts(|heap| {
            let game = match_table(heap);
            publish(heap, game);
            vec![screen(heap, game, table)]
        })
    }

    fn read(reader: &FakeReader) -> Option<PortauMatch> {
        PortauMatch::read(reader, &located(reader), &mut PortauMatchLookups::default())
    }

    #[test]
    fn running_match() {
        let mut board = [None; BOARD_SLOTS];
        board[4] = Some(5);
        board[11] = Some(25);
        assert_eq!(
            read(&open(&TABLE)),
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
        let game = read(&open(&table)).unwrap();
        assert_eq!(
            (game.playing, game.outcome),
            (false, Some(PortauOutcome::Lost))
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
            let game = read(&open(&table)).unwrap();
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
        assert_eq!(read(&open(&table)), None);
    }

    #[test]
    fn previous_instance_after_a_replay() {
        let mut previous = 0;
        let reader = Heap::with_scripts(|heap| {
            let emptied = Table {
                deck_size: 0,
                ..TABLE
            };
            let replaced = match_table(heap);
            let live = match_table(heap);
            publish(heap, live);
            previous = screen(heap, replaced, &emptied);
            vec![previous, screen(heap, live, &TABLE)]
        });
        let lua = located(&reader);

        let mut lookups = PortauMatchLookups {
            shared: None,
            script: Some(LuaTable::at(previous)),
        };
        let game = PortauMatch::read(&reader, &lua, &mut lookups);
        assert_eq!(game.map(|game| game.deck_size), Some(DECK_LEFT));
        assert_eq!(lookups.script, Some(lua.scripts(&reader)[1]));
    }

    #[test]
    fn closed_screen() {
        let reader = Heap::with_scripts(|heap| {
            let game = match_table(heap);
            vec![screen(heap, game, &TABLE)]
        });
        assert_eq!(read(&reader), None);
    }
}

use crate::constraints::{afterstate_constraints, proven_afterstate};
use crate::features::encode;
use crate::net::{LOGIT_STEP, chance, logit};
use crate::rules::{ACTIONS, FIRST_JOKER_PLACEMENT, FIRST_TRADE, FULL_HAND_TRADE, State};

const LEVEL: u8 = 1;
const MAX_TRADES: u8 = 4;
const CONFINED_OPEN_SLOTS: i32 = 4;
const LOGIT_CAP: f32 = 16.0;
const EXACT_WIDTH: f64 = 1e-12;
/// Tie-breakers between moves with the same win change,
/// Fewer open slots, no single-card trade, bigger lead.
const OPEN_SLOT_COST: f64 = 9.313_225_746_154_785e-10;
const LEAD_BONUS: f64 = 3.552_713_678_800_501e-15;
const TRADE_COST: f64 = 1.455_191_522_836_685_2e-11;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Value {
    pub(crate) order: f64,
    pub(crate) win: f64,
    pub(crate) proven: bool,
}

pub(crate) type Values = [Option<Value>; ACTIONS];

/// A move that ends the turn is valued on the position right after it.
pub(crate) fn move_values(s: &State, trades: u8) -> Values {
    let mut values = [None; ACTIONS];
    let confined = s.open_slots() <= CONFINED_OPEN_SLOTS;
    for action in (0..FIRST_TRADE).chain([FULL_HAND_TRADE]) {
        if s.legal(action, LEVEL) {
            values[action] = Some(end_move(s, action, confined));
        }
    }

    if trades < MAX_TRADES {
        for (action, value) in values
            .iter_mut()
            .enumerate()
            .take(FULL_HAND_TRADE)
            .skip(FIRST_TRADE)
        {
            if s.legal(action, LEVEL) {
                *value = Some(trade(s, action, trades));
            }
        }
    }

    values
}

fn end_move(s: &State, action: usize, confined: bool) -> Value {
    let after = s.afterstate(action);
    let mut next = f64::from(proven_afterstate(&after));
    let mut proven = next >= 0.0;

    let constraints = confined.then(|| afterstate_constraints(s, action));
    if let Some((lo, hi)) = constraints
        && !proven
        && hi - lo <= EXACT_WIDTH
    {
        next = lo;
        proven = true;
    }

    if !proven {
        let raw = logit(&encode(&after)).clamp(-LOGIT_CAP, LOGIT_CAP);
        next = chance(f64::from((raw * LOGIT_STEP).round_ties_even()));
        if let Some((lo, hi)) = constraints {
            next = next.max(lo).min(hi);
        }
    }

    let open = f64::from(after.open_slots());
    let lead = f64::from(-after.lead());
    Value {
        order: (1.0 - next) - OPEN_SLOT_COST * (open + 1.0) + LEAD_BONUS * lead,
        win: 1.0 - next,
        proven,
    }
}

fn trade(s: &State, action: usize, trades: u8) -> Value {
    let (mut order, mut win, mut ways) = (0.0, 0.0, 0.0);
    let mut proven = true;
    for draw in s.draws(action) {
        let next = s.next_position(action, draw.cards);
        let values = move_values(&next, trades + 1);
        let Some(best) = first_best(values.iter().flatten().copied(), |value| value.order) else {
            continue;
        };

        let weight = f64::from(draw.ways);
        order += weight * best.order;
        win += weight * best.win;
        ways += weight;
        proven &= best.proven;
    }

    Value {
        order: order / ways - TRADE_COST,
        win: win / ways,
        proven,
    }
}

fn first_best<T: Copy>(items: impl IntoIterator<Item = T>, order: impl Fn(T) -> f64) -> Option<T> {
    items.into_iter().reduce(|best, item| {
        if order(item) > order(best) {
            item
        } else {
            best
        }
    })
}

pub(crate) fn best_move(s: &State, values: &Values) -> Option<(usize, Value)> {
    let order = |action: usize| values[action].map_or(-1.0, |value| value.order);
    let mut best = first_best(0..ACTIONS, order)?;
    let top = order(best);

    let placement = |action: usize| action >= FIRST_JOKER_PLACEMENT || s.board[action] == 0;
    let play = first_best((0..FIRST_TRADE).filter(|&action| placement(action)), order);
    if let Some(play) = play
        && order(play) >= top
    {
        best = play;
    }

    if order(FULL_HAND_TRADE) >= 0.0 && order(FULL_HAND_TRADE) >= top {
        best = FULL_HAND_TRADE;
    }

    values[best].map(|value| (best, value))
}

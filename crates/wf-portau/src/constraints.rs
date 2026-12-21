use crate::rules::{
    CLASSES, Counts, FULL, JOKER, SLOTS, State, UNPLAYABLE, as_f32, points_available, score, total,
};

fn outcome32(lead: i32) -> f32 {
    match lead.signum() {
        1 => 1.0,
        0 => 0.5,
        _ => 0.0,
    }
}

fn outcome(lead: i32) -> f64 {
    f64::from(outcome32(lead))
}

fn first_open_slot(empty: usize) -> usize {
    empty.trailing_zeros() as usize
}

fn last_open_slot(empty: usize) -> usize {
    empty.ilog2() as usize
}

fn holds(hand: &Counts, slot: usize) -> bool {
    hand[slot] > 0 || hand[JOKER] > 0
}

fn spare_joker(hand: &Counts, slot: usize) -> bool {
    hand[JOKER] > u8::from(hand[slot] == 0)
}

fn trade_source(s: &State, paid: i32) -> (&Counts, i32) {
    let left = total(&s.deck);
    if left >= paid {
        (&s.deck, left - paid + 1)
    } else {
        (
            &s.discard_pile,
            total(&s.discard_pile) + 2 * left + 2 - paid,
        )
    }
}

fn last_slot_odds(s: &State, slot: usize) -> impl Fn(i32) -> (i32, i32) {
    move |paid| {
        let (counts, cards) = trade_source(s, paid);
        (i32::from(counts[slot]) + i32::from(counts[JOKER]), cards)
    }
}

fn race(lead: i32, gain: i32, budget: i32, odds: impl Fn(i32) -> (i32, i32)) -> f64 {
    let mut chance = 0.0;
    let mut miss = 1.0;
    for paid in 1..=budget {
        let (hits, cards) = odds(paid);
        let hit = (f64::from(hits) / f64::from(cards)).min(1.0);
        chance += miss * hit * outcome(lead + gain - paid);
        miss *= 1.0 - hit;
    }

    outcome(lead - gain).max(chance)
}

/// Exact value at turn start for its player when the rules can decide it, otherwise -1.
/// It is computed in `f32` like the training data.
pub(crate) fn proven_value(s: &State) -> f32 {
    let mask = s.filled();
    let lead = s.lead();
    let open_slots = s.open_slots();

    if open_slots == 0 {
        return outcome32(lead);
    }

    if lead > points_available(mask) {
        return 1.0;
    }

    if -lead > points_available(mask) {
        return 0.0;
    }

    if open_slots == 1 {
        let slot = first_open_slot(FULL ^ mask);
        let gain = score(mask, slot);

        if holds(&s.hand, slot) {
            return outcome32(lead + gain);
        }

        if !holds(&s.opponent_hand, slot) {
            return -1.0;
        }

        let odds = last_slot_odds(s, slot);
        let mut chance = 0.0f32;
        let mut miss = 1.0f32;
        for paid in 1..=i32::from(s.points).min(4) {
            let (hits, cards) = odds(paid);
            let hit = (as_f32(hits) / as_f32(cards)).min(1.0);
            chance += miss * hit * outcome32(lead + gain - paid);
            miss *= 1.0 - hit;
        }

        return outcome32(lead - gain).max(chance);
    }

    if lead + 7 > 0
        && (0..SLOTS).any(|slot| {
            s.board[slot] == 0
                && holds(&s.hand, slot)
                && lead + score(mask, slot) > points_available(mask | (1 << slot))
        })
    {
        return 1.0;
    }

    -1.0
}

/// `proven_value` for an afterstate whose previous player still has to draw.
/// For exact definition, read the report. This just helps deciding which recommended move is
/// picked.
pub(crate) fn proven_afterstate(z: &State) -> f32 {
    let value = proven_value(z);
    if value < 0.0 || z.open_slots() != 1 {
        return value;
    }

    let draws = 4 - total(&z.opponent_hand);
    if draws == 0 {
        return value;
    }

    let mask = z.filled();
    let slot = first_open_slot(FULL ^ mask);
    let lead = z.lead();
    if holds(&z.hand, slot) || lead > points_available(mask) || -lead > points_available(mask) {
        return value;
    }

    if draws != 1 {
        return -1.0;
    }

    let mut previous = *z;
    previous.flip();
    previous.reshuffle();

    let cards = total(&previous.deck);
    if cards <= 0 {
        return -1.0;
    }

    let mut sum = 0.0f32;
    for class in 0..CLASSES {
        if previous.deck[class] == 0 {
            continue;
        }

        let mut next = previous;
        next.draw(0, class);
        next.flip();

        let value = proven_value(&next);
        if value < 0.0 {
            return -1.0;
        }

        sum = f32::from(previous.deck[class]).mul_add(value, sum);
    }

    sum / as_f32(cards)
}

pub(crate) fn constraints(s: &State) -> (f64, f64) {
    let mask = s.filled();
    let lead = s.lead();
    let open_slots = s.open_slots();
    let cap = points_available(mask);
    let mut lo = outcome(lead - cap);
    let mut hi = outcome(lead + cap);

    if open_slots == 1 {
        let slot = first_open_slot(FULL ^ mask);
        let gain = score(mask, slot);
        if holds(&s.hand, slot) {
            lo = outcome(lead + gain);
            hi = lo;
        } else if holds(&s.opponent_hand, slot) {
            lo = race(lead, gain, trade_budgets(s).0, last_slot_odds(s, slot));
            hi = lo;
        }
    } else if open_slots > 0 && lo < hi {
        for slot in 0..SLOTS {
            if s.board[slot] == 0 && holds(&s.hand, slot) {
                let rest = points_available(mask | (1 << slot));
                lo = lo.max(outcome(lead + score(mask, slot) - rest));
            }
        }
    }

    if lo + 1e-14 < hi {
        match open_slots {
            1 => confine_last_slot(s, &mut lo, &mut hi),
            2 => confine_two_slots(s, &mut lo, &mut hi),
            3 => confine_three_slots(s, &mut lo, &mut hi),
            _ => {}
        }
    }

    (lo, hi)
}

pub(crate) fn afterstate_constraints(s: &State, action: usize) -> (f64, f64) {
    let (mut lo, mut hi, mut weight) = (0.0, 0.0, 0.0);
    for draw in s.draws(action) {
        let (low, high) = constraints(&s.next_position(action, draw.cards));
        let chance = f64::from(draw.chance);
        lo += chance * low;
        hi += chance * high;
        weight += chance;
    }

    (lo / weight, hi / weight)
}

fn deck_race(lead: i32, gain: i32, budget: i32, cards: i32, live: i32) -> f64 {
    race(lead, gain, budget, |paid| (live, cards - paid + 1))
}

/// Best chance to win by discarding up to `budget` times for a card that fits one of
/// `slots`. A hit wins when its `needs` entry is above the points paid.
fn trade_for(s: &State, slots: [usize; 2], needs: [i32; 2], budget: i32) -> f64 {
    let held = needs
        .iter()
        .zip(slots)
        .map(|(&need, slot)| {
            if holds(&s.hand, slot) {
                outcome(need)
            } else {
                0.0
            }
        })
        .fold(0.0, f64::max);
    if held >= 1.0 {
        return 1.0;
    }

    let best = needs[0].max(needs[1]);
    let mut value = 0.0f64;
    for paid in (1..=budget).rev() {
        let (counts, cards) = trade_source(s, paid);
        let count = |class: usize, need: i32, test: fn(i32, i32) -> bool| {
            i32::from(counts[class]) * i32::from(test(need, paid))
        };
        let over = |need: i32, paid: i32| need > paid;
        let even = |need: i32, paid: i32| need == paid;

        let wins = (count(slots[0], needs[0], over)
            + count(slots[1], needs[1], over)
            + count(JOKER, best, over))
        .min(cards);
        let ties = (count(slots[0], needs[0], even)
            + count(slots[1], needs[1], even)
            + count(JOKER, best, even))
        .min(cards - wins);
        value = (f64::from(wins)
            + f64::from(ties) * value.max(0.5)
            + f64::from(cards - wins - ties) * value)
            / f64::from(cards);
    }

    held.max(value)
}

fn points_left(s: &State, rest: i32, slots: [usize; 2], net: [i32; 2]) -> i32 {
    slots
        .into_iter()
        .zip(net)
        .filter(|&(slot, _)| holds(&s.opponent_hand, slot))
        .fold(rest, |rest, (_, net)| rest.min(-net))
}

fn last_two_slots(s: &State) -> (usize, [usize; 2], [i32; 2], [i32; 2]) {
    let mask = s.filled();
    let empty = FULL ^ mask;
    let slots = [first_open_slot(empty), last_open_slot(empty)];
    let gains = slots.map(|slot| score(mask, slot));
    let rests = slots.map(|slot| points_available(mask | (1 << slot)));
    (mask, slots, gains, rests)
}

fn trade_budgets(s: &State) -> (i32, i32) {
    (
        i32::from(s.points).min(4 - total(&s.drawn)),
        i32::from(s.opponent_points).min(4),
    )
}

fn placement_constraints(
    (ahead, last): (i32, i32),
    opponent_trades: i32,
    cards: i32,
    live: i32,
    opponent_fills: bool,
    keeps_card: bool,
) -> (f64, f64) {
    let proven = outcome(ahead - last);
    if opponent_fills {
        return (proven, proven);
    }

    let hit = f64::from(live) / f64::from(cards);
    let success = if live > 0 {
        1.0 - deck_race(-ahead, last, opponent_trades, cards - 1, live - 1)
    } else {
        0.0
    };
    let miss = if live < cards {
        1.0 - deck_race(-ahead, last, opponent_trades, cards - 1, live)
    } else {
        0.0
    };
    let best = hit * success + (1.0 - hit) * miss;
    let worst = if keeps_card {
        best
    } else {
        hit * success + (1.0 - hit) * proven
    };
    (worst, best)
}

fn confine_two_slots(s: &State, lo: &mut f64, hi: &mut f64) {
    let (mask, [left, right], [ga, gb], [ra, rb]) = last_two_slots(s);
    let lead = s.lead();
    let (net_left, net_right) = (ga - ra, gb - rb);
    let (own, other) = trade_budgets(s);
    let cards = total(&s.deck);
    let kept = i32::from(s.hand[UNPLAYABLE])
        + i32::from(s.hand[left])
        + i32::from(s.hand[right])
        + i32::from(s.hand[JOKER]);
    let steal = kept < 4;

    let pass = points_left(
        s,
        points_available(mask),
        [left, right],
        [net_left, net_right],
    );
    let mut cap = outcome(lead + pass);
    if steal || (s.hand[UNPLAYABLE] == 4 && cards >= 4 + other) {
        let mut them = *s;
        them.flip();
        let possible = trade_for(
            &them,
            [left, right],
            [net_left - lead, net_right - lead],
            other,
        );
        cap = cap.min(1.0 - possible);
        if steal {
            *lo = lo.max(1.0 - possible.max(outcome(-lead - net_left.max(net_right))));
        }
    }

    if cards < own + other + 1 {
        return;
    }

    let mut upper = if steal || s.hand[UNPLAYABLE] == 4 {
        cap
    } else {
        0.0
    };
    if own > 0 {
        upper = upper.max(outcome(lead + pass - 1));
    }

    for (slot, other_slot, first, last) in [(left, right, ga, ra), (right, left, gb, rb)] {
        let live = i32::from(s.deck[other_slot]) + i32::from(s.deck[JOKER]);
        let they = holds(&s.opponent_hand, other_slot);
        let keep = s.hand[other_slot] > 0 || spare_joker(&s.hand, slot);

        if holds(&s.hand, slot) {
            let placed = (lead + first, last);
            let (worst, best) = placement_constraints(placed, other, cards, live, they, keep);
            upper = upper.max(best);
            *lo = lo.max(worst);
        }

        for cost in 1..=own {
            let ahead = lead + first - cost;
            let best = if they {
                outcome(ahead - last)
            } else {
                1.0 - deck_race(-ahead, last, other, cards - cost, (live - cost).max(0))
            };
            upper = upper.max(best);
        }
    }

    *hi = hi.min(upper);
}

fn confine_three_slots(s: &State, lo: &mut f64, hi: &mut f64) {
    let mask = s.filled();
    let lead = s.lead();
    let missing = FULL ^ mask;
    let mut pass = points_available(mask);
    let mut upper = i32::MIN;
    let cards = total(&s.deck);

    for slot in (0..SLOTS).filter(|&slot| missing & (1 << slot) != 0) {
        let gain = score(mask, slot);
        let rest = missing ^ (1 << slot);
        let (left, right) = (first_open_slot(rest), last_open_slot(rest));
        let next = mask | (1 << slot);
        let net_left = score(next, left) - points_available(next | (1 << left));
        let net_right = score(next, right) - points_available(next | (1 << right));
        let security = -net_left.max(net_right).abs();

        let can = holds(&s.hand, slot);
        let fills_both =
            |hand: &Counts| spare_joker(hand, slot) || (hand[left] > 0 && hand[right] > 0);
        let both = fills_both(&s.hand);
        let they_both = fills_both(&s.opponent_hand);

        if can {
            let ordinary = outcome(lead + gain - points_available(next));
            let strong = outcome(lead + gain + security);
            let hits = i32::from(s.deck[JOKER])
                + i32::from(s.deck[right]) * i32::from(s.hand[left] > 0)
                + i32::from(s.deck[left]) * i32::from(s.hand[right] > 0);
            let chance = if both {
                1.0
            } else if cards > 0 {
                f64::from(hits) / f64::from(cards)
            } else {
                0.0
            };
            *lo = lo.max(ordinary + chance * (strong - ordinary));
        }

        if holds(&s.opponent_hand, slot) {
            pass = pass.min(
                -gain
                    + if they_both {
                        -security
                    } else {
                        points_available(next)
                    },
            );
        }

        let after = points_left(
            s,
            points_available(next),
            [left, right],
            [net_left, net_right],
        );
        upper = upper.max(gain + after - i32::from(!can));
    }

    *hi = hi.min(outcome(lead + pass.max(upper)));
}

/// Narrows the interval with one slot open where both players have to discard to draw a card for
/// it.
fn confine_last_slot(s: &State, lo: &mut f64, hi: &mut f64) {
    let mask = s.filled();
    let slot = first_open_slot(FULL ^ mask);
    if holds(&s.hand, slot) || holds(&s.opponent_hand, slot) {
        return;
    }

    let (mine, other) = trade_budgets(s);
    let left = total(&s.deck);
    if left < mine + other + 4 {
        return;
    }

    let live = i32::from(s.deck[slot]) + i32::from(s.deck[JOKER]);
    let steals = left - live - i32::from(s.deck[UNPLAYABLE]);
    let lead = s.lead();
    let gain = score(mask, slot);
    let held = s.hand[UNPLAYABLE] < 4;
    let drawn = total(&s.drawn);
    let protected = drawn > i32::from(s.drawn[UNPLAYABLE]) || mine < 4 - drawn;

    let (mut ideal, mut policy) = (0.0, 0.0);
    for paid in (0..=mine).rev() {
        let cards = left - paid;
        let stop = 1.0 - deck_race(paid - lead, gain, other, cards, cards.min(live));
        let guarantee = outcome(lead - paid - gain);
        if paid == mine {
            ideal = stop;
            policy = if held && protected { stop } else { guarantee };
        } else {
            let hit = cards.min(live);
            let gain_steal = (cards - hit).min(steals);
            let win = outcome(lead - paid - 1 + gain);
            let pay = (f64::from(hit) * win
                + f64::from(gain_steal) * ideal
                + f64::from(cards - hit - gain_steal) * policy)
                / f64::from(cards);
            policy = (if held { stop } else { guarantee }).max(pay);
            ideal = stop
                .max((f64::from(hit) * win + f64::from(cards - hit) * ideal) / f64::from(cards));
        }
    }

    let low = lo.max(policy);
    let high = hi.min(ideal);
    *lo = low;
    *hi = low.max(high);
}

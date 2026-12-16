use crate::rules::{
    Counts, JOKER, SLOTS, State, UNPLAYABLE, as_i32, points, points_available, total,
};

pub(crate) const FEATURES: usize = 768;
pub(crate) const GLOBAL_CHANNELS: usize = 144;
pub(crate) const SLOT_CHANNELS: usize = 48;

/// The byte layout `encode` writes, where the weight file has the hash, so a changed layout needs
/// retrained weights and a new name.
pub(crate) const ENCODER: &[u8] = b"portau-features/structure+pending(140,143)/768/v1";

fn ratio(value: i32, scale: i32) -> i32 {
    ((64 * value + scale / 2) / scale).min(255)
}

fn byte(value: i32) -> u8 {
    u8::try_from(value.clamp(0, 255)).unwrap_or(0)
}

fn flag(on: bool) -> i32 {
    if on { 64 } else { 0 }
}

fn gain(mask: usize, slot: usize) -> i32 {
    if mask & (1 << slot) == 0 {
        i32::from(points(mask, slot))
    } else {
        0
    }
}

fn score_group(gain: i32) -> usize {
    match gain {
        2 => 0,
        4 => 1,
        7 => 2,
        _ => 3,
    }
}

fn count(hand: &Counts, slot: usize) -> i32 {
    i32::from(hand[slot])
}

#[derive(Default)]
struct Summary {
    alive: [i32; 4],
    supply: [i32; 4],
    own: [i32; 4],
    theirs: [i32; 4],
    shared: [i32; 4],
    pairs: [i32; 4],
    out: [i32; 4],
    free: [i32; 4],
    hands: [i32; 2],
    steals: [i32; 2],
    distinct: [i32; 2],
    top: [i32; 2],
    threat: [i32; 2],
    best: i32,
}

impl Summary {
    fn tally(&mut self, group: usize, (a, b): (i32, i32), supply: i32, out: i32) {
        self.alive[group] += 1;
        self.supply[group] += supply;
        self.out[group] += out;
        self.own[group] += i32::from(a > 0);
        self.theirs[group] += i32::from(b > 0);
        self.shared[group] += i32::from(a > 0 && b > 0);
        self.pairs[group] += i32::from(a > 1) + i32::from(b > 1);
        self.free[group] += i32::from(a == 0 && b == 0);
    }
}

pub(crate) fn encode(s: &State) -> [u8; FEATURES] {
    let mut g = [0u8; FEATURES];
    let mask = s.filled();
    let open_slots = s.open_slots();

    let mut sum = Summary {
        threat: [-8, -8],
        ..Summary::default()
    };
    for slot in (0..SLOTS).filter(|&slot| s.board[slot] != 1) {
        let local = slot_features(s, mask, slot, &mut sum);
        g[GLOBAL_CHANNELS + SLOT_CHANNELS * slot..GLOBAL_CHANNELS + SLOT_CHANNELS * (slot + 1)]
            .copy_from_slice(&local);
    }

    let open_index = usize::try_from(open_slots).unwrap_or(0);
    let mut put = |at: usize, value: i32| g[at] = byte(value);
    put(open_index, 64);
    put(14, ratio(open_slots, 13));
    put(15, ratio(sum.best, 7));
    put(16, ratio(total(&s.deck), 48));
    put(17, ratio(total(&s.discard_pile), 48));
    put(18, ratio(count(&s.deck, UNPLAYABLE), 48));
    put(19, ratio(count(&s.discard_pile, UNPLAYABLE), 48));
    put(20, count(&s.deck, JOKER) * 16);
    put(21, count(&s.discard_pile, JOKER) * 16);
    put(22, sum.alive[3] * 16);
    put(23, ratio(points_available(mask), 56));

    for (side, hand) in [&s.hand, &s.opponent_hand].into_iter().enumerate() {
        let at = 24 + 12 * side;
        let top = sum.top[side];
        put(at, count(hand, UNPLAYABLE) * 16);
        put(at + 1, count(hand, JOKER) * 16);
        put(at + 2, ratio(top, 7));
        put(
            at + 3,
            ratio(if hand[JOKER] > 0 { sum.best } else { top }, 7),
        );
        put(at + 4, sum.hands[side] * 16);
        put(at + 5, sum.distinct[side] * 16);
        put(at + 6, sum.steals[side] * 16);
        put(at + 7, (sum.hands[side] - sum.distinct[side]) * 16);
        put(at + 8, (sum.threat[side] + 8) * 4);
        put(at + 9, flag(hand[UNPLAYABLE] == 4));
        put(at + 10, flag(hand[JOKER] > 0));
        put(at + 11, flag(sum.distinct[side] == open_slots));
    }

    for group in 0..4 {
        let at = 48 + 8 * group;
        put(at, ratio(sum.alive[group], 8));
        put(at + 1, ratio(sum.supply[group], 24));
        put(at + 2, ratio(sum.out[group], 16));
        put(at + 3, sum.own[group] * 16);
        put(at + 4, sum.theirs[group] * 16);
        put(at + 5, sum.shared[group] * 16);
        put(at + 6, sum.pairs[group] * 16);
        put(at + 7, ratio(sum.free[group], 8));
    }

    let lead = s.lead();
    let mine = i32::from(s.points).min(4);
    let theirs = i32::from(s.opponent_points).min(4);
    put(
        usize::try_from(104 + lead.clamp(-24, 24)).unwrap_or(104),
        64,
    );
    put(usize::try_from(129 + mine).unwrap_or(129), 64);
    put(usize::try_from(134 + theirs).unwrap_or(134), 64);
    put(139, (64 + 2 * lead).clamp(0, 127));
    put(141, mine * 16);
    put(142, theirs * 16);

    let pending = 4 - total(&s.opponent_hand);
    put(140, flag(pending == 1));
    put(143, flag(pending == 4));
    g
}

fn slot_features(s: &State, mask: usize, slot: usize, sum: &mut Summary) -> [u8; SLOT_CHANNELS] {
    let mut f = [0u8; SLOT_CHANNELS];
    let mut put = |at: usize, value: i32| f[at] = byte(value);
    let now = gain(mask, slot);
    let group = score_group(now);
    let (a, b) = (count(&s.hand, slot), count(&s.opponent_hand, slot));

    sum.tally(
        group,
        (a, b),
        count(&s.deck, slot),
        count(&s.discard_pile, slot),
    );
    sum.best = sum.best.max(now);

    put(0, 64);
    put(1 + group, 64);
    put(5, a * 16);
    put(6, b * 16);
    put(7, count(&s.deck, slot) * 16);
    put(8, count(&s.discard_pile, slot) * 16);
    put(9, flag(a > 0));
    put(10, flag(b > 0));
    put(11, flag(a > 0 && b > 0));
    put(12, flag(a == 0 && b == 0));
    put(13, flag(a > 0 || (group < 3 && s.hand[JOKER] > 0)));
    put(14, flag(b > 0 || (group < 3 && s.opponent_hand[JOKER] > 0)));
    put(15, ratio(now, 7));

    if group == 3 {
        sum.steals[0] += i32::from(a > 0);
        sum.steals[1] += i32::from(b > 0);
        return f;
    }

    sum.hands[0] += a;
    sum.hands[1] += b;
    sum.distinct[0] += i32::from(a > 0);
    sum.distinct[1] += i32::from(b > 0);
    sum.top[0] = sum.top[0].max(if a > 0 { now } else { 0 });
    sum.top[1] = sum.top[1].max(if b > 0 { now } else { 0 });

    placement_features(s, mask, slot, now, (a, b), sum, &mut f);
    f
}

fn placement_features(
    s: &State,
    mask: usize,
    slot: usize,
    now: i32,
    (a, b): (i32, i32),
    sum: &mut Summary,
    f: &mut [u8; SLOT_CHANNELS],
) {
    let mut put = |at: usize, value: i32| f[at] = byte(value);
    let (lo, hi) = neighbours(mask, slot);
    let at = as_i32(slot);
    let run = hi - lo - 1;
    let to_left = if lo < 0 { 14 } else { at - lo };
    let to_right = if hi > 12 { 14 } else { hi - at };
    let (close, far) = (to_left.min(to_right), to_left.max(to_right));
    put(16, ratio(run, 13));
    put(17, ratio(close, 13));
    put(18, if far == 14 { 0 } else { ratio(far, 13) });
    put(19, (run & 1) * 64);
    put(usize::try_from(19 + run.min(4)).unwrap_or(19), 64);

    let after = mask | (1 << slot);
    let others = opportunities(s, mask, after, slot, lo, hi);
    let reply_a = [others.mine, others.highest][usize::from(s.hand[JOKER] > 0)];
    let reply_b = [others.theirs, others.highest][usize::from(s.opponent_hand[JOKER] > 0)];

    if a > 0 || s.hand[JOKER] > 0 {
        sum.threat[0] = sum.threat[0].max(now - reply_b);
    }

    if b > 0 || s.opponent_hand[JOKER] > 0 {
        sum.threat[1] = sum.threat[1].max(now - reply_a);
    }

    put(24, ratio(others.mine, 7));
    put(25, ratio(others.theirs, 7));
    put(26, ratio(others.deck, 7));
    put(27, ratio(others.highest, 7));
    put(28, ratio(reply_a, 7));
    put(29, ratio(reply_b, 7));
    put(30, ratio(others.supply7, 16));
    put(31, ratio(others.sevens, 6));
    for (at, value) in (32..).zip(others.changes) {
        put(at, value * 32);
    }

    put(36, others.same[0] * 16);
    put(37, others.same[1] * 16);
    put(38, others.near[0] * 32);
    put(39, others.near[1] * 32);
    put(40, others.far[0] * 32);
    put(41, others.far[1] * 32);
    put(42, ratio(points_available(after), 56));

    let (edge_a, edge_b) = (ratio(now + 7 - reply_b, 14), ratio(now + 7 - reply_a, 14));
    put(43, edge_a);
    put(44, edge_b);
    put(45, edge_a * i32::from(a > 0));
    put(46, edge_b * i32::from(b > 0));
    put(
        47,
        ratio(points_available(mask) - points_available(after), 14),
    );
}

fn neighbours(mask: usize, slot: usize) -> (i32, i32) {
    let left = mask & ((1 << slot) - 1);
    let right = mask >> (slot + 1);
    let lo = if left == 0 {
        -1
    } else {
        left.ilog2().cast_signed()
    };
    let hi = if right == 0 {
        13
    } else {
        as_i32(slot) + right.trailing_zeros().cast_signed() + 1
    };
    (lo, hi)
}

#[derive(Default)]
struct Opportunities {
    mine: i32,
    theirs: i32,
    deck: i32,
    highest: i32,
    supply7: i32,
    sevens: i32,
    changes: [i32; 4],
    same: [i32; 2],
    near: [i32; 2],
    far: [i32; 2],
}

fn opportunities(
    s: &State,
    mask: usize,
    after: usize,
    slot: usize,
    lo: i32,
    hi: i32,
) -> Opportunities {
    let mut r = Opportunities::default();
    for k in (0..SLOTS).filter(|&k| after & (1 << k) == 0) {
        let post = gain(after, k);
        let (have_a, have_b) = (s.hand[k] > 0, s.opponent_hand[k] > 0);
        r.mine = r.mine.max(if have_a { post } else { 0 });
        r.theirs = r.theirs.max(if have_b { post } else { 0 });
        r.deck = r.deck.max(if s.deck[k] > 0 { post } else { 0 });
        r.highest = r.highest.max(post);

        let seven = post == 7;
        let old = gain(mask, k) == 7;
        r.supply7 += i32::from(seven) * count(&s.deck, k);
        r.sevens += i32::from(seven);
        r.changes[0] += i32::from(have_a && seven && !old);
        r.changes[1] += i32::from(have_b && seven && !old);
        r.changes[2] += i32::from(have_a && !seven && old);
        r.changes[3] += i32::from(have_b && !seven && old);

        let at = as_i32(k);
        if lo < at && at < hi {
            let distance = at.abs_diff(as_i32(slot));
            for (side, have) in [have_a, have_b].into_iter().enumerate() {
                r.same[side] += i32::from(have);
                r.near[side] += i32::from(have && distance == 1);
                r.far[side] += i32::from(have && distance == 2);
            }
        }
    }

    r
}

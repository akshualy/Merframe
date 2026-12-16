use crate::card::PORTAU_SLOTS;

pub(crate) const SLOTS: usize = PORTAU_SLOTS;
pub(crate) const JOKER: usize = 13;
pub(crate) const UNPLAYABLE: usize = 14;
pub(crate) const CLASSES: usize = 15;
pub(crate) const FULL: usize = (1 << SLOTS) - 1;
pub(crate) const ACTIONS: usize = 42;
pub(crate) const FIRST_JOKER_PLACEMENT: usize = 13;
pub(crate) const FIRST_TRADE: usize = 26;
pub(crate) const FULL_HAND_TRADE: usize = 41;

pub(crate) type Counts = [u8; CLASSES];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct State {
    pub(crate) board: [u8; SLOTS],
    pub(crate) hand: Counts,
    pub(crate) opponent_hand: Counts,
    pub(crate) deck: Counts,
    pub(crate) discard_pile: Counts,
    pub(crate) points: u8,
    pub(crate) opponent_points: u8,
    pub(crate) drawn: Counts,
    pub(crate) trades: u8,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Draw {
    pub(crate) cards: usize,
    pub(crate) ways: f32,
    pub(crate) chance: f32,
}

pub(crate) fn total(counts: &Counts) -> i32 {
    counts.iter().map(|&n| i32::from(n)).sum()
}

pub(crate) fn as_f32(value: i32) -> f32 {
    i16::try_from(value).map_or(f32::NAN, f32::from)
}

pub(crate) fn as_i32(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

pub(crate) const fn points(mask: usize, slot: usize) -> u8 {
    let low = mask & ((1 << slot) - 1);
    let high = mask >> (slot + 1);
    if low == 0 || high == 0 {
        2
    } else if slot - low.ilog2() as usize == high.trailing_zeros() as usize + 1 {
        7
    } else {
        4
    }
}

pub(crate) fn score(mask: usize, slot: usize) -> i32 {
    i32::from(points(mask, slot))
}

const fn points_available_table() -> [u8; FULL + 1] {
    let mut bound = [0u8; FULL + 1];
    let mut mask = FULL;
    while mask > 0 {
        mask -= 1;
        let mut slot = 0;
        while slot < SLOTS {
            if mask & (1 << slot) == 0 {
                let gain = points(mask, slot) + bound[mask | (1 << slot)];
                if gain > bound[mask] {
                    bound[mask] = gain;
                }
            }

            slot += 1;
        }
    }

    bound
}

pub(crate) static POINTS_AVAILABLE: [u8; FULL + 1] = points_available_table();

pub(crate) fn points_available(mask: usize) -> i32 {
    i32::from(POINTS_AVAILABLE[mask])
}

impl State {
    pub(crate) fn filled(&self) -> usize {
        (0..SLOTS)
            .filter(|&slot| self.board[slot] > 0)
            .fold(0, |mask, slot| mask | (1 << slot))
    }

    pub(crate) fn open_slots(&self) -> i32 {
        as_i32(SLOTS) - self.filled().count_ones().cast_signed()
    }

    pub(crate) fn lead(&self) -> i32 {
        i32::from(self.points) - i32::from(self.opponent_points)
    }

    fn playable(&self) -> bool {
        self.hand[UNPLAYABLE] < 4
    }

    pub(crate) fn legal(&self, action: usize, level: u8) -> bool {
        match action {
            0..FIRST_JOKER_PLACEMENT => self.hand[action] > 0 && self.board[action] != 1,
            FIRST_JOKER_PLACEMENT..FIRST_TRADE => {
                self.hand[JOKER] > 0 && self.board[action - FIRST_JOKER_PLACEMENT] == 0
            }
            FIRST_TRADE..FULL_HAND_TRADE => {
                let class = action - FIRST_TRADE;
                self.points > 0
                    && self.hand[class] > self.drawn[class]
                    && (!self.playable() || self.trades < level)
            }
            FULL_HAND_TRADE => !self.playable(),
            _ => false,
        }
    }

    pub(crate) fn flip(&mut self) {
        std::mem::swap(&mut self.points, &mut self.opponent_points);
        std::mem::swap(&mut self.hand, &mut self.opponent_hand);
        self.drawn = [0; CLASSES];
        self.trades = 0;
    }

    pub(crate) fn reshuffle(&mut self) {
        if total(&self.deck) == 0 {
            self.deck = self.discard_pile;
            self.discard_pile = [0; CLASSES];
        }
    }

    pub(crate) fn apply(&mut self, action: usize) -> usize {
        if action < FIRST_TRADE {
            let slot = action % SLOTS;
            let steal = self.board[slot] == 2;

            if !steal {
                self.points += points(self.filled(), slot);
            }

            if action >= FIRST_JOKER_PLACEMENT {
                self.hand[JOKER] -= 1;
                self.board[slot] = 2;
            } else {
                self.hand[slot] -= 1;
                self.board[slot] = 1;
                for counts in [
                    &mut self.hand,
                    &mut self.opponent_hand,
                    &mut self.deck,
                    &mut self.discard_pile,
                ] {
                    counts[UNPLAYABLE] += counts[slot];
                    counts[slot] = 0;
                }

                if steal {
                    self.hand[JOKER] += 1;
                }
            }

            return usize::from(!steal && self.open_slots() > 0);
        }

        if action == FULL_HAND_TRADE {
            self.hand[UNPLAYABLE] = 0;
            self.discard_pile[UNPLAYABLE] += 4;
            return 4;
        }

        let class = action - FIRST_TRADE;
        self.trades += u8::from(self.playable());
        self.points -= 1;
        self.hand[class] -= 1;
        self.discard_pile[class] += 1;
        1
    }

    pub(crate) fn draw(&mut self, action: usize, class: usize) {
        self.deck[class] -= 1;
        self.hand[class] += 1;
        if (FIRST_TRADE..FULL_HAND_TRADE).contains(&action) {
            self.drawn[class] += 1;
        }
    }

    pub(crate) fn next_position(&self, action: usize, cards: usize) -> State {
        let mut next = *self;
        for draw in 0..next.apply(action) {
            next.reshuffle();
            next.draw(action, (cards >> (4 * draw)) & 15);
        }

        if ends_turn(action) {
            next.flip();
        }

        next
    }

    pub(crate) fn afterstate(&self, action: usize) -> State {
        let mut next = *self;
        next.apply(action);
        next.flip();
        next
    }

    pub(crate) fn draws(&self, action: usize) -> Vec<Draw> {
        if action == FULL_HAND_TRADE {
            return self.full_hand_draws();
        }

        let slot = action % SLOTS;
        if action < FIRST_TRADE
            && ((action < SLOTS && self.board[slot] == 2)
                || (self.open_slots() == 1 && self.board[slot] == 0))
        {
            return vec![Draw {
                cards: 0xffff,
                ways: 1.0,
                chance: 1.0,
            }];
        }

        let trade = !ends_turn(action);
        let reshuffle = total(&self.deck) == 0;
        let counts = if reshuffle {
            &self.discard_pile
        } else {
            &self.deck
        };

        let mut all = 0;
        let mut draws = Vec::new();
        for (class, &count) in counts.iter().enumerate() {
            let traded = reshuffle && trade && action - FIRST_TRADE == class;
            let count = i32::from(count) + i32::from(traded);
            all += count;
            if count > 0 {
                let card = if action == class && action < SLOTS {
                    UNPLAYABLE
                } else {
                    class
                };
                draws.push(Draw {
                    cards: 0xfff0 | card,
                    ways: as_f32(count),
                    chance: 0.0,
                });
            }
        }

        for draw in &mut draws {
            draw.chance = draw.ways / as_f32(all);
        }

        draws
    }

    fn full_hand_draws(&self) -> Vec<Draw> {
        let left = total(&self.deck);
        let reshuffle = left < 4;
        let take = usize::try_from(if reshuffle { 4 - left } else { 4 }).unwrap_or(0);
        let mut counts = if reshuffle {
            self.discard_pile
        } else {
            self.deck
        };

        let mut known = 0;
        let mut shift = 0;
        if reshuffle {
            counts[UNPLAYABLE] += 4;
            for (class, &count) in self.deck.iter().enumerate() {
                for _ in 0..count {
                    known |= class << shift;
                    shift += 4;
                }
            }
        }

        let share = 1.0 / binomial(as_f32(total(&counts)), take);
        let mut draws = Vec::new();
        let mut picked = [15usize; 4];
        let mut weight = [1.0f32; 5];
        multisets(
            &counts,
            take,
            0,
            &mut picked,
            &mut weight,
            &mut |picked, weight| {
                let code = picked
                    .iter()
                    .enumerate()
                    .fold(0, |code, (i, &class)| code | (class << (4 * i)));
                draws.push(Draw {
                    cards: (known | (code << shift)) & 0xffff,
                    ways: weight,
                    chance: weight * share,
                });
            },
        );
        draws
    }
}

fn binomial(n: f32, k: usize) -> f32 {
    let k = as_i32(k);
    (0..k).fold(1.0, |product, i| product * (n - as_f32(i))) / as_f32((1..=k).product())
}

fn multisets(
    counts: &Counts,
    take: usize,
    depth: usize,
    picked: &mut [usize; 4],
    weight: &mut [f32; 5],
    emit: &mut impl FnMut(&[usize; 4], f32),
) {
    if depth == 4 {
        emit(picked, weight[4]);
        return;
    }

    if depth >= take {
        weight[depth + 1] = weight[depth];
        multisets(counts, take, depth + 1, picked, weight, emit);
        return;
    }

    let first = if depth == 0 { 0 } else { picked[depth - 1] };
    for class in first..CLASSES {
        let repeats = picked[..depth].iter().filter(|&&k| k == class).count();
        let available = usize::from(counts[class]);
        if available <= repeats {
            continue;
        }

        let start = depth - repeats;
        let base = weight[start];
        picked[depth] = class;
        weight[depth + 1] = base * binomial(f32::from(counts[class]), repeats + 1);
        multisets(counts, take, depth + 1, picked, weight, emit);
    }

    picked[depth] = 15;
}

pub(crate) fn ends_turn(action: usize) -> bool {
    action < FIRST_TRADE || action == FULL_HAND_TRADE
}

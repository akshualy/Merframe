use serde::Serialize;

use crate::card::{PortauCard, PortauRank};
use crate::decide::{best_move, move_values};
use crate::position::{PortauPosition, card_class};
use crate::rules::{FIRST_JOKER_PLACEMENT, FIRST_TRADE, FULL_HAND_TRADE, SLOTS, State, points};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PortauMove {
    Play {
        card: PortauCard,
        slot: PortauRank,
        points: u8,
    },
    Steal {
        card: PortauRank,
    },
    Trade {
        card: PortauCard,
    },
    FullHandTrade,
}

impl PortauMove {
    pub fn card(self) -> Option<PortauCard> {
        match self {
            Self::Play { card, .. } | Self::Trade { card } => Some(card),
            Self::Steal { card } => Some(PortauCard::Rank(card)),
            Self::FullHandTrade => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct PortauAdvice {
    pub best: PortauMove,
    pub win_chance: f64,
    pub proven: bool,
}

pub fn portau_advice(position: &PortauPosition) -> Option<PortauAdvice> {
    let state = position.state()?;
    let values = move_values(&state, 0);
    let (action, value) = best_move(&state, &values)?;
    Some(PortauAdvice {
        best: portau_move(position, &state, action)?,
        win_chance: value.win.clamp(0.0, 1.0),
        proven: value.proven,
    })
}

fn portau_move(position: &PortauPosition, s: &State, action: usize) -> Option<PortauMove> {
    let slot = action % SLOTS;
    let rank = PortauRank::ALL[slot];
    let play = |card| PortauMove::Play {
        card,
        slot: rank,
        points: points(s.filled(), slot),
    };
    Some(match action {
        0..FIRST_JOKER_PLACEMENT if s.board[slot] == 2 => PortauMove::Steal { card: rank },
        0..FIRST_JOKER_PLACEMENT => play(PortauCard::Rank(rank)),
        FIRST_JOKER_PLACEMENT..FIRST_TRADE => play(PortauCard::Joker),
        FULL_HAND_TRADE => PortauMove::FullHandTrade,
        _ => {
            let traded = action - FIRST_TRADE;
            let card = position
                .kept()
                .iter()
                .copied()
                .find(|&card| card_class(card, &s.board) == traded)?;
            PortauMove::Trade { card }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::position;
    use crate::rules::UNPLAYABLE;

    fn advice(position: &PortauPosition) -> PortauAdvice {
        portau_advice(position).expect("a move")
    }

    fn play(rank: PortauRank, points: u8) -> PortauMove {
        PortauMove::Play {
            card: PortauCard::Rank(rank),
            slot: rank,
            points,
        }
    }

    fn proven_win(advice: &PortauAdvice) -> bool {
        advice.proven && advice.win_chance >= 1.0
    }

    #[test]
    fn proven_win_is_played() {
        let two_slots = |score| advice(&position("ccccccccccc..", "K 2 3 4", "Q 5 6 7", score, ""));
        let ahead = two_slots((16, 10));
        assert!(proven_win(&ahead) && matches!(ahead.best, PortauMove::Play { .. }));
        assert!(!proven_win(&two_slots((15, 10))));

        let more_points_elsewhere = position(
            ".cccccccccc..",
            "A A X K",
            "10 8 6 A",
            (14, 14),
            "J K 6 8 4 J K 10 9 9 2 Q Q J 6 3 2",
        );
        let advice = advice(&more_points_elsewhere);
        assert!(proven_win(&advice), "{advice:?}");
        assert_ne!(advice.best, play(PortauRank::King, 2));
    }

    #[test]
    fn pinned_advice() {
        let king = PortauCard::Rank(PortauRank::King);
        let ace = PortauCard::Rank(PortauRank::Ace);
        let three = PortauRank::Three;
        for (position, best, win_chance, proven) in [
            (
                position("c.c..........", "2 9 J 7", "4 6 5 8", (6, 4), ""),
                play(PortauRank::Two, 7),
                0.769_816_846_450_472_1,
                false,
            ),
            (
                position("c.c.c.......c", "2 4 9 K", "3 6 7 8", (6, 4), ""),
                PortauMove::Trade { card: king },
                0.863_022_141_342_038,
                false,
            ),
            (
                position("ccxccccccc...", "3 A 2 4", "5 6 7 8", (6, 9), ""),
                PortauMove::Steal { card: three },
                0.333_563_039_425_870_4,
                false,
            ),
            (
                position("ccccccccccc..", "A 2 3 4", "5 6 7 8", (10, 10), ""),
                PortauMove::FullHandTrade,
                0.541_267_560_702_501_1,
                false,
            ),
            (
                position("cccccccccccc.", "A 2 3 4", "K 6 7 8", (12, 10), ""),
                PortauMove::Trade { card: ace },
                0.542_513_368_983_957_2,
                true,
            ),
            (
                position("cccccccccccc.", "K 2 3 4", "A 5 6 7", (0, 0), ""),
                play(PortauRank::King, 2),
                1.0,
                true,
            ),
        ] {
            let expected = PortauAdvice {
                best,
                win_chance,
                proven,
            };
            assert_eq!(advice(&position), expected, "{position:?}");
        }
    }

    #[test]
    fn trade_names_a_card_held_since_the_turn_began() {
        let mut unplayable = position("ccccccccc....", "A 2 3 J", "4 5 6 7", (5, 5), "");
        unplayable.trades_this_turn = 1;
        let s = unplayable.state().expect("a move");

        assert_eq!(
            portau_move(&unplayable, &s, FIRST_TRADE + UNPLAYABLE),
            Some(PortauMove::Trade {
                card: PortauCard::Rank(PortauRank::Ace)
            })
        );
    }
}

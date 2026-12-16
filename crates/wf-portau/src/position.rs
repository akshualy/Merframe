use crate::card::{PORTAU_SLOTS, PortauCard, PortauRank};
use crate::rules::{JOKER, State, UNPLAYABLE};

const COPIES: u8 = 4;
const HAND: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortauPosition {
    pub board: [Option<PortauCard>; PORTAU_SLOTS],
    pub hand: Vec<PortauCard>,
    pub opponent_hand: Vec<PortauCard>,
    pub score: u32,
    pub opponent_score: u32,
    pub discard_pile: Vec<PortauCard>,
    pub trades_this_turn: usize,
}

impl PortauPosition {
    pub(crate) fn kept(&self) -> &[PortauCard] {
        &self.hand[..self.hand.len().saturating_sub(self.trades_this_turn)]
    }

    pub(crate) fn state(&self) -> Option<State> {
        let mut s = State::default();
        for (slot, content) in s.board.iter_mut().zip(self.board) {
            *slot = match content {
                Some(PortauCard::Rank(_)) => 1,
                Some(PortauCard::Joker) => 2,
                None => 0,
            };
        }

        if s.open_slots() == 0 || self.hand.len() != HAND || self.opponent_hand.len() != HAND {
            return None;
        }

        let mut seen = [0u8; JOKER + 1];
        for (slot, &content) in s.board.iter().enumerate() {
            match content {
                1 => seen[slot] += 1,
                2 => seen[JOKER] += 1,
                _ => {}
            }
        }

        let in_sight = self
            .hand
            .iter()
            .chain(&self.opponent_hand)
            .chain(&self.discard_pile);
        for &card in in_sight {
            let copy = match card {
                PortauCard::Rank(rank) => rank.slot(),
                PortauCard::Joker => JOKER,
            };
            seen[copy] = seen[copy].saturating_add(1);
        }

        let cards = PortauRank::ALL.map(PortauCard::Rank);
        for (card, &count) in cards.iter().chain(&[PortauCard::Joker]).zip(&seen) {
            s.deck[card_class(*card, &s.board)] += COPIES.checked_sub(count)?;
        }

        let kept = self.kept().len();
        for (at, &card) in self.hand.iter().enumerate() {
            s.hand[card_class(card, &s.board)] += 1;
            if at >= kept {
                s.drawn[card_class(card, &s.board)] += 1;
            }
        }

        for &card in &self.opponent_hand {
            s.opponent_hand[card_class(card, &s.board)] += 1;
        }

        for &card in &self.discard_pile {
            s.discard_pile[card_class(card, &s.board)] += 1;
        }

        s.points = u8::try_from(self.score).ok()?;
        s.opponent_points = u8::try_from(self.opponent_score).ok()?;
        Some(s)
    }
}

pub(crate) fn card_class(card: PortauCard, board: &[u8; PORTAU_SLOTS]) -> usize {
    match card {
        PortauCard::Joker => JOKER,
        PortauCard::Rank(rank) if board[rank.slot()] == 1 => UNPLAYABLE,
        PortauCard::Rank(rank) => rank.slot(),
    }
}

#[cfg(test)]
pub(crate) fn position(
    board: &str,
    hand: &str,
    opponent_hand: &str,
    (score, opponent_score): (u32, u32),
    discard_pile: &str,
) -> PortauPosition {
    let card = |label: &str| {
        PortauRank::ALL
            .into_iter()
            .find(|rank| rank.label() == label)
            .map_or(PortauCard::Joker, PortauCard::Rank)
    };
    let cards = |labels: &str| labels.split_whitespace().map(card).collect();
    let mut slots = [None; PORTAU_SLOTS];
    for ((content, mark), rank) in slots.iter_mut().zip(board.chars()).zip(PortauRank::ALL) {
        *content = match mark {
            'c' => Some(PortauCard::Rank(rank)),
            'x' => Some(PortauCard::Joker),
            _ => None,
        };
    }

    PortauPosition {
        board: slots,
        hand: cards(hand),
        opponent_hand: cards(opponent_hand),
        score,
        opponent_score,
        discard_pile: cards(discard_pile),
        trades_this_turn: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_cards_stay_apart_and_covered_ranks_are_unplayable() {
        let mut mid_turn = position("c............", "A 5 7 X", "2 3 4 6", (3, 0), "");
        mid_turn.trades_this_turn = 1;
        let s = mid_turn.state().expect("a move");

        assert_eq!(
            (s.hand[UNPLAYABLE], s.hand[4], s.hand[6], s.hand[JOKER]),
            (1, 1, 1, 1)
        );
        assert_eq!(s.drawn[JOKER], 1);
        assert_eq!(s.drawn.iter().map(|&n| u32::from(n)).sum::<u32>(), 1);
        assert_eq!((s.deck[UNPLAYABLE], s.deck[0]), (2, 0));
        assert_eq!(
            s.deck.iter().map(|&n| u32::from(n)).sum::<u32>(),
            56 - 1 - 8
        );
    }

    #[test]
    fn refuses_positions_that_cannot_occur() {
        let full = position("ccccccccccccc", "A 2 3 4", "5 6 7 8", (0, 0), "");
        let short = position("c............", "A 5 7", "2 3 4 6", (0, 0), "");
        let fifth_ace = position("c............", "A 5 7 X", "2 3 4 6", (0, 0), "A A A");

        assert_eq!(
            [full, short, fifth_ace].map(|p| p.state()),
            [None, None, None]
        );
    }
}

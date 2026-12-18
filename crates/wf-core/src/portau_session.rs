use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PortauResult {
    Won,
    Lost,
    Tied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncedChips {
    pub count: i64,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Default)]
pub struct PortauSession {
    entries: Vec<(DateTime<Utc>, i64)>,
    open_bet: Option<i64>,
    last_change: Option<i64>,
}

impl PortauSession {
    pub fn play(&mut self, bet: Option<u32>, now: DateTime<Utc>) {
        if self.open_bet.is_some() {
            return;
        }

        self.last_change = None;
        self.open_bet = bet.map(i64::from);
        if let Some(bet) = self.open_bet {
            self.entries.push((now, -bet));
        }
    }

    pub fn finish(&mut self, result: PortauResult, now: DateTime<Utc>) {
        let Some(bet) = self.open_bet.take() else {
            return;
        };

        let paid = match result {
            PortauResult::Won => 2 * bet,
            PortauResult::Tied => bet,
            PortauResult::Lost => 0,
        };
        self.entries.push((now, paid));
        self.last_change = Some(paid - bet);
    }

    pub fn last_change(&self) -> Option<i64> {
        self.last_change
    }

    pub fn earned(&self) -> i64 {
        let total: i64 = self.entries.iter().map(|(_, chips)| chips).sum();
        total + self.open_bet.unwrap_or_default()
    }

    pub fn balance(&self, synced: SyncedChips) -> i64 {
        let since: i64 = self
            .entries
            .iter()
            .filter(|(at, _)| *at > synced.at)
            .map(|(_, chips)| chips)
            .sum();
        synced.count + since
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    const START: DateTime<Utc> = DateTime::UNIX_EPOCH;

    fn minute(minutes: i64) -> DateTime<Utc> {
        START + TimeDelta::minutes(minutes)
    }

    #[test]
    fn each_match_is_counted_once() {
        let synced = SyncedChips {
            count: 500_000,
            at: START,
        };
        let mut session = PortauSession::default();
        for (number, result, change, earned) in [
            (1, PortauResult::Won, 10_000, 10_000),
            (2, PortauResult::Tied, 0, 10_000),
            (3, PortauResult::Lost, -10_000, 0),
        ] {
            let before = session.earned();
            session.play(Some(10_000), minute(number * 10));
            session.play(Some(10_000), minute(number * 10 + 1));
            assert_eq!(session.earned(), before);
            assert_eq!(session.balance(synced), 500_000 + before - 10_000);

            session.finish(result, minute(number * 10 + 2));
            session.finish(result, minute(number * 10 + 3));
            assert_eq!(session.last_change(), Some(change));
            assert_eq!(session.earned(), earned);
            assert_eq!(session.balance(synced), 500_000 + earned);
        }
    }

    #[test]
    fn result_without_a_bet_changes_nothing() {
        let mut session = PortauSession::default();
        session.finish(PortauResult::Won, minute(1));
        assert_eq!(session.last_change(), None);
        assert_eq!(session.earned(), 0);
    }

    #[test]
    fn sync_during_a_match_already_has_the_bet() {
        let synced = SyncedChips {
            count: 490_000,
            at: minute(1),
        };
        let mut session = PortauSession::default();
        session.play(Some(10_000), START);
        assert_eq!(session.balance(synced), 490_000);

        session.finish(PortauResult::Won, minute(2));
        assert_eq!(session.balance(synced), 510_000);
    }
}

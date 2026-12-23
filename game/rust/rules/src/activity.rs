//! Facts collected over one committed action and its automatic continuations.
//! Populating these at the point of mutation preserves opposing transfers and
//! distinguishes draws from cards put into a hand for other reasons.
use crate::{Game, Side};
use serde::{Deserialize, Serialize};

/// A play can resolve and leave play, or an installed card or scored
/// agenda can immediately be trashed or forfeited. Likewise the encounter
/// may have ended by the time a decision is committed. Retain only those
/// occurrences that snapshots and command intent cannot reliably recover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Occurrence {
    Installed(Side),
    Played(Side),
    Agenda(Side),
    Broken(usize),
    Fired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pool {
    Credits,
    Run,
    Hosted,
}

/// Payment sources deliberately carry no card, zone or other private detail.
/// Run and hosted balances contribute only amounts actually spent. Expiring
/// credits, recurring refills and counters moved onto cards are not purchases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transaction {
    pub side: Side,
    pub pool: Pool,
    pub delta: i16,
    /// Forced losses do not pay costs or satisfy "spent credits" triggers.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub loss: bool,
}

impl Transaction {
    pub fn is_payment(&self) -> bool {
        self.delta < 0 && !self.loss
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Activity {
    pub drawn: [u64; 2],
    pub mandatory_draw: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub transactions: Vec<Transaction>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub occurrences: Vec<Occurrence>,
}

impl Activity {
    const EMPTY: Self = Self {
        drawn: [0; 2],
        mandatory_draw: false,
        transactions: Vec::new(),
        occurrences: Vec::new(),
    };

    pub fn is_empty(&self) -> bool {
        self.drawn == [0; 2]
            && !self.mandatory_draw
            && self.transactions.is_empty()
            && self.occurrences.is_empty()
    }
}

impl Game {
    pub(crate) fn record_occurrence(&mut self, event: Occurrence) {
        if let Some(activity) = &mut self.activity {
            activity.occurrences.push(event);
        }
    }

    pub fn begin_recording(&mut self) {
        self.activity = Some(Activity::EMPTY);
    }

    pub fn activity(&self) -> &Activity {
        static EMPTY: Activity = Activity::EMPTY;
        self.activity.as_ref().unwrap_or(&EMPTY)
    }

    pub(crate) fn record_gain(&mut self, side: Side, delta: i16) {
        self.record_credits(Transaction {
            side,
            pool: Pool::Credits,
            delta,
            loss: delta < 0,
        });
    }

    pub(crate) fn record_payment(&mut self, side: Side, pool: Pool, amount: i16) {
        self.record_credits(Transaction {
            side,
            pool,
            delta: -amount,
            loss: false,
        });
    }

    fn record_credits(&mut self, entry: Transaction) {
        if entry.delta != 0
            && let Some(activity) = &mut self.activity
        {
            activity.transactions.push(entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Action, Phase,
        Side::{Corp, Runner},
        id, pay, runner,
        test_support::{install, restore, table},
    };

    #[test]
    fn mulligan_and_compulsory_draw_are_independent_even_in_one_record() {
        let mut g = table();
        g.phase = Phase::Mulligan;
        g.runner.identity.id = id("andromeda_dispossessed_ristie").unwrap();
        g.begin_recording();
        g.apply(Action::Mulligan).unwrap();
        assert_eq!(g.activity().drawn, [0, 9]);
        assert!(!g.activity().mandatory_draw);
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.activity().drawn, [1, 9]);
        assert!(g.activity().mandatory_draw);
        assert!(restore(&g).activity().is_empty());
    }

    #[test]
    fn pending_shared_draw_counts_only_cards_actually_dealt() {
        let mut g = table();
        install(&mut g, "the_class_act");
        g.begin_recording();
        g.draw_together(2).unwrap();
        assert!(g.activity().is_empty());
        let mut resumed = restore(&g);
        resumed.begin_recording();
        let bottom = resumed.runner.deck[0].uid;
        resumed.apply(Action::Select(bottom)).unwrap();
        assert_eq!(resumed.activity().drawn, [2, 2]);
        resumed.begin_recording();
        resumed.corp.deck.clear();
        resumed.draw_together(1).unwrap();
        assert!(resumed.winner.is_some());
        assert!(resumed.activity().is_empty());
    }

    #[test]
    fn losses_report_the_amount_available_and_never_count_as_spending() {
        let mut g = table();
        g.corp.credits = 4;
        g.begin_recording();
        g.pay(Corp, 1).unwrap();
        g.gain(Corp, -1).unwrap();
        assert_eq!(g.lose_credits(Corp, 5), 2);
        assert_eq!(g.lose_credits(Corp, 1), 0);
        let entries = &g.activity().transactions;
        assert_eq!(entries.len(), 3);
        assert!(entries[0].is_payment());
        assert!(entries[1].loss && !entries[1].is_payment());
        assert!(entries[2].loss && !entries[2].is_payment());
        assert_eq!(entries[2].delta, -2);
    }

    #[test]
    fn payment_and_income_stay_ordered_and_unused_run_credits_expire_silently() {
        let mut g = table();
        g.bad_pub = 2;
        let p = &mut g.runner.hand[0];
        p.id = id("overclock").unwrap();
        let uid = p.uid;
        g.begin_recording();
        g.apply(Action::Play { uid, cost: 1 }).unwrap();
        g.apply(Action::Runner(runner::Choice::Run("hq".into())))
            .unwrap();
        pay::debit(&mut g, 4).unwrap();
        g.gain(Runner, 1).unwrap();
        crate::run::finish(&mut g).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.credits, 12);
        let activity = g.activity();
        assert_eq!(
            activity
                .transactions
                .iter()
                .map(|t| (t.side, t.pool, t.delta))
                .collect::<Vec<_>>(),
            [
                (Runner, Pool::Credits, -1),
                (Runner, Pool::Run, -2),
                (Runner, Pool::Hosted, -2),
                (Runner, Pool::Credits, 1)
            ]
        );
        let encoded = serde_json::to_vec(activity).unwrap();
        assert_eq!(
            &serde_json::from_slice::<Activity>(&encoded).unwrap(),
            activity
        );
        g.begin_recording();
        assert!(g.pay(Corp, 99).is_err());
        assert!(g.activity().is_empty());
    }
}

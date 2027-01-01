//! The winning effect can disappear with the resolution queue. Retain its
//! private cause and, for a receipt-backed result, the precise journal fact.
//! The server translates these to each viewer's own event and caption numbers.
use crate::{DamageType, EventId, EventRef, Game, Location, Origin, PrintId, Side};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub origin: Option<Origin>,
    pub receipt: Option<EventId>,
    pub detail: Finish,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Finish {
    Agenda {
        source: PrintId,
        previous: i16,
        from: Location,
    },
    FailedDraw(usize),
    Damage {
        kind: DamageType,
        amount: usize,
        grip: usize,
        tags: u16,
    },
    HandSize(i16),
    Other,
}

impl Game {
    pub(crate) fn result_of(&self, detail: Finish, entry: Option<EventRef>) -> Box<Outcome> {
        Box::new(Outcome {
            origin: entry.map(|e| e.origin).or_else(|| self.queue.origin()),
            receipt: entry.map(|e| e.id),
            detail,
        })
    }

    /// Score-area swaps change both totals before the win is checked. Anchor
    /// the addition here so the second transfer cannot take the first's credit.
    pub(crate) fn point_crossing(&mut self, side: Side, detail: Finish, award: Option<EventRef>) {
        self.crossings[side as usize] = Some(self.result_of(detail, award));
    }

    /// A counter can change the value of a scored card or the goal.
    /// Retain the counter's own cause just like a direct agenda award.
    pub(crate) fn settle_counter_points(
        &mut self,
        side: Side,
        counter: Option<EventRef>,
    ) -> crate::Result<()> {
        if self.has_winning_score(side) {
            self.point_crossing(side, Finish::Other, counter);
        }
        self.settle_points()
    }

    pub(crate) fn win_from_award(&mut self, side: Side, reason: &str, award: Option<EventRef>) {
        self.finish(side, reason, self.result_of(Finish::Other, award));
    }

    pub(crate) fn exhausted(&mut self, attempted: usize) {
        let result = self.result_of(Finish::FailedDraw(attempted), None);
        self.finish(Side::Runner, "exhaustion", result);
    }

    pub(crate) fn fatal_damage(&mut self, kind: DamageType, amount: usize, hit: Option<EventRef>) {
        let detail = Finish::Damage {
            kind,
            amount,
            grip: self.runner.hand.len(),
            tags: self.runner.tags,
        };
        self.finish(Side::Corp, "flatline", self.result_of(detail, hit));
    }

    pub(crate) fn fatal_hand_size(&mut self, limit: i16) {
        self.start_rule(crate::Rule::Discard);
        let check = self.record_occurrence(crate::Occurrence::HandLimit(limit));
        self.finish(
            Side::Corp,
            "flatline",
            self.result_of(Finish::HandSize(limit), check),
        );
    }

    /// Cleanup, counters and expiring currents can all follow the decisive
    /// movement before the puzzle ends. Keep that movement's own origin.
    pub(crate) fn solve(&mut self, side: Side, movement: Option<EventRef>) {
        self.finish(
            side,
            "puzzleSolved",
            self.result_of(Finish::Other, movement),
        );
    }

    pub fn win(&mut self, side: Side, reason: &str) {
        let rule = || {
            Box::new(Outcome {
                origin: None,
                receipt: None,
                detail: Finish::Other,
            })
        };
        let result = match reason {
            // Removing a restriction can make a long-standing score win
            // at a checkpoint. Only a scoring receipt owns an actual award.
            "points" => self.crossings[side as usize].take().unwrap_or_else(rule),
            // A concession can interrupt an ability or pending subroutine.
            // It never inherits that source or its private action anchor.
            "concession" | "turnEnded" => rule(),
            _ => self.result_of(Finish::Other, None),
        };
        self.finish(side, reason, result);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        DamageType, Event, Finish, Occurrence, Rule, Side,
        test_support::{install, table},
    };

    #[test]
    fn an_existing_score_wins_by_rule_when_a_restriction_expires() {
        let mut g = table();
        let blocker = install(&mut g, "the_black_file");
        g.piece_mut(blocker).unwrap().power = 2;
        g.corp.points = g.goal_for(Side::Corp);
        assert!(!g.has_winning_score(Side::Corp));
        g.begin_recording();
        g.trigger(blocker, Event::TurnStarted).unwrap();
        g.settle().unwrap();
        assert_eq!(g.winner, Some(Side::Corp));
        assert_eq!(g.reason.as_deref(), Some("points"));
        assert!(g.activity().events.iter().any(|entry| {
            entry
                .origin
                .cause
                .source()
                .is_some_and(|card| card.uid == blocker)
        }));
        let outcome = g.outcome.as_ref().unwrap();
        assert_eq!(outcome.detail, Finish::Other);
        assert_eq!(outcome.receipt, None);
        assert_eq!(outcome.origin, None);
    }

    #[test]
    fn an_intervening_receipt_cannot_take_credit_for_an_earlier_fatal_hit() {
        let mut g = table();
        g.begin_recording();
        g.start_card(g.corp.identity.uid);
        let amount = g.runner.hand.len() + 1;
        let hit = g
            .record_occurrence(Occurrence::Damage {
                kind: DamageType::Net,
                amount,
                installed_source: false,
                formula: None,
                lethal: true,
                lost: vec![],
            })
            .unwrap();
        // Resolve an independent instruction between journaling the hit
        // and checking for a flatline. Neither its ID nor its cause wins.
        g.start_rule(Rule::Action);
        g.gain(Side::Runner, 1).unwrap();
        assert_eq!(g.activity().events.len(), 2);
        g.fatal_damage(DamageType::Net, amount, Some(hit));
        let result = g.outcome.as_ref().unwrap();
        assert_eq!(result.receipt, Some(hit.id));
        assert_eq!(result.origin, Some(hit.origin));
        assert_eq!(g.reason.as_deref(), Some("flatline"));
    }
}

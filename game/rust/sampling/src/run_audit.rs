//! Passive run accounting. A commitment is captured from the acting
//! Runner's observation. The authoritative journal supplies consequences
//! only, so an eventual steal can never identify a hidden pre-run card.
use trace7_rules::observation::{AccessKind, OfferKind};
mod commitment;
mod opportunity;

pub use commitment::{Before, Choice, Commitment, Defense, Program, Site};
pub use opportunity::{FollowingTurn, Opportunity, OpportunitySite};
use std::collections::BTreeSet;
use trace7_ai::RunnerKnowledge;
use trace7_rules::{
    EventId, Game, JournalEntry, Kind, Occurrence as Fact, PrintId, Side,
    observation::{Observation, Offer},
    run::RunStop,
};

#[derive(Debug, PartialEq, Eq)]
pub struct After {
    pub clicks: u8,
    pub credits: i16,
    pub grip: usize,
    pub tags: u16,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reads {
    pub top: usize,
    pub further: usize,
    pub root: usize,
    pub uncertain: usize,
    pub first_print: Option<PrintId>,
    pub known_top_read: bool,
    pub retained_top_read: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Initiator {
    Basic,
    Event,
    Ability,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Capped,
    Ended,
    Stopped(RunStop),
    Success,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Attempt {
    pub event: EventId,
    pub step: usize,
    pub turn: u32,
    pub server: String,
    pub kind: Initiator,
    pub source: Option<PrintId>,
    pub before: Option<Before>,
    pub success: bool,
    pub outcome: Outcome,
    pub final_server: String,
    pub accesses: usize,
    pub steals: usize,
    pub stolen_points: i16,
    pub point_gain: i16,
    pub flatline: bool,
    pub rd: Reads,
    pub after: Option<After>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub runner_turns: usize,
    pub actions: usize,
    pub runs: Vec<Attempt>,
    pub opportunities: Vec<Opportunity>,
}

#[derive(Default)]
pub struct RunAudit {
    summary: Summary,
    knowledge: RunnerKnowledge,
    retained: Option<PrintId>,
    committed: Option<(Commitment, Vec<Site>)>,
    roots: BTreeSet<String>,
    step: usize,
    last_turn: Option<u32>,
    turn: u32,
    points: i16,
    access_index: usize,
    deck_reads: Option<usize>,
}

impl RunAudit {
    pub fn summary(&self) -> &Summary {
        &self.summary
    }

    /// Consume the exact observation and chosen offer after policy selection.
    /// Non-Runner observations are never used to learn card identities.
    pub fn selected(&mut self, view: &Observation, choice: &Offer) {
        self.turn = view.turn;
        self.points = view.runner.points as i16;
        if view.side != Side::Runner {
            return;
        }
        self.knowledge.observe(view);
        if self.knowledge.top() != self.retained {
            self.retained = None;
        }
        if view.active == Side::Runner && self.last_turn != Some(view.turn) {
            self.last_turn = Some(view.turn);
            self.summary.runner_turns += 1;
        }
        self.roots.clear();
        if let Some(rd) = view.servers.iter().find(|s| s.id == "rd") {
            self.roots.extend(rd.root.iter().map(|p| p.uid.clone()));
        }
        if view.phase == "action" && view.run.is_none() {
            self.commit(view, choice);
        }
        if view.phase == "access"
            && choice.access == Some(AccessKind::Leave)
            && view.access_server.as_deref() == Some("rd")
            && view.access_total.is_some_and(|n| n > 0)
            && self.knowledge.access_retained() == 1
            && let Some(card) = &view.focus
            && !self.roots.contains(&card.uid)
            && self.knowledge.top() == card.id
        {
            self.retained = card.id;
        }
        self.knowledge.remember(view, choice);
    }

    fn begin(&mut self, entry: &JournalEntry, server: &str) {
        let source = match entry.origin.cause {
            cause if cause.print_only() => None,
            cause => cause
                .source()
                .filter(|s| s.print.card().side == Side::Runner || entry.origin.public_slot)
                .map(|s| s.print),
        };
        let before = self
            .committed
            .take()
            .filter(|(c, _)| c.turn == self.turn)
            .and_then(|(commitment, sites)| {
                Some(Before {
                    commitment,
                    target: sites.into_iter().find(|s| s.server == server)?,
                })
            });
        let kind = match source {
            Some(id) if id.card().kind == Kind::Event => Initiator::Event,
            Some(_) => Initiator::Ability,
            None if before.as_ref().is_some_and(|p| {
                p.commitment.choice.kind == OfferKind::Run
                    && p.commitment.choice.server.as_deref() == Some(server)
            }) =>
            {
                Initiator::Basic
            }
            None => Initiator::Other,
        };
        self.access_index = 0;
        self.deck_reads = None;
        self.summary.runs.push(Attempt {
            event: entry.id,
            step: self.step,
            turn: self.turn,
            server: server.to_owned(),
            kind,
            source,
            before,
            success: false,
            outcome: Outcome::Capped,
            final_server: server.to_owned(),
            accesses: 0,
            steals: 0,
            stolen_points: 0,
            point_gain: 0,
            flatline: false,
            rd: Reads::default(),
            after: None,
        });
    }

    /// Consume a single accepted resolution including any automatic steps.
    /// This reader never mutates the game, either policy or its chance cursor.
    pub fn resolved(&mut self, game: &Game) {
        for entry in &game.activity().events {
            let event = &entry.fact;
            if let Some(row) = self.summary.opportunities.last_mut() {
                row.record(event);
            }
            match event {
                Fact::Shuffled {
                    side: Side::Corp, ..
                }
                | Fact::Draw {
                    side: Side::Corp, ..
                }
                | Fact::Mulligan(Side::Corp) => self.retained = None,
                Fact::RunStarted { server, .. } => self.begin(entry, server),
                _ => {}
            }
            let Some(run) = self.summary.runs.last_mut().filter(|r| r.after.is_none()) else {
                continue;
            };
            match event {
                Fact::Accessed {
                    card,
                    from,
                    index,
                    total,
                    direct,
                    ..
                } => {
                    run.accesses += 1;
                    if from == "rd" {
                        if *index == 1 {
                            self.deck_reads = Some(0);
                        } else if *index != self.access_index + 1 {
                            self.deck_reads = None;
                        }
                        self.access_index = *index;
                        if self.roots.contains(&game.journal_handle(*card)) {
                            run.rd.root += 1;
                        } else if let Some(read) = self
                            .deck_reads
                            .as_mut()
                            .filter(|_| !*direct && total.is_some_and(|n| n > 0))
                        {
                            if *read == 0 {
                                run.rd.top += 1;
                                run.rd.first_print.get_or_insert(card.print);
                                if let Some(before) = &run.before {
                                    run.rd.known_top_read =
                                        before.commitment.rd_known_top == run.rd.first_print;
                                    run.rd.retained_top_read =
                                        before.commitment.rd_retained && run.rd.known_top_read;
                                }
                            } else {
                                run.rd.further += 1;
                            }
                            *read += 1;
                        } else {
                            run.rd.uncertain += 1;
                            self.deck_reads = None;
                        }
                    }
                }
                Fact::Redirected { server, .. } => run.final_server = server.clone(),
                Fact::SuccessfulRun(server) => {
                    run.success = true;
                    run.outcome = Outcome::Success;
                    run.final_server = server.clone();
                }
                Fact::RunEnded { stopped, .. } => {
                    if let Some((server, reason)) = stopped {
                        run.final_server = server.clone();
                        run.outcome = Outcome::Stopped(*reason);
                    } else if !run.success {
                        run.outcome = Outcome::Ended;
                    }
                }
                Fact::Scored {
                    side: Side::Runner,
                    points,
                    ..
                } => {
                    run.steals += 1;
                    run.stolen_points += points;
                }
                _ => {}
            }
        }
        if game.is_finished()
            && let Some(next) = self
                .summary
                .opportunities
                .last_mut()
                .and_then(|r| r.next_corp.as_mut())
        {
            next.complete = true;
        }
        let runner = &game.runner;
        if let Some(run) = self.summary.runs.last_mut().filter(|r| r.after.is_none()) {
            run.point_gain += runner.points - self.points;
            if game.run.is_none() || game.is_finished() {
                run.flatline = game.reason.as_deref() == Some("flatline");
                if run.outcome == Outcome::Capped {
                    run.outcome = Outcome::Ended;
                }
                run.after = Some(After {
                    clicks: runner.clicks,
                    credits: runner.credits,
                    grip: runner.hand.len(),
                    tags: runner.tags,
                });
            }
        }
        self.points = runner.points;
        self.step += 1;
    }
}

#[cfg(test)]
pub(crate) mod tests;

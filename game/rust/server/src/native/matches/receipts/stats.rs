//! Compare typed rule contributions once per move. Counters and continuous
//! effects use card handles from the frame in which they were active. Only
//! committed journal entries can own a causal link into the viewer's log.
use super::{Writer, rule};
use trace7_live::manual::Receipt;
mod cards;
use serde_json::{Value, json};
use trace7_live::manual::MissionView;
use trace7_live::manual::{
    DamageType, Game, Occurrence, Origin, Piece, Side,
    Side::{Corp, Runner},
    Source, grip_limit, max_memory,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stat {
    Hand(Side),
    Points(Side),
    Goal(Side),
    Memory,
}

impl Stat {
    const ALL: [Self; 7] = [
        Self::Hand(Corp),
        Self::Goal(Corp),
        Self::Points(Corp),
        Self::Hand(Runner),
        Self::Goal(Runner),
        Self::Points(Runner),
        Self::Memory,
    ];

    fn fields(self) -> (&'static str, Side) {
        match self {
            Self::Hand(s) => ("handSize", s),
            Self::Points(s) => ("points", s),
            Self::Goal(s) => ("goal", s),
            Self::Memory => ("maxMemory", Runner),
        }
    }
}

#[derive(Clone, Copy)]
struct Part {
    stat: Stat,
    card: Source,
    amount: i16,
    public: bool,
}

#[derive(Clone, Default)]
pub(in super::super) struct Sample {
    values: [i16; 7],
    mission: Option<Box<(Side, MissionView)>>,
    parts: Vec<Part>,
    cards: Vec<trace7_live::manual::view::stats::Card>,
    plays: Vec<trace7_live::manual::Origin>,
}

impl Sample {
    pub(in super::super) fn capture(g: &Game) -> Self {
        let (corp_goal, corp_source) = g.goal_and_modifier(Corp);
        let (runner_goal, runner_source) = g.goal_and_modifier(Runner);
        let values = [
            g.hand_limit(Corp) as i16,
            corp_goal,
            g.corp.points,
            grip_limit(g),
            runner_goal,
            g.runner.points,
            max_memory(g),
        ];
        let mut parts = Vec::new();
        let mut add = |stat, p: &Piece, amount| {
            if amount != 0 {
                let public = p.faceup
                    || p.rezzed
                    || p.uid == g.corp.identity.uid
                    || p.uid == g.runner.identity.uid;
                parts.push(Part {
                    stat,
                    card: Source::from(p),
                    amount,
                    public,
                });
            }
        };
        for (p, n) in g.corp_hand_sources() {
            add(Stat::Hand(Corp), p, n);
        }
        for (p, n) in g.runner_hand_sources() {
            add(Stat::Hand(Runner), p, n);
        }
        for (p, v) in g.runner_sources(g.runner.hand.len()) {
            add(Stat::Memory, p, v.memory);
        }
        for (side, source) in [(Corp, corp_source), (Runner, runner_source)] {
            for p in &g.player(side).scored {
                let n = match side {
                    Corp => p.score_points(side),
                    Runner => g.runner_card_points(p),
                };
                add(Stat::Points(side), p, n.unwrap_or(0));
            }
            if let Some((p, n)) = source {
                add(Stat::Goal(side), p, n);
            }
        }
        Self {
            values,
            mission: g
                .mission_view()
                .map(|m| Box::new((g.active, m.into_owned()))),
            parts,
            cards: trace7_live::manual::view::stats::sample(g),
            plays: g.resolving_plays().collect(),
        }
    }

    pub(super) fn card(&self, source: Source) -> Option<&trace7_live::manual::view::stats::Card> {
        self.cards.iter().find(|card| card.card == source)
    }

    pub(super) fn plays(&self) -> &[Origin] {
        &self.plays
    }

    pub(super) fn retains(&self, origin: Origin) -> bool {
        self.plays.contains(&origin)
            || self.cards.iter().any(|card| {
                card.strength.as_ref().is_some_and(|strength| {
                    strength.lasting.iter().any(|&(effect, _)| effect == origin)
                })
            })
    }

    /// Only a physical contribution receives a copy reference. In
    /// particular, a hosted operation can grant a print without a slot.
    pub(super) fn public_contributor(&self, source: Source) -> bool {
        self.parts
            .iter()
            .any(|part| part.public && part.card == source)
            || self.cards.iter().any(|card| {
                card.suppressed_by == Some(source)
                    || card.host_suppressor == Some(source)
                    || card
                        .rows
                        .as_ref()
                        .is_some_and(|rows| rows.replaced_by == Some(source))
                    || card.strength.as_ref().is_some_and(|strength| {
                        strength
                            .modifiers
                            .iter()
                            .any(|part| part.public && !part.print_only && part.card == source)
                    })
            })
    }

    fn value(&self, part: Part) -> Option<i16> {
        self.parts
            .iter()
            .find(|x| x.stat == part.stat && x.card == part.card)
            .map(|x| x.amount)
    }
}

impl Writer<'_> {
    // No single contribution owns the residual. The reference samples
    // this after the action finishes, in the remaining rules context.
    fn stat_rule(&self) -> Value {
        rule(match &self.g.run {
            Some(run) if run.access.is_some() => "access",
            Some(_) => "run",
            None if self.g.serial > 0 => "turn",
            None => "setup",
        })
    }

    pub(in super::super) fn stats(&mut self) {
        let Some(before) = &self.events.prior else {
            return;
        };
        let after = &self.events.after;
        let mut changes = vec![];
        for (index, stat) in Stat::ALL.into_iter().enumerate() {
            let (key, side) = stat.fields();
            let mut from = i32::from(before.values[index]);
            let to = i32::from(after.values[index]);
            let mut lifecycle = Vec::new();
            let mut receipt = |n: i16, id, source: Option<Source>| {
                let Some(link) = self.report.links.active.get(&Receipt::Event(id)) else {
                    return;
                };
                // Several lifecycle events can refer to one contributor
                // in a single decision, e.g. installing and rezzing it.
                if let Some(card) = source {
                    if lifecycle.contains(&card) {
                        return;
                    }
                    lifecycle.push(card);
                }
                let next = from + i32::from(n);
                let mut row = json!({"stat":key, "side":side,"from":from,"to":next,"cause":link.cause(self.g)});
                if let Some(action) = self
                    .report
                    .events
                    .get((link.ordinal - self.report.count - 1) as usize)
                    .and_then(|e| e.get("action"))
                {
                    row["action"] = action.clone();
                }
                changes.push(row);
                from = next;
            };
            let mut awards = Vec::new();
            for e in self.events.journal {
                match e.fact {
                    Occurrence::Scored {
                        card, points, side, ..
                    }
                    | Occurrence::ScoreLeft {
                        card,
                        points,
                        side,
                        reason: trace7_live::manual::ScoreExit::Forfeit,
                    }
                    | Occurrence::AddedToScore {
                        card, points, side, ..
                    } if stat == Stat::Points(side) => awards.push((card, points)),
                    Occurrence::Damage {
                        kind: DamageType::Core,
                        amount,
                        lethal: false,
                        ..
                    } if stat == Stat::Hand(Runner) => receipt(-(amount as i16), e.id, None),
                    Occurrence::Scored { card, .. }
                    | Occurrence::AddedToScore { card, .. }
                    | Occurrence::ScoreLeft { card, .. }
                    | Occurrence::Installed { card, .. }
                    | Occurrence::Rezzed { card, .. }
                    | Occurrence::Trash { card, .. }
                    | Occurrence::Derezzed { card, .. }
                        if matches!(stat, Stat::Hand(_) | Stat::Memory) =>
                    {
                        let part = |s: &Sample| {
                            s.parts
                                .iter()
                                .find(|p| p.stat == stat && p.card == card)
                                .map(|p| p.amount)
                        };
                        match (part(before), part(after)) {
                            (None, Some(n)) => receipt(n, e.id, Some(card)),
                            (Some(n), None) => receipt(-n, e.id, Some(card)),
                            _ => (),
                        }
                    }
                    _ => (),
                }
            }
            // Score and forfeit receipts already display the value at transfer.
            // Preserve later changes such as a newly placed agenda counter.
            from += awards.iter().map(|(_, n)| i32::from(*n)).sum::<i32>();
            if from == to {
                continue;
            }
            let mut changed = before
                .parts
                .iter()
                .copied()
                .chain(
                    after
                        .parts
                        .iter()
                        .copied()
                        .filter(|p| before.value(*p).is_none()),
                )
                .filter(|p| p.stat == stat && !lifecycle.contains(&p.card))
                .filter(|p| {
                    let awarded = awards
                        .iter()
                        .filter(|(c, _)| *c == p.card)
                        .map(|(_, n)| i32::from(*n))
                        .sum::<i32>();
                    i32::from(before.value(*p).unwrap_or(0)) + awarded
                        != i32::from(after.value(*p).unwrap_or(0))
                });
            let mut row = json!({"stat":key,"side":side,"from":from,"to":to});
            row["cause"] = match (changed.next(), changed.next()) {
                (Some(p), None) if p.public => self.stat_source(&mut row, p.card),
                (Some(_), None) => json!({"kind":"hidden"}),
                _ => self.stat_rule(),
            };
            changes.push(row);
        }
        self.card_stats(&mut changes, &before.cards, &after.cards);
        // The active seat owns progress at the end of the decision.
        // A turn change alone does not advance the objective.
        if let (Some((_, from)), Some((side, to))) =
            (before.mission.as_deref(), after.mission.as_deref())
            && from != to
        {
            changes.push(json!({
                "stat": "mission", "side": side, "from": from, "to": to,
                "cause": rule(to.progress.rule()),
            }));
        }
        self.report.stats = Some(Value::Array(changes));
    }
}

#[cfg(test)]
mod tests;

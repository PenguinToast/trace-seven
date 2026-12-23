//! A trace can suspend the current turn, effect queue or firing sequence.
//! Both bids use the ordinary payment flow, including manual allocation.
use crate::{
    Game, PrintId, Result,
    Side::{self, Corp, Runner},
    Source, Uid, definition, pay, runner,
};
use serde::{Deserialize, Serialize};
use trace7_cards::{
    Effect, Modifier,
    ice::{Subroutine, Template},
    trace::{Bid, Trace},
};

pub fn rule(g: &Game, source: Uid, bid: Bid) -> Option<&'static Trace> {
    Terms::capture(g, source, bid)?.rule()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Terms {
    Ability(PrintId),
    Row(Template),
}

impl Terms {
    fn capture(g: &Game, source: Uid, bid: Bid) -> Option<Self> {
        Some(match bid.row {
            Some(row) => Self::Row(row),
            None => Self::Ability(g.instruction_print(source)?),
        })
    }

    fn rule(self) -> Option<&'static Trace> {
        match self {
            Self::Ability(print) => definition(print)?.trace,
            Self::Row(row) => match row.lookup()?.instruction {
                Subroutine::Trace(trace) => Some(trace),
                _ => None,
            },
        }
    }
}

/// Capture the final totals before any success reaction. The printed
/// template may belong to another card, or disappear when the ice moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    pub source: Source,
    pub anonymous: bool,
    terms: Terms,
    pub base: i16,
    pub link: i16,
    pub corp: i16,
    pub runner: i16,
}

impl Resolution {
    pub fn strength(self) -> i32 {
        i32::from(self.base) + i32::from(self.corp)
    }

    pub fn resistance(self) -> i32 {
        i32::from(self.link) + i32::from(self.runner)
    }

    pub fn rule(self) -> Option<&'static Trace> {
        self.terms.rule()
    }
}

pub(super) fn budget(g: &Game, side: Side) -> i16 {
    match side {
        Corp => pay::corp::trace_funds(g),
        Runner => pay::trace(g),
    }
}

fn bidder(bid: Bid) -> Side {
    if bid.corp.is_some() || (bid.runner_first && bid.runner.is_none()) {
        Runner
    } else {
        Corp
    }
}

fn agenda_modifiers(g: &Game) -> impl Iterator<Item = &'static Modifier> + '_ {
    g.corp
        .scored
        .iter()
        .filter_map(|p| definition(p.id))
        .flat_map(|d| d.modifiers)
}

pub fn link(g: &Game, bid: Bid) -> i16 {
    if bid.ignore_link { 0 } else { runner::link(g) }
}

pub(super) fn begin(g: &mut Game, source: Uid, mut bid: Bid) -> Result<()> {
    let trace = rule(g, source, bid).ok_or("Missing trace")?;
    bid.base = if let Some(base) = trace.ice_base {
        let card = g.piece(source).ok_or("Missing trace source")?;
        base(&crate::run::IceContext { game: g, card })
    } else {
        trace.base
    };
    begin_at(g, source, bid)
}

pub(super) fn begin_at(g: &mut Game, source: Uid, mut bid: Bid) -> Result<()> {
    if bid.row.is_some() {
        for modifier in agenda_modifiers(g) {
            if let Modifier::SubroutineTraceBonus(n) = modifier {
                bid.base = bid.base.saturating_add(*n);
            }
        }
    }
    if let Some(server) = g.run.as_ref().and_then(|run| g.server(&run.server)) {
        for modifier in server
            .root
            .iter()
            .filter(|p| p.rezzed)
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers)
        {
            if let Modifier::TraceStrengthHere(n) = modifier {
                bid.base = bid.base.saturating_add(*n);
            }
        }
    }
    bid.ignore_link =
        !g.traced && agenda_modifiers(g).any(|m| *m == Modifier::IgnoreFirstTraceLink);
    bid.runner_first = g.run.is_some()
        && g.current_modifiers()
            .any(|m| m == Modifier::ReverseTraceDuringRun);
    g.traced = true;
    g.queue
        .push(crate::effects::Task::TraceBids { source, bid });
    runner::notify(g, crate::Event::BeforeTrace)
}

/// Before-trace reactions update the pending contest itself. Its source,
/// origin and modifiers stay intact through both a pause and a restore.
pub fn pending(g: &Game) -> Option<i16> {
    g.queue.iter().rev().find_map(|task| match task {
        crate::effects::Task::TraceBids { bid, .. } => Some(bid.base),
        _ => None,
    })
}

pub(super) fn set_base(g: &mut Game, value: i16) -> Result<()> {
    let bid = g
        .queue
        .iter_mut()
        .rev()
        .find_map(|task| match task {
            crate::effects::Task::TraceBids { bid, .. } => Some(bid),
            _ => None,
        })
        .ok_or("Missing pending trace")?;
    bid.base = value;
    Ok(())
}

pub(super) fn offer(g: &mut Game, source: Uid, bid: Bid) -> Result<()> {
    if let (Some(corp), Some(runner)) = (bid.corp, bid.runner) {
        return resolve(g, source, bid, corp, runner);
    }
    let side = bidder(bid);
    // ICE always offers the zero-credit bid. Other traces skip an empty pool.
    if g.piece(source)
        .is_some_and(|p| p.id.card().kind != crate::Kind::Ice)
        && budget(g, side) == 0
    {
        commit(g, source, bid, side, 0)
    } else {
        let owner = g
            .piece(source)
            .ok_or("Missing trace source")?
            .id
            .card()
            .side;
        g.ask(side, owner, source, Effect::Trace(bid))
    }
}

pub(super) fn commit(g: &mut Game, source: Uid, bid: Bid, side: Side, n: i16) -> Result<()> {
    if side != bidder(bid) || !(0..=budget(g, side)).contains(&n) {
        return Err("Invalid trace bid");
    }
    if side == Corp {
        return pay::corp::Bill::Trace(source, bid).pay(g, n);
    }
    g.pay_for(crate::PaymentReason::Trace, |g| pay::pay_trace(g, n))?;
    g.corp_demand(n);
    // The payment can increase the Corp's available bid in a reversed trace.
    let income: Vec<_> = g
        .corp
        .scored
        .iter()
        .filter_map(|p| {
            definition(p.id)?.modifiers.iter().find_map(|m| match m {
                Modifier::IncomePerTraceCredits(step) => {
                    n.checked_div(*step).map(|gain| (p.uid, gain))
                }
                _ => None,
            })
        })
        .collect();
    for (uid, gain) in income {
        g.income_from(uid, gain)?;
    }
    offer(
        g,
        source,
        Bid {
            runner: Some(n),
            ..bid
        },
    )
}

fn resolve(g: &mut Game, source: Uid, bid: Bid, corp: i16, runner: i16) -> Result<()> {
    let p = g.piece(source).ok_or("Missing trace source")?;
    let owner = p.id.card().side;
    let result = Resolution {
        source: Source::from(p),
        anonymous: g.anonymous_contest(p),
        terms: Terms::capture(g, source, bid).ok_or("Missing trace source")?,
        base: bid.base,
        link: link(g, bid),
        corp,
        runner,
    };
    let trace = result.rule().ok_or("Missing trace")?;
    g.record_occurrence(crate::Occurrence::Trace(result));
    g.observed.event(crate::observation::RunEvent::Bid);
    let strength = result.strength();
    let link = result.resistance();
    let extra = trace.repeat_at.is_some_and(|n| strength >= i32::from(n));
    if strength <= link {
        return g.effects(
            owner,
            source,
            if extra { trace.success } else { trace.failure },
        );
    }
    if extra {
        g.effects(owner, source, trace.success)?;
    }
    if let Some(effect) = trace.ice_success {
        let card = g.piece(source).ok_or("Missing trace source")?;
        let instruction = effect(&crate::run::IceContext { game: g, card });
        g.effects(owner, source, &[instruction])?;
    }
    if let Some(extra) = trace.on_success {
        // The work queue is a stack. Run the printed effects first.
        g.effects(owner, source, &[extra(strength - link)?])?;
    }
    g.effects(owner, source, trace.success)?;
    if g.run.is_some() {
        g.trigger_attacked_roots(crate::Event::SuccessfulTraceHere)?;
        runner::notify(g, crate::Event::SuccessfulTraceDuringRun)?;
    }
    g.trigger_rezzed_roots(crate::Event::SuccessfulTrace)
}

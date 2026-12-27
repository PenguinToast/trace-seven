//! A trace can suspend the current turn, effect queue or firing sequence.
//! Both bids use the ordinary payment flow, including manual allocation.
use crate::{
    Game, InstallationId, Piece, PrintId, Result,
    Side::{self, Corp, Runner},
    Source, Uid, definition,
    effects::Task,
    pay, runner,
    triggers::CorpInstruction,
};
use serde::{Deserialize, Serialize};
use trace7_cards::{
    Effect, Event, Modifier,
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

/// Outstanding trace commitments are already paid. Recheck the shape of
/// the contest and its instruction, never affordability at the new balance.
pub(super) fn validate(g: &Game, source: Uid, bid: Bid, offered: bool) -> Result<()> {
    let (first, second) = if bid.runner_first {
        (bid.runner, bid.corp)
    } else {
        (bid.corp, bid.runner)
    };
    if first.is_some_and(|n| n < 0)
        || second.is_some_and(|n| n < 0 || first.is_none())
        || (offered && (g.side != bidder(bid) || second.is_some()))
        // Only the Runner's debit queues a continuation. A Corp-only
        // commitment has to be the prompt already offered to the Runner.
        || (!offered && bid.corp.is_some() && bid.runner.is_none())
        || g.piece(source).is_none()
        || rule(g, source, bid).is_none()
    {
        return Err("Invalid trace bid");
    }
    Ok(())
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
        base(&crate::run::IceContext::new(g, card))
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
    if let Some(server) = g.active_run().and_then(|run| g.server(&run.server)) {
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
    bid.runner_first = g.active_run().is_some()
        && g.current_modifiers()
            .any(|m| m == Modifier::ReverseTraceDuringRun);
    g.traced = true;
    g.queue.push(Task::TraceBids {
        source,
        bid,
        reducers: Some(reductions(g)),
    });
    runner::notify(g, crate::Event::BeforeTrace)
}

pub(crate) fn reducer(p: &Piece) -> bool {
    trace7_cards::effects(p.id, Event::BeforeTrace).any(|e| {
        matches!(
            e,
            Effect::Interrupt(trace7_cards::selection::Interrupt::TrashToReduce)
        )
    })
}

fn reductions(g: &Game) -> Vec<InstallationId> {
    runner::active(g)
        .filter(|p| reducer(p))
        .map(Piece::installation_id)
        .collect()
}

fn unbid(bid: &Bid) -> bool {
    bid.runner.is_none() && bid.corp.is_none()
}

/// Older frames named only the first active copy. Freeze their existing
/// choice at live import before another installation can join the prompt.
pub(crate) fn bind_reducers(g: &mut Game) {
    if !g.queue.iter().any(|t| {
        matches!(t, Task::TraceBids { bid, reducers, .. }
        if unbid(bid) && reducers.is_none())
    }) {
        return;
    }
    let eligible = reductions(g);
    for task in g.queue.iter_mut() {
        if let Task::TraceBids { bid, reducers, .. } = task
            && unbid(bid)
            && reducers.is_none()
        {
            *reducers = Some(eligible.clone());
        }
    }
}

/// An interrupt addresses the innermost contest, and only before bidding.
/// A paid bid awaiting its own reactions is a boundary, never permission
/// to look through it to an older trace. The stack, including its order,
/// survives a save. Resolve the slot anew for each synchronous operation.
struct BeforeTrace<'a> {
    slot: usize,
    source: Uid,
    base: i16,
    reducers: Option<&'a [InstallationId]>,
}

fn before_trace(g: &Game) -> Option<BeforeTrace<'_>> {
    // The bid frame leaves the queue when the question opens. The Corp's
    // split moves the contest again, from the prompt into the bill.
    if g.prompt
        .is_some_and(|p| matches!(p.effect, Effect::Trace(_)))
        || g.funding
            .as_ref()
            .is_some_and(|p| p.kind() == pay::FundingKind::Trace)
    {
        return None;
    }
    let (slot, source, bid, reducers) =
        g.queue
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, task)| match task {
                Task::TraceBids {
                    source,
                    bid,
                    reducers,
                } => Some((i, *source, bid, reducers)),
                _ => None,
            })?;
    unbid(bid).then_some(BeforeTrace {
        slot,
        source,
        base: bid.base,
        reducers: reducers.as_deref(),
    })
}

pub fn pending(g: &Game) -> Option<i16> {
    Some(before_trace(g)?.base)
}

pub(super) fn reducible_source(g: &Game) -> Option<Uid> {
    let trace = before_trace(g)?;
    (trace.base > 0).then_some(trace.source)
}

/// Only the original installations that remain active can represent the
/// offer. A missing list is a pre-upgrade projection, an empty one is final.
pub fn reduction_copies(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    let id = g.piece(source).map(|p| p.id);
    let trace = before_trace(g);
    runner::active(g).filter(move |p| {
        Some(p.id) == id
            && trace.as_ref().is_some_and(|t| {
                t.reducers
                    .is_none_or(|copies| copies.contains(&p.installation_id()))
            })
    })
}

pub(super) fn set_base(g: &mut Game, value: i16) -> Result<()> {
    let trace = before_trace(g).ok_or("Missing pending trace")?;
    let Some(Task::TraceBids { bid, .. }) = g.queue.get_mut(trace.slot) else {
        return Err("Missing pending trace");
    };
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
    let checkpoint = g.before_cost();
    let debit = pay::pay_trace(g, n)?;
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
        g.during_event(debit, |g| g.income_from(uid, gain))?;
    }
    let bid = Bid {
        runner: Some(n),
        ..bid
    };
    // Spending may open a nested contest. This bid alone owns the return.
    checkpoint.finish(
        g,
        bid,
        |bid, g| offer(g, source, bid),
        |bid| Task::TraceBids {
            source,
            bid,
            reducers: None,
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
    let parent = g.record_occurrence(crate::Occurrence::Trace(result));
    g.settle_payment(crate::PaymentReason::Trace, parent);
    g.observed.event(crate::observation::RunEvent::Bid);
    let strength = result.strength();
    let link = result.resistance();
    let extra = trace.repeat_at.is_some_and(|n| strength >= i32::from(n));
    g.during_event(parent, |g| {
        if strength <= link {
            return g.effects(
                owner,
                source,
                if extra { trace.success } else { trace.failure },
            );
        }
        Success {
            terms: result.terms,
            margin: strength - link,
            extra,
        }
        .queue(g, source)
    })
}

/// The margin, bonus and copied instruction are fixed at the bid reveal.
/// A reaction may change the board before the printed success resolves.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Success {
    terms: Terms,
    margin: i32,
    extra: bool,
}

impl Success {
    fn queue(self, g: &mut Game, source: Uid) -> Result<()> {
        // CR 10.8.5. The intrinsic instruction participates alongside
        // global and local observers, even if its source leaves play.
        let during_run = g.active_run().is_some();
        let mut remaining: Vec<_> = g
            .rezzed_root_observers(Event::SuccessfulTrace)
            .map(|p| CorpInstruction::new(p.uid, Event::SuccessfulTrace))
            .chain(
                g.attacked_root_observers(Event::SuccessfulTraceHere)
                    .map(|p| CorpInstruction::new(p.uid, Event::SuccessfulTraceHere)),
            )
            .collect();
        // The work queue is a stack. Put the active seat's window on top.
        if during_run && g.active == Corp {
            runner::notify(g, Event::SuccessfulTraceDuringRun)?;
        }
        if remaining.is_empty() {
            self.resolve(g, source)?;
        } else {
            remaining.insert(0, CorpInstruction::trace(source, self));
            g.queue_instructions(Event::SuccessfulTrace, Some(source), remaining);
        }
        if during_run && g.active == Runner {
            runner::notify(g, Event::SuccessfulTraceDuringRun)?;
        }
        Ok(())
    }

    pub(crate) fn resolve(self, g: &mut Game, source: Uid) -> Result<()> {
        let trace = self.terms.rule().ok_or("Missing trace")?;
        let owner = g
            .piece(source)
            .ok_or("Missing trace source")?
            .id
            .card()
            .side;
        if self.extra {
            g.effects(owner, source, trace.success)?;
        }
        if let Some(effect) = trace.ice_success {
            let card = g.piece(source).ok_or("Missing trace source")?;
            let instruction = effect(&crate::run::IceContext::new(g, card));
            g.effects(owner, source, &[instruction])?;
        }
        if let Some(extra) = trace.on_success {
            g.effects(owner, source, &[extra.effect(self.margin)?])?;
        }
        g.effects(owner, source, trace.success)
    }
}

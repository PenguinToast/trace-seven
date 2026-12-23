//! A trace can suspend the current turn, effect queue or firing sequence.
//! Both bids use the ordinary payment flow, including manual allocation.
use crate::{
    Game, Result,
    Side::{self, Corp, Runner},
    Uid, definition, pay, runner,
};
use trace7_cards::{
    Effect, Modifier,
    ice::Subroutine,
    trace::{Bid, Trace},
};

pub(super) fn rule(g: &Game, source: Uid, bid: Bid) -> Option<&'static Trace> {
    let d = definition(g.piece(source)?.id)?;
    match bid.row {
        None => d.trace,
        Some(i) => match d.ice?.subs.get(usize::from(i))? {
            Subroutine::Trace(trace) => Some(trace),
            _ => None,
        },
    }
}

pub(super) fn budget(g: &Game, side: Side) -> i16 {
    match side {
        Corp => g.corp.credits,
        Runner => pay::trace(g),
    }
}

fn bidder(bid: Bid) -> Side {
    if bid.corp.is_some() { Runner } else { Corp }
}

fn agenda_modifiers(g: &Game) -> impl Iterator<Item = &'static Modifier> + '_ {
    g.corp
        .scored
        .iter()
        .filter_map(|p| definition(p.id))
        .flat_map(|d| d.modifiers)
}

pub(super) fn link(g: &Game, bid: Bid) -> i16 {
    if bid.ignore_link { 0 } else { runner::link(g) }
}

pub(super) fn begin(g: &mut Game, source: Uid, mut bid: Bid) -> Result<()> {
    let trace = rule(g, source, bid).ok_or("Missing trace")?;
    bid.base = trace.base;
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
    g.traced = true;
    g.queue
        .push(crate::effects::Task::TraceBids { source, bid });
    runner::notify(g, crate::Event::BeforeTrace)
}

pub(super) fn offer(g: &mut Game, source: Uid, bid: Bid) -> Result<()> {
    let side = bidder(bid);
    // ICE always offers the zero-credit bid. Other traces skip an empty pool.
    if bid.row.is_none() && budget(g, side) == 0 {
        commit(g, source, bid, side, 0)
    } else {
        g.ask(side, Corp, source, Effect::Trace(bid))
    }
}

pub(super) fn commit(g: &mut Game, source: Uid, bid: Bid, side: Side, n: i16) -> Result<()> {
    if side != bidder(bid) || !(0..=budget(g, side)).contains(&n) {
        return Err("Invalid trace bid");
    }
    let trace = rule(g, source, bid).ok_or("Missing trace")?;
    let Some(corp) = bid.corp else {
        g.pay(Corp, n)?;
        return offer(
            g,
            source,
            Bid {
                corp: Some(n),
                ..bid
            },
        );
    };
    pay::pay_trace(g, n)?;
    let income = agenda_modifiers(g)
        .filter_map(|m| match m {
            Modifier::IncomePerTraceCredits(step) => n.checked_div(*step),
            _ => None,
        })
        .fold(0, i16::saturating_add);
    g.gain(Corp, income.min(i16::MAX - g.corp.credits))?;
    let strength = i32::from(bid.base) + i32::from(corp);
    let link = i32::from(link(g, bid)) + i32::from(n);
    if strength <= link {
        return g.effects(Corp, source, trace.failure);
    }
    if let Some(extra) = trace.on_success {
        // The work queue is a stack. Run the printed effects first.
        g.effects(Corp, source, &[extra(strength - link)?])?;
    }
    g.effects(Corp, source, trace.success)?;
    if g.run.is_some() {
        runner::notify(g, crate::Event::SuccessfulTraceDuringRun)?;
    }
    g.trigger_rezzed_roots(crate::Event::SuccessfulTrace)
}

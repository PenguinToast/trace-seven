//! Both bids use public, spendable balances. The sealed Corp amount is part
//! of the pending instruction only, never a debit, a log entry or a menu.
use crate::{
    Game, Kind, Result, Side,
    Side::{Corp, Runner},
    Uid, definition, pay, runner,
    triggers::CorpInstruction,
};
use trace7_cards::{Effect, Event, Modifier, psi::Bids};

/// Only a disclosed pair belongs in history. The sealed Corp amount
/// lives solely in the private question until the Runner confirms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Resolution {
    pub source: crate::Source,
    pub anonymous: bool,
    pub template: crate::PrintId,
    pub corp: u8,
    pub runner: u8,
}

impl Resolution {
    pub(super) fn validate(&self, g: &Game) -> Result<()> {
        // Both balances have changed. Only the original commitment and
        // its frozen terms matter, including a copied instruction.
        if self.corp > 2
            || self.runner > 2
            || g.piece(self.source.uid).is_none()
            || definition(self.template).and_then(|d| d.psi).is_none()
        {
            return Err("Invalid paid psi contest");
        }
        Ok(())
    }
}

pub(super) fn validate(g: &Game, source: Uid, corp: Option<i16>) -> Result<()> {
    let bidder = if corp.is_some() { Runner } else { Corp };
    if g.side != bidder
        || corp.is_some_and(|n| !(0..=2).contains(&n))
        || g.instruction_print(source)
            .and_then(definition)
            .and_then(|d| d.psi)
            .is_none()
    {
        return Err("Invalid sealed bid");
    }
    Ok(())
}

pub fn limit(g: &Game) -> i16 {
    if runner::active(g)
        .any(|p| definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::NoSecretTwo)))
    {
        1
    } else {
        2
    }
}

pub fn available(g: &Game, side: Side) -> i16 {
    if side == Corp {
        g.corp.credits
    } else {
        pay::ordinary(g)
    }
}

pub(super) fn offer(g: &mut Game, source: Uid, bid: Option<i16>) -> Result<()> {
    let side = if bid.is_some() { Runner } else { Corp };
    let id = g.instruction_print(source).ok_or("Missing psi source")?;
    if definition(id).and_then(|d| d.psi).is_none() {
        return Err("Missing psi terms");
    }
    if id.card().kind == Kind::Operation && available(g, side) == 0 {
        commit(g, source, bid, side, 0, None)
    } else {
        g.ask(side, Corp, source, Effect::Psi(bid))
    }
}

/// The first bid remains private until both players commit. A Runner
/// funding choice can then interrupt the contest after the Corp has paid.
pub(super) fn collect_corp(g: &mut Game, bid: i16) -> Result<()> {
    if !(0..=limit(g).min(available(g, Corp))).contains(&bid) {
        return Err("Invalid sealed bid");
    }
    g.disclose();
    g.pay_pool(Corp, bid, crate::PaymentReason::Psi).map(|_| ())
}

pub(super) fn commit(
    g: &mut Game,
    source: Uid,
    bid: Option<i16>,
    side: Side,
    n: i16,
    event: Option<trace7_cards::Event>,
) -> Result<()> {
    let cap = limit(g);
    if (side == Corp) != bid.is_none() || !(0..=cap.min(available(g, side))).contains(&n) {
        return Err("Invalid psi bid");
    }
    let Some(corp) = bid else {
        offer(g, source, Some(n))?;
        if let Some(next) = g
            .prompt
            .as_mut()
            .filter(|p| p.source == source && matches!(p.effect, Effect::Psi(_)))
        {
            next.event = event;
        }
        return Ok(());
    };
    let template = g.instruction_print(source).ok_or("Missing psi source")?;
    if definition(template).and_then(|d| d.psi).is_none() {
        return Err("Missing psi terms");
    }
    match g.funding.as_ref().and_then(|f| f.paid_corp_bid) {
        Some(paid) if paid != corp => return Err("Invalid paid bid"),
        Some(_) => (),
        None => collect_corp(g, corp)?,
    }
    let depth = g.queue.len();
    pay::demand_for(g, n, crate::PaymentReason::Psi)?;
    let p = g.piece(source).ok_or("Missing psi source")?;
    let reveal = Resolution {
        source: crate::Source::from(p),
        anonymous: g.anonymous_contest(p),
        template,
        corp: corp as u8,
        runner: n as u8,
    };
    if g.cost_settled(depth) {
        return self::reveal(g, reveal, event);
    }
    // The payment observers have their own causal debit. Keep the
    // contest's scope on its continuation across nested decisions.
    g.queue.insert(
        depth,
        crate::effects::Task::RevealBids {
            result: reveal,
            event,
        },
    );
    Ok(())
}

pub(super) fn reveal(g: &mut Game, reveal: Resolution, event: Option<Event>) -> Result<()> {
    let rule = definition(reveal.template)
        .and_then(|d| d.psi)
        .ok_or("Missing psi terms")?;
    let parent = g.record_occurrence(crate::Occurrence::Psi(reveal));
    g.settle_payment(crate::PaymentReason::Psi, parent);
    let first = g
        .observed
        .reveal_psi(reveal.source.print, [reveal.corp, reveal.runner]);
    let bids = Bids {
        corp: reveal.corp,
        runner: reveal.runner,
        first_this_turn: first,
    };
    let mut reactions = Vec::new();
    let mut income = Vec::new();
    for p in std::iter::once(&g.corp.identity)
        .chain(&g.corp.scored)
        .chain(g.installed().filter(|p| p.rezzed))
        .filter(|p| !g.suppressed(p.uid))
    {
        let Some(card) = definition(p.id) else {
            continue;
        };
        for modifier in card.modifiers {
            if let Modifier::PsiIncome(n) = modifier {
                income.push((p.uid, *n));
            }
        }
        if let Some(effect) = card.secret_bid_response(bids) {
            reactions.push(CorpInstruction::bound(p.uid, Event::SecretBid, effect));
        }
    }
    g.during_event(parent, |g| {
        // Payment modifiers apply immediately. All observers of the reveal
        // resolve in the same window before the printed consequence.
        for (uid, gain) in income {
            g.income_from(uid, gain)?;
        }
        g.enqueue(
            Corp,
            reveal.source.uid,
            event,
            if reveal.corp == reveal.runner {
                rule.on_same
            } else {
                rule.on_different
            },
        );
        g.queue_instructions(Event::SecretBid, Some(reveal.source.uid), reactions);
        Ok(())
    })
}

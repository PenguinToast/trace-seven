//! The signed total and the first debit answer different questions.
//! A saved split may predate separation of the stages. Its original
//! amount is still binding, never an arbitrary partial payment.
use super::*;
use trace7_cards::{
    Cost,
    behavior::{Branch, Decision, Payment},
};

/// A card can ask either player to pay. Restricted credits belong to
/// the physical ability. An ordinary payment earns demand reactions only
/// when required by the Corp, even when its receipt names avoided damage.
#[derive(Clone, Copy)]
pub(crate) enum RunnerCharge {
    Ability(Uid),
    Interface {
        source: Uid,
        target: crate::InstallationId,
    },
    Ordinary(PaymentReason),
}

impl RunnerCharge {
    pub(crate) fn branch(source: Uid, branch: &Branch) -> Self {
        match branch.payment {
            Payment::Ability => Self::Ability(source),
            Payment::AvoidDamage { kind, amount } => Self::Ordinary(PaymentReason::AvoidDamage {
                kind,
                amount,
                clicks: branch.price.clicks,
            }),
            _ => Self::Ordinary(PaymentReason::Cost),
        }
    }

    /// An open Debit has no action left to execute. A fully assigned
    /// install allocation in the effect queue is checked separately.
    pub(super) fn mandatory(g: &Game, purpose: Purpose) -> Result<Self> {
        match purpose {
            Purpose::Ordinary => Ok(Self::Ordinary(PaymentReason::Cost)),
            Purpose::Ability(source) => Ok(match g.interface_balance(source)? {
                Some(target) => Self::Interface { source, target },
                None => Self::Ability(source),
            }),
            _ => Err(INVALID),
        }
    }

    pub(super) fn purpose(self) -> Purpose {
        match self {
            Self::Ability(uid) | Self::Interface { source: uid, .. } => Purpose::Ability(uid),
            Self::Ordinary(_) => Purpose::Ordinary,
        }
    }

    pub(crate) fn funds(self, g: &Game) -> i16 {
        available(g, self.purpose())
    }

    pub(crate) fn settle_clicks(self, g: &mut Game, clicks: u8) -> Result<()> {
        // The payment reason is also the compound receipt. A standalone
        // click instruction needs its own occurrence instead.
        match self {
            Self::Ordinary(PaymentReason::AvoidDamage {
                clicks: included, ..
            }) if included == clicks => g.spend_included_clicks(clicks),
            _ => g.spend_instruction(crate::Side::Runner, clicks),
        }
    }

    pub(crate) fn settle(self, g: &mut Game, owner: crate::Side, cost: i16) -> Result<()> {
        match self {
            Self::Ability(uid) => ability_pay(g, uid, cost),
            Self::Interface { source, target } => {
                g.consume_interface_sacrifice(source, target)?;
                crate::run::interface::Sacrifice::Installed(target).with_fee(g, source, cost)
            }
            Self::Ordinary(reason) if owner == crate::Side::Corp => demand_for(g, cost, reason),
            Self::Ordinary(_) => debit(g, cost),
        }
    }
}

pub(super) enum Quote {
    Now(Purpose, i16),
    AfterMovement(crate::PrintId, i16),
    CopiedBreak { source: Uid, base: i16, total: i16 },
}

impl Quote {
    pub(super) fn full(&self) -> (Purpose, i16) {
        match *self {
            Self::Now(purpose, cost) => (purpose, cost),
            Self::AfterMovement(id, cost) => (Purpose::Install(id), cost),
            Self::CopiedBreak { source, total, .. } => (Purpose::Ability(source), total),
        }
    }

    pub(super) fn upfront(&self) -> Option<(Purpose, i16)> {
        match *self {
            Self::Now(..) => Some(self.full()),
            Self::AfterMovement(..) => None,
            Self::CopiedBreak { source, base, .. } => Some((Purpose::Ability(source), base)),
        }
    }

    pub(super) fn authorizes(&self, purpose: Purpose, cost: i16) -> bool {
        let debit = (purpose, cost);
        debit == self.full() || Some(debit) == self.upfront()
    }
}

pub(super) fn quote(g: &Game, action: &Action) -> Option<Quote> {
    use Quote::Now;
    if let Some(bid) = g.prompt_bid(action) {
        use crate::terms::Contest;
        return match bid.contest {
            Contest::Trace => Some(Now(Purpose::Trace, bid.credits)),
            Contest::Psi => Some(Now(Purpose::Ordinary, bid.credits)),
            // Wagers pay after the guess and never open funding before reveal.
            Contest::Exact | Contest::Parity => None,
        };
    }
    if let Action::Play { uid, .. } = *action
        && g.side == Runner
        && g.piece(uid)
            .is_some_and(|p| crate::runner::discount::available(g, p).is_some())
    {
        return None;
    }
    if let Some(crate::runner::Pending::CombinedPump { source, fee, .. }) = g.runner_pending
        && let Action::Runner(crate::runner::Choice::Amount(n)) = *action
    {
        return Some(Now(Purpose::Ability(source), n.saturating_add(fee)));
    }
    if let Some(pending) = &g.prevention {
        return pending
            .price(g, action)
            .map(|(uid, n)| Now(Purpose::Ability(uid), n));
    }
    if let Some(n) = crate::run::fees::amount(g, action) {
        return Some(Now(Purpose::Ordinary, n));
    }
    if *action == Action::Answer(true)
        && g.phase == crate::Phase::Run
        && let Some(crate::run::Window::RootFee { price, .. }) = g.run.as_ref().map(|r| r.phase)
    {
        return Some(Now(Purpose::Ordinary, price));
    }
    if *action == Action::RemoveTag {
        return Some(Now(Purpose::RemoveTag, g.remove_tag_price()));
    }
    if let Some((uid, n)) = crate::run::stealth_cost(g, action) {
        return Some(Now(Purpose::Stealth(uid), n));
    }
    if let Some(crate::runner::InstallQuote::Charge {
        print,
        credits,
        deferred,
    }) = crate::runner::install_quote(g, action)
    {
        return Some(if deferred {
            Quote::AfterMovement(print, credits)
        } else {
            Now(Purpose::Install(print), credits)
        });
    }
    if let Some((uid, n)) =
        crate::runner::ability_price(g, action).or_else(|| crate::run::bypass_price(g, action))
    {
        return Some(Now(Purpose::Ability(uid), n));
    }
    match *action {
        Action::Play { uid, cost } if g.side == Runner => {
            let print = g.piece(uid)?.id;
            if crate::definition(print).is_some_and(|d| d.variable_play_cost()) {
                return None;
            }
            Some(Now(event_purpose(print), cost))
        }
        Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(n)) if g.side == Runner => {
            crate::corp_extra::orders::runner_payment(g, n)
                .map(|(purpose, cost)| Now(purpose, cost))
        }
        Action::Encounter(
            Choice::FullBreak { uid, cost, .. }
            | Choice::Pump { uid, cost, .. }
            | Choice::Break { uid, cost, .. }
            | Choice::HostAccess { uid, cost }
            | Choice::RemoveAccess { uid, cost }
            | Choice::Alternate { uid, cost }
            | Choice::PerRow { uid, cost, .. },
        ) => Some(Now(Purpose::Ability(uid), cost)),
        Action::Encounter(Choice::Granted { uid, from, grant }) => {
            let (cost, stealth) = grant.payment(g, uid, from)?;
            Some(match crate::run::BreakFee::upfront(g, action) {
                Some(base) => Quote::CopiedBreak {
                    source: uid,
                    base,
                    total: cost,
                },
                None => Now(ability_funds(uid, stealth), cost),
            })
        }
        Action::Encounter(Choice::Interface(uid)) => {
            let price = g.manual_interface(uid, false)?;
            if !matches!(price.cost, trace7_cards::ice::InterfaceCost::Credits(_)) {
                return None;
            }
            Some(Now(Purpose::Ability(uid), g.interface_fee(price, false)))
        }
        Action::Encounter(Choice::CreditBreak(cost) | Choice::Pay(cost)) => {
            Some(Now(Purpose::Ordinary, cost))
        }
        Action::Encounter(Choice::Trash(cost)) => Some(Now(Purpose::Trash, cost)),
        Action::Encounter(Choice::Steal) => {
            let agenda = g.piece(g.accessed_card()?)?;
            Some(Now(Purpose::Ordinary, g.steal_quote(agenda).due.fee()))
        }
        Action::Ability { uid, index } => {
            let ability = g.printed_ability(g.piece(uid)?, index)?.ability;
            // The program picker authorizes the spend and supplies early intent.
            if ability.proposed_move().is_some() {
                return None;
            }
            match g.break_ability_cost(ability) {
                Cost::Pay(cost) | Cost::TrashAndPay(cost) => Some(Now(Purpose::Ability(uid), cost)),
                Cost::ClickAndAbilityPay(cost) if g.side == Runner => {
                    Some(Now(Purpose::Ability(uid), cost))
                }
                Cost::ClickAndPay(cost) => Some(Now(Purpose::Ordinary, cost)),
                Cost::Stealth(cost) => Some(Now(Purpose::Stealth(uid), cost)),
                _ => None,
            }
        }
        Action::Select(_) if g.side == Runner => {
            let Effect::Inspect(trace7_cards::selection::Inspection::Save { price, .. }) =
                g.prompt?.effect
            else {
                return None;
            };
            Some(Now(Purpose::Ordinary, price))
        }
        Action::Answer(yes) => {
            let prompt = g.prompt?;
            if yes && let Effect::ExtraAccessForHost { cost, .. } = prompt.effect {
                return Some(Now(Purpose::Ability(prompt.source), cost));
            }
            if yes && let Effect::OfferExtraBreak(price) = prompt.effect {
                return Some(Now(Purpose::Ability(prompt.source), price));
            }
            let Effect::Resolve(event) = prompt.effect else {
                return None;
            };
            let Decision::Choose(choice) = g.decision_for(prompt.source, event).ok()? else {
                return None;
            };
            let branch = choice.branch(yes);
            Some(Now(
                RunnerCharge::branch(prompt.source, branch).purpose(),
                branch.price.credits,
            ))
        }
        _ => None,
    }
}

//! Optional grip costs resolve before the normal install or event payment.
//! A target can become affordable after the paid card's own trash reactions.
use super::{After, Choice, INVALID, Pending, ask, install};
use crate::{Action, Game, Phase, Piece, Result, Side, Uid, definition, effects::Task, pay};
use serde::{Deserialize, Serialize};
use trace7_cards::{Condition, Definition, Modifier};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Destination {
    Install,
    Virus,
    Event { basic: bool, from: crate::Location },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Payment {
    pub source: Uid,
    incoming: Incoming,
    pub amount: i16,
    pub(crate) optional: bool,
    destination: Destination,
    resume: (Phase, Side),
}

/// A play or install selected from a pile still belongs to that pile until
/// the cost resolves. Only effects that have already moved their target
/// (a search, for example) need to carry a detached piece through the pick.
#[derive(Clone, Debug, Serialize, Deserialize)]
enum Incoming {
    Grip(Uid),
    Heap(Uid),
    Hosted { uid: Uid, host: Uid },
    Detached(Piece),
}

impl Incoming {
    fn piece<'a>(&'a self, g: &'a Game) -> Option<&'a Piece> {
        match self {
            Self::Grip(uid) => g.runner.hand.iter().find(|p| p.uid == *uid),
            Self::Heap(uid) => g.runner.discard.iter().find(|p| p.uid == *uid),
            Self::Hosted { uid, host } => g
                .hosted
                .iter()
                .find(|p| p.uid == *uid && p.host == Some(*host)),
            Self::Detached(piece) => Some(piece),
        }
    }

    fn take(self, g: &mut Game) -> Result<Piece> {
        match self {
            Self::Detached(piece) => Ok(piece),
            Self::Grip(uid) | Self::Heap(uid) | Self::Hosted { uid, .. } => {
                self.piece(g).ok_or(INVALID)?;
                let mut p = g.take(uid)?;
                p.host = None;
                p.faceup = true;
                Ok(p)
            }
        }
    }
}

fn source(g: &Game) -> Option<(Uid, i16)> {
    if g.runner_state.free_install {
        return None;
    }
    g.rig
        .iter()
        .filter(|p| p.faceup && p.used != Some(g.serial))
        .find_map(|p| {
            let amount = definition(p.id)?.modifiers.iter().find_map(|m| match *m {
                Modifier::TrashForDiscount(n) => Some(n),
                _ => None,
            })?;
            (!g.suppressed(p.uid)).then_some((p.uid, amount))
        })
}

fn required(rule: &Definition) -> usize {
    rule.requires
        .iter()
        .chain(rule.pay_requires)
        .find_map(|c| match *c {
            Condition::OtherCardsInGrip(n, _) => Some(usize::from(n)),
            _ => None,
        })
        .unwrap_or(0)
}

fn payout(p: &Piece) -> (i16, usize) {
    definition(p.id)
        .and_then(|d| {
            d.modifiers.iter().find_map(|m| match *m {
                Modifier::GripTrashReward { gain, draw } => Some((gain, usize::from(draw))),
                _ => None,
            })
        })
        .unwrap_or_default()
}

fn candidates<'a>(g: &'a Game, p: &Piece) -> impl Iterator<Item = (&'a Piece, i16)> {
    let target = p.uid;
    let required = definition(p.id).map_or(0, required);
    let held = usize::from(g.runner.hand.iter().any(|q| q.uid == target));
    let remaining = g.runner.hand.len().saturating_sub(held + 1);
    g.runner.hand.iter().filter_map(move |q| {
        if q.uid == target {
            return None;
        }
        let (funds, draw) = payout(q);
        let draws = draw.min(g.runner.deck.len()).min(g.runner_draw_limit());
        (remaining + draws >= required).then_some((q, funds))
    })
}

pub(crate) fn draws_after_payment(g: &Game, n: u8) -> bool {
    if source(g).is_none() {
        return false;
    }
    g.runner.hand.iter().any(|p| {
        let draws = payout(p)
            .1
            .min(g.runner.deck.len())
            .min(g.runner_draw_limit());
        g.runner.hand.len().saturating_sub(2) + draws >= usize::from(n)
    })
}

pub(crate) fn funding(g: &Game, p: &Piece) -> i16 {
    let Some((_, amount)) = source(g) else {
        return 0;
    };
    // Only the discount is capped. Income from the sacrificed card may
    // still fund the additional payment.
    let reduction = if p.id.card().kind == crate::Kind::Event {
        amount.min(install::price(g, p).base)
    } else {
        amount
    };
    candidates(g, p)
        .map(|(_, funds)| reduction.saturating_add(funds))
        .max()
        .unwrap_or(0)
}

/// Even when no credits can be discounted, the Runner may sacrifice a
/// card before paying. Defer credit allocation until that choice closes.
pub(crate) fn available(g: &Game, piece: &Piece) -> Option<(Uid, i16)> {
    source(g).filter(|_| candidates(g, piece).next().is_some())
}

pub(crate) fn from_pile(
    g: &mut Game,
    uid: Uid,
    from: crate::Location,
    destination: Destination,
) -> Result<()> {
    let incoming = match from {
        crate::Location::Hand => Incoming::Grip(uid),
        crate::Location::Discard => Incoming::Heap(uid),
        crate::Location::Hosted => Incoming::Hosted {
            uid,
            host: g
                .hosted
                .iter()
                .find(|p| p.uid == uid)
                .and_then(|p| p.host)
                .ok_or(INVALID)?,
        },
        _ => {
            let mut piece = g.take(uid)?;
            piece.host = None;
            Incoming::Detached(piece)
        }
    };
    offer(g, incoming, destination)
}

pub(super) fn detached_install(g: &mut Game, incoming: Piece) -> Result<()> {
    offer(g, Incoming::Detached(incoming), Destination::Install)
}

fn offer(g: &mut Game, incoming: Incoming, destination: Destination) -> Result<()> {
    let piece = incoming.piece(g).ok_or(INVALID)?;
    let Some((source, amount)) = available(g, piece) else {
        if matches!(destination, Destination::Install) {
            return install_offer(g, incoming, false);
        }
        return complete(g, incoming, destination, 0);
    };
    let optional = match destination {
        Destination::Install | Destination::Virus => install::can_pay(g, piece, 0),
        Destination::Event { .. } => {
            enough_cards(g, &incoming, piece) && install::cost(g, piece) <= pay::event(g, piece.id)
        }
    };
    let payment = Payment {
        incoming,
        destination,
        source,
        amount,
        optional,
        resume: (g.phase, g.side),
    };
    ask(g, Pending::DiscountCost(Box::new(payment)))
}

/// Only real counters are eligible. Shared counters contribute to an active
/// program's abilities but must be removed from their physical holder.
pub(super) fn virus(g: &Game, p: &Piece) -> Option<i16> {
    if g.runner_state.virus_offer_resolved == Some(p.uid) || g.runner_state.free_install {
        return None;
    }
    definition(p.id)?.modifiers.iter().find_map(|m| match *m {
        Modifier::InstallForVirus(n) if g.installed().any(|q| q.virus > 0) => Some(n),
        _ => None,
    })
}

fn install_offer(g: &mut Game, incoming: Incoming, deferred: bool) -> Result<()> {
    let piece = incoming.piece(g).ok_or(INVALID)?;
    let Some(amount) = virus(g, piece) else {
        let piece = incoming.take(g)?;
        return install::after_discount(g, piece, deferred);
    };
    // Lock this copy's price before calculating whether the player can
    // decline. Its preview discount now only applies if they pay the cost.
    let source = piece.uid;
    g.runner_state.virus_offer_resolved = Some(source);
    let payment = Payment {
        source,
        amount,
        optional: install::can_pay(g, incoming.piece(g).ok_or(INVALID)?, 0),
        incoming,
        destination: Destination::Virus,
        resume: (g.phase, g.side),
    };
    ask(g, Pending::DiscountCost(Box::new(payment)))
}

fn enough_cards(g: &Game, incoming: &Incoming, piece: &Piece) -> bool {
    let held = usize::from(matches!(incoming, Incoming::Grip(_)));
    definition(piece.id).is_some_and(|d| g.runner.hand.len() >= required(d) + held)
}

impl Payment {
    pub fn target<'a>(&'a self, g: &'a Game) -> Option<&'a Piece> {
        self.incoming.piece(g)
    }

    pub(super) fn detached(&self) -> Option<&Piece> {
        match &self.incoming {
            Incoming::Detached(p) => Some(p),
            _ => None,
        }
    }

    pub fn is_virus(&self) -> bool {
        matches!(self.destination, Destination::Virus)
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        if self.is_virus() {
            out.extend(
                g.installed()
                    .filter(|p| p.virus > 0)
                    .map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
        } else if let Some(target) = self.target(g) {
            out.extend(candidates(g, target).map(|(p, _)| Action::Runner(Choice::Pick(p.uid))));
        }
        if self.optional {
            out.push(Action::Runner(Choice::Pass));
        }
    }

    pub(super) fn apply(self, g: &mut Game, choice: &Choice) -> Result<()> {
        (g.phase, g.side) = self.resume;
        if self.is_virus() {
            match *choice {
                Choice::Pass if self.optional => (),
                Choice::Pick(uid) if g.installed().any(|p| p.uid == uid && p.virus > 0) => {
                    g.change_virus(uid, -1)?;
                    g.runner_state.install_discount =
                        g.runner_state.install_discount.saturating_add(self.amount);
                }
                _ => return Err(INVALID),
            }
            let piece = self.incoming.take(g)?;
            return install::after_discount(g, piece, true);
        }
        match *choice {
            Choice::Pass if self.optional => complete(g, self.incoming, self.destination, 0),
            Choice::Pick(uid)
                if candidates(g, self.target(g).ok_or(INVALID)?).any(|(p, _)| p.uid == uid) =>
            {
                g.piece_mut(self.source).ok_or(INVALID)?.used = Some(g.serial);
                g.queue
                    .push(Task::RunnerAfter(After::DiscountCost(Box::new(self))));
                g.trash_as_cost(uid)
            }
            _ => Err(INVALID),
        }
    }

    pub(super) fn resume(self, g: &mut Game) -> Result<()> {
        complete(g, self.incoming, self.destination, self.amount)
    }
}

/// Preserve the active copies at payment, before the event can alter play.
/// A combined quote is valid only if all of its parts explain the charge.
fn event_reductions(g: &Game, p: &Piece, paid: i16) -> Option<(i16, Vec<(crate::Source, i16)>)> {
    let base = p.id.card().cost?;
    if paid >= base {
        return None;
    }
    let mut left = base;
    let mut parts = Vec::new();
    for (active, n) in install::event_discounts(g) {
        if left > 0 && n > 0 {
            let amount = left.min(n);
            parts.push((crate::Source::from(active), -amount));
            left -= amount;
        }
    }
    (left == paid).then_some((base, parts))
}

fn complete(g: &mut Game, incoming: Incoming, destination: Destination, amount: i16) -> Result<()> {
    let basic = matches!(destination, Destination::Event { basic: true, .. });
    if matches!(destination, Destination::Install | Destination::Virus) {
        g.runner_state.install_discount = g.runner_state.install_discount.saturating_add(amount);
        if amount == 0 || install::can_pay(g, incoming.piece(g).ok_or(INVALID)?, 0) {
            return install_offer(g, incoming, true);
        }
        g.runner_state.install_discount = 0;
    } else {
        let piece = incoming.piece(g).ok_or(INVALID)?;
        let cost = install::price(g, piece).discounted(amount);
        if amount == 0 || cost <= pay::event(g, piece.id) && enough_cards(g, &incoming, piece) {
            let piece = incoming.take(g)?;
            let quote = if g.activity.is_some() && amount == 0 && g.play_tax() == 0 {
                event_reductions(g, &piece, cost)
            } else {
                None
            };
            let depth = g.queue.len();
            if definition(piece.id).is_some_and(|d| !d.pay_extra.is_empty()) {
                // Hold the payment reactions until the additional costs have
                // resolved. The same continuation survives an interrupted pick.
                g.queue.push(Task::CostObservers(Vec::new()));
            }
            pay::event_pay(g, piece.id, cost)?;
            let payment_reactions = depth..g.queue.len();
            let Destination::Event { from, .. } = destination else {
                return Err(INVALID);
            };
            let played = piece.uid;
            g.play_with_costs(piece, None, false, from)?;
            // The event is now in the resolving zone. Its payment
            // reactions (including any further choices) must finish
            // before quoting a run toll or executing its printed text.
            g.queue.before_play(payment_reactions);
            if let Some((base, parts)) = quote
                && let Some(activity) = &mut g.activity
                && let Some(receipt) = activity
                    .events
                    .iter()
                    .rev()
                    .find(
                        |e| matches!(e.fact,crate::Occurrence::Played{card,..} if card.uid==played),
                    )
                    .map(|e| e.id)
            {
                activity
                    .modifiers
                    .extend(parts.into_iter().map(|(source, amount)| {
                        crate::ModifierChange::Price {
                            receipt,
                            base,
                            paid: cost,
                            source: Some(source),
                            amount,
                        }
                    }));
            }
            return if basic { g.after_action() } else { Ok(()) };
        }
    }
    // A contingent income/draw may have been declined. The sacrifice
    // and clicks stand, but the unaffordable card remains in its pile.
    let uid = incoming.piece(g).ok_or(INVALID)?.uid;
    let heap = g.runner_state.heap_install.take() == Some(uid)
        || matches!(
            destination,
            Destination::Event {
                from: crate::Location::Discard,
                ..
            }
        );
    if let Incoming::Detached(mut piece) = incoming {
        if heap {
            g.runner.discard.push(piece);
        } else {
            piece.faceup = false;
            g.runner.hand.push(piece);
        }
    }
    match destination {
        Destination::Install | Destination::Virus => super::finish(g),
        Destination::Event { basic: true, .. } => g.after_action(),
        Destination::Event { basic: false, .. } => Ok(()),
    }
}

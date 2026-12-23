//! Optional grip costs resolve before the normal install or event payment.
//! A target can become affordable after the paid card's own trash reactions.
use super::{After, Choice, INVALID, Pending, ask, install};
use crate::{Action, Game, Phase, Piece, Result, Side, Uid, definition, effects::Task, pay};
use serde::{Deserialize, Serialize};
use trace7_cards::Modifier;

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
    let required =
        definition(p.id).map_or(0, trace7_cards::Definition::required_other_cards_in_grip);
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
            // A detached copy may have completed a search before funding.
            // Preserve an already authorized allocation on resumed actions.
            let deferred = matches!(incoming, Incoming::Detached(_)) && g.funding.is_none();
            return install_offer(g, incoming, deferred);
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
    definition(piece.id)
        .is_some_and(|d| g.runner.hand.len() >= d.required_other_cards_in_grip() + held)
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

/// Preserve the active copies at payment, before additional costs can
/// change the rig. The play announcement may come several decisions later.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EventDiscount {
    base: i16,
    paid: i16,
    parts: Vec<(crate::Source, i16)>,
}

impl EventDiscount {
    pub(crate) fn record(self, g: &mut Game, owner: Option<crate::EventRef>) {
        g.record_discount(owner, self.base, self.paid, 0, &self.parts);
    }
}

/// A combined quote is valid only if all of its parts explain the charge.
fn event_reductions(g: &Game, p: &Piece, paid: i16) -> Option<EventDiscount> {
    let base = p.id.card().cost?;
    if paid >= base {
        return None;
    }
    let mut left = base;
    let mut parts = Vec::new();
    for (active, n) in install::event_discounts(g) {
        if left > 0 && n > 0 {
            let amount = left.min(n);
            parts.push((crate::Source::from(active), amount));
            left -= amount;
        }
    }
    (left == paid).then_some(EventDiscount { base, paid, parts })
}

/// The event has left its original pile. A funding answer may only settle
/// this play, never repeat the search, sacrifice, discount or click costs.
/// Keep the quoted price, since leaving the heap can change its modifiers.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct EventPayment {
    pub(crate) card: Piece,
    pub(crate) cost: i16,
    terms: PlayTerms,
    discount: Option<EventDiscount>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum PlayTerms {
    Normal { basic: bool, from: crate::Location },
    WaiveAdditional,
}

impl PlayTerms {
    /// A grant changes the action cost, not who chooses a variable price.
    /// Leave the physical copy in its original or staged zone through X.
    pub(crate) fn begin(self, g: &mut Game, uid: Uid) -> Result<()> {
        let id = g.piece(uid).ok_or(INVALID)?.id;
        if definition(id).is_some_and(|d| d.variable_play_cost()) {
            if matches!(self, Self::Normal { basic: true, .. }) {
                g.after_action()?;
            }
            return crate::corp_extra::orders::choose_amount(g, uid);
        }
        match self {
            Self::Normal { basic, from } => {
                if basic && from == crate::Location::Discard {
                    g.runner_state.heap_install = Some(uid);
                }
                from_pile(g, uid, from.clone(), Destination::Event { basic, from })
            }
            Self::WaiveAdditional => {
                let card = g.take(uid)?;
                let cost = install::printed_cost(g, id);
                pay::fund_event(
                    g,
                    EventPayment {
                        card,
                        cost,
                        terms: self,
                        discount: None,
                    },
                )
            }
        }
    }
}

impl EventPayment {
    pub(crate) fn finish(self, g: &mut Game) -> Result<()> {
        let (basic, from, waived) = match self.terms {
            PlayTerms::Normal { basic, from } => (basic, from, false),
            PlayTerms::WaiveAdditional => (false, crate::Location::Other, true),
        };
        let depth = g.queue.len();
        if !waived && definition(self.card.id).is_some_and(|d| !d.pay_extra.is_empty()) {
            // Hold the payment reactions until the additional costs have
            // resolved. The same continuation survives an interrupted pick.
            g.queue.push(Task::CostObservers(Vec::new()));
        }
        pay::play(g, (&self.card).into(), self.cost)?;
        let payment_reactions = depth..g.queue.len();
        g.play_with_terms(self.card, None, waived, from, self.discount, None)?;
        // Resolve spending reactions before pricing a run toll or running
        // the printed effects, including when a grant waived extra costs.
        g.queue.before_play(payment_reactions);
        if basic { g.after_action() } else { Ok(()) }
    }
}

fn complete(g: &mut Game, incoming: Incoming, destination: Destination, amount: i16) -> Result<()> {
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
            let Destination::Event { basic, from } = destination else {
                return Err(INVALID);
            };
            return pay::fund_event(
                g,
                EventPayment {
                    card: piece,
                    cost,
                    terms: PlayTerms::Normal { basic, from },
                    discount: quote,
                },
            );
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

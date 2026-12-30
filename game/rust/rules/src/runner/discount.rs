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

/// The sacrifice commits the amount and the copy that earned it. The
/// installation, event or X question can outlive that copy's public handle.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct EarnedReduction {
    source: Uid,
    pub(crate) amount: i16,
    // Older saves and signatures contain just the physical UID and amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earned_at: Option<(crate::PrintId, u64)>,
}

impl EarnedReduction {
    fn new(source: &Piece, amount: i16) -> Self {
        Self {
            source: source.uid,
            amount,
            earned_at: Some((source.id, source.handle)),
        }
    }

    pub(super) fn owner(self) -> Option<crate::Source> {
        let (print, handle) = self.earned_at?;
        Some(crate::Source {
            uid: self.source,
            print,
            handle,
        })
    }

    pub(crate) fn signed(self) -> Self {
        Self {
            earned_at: None,
            ..self
        }
    }
}

/// This continuation can only finish the purchase. The optional choice
/// and its return window stay on disk for readers that saved a Payment.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Paid {
    #[serde(flatten)]
    earned: EarnedReduction,
    incoming: Incoming,
    destination: Destination,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    suspended: Option<install::Suspended>,
    optional: bool,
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

fn source(g: &Game, terms: &install::Terms) -> Option<(Uid, i16)> {
    if terms.free() {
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
    use trace7_cards::economy::TrashReward;
    match definition(p.id).and_then(|d| d.trash_reward()) {
        Some(TrashReward::Gain(n)) => (n, 0),
        Some(TrashReward::Draw(n)) => (0, n.into()),
        None => (0, 0),
    }
}

fn candidates<'a>(g: &'a Game, p: &Piece) -> impl Iterator<Item = (&'a Piece, i16)> {
    let required =
        definition(p.id).map_or(0, trace7_cards::Definition::required_other_cards_in_grip);
    eligible_sacrifices(g, Some(p.uid), required)
}

/// Print-only restrictions describe an ordinary play from the grip. A
/// specific hosted or heap copy leaves every card in the grip available.
fn other_cards(g: &Game, incoming: Option<Uid>) -> usize {
    let held = incoming.is_none_or(|uid| g.runner.hand.iter().any(|p| p.uid == uid));
    g.runner.hand.len().saturating_sub(usize::from(held))
}

fn eligible_sacrifices(
    g: &Game,
    incoming: Option<Uid>,
    required: usize,
) -> impl Iterator<Item = (&Piece, i16)> {
    let remaining = other_cards(g, incoming).saturating_sub(1);
    g.runner.hand.iter().filter_map(move |q| {
        if Some(q.uid) == incoming {
            return None;
        }
        let (funds, draw) = payout(q);
        let draws = draw.min(g.runner.deck.len()).min(g.runner_draw_limit());
        (remaining + draws >= required).then_some((q, funds))
    })
}

pub(crate) fn covers_grip_cost(g: &Game, incoming: Option<Uid>, required: u8) -> bool {
    let required = usize::from(required);
    other_cards(g, incoming) >= required
        || source(g, &g.runner_state.installation).is_some()
            && eligible_sacrifices(g, incoming, required).next().is_some()
}

/// A preview can count a possible sacrifice. Only actual credits can
/// pay a mandatory fee. A prior activation competes for those credits
/// even when the ordinary price has already fallen to zero.
#[derive(Clone, Copy, Default)]
pub(super) struct Funding {
    pub reduction: i16,
    pub credit_change: i16,
}

impl Funding {
    pub(super) fn preview(g: &Game, p: &Piece, discount: i16, reserved: i16) -> Self {
        Self::with_terms(g, p, &g.runner_state.installation, discount, reserved)
    }

    pub(super) fn with_terms(
        g: &Game,
        p: &Piece,
        terms: &install::Terms,
        discount: i16,
        reserved: i16,
    ) -> Self {
        let mut funding = Self {
            reduction: discount,
            credit_change: -reserved,
        };
        if let Some((_, amount)) = source(g, terms)
            && let Some(income) = candidates(g, p).map(|(_, funds)| funds).max()
        {
            funding.reduction = funding.reduction.saturating_add(amount);
            if income > 0 && pay::pool_available(g) {
                funding.credit_change = funding.credit_change.saturating_add(income);
            }
        }
        funding
    }

    pub(super) fn covers(self, price: &install::Price, credits: i16) -> bool {
        self.required(price) <= i32::from(credits)
    }

    /// A possible grip reward can lower the threshold for entering the
    /// action. It isn't an account that the Runner already has available.
    pub(super) fn required(self, price: &install::Price) -> i32 {
        i32::from(price.discounted(self.reduction)) - i32::from(self.credit_change)
    }
}

pub(crate) fn event_offer(g: &Game, p: &Piece) -> Option<i16> {
    let quote = g.runner_state.installation.event_quote(g, p);
    quote.cost.filter(|_| quote.blocker.is_none())
}

/// Even when no credits can be discounted, the Runner may sacrifice a
/// card before paying. Defer credit allocation until that choice closes.
pub(crate) fn available(g: &Game, piece: &Piece) -> Option<(Uid, i16)> {
    source(g, &g.runner_state.installation).filter(|_| candidates(g, piece).next().is_some())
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
        return complete(g, incoming, destination, None);
    };
    let optional = match destination {
        Destination::Install | Destination::Virus => install::can_pay(g, piece, Funding::default()),
        Destination::Event { .. } => {
            enough_cards(g, piece) && install::cost(g, piece) <= pay::event(g, piece.id)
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
pub(super) fn virus(g: &Game, p: &Piece, terms: &install::Terms) -> Option<i16> {
    if terms.virus_answered(p.uid) || terms.free() {
        return None;
    }
    definition(p.id)?.modifiers.iter().find_map(|m| match *m {
        Modifier::InstallForVirus(n) if super::virus::installed(g).next().is_some() => Some(n),
        _ => None,
    })
}

fn install_offer(g: &mut Game, incoming: Incoming, deferred: bool) -> Result<()> {
    let piece = incoming.piece(g).ok_or(INVALID)?;
    let Some(amount) = virus(g, piece, &g.runner_state.installation) else {
        let piece = incoming.take(g)?;
        return install::after_discount(g, piece, deferred);
    };
    // Lock this copy's price before calculating whether the player can
    // decline. Its preview discount now only applies if they pay the cost.
    let source = piece.uid;
    g.runner_state.installation.answer_virus(source)?;
    let payment = Payment {
        source,
        amount,
        optional: install::can_pay(g, incoming.piece(g).ok_or(INVALID)?, Funding::default()),
        incoming,
        destination: Destination::Virus,
        resume: (g.phase, g.side),
    };
    ask(g, Pending::DiscountCost(Box::new(payment)))
}

fn enough_cards(g: &Game, piece: &Piece) -> bool {
    definition(piece.id)
        .is_some_and(|d| other_cards(g, Some(piece.uid)) >= d.required_other_cards_in_grip())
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
            out.extend(super::virus::installed(g).map(|p| Action::Runner(Choice::Pick(p.uid))));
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
                Choice::Pick(uid) if super::virus::installed(g).any(|p| p.uid == uid) => {
                    g.change_virus(uid, -1)?;
                    let source = self.incoming.piece(g).map(crate::Source::from);
                    g.runner_state.installation.reduce(source, self.amount);
                }
                _ => return Err(INVALID),
            }
            let piece = self.incoming.take(g)?;
            return install::after_discount(g, piece, true);
        }
        match *choice {
            Choice::Pass if self.optional => complete(g, self.incoming, self.destination, None),
            Choice::Pick(uid)
                if candidates(g, self.target(g).ok_or(INVALID)?).any(|(p, _)| p.uid == uid) =>
            {
                let serial = g.serial;
                let source = g.piece_mut(self.source).ok_or(INVALID)?;
                source.used = Some(serial);
                let paid = Paid {
                    earned: EarnedReduction::new(source, self.amount),
                    incoming: self.incoming,
                    suspended: matches!(self.destination, Destination::Install)
                        .then(|| install::Suspended::take(&mut g.runner_state)),
                    destination: self.destination,
                    optional: self.optional,
                    resume: self.resume,
                };
                g.queue
                    .push(Task::RunnerAfter(After::DiscountCost(Box::new(paid))));
                // The install itself may be a reaction. Give trash triggers
                // their own return point, then restore the install's before
                // resuming payment. The queue resolves last-in first-out.
                if let Some(resume) = g.runner_state.return_to.take() {
                    g.queue
                        .push(Task::RunnerAfter(After::ResumeReaction(resume)));
                }
                g.trash_as_cost(uid)
            }
            _ => Err(INVALID),
        }
    }
}

impl Paid {
    pub fn target<'a>(&'a self, g: &'a Game) -> Option<&'a Piece> {
        self.incoming.piece(g)
    }

    pub(super) fn resume(self, g: &mut Game) -> Result<()> {
        if let Some(outer) = self.suspended {
            outer.resume(&mut g.runner_state)?;
        }
        complete(g, self.incoming, self.destination, Some(self.earned))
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
    pub(super) fn from_quote(q: crate::terms::PriceQuote) -> Option<Self> {
        (!q.parts.is_empty()).then(|| Self {
            base: q.base,
            paid: q.paid,
            parts: q
                .parts
                .into_iter()
                .filter_map(|(source, n)| Some((source?, -n)))
                .collect(),
        })
    }

    pub(crate) fn record(self, g: &mut Game, owner: Option<crate::EventRef>) {
        g.record_discount(owner, self.base, self.paid, 0, &self.parts);
    }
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
    /// Paid grants and direct plays offer the same grip cost before X.
    /// A search grant that explicitly waives additional costs bypasses it.
    pub(crate) fn begin(self, g: &mut Game, uid: Uid) -> Result<()> {
        match self {
            Self::Normal { basic, from } => {
                from_pile(g, uid, from.clone(), Destination::Event { basic, from })
            }
            Self::WaiveAdditional => {
                let id = g.piece(uid).ok_or(INVALID)?.id;
                if definition(id).is_some_and(|d| d.variable_play_cost()) {
                    return crate::corp_extra::orders::choose_amount(g, uid);
                }
                let card = g.take(uid)?;
                let (cost, discount) = install::event_charge(g, &card, None, true, None)?;
                pay::fund_event(
                    g,
                    EventPayment {
                        card,
                        cost,
                        terms: self,
                        discount,
                    },
                )
            }
        }
    }
}

impl EventPayment {
    pub(crate) fn finish(self, g: &mut Game) -> Result<()> {
        self.settle(g, None)
    }

    fn settle(self, g: &mut Game, quote: Option<&trace7_cards::orders::Quote>) -> Result<()> {
        let (basic, from, waived) = match self.terms {
            PlayTerms::Normal { basic, from } => (basic, from, false),
            PlayTerms::WaiveAdditional => (false, crate::Location::Other, true),
        };
        let rule = definition(self.card.id).ok_or(INVALID)?;
        let source = (&self.card).into();
        let price = crate::resolution::cost::debit(|g| pay::play(g, source, self.cost));
        let play = |g: &mut Game, payment: crate::resolution::Boundary| {
            let start = g.boundary();
            g.play_with_terms(self.card, None, waived, from, self.discount, quote)?;
            // Keep the additional costs above the payment reactions and
            // the announcement below both, including after an interruption.
            payment.before_play(g, start);
            Ok(())
        };
        if crate::effects::additional_play_cost(rule, waived, quote) {
            price.finish_with(g, play)?;
        } else {
            let caller = price.pay(g)?;
            play(g, caller)?;
        }
        if basic { g.after_action() } else { Ok(()) }
    }
}

/// Funding for X was authorized against the amount action. Settle it with
/// the same play and observer ordering as a fixed price, without reoffering
/// a sacrifice or funding choice.
pub(crate) fn pay_variable(
    g: &mut Game,
    uid: Uid,
    x: i16,
    quote: &trace7_cards::orders::Quote,
    waived: bool,
    reduction: Option<EarnedReduction>,
) -> Result<()> {
    let terms = if waived {
        PlayTerms::WaiveAdditional
    } else {
        PlayTerms::Normal {
            basic: false,
            from: g.location_before_move(uid),
        }
    };
    let cost = quote.pay.ok_or("Missing event price")?;
    let (quoted, discount) =
        install::event_charge(g, g.piece(uid).ok_or(INVALID)?, Some(x), waived, reduction)?;
    if cost != quoted {
        return Err("Event amount disagrees with its payment terms");
    }
    let mut card = g.take(uid)?;
    card.host = None;
    card.faceup = true;
    EventPayment {
        card,
        cost,
        terms,
        discount,
    }
    .settle(g, Some(quote))
}

fn complete(
    g: &mut Game,
    incoming: Incoming,
    destination: Destination,
    reduction: Option<EarnedReduction>,
) -> Result<()> {
    let amount = reduction.map_or(0, |r| r.amount);
    if matches!(destination, Destination::Install | Destination::Virus) {
        if let Some(r) = reduction {
            // The sacrifice is paid. Even if the observer has since left
            // the rig, that payment continues to belong to this install.
            g.runner_state.installation.reduce(r.owner(), amount);
        }
        if amount == 0 || install::can_pay(g, incoming.piece(g).ok_or(INVALID)?, Funding::default())
        {
            return install_offer(g, incoming, true);
        }
    } else {
        let piece = incoming.piece(g).ok_or(INVALID)?;
        let (cost, discount) = install::event_charge(g, piece, None, false, reduction)?;
        if reduction.is_none() || cost <= pay::event(g, piece.id) && enough_cards(g, piece) {
            let Destination::Event { basic, from } = destination else {
                return Err(INVALID);
            };
            if definition(piece.id).is_some_and(|d| d.variable_play_cost()) {
                let uid = piece.uid;
                if basic {
                    g.after_action()?;
                }
                return crate::corp_extra::orders::choose_amount_with(g, uid, reduction);
            }
            let piece = incoming.take(g)?;
            return pay::fund_event(
                g,
                EventPayment {
                    card: piece,
                    cost,
                    terms: PlayTerms::Normal { basic, from },
                    discount,
                },
            );
        }
    }
    // A contingent income/draw may have been declined. The sacrifice
    // and clicks stand, but the unaffordable card remains in its pile.
    let uid = incoming.piece(g).ok_or(INVALID)?.uid;
    let heap = g.runner_state.installation.selected_from_heap(uid)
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
        Destination::Install | Destination::Virus => {
            g.runner_state.cancel_install();
            super::finish(g)
        }
        Destination::Event { basic: true, .. } => g.after_action(),
        Destination::Event { basic: false, .. } => Ok(()),
    }
}

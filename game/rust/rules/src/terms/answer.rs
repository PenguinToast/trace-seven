//! Facts known when a player answers. A confirmation can pay for one
//! access, a zero can be an actual selection and a refusal can apply to
//! several copies. Do not infer any of those from the shape of a button.
use crate::{
    Action, Effect, Game, Uid,
    corp_extra::orders::Choice as Corp,
    run,
    runner::{Choice as Runner, Pending},
};
use trace7_cards::reactions::Decline;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, serde::Serialize)]
pub enum DeclineScope {
    Trashes,
    Card,
    Encounter,
    Window,
    Faceup,
}

impl DeclineScope {
    pub fn mode(self) -> &'static str {
        match self {
            Self::Trashes => "skip-trashes",
            Self::Card => "skip-card",
            Self::Encounter => "skip-encounter",
            Self::Window => "skip-window",
            Self::Faceup => "skip-faceup",
        }
    }
}

/// The maximum on a card can be zero for a free optional ability.
/// Virus counters set a limit, they are not a power-counter cost.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AccessOffer {
    Free,
    One,
    Power(u8),
    Virus(i16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessReply {
    Free(bool),
    Power(u8),
    Virus(i16),
}

impl AccessReply {
    pub fn extra(self) -> i16 {
        match self {
            Self::Free(yes) => i16::from(yes),
            Self::Power(n) => i16::from(n),
            Self::Virus(n) => n,
        }
    }

    pub fn power(self) -> u8 {
        if let Self::Power(n) = self { n } else { 0 }
    }
}

impl AccessOffer {
    pub(crate) fn power(g: &Game, source: Uid, cost: u8) -> Self {
        use trace7_cards::PowerChoice;
        let choice = g
            .piece(source)
            .and_then(|p| g.ability_text(p))
            .map_or(PowerChoice::ConfirmOne, |d| d.power_choice);
        match (cost, choice) {
            (0, _) => Self::Free,
            (1, PowerChoice::ConfirmOne) => Self::One,
            (max, _) => Self::Power(max),
        }
    }

    pub(crate) fn virus(g: &Game, source: Uid) -> Option<Self> {
        Some(Self::Virus(g.viruses(g.piece(source)?).saturating_sub(1)))
    }

    pub(crate) fn options(self, out: &mut Vec<Action>) {
        let amounts = |n| (0..=n).map(|v| Action::Runner(Runner::Amount(v)));
        match self {
            Self::Free => out.extend([true, false].map(|yes| Action::Runner(Runner::Confirm(yes)))),
            Self::One => out.extend([false, true].map(|yes| Action::Runner(Runner::Confirm(yes)))),
            Self::Power(max) => out.extend(amounts(i16::from(max))),
            Self::Virus(max) => out.extend(amounts(max)),
        }
    }

    pub(crate) fn choose(self, answer: &Runner) -> Option<AccessReply> {
        match (self, answer) {
            (Self::Free, Runner::Confirm(yes)) => Some(AccessReply::Free(*yes)),
            (Self::One, Runner::Confirm(yes)) => Some(AccessReply::Power(u8::from(*yes))),
            (Self::Power(max), Runner::Amount(n)) if (0..=i16::from(max)).contains(n) => {
                Some(AccessReply::Power(*n as u8))
            }
            (Self::Virus(max), Runner::Amount(n)) if (0..=max).contains(n) => {
                Some(AccessReply::Virus(*n))
            }
            _ => None,
        }
    }
}

/// The response determines the consent. Only the acting seat's projection
/// may name its source. Prompts about two alternatives are not refusals.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reply {
    Confirm(bool),
    Both(bool),
    Amount(i16),
    Decline,
    Skip(DeclineScope),
    Deposit(i16),
    Access(AccessReply),
    Prevent(usize),
}

/// Normalized value recorded in a replay. The live signed confirmation
/// is still a confirmation even when its consequence has a quantity.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplyValue {
    Answer(bool),
    Amount(i16),
    Mode(&'static str),
}

impl Reply {
    pub fn value(self) -> Option<ReplyValue> {
        use ReplyValue::*;
        Some(match self {
            Self::Confirm(yes) | Self::Access(AccessReply::Free(yes)) => Answer(yes),
            Self::Access(a) => Amount(a.extra()),
            Self::Both(gain) => Mode(Self::sequence(gain)),
            Self::Amount(n) | Self::Deposit(n) => Amount(n),
            Self::Decline => Answer(false),
            Self::Skip(scope) => Mode(scope.mode()),
            Self::Prevent(n) => Amount(n.try_into().ok()?),
        })
    }

    pub fn sequence(gain_first: bool) -> &'static str {
        if gain_first { "gain-draw" } else { "draw-gain" }
    }
}

impl Game {
    pub fn access_reply(&self, c: &Runner) -> Option<(Uid, AccessReply)> {
        let (uid, offer) = match *self.runner_pending.as_ref()? {
            Pending::AccessPower { source, cost } => {
                (source, AccessOffer::power(self, source, cost))
            }
            Pending::AccessVirus { source } => (source, AccessOffer::virus(self, source)?),
            _ => return None,
        };
        Some((uid, offer.choose(c)?))
    }

    /// Resolve the issuer of this decision before projecting it to a seat.
    /// A parent prompt may be suspended under a child or prevention.
    pub fn reply_source(&self, a: &Action) -> Option<Uid> {
        if let Some((source, _)) = self.decline_scope(a) {
            return Some(source);
        }
        match a {
            Action::Runner(_) => self.runner_pending.as_ref()?.decision_source(),
            Action::Encounter(_) => self.run.as_ref()?.focus,
            Action::Prevent(_) | Action::Answer(_) if self.prevention.is_some() => {
                Some(self.prevention.as_ref()?.plan(self, a).ok()?.0.uid)
            }
            Action::Answer(_) => self
                .prompt
                .map(|p| p.source)
                .or_else(|| Some(self.answer_origin()?.0)),
            Action::CorpChoice(_) | Action::Both(_) | Action::Deposit(_) => {
                Some(self.prompt?.source)
            }
            _ => None,
        }
    }

    /// Grouped declines already carry their rule scope in the command,
    /// except for Archives where the currently offered tools supply it.
    pub fn decline_scope(&self, a: &Action) -> Option<(Uid, DeclineScope)> {
        use DeclineScope::*;
        Some(match a {
            Action::CorpChoice(Corp::SkipWindow { source, scope, .. }) => (
                *source,
                match scope {
                    Decline::Copies(_) => Window,
                    Decline::Trashes(_) => Trashes,
                },
            ),
            Action::Runner(Runner::SkipEncounterCopies(uid))
            | Action::Encounter(run::Choice::SkipBypasses(uid)) => (*uid, Encounter),
            Action::Encounter(run::Choice::SkipFaceup(uid)) => (*uid, Faceup),
            Action::Runner(Runner::SkipArchiveCopies(uid)) => (*uid, Card),
            Action::Runner(Runner::SkipProtectionCopies { source, .. }) => (*source, Window),
            Action::Answer(false) if self.prevention.is_none() => {
                let prompt = self.prompt?;
                let (Effect::OfferArchiveRemoval { target, .. }
                | Effect::OfferArchiveHost { target }) = prompt.effect
                else {
                    return None;
                };
                if !self.archives_alternates(target).0 {
                    return None;
                }
                (prompt.source, Card)
            }
            _ => return None,
        })
    }

    pub fn reply(&self, a: &Action) -> Option<Reply> {
        if let Some((_, scope)) = self.decline_scope(a) {
            return Some(Reply::Skip(scope));
        }
        Some(match a {
            Action::Runner(c @ (Runner::Amount(_) | Runner::Confirm(_))) => {
                if let Some((_, answer)) = self.access_reply(c) {
                    Reply::Access(answer)
                } else if let Runner::Confirm(yes) = c {
                    Reply::Confirm(*yes)
                } else if let Runner::Amount(n) = c {
                    Reply::Amount(*n)
                } else {
                    return None;
                }
            }
            Action::Answer(yes) | Action::Runner(Runner::Install(yes)) => Reply::Confirm(*yes),
            Action::Both(yes) => Reply::Both(*yes),
            Action::CorpChoice(Corp::Amount(n) | Corp::Pay(n)) => Reply::Amount(*n),
            Action::Deposit(n) => Reply::Deposit(*n),
            Action::Prevent(n) => Reply::Prevent(*n),
            Action::Runner(Runner::Decline | Runner::Pass)
            | Action::CorpChoice(Corp::Decline)
            | Action::Encounter(run::Choice::Decline | run::Choice::BypassDecline) => {
                Reply::Decline
            }
            _ => return None,
        })
    }
}

impl Game {
    /// Some instructions spend directly, without electing a funding account.
    /// Their operands complete the activated or funded amounts on this edge.
    /// An amount used as input (X, a deposit, a transfer, or a quantity of
    /// damage) is a price only if its instruction actually charges it.
    pub(super) fn instruction_amounts(
        &self,
        a: &Action,
        credits: Option<i16>,
        clicks: Option<u8>,
        legacy: bool,
    ) -> (Option<i16>, Option<u8>) {
        use trace7_cards::{CorpEffect as C, Orders as O};
        if self.prevention.is_some() {
            // A suspended parent prompt cannot bill its interrupt.
            return (credits, clicks);
        }
        let prompt = self.prompt.map(|p| p.effect);
        if let Some(branch) = self.answer_branch(a) {
            let price = branch.price;
            // Earlier portable answers counted clicks lost on prevention
            // toward the price. Match the precise saved consequence only.
            let n = if legacy {
                price.clicks.max(branch.click_loss())
            } else {
                price.clicks
            };
            return (
                credits.or((price.credits > 0).then_some(price.credits)),
                clicks.or((n > 0).then_some(n)),
            );
        }
        match (a, prompt) {
            (Action::Runner(Runner::Confirm(true)), _)
                if !legacy
                    && matches!(
                        self.runner_pending,
                        Some(Pending::InstallFromHeap {
                            offer: crate::runner::HeapOffer::SpendClick,
                            ..
                        })
                    ) =>
            {
                return (credits, Some(1));
            }
            (Action::Select(_), Some(Effect::Aside(trace7_cards::selection::Aside::Pick)))
                if !legacy && self.aside_second() =>
            {
                return (credits, Some(1));
            }
            (Action::Answer(true), Some(Effect::ClickToBypass)) => {
                return (
                    credits,
                    self.run_bypass()
                        .and_then(|l| l.click_prompt)
                        .map(|(n, _)| n),
                );
            }
            (Action::Encounter(run::Choice::Spend(n)), _) => {
                return (
                    credits,
                    (legacy || !self.encounter_click_loss(*n)).then_some(*n),
                );
            }
            (
                Action::Answer(true),
                Some(Effect::Corp(C::Orders(O::PayToSearch(n))) | Effect::RezOrTrash(n)),
            ) => {
                return (credits.or((!legacy || n > 0).then_some(n)), clicks);
            }
            (Action::CorpChoice(Corp::Pay(n)), _) => {
                return (credits.or((!legacy || *n > 0).then_some(*n)), clicks);
            }
            (_, Some(Effect::Corp(C::Orders(O::SwapIce(Some(n))))))
                if !legacy && matches!(a, Action::Select(_)) =>
            {
                return (credits, Some(n));
            }
            _ => {}
        }
        if !legacy && credits.is_none() {
            return (self.direct_charge(a), clicks);
        }
        (credits, clicks)
    }

    fn direct_charge(&self, a: &Action) -> Option<i16> {
        use crate::corp_extra::{orders, selection};
        use trace7_cards::{
            CorpEffect as C, Orders as O, Selection as S,
            orders::{RezWaiver, modes::Benefit},
            selection::{Destination, Inspection, Passing, RunInstruction, RunnerPile},
        };
        if self.prompt.is_none() && *a == Action::Answer(true) {
            return self.run.as_ref()?.corp_toll();
        }
        let p = self.prompt?;
        Some(match (a, p.effect) {
            (
                Action::Answer(true),
                Effect::RunInstruction(RunInstruction::Protect { cost, .. }),
            )
            | (
                Action::Answer(true),
                Effect::Corp(
                    C::OfferExposure {
                        prevent: true,
                        price: cost,
                        ..
                    }
                    | C::SelectCards(S::ReplaceNetWithCore(cost)),
                ),
            ) => cost,
            (Action::Answer(true), Effect::Corp(C::Orders(O::PayOrAccess { fee, .. }))) => fee,
            (
                Action::Answer(true),
                Effect::Corp(C::Orders(O::RezAndIntercept) | C::SelectCards(S::InterruptRez)),
            ) => self.discounted_rez_cost(self.piece(p.source)?, 0)?,
            (Action::Answer(true), Effect::Corp(C::Orders(O::ConfirmAdditionalRez(n)))) => {
                self.discounted_rez_cost(self.piece(p.source)?, n)?
            }
            (Action::Answer(true), Effect::Corp(C::Orders(O::OfferRez))) => {
                self.waived_rez(self.piece(p.source)?, RezWaiver::CreditCosts)?
                    .cost
            }
            (
                Action::Answer(true),
                Effect::OnPass {
                    ice,
                    offer: Passing::RezOrReturn,
                },
            ) => run::at_pass::quote(self, ice)?,
            (Action::Answer(true), Effect::RequireRez(uid)) => {
                self.discounted_rez_cost(self.piece(uid)?, 0)?
            }
            (
                Action::Answer(true),
                Effect::Corp(C::SelectCards(S::OptionalRez { uid, discount })),
            ) => self.discounted_rez_cost(self.piece(uid)?, discount)?,
            (
                Action::Select(uid),
                Effect::Corp(
                    C::Orders(O::RezForDiscount(n) | O::DiscountIceRez(n))
                    | C::SelectCards(
                        S::ChooseRez(n) | S::WakeIce(n) | S::DiscountedIce { discount: n, .. },
                    ),
                ),
            ) => self.discounted_rez_cost(self.piece(*uid)?, n)?,
            (Action::Select(uid), Effect::Corp(C::DenyRunWithRez { selected: None })) => {
                self.discounted_rez_cost(self.piece(*uid)?, 0)?
            }
            (Action::Select(uid), Effect::Corp(C::DiscountedSubtypeRez)) => {
                crate::corp_extra::discounted_rezzes(self)
                    .find(|(id, _)| id == uid)?
                    .1
            }
            (Action::Select(uid), Effect::RunnerPile(RunnerPile::CorpRez)) => {
                self.waived_rez(self.piece(*uid)?, RezWaiver::RezCost)?.cost
            }
            (Action::Answer(_) | Action::Select(_), Effect::RezPayment(cost)) => {
                self.rez_payment_price(p.source, cost, a)?
            }
            (
                Action::Select(_),
                Effect::Corp(
                    C::OptionalPaidAdvance(n) | C::SelectCards(S::OfferPaidRootAdvancement(n)),
                ),
            )
            | (Action::Select(_), Effect::Inspect(Inspection::PlacePaid(n))) => n,
            (Action::Select(_), Effect::Corp(C::SelectCards(S::Installed { .. }))) => {
                let Destination::PayToAdvance(n) = selection::target(self, p.source)?.destination
                else {
                    return None;
                };
                n.into()
            }
            (Action::CorpChoice(Corp::Mode(id)), Effect::Corp(C::Orders(O::Modes(_)))) => {
                let Benefit::PayToPurge(n) = orders::modes::menu(self, p.source)?.benefit(*id)?
                else {
                    return None;
                };
                (self.corp.credits >= n).then_some(n)?
            }
            (
                Action::CorpChoice(Corp::Amount(paid)),
                Effect::Corp(C::SelectCards(S::ExposureCost(cost))),
            ) if *paid != 0 => cost,
            (
                Action::CorpChoice(Corp::Amount(n)),
                Effect::Corp(C::Orders(O::DivideDiscount { .. })),
            ) => self.replacement.as_ref()?.cost_with_allowance(*n),
            (Action::CorpChoice(Corp::Amount(n)), Effect::Corp(C::Orders(O::ChooseAmount)))
                if self.side.is_corp() =>
            {
                let (terms, budget) = orders::amount(self, p.source)?;
                terms.quote_for(budget, *n)?.pay?
            }
            (
                Action::CorpChoice(Corp::Amount(n)),
                Effect::Corp(
                    C::PayToBottomGrip { .. }
                    | C::SelectCards(S::PayToBoostIce(_))
                    | C::Orders(O::ChooseAdvancement(_) | O::BuyIcePower),
                ),
            ) => *n,
            _ => return None,
        })
    }
}

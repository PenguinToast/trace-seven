//! A grant replaces the basic play action. Its text says which of the
//! remaining costs the selected card owes. Where the card comes from,
//! which copies qualify and when to shuffle still belong to its caller.
use crate::{Action, Effect, Game, Kind, Piece, Uid, definition, runner};
use serde::Serialize;
use trace7_cards::{
    CorpEffect as C, Orders as O, Removal,
    selection::{RunnerPile as R, Selection as S, StackChoice},
};

#[derive(Clone, Copy, PartialEq, Serialize)]
enum Waiver {
    BasicClick,
    AdditionalCosts,
    AllCosts,
}

#[derive(Clone, Copy, Serialize)]
pub(crate) struct Grant {
    waiver: Waiver,
    pub(crate) remove: Option<Removal>,
}

/// A proposal can still change at an optional sacrifice or an X decision.
/// Bind the advertised amount without treating it as a final debit.
#[derive(Clone, Copy, Serialize)]
pub(crate) struct Quote {
    pub(crate) grant: Grant,
    pub(crate) clicks: u8,
    pub(crate) credits: i16,
    proposed: bool,
}

impl Quote {
    pub(crate) fn fixed(self) -> Option<i16> {
        (!self.proposed).then_some(self.credits)
    }
}

impl Grant {
    const BASIC: Self = Self {
        waiver: Waiver::BasicClick,
        remove: None,
    };
    pub(crate) const ADDITIONAL: Self = Self {
        waiver: Waiver::AdditionalCosts,
        remove: None,
    };
    const FREE: Self = Self {
        waiver: Waiver::AllCosts,
        remove: None,
    };

    fn corp(effect: C) -> Option<Self> {
        match effect {
            C::PlayCurrent
            | C::SelectCards(S::GrantedPlay | S::Alliance)
            | C::Orders(
                O::PlayOrInstallAtThreat(_) | O::PlayOperations { .. } | O::PlayNonterminal,
            ) => Some(Self::BASIC),
            C::Orders(O::PlayTopOperations(_)) => Some(Self::ADDITIONAL),
            C::SelectCards(S::PaidTransaction) => Some(Self {
                remove: Some(Removal::Cleanup),
                ..Self::BASIC
            }),
            C::SelectCards(S::ArchiveOperation) => Some(Self {
                remove: Some(Removal::Cleanup),
                ..Self::FREE
            }),
            _ => None,
        }
    }

    pub(crate) fn pile(rule: R) -> Option<Self> {
        match rule {
            R::ExtraEvent | R::PlayHeld | R::ReplayEvent { free: false } => Some(Self::BASIC),
            R::ReplayEvent { free: true } => Some(Self::FREE),
            _ => None,
        }
    }

    pub(crate) fn waive_additional(self) -> bool {
        self.waiver != Waiver::BasicClick
    }

    pub(crate) fn free(self) -> bool {
        self.waiver == Waiver::AllCosts
    }

    pub(crate) fn operation(g: &Game, effect: C, card: &Piece) -> Option<Quote> {
        if card.id.card().kind != Kind::Operation {
            return None;
        }
        Self::corp(effect)?.quote(g, card)
    }

    pub(crate) fn event(self, g: &Game, card: &Piece) -> Option<Quote> {
        if card.id.card().kind != Kind::Event {
            return None;
        }
        self.quote(g, card)
    }

    fn quote(self, g: &Game, card: &Piece) -> Option<Quote> {
        let kind = card.id.card().kind;
        let clicks = if self.waive_additional() {
            0
        } else {
            g.play_clicks(card.id).saturating_sub(1)
        };
        if !g.can_play_with_costs(card, clicks, self.waive_additional()) {
            return None;
        }
        let variable = definition(card.id)?.variable_play_cost();
        let (credits, proposed) = if self.free() {
            (0, false)
        } else if kind == Kind::Operation {
            // The operation's fixed charge (including any play tax) is
            // paid before asking for X. X has its own payment decision.
            let cost = g.operation_cost(card.id);
            if g.corp.credits < cost
                || variable
                    && !g
                        .corp
                        .hand
                        .iter()
                        .chain(&g.corp.deck)
                        .chain(&g.corp.resolving)
                        .any(|p| p.uid == card.uid)
            {
                return None;
            }
            (cost, false)
        } else if self.waive_additional() {
            let cost = runner::printed_cost(g, card.id);
            if cost > crate::pay::event(g, card.id) {
                return None;
            }
            (cost, variable)
        } else {
            let price = runner::discount::event_offer(g, card)?;
            (
                price,
                variable || runner::discount::available(g, card).is_some(),
            )
        };
        Some(Quote {
            grant: self,
            clicks,
            credits,
            proposed,
        })
    }
}

impl Game {
    pub(crate) fn granted_pick(&self, action: &Action) -> Option<(Uid, &Piece, Quote)> {
        let (source, card, quote) = match *action {
            Action::Select(uid) => {
                let (source, effect) = self
                    .ordinary_prompt()
                    .map(|p| (p.source, p.effect))
                    .or_else(|| self.start_question().map(|q| (q.source, q.instruction())))?;
                let card = self.piece(uid)?;
                let quote = match effect {
                    Effect::Corp(effect) => Grant::operation(self, effect, card)?,
                    Effect::RunnerPile(rule) => Grant::pile(rule)?.event(self, card)?,
                    _ => return None,
                };
                (source, card, quote)
            }
            Action::Runner(runner::Choice::Reveal(uid)) => {
                let runner::Pending::Stack {
                    source,
                    search: StackChoice::PlayMatching,
                    offer: false,
                } = self.runner_pending.as_ref()?
                else {
                    return None;
                };
                let card = self.piece(uid)?;
                (*source, card, Grant::ADDITIONAL.event(self, card)?)
            }
            _ => return None,
        };
        Some((source, card, quote))
    }

    /// Only fixed prices belong on the pick. A variable charge is
    /// accepted later, even if a click is due now.
    pub fn granted_price(&self, action: &Action) -> Option<(Option<i16>, u8)> {
        let (_, _, quote) = self.granted_pick(action)?;
        Some((quote.fixed(), quote.clicks))
    }

    /// Earlier puzzle writers copied nonzero amounts only for GrantedPlay.
    /// Preserve that edition's digest without consulting current UI fields.
    pub fn legacy_grant_price(&self, action: &Action) -> Option<(Option<i16>, Option<u8>)> {
        let (_, _, quote) = self.granted_pick(action)?;
        let printed = self
            .ordinary_prompt()
            .is_some_and(|p| p.effect == Effect::Corp(C::SelectCards(S::GrantedPlay)));
        Some((
            (printed && quote.credits != 0).then_some(quote.credits),
            (printed && quote.clicks != 0).then_some(quote.clicks),
        ))
    }
}

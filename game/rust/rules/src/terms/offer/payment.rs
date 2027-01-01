//! Durable terms for an elected payment. A Funding prompt has already
//! committed to one command. Alternatives, warnings, UX shortcuts and any
//! unrelated live menu fields must not invalidate it on a cold resume.
use super::*;

/// Keep unselected targets out of the committed price. A later target
/// choice signs its own physical copy, paid values and bound effect.
#[derive(Serialize)]
pub(super) struct Additional {
    costs: &'static [Effect],
    consequence: Option<(Option<trace7_cards::payment::Value>, Effect)>,
}

impl Additional {
    pub(super) fn for_play(d: &trace7_cards::Definition) -> Option<Self> {
        (!d.pay_extra.is_empty()).then(|| Self {
            costs: d.pay_extra,
            consequence: d.after_payment.map(|rule| rule.contract()),
        })
    }
}

/// The saved position authenticates the account allocations and the
/// pending instruction. This check additionally binds the rules consulted
/// again when that instruction resumes. Version the record if these terms
/// change. Optional extensions encode nothing for unrelated payments.
#[derive(Serialize)]
struct Payment<'a, Price, Activation, Answer, Steal> {
    action: &'a Action,
    cost: i16,
    price: Price,
    source: Option<Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bill_owner: Option<Source>,
    clicks: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    activation: Option<Activation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    answer: Option<Answer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    play: Option<&'static [Effect]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    additional: Option<Additional>,
    #[serde(skip_serializing_if = "Option::is_none")]
    install: Option<(Source, Option<Source>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    encounter: Option<Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    breaks: Option<BreakPayment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    steal: Option<Steal>,
}

// A discount can finish after the initial action has already resolved.
// Bind that specific placement without inventing another install action
// or changing the bytes of existing action commitments.
#[derive(Serialize)]
#[serde(untagged)]
enum Commitment<T> {
    Action(T),
    Placement {
        install: Source,
        host: Option<Source>,
        cost: i16,
    },
    Event {
        event: Source,
        cost: i16,
        play: &'static [Effect],
        additional: Option<Additional>,
    },
}

/// The paid batch in the position records the selected rows in order.
/// Changes in order of the available rows alone do not alter that consent.
#[derive(Serialize)]
struct BreakPayment {
    eligible: Vec<run::RowId>,
    printed: Vec<run::RowId>,
    limit: usize,
    max: usize,
    rate: crate::terms::BreakRate,
    pump: Option<(i16, i16, i16, trace7_cards::ice::BreakLimit)>,
}

impl BreakPayment {
    fn from_terms(run: &run::Run, terms: crate::terms::BreakTerms) -> Self {
        let rows = |positions: Vec<usize>| {
            let mut ids = positions
                .into_iter()
                .map(|i| run.row_id(i).expect("row in current break offer"))
                .collect::<Vec<_>>();
            ids.sort_unstable();
            ids
        };
        Self {
            eligible: rows(terms.eligible),
            printed: rows(terms.printed),
            limit: terms.limit,
            max: terms.max,
            rate: terms.rate,
            pump: terms.pump,
        }
    }
}

impl Game {
    /// The signed action and portable selector project the same granted
    /// play. The granting copy is rebound separately in each projection.
    pub fn grant_commitment(&self, action: &Action) -> Option<(Uid, impl Serialize + use<>)> {
        let (source, card, quote) = self.granted_pick(action)?;
        let rule = crate::definition(card.id)?;
        let additional = if quote.grant.waive_additional() {
            None
        } else {
            Additional::for_play(rule)
        };
        Some((source, (card.id, quote, additional)))
    }

    pub fn payment_v1(&self) -> Option<impl Serialize + '_> {
        let pending = self.funding.as_ref()?;
        if let Some(card) = pending.detached_event() {
            let definition = crate::definition(card.id)?;
            return Some(Commitment::Event {
                event: Source::from(card),
                cost: pending.cost,
                play: definition.play,
                additional: Additional::for_play(definition),
            });
        }
        if let Some(incoming) = pending.detached_install() {
            return Some(Commitment::Placement {
                install: Source::from(incoming),
                host: incoming.host.and_then(|u| self.piece(u)).map(Source::from),
                cost: pending.cost,
            });
        }
        let action = pending.committed_action()?;
        let answer = self.answer_branch(action).map(|branch| {
            (
                branch.mode(),
                branch.price.credits,
                branch.price.clicks,
                branch.payment,
            )
        });
        Some(Commitment::Action(self.payment_for(
            action,
            pending.cost,
            answer,
            self.steal_terms(action),
        )))
    }

    /// Choose the proof format from the suspended command, before resolving
    /// its print or terms. A missing branch cannot turn a card answer into
    /// an unrelated fee that also happens to use Action::Answer.
    pub fn requires_payment_v2(&self) -> bool {
        self.funding.as_ref().is_some_and(|pending| {
            pending.is_steal()
                || matches!(pending.committed_action(), Some(Action::Answer(_)))
                    && self.answer_origin().is_some()
        })
    }

    pub fn payment_v2(&self) -> Option<impl Serialize + '_> {
        if !self.requires_payment_v2() {
            return None;
        }
        let pending = self.funding.as_ref()?;
        let action = pending.committed_action()?;
        let answer = self
            .answer_branch(action)
            .map(|branch| branch.contract(self.side));
        let steal = self.steal_contract(action);
        if answer.is_none() && steal.is_none() {
            return None;
        }
        Some(self.payment_for(action, pending.cost, answer, steal))
    }

    fn payment_for<'a>(
        &'a self,
        action: &'a Action,
        cost: i16,
        answer: Option<impl Serialize + 'a>,
        steal: Option<impl Serialize + 'a>,
    ) -> impl Serialize + 'a {
        let source = self.offer_source(action).and_then(|uid| self.piece(uid));
        let terms = self.action_terms(action);
        let breaks = self.run.as_ref().and_then(|run| {
            let quote = terms.breaks?;
            Some(BreakPayment::from_terms(run, quote))
        });
        let install = self
            .runner_pending
            .as_ref()
            .and_then(|p| p.incoming())
            .map(|p| {
                (
                    Source::from(p),
                    p.host.and_then(|u| self.piece(u)).map(Source::from),
                )
            });
        let encounter = if matches!(action, Action::Encounter(_)) || breaks.is_some() {
            self.run
                .as_ref()
                .and_then(|r| r.ice)
                .and_then(|uid| self.piece(uid))
                .map(Source::from)
        } else {
            None
        };
        let play = match action {
            Action::Play { .. } => source.and_then(|p| crate::definition(p.id)),
            _ => None,
        };
        Payment {
            action,
            cost,
            price: pay::offered_payment(self, action),
            source: source.map(Source::from),
            bill_owner: self
                .funding
                .as_ref()
                .and_then(|p| p.bill_owner())
                .and_then(|uid| self.piece(uid))
                .map(Source::from),
            clicks: terms.clicks,
            activation: self.activation_offer(action, source),
            answer,
            play: play.map(|d| d.play),
            additional: play.and_then(Additional::for_play),
            install,
            encounter,
            breaks,
            steal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, table};

    #[test]
    fn changed_effect_blocks_the_same_ability_and_price_without_binding_unrelated_menus() {
        let mut g = table();
        g.active = crate::Side::Corp;
        g.side = g.active;
        g.corp.clicks = 3;
        let uid = install(&mut g, "prana_condenser");
        let action = Action::Ability { uid, index: 0 };
        let commitment = |g: &Game| {
            assert!(g.actions().contains(&action));
            serde_json::to_vec(&g.payment_for(&action, 0, None::<()>, None::<()>)).unwrap()
        };
        g.piece_mut(uid).unwrap().power = 1;
        let one = commitment(&g);
        let menu = g.actions();
        g.corp.hand.clear();
        assert_ne!(menu, g.actions());
        assert_eq!(commitment(&g), one);
        g.piece_mut(uid).unwrap().power = 2;
        assert_ne!(commitment(&g), one);
    }
}

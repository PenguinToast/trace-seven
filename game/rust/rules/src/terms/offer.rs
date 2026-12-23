//! Private terms for an authenticated choice. An option owns its own terms:
//! another option moving, being added, or disappearing does not rebind it.
use crate::{Action, Effect, Event, Game, Source, Uid, corp_extra::orders, pay, run, runner};
use serde::Serialize;
use trace7_cards::behavior::{Decision, Label};

mod payment;

impl Game {
    /// Amortized over the entire menu. Ordered selections are instructions,
    /// unlike the remaining alternatives in a trigger-order prompt.
    pub fn decision_scope(&self) -> impl Serialize + '_ {
        let run = self.run.as_ref().map(|r| {
            (
                &r.server, r.phase, r.position, r.source, r.ice, r.focus, r.access,
            )
        });
        let pending = self
            .runner_pending
            .as_ref()
            .filter(|p| !matches!(p, runner::Pending::Order { .. }));
        (
            self.side,
            self.active,
            self.phase,
            self.window(),
            run,
            self.prompt,
            self.legal_start_question(),
            pending,
            &self.replacement,
            &self.prevention,
            &self.selected,
            self.funding.as_ref().map(|p| p.terms(self)),
        )
    }

    /// Include the actual payment, even on effect selections whose cost
    /// depends on a target or an intervening reaction.
    pub fn offer_terms<'a>(&'a self, action: &'a Action) -> impl Serialize + 'a {
        use runner::{Choice, Pending};
        let source = self.offer_source(action).and_then(|uid| self.piece(uid));
        let mut review = match action {
            Action::Install { .. } => None, // already captured by click_terms
            _ => self.program_review(action),
        };
        if let Some(review) = &mut review {
            review.targets.sort_unstable();
        }
        let mut trigger = None;
        let mut reward = None;
        if let (Some(pending), Action::Runner(selection)) = (&self.runner_pending, action) {
            match (pending, selection) {
                (Pending::Order { .. }, _) => trigger = self.ordered_runner_trigger(selection),
                (Pending::Reward { source }, Choice::Amount(index)) => {
                    reward = self
                        .rewards(*source)
                        .and_then(|r| r.options.get(usize::try_from(*index).ok()?))
                        .map(|r| (r.mode, r.power, r.effect, r.requires_tag));
                }
                _ => {}
            }
        }
        let mode = if let Action::CorpChoice(orders::Choice::Mode(id)) = action {
            Some(id.name())
        } else {
            None
        };
        let extra_break = if matches!(action, Action::Answer(true)) {
            self.offered_break()
                .map(|b| (b.source, b.ice, b.price, b.eligible))
        } else {
            None
        };
        let steal = self.steal_terms(action);
        (
            action,
            source.map(Source::from),
            self.activation_offer(action, source),
            self.click_terms(action).canonical(self),
            pay::offered_payment(self, action),
            review,
            mode,
            self.answer_terms(action),
            (self.order_binding(action), trigger),
            reward,
            extra_break,
            steal,
            self.encounter_install_terms(action),
        )
    }

    fn steal_terms(&self, action: &Action) -> Option<(i16, u8, u8, u8, bool)> {
        if matches!(action, Action::Encounter(run::Choice::Steal)) {
            self.run
                .as_ref()
                .and_then(|r| self.piece(r.access?))
                .map(|p| {
                    let q = self.steal_quote(p);
                    (q.fee, q.clicks, q.net, q.taxes.grip, q.card_cost.is_some())
                })
        } else {
            None
        }
    }

    /// These prompts select a copy, but also commit to the firing ice,
    /// its destination and the price. A waived install can still carry
    /// a server tax. Inward placement instead ignores all costs.
    fn encounter_install_terms(&self, action: &Action) -> Option<impl Serialize + '_> {
        let r = self.run.as_ref()?;
        let (site, price) = match action {
            Action::Select(_) => self.fixed_ice_install()?,
            Action::Encounter(run::Choice::InstallIce(_)) => (self.inward_ice_install()?.0, 0),
            _ => return None,
        };
        let source = Source::from(self.piece(r.focus?)?);
        Some((r.install_source, source, site, price))
    }

    /// An ability slot can retain the same cost and unnamed mode after a
    /// rules change. Bind the effective print and instructions, including
    /// the amount captured before a trash cost removes the source.
    fn activation_offer(
        &self,
        action: &Action,
        source: Option<&crate::Piece>,
    ) -> Option<impl Serialize + use<>> {
        let p = source?;
        let (print, ability, grantor) = match *action {
            Action::Ability { index, .. }
            | Action::Encounter(run::Choice::PerRow { index, .. }) => {
                let print = self.ability_print(p);
                (print, Some(crate::definition(print)?.ability(index)?), None)
            }
            Action::Encounter(run::Choice::Granted { uid, from, grant }) => {
                let card = self.piece(from)?;
                let host = card
                    .host
                    .filter(|&id| id != uid)
                    .and_then(|id| self.piece(id));
                let ability = match grant {
                    run::Grant::Ability(index) | run::Grant::PerRow { index, .. } => {
                        Some(run::granted::ability(self, uid, from, index)?)
                    }
                    _ => None,
                };
                (
                    card.id,
                    ability,
                    Some((Source::from(card), host.map(Source::from))),
                )
            }
            _ => return None,
        };
        Some((
            print,
            ability.map(|a| a.contract(self.ability_counters(p))),
            grantor,
        ))
    }

    fn answer_terms(&self, action: &Action) -> Option<impl Serialize + use<>> {
        let Action::Answer(yes) = *action else {
            return None;
        };
        let (uid, event) = if let Some(prompt) = self.prompt {
            let Effect::Resolve(event) = prompt.effect else {
                return None;
            };
            (prompt.source, event)
        } else {
            (self.legal_start_question()?.source, Event::TurnStarted)
        };
        let Decision::Choose(choice) = self.decision_for(uid, event).ok()? else {
            return None;
        };
        let branch = choice.branch(yes);
        let mode = match &branch.label {
            Label::Mode { id, .. } => Some(*id),
            _ => None,
        };
        Some((
            mode,
            branch.price.credits,
            branch.price.clicks,
            branch.payment,
        ))
    }

    fn offer_source(&self, action: &Action) -> Option<Uid> {
        use runner::Choice;
        Some(match action {
            Action::Play { uid, .. }
            | Action::Install { uid, .. }
            | Action::Rez { uid, .. }
            | Action::Ability { uid, .. }
            | Action::Advance(uid)
            | Action::Score(uid)
            | Action::Trash(uid)
            | Action::Select(uid)
            | Action::Discard(uid)
            | Action::Runner(
                Choice::Pick(uid)
                | Choice::Host(uid)
                | Choice::Order(uid)
                | Choice::OrderPart(uid, _)
                | Choice::Trash(uid)
                | Choice::Replace(uid)
                | Choice::Reveal(uid),
            )
            | Action::CorpChoice(orders::Choice::OrderPart(uid, _))
            | Action::CorpChoice(orders::Choice::SkipWindow { source: uid, .. }) => *uid,
            Action::Encounter(
                run::Choice::Order(uid)
                | run::Choice::OrderPart(uid, _)
                | run::Choice::InstallIce(uid)
                | run::Choice::Root(uid)
                | run::Choice::Archives(uid)
                | run::Choice::Pump { uid, .. }
                | run::Choice::Break { uid, .. }
                | run::Choice::FullBreak { uid, .. }
                | run::Choice::PerRow { uid, .. }
                | run::Choice::Interface(uid)
                | run::Choice::Granted { uid, .. },
            ) => *uid,
            Action::Encounter(_) => self.run.as_ref()?.access?,
            _ => self.prompt?.source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, table};

    #[test]
    fn a_cash_out_is_bound_to_its_amount_even_when_the_slot_and_cost_are_unchanged() {
        let mut g = table();
        g.side = crate::Side::Corp;
        g.active = g.side;
        g.corp.clicks = 3;
        let uid = install(&mut g, "prana_condenser");
        let action = Action::Ability { uid, index: 0 };
        let terms = |g: &Game| {
            assert!(g.actions().contains(&action));
            serde_json::to_vec(&g.offer_terms(&action)).unwrap()
        };
        g.piece_mut(uid).unwrap().power = 1;
        let one = terms(&g);
        g.corp.credits += 1;
        assert_eq!(terms(&g), one);
        g.piece_mut(uid).unwrap().power = 2;
        assert_ne!(terms(&g), one);
    }

    #[test]
    fn host_order_is_cosmetic_but_another_copy_or_handle_is_a_new_offer() {
        let mut g = table();
        let first = install(&mut g, "palisade");
        install(&mut g, "palisade");
        g.runner.hand[0].id = crate::id("botulus").unwrap();
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Install { uid, .. } if *uid == g.runner.hand[0].uid))
            .unwrap();
        let terms = |g: &Game| serde_json::to_vec(&g.offer_terms(&action)).unwrap();
        let original = terms(&g);
        g.server_mut("hq").unwrap().ice.reverse();
        assert_eq!(terms(&g), original);
        g.piece_mut(first).unwrap().handle = g.next_handle;
        assert_ne!(terms(&g), original);
        g.server_mut("hq").unwrap().ice.pop();
        install(&mut g, "palisade");
        assert_ne!(terms(&g), original);
    }
}

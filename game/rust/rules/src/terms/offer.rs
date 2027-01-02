//! Private terms for an authenticated choice. An option owns its own terms:
//! another option moving, being added, or disappearing does not rebind it.
use crate::{Action, Effect, Game, Source, Uid, corp_extra::orders, pay, run, runner};
use serde::Serialize;
use trace7_cards::behavior::{Branch, Decision};

mod payment;

#[derive(Serialize)]
#[serde(untagged)]
enum CardTerm {
    Presence(bool),
    Cards(trace7_cards::StealCards),
}

/// A menu describes what is on offer. Accepting one of its actions also
/// commits the seat to the applicable choices about how it will be resolved.
/// Only an authorization crossing a policy refresh needs the latter.
pub struct ExecutionTerms<T> {
    offer: T,
    consent: Consent,
}

/// One activation binds its printed instructions, including any captured
/// amount, and the copy lending the ability. A portable script replaces
/// only the physical references. Keep the original tuple on the wire.
#[derive(Serialize)]
pub struct Activation<C, S = Source>(crate::PrintId, Option<C>, Option<(S, Option<S>)>);

impl<C> Activation<C> {
    pub fn portable<P>(self, visible: impl Fn(Uid) -> Option<P>) -> Option<Activation<C, P>> {
        let grant = match self.2 {
            None => None,
            Some((from, host)) => {
                let host = match host {
                    Some(copy) => Some(visible(copy.uid)?),
                    None => None,
                };
                Some((visible(from.uid)?, host))
            }
        };
        Some(Activation(self.0, self.1, grant))
    }
}

#[derive(Default, PartialEq, Serialize)]
struct Consent {
    funding: Option<Funding>,
    review: Option<InstallReview>,
    decline_rest_of_break: bool,
}

#[derive(PartialEq, Serialize)]
enum Funding {
    Smart,
    Manual,
}

/// A request for the next program is consumed on install. The standing
/// preference controls whether review stops once enough memory is free.
#[derive(PartialEq, Serialize)]
pub(crate) struct InstallReview {
    pub requested: bool,
    pub stop_when_fits: bool,
}

impl<T: Serialize> Serialize for ExecutionTerms<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // A policy-independent deferred action retains the ordinary offer
        // signature. For a sensitive action even Smart must be explicit.
        if self.consent == Consent::default() {
            self.offer.serialize(serializer)
        } else {
            (&self.offer, &self.consent).serialize(serializer)
        }
    }
}

// Extend the consent only for a choice that actually binds a cost. Other
// live keys retain the original action/row representation byte for byte.
#[derive(Serialize)]
#[serde(untagged)]
enum Contract<A, G, S = Source, U = Uid> {
    Plain(A),
    Play(A, payment::Additional),
    Grant(A, U, G),
    Cost(A, U, trace7_cards::payment::Payment, Effect),
    Trade(A, runner::TradeTerms<S>),
    Forfeit(A, S, trace7_cards::forfeit::Outcome, Option<Effect>),
    Prevention(A, S, trace7_cards::prevention::Plan),
    Bypass(A, S, trace7_cards::ice::BypassPayment),
    FollowUp(A, S, trace7_cards::FollowUp, Option<U>, i16),
    Trash(A, U, trace7_cards::ice::TrashTarget, bool),
    DeclineTrash(A, U, trace7_cards::ice::OnDecline),
}

impl<A, G> Contract<A, G> {
    /// The command already identifies the pick. Replace its live binding
    /// with a stable instruction name and translate every physical operand.
    /// A missing coordinate cannot downgrade an exact choice to a plain one.
    fn portable<P>(
        self,
        visible: impl Fn(Uid) -> Option<P>,
    ) -> Option<Contract<&'static str, G, P, P>> {
        use Contract::*;
        Some(match self {
            Plain(_) => Plain("plain"),
            Play(_, terms) => Play("play", terms),
            Grant(_, source, grant) => Grant("grant", visible(source)?, grant),
            Cost(_, source, paid, effect) => Cost("cost", visible(source)?, paid, effect),
            Trade(_, trade) => Trade("trade", trade.portable(visible)?),
            Forfeit(_, source, outcome, next) => {
                Forfeit("forfeit", visible(source.uid)?, outcome, next)
            }
            Prevention(_, source, plan) => Prevention("prevention", visible(source.uid)?, plan),
            Bypass(_, source, price) => Bypass("bypass", visible(source.uid)?, price),
            FollowUp(_, source, rule, bypass, bank) => FollowUp(
                "followUp",
                visible(source.uid)?,
                rule,
                match bypass {
                    Some(uid) => Some(visible(uid)?),
                    None => None,
                },
                bank,
            ),
            Trash(_, source, target, cost) => Trash("trash", visible(source)?, target, cost),
            DeclineTrash(_, source, outcome) => {
                DeclineTrash("declineTrash", visible(source)?, outcome)
            }
        })
    }
}

impl Game {
    /// Fixed amounts authorized by the current selection. A click can
    /// introduce a later payment decision (e.g. choosing a swap target).
    /// An earlier activation can likewise leave a bill on this choice.
    pub fn selected_price(&self, action: &Action) -> (Option<i16>, Option<u8>) {
        self.selection_from(action, &self.action_terms(action))
    }

    pub(crate) fn selection_from(
        &self,
        action: &Action,
        terms: &super::ActionTerms,
    ) -> (Option<i16>, Option<u8>) {
        let (credits, clicks) = self.quoted_amounts(action, terms);
        self.instruction_amounts(action, credits, clicks, false)
    }

    /// Amounts carried in the original puzzle selector. The old spelling
    /// can only verify an existing recording, never authorize a payment.
    pub fn legacy_selector_price(&self, action: &Action) -> (Option<i16>, Option<u8>) {
        let (credits, clicks) = self.quoted_amounts(action, &self.action_terms(action));
        self.instruction_amounts(action, credits, clicks, true)
    }

    fn quoted_amounts(
        &self,
        action: &Action,
        terms: &super::ActionTerms,
    ) -> (Option<i16>, Option<u8>) {
        // A run event's destination is an instruction. The next answer
        // accepts its live surcharge without spending another basic click.
        if matches!(action, Action::Runner(_))
            && let Some(price) = run::fees::selected(self, action)
        {
            return (Some(price.credits), Some(price.clicks));
        }
        let payment = || pay::offered_payment(self, action).map(|(_, n)| n);
        if let Some(install) = self.server_quote(action, 0) {
            return (install.credits, terms.clicks);
        }
        let credits = match action {
            // The direct offer still signs its proposed amount. A host,
            // discount, replacement or X choice can leave the charge open.
            Action::Install { server: None, .. } => payment(),
            Action::Ability { .. } if terms.activation => payment(),
            Action::Select(_) => self
                .prompt
                .and_then(|p| {
                    let Effect::Corp(trace7_cards::CorpEffect::Orders(
                        trace7_cards::Orders::AdvanceLocal,
                    )) = p.effect
                    else {
                        return None;
                    };
                    Some(
                        orders::outstanding_advance_cost(self, p.source)
                            .and_then(|c| c.credits())
                            .unwrap_or(0),
                    )
                })
                .or(terms.credits)
                .or_else(payment),
            _ => terms.credits.or_else(payment),
        };
        (credits.filter(|&n| n >= 0), terms.clicks)
    }

    /// An ordinary command needs no extra terms. If an instruction has
    /// terms, require every subject to be representable for this author.
    pub fn recorded_instruction<P: Serialize>(
        &self,
        action: &Action,
        visible: impl Fn(Uid) -> Option<P>,
    ) -> crate::Result<Option<impl Serialize>> {
        // Rewards and mid-encounter installs occupy separate fields of the
        // live signature. They are mutually exclusive instructions here.
        #[derive(Serialize)]
        enum Instruction<C, R, P> {
            Choice(C),
            Reward(P, R),
            Install(trace7_cards::ice::InstallFrom, P, String, i16),
        }
        let subject = |uid| visible(uid).ok_or("Missing instruction subject");
        let contract = self.choice_contract(action);
        Ok(Some(if !matches!(contract, Contract::Plain(_)) {
            Instruction::Choice(
                contract
                    .portable(visible)
                    .ok_or("Missing instruction subject")?,
            )
        } else if let Some((source, reward)) = self.reward_terms(action) {
            Instruction::Reward(subject(source)?, reward)
        } else if let Some((origin, source, server, credits)) = self.encounter_install_terms(action)
        {
            Instruction::Install(origin, subject(source.uid)?, server.to_owned(), credits)
        } else {
            return Ok(None);
        }))
    }

    fn choice_contract<'a>(
        &self,
        action: &'a Action,
    ) -> Contract<impl Serialize + use<'a>, impl Serialize + use<>> {
        let binding = self.offer_binding(action);
        if let Action::Answer(true) = action
            && let Some(prompt) = self.prompt
            && prompt.effect == Effect::FollowUpRun
            && let Some(run) = &self.run
            && let Some(next) = run.spec.follow_up
            && let Some(source) = self.piece(prompt.source)
        {
            let bypass = run
                .run_effects()
                .last_encountered
                .filter(|_| next.bypass_last);
            return Contract::FollowUp(binding, Source::from(source), next, bypass, source.credits);
        }
        if let Some(run) = &self.run
            && matches!(
                run.phase,
                run::Window::SelectTrash | run::Window::TrashProgram
            )
            && let (Some(source), Some(rule)) = (run.focus, run.trash)
        {
            match action {
                Action::Select(_) | Action::Encounter(run::Choice::TrashProgram) => {
                    let cost = rule.alternative.as_cost();
                    return Contract::Trash(binding, source, rule.target, cost);
                }
                Action::Encounter(run::Choice::Decline | run::Choice::EndRun) => {
                    if let Some(otherwise) = rule.alternative.decline() {
                        return Contract::DeclineTrash(binding, source, otherwise);
                    }
                }
                _ => (),
            }
        }
        if let Action::Encounter(mode) = action
            && let Some(run) = &self.run
            && let Some(payment) = run.bypass_payment(self, *mode)
            && let Some(source) = run.focus.and_then(|uid| self.piece(uid))
        {
            return Contract::Bypass(binding, Source::from(source), payment);
        }
        if let Some(pending) = &self.prevention
            && let Ok((source, plan)) = pending.plan(self, action)
        {
            return Contract::Prevention(binding, Source::from(source), plan);
        }
        if let Action::Answer(true) = action
            && let Some(prompt) = self.prompt
            && let Effect::PreventEncounter(cost) = prompt.effect
            && let Some(source) = self.piece(prompt.source)
            && let Ok(plan) = cost.plan(source.power)
        {
            return Contract::Prevention(binding, Source::from(source), plan);
        }
        if let Some(prompt) = self.prompt
            && let Effect::Forfeit(request) = prompt.effect
            && let Some((source, outcome, next)) = self.forfeit_terms(
                prompt.source,
                request,
                matches!(action, Action::Answer(false)),
            )
        {
            return Contract::Forfeit(binding, source, outcome, next);
        }
        if let Some(trade) = self.trade_offer(action) {
            return Contract::Trade(binding, trade);
        }
        if let Some((source, terms)) = self.grant_commitment(action) {
            return Contract::Grant(binding, source, terms);
        }
        if let Action::Play { uid, .. } = action
            && let Some(terms) = self
                .piece(*uid)
                .and_then(|p| crate::definition(p.id))
                .and_then(payment::Additional::for_play)
        {
            return Contract::Play(binding, terms);
        }
        let pick = match (action, &self.runner_pending) {
            (Action::Select(uid), _) => self.prompt.map(|p| (p.source, *uid)),
            (
                Action::Runner(runner::Choice::Pick(uid)),
                Some(runner::Pending::Return { source, .. }),
            ) => Some((*source, *uid)),
            _ => None,
        };
        if let Some((source, target)) = pick
            && let Some((paid, effect)) = self.play_payment(source, target)
            && self.queue.iter().any(|t| matches!(t,
                crate::effects::Task::AnnouncePlay { card, payment: None, .. } if card.uid == source
            ))
        {
            return Contract::Cost(binding, source, paid, effect);
        }
        Contract::Plain(binding)
    }

    /// Amortized over the entire menu. Ordered selections are instructions,
    /// unlike the remaining alternatives in a trigger-order prompt.
    pub fn decision_scope(&self) -> impl Serialize + '_ {
        let run = self.run.as_ref().map(|r| {
            (
                &r.server,
                r.phase,
                r.position,
                r.source,
                r.ice,
                r.focus,
                r.breach.access,
            )
        });
        let pending = self
            .runner_pending
            .as_ref()
            .filter(|p| !matches!(p, runner::Pending::Order { .. }))
            .map(|p| match p {
                // The suspended interaction carries its own run owner on
                // disk. Existing signed counter choices predate that field.
                runner::Pending::SpendVirus(payment) => {
                    let mut signed = payment.clone();
                    signed.bind_run_owner(Default::default());
                    signed.batch = payment.batch.as_ref().map(crate::run::Batch::signed);
                    std::borrow::Cow::Owned(runner::Pending::SpendVirus(signed))
                }
                runner::Pending::InterfaceCost(payment) if payment.batch.is_some() => {
                    let mut signed = payment.clone();
                    signed.batch = payment.batch.as_ref().map(crate::run::Batch::signed);
                    std::borrow::Cow::Owned(runner::Pending::InterfaceCost(signed))
                }
                other => std::borrow::Cow::Borrowed(other),
            });
        (
            self.side,
            self.active,
            self.phase,
            self.window(),
            // A matching public menu can hide a different shuffle cursor.
            // Include it only in the authenticated decision scope.
            self.random_index,
            run,
            self.prompt.map(|mut prompt| {
                // Receipt attribution does not change the available X values.
                prompt.event_reduction = prompt.event_reduction.map(|r| r.signed());
                prompt
            }),
            self.legal_start_question(),
            pending,
            &self.replacement,
            &self.prevention,
            &self.selected,
            self.funding.as_ref().map(|p| p.terms(self)),
        )
    }

    /// Previous signatures included a display bit, and puzzle selectors
    /// included the old copied mode. Reconstruct just that encoding here.
    /// Never use it to offer, price, prepare or execute an activation.
    fn historical_copy(
        &self,
        action: &Action,
    ) -> Option<(super::Priority, Option<super::DynamicAbility>)> {
        use trace7_cards::Modifier;
        let Action::Encounter(run::Choice::Granted { uid, from, grant }) = *action else {
            return None;
        };
        match grant {
            run::Grant::Break { .. } => Some((super::Priority::Ordinary, None)),
            run::Grant::Ability(index) => {
                let p = self.piece(uid)?;
                let pump = run::granted::ability(self, uid, from, index)?.pump?;
                // The old priority flag recognized only a native interface.
                if !run::granted::copies(p, self.piece(from)?)
                    || crate::definition(p.id)?.breaker.is_some()
                {
                    return None;
                }
                Some((
                    self.ability_pump_priority(p, pump, false),
                    Some(super::DynamicAbility::Pump),
                ))
            }
            run::Grant::Boost { cost, amount } => {
                let d = crate::definition(self.piece(from)?.id)?;
                if d.breaker.is_some_and(|b| {
                    b.pump.counter().is_none() && b.pump != trace7_cards::Pump::Fixed(0)
                }) && !d.modifiers.iter().any(|m| {
                    matches!(
                        m,
                        Modifier::ManualPump(_)
                            | Modifier::BoostAndBreak { .. }
                            | Modifier::MixedStealthPump { .. }
                            | Modifier::StealthPump(_)
                    )
                }) {
                    return Some((super::Priority::Ordinary, None));
                }
                let old = self.action_terms(&Action::Encounter(run::Choice::Pump {
                    uid: from,
                    cost,
                    amount,
                }));
                Some((old.priority, old.dynamic_ability))
            }
            _ => None,
        }
    }

    /// Project only the private script menu into its recording edition.
    /// Use one edition for the entire group before recording or matching.
    /// A mode can uniquely identify different activations across editions.
    pub fn recorded_grant_modes(
        &self,
        actions: &[Action],
        offers: &mut [crate::observation::Offer],
    ) {
        if self.grant_playback() == crate::puzzle::GrantPlayback::Current {
            return;
        }
        for (action, offer) in actions.iter().zip(offers) {
            if let Some((_, old)) = self.historical_copy(action) {
                offer.dynamic_ability = old;
            }
        }
    }

    /// Include the actual payment, even on effect selections whose cost
    /// depends on a target or an intervening reaction.
    pub fn offer_terms<'a>(&'a self, action: &'a Action) -> impl Serialize + 'a {
        self.execution_terms(action).offer
    }

    /// The public key pins the offer under the signed match head. A local
    /// choice must also survive any policy refresh before it is used.
    /// Bind only consent relevant to this instruction. A change to funding
    /// cannot withdraw a free End Turn or reopen a committed split.
    pub fn execution_terms<'a>(
        &'a self,
        action: &'a Action,
    ) -> ExecutionTerms<impl Serialize + 'a> {
        self.execution_terms_after(action, 0)
    }

    /// A bundled review can remove the last charge before any funding
    /// decision. The menu still signs the same complete placement offer.
    pub fn execution_terms_after<'a>(
        &'a self,
        action: &'a Action,
        removals: usize,
    ) -> ExecutionTerms<impl Serialize + 'a> {
        use runner::Pending;
        let source = self.offer_source(action).and_then(|uid| self.piece(uid));
        let mut review = match action {
            Action::Install { .. } => None, // already captured by click_terms
            _ => self.program_review(action),
        };
        if let Some(review) = &mut review {
            review.targets.sort_unstable();
        }
        let trigger = match (&self.runner_pending, action) {
            (Some(Pending::Order { .. }), Action::Runner(selection)) => self
                .ordered_runner_trigger(selection)
                .map(runner::Trigger::signed),
            _ => None,
        };
        let reward = self.reward_terms(action).map(|(_, terms)| terms);
        let mode = if let Action::CorpChoice(orders::Choice::Mode(id)) = action {
            Some(id.name())
        } else {
            None
        };
        let steal = self.steal_contract(action);
        let mut click = self.click_terms(action);
        if let Some((old, _)) = self.historical_copy(action) {
            click.price.priority = old;
        }
        let payment = pay::offered_payment(self, action);
        // A fixed-site pick can go straight to funding (also when the
        // submitter elects to keep the entire row). An advertised split
        // allowance or a waived destination is not a charge on this edge.
        let priced = self.funding.is_none()
            && if let Some(install) = self.server_quote(action, removals) {
                install.credits.is_some_and(|fee| fee > 0)
            } else {
                payment.as_ref().is_some_and(|(_, n)| *n > 0)
                    || click.price.credits.is_some_and(|n| n > 0)
            };
        let policy = self.automation();
        let consent = Consent {
            funding: priced.then(|| {
                if policy.funding(self.side, false) {
                    Funding::Smart
                } else {
                    Funding::Manual
                }
            }),
            review: self
                .install_review_consent(action, review.is_some() || click.offers_program_review()),
            decline_rest_of_break: *action == Action::Answer(false) && self.group_break_declines(),
        };
        let offer = (
            self.choice_contract(action),
            source.map(Source::from),
            self.activation_offer(action, source),
            click.canonical(self),
            payment,
            review,
            mode,
            self.signed_answer_branch(action)
                .map(|branch| branch.contract(self.side)),
            (self.order_binding(action), trigger),
            reward,
            steal,
            self.encounter_install_terms(action),
        );
        ExecutionTerms { offer, consent }
    }

    fn selected_steal(
        &self,
        action: &Action,
        card_term: impl FnOnce(Option<trace7_cards::StealCards>) -> CardTerm,
    ) -> Option<impl Serialize> {
        if !matches!(action, Action::Encounter(run::Choice::Steal)) {
            return None;
        }
        let due = self.steal_quote(self.piece(self.accessed_card()?)?).due;
        Some((
            due.fee(),
            due.clicks(),
            due.net(),
            due.taxes.grip,
            card_term(due.card_cost()),
        ))
    }

    // Old funding guards recorded only whether a card choice was required.
    fn steal_terms(&self, action: &Action) -> Option<impl Serialize> {
        self.selected_steal(action, |cards| CardTerm::Presence(cards.is_some()))
    }

    fn steal_contract(&self, action: &Action) -> Option<impl Serialize> {
        // Preserve the signed bytes of all other steals.
        self.selected_steal(action, |cards| {
            cards.map_or(CardTerm::Presence(false), CardTerm::Cards)
        })
    }

    fn reward_terms(&self, action: &Action) -> Option<(Uid, impl Serialize + use<>)> {
        let Action::Runner(runner::Choice::Mode(key)) = action else {
            return None;
        };
        let source = self.reward_source()?;
        let r = self.reward(source, *key)?;
        Some((source, (r.mode, r.power, r.effect, r.requires_tag)))
    }

    /// The choice binds the firing ice, destination and price. A waived
    /// install can carry a server tax. Inward placement ignores all costs.
    fn encounter_install_terms(
        &self,
        action: &Action,
    ) -> Option<(trace7_cards::ice::InstallFrom, Source, &str, i16)> {
        let r = self.run.as_ref()?;
        if self.prompt.is_some() {
            return None;
        }
        let (_, site, price) = self.fixed_install(action)?;
        let source = Source::from(self.piece(r.focus?)?);
        Some((r.install_source, source, site, price))
    }

    /// A full-break shortcut records its ordinary activation. Neither the
    /// position in the menu nor the decision to use the shortcut is a term.
    pub fn recorded_activation(
        &self,
        action: &Action,
    ) -> Option<Activation<impl Serialize + use<>>> {
        let full = matches!(action, Action::Encounter(run::Choice::FullBreak { .. }))
            .then(|| self.action_terms(action).full_break)
            .flatten();
        let action = full.as_ref().map_or(action, |b| b.activation());
        let source = self.piece(self.offer_source(action)?)?;
        self.activation_offer(action, Some(source))
    }

    /// An ability slot can retain the same cost and unnamed mode after a
    /// rules change. Bind the effective print and instructions, including
    /// the amount captured before a trash cost removes the source.
    fn activation_offer(
        &self,
        action: &Action,
        source: Option<&crate::Piece>,
    ) -> Option<Activation<impl Serialize + use<>>> {
        let p = source?;
        let (print, ability, grantor) = match *action {
            Action::Ability { index, .. }
            | Action::Encounter(run::Choice::PerRow { index, .. }) => {
                let text = self.printed_ability(p, index)?;
                (text.print, Some(text.ability), None)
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
        Some(Activation(
            print,
            ability.map(|a| a.contract(self.ability_counters(p))),
            grantor,
        ))
    }

    /// Early answers and ordinary prompts reference the same card decision.
    pub(crate) fn answer_origin(&self) -> Option<(Uid, crate::Event)> {
        let (uid, instruction) = if let Some(prompt) = self.prompt {
            (prompt.source, prompt.effect)
        } else if let Some(uid) = run::ice_preview(self) {
            return Some((uid, crate::Event::ApproachIce));
        } else {
            let q = self.legal_start_question()?;
            (q.source, q.instruction())
        };
        let Effect::Resolve(event) = instruction else {
            return None;
        };
        Some((uid, event))
    }

    /// The card-defined branch of an offered or currently funded answer.
    /// Inspecting its price does not confirm the allocation.
    pub fn answer_branch(&self, action: &Action) -> Option<Branch> {
        let Action::Answer(yes) = *action else {
            return None;
        };
        let (uid, event) = self.answer_origin()?;
        let Decision::Choose(choice) = self.decision_for(uid, event).ok()? else {
            return None;
        };
        Some(if yes { choice.yes } else { choice.no })
    }

    /// The original Tempus key bound the printed choice to lose two clicks
    /// using a price and an empty instruction. Reproduce only that exact
    /// digest for live keys and old scripts. Never execute this encoding.
    pub fn signed_answer_branch(&self, action: &Action) -> Option<Branch> {
        let branch = self.answer_branch(action)?;
        if matches!(action, Action::Answer(true))
            && branch.is_free()
            && matches!(
                branch.instructions(),
                Some([Effect::LoseClicks(crate::Side::Runner, 2)])
            )
            && let Some((source, crate::Event::Activated)) = self.answer_origin()
            && let Some(card) = self.piece(source)
            && self.ability_print(card).name() == "tempus"
        {
            return Some(
                Branch::pass(branch.choice).paying(trace7_cards::behavior::Price {
                    clicks: branch.click_loss(),
                    ..Default::default()
                }),
            );
        }
        Some(branch)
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
            | Action::Trash { uid, .. }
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
            Action::Encounter(_) => self.accessed_card()?,
            _ => self.prompt?.source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, table};

    #[test]
    fn printed_cost_trade_rebinds_both_copies_including_the_computed_benefit() {
        let deal = |offset: bool, slot: &str| {
            let mut g = table();
            if offset {
                let spare = g.runner.deck.pop().unwrap();
                g.runner.hand.push(spare);
            }
            let source = install(&mut g, "knickknack_obrian");
            let target = install(&mut g, "corroder");
            g.runner_pending = Some(runner::Pending::TradeRig { source });
            let action = Action::Runner(runner::Choice::Pick(target));
            let live = serde_json::to_value(g.offer_terms(&action)).unwrap();
            assert!(
                g.recorded_instruction(&action, |id| (id == source).then_some("rig.1"))
                    .is_err()
            );
            let portable = g
                .recorded_instruction(&action, |id| {
                    if id == source {
                        Some("rig.1")
                    } else {
                        (id == target).then_some(slot)
                    }
                })
                .unwrap()
                .unwrap();
            (live, serde_json::to_value(portable).unwrap())
        };
        let first = deal(false, "rig.2");
        let second = deal(true, "rig.2");
        assert_ne!(first.0, second.0);
        assert_eq!(first.1, second.1);
        assert_ne!(first.1, deal(false, "rig.3").1);
    }

    #[test]
    fn a_paid_ambush_binds_its_limit_even_when_the_fee_is_unchanged() {
        use trace7_cards::{CorpEffect, orders::Batch};

        let mut g = table();
        let source = install(&mut g, "neurostasis");
        let quote = |g: &mut Game, n| {
            g.piece_mut(source).unwrap().advancement = n;
            let side = crate::Side::Corp;
            let (_, Decision::Choose(choice)) = g
                .card_instruction(source, crate::Event::Accessed, side, None)
                .unwrap()
            else {
                panic!("expected an ambush");
            };
            assert_eq!(choice.yes.price.credits, 3);
            assert_eq!(
                choice.yes.instructions(),
                Some([Effect::Corp(CorpEffect::Batch(Batch::ShuffleRig(n as u16)))].as_slice())
            );
            assert!(choice.no.is_free());
            (
                serde_json::to_vec(&choice.yes.contract(side)).unwrap(),
                serde_json::to_vec(&choice.no.contract(side)).unwrap(),
            )
        };
        let one = quote(&mut g, 1);
        let two = quote(&mut g, 2);
        assert_ne!(one.0, two.0);
        assert_eq!(one.1, two.1);
    }

    #[test]
    fn recorded_subjects_use_visible_copies_and_live_offers_keep_physical_ids() {
        use crate::Side;
        use trace7_cards::behavior::Confirmation;

        let answer = |uid| {
            Branch::forfeiting_self(
                Confirmation::Forfeit,
                [
                    Effect::ReturnFromScore {
                        side: Side::Runner,
                        uid,
                    },
                    Effect::Gain(5),
                ],
            )
        };
        let portable = |uid, visible: Option<&str>| {
            answer(uid)
                .portable_contract(Side::Corp, |id| {
                    assert_eq!(id, uid);
                    visible
                })
                .map(|terms| serde_json::to_vec(&terms).unwrap())
        };
        let signed = |uid| serde_json::to_vec(&answer(uid).contract(Side::Corp)).unwrap();
        assert_ne!(signed(7), signed(19));
        let first = portable(7, Some("runner.scored.1")).unwrap();
        assert_eq!(first, portable(19, Some("runner.scored.1")).unwrap());
        assert_ne!(first, portable(7, Some("runner.scored.2")).unwrap());
        assert!(portable(7, None).is_none());
    }

    #[test]
    fn combat_forecast_binds_the_selected_outcome_and_its_actual_cap() {
        let mut g = table();
        g.corp.hand[0].id = crate::id("mindscaping").unwrap();
        let quote = |g: &mut Game, tags| {
            g.runner.tags = tags;
            let (_, Decision::Choose(choice)) = g
                .card_instruction(
                    g.corp.hand[0].uid,
                    crate::Event::Played,
                    crate::Side::Corp,
                    None,
                )
                .unwrap()
            else {
                panic!("expected a mode selection");
            };
            (
                serde_json::to_vec(&choice.yes.contract(choice.side)).unwrap(),
                serde_json::to_vec(&choice.no.contract(choice.side)).unwrap(),
            )
        };
        let one = quote(&mut g, 1);
        let three = quote(&mut g, 3);
        assert_eq!(one.0, three.0, "the draw branch does not depend on tags");
        assert_ne!(one.1, three.1, "new damage needs new consent");
        assert_eq!(
            three,
            quote(&mut g, 4),
            "above the cap both outcomes are stable"
        );
    }

    #[test]
    fn a_pending_power_answer_binds_the_price_and_reward_in_the_original_step_format() {
        use crate::{Event, Side};
        use trace7_cards::{RunnerEffect, behavior::Label};

        let mut g = table();
        let source = install(&mut g, "amanuensis");
        g.piece_mut(source).unwrap().power = 2;
        let (_, Decision::Choose(choice)) = g
            .card_instruction(source, Event::RunnerRemovedTag, Side::Runner, None)
            .unwrap()
        else {
            panic!("expected a power payment");
        };
        let signed = |branch: Branch| serde_json::to_vec(&branch.contract(Side::Runner)).unwrap();
        let old = |spent: i16, drawn| {
            signed(Branch::resolved_steps(
                Label::Answer,
                [
                    Effect::Runner(RunnerEffect::Power(-spent)),
                    Effect::Draw(drawn),
                ],
            ))
        };
        let yes = signed(choice.yes);
        assert_eq!(yes, old(1, 2));
        assert_ne!(yes, old(2, 2));
        assert_ne!(yes, old(1, 1));
        assert_eq!(signed(choice.no), signed(Branch::steps(Label::Answer, &[])));
    }

    #[test]
    fn a_pending_trash_offer_signs_the_cost_and_the_remaining_sequence() {
        use crate::{Event, Side};
        use trace7_cards::{RunnerEffect, behavior::Label, selection::Prediction};

        for (print, event, then) in [
            (
                "hijacked_router",
                Event::SuccessfulArchives,
                Effect::GainFor(Side::Corp, -3),
            ),
            (
                "maglectric_rapid_748_mod",
                Event::SuccessfulHq,
                Effect::Runner(RunnerEffect::BoardTarget),
            ),
            (
                "wari",
                Event::FirstHqSuccess,
                Effect::Predict(Prediction::NameClass),
            ),
            (
                "gpi_net_tap",
                Event::ExposureFinished,
                Effect::Runner(RunnerEffect::JackOut),
            ),
        ] {
            let mut g = table();
            let source = install(&mut g, print);
            let (_, Decision::Choose(choice)) = g
                .card_instruction(source, event, Side::Runner, None)
                .unwrap()
            else {
                panic!("expected an optional payment for {print}");
            };
            let old = Branch::resolved_steps(Label::Answer, [Effect::TrashSourceAsCost, then]);
            assert_eq!(
                serde_json::to_vec(&choice.yes.contract(choice.side)).unwrap(),
                serde_json::to_vec(&old.contract(choice.side)).unwrap(),
                "{print}"
            );
        }
    }

    #[test]
    fn a_signed_answer_survives_rewording_but_not_a_changed_payout() {
        use trace7_cards::ability::Text::Key;

        let quote = |mode, caption, steps| {
            serde_json::to_vec(
                &Branch::named_choice(mode, Key(caption), steps).contract(crate::Side::Runner),
            )
            .unwrap()
        };
        let original = quote("gain", "Gain credits", &[Effect::Gain(2)]);
        assert_eq!(original, quote("gain", "Take credits", &[Effect::Gain(2)]));
        assert_ne!(original, quote("gain", "Gain credits", &[Effect::Gain(1)]));
        assert_ne!(
            original,
            quote("refund", "Gain credits", &[Effect::Gain(2)])
        );
    }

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

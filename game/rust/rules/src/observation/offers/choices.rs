use super::*;
use crate::{corp_extra::orders, runner::Pending};
use trace7_cards::{
    CorpEffect, Orders, Selection,
    selection::{Instead, StackChoice},
};

impl Offer {
    fn paid_access(&mut self, g: &Game, uid: Uid, cost: i16, count: u8, stealth: bool) {
        let Some(r) = &g.run else { return };
        let Ok(server) = run::Run::access_central(r.breach_server()) else {
            return;
        };
        self.credit_cost = cost.into();
        let (covered, extra) = r.useful_accesses(g, count);
        self.interaction = Some(Interaction::PaidAccess {
            server,
            covered,
            extra,
            funds: crate::pay::after_access_payment(g, uid, cost, stealth),
        });
    }

    pub(super) fn answer(&mut self, g: &Game, yes: bool) {
        if let Some(pending) = &g.prevention {
            self.pick_purpose = Some(
                if matches!(
                    pending.inspection,
                    Some(crate::prevention::Inspection::Offer)
                ) {
                    "inspectGrip"
                } else {
                    "preventDamage"
                },
            );
            self.answer = Some(yes);
            return;
        }
        if g.phase == Phase::Replace {
            self.pick_purpose = Some("replace");
            self.mode("decline");
            return;
        }
        if !yes && g.moving_upgrade() {
            self.pick_purpose = Some("moveUpgrade");
            self.mode("decline");
            return;
        }
        if let Some((source, event)) = g.answer_origin() {
            self.answer = Some(yes);
            self.card_answer(g, source, event, yes);
            return;
        }
        // A public look can be offered with the pass or by the trigger
        // itself. Either decision authorizes inspection only. Any draw is
        // quoted separately once ordering has finished.
        let current = g.prompt.map(|p| p.effect);
        let preview = || {
            if self.early_answer {
                g.start_question().map(|q| q.instruction())
            } else {
                None
            }
        };
        if let Some(
            effect @ Effect::Corp(
                CorpEffect::Orders(Orders::Look(_))
                | CorpEffect::SelectCards(Selection::OfferFaceup),
            ),
        ) = current.or_else(preview)
        {
            self.question = Some(trace7_cards::TurnQuestion::Instruction(effect));
            self.answer = Some(yes);
            return;
        }
        if let Some(offer) = g.threat_offer() {
            self.answer = Some(yes);
            self.pick_purpose = offer.purpose();
            self.interaction = Some(Interaction::ThreatPurchase(offer));
            return;
        }
        match current {
            Some(Effect::Forfeit(_)) if !yes => {
                self.pick_purpose = Some("forfeit");
                self.mode("decline");
            }
            Some(Effect::Corp(CorpEffect::Batch(batch))) if !yes => {
                self.interaction = Some(Interaction::CommitSelection {
                    selected: g.selected.len(),
                });
                self.pick_purpose = g.batch_terms(batch).purpose;
                self.mode("decline");
            }
            Some(Effect::Corp(CorpEffect::Orders(Orders::Reveal(gain)))) => {
                self.answer = Some(yes);
                self.pick_purpose = Some("revealForCredits");
                self.amount = Some(i64::from(gain) * i64::from(yes));
            }
            Some(Effect::Corp(CorpEffect::Orders(Orders::PayToSearch(price)))) => {
                self.answer = Some(yes);
                self.credit_cost = i64::from(price) * i64::from(yes);
                self.pick_purpose = Some("payToSearch");
            }
            Some(Effect::Corp(CorpEffect::Build(trace7_cards::orders::Build::OfferSearch(_)))) => {
                self.answer = Some(yes);
                self.interaction = Some(Interaction::Search { first: None });
            }
            Some(Effect::Corp(CorpEffect::CounterOnScored(_))) if yes => {
                self.answer = Some(true);
                self.interaction = Some(Interaction::AddCounters(1));
            }
            Some(Effect::OptionalVirus(n)) if yes => {
                self.answer = Some(true);
                self.interaction = Some(Interaction::AddCounters(n.into()));
            }
            Some(Effect::OptionalPower(n)) if yes => {
                self.answer = Some(true);
                self.interaction = Some(Interaction::AddCounters(n));
            }
            Some(Effect::Corp(CorpEffect::Orders(Orders::DrawIfBare(_)))) => {
                self.pick_purpose = Some("draw");
                self.question = Some(trace7_cards::TurnQuestion::Draw(Orders::BARE_DRAW));
                self.interaction = Some(Interaction::OptionalDraw(Orders::BARE_DRAW));
                self.answer = Some(yes);
            }
            // Publish the consequence without either copy's private UID.
            // Revealing a card to grip is a move, not a draw.
            Some(Effect::OfferTopToGrip(_)) => {
                self.answer = Some(yes);
                self.question = Some(trace7_cards::TurnQuestion::RevealTopToGrip);
            }
            Some(Effect::Corp(CorpEffect::OfferExposure { prevent: false, .. })) => {
                self.answer = Some(yes);
                self.question = Some(trace7_cards::TurnQuestion::RequestExposure);
            }
            Some(Effect::OptionalDraw(n)) => {
                if g.prompt.is_some_and(|p| {
                    p.owner.is_corp() && p.event == Some(crate::Event::TurnStarted)
                }) {
                    self.question = Some(trace7_cards::TurnQuestion::Draw(n));
                }
                self.pick_purpose = Some("draw");
                self.interaction = Some(Interaction::OptionalDraw(n));
                self.answer = Some(yes);
            }
            Some(
                Effect::OfferReplacement(trace7_cards::AlternativeBreach::Payout)
                | Effect::ReplaceBreach(Instead::TrashPerClick),
            ) => {
                self.mode("breach");
            }
            Some(
                Effect::Corp(
                    CorpEffect::FetchRezzed(_)
                    | CorpEffect::RepeatScore { optional: true }
                    | CorpEffect::DenyRunWithRez { selected: None }
                    | CorpEffect::PlayCurrent,
                )
                | Effect::Aside(trace7_cards::selection::Aside::Pick)
                | Effect::Predict(trace7_cards::selection::Prediction::Number(_))
                | Effect::OfferRunSubtype(_),
            ) if !yes => {
                self.mode("decline");
            }
            Some(Effect::RezPayment(_)) => {
                if let Some((mode, _)) = g.printed_choice(&Action::Answer(yes)) {
                    self.mode(mode);
                } else {
                    self.answer = Some(yes);
                }
            }
            Some(Effect::RunInstruction(rule))
                if !yes && run::instructions::can_finish_selection(g, rule) =>
            {
                self.mode("decline");
                if matches!(
                    rule,
                    trace7_cards::selection::RunInstruction::TrashMatchingIce(_)
                ) {
                    self.pick_purpose = Some("trash");
                }
            }
            Some(Effect::ReplaceBreach(Instead::Transfer { .. } | Instead::PayToDrain)) => {
                self.pick_purpose = Some("replace");
                self.answer = Some(yes);
            }
            Some(Effect::ClickToBypass) => {
                self.answer = Some(yes);
                if yes && let Some((clicks, _)) = g.run_bypass().and_then(|r| r.click_prompt) {
                    self.interaction = Some(Interaction::Bypass);
                    self.click_cost = i64::from(clicks);
                }
            }
            Some(Effect::ExtraAccessForHost { cost, count }) => {
                self.answer = Some(yes);
                if yes && let Some(prompt) = g.prompt {
                    self.paid_access(g, prompt.source, cost, count, false);
                }
            }
            Some(Effect::OfferExtraBreak(_)) => {
                self.answer = Some(yes);
                if let Some(quote) = &self.break_quote {
                    self.interaction = Some(Interaction::ExtraBreak {
                        eligible: quote.eligible.clone(),
                    });
                }
            }
            None if g.phase == Phase::Run => {
                self.answer = Some(yes);
                if let Some(r) = &g.run {
                    if r.phase == run::Window::AccessCost {
                        if yes
                            && let Some((uid, cost)) =
                                run::stealth_cost(g, &crate::Action::Answer(true))
                        {
                            self.paid_access(g, uid, cost, 1, true);
                        }
                    } else if let run::Window::RootFee { price, .. } = r.phase {
                        self.interaction = Some(Interaction::AccessFee);
                        self.credit_cost = if yes { i64::from(price) } else { 0 };
                    } else if let Some(rule) = r.bypass(g) {
                        self.pick_purpose = Some("optional");
                        if yes {
                            use trace7_cards::ice::BypassCost::*;
                            self.interaction = Some(Interaction::Bypass);
                            match rule.cost {
                                Stealth(n) => self.credit_cost = n.into(),
                                PerSubroutine(unit) => {
                                    self.credit_cost = r.per_row(unit).unwrap_or_default().into()
                                }
                                Power(n) => self.counters_spent = n.into(),
                                Alternatives(_) | Trash => (),
                            }
                        }
                    } else if matches!(
                        r.phase,
                        run::Window::LeaveIce | run::Window::JackOutOrDamage(_)
                    ) {
                        self.pick_purpose = Some("jackOut");
                    }
                }
            }
            Some(Effect::Corp(CorpEffect::SelectCards(Selection::DamageOrPoints {
                damage,
                ..
            }))) => {
                self.answer = Some(yes);
                self.pick_purpose = Some("damageOrPoints");
                self.amount = Some(i64::from(damage));
            }
            Some(Effect::Corp(CorpEffect::SelectCards(
                Selection::AccessReplacement(_) | Selection::IncludeReplacement,
            ))) => {
                self.answer = Some(yes);
                self.pick_purpose = Some("accessReplacement");
            }
            Some(Effect::Corp(CorpEffect::SelectCards(Selection::IncludeInBreach))) => {
                self.answer = Some(yes);
                self.pick_purpose = Some(if g.run.as_ref().is_some_and(|r| r.locked) {
                    "accessLimit"
                } else {
                    "includeInBreach"
                });
            }
            Some(Effect::GainOrDraw { .. }) => self.mode(if yes { "gain" } else { "draw" }),
            Some(
                Effect::OfferJackOut { .. }
                | Effect::Corp(CorpEffect::SelectCards(Selection::JackOut { .. })),
            ) => {
                self.pick_purpose = Some("jackOut");
                self.answer = Some(yes);
            }
            Some(Effect::Corp(CorpEffect::Orders(Orders::PayOrAccess { .. }))) => {
                self.mode(if yes { "pay" } else { "access" })
            }
            Some(Effect::Corp(CorpEffect::Orders(Orders::OrderOrShuffle(_)))) => {
                self.mode(if yes { "order" } else { "shuffle" })
            }
            _ => self.answer = Some(yes),
        }
    }

    fn card_answer(&mut self, g: &Game, uid: Uid, event: crate::Event, yes: bool) {
        use trace7_cards::behavior::{Decision, Label, Payment};
        // Derive the live terms from the very same immutable card decision
        // as the menu. A price or purpose can differ between two visits.
        let choice = match g.decision_for(uid, event) {
            Ok(Decision::Choose(choice)) => choice,
            Ok(Decision::FromHand { optional: true, .. }) if !yes => {
                self.answer = None;
                self.mode("decline");
                return;
            }
            _ => return,
        };
        let card = g
            .piece(uid)
            .and_then(|p| crate::definition(g.ability_print(p)));
        self.question = card
            .and_then(|d| d.triggers.iter().find(|t| t.on == event))
            .and_then(|t| t.preview_key());
        if let Some(n) = card
            .and_then(|d| d.reaction(event))
            .and_then(|r| r.unbroken_access_count())
        {
            self.interaction = Some(Interaction::AccessCount);
            self.amount = Some(if yes { i64::from(n) } else { 0 });
        }
        let branch = choice.branch(yes);
        if let (Some(selected), Some(other)) = (
            branch.immediate_impact(),
            choice.branch(!yes).immediate_impact(),
        ) {
            self.interaction = Some(Interaction::Alternatives { selected, other });
        }
        if let Some(mode) = branch.mode() {
            self.mode(mode);
        }
        self.credit_cost = branch.price.credits.into();
        self.click_cost = branch.price.clicks.into();
        if let Some([Effect::Gain(amount)]) = branch.instructions() {
            self.interaction = Some(Interaction::GainCredits(*amount));
        }
        if let (Some([Effect::Draw(n)]), Some([])) =
            (choice.yes.instructions(), choice.no.instructions())
        {
            self.interaction = Some(Interaction::OptionalDraw(*n));
        } else if let (Some([Effect::DrawFor(side, n)]), Some([])) =
            (choice.yes.instructions(), choice.no.instructions())
            && *side == choice.side
        {
            self.interaction = Some(Interaction::OptionalDraw(*n));
        }
        // A paid tag can also consume a power counter. The accepted
        // branch exposes its actual price on the offer.
        if choice.side.is_corp()
            && yes
            && self.question.is_none()
            && let (
                Some(
                    [effect @ Effect::Tag(_)]
                    | [
                        Effect::Corp(CorpEffect::ChangePower(-1)),
                        effect @ Effect::Tag(_),
                    ],
                ),
                Some([]),
            ) = (choice.yes.instructions(), choice.no.instructions())
        {
            self.question = Some(trace7_cards::TurnQuestion::Instruction(*effect));
        }
        if self.question.is_none()
            && let Some((credits, cards)) = choice.gain_or_draw()
        {
            self.question = Some(trace7_cards::TurnQuestion::Instruction(
                Effect::GainOrDraw {
                    chooser: choice.side,
                    credits,
                    cards,
                    both_if_tagged: false,
                },
            ));
        }
        if self.question.is_none()
            && [&choice.yes, &choice.no].iter().all(|b| {
                matches!(b.payment, Payment::Ordinary)
                    && b.price.credits == 0
                    && b.price.clicks == 0
            })
        {
            use trace7_cards::{RunnerEffect, TurnQuestion};
            self.question = match (choice.yes.instructions(), choice.no.instructions()) {
                (Some([effect @ Effect::DrawFor(side, _)]), Some([])) if *side != choice.side => {
                    Some(TurnQuestion::Instruction(*effect))
                }
                (Some([Effect::GainClicks(n), Effect::DelayUntilTurnEnd]), Some([])) => {
                    g.piece(uid).and_then(|p| {
                        let mut later =
                            trace7_cards::effects(g.ability_print(p), crate::Event::DelayedTurnEnd);
                        match (later.next(), later.next()) {
                            (Some(Effect::Tag(tags)), None) => {
                                Some(TurnQuestion::ClicksForDelayedTag(*n, tags))
                            }
                            _ => None,
                        }
                    })
                }
                (Some([Effect::TrashTopRd]), Some([]))
                    if matches!(choice.prompt, trace7_cards::behavior::Prompt::TopRd(_)) =>
                {
                    Some(TurnQuestion::Instruction(Effect::TrashTopRd))
                }
                (Some([Effect::Take(n)]), Some([])) => g
                    .piece(uid)
                    .map(|p| TurnQuestion::Instruction(Effect::Take(p.credits.min(*n)))),
                (
                    Some(
                        [
                            effect @ (Effect::Gain(_)
                            | Effect::Trace(_)
                            | Effect::Damage(..)
                            | Effect::Corp(CorpEffect::Purge)
                            | Effect::RecoverSelf
                            | Effect::RecycleSelfFromArchives),
                        ],
                    ),
                    Some([]),
                ) => Some(TurnQuestion::Instruction(*effect)),
                (Some([Effect::Runner(RunnerEffect::Power(n)), Effect::Draw(cards)]), Some([]))
                    if *n < 0 =>
                {
                    u8::try_from(n.unsigned_abs())
                        .ok()
                        .map(|cost| TurnQuestion::SpendPowerForDraw(cost, *cards))
                }
                _ => None,
            }
        }
        if matches!(choice.yes.instructions(), Some([Effect::EncounterCopy]))
            && matches!(choice.no.instructions(), Some([]))
        {
            self.question = Some(trace7_cards::TurnQuestion::Instruction(
                Effect::EncounterCopy,
            ));
        }
        if let Some(terms) = choice.optional_sabotage() {
            self.interaction = Some(Interaction::OptionalSabotage(terms));
        }
        if let Some(effects) = branch.instructions()
            && let Some(target) = effects.iter().find_map(|e| match e {
                Effect::DerezTarget(uid) => Some(*uid),
                _ => None,
            })
        {
            self.interaction = Some(Interaction::Derez {
                effective: g.can_derez(target),
            });
        }
        self.toll = match branch.instructions() {
            Some([Effect::Tag(n)]) => Some(Toll::Tags(*n)),
            Some([Effect::Damage(trace7_cards::behavior::Damage::Meat, n)]) => {
                Some(Toll::MeatDamage(*n))
            }
            _ if matches!(branch.payment, Payment::AvoidDamage { .. }) => Some(Toll::Pay),
            _ => match choice.branch(!yes).payment {
                Payment::AvoidDamage { kind, amount } => Some(Toll::damage(kind, amount)),
                _ => None,
            },
        };
        match &branch.label {
            Label::Purpose(k) | Label::PublicPurpose(k) | Label::PurposeChoice(k, _) => {
                self.pick_purpose = Some(*k)
            }
            Label::EndRun(_) => self.toll = Some(Toll::EndRun),
            Label::Tag => self.toll = Some(Toll::Tags(1)),
            Label::Optional => self.pick_purpose = Some("optional"),
            Label::Mode { .. } => self.answer = None,
            _ => (),
        }
    }

    pub(super) fn corp(&mut self, b: &Board<'_>, c: &orders::Choice) {
        use orders::Choice::*;
        let g = b.g;
        match c {
            Mode(id) => {
                let source = g
                    .prompt
                    .map(|p| p.source)
                    .or_else(|| g.legal_start_question().map(|q| q.source));
                if let Some(benefit) = source
                    .and_then(|source| orders::modes::menu(g, source))
                    .and_then(|menu| menu.benefit(*id))
                    && !matches!(
                        benefit,
                        trace7_cards::orders::modes::Benefit::Labeled(..)
                            | trace7_cards::orders::modes::Benefit::Reveal { .. }
                    )
                {
                    self.mode(id.name());
                } else {
                    self.alternative = Some(Box::new(Alternative::CorpMode(id.name())));
                }
            }
            Subroutine(i) => {
                if let Some(uid) = g.external_firing_ice() {
                    self.fire_sub(b, uid, usize::from(*i));
                }
            }
            SearchPile(pile) => {
                use trace7_cards::Origin;
                let mode = match pile {
                    Some(Origin::Hand) => "hq",
                    Some(Origin::Deck) => "rd",
                    Some(Origin::Archives) => "archives",
                    None => "decline",
                    _ => return,
                };
                self.mode(mode);
                self.pick_purpose = Some("searchAgendaPile");
            }
            HandOrBottom(bottom) => {
                self.mode(if *bottom { "bottom" } else { "hq" });
                self.pick_purpose = Some("placeRevealed");
                // The print was revealed, but a searched deck copy must
                // never convey its position or physical handle.
                self.id = g.prompt.and_then(|p| g.piece(p.source)).map(|p| p.id);
            }
            Reverse(id) => {
                self.id = Some(*id);
                self.card_pick = true;
                self.pick_purpose = Some("reverse");
            }
            Partition(mask) | ChooseGroup(mask) => {
                self.interaction = Some(Interaction::EffectsGroup(*mask))
            }
            GainTypes(mask) => {
                self.pick_purpose = Some("gainTypes");
                self.ice_types = Some(*mask);
            }
            OrderPart(uid, _) => self.target(b, *uid),
            SkipWindow { .. } => self.mode("skip-window"),
            Predict(kind) => {
                self.mode(kind.name());
                self.pick_purpose = Some("predict");
            }
            Type(kind) => self.mode(kind.name()),
            Amount(amount) => {
                self.amount = Some((*amount).into());
                if let Some(prompt) = g.prompt
                    && matches!(
                        prompt.effect,
                        Effect::Corp(CorpEffect::Orders(Orders::ChooseAmount))
                    )
                    && let Some((spec, budget)) = orders::amount(g, prompt.source)
                {
                    let quote = (spec.quote)(budget, *amount);
                    if g.piece(prompt.source)
                        .and_then(|p| trace7_cards::definition(g.ability_print(p)))
                        .and_then(|d| d.agenda_recovery())
                        .is_some()
                    {
                        self.interaction = Some(Interaction::RecoverAgenda(quote.tag_payment()));
                    }
                    if !spec.numeric && !spec.purpose.is_empty() {
                        self.mode = Some(amount.to_string());
                    }
                    self.pick_purpose = if quote.pay.is_none()
                        && matches!(quote.then.as_slice(), [Effect::RemoveBadPublicity(_)])
                    {
                        Some("removeBadPublicity")
                    } else {
                        Some(spec.purpose)
                    };
                } else if g.prompt.is_some_and(|p| {
                    matches!(
                        p.effect,
                        Effect::Corp(CorpEffect::Orders(Orders::PlaceCounters(..)))
                    )
                }) {
                    self.pick_purpose = Some("grantCounters");
                } else if g.prompt.is_some_and(|p| {
                    matches!(
                        p.effect,
                        Effect::Corp(CorpEffect::Orders(Orders::PriceSearch))
                    )
                }) {
                    self.pick_purpose = Some("priceSearch");
                }
            }
            Pay(n) => {
                self.mode("pay");
                self.credit_cost = (*n).into();
            }
            TrashFromHand => self.mode("trash"),
            MoveTo(server) if g.moving_upgrade() => {
                self.pick_purpose = Some("moveUpgrade");
                self.server = Some(server.clone());
                self.mode(server);
            }
            KeepRemote(server) | MoveTo(server) => self.server = Some(server.clone()),
            Server(server) => self.mode(server.id()),
            Gain(_) => self.mode("gain"),
            Different => self.mode("action"),
            Done => self.mode("done"),
            Decline => self.mode("decline"),
            Revealed(uid) => self.anonymous(g, *uid, None),
            IceSlot { server, position } => {
                self.alternative = Some(Box::new(Alternative::IceSlot {
                    server: server.clone(),
                    position: *position,
                }))
            }
            Memory {
                virus,
                chess,
                utility,
            } => {
                self.alternative = Some(Box::new(Alternative::Memory {
                    virus: *virus,
                    chess: *chess,
                    utility: *utility,
                }))
            }
            Restrict(class) => {
                self.alternative = Some(Box::new(Alternative::Restrict(class.subtype())))
            }
            Bottom(bottom) => self.alternative = Some(Box::new(Alternative::Bottom(*bottom))),
            Shuffle => self.alternative = Some(Box::new(Alternative::Shuffle)),
        }
    }

    pub(super) fn runner(&mut self, b: &Board<'_>, c: &runner::Choice) {
        use runner::Choice::*;
        let g = b.g;
        let pending = g.runner_pending.as_ref();
        if matches!(c, Confirm(_) | Reveal(_))
            && let Some(Pending::Stack {
                search: search @ StackChoice::Take,
                ..
            }) = pending
        {
            // Confirming the free tutor discloses no search results.
            self.question = Some(trace7_cards::TurnQuestion::Instruction(Effect::Runner(
                trace7_cards::RunnerEffect::SearchStack(*search),
            )));
        }
        match c {
            Pass if matches!(
                pending,
                Some(Pending::Route { .. } | Pending::RunToll { .. })
            ) =>
            {
                self.mode("skip")
            }
            Run(server) => {
                self.mode(server);
                self.pick_purpose = Some("run");
                if g.route_is_direct()
                    && g.server(server)
                        .and_then(|s| run::fees::shortfall(g, s))
                        .is_some()
                {
                    self.play_warning = true;
                    self.secondary = true;
                }
            }
            Replace(uid) => self.pick(b, *uid, Some("replace")),
            Reveal(uid) => {
                let recovery = matches!(
                    pending,
                    Some(Pending::Stack {
                        search: StackChoice::Resource(_),
                        ..
                    })
                );
                self.pick(b, *uid, recovery.then_some("recover"));
            }
            Trash(uid) => self.pick(b, *uid, Some("trash")),
            Host(uid) => self.pick(
                b,
                *uid,
                Some(
                    if g.piece(*uid)
                        .is_some_and(|p| p.id.card().side == Side::Runner)
                    {
                        "host"
                    } else {
                        "hostOnIce"
                    },
                ),
            ),
            Keep => {
                self.mode("decline");
                self.pick_purpose = Some("replace");
            }
            Decline
            | Pass
            | SkipEncounterCopies(_)
            | SkipArchiveCopies(_)
            | SkipProtectionCopies { .. } => self.mode("decline"),
            Confirm(yes) => {
                self.answer = Some(*yes);
                match pending {
                    Some(Pending::RunToll { server, .. }) => {
                        // The actor has already chosen this destination.
                        // Keep both replies and the actual live cost.
                        self.server = Some(server.clone());
                    }
                    Some(Pending::OptionalRun { target, .. }) => {
                        self.pick_purpose = Some("run");
                        if *yes {
                            self.run_targets =
                                runner::targets(g, *target).map(str::to_owned).collect();
                        }
                    }
                    Some(Pending::Mark { .. }) => {
                        self.pick_purpose = Some("run");
                        if *yes {
                            self.run_targets.extend(g.runner_state.mark.iter().cloned());
                        }
                    }
                    Some(Pending::AccessPower { .. }) => {
                        self.interaction = Some(Interaction::AccessCount);
                    }
                    Some(Pending::AccessCredits { amount, .. }) if *yes => {
                        self.interaction = Some(Interaction::GainCredits(*amount));
                    }
                    Some(Pending::ChargeInstalled { .. }) if *yes => {
                        self.interaction = Some(Interaction::AddCounters(1));
                    }
                    Some(Pending::CounterRewards { each, .. }) if *yes => {
                        self.interaction = Some(Interaction::AddCounters((*each).into()));
                    }
                    Some(Pending::Virus { count, .. }) if *yes => {
                        self.interaction = Some(Interaction::AddCounters((*count).into()));
                    }
                    Some(Pending::TrashReward { reward, .. }) if *yes => {
                        use trace7_cards::economy::TrashReward;
                        self.interaction = Some(match *reward {
                            TrashReward::Gain(n) => Interaction::GainCredits(n),
                            TrashReward::Draw(n) => Interaction::Draw(n),
                        });
                    }
                    _ => (),
                }
            }
            Install(yes) => {
                self.answer = Some(*yes);
                if let Some(Pending::Searched { found, .. }) = pending {
                    // The tutor already revealed this physical copy. It is
                    // still set aside until the Runner answers the install.
                    self.id = Some(found.id);
                    if *yes
                        && let Some((_, price)) =
                            runner::install_price(g, &crate::Action::Runner(c.clone()))
                    {
                        self.credit_cost = i64::from(price);
                    }
                }
            }
            Subtype(name) => self.mode(name),
            Type(kind) => self.mode(kind.name()),
            Area(area) => self.mode(area.name()),
            Assign(site) => {
                if matches!(
                    pending,
                    Some(Pending::ChooseBreachServer {
                        skip_first: true,
                        ..
                    })
                ) {
                    self.mode(site.as_deref().unwrap_or("skip"));
                } else {
                    self.mode(site.as_deref().unwrap_or("decline"));
                }
                self.pick_purpose = match pending {
                    Some(Pending::ChooseBreachServer { .. } | Pending::CentralAccess { .. }) => {
                        None
                    }
                    Some(Pending::RunTarget { .. }) => Some("run"),
                    _ => Some("targetServer"),
                };
            }
            Mode(key) => {
                if let Some(Pending::Modes(progress)) = pending
                    && let Some(option) = progress.option(g, *key)
                {
                    self.mode(option.id);
                } else if let Some(Pending::Reward { source }) = pending
                    && let Some(reward) = g.reward(*source, *key)
                {
                    if let Some(mode) = reward.mode {
                        self.mode(mode);
                        self.pick_purpose = Some("mode");
                    }
                    self.interaction = match reward.effect {
                        Some(Effect::Gain(n)) => Some(Interaction::GainCredits(n)),
                        Some(Effect::Draw(n)) => Some(Interaction::Draw(n)),
                        _ => None,
                    };
                }
            }
            Amount(n) => {
                self.amount = Some((*n).into());
                self.interaction = match (pending, g.prompt.map(|p| p.effect)) {
                    (Some(Pending::CounterRewards { each, .. }), _) => Some(
                        Interaction::AddCounters(i16::from(*each).saturating_mul(*n)),
                    ),
                    (Some(Pending::CombinedPump { fee, .. }), _) => {
                        Some(Interaction::CombinedPump { fee: *fee })
                    }
                    (Some(Pending::DerezPower { target, .. }), _) => Some(Interaction::Derez {
                        effective: g.power_derez_threshold(*target).is_some_and(|s| *n >= s),
                    }),
                    (Some(Pending::AccessPower { .. } | Pending::AccessVirus { .. }), _)
                    | (_, Some(Effect::ReplaceBreach(Instead::PayForTagAccess))) => {
                        Some(Interaction::AccessCount)
                    }
                    (
                        _,
                        Some(Effect::ReplaceBreach(Instead::Transfer { .. } | Instead::PayToDrain)),
                    ) => {
                        self.pick_purpose = Some("replace");
                        None
                    }
                    (_, Some(Effect::TrashForRun { per_access, .. })) if per_access > 0 => {
                        Some(Interaction::TrashForAccess {
                            extra: i64::from(*n / i16::from(per_access)),
                        })
                    }
                    _ => None,
                };
            }
            Pick(uid) => {
                let purpose = match pending {
                    Some(Pending::Replenish { .. }) => {
                        // Share the effect attached to these legal targets.
                        // The chooser needs no handle for the source.
                        use trace7_cards::{RunnerEffect, TurnQuestion};
                        self.question = Some(TurnQuestion::Instruction(Effect::Runner(
                            RunnerEffect::ReplenishRecurring,
                        )));
                        None
                    }
                    Some(Pending::SpendVirus(payment)) if payment.shared_pool() => {
                        self.interaction = Some(Interaction::VirusPayment {
                            on_source: *uid == payment.source,
                        });
                        None
                    }
                    Some(Pending::Protection(offer)) => match offer.step {
                        runner::protect::Step::Protect => Some("preventTrash"),
                        runner::protect::Step::TrashFromGrip(_) => Some("trash"),
                        runner::protect::Step::Fund(_) => None,
                    },
                    Some(Pending::MoveHost { program, .. })
                    | Some(Pending::PaidMove(runner::PaidMove::Rehost(crate::InstallationId {
                        uid: program,
                        ..
                    }))) => {
                        if let Some(p) = g.piece(*program) {
                            self.interaction = Some(Interaction::MoveHost {
                                program: p.id,
                                targets: vec![g.uid(*uid)],
                            });
                        }
                        Some("host")
                    }
                    Some(Pending::InstallOtherProgram { .. }) => {
                        if let Some(p) = g.piece(*uid)
                            && trace7_cards::definition(p.id).is_some_and(|d| d.host_move.is_some())
                        {
                            self.interaction = Some(Interaction::MoveHost {
                                program: p.id,
                                targets: runner::hosting::destinations(g, Some(p.id), None)
                                    .map(|ice| g.handle(ice))
                                    .collect(),
                            });
                        }
                        Some("install")
                    }
                    Some(Pending::MarkIce { .. }) => Some("markIce"),
                    Some(Pending::SelectForStorage { source, .. }) => {
                        crate::runner::holding::batch_rule(g, *source)
                            .filter(|r| r.group.is_none())
                            .map(|_| "host")
                    }
                    Some(Pending::TradeRig { source }) => g.trade(*source).and_then(|t| t.intent()),
                    Some(Pending::Stack {
                        search: search @ StackChoice::TemporaryProgram(_),
                        ..
                    }) => {
                        // The Runner chooses an install under these terms.
                        // No source or persistent deck handle is disclosed.
                        use trace7_cards::{RunnerEffect, TurnQuestion};
                        self.question = Some(TurnQuestion::Instruction(Effect::Runner(
                            RunnerEffect::SearchStack(*search),
                        )));
                        Some("install")
                    }
                    Some(Pending::Stack {
                        search: search @ StackChoice::InstallMatching { .. },
                        ..
                    }) => {
                        use trace7_cards::{RunnerEffect, TurnQuestion};
                        self.question = Some(TurnQuestion::Instruction(Effect::Runner(
                            RunnerEffect::SearchStack(*search),
                        )));
                        // The choosing Runner sees the same discounted quote
                        // on this search result as on the installation menu.
                        if let Some((_, price)) =
                            runner::install_price(g, &crate::Action::Runner(c.clone()))
                        {
                            self.credit_cost = i64::from(price);
                        }
                        Some("install")
                    }
                    Some(Pending::Stack {
                        search: StackChoice::InstallFromTop { .. },
                        ..
                    }) => {
                        self.position(&g.runner.deck, *uid);
                        Some("install")
                    }
                    Some(Pending::ShuffleCopy { .. }) => Some("shuffleCopy"),
                    Some(
                        Pending::Grip { .. }
                        | Pending::ChooseSetAside { .. }
                        | Pending::Discount { .. }
                        | Pending::Temporary { .. }
                        | Pending::HeapProgram { .. }
                        | Pending::HeapBatch { .. }
                        | Pending::StackInstall { .. }
                        | Pending::Stack { .. }
                        | Pending::HostFromPile { .. }
                        | Pending::InstallHeld { .. },
                    ) => Some("install"),
                    Some(
                        Pending::TrashGrip { .. }
                        | Pending::TrashInstalled { .. }
                        | Pending::TradeProgram { .. }
                        | Pending::RecycleInstalled { .. },
                    ) => Some("trash"),
                    _ => None,
                };
                self.pick(b, *uid, purpose);
            }
            Order(uid) | OrderPart(uid, _) => {
                if let Some(source) = g
                    .ordered_runner_trigger(c)
                    .and_then(|t| t.original_source())
                {
                    self.id = Some(source.print);
                    self.card = Some(g.journal_handle(source));
                } else {
                    self.target(b, *uid);
                }
            }
            Resource(c) => {
                use runner::resource::{Choice, Question};
                let Some(Pending::Resource(q)) = pending else {
                    return;
                };
                if b.seat == Side::Corp
                    && let Question::Sabotage { amount, picked } = &q.question
                {
                    let terms = crate::resource::Losses::new(*amount, picked);
                    self.interaction = Some(Interaction::Sabotage(match c {
                        Choice::Card(_) => Sabotage::PickHq(terms),
                        Choice::Decline => Sabotage::FinishFromRd {
                            terms,
                            picked: picked.iter().map(|&uid| g.uid(uid)).collect(),
                        },
                    }));
                }
                match c {
                    Choice::Decline => self.mode("decline"),
                    Choice::Card(uid) => match q.question {
                        Question::Reveal(_) => {
                            self.anonymous(g, *uid, None);
                            self.position(&g.corp.deck, *uid);
                        }
                        Question::Recover { .. } => self.pick(b, *uid, Some("recover")),
                        Question::Install => self.pick(b, *uid, Some("install")),
                        _ => self.pick(b, *uid, Some("trash")),
                    },
                }
            }
        }
    }
}

use super::*;
use crate::{corp_extra::orders, runner::Pending};
use trace7_cards::{
    CorpEffect, Orders, Selection,
    selection::{Instead, StackChoice},
};

impl Offer {
    pub(super) fn answer(&mut self, g: &Game, yes: bool) {
        if g.prevention.is_some() {
            self.pick_purpose = Some("preventDamage");
            self.answer = Some(yes);
            return;
        }
        if g.phase == Phase::Replace {
            self.pick_purpose = Some("replace");
            self.mode("decline");
            return;
        }
        match g.prompt.map(|p| p.effect) {
            Some(Effect::OptionalVirus(n)) if yes => {
                self.answer = Some(true);
                self.interaction = Some(Interaction::AddCounters(n.into()));
            }
            Some(Effect::OptionalPower(n)) if yes => {
                self.answer = Some(true);
                self.interaction = Some(Interaction::AddCounters(n));
            }
            Some(Effect::OptionalDraw(_)) => {
                self.pick_purpose = Some("draw");
                self.answer = Some(yes);
            }
            Some(Effect::ReplaceBreach(Instead::Transfer { .. })) => {
                self.pick_purpose = Some("replace");
                self.answer = Some(yes);
            }
            Some(Effect::Resolve(event)) => {
                self.answer = Some(yes);
                if let Some(prompt) = g.prompt {
                    self.card_answer(g, prompt.source, event, yes);
                }
            }
            Some(Effect::OfferExtraBreak(_)) => {
                self.answer = Some(yes);
                if yes && let Some(quote) = g.offered_break() {
                    self.credit_cost = quote.price.into();
                    self.interaction = Some(Interaction::ExtraBreak {
                        eligible: quote.eligible,
                    });
                }
            }
            None if g.phase == Phase::Run => {
                self.answer = Some(yes);
                if let Some(r) = &g.run {
                    if let Some(rule) = r.bypass(g) {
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
                                PowerOrRemove { .. } | Trash | TrashOnUse => (),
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
            Some(Effect::Corp(CorpEffect::SelectCards(Selection::IncludeInBreach))) => {
                self.answer = Some(yes);
                if g.run.as_ref().is_some_and(|r| r.locked) {
                    self.pick_purpose = Some("accessLimit");
                }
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
        use trace7_cards::behavior::{Decision, Label};
        // Derive the live terms from the very same immutable card decision
        // as the menu. A price or purpose can differ between two visits.
        let Ok(Decision::Choose(choice)) = g.decision_for(uid, event) else {
            return;
        };
        let branch = choice.branch(yes);
        self.credit_cost = branch.price.credits.into();
        self.click_cost = branch.price.clicks.into();
        match &branch.label {
            Label::Purpose(k) | Label::PublicPurpose(k) | Label::PurposeChoice(k, _) => {
                self.pick_purpose = Some(*k)
            }
            Label::Optional => self.pick_purpose = Some("optional"),
            Label::Mode { id, .. } => {
                self.answer = None;
                self.mode(id);
            }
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
                    && !matches!(benefit, trace7_cards::orders::modes::Benefit::Labeled(..))
                {
                    self.mode(id.name());
                }
            }
            OrderPart(uid, _) => self.target(b, *uid),
            SkipWindow { .. } => self.mode("decline"),
            Type(kind) => self.mode(kind.name()),
            Amount(amount) => self.amount = Some((*amount).into()),
            Pay(n) => {
                self.mode("pay");
                self.credit_cost = (*n).into();
            }
            KeepRemote(server) | MoveTo(server) => self.server = Some(server.clone()),
            Server(server) => self.mode(server.id()),
            Gain(_) => self.mode("gain"),
            Done => self.mode("done"),
            Decline => self.mode("decline"),
            Revealed(uid) => self.target(b, *uid),
            _ => {}
        }
    }

    pub(super) fn runner(&mut self, b: &Board<'_>, c: &runner::Choice) {
        use runner::Choice::*;
        let g = b.g;
        let pending = g.runner_pending.as_ref();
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
            Decline | Pass | SkipEncounterCopies(_) | SkipArchiveCopies(_) => self.mode("decline"),
            Confirm(yes) => {
                self.answer = Some(*yes);
                match pending {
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
                    Some(Pending::AccessCredits { amount, .. }) if *yes => {
                        self.interaction = Some(Interaction::GainCredits(*amount));
                    }
                    Some(Pending::CounterRewards { each, .. }) if *yes => {
                        self.interaction = Some(Interaction::AddCounters((*each).into()));
                    }
                    Some(Pending::Virus { count, .. }) if *yes => {
                        self.interaction = Some(Interaction::AddCounters((*count).into()));
                    }
                    Some(Pending::TrashReward { reward, .. }) if *yes => {
                        self.interaction = match *reward {
                            Effect::Gain(n) => Some(Interaction::GainCredits(n)),
                            Effect::Draw(n) => Some(Interaction::Draw(n)),
                            _ => None,
                        };
                    }
                    _ => (),
                }
            }
            Install(yes) => self.answer = Some(*yes),
            Subtype(name) => self.mode(name),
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
                }
            }
            Amount(n) => {
                if let Some(Pending::Reward { source }) = pending
                    && let Some(mode) = g
                        .rewards(*source)
                        .and_then(|r| r.options.get(*n as usize))
                        .and_then(|reward| reward.mode)
                {
                    self.mode(mode);
                    self.pick_purpose = Some("mode");
                } else {
                    self.amount = Some((*n).into());
                    self.interaction = match (pending, g.prompt.map(|p| p.effect)) {
                        (Some(Pending::CounterRewards { each, .. }), _) => Some(
                            Interaction::AddCounters(i16::from(*each).saturating_mul(*n)),
                        ),
                        (Some(Pending::CombinedPump { fee, .. }), _) => {
                            Some(Interaction::CombinedPump { fee: *fee })
                        }
                        (Some(Pending::DerezPower { target, .. }), _) => Some(Interaction::Derez {
                            effective: *n >= run::strength(g, *target).unwrap_or(0),
                        }),
                        (_, Some(Effect::ReplaceBreach(Instead::PayForTagAccess))) => {
                            Some(Interaction::AccessCount)
                        }
                        (_, Some(Effect::ReplaceBreach(Instead::Transfer { .. }))) => {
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
            }
            Pick(uid) => {
                let purpose = match pending {
                    Some(Pending::MarkIce { .. }) => Some("markIce"),
                    Some(Pending::HoldFromGrip { .. }) => Some("host"),
                    Some(Pending::TradeRig { source }) => g.rig_trade(*source).map(|t| {
                        if t.exchange.returns() {
                            "recover"
                        } else {
                            "trash"
                        }
                    }),
                    Some(Pending::Stack {
                        search: StackChoice::InstallFromTop { .. },
                        ..
                    }) => {
                        self.position(&g.runner.deck, *uid);
                        Some("install")
                    }
                    Some(
                        Pending::Grip { .. }
                        | Pending::ChooseSetAside { .. }
                        | Pending::Discount { .. }
                        | Pending::Temporary { .. }
                        | Pending::HeapProgram { .. }
                        | Pending::HeapBatch { .. }
                        | Pending::StackInstall { .. }
                        | Pending::Stack { .. }
                        | Pending::Promote { .. }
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
            Order(uid) | OrderPart(uid, _) => self.target(b, *uid),
            Resource(c) => {
                use runner::resource::{Choice, Question};
                let Some(Pending::Resource(q)) = pending else {
                    return;
                };
                match c {
                    Choice::Accept => self.answer = Some(true),
                    Choice::Decline if matches!(q.question, Question::Offer(_)) => {
                        self.answer = Some(false)
                    }
                    Choice::Decline => self.mode("decline"),
                    Choice::Card(uid) => match q.question {
                        Question::Reveal(_) => {
                            self.anonymous(g, *uid, None);
                            self.position(&g.corp.deck, *uid);
                        }
                        Question::Recover { .. } => self.pick(b, *uid, Some("recover")),
                        Question::Install => self.pick(b, *uid, Some("install")),
                        Question::Forfeit => self.pick(b, *uid, Some("forfeit")),
                        _ => self.pick(b, *uid, Some("trash")),
                    },
                }
            }
        }
    }
}

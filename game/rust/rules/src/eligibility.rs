//! Legality is evaluated again on activation, including after funding or
//! restoration. Disabled hints consult the same predicates for the owner.
use crate::{Action, Game, Piece, Side, corp_extra, definition, pay};
use trace7_cards::{Ability, Cost, ability::Requirement};

impl Game {
    pub fn trashed_program(&self) -> bool {
        self.runner_state.trashed_program
    }

    pub fn installed_resource(&self) -> bool {
        self.rig
            .iter()
            .any(|p| p.faceup && p.id.card().kind == crate::Kind::Resource)
    }

    pub fn ability_counters(&self, p: &Piece) -> trace7_cards::ability::Counters {
        trace7_cards::ability::Counters {
            held: self.hosted.iter().any(|q| q.host == Some(p.uid)),
            runner_resource: self.installed_resource(),
            damage_points: self.runner_state.damage_points,
            trashed_program: self.trashed_program(),
            credits: p.credits,
            viruses: self.viruses(p),
            physical_viruses: p.virus,
            installed_hq: self.installed_hq,
            power: p.power,
            advancement: p.advancement,
            bad_pub: if p.id.card().side == crate::Side::Runner {
                self.effective_bad_pub()
            } else {
                self.bad_pub
            },
            runner_credits: self.runner.credits,
        }
    }

    pub(crate) fn selected_site(&self, source: crate::Uid) -> Option<&str> {
        let (_, id) = self
            .runner_state
            .run_targets
            .iter()
            .find(|(uid, _)| *uid == source)?;
        self.server(id).map(|s| s.id.as_str())
    }

    /// Explain the first unmet part of a compound requirement. An "any"
    /// group fails as a whole, so a hint cannot prescribe just one branch.
    pub fn unmet_ability_requirement(
        &self,
        source: &Piece,
        requirement: Requirement,
    ) -> Option<Requirement> {
        match requirement {
            Requirement::All(parts) => parts
                .iter()
                .find_map(|&r| self.unmet_ability_requirement(source, r)),
            _ => (!self.requirement_met(source, requirement)).then_some(requirement),
        }
    }

    pub fn requirement_met(&self, source: &Piece, requirement: Requirement) -> bool {
        match requirement {
            Requirement::All(_) => self
                .unmet_ability_requirement(source, requirement)
                .is_none(),
            Requirement::Any(parts) => parts.iter().any(|&r| self.requirement_met(source, r)),
            Requirement::Hq => !self.corp.hand.is_empty(),
            Requirement::InstallFromHq => {
                let spec = corp_extra::orders::install::terms(self, source.uid);
                spec.optional
                    || spec.allows_empty_activation
                    || self
                        .corp
                        .hand
                        .iter()
                        .any(|p| corp_extra::orders::install::eligible(self, spec, p))
            }
            Requirement::ApproachingUnrezzed => self.run.as_ref().is_some_and(|r| {
                r.phase == crate::run::Window::ApproachIce
                    && !r.displaced()
                    && r.ice
                        .and_then(|uid| self.piece(uid))
                        .is_some_and(|p| !p.rezzed)
            }),
            Requirement::RedirectOutermost(destination) => self.active_run().is_some_and(|r| {
                use crate::run::Window::*;
                let server = destination.id();
                !r.single_access
                    && !r.successful
                    && !matches!(
                        r.phase,
                        Success
                            | AccessCost
                            | Breach
                            | SelectAccess
                            | Access
                            | GripCost
                            | RootFee { .. }
                            | OtherRoot
                            | RunEnd
                    )
                    && !(r.server == server
                        && r.phase == ApproachIce
                        && !r.displaced()
                        && self
                            .server(server)
                            .is_some_and(|s| s.ice.len() == r.position))
            }),
            Requirement::AllCentrals => self.all_centrals(),
            Requirement::OwnRun => {
                self.active == source.id.card().side && self.active_run().is_some()
            }
            Requirement::OwnTagged => self.active == source.id.card().side && self.is_tagged(),
            Requirement::OwnTurn => self.active == source.id.card().side,
            Requirement::ProgramInGrip(filter) => {
                self.runner.hand.iter().any(|p| filter.accepts(p.id))
            }
            Requirement::CopyInGrip => self.runner.hand.iter().any(|p| p.id == source.id),
            Requirement::FaceupHostedCopy => self
                .hosted
                .iter()
                .any(|p| p.host == Some(source.uid) && p.faceup && p.id == source.id),
            Requirement::HeldCards(n) => {
                self.hosted
                    .iter()
                    .filter(|p| p.host == Some(source.uid))
                    .count()
                    >= usize::from(n)
            }
            Requirement::GripProgram => self
                .runner
                .hand
                .iter()
                .any(|p| p.id.card().kind == crate::Kind::Program),
            Requirement::GripEquipment => self.runner.hand.iter().any(|p| {
                matches!(
                    p.id.card().kind,
                    crate::Kind::Program | crate::Kind::Hardware
                )
            }),
            Requirement::InstallHeld { affordable: true } => {
                crate::runner::holding::install_offers(self, source, 0)
                    .next()
                    .is_some()
            }
            Requirement::InstallHeld { affordable: false } | Requirement::HostedPile => {
                self.hosted.iter().any(|p| p.host == Some(source.uid))
            }
            Requirement::InstallHostedProgram => {
                crate::runner::installable_hosted(self, source.uid)
                    .next()
                    .is_some()
            }
            Requirement::MoveHost => crate::runner::hosting::targets(self, source.uid)
                .next()
                .is_some(),
            Requirement::RehostTrojan => {
                self.run
                    .as_ref()
                    .is_some_and(|r| r.source == Some(source.uid))
                    && self.attacked_ice().next().is_some()
                    && self.trojans().next().is_some()
            }
            Requirement::Advancement(n) => source.advancement >= i16::from(n),
            Requirement::Virus(n) => self.viruses(source) >= i16::from(n),
            Requirement::Face(face) => source.face == face,
            Requirement::Untagged => !self.is_tagged(),
            Requirement::Tagged => self.is_tagged(),
            Requirement::Icebreaker | Requirement::BreakerProgram => {
                self.boost_targets(true).next().is_some()
            }
            Requirement::SuccessfulCentral => self
                .successful
                .servers()
                .iter()
                .any(|s| crate::run::central(s)),
            Requirement::SuccessfulHq => self.successful.servers().iter().any(|s| s == "hq"),
            Requirement::SuccessfulRd => self.successful.servers().iter().any(|s| s == "rd"),
            Requirement::OtherInstalled => self.installed().any(|p| p.uid != source.uid),
            Requirement::BoardTarget => crate::runner::targets::available(self, source.uid),
            Requirement::SufferedMeat => self.runner_state.suffered_meat == Some(self.serial),
            Requirement::AfterDamage => self.runner_state.damage_window,
            Requirement::DamagedByCorp => self.runner_state.damaged_by_corp == Some(self.serial),
            Requirement::DuringRun => self.active_run().is_some(),
            Requirement::AvailableMode(_) => corp_extra::orders::modes::menu(self, source.uid)
                .is_some_and(|menu| {
                    menu.rows
                        .iter()
                        .any(|(_, benefit)| corp_extra::orders::modes::visible(self, *benefit))
                }),
            Requirement::RevealFromHqDuringRun(n) => {
                self.active_run().is_some()
                    && source.power >= i16::from(n)
                    && !self.corp.hand.is_empty()
            }
            Requirement::DuringRunOn(server) => {
                self.active_run().is_some_and(|r| r.server == server)
            }
            Requirement::OutsideRun => self.active_run().is_none(),
            Requirement::MinimumInstalledIce(minimum, _) => {
                self.servers.iter().map(|s| s.ice.len()).sum::<usize>() >= usize::from(minimum)
            }
            Requirement::LocalRunWithoutClicks => {
                self.runner.clicks == 0 && self.requirement_met(source, Requirement::DuringLocalRun)
            }
            Requirement::BoostableIce { local, power } => {
                source.power >= i16::from(power)
                    && corp_extra::selection::boostable(self, source.uid, local)
                        .next()
                        .is_some()
            }
            Requirement::CanHostAndRez(discount) => {
                corp_extra::selection::hostable(self, source.uid, discount)
                    .next()
                    .is_some()
            }
            Requirement::HeldCredits(n) => source.credits >= n,
            Requirement::LocalRunWithTag => {
                self.can_pay_tags(1) && self.requirement_met(source, Requirement::DuringLocalRun)
            }
            Requirement::AfterOperation => {
                // A terminal proceeds directly to discard. Its first paid window
                // is the end window, without intervening action priority.
                self.operation_window
                    && (matches!(self.phase, crate::Phase::Response | crate::Phase::End)
                        || self.combined)
            }
            Requirement::RecoverFaction => crate::effects::pile::recoverable_faction(self),
            Requirement::ForfeitToReplay => {
                self.runner.can_forfeit() && crate::effects::pile::has_event_to_replay(self)
            }
            Requirement::UnusedEquipmentInstall(amount) => {
                !self.runner_state.equipped.contains(&source.uid)
                    && crate::runner::has_install(
                        self,
                        trace7_cards::selection::GripInstall::Equipment,
                        amount,
                    )
            }
            Requirement::GripInstall(cards, amount) => {
                let discount = if cards == trace7_cards::selection::GripInstall::ProgramsOnPower {
                    source.power
                } else {
                    amount
                };
                crate::runner::has_install(self, cards, discount)
            }
            Requirement::BrokenSubroutine => self
                .run
                .as_ref()
                .is_some_and(|r| r.subs.iter().any(|s| s.broken)),
            Requirement::DuringOtherRun => {
                self.active_run().is_some()
                    && !self.requirement_met(source, Requirement::DuringLocalRun)
            }
            Requirement::DuringLocalRun => self
                .active_run()
                .and_then(|r| self.server(&r.server))
                .is_some_and(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == source.uid)),
            Requirement::InstalledTarget(_) => {
                crate::corp_extra::selection::has_target(self, source)
            }
            Requirement::RunTarget(_) => {
                self.active_run().is_some()
                    && crate::corp_extra::selection::has_target(self, source)
            }
            Requirement::MoveUpgrade => corp_extra::orders::movable_upgrades(self).next().is_some(),
            Requirement::InstalledIce => self
                .run
                .as_ref()
                .and_then(|r| r.ice)
                .is_some_and(|uid| self.installed().any(|p| p.uid == uid && p.rezzed)),
            Requirement::ApproachingRezzed(kind) => corp_extra::selection::approached(self)
                .and_then(|uid| self.piece(uid))
                .is_some_and(|p| p.rezzed && p.id.card().has_subtype(kind)),
            Requirement::OtherRoot { advanceable } => {
                corp_extra::orders::local_roots(self, source.uid, advanceable)
                    .next()
                    .is_some()
            }
            Requirement::Threat(n) => self.threat() >= n,
            Requirement::OncePerRunAtThreat { minimum, .. } => {
                self.threat() >= minimum && self.requirement_met(source, Requirement::OncePerRun)
            }
            Requirement::OncePerRun => self
                .run
                .as_ref()
                .is_some_and(|r| !r.activated.contains(&source.uid)),
            Requirement::AdvancementTarget(target) => {
                corp_extra::orders::placement_targets(self, target)
                    .next()
                    .is_some()
            }
            Requirement::Archives => self
                .corp
                .discard
                .iter()
                .any(|p| corp_extra::recovery_target(self, source.uid, p)),
            Requirement::Rd => !self.corp.deck.is_empty(),
            Requirement::SelectedServer => self.selected_site(source.uid).is_some(),
            Requirement::MarkedIce(_) => self.run.as_ref().and_then(|r| r.ice).is_some_and(|ice| {
                self.runner_state
                    .marked_ice
                    .iter()
                    .find(|(owner, _)| *owner == source.uid)
                    .is_none_or(|(_, selected)| *selected == Some(ice))
            }),
            Requirement::Grip => !self.runner.hand.is_empty(),
            Requirement::RunnerScoredCard => self.runner.can_forfeit(),
            Requirement::HostedAgenda => self.held_agenda(source.uid).is_some(),
            Requirement::AffordableAgenda => self.corp.hand.iter().any(|p| {
                p.id.card().kind == trace7_catalog::Kind::Agenda
                    && p.id.card().points.unwrap_or(0) <= source.power
            }),
            Requirement::ForfeitableAgenda => self.corp.can_forfeit(),
            Requirement::RunnerBelow(n) => self.runner.credits < n,
            Requirement::SpendableAgenda => self.corp.scored.iter().any(|p| p.agenda > 0),
            Requirement::RecoverableAgenda => self
                .corp
                .hand
                .iter()
                .chain(&self.corp.discard)
                .any(|p| p.id.card().kind == trace7_catalog::Kind::Agenda),
            Requirement::MatchingAgenda => self.corp.hand.iter().any(|p| {
                p.id.card().kind == trace7_catalog::Kind::Agenda
                    && p.id.card().points == Some(source.power)
            }),
            Requirement::UnrezzedCard => self.free_rez_targets().next().is_some(),
            Requirement::TemporaryRezTarget => {
                self.temporary_rez_targets(source.uid).next().is_some()
            }
            Requirement::InstallableIce => corp_extra::installable_ice(self).next().is_some(),
            Requirement::Heap => !self.runner.discard.is_empty() && !self.heap_locked(),
            Requirement::ProgramTrade => {
                self.trashed_program()
                    || self
                        .rig
                        .iter()
                        .any(|p| p.faceup && p.id.card().kind == crate::Kind::Program)
            }
            Requirement::HeapProgram => crate::runner::heap_programs(self).next().is_some(),
            Requirement::Stack => !self.runner.deck.is_empty(),
            Requirement::CanCharge => self.rig.iter().any(|p| p.power > 0),
            Requirement::AnotherIce => self
                .servers
                .iter()
                .flat_map(|s| &s.ice)
                .any(|p| p.uid != source.uid),
            Requirement::CanSwap => {
                self.active_run().is_some()
                    && corp_extra::selection::swappable(self).next().is_some()
            }
            Requirement::OtherServer => self
                .active_run()
                .and_then(|run| self.server(&run.server))
                .is_some_and(|site| {
                    !site
                        .root
                        .iter()
                        .chain(&site.ice)
                        .any(|p| p.uid == source.uid)
                }),
        }
    }

    pub(crate) fn meets_requirements(&self, source: &Piece, ability: &Ability) -> bool {
        !self.suppressed(source.uid)
            && !self.extra_damage_blocked(ability)
            && (!ability.once || source.used != Some(self.serial))
            && ability
                .requirement
                .is_none_or(|r| self.requirement_met(source, r))
    }

    pub(crate) fn can_pay_ability(&self, source: &Piece, ability: &Ability) -> bool {
        if ability.encounter().is_some() || !self.meets_requirements(source, ability) {
            return false;
        }
        match (source.id.card().side, ability.cost) {
            (_, Cost::RemoveSelf) => true,
            (Side::Corp, Cost::ForfeitSelf) => {
                source.forfeitable() && self.score_owner(source.uid) == Some(Side::Corp)
            }
            (Side::Corp, Cost::Agenda(n)) => source.agenda >= i16::from(n),
            (Side::Corp, Cost::Advancement(n) | Cost::TrashAndAdvance(n)) => {
                source.advancement >= i16::from(n)
            }
            (Side::Corp, Cost::TrashTarget | Cost::TrashAfterSelection | Cost::SelectPayment) => {
                true
            }
            (Side::Corp, Cost::TrashAndPay(n)) => n >= 0 && self.corp.credits >= n,
            (Side::Corp, Cost::Pay(n)) => n > 0 && self.corp.credits >= n,
            (Side::Corp, Cost::RemoveTag) => self.can_pay_tags(1),
            (Side::Runner, Cost::AnyInstalledVirus) => {
                self.rig.iter().any(|p| p.faceup && p.virus > 0)
            }
            (Side::Corp, Cost::TrashGrip) => !self.corp.hand.is_empty(),
            (Side::Runner, Cost::TrashGrip) => !self.runner.hand.is_empty(),
            (_, Cost::Power(n)) => source.power >= i16::from(n),
            (Side::Runner, Cost::Virus(n)) => self.viruses(source) >= i16::from(n),
            (Side::Runner, Cost::Pay(n) | Cost::TrashAndPay(n)) => {
                n == 0 || (n > 0 && n <= pay::ability(self, source.uid))
            }
            _ => false,
        }
    }
}

pub(crate) fn paid(game: &Game, source: &Piece, index: usize) -> Option<&'static Ability> {
    definition(game.ability_print(source))?
        .ability(index)
        .filter(|a| game.can_pay_ability(source, a))
}

pub(crate) fn offer(game: &Game, source: &Piece, out: &mut Vec<Action>) {
    let Some(rule) = definition(game.ability_print(source)) else {
        return;
    };
    for ability in rule.abilities {
        let index = ability.id;
        if game.can_pay_ability(source, ability) {
            out.push(Action::Ability {
                uid: source.uid,
                index,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Action, Phase, Side,
        test_support::{install, restore, table},
    };

    #[test]
    fn activation_targets_follow_the_declared_requirement_independently_of_the_first_effect() {
        let mut g = table();
        let station = install(&mut g, "glenn_station");
        let mining = install(&mut g, "melange_mining_corp");
        let printed = |uid| {
            super::definition(g.piece(uid).unwrap().id)
                .unwrap()
                .abilities[0]
        };
        let storage = printed(station);
        let mut another_lead = printed(mining);
        assert_ne!(another_lead.effects().first(), storage.effects().first());
        another_lead.requirement = storage.requirement;

        // Both actions require at least one side of the exchange. Reusing
        // the storage instruction without that condition must not imply it.
        let check = |game: &crate::Game, available| {
            let source = game.piece(station).unwrap();
            assert_eq!(game.meets_requirements(source, &storage), available);
            assert_eq!(game.meets_requirements(source, &another_lead), available);
        };
        check(&g, true);
        let mut hq = std::mem::take(&mut g.corp.hand);
        check(&g, false);
        let mut optional = storage;
        optional.requirement = None;
        assert!(g.meets_requirements(g.piece(station).unwrap(), &optional));
        let mut held = hq.pop().unwrap();
        held.host = Some(station);
        g.hosted.push(held);
        check(&g, true);
    }

    #[test]
    fn install_requirements_respect_the_printed_filter_and_empty_activation_policy() {
        let mut g = table();
        let fabricator = install(&mut g, "vaporframe_fabricator");
        let assembly = install(&mut g, "advanced_assembly_lines");
        let crew = install(&mut g, "bioroid_work_crew");
        let repeat = install(&mut g, "successful_field_test");
        g.corp.identity.id = crate::id("saraswati_mnemonics_endless_exploration").unwrap();
        let identity = g.corp.identity.uid;
        let available = |game: &crate::Game, uid| {
            let source = game.piece(uid).unwrap();
            let a = &super::definition(source.id).unwrap().abilities[0];
            game.meets_requirements(source, a)
        };
        let mut hq = std::mem::take(&mut g.corp.hand);
        assert!(!available(&g, fabricator));
        assert!(!available(&g, identity));
        assert!(available(&g, assembly));
        assert!(!available(&g, crew));
        g.phase = Phase::Response;
        g.operation_window = true;
        assert!(available(&g, crew));
        assert!(g.requirement_met(g.piece(repeat).unwrap(), super::Requirement::InstallFromHq));

        let mut target = hq.pop().unwrap();
        target.id = crate::id("ice_wall").unwrap();
        g.corp.hand.push(target);
        assert!(available(&g, fabricator));
        assert!(
            !available(&g, identity),
            "ice cannot be installed in a root"
        );
        g.corp.hand[0].id = crate::id("project_atlas").unwrap();
        assert!(available(&g, identity));
    }

    #[test]
    fn redirect_requires_a_new_position_before_success_and_a_live_approach_for_ice_costs() {
        use crate::run::Window;
        let mut g = table();
        let ice = install(&mut g, "ice_wall");
        let agenda = install(&mut g, "proprionegation");
        g.corp.identity.id = crate::id("aginfusion_new_miracles_for_a_new_world").unwrap();
        let identity = g.corp.identity.uid;
        let available = |game: &crate::Game, uid| {
            let source = game.piece(uid).unwrap();
            game.meets_requirements(source, &super::definition(source.id).unwrap().abilities[0])
        };
        assert!(!available(&g, agenda));
        g.apply(Action::Run("hq".into())).unwrap();
        let run = g.run.as_mut().unwrap();
        run.phase = Window::ApproachIce;
        run.ice = Some(ice);
        run.position = 1;
        assert!(
            !available(&g, identity),
            "a rezzed ice cannot pay this cost"
        );
        g.piece_mut(ice).unwrap().rezzed = false;
        assert!(available(&g, identity));
        assert!(available(&g, agenda));

        let moved = g.server_mut("hq").unwrap().ice.pop().unwrap();
        g.server_mut("archives").unwrap().ice.push(moved);
        g.run.as_mut().unwrap().server = "archives".into();
        assert!(!available(&g, agenda), "already at the outermost position");
        g.run.as_mut().unwrap().phase = Window::Movement;
        assert!(!available(&g, identity));
        assert!(available(&g, agenda));
        g.run.as_mut().unwrap().phase = Window::Success;
        assert!(!available(&g, agenda));
    }

    #[test]
    fn scoring_an_advanced_asset_spends_the_counters_without_scoring_an_agenda() {
        let mut g = table();
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.corp.clicks = 3;
        let uid = install(&mut g, "false_flag");
        let score = Action::Ability { uid, index: 0 };
        g.piece_mut(uid).unwrap().advancement = 6;
        assert!(!g.actions().contains(&score));
        g.piece_mut(uid).unwrap().advancement = 7;
        let mut g = restore(&g);
        g.apply(score).unwrap();
        assert_eq!(g.corp.points, 3);
        assert_eq!(g.corp.scored[0].uid, uid);
        assert_eq!(g.corp.scored[0].advancement, 0);
        assert!(!g.scored_this_turn);
    }

    #[test]
    fn first_double_discount_does_not_stack_and_survives_restore() {
        let mut g = table();
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.corp.clicks = 3;
        let double = crate::id("blue_level_clearance").unwrap();
        g.corp.hand[0].id = double;
        assert_eq!(g.play_clicks(double), 2);
        install(&mut g, "synchrocyclotron");
        install(&mut g, "synchrocyclotron");
        assert_eq!(g.play_clicks(double), 1);
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a,Action::Play{uid,..} if *uid==g.corp.hand[0].uid))
            .unwrap();
        g.apply(action).unwrap();
        assert_eq!(g.corp.clicks, 2);
        assert_eq!(restore(&g).play_clicks(double), 2);
    }

    #[test]
    fn cashing_out_uses_the_counters_before_the_card_leaves_play() {
        let mut g = table();
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.corp.clicks = 3;
        let uid = install(&mut g, "grndl_refinery");
        g.piece_mut(uid).unwrap().advancement = 3;
        let before = g.corp.credits;
        let mut g = restore(&g);
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.corp.credits, before + 12);
        assert_eq!(g.corp.clicks, 2);
        assert_eq!(g.corp.discard.last().unwrap().advancement, 0);
    }

    #[test]
    fn either_paid_mode_spends_its_own_advance_cost_and_trashes_the_source() {
        let mut g = table();
        g.phase = Phase::Response;
        g.side = Side::Corp;
        let uid = install(&mut g, "ngo_front");
        let one = Action::Ability { uid, index: 0 };
        let two = Action::Ability { uid, index: 1 };
        assert!(!g.actions().contains(&one));
        g.piece_mut(uid).unwrap().advancement = 1;
        assert!(g.actions().contains(&one));
        assert!(!g.actions().contains(&two));
        g.piece_mut(uid).unwrap().advancement = 2;
        let before = g.corp.credits;
        for (action, gain) in [(one, 5), (two, 8)] {
            let mut replay = restore(&g);
            replay.apply(action).unwrap();
            assert_eq!(replay.corp.credits, before + gain);
            assert!(replay.corp.discard.iter().any(|p| p.uid == uid));
        }
    }
}

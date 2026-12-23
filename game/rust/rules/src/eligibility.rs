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

    pub(crate) fn ability_counters(&self, p: &Piece) -> trace7_cards::ability::Counters {
        trace7_cards::ability::Counters {
            runner_resource: self.installed_resource(),
            trashed_program: self.trashed_program(),
            credits: p.credits,
            viruses: self.viruses(p),
            physical_viruses: p.virus,
            installed_hq: self.installed_hq,
            power: p.power,
            advancement: p.advancement,
            bad_pub: self.bad_pub,
            runner_credits: self.runner.credits,
        }
    }

    pub fn requirement_met(&self, source: &Piece, requirement: Requirement) -> bool {
        match requirement {
            Requirement::AllCentrals => self.all_centrals(),
            Requirement::OwnTurn => self.active == source.id.card().side,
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
            Requirement::Untagged => self.runner.tags == 0,
            Requirement::Tagged => self.runner.tags > 0,
            Requirement::DuringRun => self.run.is_some(),
            Requirement::GripInstall(cards, amount) => {
                crate::runner::has_install(self, cards, amount)
            }
            Requirement::BrokenSubroutine => self
                .run
                .as_ref()
                .is_some_and(|r| r.subs.iter().any(|s| s.broken)),
            Requirement::DuringOtherRun => {
                self.run.is_some() && !self.requirement_met(source, Requirement::DuringLocalRun)
            }
            Requirement::DuringLocalRun => self
                .run
                .as_ref()
                .and_then(|r| self.server(&r.server))
                .is_some_and(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == source.uid)),
            Requirement::RunTarget(_) => {
                self.run.is_some() && crate::corp_extra::selection::has_target(self, source)
            }
            Requirement::MoveUpgrade => {
                self.manual_windows[Side::Corp as usize]
                    || corp_extra::orders::movable_upgrades(self).next().is_some()
            }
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
            Requirement::Threat(n) => self.stats().threat >= n,
            Requirement::OncePerRunAtThreat { minimum, .. } => {
                self.stats().threat >= minimum
                    && self.requirement_met(source, Requirement::OncePerRun)
            }
            Requirement::OncePerRun => self
                .run
                .as_ref()
                .is_some_and(|r| !r.activated.contains(&source.uid)),
            Requirement::AdvancementTarget(target) => {
                (target != trace7_cards::orders::Placement::AdvanceableIce
                    && self.manual_windows[Side::Corp as usize])
                    || corp_extra::orders::placement_targets(self, target)
                        .next()
                        .is_some()
            }
            Requirement::Archives => {
                !self.corp.discard.is_empty() || self.manual_windows[Side::Corp as usize]
            }
            Requirement::Rd => {
                !self.corp.deck.is_empty() || self.manual_windows[Side::Corp as usize]
            }
            Requirement::MarkedIce(_) => self.run.as_ref().and_then(|r| r.ice).is_some_and(|ice| {
                self.runner_state
                    .marked_ice
                    .iter()
                    .find(|(owner, _)| *owner == source.uid)
                    .is_none_or(|(_, selected)| *selected == Some(ice))
            }),
            Requirement::Grip => !self.runner.hand.is_empty(),
            Requirement::RunnerScoredCard => !self.runner.scored.is_empty(),
            Requirement::UnrezzedCard => self.free_rez_targets().next().is_some(),
            Requirement::Heap => !self.runner.discard.is_empty(),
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
            Requirement::CanSwap => corp_extra::selection::swappable(self).next().is_some(),
            Requirement::OtherServer => self
                .run
                .as_ref()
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
            && (!ability.once || source.used != Some(self.serial))
            && ability
                .requirement
                .is_none_or(|r| self.requirement_met(source, r))
    }

    fn can_pay_ability(&self, source: &Piece, ability: &Ability) -> bool {
        if ability.encounter().is_some() || !self.meets_requirements(source, ability) {
            return false;
        }
        match (source.id.card().side, ability.cost) {
            (_, Cost::RemoveSelf) => true,
            (Side::Corp, Cost::ForfeitSelf) => self.score_owner(source.uid) == Some(Side::Corp),
            (Side::Corp, Cost::Agenda(n)) => source.agenda >= i16::from(n),
            (Side::Corp, Cost::Advancement(n) | Cost::TrashAndAdvance(n)) => {
                source.advancement >= i16::from(n)
            }
            (Side::Corp, Cost::TrashTarget | Cost::TrashAfterSelection) => true,
            (Side::Corp, Cost::Pay(n)) => n > 0 && self.corp.credits >= n,
            (Side::Corp, Cost::RemoveTag) => self.runner.tags > 0,
            (Side::Runner, Cost::AnyInstalledVirus) => {
                self.rig.iter().any(|p| p.faceup && p.virus > 0)
            }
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
    definition(source.id)?
        .abilities
        .get(index)
        .filter(|a| game.can_pay_ability(source, a))
}

pub(crate) fn offer(game: &Game, source: &Piece, out: &mut Vec<Action>) {
    let Some(rule) = definition(source.id) else {
        return;
    };
    for (index, ability) in rule.abilities.iter().enumerate() {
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

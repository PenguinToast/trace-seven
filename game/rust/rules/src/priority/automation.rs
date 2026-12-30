//! A recommendation operates on an existing decision. It cannot grant
//! permission, waive a cost, or add a target to the underlying offer.
use crate::{Action, Event, Game, Phase, Side, Uid, run, runner};

pub struct Automation<'a> {
    game: &'a Game,
}

/// Inputs to the current decision. The mode of an already-open movement
/// window belongs to the run itself, independently of future defaults.
#[derive(PartialEq, Eq)]
pub struct WindowPolicy {
    pub manual: [bool; 2],
    pub start_smart: Option<[bool; 2]>,
    pub encounter_smart: Option<[bool; 2]>,
    pub review_programs: bool,
    pub always_review_programs: bool,
}

impl Game {
    pub fn window_policy(&self) -> WindowPolicy {
        WindowPolicy {
            manual: self.manual_windows,
            start_smart: self.start_smart,
            encounter_smart: self.encounter_smart,
            review_programs: self.runner_state.review_programs,
            always_review_programs: self.runner_state.always_review_programs,
        }
    }

    pub fn configure_windows(&mut self, policy: WindowPolicy) {
        run::configure(self, policy.manual);
        self.start_smart = policy.start_smart;
        self.encounter_smart = policy.encounter_smart;
        self.runner_state.review_programs = policy.review_programs;
        self.runner_state.always_review_programs = policy.always_review_programs;
    }

    pub fn automation(&self) -> Automation<'_> {
        Automation { game: self }
    }
}

impl Automation<'_> {
    pub fn smart(&self, seat: Side) -> bool {
        !self.game.manual_windows[seat as usize]
    }

    /// A prior choice can supply a missing target. Defer the source on the
    /// Smart menu, but keep it in the rules' pending list. A timing change on
    /// an already open order must never strand the player with no choices.
    fn useful_order(&self, uid: Uid, event: Event) -> bool {
        let g = self.game;
        g.trigger_available(uid, event)
            || g.order_occurrences()
                .filter(|&(id, e)| g.trigger_available(id, e))
                .nth(1)
                .is_none()
    }

    /// An optional spend may be legal with no productive target. The
    /// player menu can omit it in Smart mode, without changing the decision
    /// seen by a bot, a saved answer, or an explicit hold.
    /// Only the owner sees this menu. Public timing must use the separate
    /// concealed-target check in `smart_ability`.
    pub fn useful_offer(&self, action: &Action) -> bool {
        // The amount picker spans every combination of these identical
        // rewards. A hold can still answer the next instruction on its own.
        if self.smart(Side::Runner)
            && matches!(
                self.game.runner_pending,
                Some(runner::Pending::CounterRewards { .. })
            )
            && matches!(action, Action::Runner(runner::Choice::Confirm(_)))
        {
            return false;
        }
        // A single indistinguishable copy has no meaningful decline of
        // its own when the menu offers a decline for this exact group.
        // Keep the individual answer legal for manual play and recovery.
        if *action == Action::Runner(runner::Choice::Pass)
            && let Some(runner::Pending::Protection(offer)) = &self.game.runner_pending
            && offer.repeated(self.game).is_some()
        {
            return false;
        }
        if *action == Action::Answer(false)
            && self.game.phase == Phase::Choice
            && self.smart(self.game.side)
            && match self.game.side {
                Side::Runner => self.game.joint_encounter_decline().is_some(),
                Side::Corp => matches!(
                    self.game.matching_window(),
                    Some((trace7_cards::reactions::Decline::Copies(_), _))
                ),
            }
        {
            return false;
        }
        if *action == Action::Answer(true)
            && self
                .game
                .start_question()
                .is_some_and(|q| !q.enabled(self.game))
        {
            return false;
        }
        if let Action::Encounter(run::Choice::Archives(uid)) = *action {
            return !self.game.deferred_discard(uid);
        }
        if matches!(self.game.phase, Phase::Choice | Phase::Runner)
            && let Some((_, source, Some(event))) = self.game.order_binding(action)
        {
            return self.useful_order(source, event);
        }
        let Action::Ability { uid, index } = *action else {
            return true;
        };
        let g = self.game;
        let Some(p) = g.piece(uid) else { return true };
        g.printed_ability(p, index)
            .and_then(|text| text.ability.useful_when)
            .is_none_or(|r| g.requirement_met(p, r))
    }

    pub(crate) fn funding(&self, side: Side, needs_consent: bool) -> bool {
        !needs_consent && !self.game.manual_funding[side as usize]
    }

    pub(crate) fn finish_program_review(&self) -> bool {
        self.smart(Side::Runner) && !self.game.runner_state.always_review_programs
    }

    pub(crate) fn selection(&self, menu: &[Action]) -> Option<usize> {
        let g = self.game;
        if let Some(index) = g.automatic_run_choice(menu) {
            return Some(index);
        }
        // Finish a memory shortage as soon as the install fits unless the
        // Runner explicitly requested a review of the remaining options.
        if self.finish_program_review()
            && g.side == Side::Runner
            && matches!(
                &g.runner_pending,
                Some(runner::Pending::Memory {
                    requested: false,
                    ..
                })
            )
        {
            return menu
                .iter()
                .position(|a| *a == Action::Runner(runner::Choice::Keep));
        }
        if menu.len() != 1 || !self.smart(g.side) {
            return None;
        }
        (crate::corp_extra::automatic_choice(g, menu) || self.forced(menu)).then_some(0)
    }

    fn forced(&self, menu: &[Action]) -> bool {
        let g = self.game;
        match menu {
            [Action::Runner(runner::Choice::Run(_))] => {
                matches!(g.runner_pending, Some(runner::Pending::Route { .. }))
            }
            [Action::Runner(runner::Choice::Mode(_))] => {
                matches!(g.runner_pending, Some(runner::Pending::Modes(ref progress)) if !progress.picked.is_empty())
            }
            [
                action @ Action::Runner(
                    runner::Choice::Pick(_)
                    | runner::Choice::Host(_)
                    | runner::Choice::Resource(runner::resource::Choice::Card(_)),
                ),
            ] => runner::forced(g, action),
            [Action::Select(_)] if g.phase == Phase::Run => g.run.as_ref().is_some_and(|r| {
                matches!(
                    r.phase,
                    run::Window::CopyIce(_)
                        | run::Window::OtherRoot
                        | run::Window::Pick(
                            trace7_cards::ice::Pick::RemoveHeap { .. }
                                | trace7_cards::ice::Pick::Advance
                        )
                )
            }),
            [Action::Select(_)] => g
                .prompt
                .is_some_and(|p| crate::effects::Prompt::forced_target_for(g, p.source, p.effect)),
            // A destination picker can belong to an encounter just as it
            // can to another effect. Leave the initial install, expense
            // and replacement decisions to the Corp.
            [
                Action::Install {
                    uid,
                    server: Some(server),
                    cost: 0,
                },
            ] if matches!(g.phase, Phase::Choice | Phase::Run) => {
                g.uncontested_destination(*uid, server)
            }
            _ => false,
        }
    }
}

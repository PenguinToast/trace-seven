//! A recommendation operates on an existing decision. It cannot grant
//! permission, waive a cost, or add a target to the underlying offer.
use crate::{Action, Event, Game, Phase, Side, Uid, run, runner};

pub struct Automation<'a> {
    game: &'a Game,
}

impl Game {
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
        if let Some(t) = self.game.ordered_instruction(action) {
            return self.useful_order(t.source, t.event);
        }
        let Action::Ability { uid, index } = *action else {
            return true;
        };
        let g = self.game;
        let Some(p) = g.piece(uid) else { return true };
        crate::definition(g.ability_print(p))
            .and_then(|d| d.ability(index))
            .and_then(|a| a.useful_when)
            .is_none_or(|r| g.requirement_met(p, r))
    }

    pub(crate) fn funding(&self, side: Side, needs_consent: bool) -> bool {
        !needs_consent && !self.game.manual_funding[side as usize]
    }

    pub(crate) fn selection(&self, menu: &[Action]) -> Option<usize> {
        let g = self.game;
        if let Some(index) = g.automatic_run_choice(menu) {
            return Some(index);
        }
        // Keep the existing rig only when the legal menu offers that option.
        // This still goes through funding and final install validation.
        if self.smart(Side::Runner)
            && g.side == Side::Runner
            && !g.runner_state.always_review_programs
            && matches!(
                g.runner_pending,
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
            [Action::Runner(runner::Choice::Pick(uid) | runner::Choice::Host(uid))] => {
                runner::forced(g, *uid)
            }
            [Action::Runner(runner::Choice::Resource(runner::resource::Choice::Card(_)))] => {
                matches!(g.runner_pending.as_ref(), Some(runner::Pending::Resource(p))
                        if matches!(p.question, runner::resource::Question::Recover { top:true }))
            }
            [Action::Select(_)] if g.phase == Phase::Run => g.run.as_ref().is_some_and(|r| {
                matches!(
                    r.phase,
                    run::Window::CopyIce(_)
                        | run::Window::Pick(
                            trace7_cards::ice::Pick::RemoveHeap { .. }
                                | trace7_cards::ice::Pick::Advance
                        )
                )
            }),
            [Action::Select(_)] => g.prompt.is_some_and(|p| p.forced_target(g)),
            [
                Action::Install {
                    uid,
                    server: Some(server),
                    cost: 0,
                },
            ] if g.phase == Phase::Choice => g.uncontested_destination(*uid, server),
            _ => false,
        }
    }
}

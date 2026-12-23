//! Shortcuts compose ordinary choices. They are offered to the acting seat
//! only, outside enumeration of the underlying paid window and costs.
use super::Window::{
    Access, ApproachServer, Bypass, Initiation, Inward, Movement, SelectAccess, Success,
};
use super::*;

mod archives;

pub(super) fn pin(g: &mut Game) -> Result<()> {
    // Preferences can change during a pending prompt. Freeze the presentation
    // for the next paid window without changing what either player may pay.
    let smart = match (g.run_timing, active(g)?.phase) {
        (Some(timing), Movement) => timing.movement,
        (Some(timing), ApproachServer) => timing.approach_server[g.side as usize],
        _ => g.automation().smart(g.side),
    };
    current(g)?.manual = !smart;
    Ok(())
}

pub(crate) fn offers(g: &Game, out: &mut Vec<Action>) {
    let Some(run) = &g.run else { return };
    if combined_movement(g) {
        out.push(Action::Continue);
        if !run.jack_locked() && run.can_afford_exit(g) {
            out.push(Action::Encounter(Choice::JackOut));
        }
        crate::runner::paid(g, out);
        return;
    }
    if run.phase == ApproachServer {
        toll::previews(g, out);
    } else if ice_preview(g).is_some() {
        out.extend([Action::Answer(true), Action::Answer(false)]);
    }
    actions(g, out);
    if run.phase == SelectAccess {
        g.decline_options(out);
    }
    // Changing a preference affects only the next offer. Reuse this
    // window's presentation mode so already signed shortcuts stay valid.
    if run.phase == Bypass && !run.manual {
        bypass_shortcuts(g, run, out);
    }
}

/// Translate the accepted shortcut to a legal pass and a typed conditional
/// instruction. Automatic passes never queue a second decision implicitly.
pub(crate) fn prepare_offer(g: &mut Game, mut a: Action) -> Result<Action> {
    if g.phase != Phase::Run || g.funding.is_some() || g.prevention.is_some() {
        return Ok(a);
    }
    if active(g)?.phase == Movement {
        movement::record(g, &mut a)?;
    }
    if g.run
        .as_ref()
        .is_some_and(|r| matches!(r.phase, ApproachServer | Initiation | Inward))
        && a != Action::Continue
    {
        // An early answer is just a pass until the opponent also passes.
        // Intervening paid or rez actions invalidate the original quote.
        if let Some(answer) = toll::Answer::from_action(&a) {
            let source = early(g).ok_or("Missing approach question")?;
            let intent = ApproachAnswer::new(g, source, answer)?;
            current(g)?.early = Some(intent);
            a = Action::Continue;
        } else if let Some(mut intent) = active(g)?.early.filter(|a| !a.interrupted) {
            intent.interrupted = true;
            intent.intervened = match a {
                Action::Ability { uid, .. }
                | Action::Rez { uid, .. }
                | Action::Encounter(Choice::Pump { uid, .. }) => g.piece(uid).map(Into::into),
                _ => None,
            };
            current(g)?.early = Some(intent);
        }
    }
    Ok(a)
}

impl Game {
    pub(crate) fn automatic_run_choice(&self, menu: &[Action]) -> Option<usize> {
        if menu.is_empty()
            || !self.automation().smart(self.side)
            || self.funding.is_some()
            || self.prevention.is_some()
            || self.is_finished()
        {
            return None;
        }
        if self.declined_break_reaction() {
            return menu.iter().position(|a| *a == Action::Answer(false));
        }
        if self.side == Side::Runner && matches!(menu, [Action::Select(_)]) {
            if self.prompt.is_some_and(|p| {
                matches!(
                    p.effect,
                    Effect::RunInstruction(trace7_cards::selection::RunInstruction::DerezProtector)
                )
            }) {
                return Some(0);
            }
            // The first grip loss always needs consent. Only the final,
            // unavoidable card may follow an already accepted payment.
            let grip = self
                .aside_grip()
                .or_else(|| self.run.as_ref()?.grip_progress());
            if let Some((count, selected)) = grip
                && !selected.is_empty()
                && selected.len() + 1 == usize::from(count)
                && self.runner.hand.len() == usize::from(count)
            {
                return Some(0);
            }
        }
        if self.phase != Phase::Run {
            return None;
        }
        let run = self.run.as_ref()?;
        match run.phase {
            // A chosen HQ payment can commit its last mandatory card only
            // after the Corp has explicitly selected the first one.
            Window::CostCards
                if self.side == Side::Corp
                    && matches!(menu, [Action::Select(_)])
                    && run.cost_cards_remaining() == Some(1) =>
            {
                Some(0)
            }
            Bypass if run.focus.is_none() && equivalent_bypasses(self, run) => {
                let first = run.pending.first()?.order();
                menu.iter().position(|a| *a == Action::Encounter(first))
            }
            // A second run can be unaffordable until an earlier reaction
            // pays out. Keep it pending and present the full choice once
            // the price is met. Multiple live reactions still need ordering.
            Window::RunEnd if run.pending.len() > 1 && !run.follows(self) => {
                let mut live = run
                    .pending
                    .iter()
                    .filter(|t| !matches!(t.event, RunEvent::FollowUp));
                let first = live.next()?;
                if live.next().is_some() {
                    return None;
                }
                let RunEvent::Emit(event) = first.event else {
                    return None;
                };
                if self.order_hint(first.uid, event)?.group.is_some() {
                    return None;
                }
                menu.iter()
                    .position(|a| *a == Action::Encounter(first.order()))
            }
            Success if run.pending.len() > 1 => {
                let index = self.automatic_first(
                    run.pending_order()
                        .map(|(uid, event)| self.order_hint(uid, event?)),
                )?;
                let first = run.pending.get(index)?.order();
                menu.iter().position(|a| *a == Action::Encounter(first))
            }
            SelectAccess if self.side == Side::Runner && self.archives_quick() => {
                self.automatic_archive_selection(run, menu)
            }
            Access if self.public_discard(menu) => Some(0),
            _ => None,
        }
    }

    pub(crate) fn public_discard(&self, menu: &[Action]) -> bool {
        self.phase == Phase::Run
            && self.side == Side::Runner
            && self.automation().smart(Side::Runner)
            && matches!(menu, [Action::Encounter(Choice::Leave)])
            && self.run.as_ref().is_some_and(|r| {
                r.phase == Access
                    && r.breach_server() == "archives"
                    && r.access
                        .is_some_and(|id| self.corp.discard.iter().any(|p| p.uid == id && p.faceup))
            })
    }
}

fn equivalent_bypasses(g: &Game, r: &Run) -> bool {
    let ids: Vec<_> = r
        .focus
        .into_iter()
        .chain(r.pending.iter().map(|t| t.uid))
        .collect();
    g.identical_sources(Side::Runner, r.ice, &ids)
}

fn bypass_shortcuts(g: &Game, r: &Run, out: &mut Vec<Action>) {
    let decline = |uid| {
        let p = g.piece(uid)?;
        definition(p.id)?.bypass?.decline.map(|_| p.id)
    };
    if let Some(uid) = r.focus {
        if decline(uid).is_some() && equivalent_bypasses(g, r) {
            out.retain(|a| {
                !matches!(
                    a,
                    Action::Encounter(Choice::BypassDecline) | Action::Answer(false)
                )
            });
            out.push(Action::Encounter(Choice::SkipBypasses(uid)));
        }
        return;
    }
    for (i, t) in r.pending.iter().enumerate() {
        if let Some(id) = decline(t.uid)
            && r.pending[..i]
                .iter()
                .filter(|p| decline(p.uid) == Some(id))
                .count()
                == 1
        {
            out.push(Action::Encounter(Choice::SkipBypasses(t.uid)));
        }
    }
}

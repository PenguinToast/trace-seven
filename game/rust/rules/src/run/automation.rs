//! Shortcuts compose ordinary choices. They are offered to the acting seat
//! only, outside enumeration of the underlying paid window and costs.
use super::Window::{
    Access, ApproachServer, Bypass, Initiation, Inward, Movement, SelectAccess, Success,
};
use super::*;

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
    if run.phase == Bypass && g.automation().smart(Side::Runner) {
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
        current(g)?.early = None;
        if let Some(answer) = toll::Answer::from_action(&a) {
            let source = early(g).ok_or("Missing approach question")?;
            current(g)?.early = Some((source, answer));
            a = Action::Continue;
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
            || self.winner.is_some()
        {
            return None;
        }
        if self.side == Side::Runner
            && self.prompt.is_some_and(|p| {
                matches!(p.effect, Effect::OfferExtraBreak(_))
                    && self.declined_extra_break(p.source)
            })
        {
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
            Bypass if run.focus.is_none() && equivalent_bypasses(self, run) => {
                let first = run.pending.first()?.order();
                menu.iter().position(|a| *a == Action::Encounter(first))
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
                // Public discards with no effects can wait until the sole
                // agenda is accessed. Never commit the steal or skip a tool.
                // Re-evaluate the other accesses after the player responds.
                let mut agenda = None;
                for (i, action) in menu.iter().enumerate() {
                    let Action::Encounter(Choice::Archives(uid)) = action else {
                        return None;
                    };
                    if self.plain_discard(run, *uid) {
                        continue;
                    }
                    if agenda.is_some()
                        || self.can_order_archives()
                        || !self
                            .corp
                            .discard
                            .iter()
                            .any(|p| p.uid == *uid && p.faceup && p.id.card().kind == Kind::Agenda)
                    {
                        return None;
                    }
                    agenda = Some(i);
                }
                Some(agenda.unwrap_or(0))
            }
            Access if self.public_discard(menu) => Some(0),
            _ => None,
        }
    }

    pub(crate) fn public_discard(&self, menu: &[Action]) -> bool {
        self.phase == Phase::Run
            && self.side == Side::Runner
            && matches!(menu, [Action::Encounter(Choice::Leave)])
            && self.run.as_ref().is_some_and(|r| {
                r.phase == Access
                    && r.breach_server() == "archives"
                    && r.access
                        .is_some_and(|id| self.corp.discard.iter().any(|p| p.uid == id && p.faceup))
            })
    }

    fn plain_discard(&self, r: &Run, uid: Uid) -> bool {
        let Some(p) = self.corp.discard.iter().find(|p| p.uid == uid && p.faceup) else {
            return false;
        };
        // Check identity only after the public-face guard. The selection
        // is revisited after each card, including after an intervening prompt.
        p.id.card().kind != Kind::Agenda
            && !breach::observes_archive(self, r, p.id)
            && !self.runner_state.remove_on_access.contains(&p.id)
            && r.predictions.is_empty()
            && r.trash_next_access.is_none()
            && effects(p.id, Event::Accessed).next().is_none()
            && effects(p.id, Event::AccessedUninstalled).next().is_none()
            && !(p.id.card().kind == Kind::Operation
                && self.runner.identity.used != Some(self.serial)
                && self.matches_trigger(&self.runner.identity, Event::FirstOperationAccess))
            && self.hosts_on_access(p).next().is_none()
            && self.before_archives_access(uid).next().is_none()
    }
}

fn equivalent_bypasses(g: &Game, r: &Run) -> bool {
    let ids: Vec<_> = r
        .focus
        .into_iter()
        .chain(r.pending.iter().map(|t| t.uid))
        .collect();
    g.equivalent_order(Side::Runner, r.ice, &ids)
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

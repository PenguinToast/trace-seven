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
    let run = active(g)?;
    let smart = match (g.run_timing, run.phase) {
        (Some(timing), Movement) => timing.movement,
        (Some(timing), ApproachServer) => timing.approach_server[g.side as usize],
        _ => g.automation().smart(g.side),
    };
    // Check the ordinary paid options before offering Continue and Jack Out
    // together. An existing movement intent keeps both choices available
    // after an interruption, even if a new ability now warrants a pause.
    let paid_stop = smart
        && g.side == Side::Runner
        && run.phase == Movement
        && !run.displaced()
        && run.moving.is_none()
        && {
            let mut paid = Vec::new();
            g.paid(g.side, &mut paid);
            crate::priority::smart_stop(g, g.side, crate::priority::PaidWindow::Movement, &paid)
        };
    current(g)?.manual = !smart || paid_stop;
    Ok(())
}

pub(crate) fn offers(g: &Game, out: &mut Vec<Action>) {
    let Some(run) = &g.run else { return };
    if run.redirected_window() {
        return actions(g, out);
    }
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
    if run.phase == Success && !run.manual {
        // Wait for an earlier effect to enable a dormant instruction. If
        // none are ready, consume one ordinary choice through selection.
        out.clear();
        out.extend(
            run.offered_instructions(g)
                .map(|t| Action::Encounter(t.order())),
        );
        if out.is_empty()
            && let Some(first) = run.pending.first()
        {
            out.push(Action::Encounter(first.order()));
        }
    }
}

/// Translate the accepted shortcut to a legal pass and a typed conditional
/// instruction. Automatic passes never queue a second decision implicitly.
pub(crate) fn prepare_offer(g: &mut Game, mut a: Action) -> Result<Action> {
    if g.phase != Phase::Run || g.answer_overlay() {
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
                | Action::Encounter(Choice::Granted { uid, .. })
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
        if menu.is_empty() || self.answer_overlay() || self.is_finished() {
            return None;
        }
        if !self.automation().smart(self.side) {
            // The final Archives card has no competing order. Only the
            // Quick menu needs a separate pick for its combined controls.
            // In Manual advance the unique public target, then stop for
            // each replacement, access and payment in the usual way.
            return (self.phase == Phase::Run
                && self.side == Side::Runner
                && matches!(menu, [Action::Encounter(Choice::Archives(_))])
                && self.run.as_ref().is_some_and(|r| {
                    r.phase == SelectAccess && r.breach.continuing_picks && r.choices.len() == 1
                }))
            .then_some(0);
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
        let first_pending = || {
            let next = run.offered_instructions(self).next()?.order();
            menu.iter().position(|a| *a == Action::Encounter(next))
        };
        // The same public grouping that can combine buttons can also
        // choose the first reaction. Never imply an answer to that reaction
        // or combine repeats of one copy, hidden orders or distinct terms.
        if matches!(
            run.phase,
            Window::Success | Window::RunEnd | Window::ApproachOrder
        ) && menu.len() > 1
            && menu.len() == run.pending.len()
            && run.schedule.is_none()
            && run
                .pending
                .iter()
                .all(|t| matches!(t.event, RunEvent::Emit(_)))
            && self
                .interchangeable(self.side, menu)
                .first()
                .is_some_and(|group| group.len() == menu.len())
        {
            return first_pending();
        }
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
            Bypass if run.focus.is_none() && menu.len() == 1 => Some(0),
            Bypass if run.focus.is_none() && equivalent_bypasses(self, run) => first_pending(),
            // Defer unavailable optional tolls while another instruction
            // can still enable them. Keep every source pending. Only the
            // Corp policy may use its own funds and HQ to pick the order.
            Window::ApproachOrder if self.side == Side::Corp && run.pending.len() > 1 => {
                let mut ready = run.pending.iter().filter(|t| {
                    !matches!(t.event, RunEvent::Emit(Event::ApproachServer))
                        || self
                            .piece(t.uid)
                            .and_then(|p| definition(p.id)?.approach_offer())
                            .is_none_or(|offer| {
                                offer.available(self.corp.credits, self.corp.hand.len())
                            })
                });
                let first = ready.next().or_else(|| run.pending.first())?;
                if ready.next().is_some() {
                    return None;
                }
                menu.iter()
                    .position(|a| *a == Action::Encounter(first.order()))
            }
            // A payout can enable a second run. Keep it pending and
            // reconsider the full order after each instruction. Income
            // already holds the exact amount earned at the end of the run.
            Window::RunEnd if run.pending.len() > 1 && !run.follows(self) => {
                let live = run
                    .pending
                    .iter()
                    .filter(|t| !matches!(t.event, RunEvent::FollowUp));
                let first = self
                    .automatic_first(live.map(|t| {
                        let hint = match t.event {
                            RunEvent::Emit(event) => self.order_hint(t.uid, event),
                            RunEvent::Income(_) => Some(trace7_cards::reactions::Hint::FIXED),
                            _ => None,
                        };
                        (t, t.uid, hint)
                    }))?
                    .order();
                menu.iter().position(|a| *a == Action::Encounter(first))
            }
            Success if run.pending.len() > 1 => {
                if menu.len() == 1 {
                    return Some(0);
                }
                let first = self
                    .automatic_first(run.offered_instructions(self).map(|t| {
                        let hint = t
                            .event
                            .reaction()
                            .and_then(|event| self.order_hint(t.uid, event));
                        (t, t.uid, hint)
                    }))?
                    .order();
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
                    && r.breach
                        .access
                        .is_some_and(|id| self.corp.discard.iter().any(|p| p.uid == id && p.faceup))
            })
    }
}

fn equivalent_bypasses(g: &Game, r: &Run) -> bool {
    let ids: Vec<_> = r
        .focus
        .into_iter()
        .chain(r.offered_instructions(g).map(|t| t.uid))
        .collect();
    r.schedule.is_none() && g.identical_sources(Side::Runner, r.ice, &ids)
}

fn bypass_shortcuts(g: &Game, r: &Run, out: &mut Vec<Action>) {
    let decline = |uid| {
        let p = g.piece(uid)?;
        definition(p.id)?.bypass?.decline.map(|_| p.id)
    };
    if let Some(uid) = r.focus {
        if let Some(id) = decline(uid)
            && r.schedule.is_none()
            && r.offered_instructions(g)
                .any(|t| decline(t.uid) == Some(id))
        {
            // A joint refusal is explicit consent to skip this title.
            // It remains valid on a saved focus even if an obligation
            // now distinguishes the copies. Only interchangeable copies
            // may hide the single refusal. A suspended parent keeps it.
            if equivalent_bypasses(g, r) && !g.preserve_single_bypass_decline() {
                out.retain(|a| {
                    !matches!(
                        a,
                        Action::Encounter(Choice::BypassDecline) | Action::Answer(false)
                    )
                });
            }
            out.push(Action::Encounter(Choice::SkipBypasses(uid)));
        }
        return;
    }
    // Keep dormant abilities in the pending group so an earlier effect
    // can enable them. If none are ready, advance one inert occurrence
    // through the same answer path as a manual decision.
    let mut seen = Vec::new();
    let mut repeated = Vec::new();
    out.clear();
    for t in r.offered_instructions(g) {
        out.push(Action::Encounter(t.order()));
        if let Some(id) = decline(t.uid) {
            if seen.contains(&id) && !repeated.iter().any(|&(print, _)| print == id) {
                repeated.push((id, t.uid));
            }
            seen.push(id);
        }
    }
    if out.is_empty()
        && let Some(first) = r.pending.first()
    {
        out.push(Action::Encounter(first.order()));
    }
    out.extend(
        repeated
            .into_iter()
            .map(|(_, uid)| Action::Encounter(Choice::SkipBypasses(uid))),
    );
}

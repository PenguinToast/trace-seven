//! Each interrupt targets one resolution on the effect stack, even across
//! optional costs and nested bids.
use super::{Action, Damage, Effect, Game, Piece, Result, Side::Runner, Task, Uid};
use crate::{
    Event, run,
    runner::{self, TagWindow},
};
use serde::{Deserialize, Serialize};
use trace7_cards::selection::Interrupt::{self, *};

pub use crate::trace::reduction_copies as copies;

/// The run is part of the attempt. After a suspension a new visit to the
/// same server cannot inherit either a cancellation or the stop itself.
/// Pre-owner saves have the same source and prevented fields.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stop {
    source: Uid,
    prevented: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<run::RunOwner>,
}

impl Stop {
    pub(crate) fn new(g: &Game, source: Uid) -> Self {
        Self {
            source,
            prevented: false,
            owner: run::RunOwner::current(g),
        }
    }

    pub(crate) fn bind(&mut self, owner: run::RunOwner) {
        self.owner.get_or_insert(owner);
    }

    fn pending(&self, g: &Game) -> bool {
        !self.prevented && g.active_run().is_some() && self.owner.is_none_or(|id| id.is_live(g))
    }

    pub(crate) fn finish(self, g: &mut Game) -> Result<()> {
        if self.pending(g) {
            run::finish_by(g, self.source)?;
        }
        Ok(())
    }
}

/// Select the innermost prevention window before checking its kind or
/// remaining amount. An exhausted inner window still shields its parent.
/// Slots are local to a synchronous edit of this stack, never persisted.
enum Window<'a> {
    Damage(usize, &'a super::Pending),
    Tags,
    Resolving,
    Stop(usize, &'a Stop),
}

fn window((slot, task): (usize, &Task)) -> Option<Window<'_>> {
    match task {
        Task::Prevent(hit) => Some(Window::Damage(slot, hit)),
        Task::ResolvePrevention(_) => Some(Window::Resolving),
        Task::ForcedStop(stop) => Some(Window::Stop(slot, stop)),
        Task::FinishTags { .. }
        | Task::Apply {
            effect: Effect::FinishTags,
            ..
        } => Some(Window::Tags),
        _ => None,
    }
}

fn current(g: &Game) -> Option<Window<'_>> {
    // The active damage picker owns the hit outside the task stack. Only
    // its own prevention choices may modify it.
    if g.prevention.is_some() || g.is_finished() {
        return None;
    }
    g.current_instructions().find_map(window)
}

/// A suspended hit stays visible through a nested choice even while it
/// cannot be targeted by an interrupt.
pub(super) fn suspended_hit(g: &Game) -> Option<&super::Pending> {
    g.queue
        .iter()
        .enumerate()
        .rev()
        .filter_map(window)
        .find_map(|window| match window {
            Window::Damage(_, hit) => Some(hit),
            _ => None,
        })
}

pub(super) fn net(g: &Game) -> Option<(usize, &super::Pending)> {
    match current(g)? {
        Window::Damage(slot, hit) if hit.kind == Damage::Net => Some((slot, hit)),
        _ => None,
    }
}

pub(crate) fn tag_window(g: &Game) -> Option<&TagWindow> {
    match current(g)? {
        Window::Tags => g.runner_state.tag_windows.last(),
        _ => None,
    }
}

pub(crate) fn tag_window_mut(g: &mut Game) -> Option<&mut TagWindow> {
    tag_window(g)?;
    g.runner_state.tag_windows.last_mut()
}

pub fn paired_damage(g: &Game) -> u8 {
    tag_window(g)
        .and_then(|window| window.paired_net)
        .unwrap_or(0)
}

pub fn tags(g: &Game) -> u16 {
    tag_window(g).map_or(0, |window| window.remaining)
}

pub(crate) fn first_threat(g: &Game) -> bool {
    let state = &g.runner_state;
    match current(g) {
        Some(Window::Tags) => {
            state.tag_attempts == 1 && state.damage_attempts & super::attempt_bit(Damage::Net) == 0
        }
        Some(Window::Damage(_, hit)) => {
            hit.kind == Damage::Net && hit.first && state.tag_attempts == 0
        }
        _ => false,
    }
}

/// Match after the frame is present, so eligibility and the eventual
/// answer see the same parent. With no observer, resolve synchronously.
pub(crate) fn runner_reacts(g: &mut Game, event: Event) -> Result<bool> {
    let mut pending = Vec::new();
    runner::collect_observers(g, &[Some(event)], None, &mut pending);
    if pending.is_empty() {
        return Ok(false);
    }
    runner::queue_observers(g, pending)?;
    Ok(true)
}

fn stop(g: &Game) -> Option<(usize, &Stop)> {
    match current(g)? {
        Window::Stop(slot, attempt) if attempt.pending(g) => Some((slot, attempt)),
        _ => None,
    }
}

pub fn cause(g: &Game, rule: Interrupt) -> Option<&Piece> {
    let uid = match rule {
        TrashToReduce => crate::trace::reducible_source(g),
        RemoveToContinue => Some(stop(g)?.1.source),
        _ => None,
    }?;
    visible_cause(g, uid)
}

fn visible_cause(g: &Game, uid: Uid) -> Option<&Piece> {
    // A hidden access must never leak through the name of a trace or run stop.
    g.piece(uid).filter(|p| {
        p.rezzed
            || p.faceup
            || p.id.card().side == Runner
            || g.corp.identity.uid == uid
            || g.corp.resolving.iter().any(|q| q.uid == uid)
            || g.corp.scored.iter().any(|q| q.uid == uid)
    })
}

pub(crate) fn pending_stop(g: &Game) -> bool {
    stop(g).is_some()
}

pub(crate) fn prevent_stop(g: &mut Game, source: Uid) -> Result<()> {
    let card = crate::Source::from(g.piece(source).ok_or("Missing prevention source")?);
    let (slot, attempt) = stop(g).ok_or("No pending run stop")?;
    let ice = visible_cause(g, attempt.source).map(|p| (p.uid, p.id));
    let Some(Task::ForcedStop(attempt)) = g.queue.get_mut(slot) else {
        return Err("Missing run stop");
    };
    attempt.prevented = true;
    g.run
        .as_mut()
        .ok_or("Missing interrupted run")?
        .prevented_stop = true;
    g.prevent_in_cascade(source, ice.map(|(uid, _)| uid), None);
    g.record_occurrence(crate::Occurrence::RunEndPrevented {
        card,
        against: ice.map(|(_, id)| id),
    });
    Ok(())
}

// An earlier save can contain an already expanded callback for a card
// consumed by a nested interruption. Check both the cost and its target.
// The resulting trace can resolve after its source has left play.
fn can_pay(g: &Game, source: Uid, rule: Interrupt) -> bool {
    let target = match rule {
        RemoveToContinue => pending_stop(g),
        TrashForTrace => tags(g) > 0 || paired_damage(g) > 0 || g.pending_net() > 0,
        _ => return true,
    };
    target && runner::Observer::Active.available(g, source)
}

pub(crate) fn offer(g: &mut Game, source: Uid, rule: Interrupt) -> Result<()> {
    match rule {
        _ if !can_pay(g, source, rule) => Ok(()),
        TrashToReduce if crate::trace::reducible_source(g).is_none() => Ok(()),
        TrashToReduce => {
            // An older save can contain a single already-expanded callback
            // naming the copy that a nested trace just consumed.
            let Some(uid) = copies(g, source).next().map(|p| p.uid) else {
                return Ok(());
            };
            g.ask(Runner, Runner, uid, Effect::Interrupt(rule))
        }
        PreventThreat if paired_damage(g) > 0 && tags(g) > 0 => {
            g.ask(Runner, Runner, source, Effect::Interrupt(ChooseThreat))
        }
        PreventThreat => prevent(g, source, tags(g) > 0),
        _ => g.ask(Runner, Runner, source, Effect::Interrupt(rule)),
    }
}

pub(crate) fn options(g: &Game, source: Uid, rule: Interrupt, out: &mut Vec<Action>) {
    if rule == TrashToReduce {
        out.extend(reduction_choices(g, source).map(|(action, _)| action));
    } else if can_pay(g, source, rule) {
        out.push(Action::Answer(true));
    }
    out.push(Action::Answer(false));
}

fn reduction_choices(g: &Game, source: Uid) -> impl Iterator<Item = (Action, Uid)> + '_ {
    let grouped = copies(g, source).nth(1).is_some();
    copies(g, source).map(move |p| {
        let action = if grouped {
            Action::Select(p.uid)
        } else {
            Action::Answer(true)
        };
        (action, p.uid)
    })
}

fn prevent(g: &mut Game, source: Uid, tag: bool) -> Result<()> {
    if tag {
        tag_window_mut(g).ok_or("No pending tags")?.remaining = 0;
    } else if let Some(window) = tag_window_mut(g) {
        if let Some(n) = &mut window.paired_net {
            *n = 0;
        }
    } else if g.pending_net() > 0 {
        g.prevent_net(source, usize::MAX)?;
    }
    Ok(())
}

pub(crate) fn apply(g: &mut Game, source: Uid, rule: Interrupt, answer: Action) -> Result<()> {
    match (rule, answer) {
        (ChooseThreat, Action::Answer(tag)) => prevent(g, source, tag),
        (_, Action::Answer(false)) => Ok(()),
        (_, Action::Answer(true)) if !can_pay(g, source, rule) => Err("Expired interrupt"),
        (RemoveToContinue, Action::Answer(true)) => {
            prevent_stop(g, source)?;
            let card = g.detach(source)?;
            g.runner.removed.push(card);
            Ok(())
        }
        (TrashForTrace, Action::Answer(true)) => {
            g.effects(
                Runner,
                source,
                &[Effect::Trace(trace7_cards::trace::Bid::ABILITY)],
            )?;
            g.trash_as_cost(source)
        }
        (TrashToReduce, action) => {
            let (_, uid) = reduction_choices(g, source)
                .find(|(option, _)| *option == action)
                .ok_or("Missing trace interrupt source")?;
            crate::trace::reducible_source(g).ok_or("Missing interruptible trace")?;
            g.used_hardware(uid)?;
            g.effects(Runner, uid, &[Effect::SetTraceBase(0)])?;
            g.trash_for_ability(uid)
        }
        _ => Err("Invalid prevention choice"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Side::Corp,
        test_support::{install, restore, table},
    };

    fn ready(g: &mut Game, query: Interrupt) {
        for _ in 0..12 {
            if g.prompt
                .is_some_and(|p| p.effect == Effect::Interrupt(query))
            {
                return;
            }
            g.apply(Action::Continue).unwrap();
        }
        panic!("No {query:?} interrupt");
    }

    #[test]
    fn a_trace_can_be_reduced_once_by_the_selected_copy_and_still_be_boosted() {
        let mut g = table();
        install(&mut g, "hunter");
        let reward = install(&mut g, "the_back");
        let keep = install(&mut g, "flip_switch");
        let mut single = g.clone();
        single.apply(Action::Run("hq".into())).unwrap();
        ready(&mut single, TrashToReduce);
        single.apply(Action::Answer(true)).unwrap();
        assert_eq!(single.piece(reward).unwrap().power, 1);
        let spend = install(&mut g, "flip_switch");
        g.apply(Action::Run("hq".into())).unwrap();
        ready(&mut g, TrashToReduce);
        assert_eq!(
            g.actions(),
            [
                Action::Select(keep),
                Action::Select(spend),
                Action::Answer(false)
            ]
        );
        let mut g = restore(&g);
        let mut declined = restore(&g);
        declined.apply(Action::Answer(false)).unwrap();
        assert_eq!(declined.piece(reward).unwrap().power, 0);
        g.apply(Action::Select(spend)).unwrap();
        assert!(g.rig.iter().any(|p| p.uid == keep));
        assert!(g.runner.discard.iter().any(|p| p.uid == spend));
        assert_eq!(g.piece(reward).unwrap().power, 1);
        assert!(matches!(g.prompt.unwrap().effect,Effect::Trace(bid) if bid.base==0));
        g.apply(Action::Bid(2)).unwrap();
        g.apply(Action::Bid(0)).unwrap();
        assert_eq!(g.runner.tags, 1);
    }

    mod trace;
    mod windows;

    #[test]
    fn only_the_imminent_run_stop_is_canceled_and_the_runner_can_still_jack_out() {
        let mut g = table();
        install(&mut g, "ice_wall");
        let shield = install(&mut g, "lucky_charm");
        g.successful.push("hq".into());
        g.begin_recording();
        g.apply(Action::Run("hq".into())).unwrap();
        ready(&mut g, RemoveToContinue);
        let mut declined = restore(&g);
        declined.apply(Action::Answer(false)).unwrap();
        assert!(declined.run.is_none());
        assert!(declined.rig.iter().any(|p| p.uid == shield));
        g.apply(Action::Answer(true)).unwrap();
        assert!(g.runner.removed.iter().any(|p| p.uid == shield));
        let row = &g.cascades().next().unwrap().rows[0];
        assert!(row.effects.is_empty());
        assert!(matches!(row.prevented.as_slice(),
            [crate::run::cascade::Prevented::EndRun { source }] if source.name() == "lucky_charm"
        ));
        assert!(g.run.is_some());
        crate::run::jack_out(&mut g).unwrap();
        g.settle().unwrap();
        assert!(g.run.is_none());
    }

    #[test]
    fn declining_the_first_net_or_tag_offer_consumes_the_turn_opportunity() {
        for damage_first in [false, true] {
            let mut g = table();
            install(&mut g, "no_one_home");
            for damage in [damage_first, !damage_first] {
                if damage {
                    g.damage(1, Damage::Net).unwrap()
                } else {
                    g.tag(1).unwrap()
                }
                g.settle().unwrap();
                if damage == damage_first {
                    assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
                    g.apply(Action::Answer(false)).unwrap();
                }
            }
            assert!(g.prompt.is_none());
            assert_eq!((g.runner.tags, g.runner.discard.len()), (1, 1));
        }
    }

    #[test]
    fn a_nested_tag_cannot_borrow_damage_from_a_suspended_threat() {
        use crate::Occurrence::{Damage as Hit, Tags};
        for print in ["byte", "snare"] {
            let mut g = table();
            let source = install(&mut g, print);
            let home = install(&mut g, "no_one_home");
            let grip = g.runner.hand.len();
            g.begin_recording();
            g.start_card(source);
            let outer = g.queue.origin().unwrap();
            g.tag_then_net(source, 1, 3).unwrap();
            assert_eq!(paired_damage(&g), 3);

            // Intervene after the first interrupt has matched, before it
            // resolves. Reuse even the physical source in a new invocation.
            let inner_interrupt = install(&mut g, "forger");
            g.start_card(source);
            let inner = g.queue.origin().unwrap();
            assert_ne!(inner.invocation, outer.invocation);
            g.tag_from(source, 1).unwrap();
            g.settle().unwrap();
            let mut g = restore(&g);
            assert_eq!(g.prompt.unwrap().source, inner_interrupt);
            assert_eq!((tags(&g), paired_damage(&g)), (1, 0));
            g.begin_recording();
            g.apply(Action::Answer(false)).unwrap();
            assert!(
                g.activity()
                    .events
                    .iter()
                    .any(|e| matches!(e.fact, Tags { delta: 1, .. }) && e.origin == inner)
            );
            assert_eq!(g.runner.tags, 1);
            assert_eq!(g.prompt.unwrap().source, home);
            assert_eq!((tags(&g), paired_damage(&g)), (1, 3));
            g.apply(Action::Answer(true)).unwrap();
            g.apply(Action::Bid(0)).unwrap();
            let mut g = restore(&g);
            g.apply(Action::Bid(0)).unwrap();
            assert_eq!(g.prompt.unwrap().effect, Effect::Interrupt(ChooseThreat));
            for prevent_tag in [true, false] {
                let mut fork = restore(&g);
                fork.begin_recording();
                fork.apply(Action::Answer(prevent_tag)).unwrap();
                assert!(fork.runner_state.tag_windows.is_empty());
                assert_eq!(fork.runner.tags, if prevent_tag { 1 } else { 2 });
                assert_eq!(
                    fork.runner.hand.len(),
                    if prevent_tag { grip - 3 } else { grip }
                );
                let threats = fork
                    .activity()
                    .events
                    .iter()
                    .filter(|e| matches!(e.fact, Tags { delta: 1, .. } | Hit { amount: 3, .. }))
                    .collect::<Vec<_>>();
                assert_eq!(threats.len(), 1);
                assert_eq!(threats[0].origin, outer);
            }
        }
    }

    #[test]
    fn an_unsuccessful_trace_prevents_one_of_two_pending_threats() {
        let mut g = table();
        let snare = install(&mut g, "snare");
        install(&mut g, "no_one_home");
        let grip = g.runner.hand.len();
        g.effects(Corp, snare, &[Effect::TagThenNet { tags: 1, net: 3 }])
            .unwrap();
        g.settle().unwrap();
        g.apply(Action::Answer(true)).unwrap();
        g.apply(Action::Bid(0)).unwrap();
        g.apply(Action::Bid(0)).unwrap();
        let mut prevent_tag = restore(&g);
        prevent_tag.apply(Action::Answer(true)).unwrap();
        assert_eq!(
            (prevent_tag.runner.tags, prevent_tag.runner.hand.len()),
            (0, grip - 3)
        );
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!((g.runner.tags, g.runner.hand.len()), (1, grip));
    }
}

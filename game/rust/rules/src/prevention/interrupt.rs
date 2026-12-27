//! These interrupts suspend one precise resolution, not a whole run or turn.
//! Their target stays on the effect stack across optional costs and nested bids.
use super::{Action, Damage, Effect, Game, Piece, Result, Side::Runner, Task, Uid};
use trace7_cards::selection::Interrupt::{self, *};

pub use crate::trace::reduction_copies as copies;

pub fn paired_damage(g: &Game) -> u8 {
    g.runner_state
        .tag_windows
        .last()
        .and_then(|window| window.paired_net)
        .unwrap_or(0)
}

/// A tag interrupt may address only its own paired hit. Do not reach
/// through it to separate net damage suspended underneath.
fn threat_damage(g: &Game) -> usize {
    match g.runner_state.tag_windows.last() {
        Some(window) => usize::from(window.paired_net.unwrap_or(0)),
        None => g.pending_net(),
    }
}

pub fn tags(g: &Game) -> u16 {
    g.runner_state
        .tag_windows
        .last()
        .map_or(0, |window| window.remaining)
}

pub(crate) fn first_threat(g: &Game) -> bool {
    let state = &g.runner_state;
    if state.damage_attempts & super::attempt_bit(Damage::Net) == 0 {
        state.tag_attempts == 1
    } else {
        state.tag_attempts == 0
            && g.queue
                .iter()
                .rev()
                .find_map(|task| match task {
                    Task::Prevent(p) if p.kind == Damage::Net => Some(p.first),
                    _ => None,
                })
                .unwrap_or(true)
    }
}

pub fn cause(g: &Game, rule: Interrupt) -> Option<&Piece> {
    let uid = match rule {
        TrashToReduce => crate::trace::reducible_source(g),
        RemoveToContinue => g.queue.iter().rev().find_map(|task| match task {
            Task::ForcedStop { source, .. } => Some(*source),
            _ => None,
        }),
        _ => None,
    }?;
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
    g.active_run().is_some()
        && g.queue.iter().rev().find_map(|task| match task {
            Task::ForcedStop { prevented, .. } => Some(!prevented),
            _ => None,
        }) == Some(true)
}

pub(crate) fn prevent_stop(g: &mut Game, source: Uid) -> Result<()> {
    let card = crate::Source::from(g.piece(source).ok_or("Missing prevention source")?);
    let ice = cause(g, RemoveToContinue).map(|p| (p.uid, p.id));
    let stop = g.queue.iter_mut().rev().find_map(|task| match task {
        Task::ForcedStop { prevented, .. } => Some(prevented),
        _ => None,
    });
    *stop.filter(|v| !**v).ok_or("No pending run stop")? = true;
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

pub(crate) fn offer(g: &mut Game, source: Uid, rule: Interrupt) -> Result<()> {
    match rule {
        RemoveToContinue if !pending_stop(g) => Ok(()),
        TrashToReduce if crate::trace::reducible_source(g).is_none() => Ok(()),
        TrashToReduce => {
            // An older save can contain a single already-expanded callback
            // naming the copy that a nested trace just consumed.
            let Some(uid) = copies(g, source).next().map(|p| p.uid) else {
                return Ok(());
            };
            g.ask(Runner, Runner, uid, Effect::Interrupt(rule))
        }
        TrashForTrace if tags(g) == 0 && threat_damage(g) == 0 => Ok(()),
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
    } else {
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
        g.runner_state
            .tag_windows
            .last_mut()
            .ok_or("No pending tags")?
            .remaining = 0;
    } else if let Some(window) = g.runner_state.tag_windows.last_mut() {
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

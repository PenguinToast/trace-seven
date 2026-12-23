//! These interrupts suspend one precise resolution, not a whole run or turn.
//! Their target stays on the effect stack across optional costs and nested bids.
use super::{Action, Damage, Effect, Game, Piece, Result, Side::Runner, Task, Uid};
use trace7_cards::selection::Interrupt::{self, *};

pub fn copies(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    let id = g.piece(source).map(|p| p.id);
    crate::runner::active(g).filter(move |p| Some(p.id) == id)
}

pub fn paired_damage(g: &Game) -> u8 {
    g.queue
        .iter()
        .rev()
        .find_map(|t| match t {
            Task::NetAfterTags { remaining, .. } => Some(*remaining),
            _ => None,
        })
        .unwrap_or(0)
}

pub fn tags(g: &Game) -> u16 {
    g.runner_state
        .tag_windows
        .last()
        .map_or(0, |window| window.remaining)
}

pub(crate) fn first_threat(g: &Game) -> bool {
    let state = &g.runner_state;
    if state.damage_attempts & 1 == 0 {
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
    let uid = g.queue.iter().rev().find_map(|task| match (rule, task) {
        (RemoveToContinue, Task::ForcedStop { source, .. })
        | (TrashToReduce, Task::TraceBids { source, .. }) => Some(*source),
        _ => None,
    })?;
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
    g.run.is_some()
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
        TrashToReduce if crate::trace::pending(g).unwrap_or(0) == 0 => Ok(()),
        TrashForTrace if paired_damage(g) == 0 && tags(g) == 0 && g.pending_net() == 0 => Ok(()),
        PreventThreat if paired_damage(g) > 0 && tags(g) > 0 => {
            g.ask(Runner, Runner, source, Effect::Interrupt(ChooseThreat))
        }
        PreventThreat => prevent(g, source, tags(g) > 0),
        _ => g.ask(Runner, Runner, source, Effect::Interrupt(rule)),
    }
}

pub(crate) fn options(g: &Game, source: Uid, rule: Interrupt, out: &mut Vec<Action>) {
    if rule == TrashToReduce && copies(g, source).nth(1).is_some() {
        out.extend(copies(g, source).map(|p| Action::Select(p.uid)));
    } else {
        out.push(Action::Answer(true));
    }
    out.push(Action::Answer(false));
}

fn prevent(g: &mut Game, source: Uid, tag: bool) -> Result<()> {
    if tag {
        g.runner_state
            .tag_windows
            .last_mut()
            .ok_or("No pending tags")?
            .remaining = 0;
    } else if let Some(n) = g.queue.iter_mut().rev().find_map(|t| match t {
        Task::NetAfterTags { remaining, .. } => Some(remaining),
        _ => None,
    }) {
        *n = 0;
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
        (TrashToReduce, Action::Answer(true)) => reduce(g, source),
        (TrashToReduce, Action::Select(uid)) if copies(g, source).any(|p| p.uid == uid) => {
            reduce(g, uid)
        }
        _ => Err("Invalid prevention choice"),
    }
}

fn reduce(g: &mut Game, uid: Uid) -> Result<()> {
    g.effects(Runner, uid, &[Effect::SetTraceBase(0)])?;
    g.trash_as_cost(uid)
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
        let keep = install(&mut g, "flip_switch");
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
        g.apply(Action::Select(spend)).unwrap();
        assert!(g.rig.iter().any(|p| p.uid == keep));
        assert!(g.runner.discard.iter().any(|p| p.uid == spend));
        assert!(matches!(g.prompt.unwrap().effect,Effect::Trace(bid) if bid.base==0));
        g.apply(Action::Bid(2)).unwrap();
        g.apply(Action::Bid(0)).unwrap();
        assert_eq!(g.runner.tags, 1);
    }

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

//! A faceup subset of the stack remains public while the Runner makes room.
//! Return only the cards still held, after all install reactions resolve.
use super::{After, Choice, INVALID, Pending, ask, finish, install};
use crate::{Action, Game, Kind, Piece, Result, Side::Runner, Uid, effects::Task};

pub(crate) const TYPES: [(Kind, &str); 3] = [
    (Kind::Hardware, "hardware"),
    (Kind::Program, "program"),
    (Kind::Resource, "resource"),
];

fn eligible(g: &Game, kind: Kind) -> impl Iterator<Item = &Piece> {
    g.runner.resolving.iter().filter(move |p| {
        p.id.card().kind == kind
            && g.runner_state.held_install.contains(&p.uid)
            && install::eligible(g, p)
    })
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    match pending {
        Pending::ChooseInstallType { .. } => {
            out.extend((0..TYPES.len()).map(|i| Action::Runner(Choice::Amount(i as i16))));
        }
        Pending::ChooseSetAside { kind, .. } => {
            out.extend(eligible(g, *kind).map(|p| Action::Runner(Choice::Pick(p.uid))));
            out.push(Action::Runner(Choice::Pass));
        }
        _ => (),
    }
}

fn hold(g: &mut Game, source: Uid, mut count: u8, kind: Kind) -> Result<()> {
    if !g.runner_state.held_install.is_empty() || count == 0 {
        return Err(INVALID);
    }
    let mut end = 0;
    for card in &g.runner.deck {
        end += 1;
        count -= u8::from(card.id.card().kind == kind);
        if count == 0 {
            break;
        }
    }
    for mut p in g.runner.deck.drain(..end) {
        p.faceup = true;
        g.runner_state.held_install.push(p.uid);
        g.runner.resolving.push(p);
    }
    g.runner_state.free_install = true;
    if eligible(g, kind).next().is_none() {
        shuffle(g)?;
        return finish(g);
    }
    ask(g, Pending::ChooseSetAside { source, kind })
}

pub(super) fn shuffle(g: &mut Game) -> Result<()> {
    g.runner_state.free_install = false;
    for uid in std::mem::take(&mut g.runner_state.held_install) {
        if let Some(i) = g.runner.resolving.iter().position(|p| p.uid == uid) {
            let mut p = g.runner.resolving.remove(i);
            p.faceup = false;
            g.rotate(&mut p);
            g.runner.deck.push(p);
        }
    }
    g.shuffle(Runner);
    Ok(())
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::ChooseInstallType { source, count }, Choice::Amount(index)) => {
            let &(kind, _) = TYPES.get(*index as usize).ok_or(INVALID)?;
            hold(g, source, count, kind)
        }
        (Pending::ChooseSetAside { .. }, Choice::Pass) => {
            shuffle(g)?;
            finish(g)
        }
        (Pending::ChooseSetAside { kind, .. }, Choice::Pick(uid))
            if eligible(g, kind).any(|p| p.uid == *uid) =>
        {
            let p = g.take(*uid)?;
            g.queue.push(Task::RunnerAfter(After::ShuffleHeld));
            install::begin(g, p)
        }
        _ => Err(INVALID),
    }
}

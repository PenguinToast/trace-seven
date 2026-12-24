//! The target and row are separate saved choices. Neither player may
//! inspect unrezzed ice or its subroutines through a copy effect.
use super::{
    Action, Choice, Game, Piece, Result, Run, Side, Uid, Window, active, current, encounter,
    live_subroutines,
};
use trace7_cards::ice::{CopyScope, Subroutine};

fn candidates(g: &Game, source: Uid, scope: CopyScope) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .flat_map(|site| &site.ice)
        .filter(move |ice| {
            ice.rezzed
                && (ice.uid != source || scope.allows_source())
                && scope.subtype().is_none_or(|sub| g.ice_has_type(ice, sub))
        })
}

/// Only suppress a mandatory chain if none of its choices can finish.
/// Each copy fires from the selected ice using the scope of that live
/// instruction. Two different searches can lead back to one another.
fn reachable(
    g: &Game,
    source: Uid,
    scope: CopyScope,
    exit: impl Fn(Option<Subroutine>) -> bool,
) -> bool {
    let mut searches = vec![(source, scope)];
    let mut index = 0;
    while let Some(&(source, scope)) = searches.get(index) {
        let mut has_row = false;
        for ice in candidates(g, source, scope) {
            for row in live_subroutines(g, ice) {
                has_row = true;
                let Subroutine::Copy(next) = row.instruction else {
                    if exit(Some(row.instruction)) {
                        return true;
                    }
                    continue;
                };
                let search = (ice.uid, next);
                if !searches.contains(&search) {
                    searches.push(search);
                }
            }
        }
        if !has_row {
            // An empty first search has no menu. An empty nested search
            // ends the chain, so the choice that led to it must be offered.
            if index != 0 && exit(None) {
                return true;
            }
        }
        index += 1;
    }
    false
}

fn can_finish(g: &Game, source: Uid, scope: CopyScope) -> bool {
    reachable(g, source, scope, |_| true)
}

/// A visible unconditional stop is available through these same legal
/// choices, even if the source instruction was broken on an earlier ice.
pub(crate) fn can_copy_stop(g: &Game, source: Uid, scope: CopyScope) -> bool {
    reachable(g, source, scope, |sub| {
        matches!(sub, Some(Subroutine::EndRun))
    })
}

pub(super) fn offer(g: &mut Game, uid: Uid, scope: CopyScope) -> Result<()> {
    if !can_finish(g, uid, scope) {
        return Ok(());
    }
    let run = current(g)?;
    run.open(Window::CopyIce(scope));
    run.focus = Some(uid);
    g.side = Side::Corp;
    Ok(())
}

pub(super) fn options(g: &Game, run: &Run, out: &mut Vec<Action>) {
    let Some(uid) = run.focus else { return };
    match run.phase {
        Window::CopyIce(scope) => out.extend(
            candidates(g, uid, scope)
                .filter(|ice| live_subroutines(g, ice).next().is_some())
                .map(|ice| Action::Select(ice.uid)),
        ),
        Window::CopyRow => {
            if let Some(ice) = g.piece(uid) {
                out.extend(
                    live_subroutines(g, ice)
                        .enumerate()
                        .map(|(i, _)| Action::Encounter(Choice::Sub(i))),
                );
            }
        }
        _ => (),
    }
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    match (active(g)?.phase, a) {
        (Window::CopyIce(_), Action::Select(uid)) => {
            let run = current(g)?;
            run.open(Window::CopyRow);
            run.focus = Some(uid);
            Ok(())
        }
        (Window::CopyRow, Action::Encounter(Choice::Sub(i))) => {
            let uid = active(g)?.focus.ok_or("Missing subroutine source")?;
            encounter::continue_firing(g)?;
            encounter::fire_row(g, uid, i, true)
        }
        _ => Err("Invalid subroutine selection"),
    }
}

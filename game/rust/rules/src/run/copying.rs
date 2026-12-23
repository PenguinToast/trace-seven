//! The target and row are separate saved choices. Neither player may
//! inspect unrezzed ice or its subroutines through a copy effect.
use super::{
    Action, Choice, Game, Piece, Result, Run, Side, Uid, Window, active, current, encounter,
    live_subroutines,
};
use trace7_cards::ice::{CopyScope, Subroutine};

fn eligible(g: &Game, scope: CopyScope) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .flat_map(|site| &site.ice)
        .filter(move |ice| ice.rezzed && scope.subtype().is_none_or(|sub| g.ice_has_type(ice, sub)))
}

fn picks(g: &Game, source: Uid, scope: CopyScope) -> impl Iterator<Item = Uid> {
    eligible(g, scope)
        .filter(move |p| {
            (p.uid != source || scope.allows_source()) && live_subroutines(g, p).next().is_some()
        })
        .map(|p| p.uid)
}

pub(super) fn offer(g: &mut Game, uid: Uid, scope: CopyScope) -> Result<()> {
    // If every arrow can only repeat this same search there is no possible
    // outcome. Look at live rows, because a granted arrow may open an exit.
    if picks(g, uid, scope).next().is_none()
        || eligible(g, scope).all(|p| {
            live_subroutines(g, p)
                .all(|row| matches!(row.instruction, Subroutine::Copy(other) if other == scope))
        })
    {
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
        Window::CopyIce(scope) => out.extend(picks(g, uid, scope).map(Action::Select)),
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

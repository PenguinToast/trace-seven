//! Light the Fire! moves to the heap before its core damage is suffered.
//! Only the attacked root is blank, from run initiation through success.
use super::*;

pub(crate) fn blank(g: &Game, server: &str) -> bool {
    g.run
        .as_ref()
        .is_some_and(|r| r.fire.is_some() && !r.ended && r.server == server)
}

fn remotes(g: &Game) -> impl Iterator<Item = &'static str> + '_ {
    g.servers
        .iter()
        .filter(|s| s.id.starts_with("remote") && crate::servers::roots::can_run(g, s.id))
        .map(|s| s.id)
}

pub(super) fn available(g: &Game) -> bool {
    remotes(g).next().is_some()
}

pub(super) fn activate(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if !available(g) || g.run.is_some() || g.rig.fire_start.is_some() {
        return Err("Missing remote for Light the Fire");
    }
    g.clicks[RUNNER] -= 1;
    g.rig.fire_start = Some((g.rig.pieces[slot].id, Some(g.discard[RUNNER].len())));
    trash_source(g, slot);
    if !crate::encounter::take(
        g,
        1,
        true,
        Side::Runner,
        crate::encounter::Resume::LightTheFire,
    )? {
        after_damage(g);
    }
    Ok(())
}

pub(crate) fn after_damage(g: &mut Game) {
    g.side = Side::Runner;
    g.phase = Phase::RigChoice;
}

pub(super) fn choices(g: &Game, out: &mut Vec<Action>) {
    out.extend(remotes(g).map(|server| Action {
        kind: "choice",
        purpose: Some("run"),
        mode: Some(server),
        ..Default::default()
    }));
}

pub(super) fn launch(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let server = a
        .mode
        .filter(|&s| remotes(g).any(|r| r == s))
        .ok_or("Missing Light the Fire target")?;
    crate::run::initiate(
        g,
        Action {
            kind: "run",
            server: Some(server),
            ..Default::default()
        },
    )
}

pub(super) fn burn(g: &mut Game) -> Result<(), &'static str> {
    let r = g.run.as_mut().ok_or("Missing Light the Fire run")?;
    let server = r.server;
    let count = std::mem::take(&mut r.roots).len();
    if count == 0 {
        return Ok(());
    }
    // Do not collapse simultaneous trash reactions into a fixed order.
    if crate::servers::roots::active(g, None, "hostile_architecture")
        || crate::servers::roots::active(g, None, "storgotic_resonator")
        || g.servers
            .iter()
            .filter(|s| s.id == server)
            .flat_map(|s| &s.root)
            .any(|p| {
                p.rezzed
                    && matches!(
                        card(p.id).id.as_str(),
                        "nanoetching_matrix" | "vaporframe_fabricator" | "calvin_b4l3y"
                    )
            })
    {
        return Err("Unsupported additional Light the Fire trash reactions");
    }
    for _ in 0..count {
        crate::servers::roots::trash_installed(g, (server, false, 0));
    }
    g.rig.trashed = true;
    crate::identity::runner_trash(g)
}

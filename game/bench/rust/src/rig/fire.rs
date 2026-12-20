//! Light the Fire! moves to the heap before its core damage is suffered.
//! Only the attacked root is blank, from run initiation through success.
use super::*;

pub(crate) fn blank(g: &Game, server: &str) -> bool {
    g.run
        .as_ref()
        .is_some_and(|r| r.fire.is_some() && !r.ended && r.server == server)
}

pub(super) fn activate(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if !has_remote(&g.servers) || g.run.is_some() || g.rig.fire_start.is_some() {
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

pub(super) fn burn(g: &mut Game) -> Result<(), &'static str> {
    let r = g.run.as_mut().ok_or("Missing Light the Fire run")?;
    if r.access_lock {
        // Ansel prevents the trash itself. The roots are still accessed.
        return crate::reactions::resume(g);
    }
    let targets = r.roots.drain(..).map(|i| (r.server, false, i)).collect();
    crate::run::trash::batch(g, targets, crate::reactions::resume)
}

//! The last encounter instruction precedes movement, a forced return, or
//! run end. A movement window may still display the already settled ice.
use super::*;
use crate::reactions::{self as windows, EncounterEnd::*, Source, Window, triggers};

pub(crate) fn encounter_end(
    g: &mut Game,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let mut w = Window::nested(g, "encounterEnd", Phase::EncounterChoice, finish);
    let Some(run) = &mut g.run else {
        return finish(g);
    };
    if let Some(e) = &mut run.encounter {
        if std::mem::replace(&mut e.ended, true) {
            return finish(g);
        }
        let site = e.site;
        if let Some(rule) = triggers(e.ice).on_encounter_end
            && g.servers
                .get(site)
                .is_some_and(|p| p.instance == e.instance && p.rezzed)
            && !crate::rig::hosts::attached(g, site, "hush")
        {
            let handler: windows::Handler = match rule {
                Cloud => cloud,
                Seeker => seeker,
                Dragon => return Err("Invalid ice encounterEnd source"),
            };
            w.push(Source::installed(g, site)?, "encounterEnd", handler);
        }
    } else if run.displaced_boosts.is_empty() {
        return finish(g);
    }

    // The host may still have an encounter boost after the target ice
    // leaves play. Previous run-long boosts never cause another match.
    let run = g.run.as_ref().unwrap();
    let boosts = run
        .encounter
        .as_ref()
        .map_or(&run.displaced_boosts, |e| &e.boosts);
    for (slot, p) in g.rig.active(g.serial) {
        if triggers(p.id).on_encounter_end == Some(Dragon)
            && let Some(host) = g.rig.nested.parent(slot)
            && boosts.get(host).is_some_and(|n| *n != 0)
        {
            w.push(Source::rig(g, slot)?, "encounterEnd", retain);
        }
    }
    if w.is_empty() { finish(g) } else { w.start(g) }
}

fn retain(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if let Some(host) = a.rig.and_then(|i| g.rig.nested.parent(i)) {
        let run = g.run.as_mut().unwrap();
        let boosts = run
            .encounter
            .as_mut()
            .map_or(&mut run.displaced_boosts, |e| &mut e.boosts);
        if let Some(n) = boosts.get_mut(host) {
            run.retained_boost += std::mem::take(n);
        }
    }
    windows::resume(g)
}

// Both ice match themselves unconditionally. The printed effects check
// the rez turn or virus counter threshold only when the Corp resolves.
fn cloud(g: &mut Game, _: Action) -> Result<(), &'static str> {
    if g.servers
        .get(current(g).site)
        .unwrap()
        .extra
        .cloud_eater_rez
        == Some(g.serial)
    {
        return printed::cloud_eater(g);
    }
    windows::resume(g)
}

fn seeker(g: &mut Game, _: Action) -> Result<(), &'static str> {
    if g.servers
        .get(current(g).site)
        .unwrap()
        .extra
        .virus
        .unwrap_or(0)
        < 3
    {
        return windows::resume(g);
    }
    // Derezzing is the last instruction after the nested purge and HQ trash.
    crate::rig::hosts::purge_then(g, |g| {
        let e = current(g);
        let (site, instance) = (e.site, e.instance);
        if let Some(ice) = g.servers.get_mut(site).filter(|p| p.instance == instance) {
            ice.derez();
            ice.seen = true;
            return crate::rig::hosts::after_derez(g, site, windows::resume);
        }
        windows::resume(g)
    })
}

//! Every pass (including unrezzed, replacement and bypassed ice) shares
//! one event. Forced encounters return to that event without a new pass.
use super::*;
use crate::reactions::{self as windows, PassIce, Source, Window, triggers};

pub(crate) fn begin(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let mut w = Window::new("passIce", Phase::IceRez, movement);
    let p = g.servers.get(site).ok_or("Missing passed ice")?;
    // Into the Depths counts occurrences. Bravado counts distinct copies,
    // including an ice that was derezzed during the paid window.
    let run = g.run.as_mut().ok_or("Missing run on pass")?;
    run.passed_ice += 1;
    if g.resolving.and_then(|id| triggers(id).on_run_end) == Some(windows::RunEnd::Bravado)
        && !run.bravado.contains(&p.instance)
    {
        run.bravado.push(p.instance);
    }
    let e = g
        .run
        .as_ref()
        .and_then(|r| r.encounter.as_ref())
        .filter(|e| e.instance == p.instance);
    let outer = e.is_some_and(|e| e.fully_broken)
        && g.servers
            .iter()
            .any(|s| s.id == site.0 && s.ice.len() == site.2 + 1)
        && g.rig.outer_broken.replace(g.serial) != Some(g.serial);
    // The referee visits unhosted Runner cards before cards on ice,
    // regardless of installation order. No target is checked at match time.
    if outer {
        for (i, q) in g.rig.active(g.serial) {
            if triggers(q.id).on_pass_ice == Some(PassIce::Sipa) {
                w.push(Source::rig(g, i)?, "passIce", crate::rig::outer_pass);
            }
        }
    }
    for (i, q) in g.rig.active(g.serial) {
        if q.host == Some(site) && triggers(q.id).on_pass_ice == Some(PassIce::Pichacao) {
            // The click prompt stays in IceRez. The frame owns its instance.
            w.push(Source::rig(g, i)?, "passIce", |_, _| Ok(()));
        }
    }
    // Hush and derez suppress ice text, but a rezzed bypass still counts
    // for Sisyphus even when Capybara derezzed the ice during that bypass.
    if p.rezzed
        && let Some(listener) = triggers(p.id).on_pass_ice
        && !crate::rig::hosts::attached(g, site, "hush")
        && (listener != PassIce::VirtualServiceAgent
            || e.is_some_and(|e| e.count > 0 && !e.first_by_decoder))
    {
        w.push(Source::installed(g, site)?, "passIce", ice);
    }
    if (p.rezzed || e.is_some_and(|e| e.bypassed))
        && ["code gate", "sentry"]
            .iter()
            .any(|kind| crate::rig::programs::installed_type(g, site, p, kind))
    {
        crate::servers::roots::agendas::match_pass(g, &mut w)?;
    }
    w.start(g)
}

fn movement(g: &mut Game) -> Result<(), &'static str> {
    g.phase = Phase::Movement;
    g.side = Side::Runner;
    if g.run.as_ref().is_some_and(|r| r.stop_requested) {
        return crate::run::finish_after_pass(g);
    }
    Ok(())
}

fn ice(g: &mut Game, a: Action) -> Result<(), &'static str> {
    use PassIce::*;
    let listener =
        a.id.and_then(|id| triggers(id).on_pass_ice)
            .ok_or("Missing pass ability")?;
    match listener {
        Congratulations => g.credits[0] += 1,
        Vertigo => {
            if g.clicks[1] == 0 {
                g.run.as_mut().unwrap().access_lock = true;
            }
        }
        Phoneutria if g.deal.runner.hand.len() < 4 => {}
        Phoneutria | VirtualServiceAgent => {
            g.phase = Phase::Movement;
            if crate::identity::take_tag(g)? {
                current_mut(g).pending = Pending::PassTag;
                return Ok(());
            }
        }
        TatuBola => {
            if g.deal
                .corp
                .hand
                .iter()
                .any(|&id| card(id).kind == Kind::Ice)
            {
                return ask(g, Pending::Printed(printed::Prompt::Swap));
            }
        }
        Pichacao | Sipa | Sisyphus => return Err("Expected passed ice source"),
    }
    windows::resume(g)
}

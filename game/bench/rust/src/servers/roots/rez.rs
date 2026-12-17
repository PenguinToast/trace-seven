//! Match each occurrence in instruction order, then in board order.
//! The shared window handles ownership, revalidation and nested prompts.
use super::*;
use crate::game::TriggerSubject;
use crate::reactions::{Source, Window};

fn charge(g: &mut Game, a: Action) -> Result<(), &'static str> {
    crate::approach::harmonic::charge(g, a.site.ok_or("Missing Echo")?)
}

fn ability(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let source = a.site.ok_or("Missing rez source")?;
    let initiation = source.1 && g.phase == Phase::Initiation;
    let message = source.1 && g.phase == Phase::Agenda;
    resolve_rez(g, source)?;
    if message
        && !(g.phase == Phase::IceRez
            && g.servers.rez_resume == Some(Phase::Agenda)
            && g.servers.rez_offer == Some(source))
        && (g.phase != Phase::Agenda || g.servers.rez_offer.is_some())
    {
        return Err("Unsupported interactive agenda rez while ordering");
    }
    if initiation
        && !crate::approach::lab_interrupted(g)
        && (g.phase != Phase::Initiation || g.servers.rez_offer.is_some())
    {
        return Err("Unsupported nested Laboratory rez interrupt");
    }
    Ok(())
}

fn listener(
    w: &mut Window,
    g: &Game,
    site: Site,
    target: Option<Site>,
    harmonic: bool,
) -> Result<(), &'static str> {
    let echo = harmonic && g.servers.get(site).is_some_and(|p| card(p.id).id == "echo");
    w.push_for(
        Source::installed(g, site)?,
        "rez",
        target.map(TriggerSubject::Server),
        if echo { charge } else { ability },
    );
    Ok(())
}

fn listeners(g: &Game, ice: bool, include_echo: bool) -> Vec<Site> {
    let mut sites: Vec<_> = sources(g)
        .filter_map(|(site, p)| {
            (card(p.id).id == "working_prototype"
                || (ice && card(p.id).id == "cybersand_harvester"))
                .then_some(site)
        })
        .collect();
    // An inert Echo still participates in a manual order, even on roots.
    if include_echo {
        sites.extend(echo_listeners(g));
        if sites.len() > 1 {
            sites.sort_by_key(|site| {
                (
                    g.servers.iter().position(|s| s.id == site.0),
                    !site.1,
                    site.2,
                )
            });
        }
    }
    sites
}

pub(crate) fn mixed_echo(
    g: &mut Game,
    printed: Option<Site>,
    harmonic: bool,
) -> Result<(), &'static str> {
    matched_rez(g, printed, true, Some(harmonic), AfterRez::Priority)
}

pub(super) fn queue_ice(g: &mut Game, printed: Option<Site>) -> Result<(), &'static str> {
    // Pure ice orders reach here only after any separate Echo order.
    matched_rez(g, printed, true, None, AfterRez::Priority)
}

pub(super) fn root(
    g: &mut Game,
    printed: Option<Site>,
    after: AfterRez,
) -> Result<(), &'static str> {
    matched_rez(g, printed, false, Some(false), after)
}

fn matched_rez(
    g: &mut Game,
    printed: Option<Site>,
    ice: bool,
    echo: Option<bool>,
    after: AfterRez,
) -> Result<(), &'static str> {
    let mut window = after.window(g);
    for site in printed.into_iter().chain(listeners(g, ice, echo.is_some())) {
        listener(&mut window, g, site, None, echo == Some(true))?;
    }
    window.start(g)
}

/// The window owns its caller's continuation even when zero listeners
/// match. A nested agenda must finish exactly once, after the last effect.
#[derive(Clone, Copy)]
pub(crate) enum AfterRez {
    Priority,
    Agenda,
    Install,
}

impl AfterRez {
    fn window(self, g: &Game) -> Window {
        Window::interrupt(
            g,
            "rez",
            Phase::RootChoice,
            match self {
                Self::Priority => finish,
                Self::Agenda | Self::Install => crate::corp::finish_agenda,
            },
        )
    }
}

pub(super) fn replaces(g: &Game, site: Site, id: CardId) -> bool {
    card(id).unique
        && g.servers.iter().any(|s| {
            s.ice
                .iter()
                .enumerate()
                .any(|(i, p)| (s.id, true, i) != site && p.rezzed && p.id == id)
        })
}

// Legacy singleton handlers own their own continuation. Leave these
// consumers in control until their prompts become ordinary listeners.
pub(crate) fn single(g: &mut Game, site: Site, after: AfterRez) -> Result<bool, &'static str> {
    let id = g.servers.get(site).ok_or("Missing rezzed ice")?.id;
    if replaces(g, site, id)
        || (!matches!(after, AfterRez::Install)
            && crate::identity::text(g, Side::Runner) == crate::rig::offers::BARRY)
        || crate::rig::hosts::attached(g, site, "saci")
        || g.run.as_ref().is_some_and(|r| {
            r.encounter.is_some()
                || active(g, Some(r.server), "brasilia_government_grid")
                || crate::identity::text(g, Side::Corp)
                    == "thunderbolt_armaments_peace_through_power"
        })
        || matches!(after, AfterRez::Agenda)
            && !active(g, None, "working_prototype")
            && !active(g, None, "cybersand_harvester")
    {
        return Ok(false);
    }
    ice(g, &[site], after)?;
    Ok(true)
}

pub(super) fn laboratory(g: &mut Game, targets: [Site; 2]) -> Result<(), &'static str> {
    ice(g, &targets, AfterRez::Priority)
}

// All targets have been published before matching any occurrences.
// Selection order, then intrinsic, then board order, including an Echo
// that was rezzed last. Repeated sources retain per-target labels.
fn ice(g: &mut Game, targets: &[Site], after: AfterRez) -> Result<(), &'static str> {
    let sites = listeners(g, true, true);
    g.rig.ice_rez = Some(g.serial);
    let mut window = after.window(g);
    for &target in targets {
        if matches!(after, AfterRez::Install)
            && crate::identity::text(g, Side::Runner) == crate::rig::offers::BARRY
        {
            window.push(
                Source::identity(g, Side::Runner),
                "rez",
                crate::rig::offers::barry_reaction,
            );
        }
        if crate::approach::brasilia::intrinsic(g, target) {
            listener(&mut window, g, target, None, false)?;
        } else {
            crate::approach::on_rez(g, target)?;
        }
        let harmonic = card(g.servers.get(target).unwrap().id)
            .subtypes
            .iter()
            .any(|t| t == "harmonic");
        for &source in &sites {
            listener(&mut window, g, source, Some(target), harmonic)?;
        }
    }
    window.start(g)
}

fn finish(g: &mut Game) -> Result<(), &'static str> {
    if !crate::reactions::resolving(g, "rez")
        && let Some(offer) = g.identity.ob_rez
        && offer.held.is_some_and(|id| card(id).kind != Kind::Ice)
    {
        g.identity.ob_rez = None;
        return crate::identity::ob::resume(g, offer);
    }
    Ok(())
}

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
    resolve_rez(g, source)?;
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
    matched_rez(g, printed, true, Some(harmonic))
}

pub(super) fn queue_rez(
    g: &mut Game,
    printed: Option<Site>,
    root: bool,
) -> Result<(), &'static str> {
    // Pure ice orders reach here only after any separate Echo order.
    matched_rez(g, printed, !root, root.then_some(false))
}

fn matched_rez(
    g: &mut Game,
    printed: Option<Site>,
    ice: bool,
    echo: Option<bool>,
) -> Result<(), &'static str> {
    let mut window = Window::interrupt(g, "rez", Phase::RootChoice, finish);
    for site in printed.into_iter().chain(listeners(g, ice, echo.is_some())) {
        listener(&mut window, g, site, None, echo == Some(true))?;
    }
    window.start(g)
}

// Both selected ice are active before either event is collected. Match in
// selection order, then board order. Even an Echo rezzed second sees both.
pub(super) fn laboratory(g: &mut Game, targets: [Site; 2]) -> Result<(), &'static str> {
    let sites = listeners(g, true, true);
    let printed = targets.map(|site| crate::approach::brasilia::intrinsic(g, site));
    if !sites.is_empty() && printed.contains(&true) {
        return Err("Unsupported mixed printed Laboratory rez order");
    }
    g.rig.ice_rez = Some(g.serial);
    let mut window = Window::interrupt(g, "rez", Phase::RootChoice, finish);
    for (target, intrinsic) in targets.into_iter().zip(printed) {
        if intrinsic {
            listener(&mut window, g, target, None, false)?;
        } else {
            // Includes suppression checks and non-triggered rez costs.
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

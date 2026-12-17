//! Match the entire published group in occurrence order, then in board
//! order. Only the reaction stack may resume a suspended caller.
use super::*;
use crate::reactions::{self, Source, Window, triggers};

type Result<T = ()> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy)]
pub(crate) enum AfterRez {
    Priority,
    Effect(crate::effects::rez::Pending),
    Ob(crate::identity::ob::Offer),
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
                Self::Priority => |_| Ok(()),
                Self::Effect(effect) => return Window::effect_rez(g, effect),
                Self::Ob(offer) => return Window::ob_rez(g, offer),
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

fn ability(g: &mut Game, a: Action) -> Result {
    let site = a.site.ok_or("Missing rez source")?;
    resolve_rez(g, site)
}

fn charge(g: &mut Game, a: Action) -> Result {
    crate::approach::harmonic::charge(g, a.site.ok_or("Missing Echo")?)
}

fn grant(g: &mut Game, _: Action) -> Result {
    let Some(site) = reactions::target_site(g) else {
        return Ok(());
    };
    let instance = g.servers.get(site).unwrap().instance;
    crate::approach::grant(g, instance)
}

fn listeners(g: &Game, ice: bool) -> Vec<Site> {
    // Active Corp cards in referee order. A root observes rez of ice on
    // the attacked server or elsewhere, depending on its own condition.
    let mut sites = vec![];
    for s in g.servers.iter() {
        for (i, p) in s.ice.iter().enumerate() {
            let site = (s.id, true, i);
            if p.rezzed && triggers(p.id).on_rez && !crate::rig::hosts::suppressed(g, site) {
                sites.push(site);
            }
        }
        if crate::rig::fire::blank(g, s.id) {
            continue;
        }
        for (i, p) in s.root.iter().enumerate() {
            if !p.rezzed || !triggers(p.id).on_rez {
                continue;
            }
            let eligible = match card(p.id).id.as_str() {
                "working_prototype" => true,
                "cybersand_harvester" => ice,
                "brasilia_government_grid" => {
                    ice && p.extra.brasilia != Some(g.serial)
                        && g.run
                            .as_ref()
                            .is_some_and(|r| !r.ended && !r.standalone && r.server == s.id)
                }
                _ => false,
            };
            if eligible {
                sites.push((s.id, false, i));
            }
        }
    }
    sites
}

pub(super) fn root(g: &mut Game, printed: Option<Site>, after: AfterRez) -> Result {
    let mut w = after.window(g);
    // An inert Echo participates in manual ordering even on a root rez.
    for site in printed.into_iter().chain(listeners(g, false)) {
        w.push(Source::installed(g, site)?, "rez", ability);
    }
    w.start(g)
}

pub(crate) fn single(g: &mut Game, site: Site, after: AfterRez) -> Result {
    let site = crate::servers::retire_ice(g, site)?;
    ice(g, &[site], after)
}

pub(super) fn laboratory(g: &mut Game, targets: [Site; 2]) -> Result {
    ice(g, &targets, AfterRez::Priority)
}

fn ice(g: &mut Game, targets: &[Site], after: AfterRez) -> Result {
    let sites = listeners(g, true);
    let mut w = after.window(g);
    g.rig.ice_rez = Some(g.serial);
    for &target in targets {
        let id = g
            .servers
            .get(target)
            .ok_or("Missing ice at publication")?
            .id;
        let suppressed = crate::rig::hosts::suppressed(g, target);
        // A priority payment outside approach can still owe liability.
        // Ob explicitly paid it before publication. Grouped free rezzes
        // and install-and-rez agendas waive these additional costs.
        if !suppressed
            && matches!(after, AfterRez::Priority | AfterRez::Effect(_))
            && !matches!(
                g.phase,
                Phase::ApproachIce | Phase::Agenda | Phase::Initiation
            )
            && !crate::servers::trust_rez(g)
            && matches!(card(id).id.as_str(), "piranhas" | "valentao")
            && crate::identity::editorial::bad_pub(g)
        {
            return Err("Unsupported nested rez publicity prevention");
        }
        if triggers(id).rez && !suppressed {
            w.push(Source::installed(g, target)?, "rez", ability);
        } else {
            crate::approach::on_rez(g, target)?;
        }
        if crate::identity::text(g, Side::Runner) == crate::rig::offers::BARRY {
            w.push_installed(
                g,
                Source::identity(g, Side::Runner),
                "rez",
                target,
                crate::rig::offers::barry_reaction,
            )?;
        }
        if crate::identity::corp(g) == "thunderbolt_armaments_peace_through_power"
            && g.run.as_ref().is_some_and(|r| !r.ended && !r.standalone)
            && card(id)
                .subtypes
                .iter()
                .any(|s| matches!(s.as_str(), "ap" | "destroyer"))
        {
            w.push_installed(g, Source::identity(g, Side::Corp), "rez", target, grant)?;
        }
        for (i, p) in g.rig.active(g.serial) {
            if p.host == Some(target) && triggers(p.id).on_rez && card(p.id).id == "saci" {
                w.push_installed(g, Source::rig(g, i)?, "rez", target, |g, _| {
                    g.credits[1] += 3;
                    Ok(())
                })?;
            }
        }
        let harmonic = card(id).subtypes.iter().any(|s| s == "harmonic");
        for &source in &sites {
            let name = &card(g.servers.get(source).unwrap().id).id;
            let handler = match name.as_str() {
                "echo" if harmonic => charge,
                "brasilia_government_grid" => crate::approach::brasilia::boost,
                _ => ability,
            };
            w.push_installed(g, Source::installed(g, source)?, "rez", target, handler)?;
        }
    }
    w.start(g)
}

#[cfg(test)]
pub(crate) fn assert_message_prompt(g: &Game) {
    assert!(reactions::current(g, "rez"));
    assert_eq!(g.side, Side::Corp);
    assert_eq!(
        g.servers.agenda_id(),
        crate::catalog::id("send_a_message").ok()
    );
    if reactions::ordering(g) {
        assert_eq!(g.phase, Phase::RootChoice);
    } else {
        assert_eq!(g.phase, Phase::IceRez);
        assert!(
            g.servers.rez_offer.is_some() || g.run.as_ref().is_some_and(|r| r.brasilia.is_some())
        );
    }
    if let Some(run) = &g.run {
        assert_eq!(crate::tensor::run_phase(g, run), "breach");
    }
}

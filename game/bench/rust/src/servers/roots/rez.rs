//! Match the entire published group in occurrence order, then in board
//! order. Only the reaction stack may resume a suspended caller.
use super::*;
use crate::reactions::{self, Handler, Rez, RezSource, Source, Window, on_rez, triggers};
use std::num::NonZeroU32;

type Result<T = ()> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy)]
pub(crate) enum AfterRez {
    Priority,
    Subroutine,
    Effect(crate::effects::rez::Pending),
    Ob(crate::identity::ob::Offer),
    Agenda,
    Install,
    RunEnd,
}

impl AfterRez {
    fn window(self, g: &Game) -> Window {
        Window::interrupt(
            g,
            "rez",
            Phase::RootChoice,
            match self {
                Self::Priority => |_| Ok(()),
                Self::Subroutine => crate::encounter::resume_after_ice_change,
                Self::Effect(effect) => return Window::effect_rez(g, effect),
                Self::Ob(offer) => return Window::ob_rez(g, offer),
                Self::Agenda | Self::Install => crate::corp::finish_agenda,
                Self::RunEnd => reactions::resume,
            },
        )
    }
}

fn intrinsic(g: &mut Game, a: Action) -> Result {
    let site = a.site.ok_or("Missing rez source")?;
    resolve_printed_rez(g, site)
}

fn listener(rule: Rez, harmonic: bool) -> Handler {
    match rule {
        Rez::Barry => crate::rig::offers::barry_reaction,
        Rez::Thunderbolt => grant,
        Rez::Saci => |g, _| {
            g.credits[1] += 3;
            Ok(())
        },
        Rez::Brasilia => crate::approach::brasilia::boost,
        Rez::Harvester => |g, a| {
            let p = a
                .site
                .and_then(|s| g.servers.get_mut(s))
                .ok_or("Missing Cybersand")?;
            p.credit = p
                .credit
                .checked_add(2)
                .ok_or("Too many Cybersand credits")?;
            Ok(())
        },
        Rez::Prototype => |g, a| {
            let p = a
                .site
                .and_then(|s| g.servers.get_mut(s))
                .ok_or("Missing Working Prototype")?;
            p.power = p.power.checked_add(1).ok_or("Too many power counters")?;
            Ok(())
        },
        Rez::Echo if harmonic => {
            |g, a| crate::approach::harmonic::charge(g, a.site.ok_or("Missing Echo")?)
        }
        Rez::Echo => |_, _| Ok(()),
    }
}

fn grant(g: &mut Game, _: Action) -> Result {
    let Some(site) = reactions::target_site(g) else {
        return Ok(());
    };
    let instance = g.servers.get(site).unwrap().instance;
    crate::approach::grant(g, instance)
}

fn listeners(g: &Game, ice: bool) -> Vec<(Site, Rez)> {
    // Active Corp cards in referee order. A root observes rez of ice on
    // the attacked server or elsewhere, depending on its own condition.
    let mut sites = vec![];
    for s in g.servers.iter() {
        for (i, p) in s.ice.iter().enumerate() {
            let site = (s.id, true, i);
            if p.rezzed
                && let Some(rule) = on_rez(p.id, RezSource::Ice, ice)
                && !crate::rig::hosts::suppressed(g, site)
            {
                sites.push((site, rule));
            }
        }
        if crate::rig::fire::blank(g, s.id) {
            continue;
        }
        for (i, p) in s.root.iter().enumerate() {
            if !p.rezzed {
                continue;
            }
            let Some(rule) = on_rez(p.id, RezSource::Root, ice) else {
                continue;
            };
            if rule == Rez::Brasilia
                && (p.extra.brasilia == Some(g.serial)
                    || !g
                        .run
                        .as_ref()
                        .is_some_and(|r| !r.ended && !r.standalone && r.server == s.id))
            {
                continue;
            }
            sites.push(((s.id, false, i), rule));
        }
    }
    sites
}

pub(super) fn root(g: &mut Game, printed: Option<Site>, after: AfterRez) -> Result {
    let mut w = after.window(g);
    if let Some(site) = printed {
        w.push(Source::installed(g, site)?, "rez", intrinsic);
    }
    // An inert Echo participates in manual ordering even on a root rez.
    for (site, rule) in listeners(g, false) {
        w.push(Source::installed(g, site)?, "rez", listener(rule, false));
    }
    w.start(g)
}

pub(crate) fn single(g: &mut Game, site: Site, after: AfterRez) -> Result {
    let site = crate::servers::retire_ice(g, site)?;
    ice(g, &[Target::Live(site)], after)
}

#[derive(Clone, Copy)]
enum Target {
    Live(Site),
    Retired {
        instance: NonZeroU32,
        archive: usize,
        intrinsic: bool,
    },
}

// rezFreeGroup reveals in pick order, including immediate uniqueness
// cleanup, but publishes both occurrences against the final active board.
pub(super) fn laboratory(g: &mut Game, sites: [Option<Site>; 2]) -> Result {
    let mut picks = sites.into_iter().flatten();
    let Some(first) = picks.next() else {
        return Ok(());
    };
    let selected = |site| {
        let p = g.servers.get(site).ok_or("Missing Laboratory ice")?;
        crate::servers::supported_ice(p.id)?;
        NonZeroU32::new(p.instance).ok_or("Missing Laboratory installation")
    };
    let one = selected(first)?;
    let two = picks.next().map(selected).transpose()?;
    g.servers.get_mut(first).unwrap().rezzed = true;
    let Some(two) = two else {
        return single(g, first, AfterRez::Priority);
    };
    let first = crate::servers::retire_ice(g, first)?;
    // rezFreeGroup records the first piece's printed ability at reveal,
    // before a second uniqueness check can remove it and its hosted cards.
    let first_id = g.servers.get(first).unwrap().id;
    let printed = triggers(first_id).rez && !crate::rig::hosts::suppressed(g, first);
    let second = reactions::installed_site(g, two).ok_or("Missing second Laboratory ice")?;
    // Only this second uniqueness check can retire the first installation.
    // Keep the actual Archives slot, including any earlier replacement.
    let archive = g.discard[0].len();
    g.servers.get_mut(second).unwrap().rezzed = true;
    let second = crate::servers::retire_ice(g, second)?;
    let target = match reactions::installed_site(g, one) {
        Some(site) => Target::Live(site),
        None if g.archives_public.get(archive) == Some(&true)
            && g.discard[0].get(archive) == Some(&first_id) =>
        {
            Target::Retired {
                instance: one,
                archive,
                intrinsic: printed,
            }
        }
        None => return Err("Missing first Laboratory ice"),
    };
    ice(g, &[target, Target::Live(second)], AfterRez::Priority)
}

fn ice(g: &mut Game, targets: &[Target], after: AfterRez) -> Result {
    let sites = listeners(g, true);
    let mut w = after.window(g);
    g.rig.ice_rez = Some(g.serial);
    for &target in targets {
        let (id, site) = match target {
            Target::Live(site) => (
                g.servers.get(site).ok_or("Missing ice at publication")?.id,
                Some(site),
            ),
            Target::Retired { archive, .. } => (g.discard[0][archive], None),
        };
        let suppressed = site.is_some_and(|s| crate::rig::hosts::suppressed(g, s));
        // A priority payment outside approach can still owe liability.
        // Ob and split installs pay before publication. Grouped free
        // rezzes and free agenda installs waive these additional costs.
        if !suppressed
            && matches!(
                after,
                AfterRez::Priority | AfterRez::Subroutine | AfterRez::Effect(_)
            )
            && !matches!(after, AfterRez::Effect(effect) if effect.paid_additional())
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
        if let Some(site) = site {
            if triggers(id).rez && !suppressed {
                w.push(Source::installed(g, site)?, "rez", intrinsic);
            } else {
                crate::approach::on_rez(g, site)?;
            }
        } else if let Target::Retired {
            archive,
            intrinsic: true,
            ..
        } = target
        {
            let printed: Handler = match card(id).id.as_str() {
                "lycian_multi_munition" => crate::approach::retired_rez,
                // Cloud Eater still orders and fires. Its turn mark belongs
                // to this archived copy, which cannot encounter and loses
                // the mark on its next move. Never mark the surviving ice.
                "cloud_eater" => |_, _| Ok(()),
                _ => return Err("Unsupported printed rez instruction in Archives"),
            };
            w.push(Source::archive(g, archive)?, "rez", printed);
        }
        let harmonic = card(id).subtypes.iter().any(|s| s == "harmonic");
        let mut observe = |source, rule| match target {
            Target::Live(site) => {
                w.push_installed(g, source, "rez", site, listener(rule, harmonic))
            }
            Target::Retired {
                instance, archive, ..
            } => {
                w.push_installation(
                    source,
                    "rez",
                    instance,
                    Some(archive),
                    listener(rule, harmonic),
                );
                Ok(())
            }
        };
        for side in [Side::Runner, Side::Corp] {
            let Some(rule) = on_rez(g.identities[side as usize], RezSource::Identity(side), true)
            else {
                continue;
            };
            if crate::identity::text(g, side).is_empty() {
                continue;
            }
            if rule == Rez::Thunderbolt
                && !(g.run.as_ref().is_some_and(|r| !r.ended && !r.standalone)
                    && card(id)
                        .subtypes
                        .iter()
                        .any(|s| matches!(s.as_str(), "ap" | "destroyer")))
            {
                continue;
            }
            observe(Source::identity(g, side), rule)?;
        }
        for (i, p) in g.rig.active(g.serial) {
            if site.is_some()
                && p.host == site
                && let Some(rule) = on_rez(p.id, RezSource::Hosted, true)
            {
                observe(Source::rig(g, i)?, rule)?;
            }
        }
        for &(source, rule) in &sites {
            observe(Source::installed(g, source)?, rule)?;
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

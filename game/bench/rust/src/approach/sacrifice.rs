//! ICE costs involving another installed card. The paid benefit waits for
//! the trash window, including an optional Ob search and installation.
use super::*;

#[derive(Debug, Clone, Copy)]
pub(crate) enum AfterTrash {
    Stavka(u32),
    Anvil(u32),
    Zato(crate::encounter::zato::Arrow),
    ZatoStickAndPoke,
    Detached(crate::deal::CardId, u8),
    Fired,
    Mic(Phase),
    Mitra,
    End,
}

impl AfterTrash {
    pub(crate) fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        let run = g.run.as_mut().ok_or("Missing run after ice trash")?;
        match self {
            Self::Mitra => return mitra::after_trash(g),
            Self::Stavka(instance) => {
                run.boosted_ice.extend([instance; 5]);
                // Mycoweb rezzed this copy while its second arrow was firing.
                // Ob may have paused that arrow across a search and install.
                if g.phase == Phase::EncounterIce {
                    if run.encounter.is_none() {
                        return Err("Unsupported removal of Mycoweb during Ob install");
                    }
                    g.side = Side::Runner;
                    return crate::encounter::prevented(g);
                }
                g.side = Side::Corp;
                g.phase = Phase::ApproachIce;
            }
            Self::Anvil(instance) => {
                let e = run
                    .encounter
                    .as_mut()
                    .ok_or("Unsupported replacement of Anvil")?;
                if g.servers.get(e.site).is_none_or(|p| p.instance != instance) {
                    return Err("Unsupported displacement of Anvil");
                }
                e.printed_limit = Some(0);
                return crate::encounter::priority(g);
            }
            Self::Detached(id, row) => {
                return crate::servers::roots::detached::start(g, id, row, Phase::EncounterIce);
            }
            Self::ZatoStickAndPoke => return crate::encounter::row::zato_stick_and_poke(g),
            Self::Zato(arrow) => {
                g.side = Side::Runner;
                if arrow.fire(g) {
                    return crate::rig::Stop::Window(Phase::Movement, Side::Runner).attempt(g);
                } else {
                    g.phase = Phase::Movement;
                }
            }
            Self::Fired => {
                // During Ob's replacement the encounter bonuses were still
                // visible. Movement begins once the fired effect has returned.
                run.displaced_boosts.clear();
                crate::encounter::complete_fire(g);
                // A fired subroutine resolves after both players passed.
                // Any Ob installation has also finished by this point.
                if crate::run::finish_if_vanished(g) {
                    return Ok(());
                }
                g.side = Side::Runner;
                // Envelopment was encountered during an access. Its own
                // trash ends that encounter without passing another ice.
                if g.run.as_mut().unwrap().ganked.take().is_some() {
                    g.phase = Phase::Access;
                    g.passed = false;
                    return crate::run::next(g);
                }
                g.phase = Phase::Movement;
            }
            Self::Mic(resume) if g.clicks[1] > 0 => {
                g.servers.mic = Some(resume);
                g.phase = Phase::IceRez;
                g.side = Side::Runner;
            }
            Self::Mic(resume) => {
                g.side = Side::Runner;
                return crate::rig::Stop::Window(resume, Side::Corp).attempt(g);
            }
            Self::End => {
                g.side = Side::Runner;
                return crate::rig::Stop::Nested.attempt(g);
            }
        }
        Ok(())
    }
}

fn candidates(g: &Game, source: Site) -> impl Iterator<Item = Action> + '_ {
    let derez = card(g.servers.get(source).unwrap().id).id == "hakarl_1_0";
    g.servers.iter().flat_map(move |s| {
        [(true, &s.ice), (false, &s.root)]
            .into_iter()
            .flat_map(move |(ice, row)| {
                row.iter().enumerate().filter_map(move |(k, p)| {
                    let site = (s.id, ice, k);
                    (site != source && (!derez || p.rezzed)).then_some(Action {
                        kind: "select",
                        id: Some(p.id),
                        site: Some(site),
                        purpose: (!derez).then_some("trash"),
                        ..Default::default()
                    })
                })
            })
    })
}

pub(crate) fn available(g: &Game, site: Site) -> bool {
    candidates(g, site).next().is_some()
}

pub(super) fn offer(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if available(g, site) {
        if card(g.servers.get(site).unwrap().id).id == "hakarl_1_0" && interrupt_lab(g, site) {
            return Ok(());
        }
        if g.phase == Phase::EncounterIce
            && g.identity.ob.is_none()
            && g.run.as_ref().is_some_and(|r| r.ob_rez.is_none())
            && card(g.servers.get(site).unwrap().id).id == "stavka"
        {
            return crate::encounter::offer_stavka(g, site);
        }
        let message = g.phase == Phase::Agenda
            && g.servers
                .agenda_id()
                .is_some_and(|id| card(id).id == "send_a_message")
            && card(g.servers.get(site).unwrap().id).id == "hakarl_1_0";
        if (!message
            && g.phase != Phase::ApproachIce
            && g.identity.ob_rez.is_none()
            && g.run.as_ref().is_none_or(|r| r.ob_rez.is_none()))
            || g.identity.ob.is_some()
        {
            return Err("Unsupported nested sacrifice on rez");
        }
        g.servers.rez_offer = Some(site);
        if !message {
            g.phase = Phase::IceRez;
        }
    }
    Ok(())
}

pub(crate) fn options(g: &Game, source: Site, out: &mut Vec<Action>) {
    out.extend(candidates(g, source));
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: (card(g.servers.get(source).unwrap().id).id != "hakarl_1_0").then_some("trash"),
        ..Default::default()
    });
}

pub(crate) fn choose(g: &mut Game, source: Site, a: Action) -> Result<(), &'static str> {
    let Some(site) = a.site else {
        return Ok(());
    };
    let p = g.servers.get(source).ok_or("Missing ice source")?;
    // Stavka still offers to trash outside a run. The resulting strength
    // bonus is run-scoped and Ob has already consumed its once-per-turn use.
    if g.run.is_none() && g.identity.ob_rez.is_some() && card(p.id).id == "stavka" {
        if g.identity.corp_used != Some(g.serial) {
            return Err("Unsupported unspent Ob during Stavka rez");
        }
        crate::servers::roots::trash_installed(g, site);
        return Ok(());
    }
    let after = match card(p.id).id.as_str() {
        "stavka" => AfterTrash::Stavka(p.instance),
        "anvil" => AfterTrash::Anvil(p.instance),
        "hakarl_1_0" => {
            let target = g.servers.get_mut(site).ok_or("Missing derez target")?;
            target.derez();
            target.seen = true;
            g.servers.bioroid_lock = Some(g.serial);
            crate::rig::hosts::saci(g, site);
            return Ok(());
        }
        _ => return Err("Invalid ice cost source"),
    };
    trash(g, site, after)
}

pub(crate) fn trash(g: &mut Game, site: Site, after: AfterTrash) -> Result<(), &'static str> {
    if g.identity.ob.is_some() {
        return Err("Unsupported nested Ob sacrifice");
    }
    let r = g.run.as_ref().ok_or("Missing run for sacrifice")?;
    if site.1 {
        if r.encounter.is_none() && r.server == site.0 && site.2 + 1 < r.position {
            g.run.as_mut().unwrap().position -= 1;
        }
        let rime = g
            .servers
            .get(site)
            .is_some_and(|p| p.rezzed && card(p.id).id == "rime");
        crate::encounter::outer_install(g, site.0, &[site.2]);
        if rime
            && let Some(e) = &mut g.run.as_mut().unwrap().encounter
            && e.site.0 == site.0
        {
            e.bonus -= 1;
        }
    }
    let (old, yakov) = crate::servers::roots::trash_for_ob(g, site);
    if old.rezzed && crate::identity::ob::pause_ice(g, old.id, after, yakov) {
        if g.run.as_ref().is_some_and(|r| r.ganked.is_some()) {
            return Err("Unsupported Ob installation during Ganked ice trash");
        }
        return Ok(());
    }
    if yakov.is_some() {
        g.credits[0] += 2;
    }
    after.resume(g)
}

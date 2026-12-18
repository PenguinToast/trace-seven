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
    Mic,
    Mitra,
    End,
}

impl AfterTrash {
    pub(crate) fn resume(
        self,
        g: &mut Game,
        timing: crate::game::WindowTiming,
    ) -> Result<(), &'static str> {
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
                let Some(e) = run.encounter.as_mut() else {
                    // An intervening Ob install can remove the very ice
                    // paying this cost. Close the displaced encounter once.
                    return crate::encounter::after_removal(g);
                };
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
                    return crate::rig::Stop::Displaced.attempt(g);
                }
                return crate::encounter::after_removal(g);
            }
            Self::Fired => {
                // Any Ob installation has returned and priority has already
                // closed. Retire boosts before restoring the parent window.
                run.fired_subroutine = true;
                return crate::encounter::after_removal(g);
            }
            Self::Mic if g.clicks[1] > 0 => {
                g.servers.mic = Some(timing);
                g.phase = Phase::IceRez;
                g.side = Side::Runner;
            }
            Self::Mic => {
                g.side = Side::Runner;
                return crate::rig::Stop::Window(timing, Side::Corp).attempt(g);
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
        if ((card(g.servers.get(site).unwrap().id).id == "hakarl_1_0"
            && crate::reactions::ob_rez(g).is_none())
            // A search can install and rez ice in an agenda window.
            // The rez frame owns the return, also when the offer is declined.
            || (g.run.is_none() && matches!(g.phase, Phase::Effect | Phase::Agenda)))
            && interrupt_instruction(g, site)?
        {
            return Ok(());
        }
        if g.phase == Phase::EncounterIce
            && g.identity.ob.is_none()
            && crate::reactions::ob_rez(g).is_none()
            && card(g.servers.get(site).unwrap().id).id == "stavka"
        {
            return crate::encounter::offer_stavka(g, site);
        }
        let message = g.phase == Phase::Agenda
            && g.servers
                .agenda_id()
                .is_some_and(|id| card(id).id == "send_a_message")
            && card(g.servers.get(site).unwrap().id).id == "hakarl_1_0";
        if (!message && g.phase != Phase::ApproachIce && crate::reactions::ob_rez(g).is_none())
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

pub(super) fn answer_rez(g: &mut Game, site: Site, a: Action) -> Result<(), &'static str> {
    if card(g.servers.get(site).unwrap().id).id == "hakarl_1_0"
        && let Some(target) = a.site
    {
        if crate::reactions::ob_rez(g).is_some() {
            g.servers.rez_offer = None;
            crate::reactions::restore_interrupt(g, "rez")?;
        } else {
            restore_ice_prompt(g)?;
        }
        let p = g.servers.get_mut(target).ok_or("Missing derez target")?;
        p.derez();
        p.seen = true;
        g.servers.bioroid_lock = Some(g.serial);
        return crate::rig::hosts::after_derez(g, target, crate::reactions::returned);
    }
    if g.run.is_none()
        && card(g.servers.get(site).unwrap().id).id == "stavka"
        && let Some(target) = a.site
    {
        // No run-scoped strength bonus. Give the receipt ownership of
        // this rez frame and release the prompt slots before a nested
        // installation can create another rez choice.
        use crate::identity::ob;
        let parent = crate::reactions::interrupt_parent(g, "rez")
            .ok_or("Missing interrupted sacrifice parent")?;
        if g.servers
            .rez_resume
            .take()
            .is_some_and(|phase| phase != parent)
        {
            return Err("Changed interrupted sacrifice parent");
        }
        g.servers.rez_offer = None;
        g.phase = parent;
        if ob::trash(g, target, ob::After::InterruptedRez)?.is_some() {
            crate::reactions::restore_interrupt(g, "rez")?;
        }
        return Ok(());
    }
    if g.servers.rez_resume.is_some() {
        choose(g, site, a)?;
        return finish_ice_prompt(g);
    }
    g.servers.rez_offer = None;
    g.phase = Phase::ApproachIce;
    choose(g, site, a)?;
    if crate::reactions::ob_rez(g).is_some() {
        return crate::reactions::restore_interrupt(g, "rez");
    }
    Ok(())
}

pub(crate) fn choose(g: &mut Game, source: Site, a: Action) -> Result<(), &'static str> {
    let Some(site) = a.site else {
        return Ok(());
    };
    let p = g.servers.get(source).ok_or("Missing ice source")?;
    let after = match card(p.id).id.as_str() {
        "stavka" => AfterTrash::Stavka(p.instance),
        "anvil" => AfterTrash::Anvil(p.instance),
        _ => return Err("Invalid ice cost source"),
    };
    trash(g, site, after)
}

pub(crate) fn trash(g: &mut Game, site: Site, after: AfterTrash) -> Result<(), &'static str> {
    use crate::identity::ob;
    if g.identity.ob.is_some() {
        return Err("Unsupported nested Ob sacrifice");
    }
    // The trash itself can displace the approached or encountered ice.
    // Freeze the timing before changing that position (Match.offerPriority).
    let receipt = ob::prepare_trash(g, site, ob::After::Ice(after))?;
    let r = g.run.as_ref().ok_or("Missing run for sacrifice")?;
    if site.1 {
        let vacate = matches!(after, AfterTrash::Mic)
            && receipt.timing.resume == Phase::ApproachIce
            && location(g) == Some(site);
        if r.encounter.is_none() && r.server == site.0 && site.2 + 1 < r.position {
            g.run.as_mut().unwrap().position -= 1;
        }
        if vacate {
            // An already passed replacement must not inherit this approach.
            g.run.as_mut().unwrap().vacated = true;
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
    if ob::trash_prepared(g, site, receipt)?.is_none() {
        if g.run.as_ref().is_some_and(|r| r.access_encounter.is_some()) {
            return Err("Unsupported Ob installation during Ganked ice trash");
        }
        return Ok(());
    }
    after.resume(g, receipt.timing)
}

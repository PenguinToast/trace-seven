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
    TrashSource(u32),
    Fired,
    Mitra,
    EndRun { offer_click: bool },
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
                // A standalone breach or run-end trigger can also rez ice,
                // but changeRunStrength only applies during an active run.
                if !run.ended && !run.standalone {
                    run.boosted_ice.extend([instance; 5]);
                }
                // Either the sacrifice itself or a subsequent Ob install
                // can remove the ice that fired the rez instruction.
                if g.phase == Phase::EncounterIce && crate::reactions::ob_rez(g).is_none() {
                    return crate::encounter::resume_after_ice_change(g);
                }
                // An install-and-rez or a free rez can happen mid-run without
                // approaching this ice. The rez frame still owns its caller,
                // including the original seat, after an Ob search or install.
                if crate::reactions::interrupt_parent(g, "rez").is_some() {
                    return crate::reactions::restore_interrupt(g, "rez");
                }
                if timing.resume != Phase::ApproachIce {
                    return Err("Missing interrupted sacrifice parent");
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
            Self::TrashSource(instance) => {
                // A nested install or rez can have added other cards to
                // Archives. Firing the row moves this copy to the end again.
                let ice = run
                    .archived_ice
                    .filter(|ice| ice.instance == instance)
                    .ok_or("Missing trashed subroutine source")?;
                let public =
                    g.reactions
                        .remove_archive(&mut g.archives_public, Some(run), ice.slot);
                let id = g.discard[0].remove(ice.slot);
                let slot = g.discard[0].len();
                g.archive_from_play(instance, id, public);
                g.run.as_mut().unwrap().add_archives(slot..slot + 1);
                return Self::Fired.resume(g, timing);
            }
            Self::Fired => {
                // Any Ob installation has returned and priority has already
                // closed. Retire boosts before restoring the parent window.
                run.fired_subroutine = true;
                return crate::encounter::after_removal(g);
            }
            Self::EndRun { offer_click: true } if g.clicks[1] > 0 => {
                g.servers.mic = Some(timing);
                g.phase = Phase::IceRez;
                g.side = Side::Runner;
            }
            Self::EndRun { .. } => {
                // Payment can interrupt priority for trash, install and rez.
                // Prevention resumes the offer captured before any of them.
                g.side = Side::Runner;
                return crate::rig::Stop::Window(timing, Side::Corp).attempt(g);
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
        if g.identity.ob.is_some() {
            return Err("Unsupported nested sacrifice on rez");
        }
        if g.phase == Phase::EncounterIce
            && crate::reactions::ob_rez(g).is_none()
            && card(g.servers.get(site).unwrap().id).id == "stavka"
        {
            return crate::encounter::offer_stavka(g, site);
        }
        // Ob has its own return path, including outside of a run. Otherwise
        // both optional costs use the same checked parent as other ice prompts.
        if crate::reactions::ob_rez(g).is_none() && interrupt_instruction(g, Some(site))? {
            return Ok(());
        }
        let message = g.phase == Phase::Agenda
            && g.servers
                .agenda_id()
                .is_some_and(|id| card(id).id == "send_a_message")
            && card(g.servers.get(site).unwrap().id).id == "hakarl_1_0";
        if !message && g.phase != Phase::ApproachIce && crate::reactions::ob_rez(g).is_none() {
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
    // Release the prompt slots before trash can open an Ob installation
    // with a rez of its own. Capture the cost under the restored timing.
    if crate::reactions::ob_rez(g).is_some() {
        g.servers.rez_offer = None;
        crate::reactions::restore_interrupt(g, "rez")?;
    } else {
        restore_ice_prompt(g)?;
    }
    let Some(target) = a.site else {
        return Ok(());
    };
    if card(g.servers.get(site).unwrap().id).id == "hakarl_1_0" {
        let p = g.servers.get_mut(target).ok_or("Missing derez target")?;
        p.derez();
        p.seen = true;
        g.servers.bioroid_lock = Some(g.serial);
        return crate::rig::hosts::after_derez(g, target, crate::reactions::returned);
    }
    if g.run.is_some() {
        return choose(g, site, a);
    }
    // The same trash window outside a run grants no strength.
    use crate::identity::ob;
    crate::reactions::interrupt_parent(g, "rez").ok_or("Missing interrupted sacrifice parent")?;
    ob::trash(g, target, ob::After::InterruptedRez)?;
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
    g.run.as_ref().ok_or("Missing run for sacrifice")?;
    if site.1 {
        let vacate = matches!(after, AfterTrash::EndRun { .. })
            && receipt.timing.resume == Phase::ApproachIce
            && location(g) == Some(site);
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

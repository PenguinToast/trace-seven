//! Ob searches the real stack of R&D cards only after a positive response.
//! The accepted card is held aside during the shuffle and never enters HQ.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::roots::turn::{self, AfterTrash};
use crate::servers::{self, Site};

const ID: &str = "ob_superheavy_logistics_extract_export_excel";

#[derive(Debug, Clone, Copy)]
pub(crate) struct Offer {
    pub(crate) resume: Phase,
    trigger: CardId,
    // An Excavator can trash any other card. Its benefit belongs to the
    // source of the trash, independently of the card Ob prices.
    turn: Option<AfterTrash>,
    ice: Option<crate::approach::AfterTrash>,
    letheia: Option<(Site, usize)>,
    hype: Option<u32>,
    azef: Option<u32>,
    kimberlite: bool,
    searching: bool,
    pub(crate) held: Option<CardId>,
}

pub(crate) fn pause(g: &mut Game, trigger: CardId) -> bool {
    if super::corp(g) != ID || g.identity.corp_used == Some(g.serial) {
        return false;
    }
    g.identity.ob = Some(Offer {
        resume: g.phase,
        trigger,
        turn: None,
        ice: None,
        letheia: None,
        hype: None,
        azef: None,
        kimberlite: false,
        searching: false,
        held: None,
    });
    g.side = Side::Corp;
    g.phase = Phase::Identity;
    true
}

pub(crate) fn pause_turn(g: &mut Game, trigger: CardId, after: AfterTrash) -> bool {
    if !pause(g, trigger) {
        return false;
    }
    g.identity.ob.as_mut().unwrap().turn = Some(after);
    true
}

pub(crate) fn pause_ice(g: &mut Game, trigger: CardId, after: crate::approach::AfterTrash) -> bool {
    if !pause(g, trigger) {
        return false;
    }
    g.identity.ob.as_mut().unwrap().ice = Some(after);
    true
}

pub(crate) fn pause_letheia(g: &mut Game, trigger: CardId, site: Site, position: usize) -> bool {
    if !pause(g, trigger) {
        return false;
    }
    g.identity.ob.as_mut().unwrap().letheia = Some((site, position));
    true
}

pub(crate) fn pause_azef(g: &mut Game, trigger: CardId, instance: u32) -> bool {
    if !pause(g, trigger) {
        return false;
    }
    g.identity.ob.as_mut().unwrap().azef = Some(instance);
    true
}

pub(crate) fn pause_kimberlite(g: &mut Game, trigger: CardId) -> bool {
    if !pause(g, trigger) {
        return false;
    }
    g.identity.ob.as_mut().unwrap().kimberlite = true;
    true
}

pub(crate) fn pause_hype(g: &mut Game, trigger: CardId, target: u32) -> bool {
    if !pause(g, trigger) {
        return false;
    }
    g.identity.ob.as_mut().unwrap().hype = Some(target);
    true
}

fn candidates(g: &Game, offer: Offer) -> impl Iterator<Item = (usize, CardId)> + '_ {
    let cost = card(offer.trigger).cost.unwrap_or(0) - 1;
    g.deal
        .corp
        .deck
        .iter()
        .copied()
        .enumerate()
        .filter(move |&(_, id)| {
            let c = card(id);
            c.kind != Kind::Agenda && c.cost == Some(cost) && servers::can_install(g, id)
        })
}

pub(super) fn menu(g: &Game, offer: Offer, out: &mut Vec<Action>) {
    let choice = Action {
        kind: "choice",
        ..Default::default()
    };
    if !offer.searching {
        out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            ..choice
        }));
        return;
    }
    let install = Action {
        purpose: Some("install"),
        ..choice
    };
    if let Some(id) = offer.held {
        servers::quotes(
            g,
            Action {
                id: Some(id),
                ..install
            },
            out,
        );
        for a in out {
            a.id = None;
            a.credit_cost = Some(0);
        }
        return;
    }
    for (slot, id) in candidates(g, offer) {
        out.push(Action {
            kind: "select",
            id: Some(id),
            credit_cost: Some(0),
            stack_slot: Some(slot),
            ..install
        });
    }
    out.sort_by_key(|a| a.id);
    out.push(Action {
        mode: Some("decline"),
        ..install
    });
}

pub(crate) fn resume(g: &mut Game, offer: Offer) -> Result<(), &'static str> {
    g.identity.ob = None;
    g.phase = offer.resume;
    if let Some(instance) = offer.azef {
        return crate::corp::agendas::after_azef(g, instance);
    }
    if offer.kimberlite {
        return crate::corp::agendas::after_kimberlite(g, offer.trigger);
    }
    if let Some(after) = offer.turn {
        return turn::after_ob(g, offer.trigger, after);
    }
    if let Some(after) = offer.ice {
        return after.resume(g);
    }
    if let Some((site, position)) = offer.letheia {
        return servers::roots::after_letheia(g, offer.trigger, site, position);
    }
    if let Some(target) = offer.hype {
        return servers::roots::hype_advance(g, target);
    }
    match card(offer.trigger).id.as_str() {
        "mavirus" => crate::rig::purge(g),
        "regolith_mining_license" => g.phase = Phase::Response,
        "humanoid_resources" => servers::roots::humanoid::after_trash(g, offer.trigger),
        "charlotte_cacador" => g.credits[0] += 3,
        "bass_ch1r180g4" => {
            g.clicks[0] += 2;
            g.phase = Phase::Response;
        }
        "event_horizon" => {
            g.side = Side::Runner;
            return crate::rig::Stop::Nested.attempt(g);
        }
        _ => return Err("Unsupported Ob continuation"),
    }
    Ok(())
}

fn shuffle(g: &mut Game, offer: Offer) -> Result<(), &'static str> {
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
    if offer.held.is_none() {
        return resume(g, offer);
    }
    g.identity.ob = Some(offer);
    Ok(())
}

pub(super) fn apply(g: &mut Game, mut offer: Offer, a: Action) -> Result<(), &'static str> {
    if !offer.searching {
        if !a.answer.ok_or("Missing Ob response")? {
            return resume(g, offer);
        }
        g.identity.corp_used = Some(g.serial);
        offer.searching = true;
        if candidates(g, offer).next().is_none() {
            return shuffle(g, offer);
        }
        g.identity.ob = Some(offer);
        return Ok(());
    }
    if let Some(id) = offer.held {
        servers::install(g, Action { id: Some(id), ..a })?;
        if g.phase != Phase::Replace {
            return after_install(g, offer);
        }
        return Ok(());
    }
    if let Some(i) = a.stack_slot {
        if !candidates(g, offer).any(|(slot, id)| slot == i && a.id == Some(id)) {
            return Err("Invalid Ob target");
        }
        offer.held = Some(g.deal.corp.deck.remove(i));
    } else if a.mode != Some("decline") {
        return Err("Missing Ob target");
    }
    shuffle(g, offer)
}

pub(crate) fn after_install(g: &mut Game, offer: Offer) -> Result<(), &'static str> {
    if g.servers.prompt.is_some() {
        return Err("Unsupported suspended Ob install effect");
    }
    if crate::rig::resources::during_ob(g, offer)? {
        return Ok(());
    }
    let id = offer.held.ok_or("Missing Ob card")?;
    let ice = card(id).kind == Kind::Ice;
    let site: Site = g
        .servers
        .iter()
        .find_map(|s| {
            let row = if ice { &s.ice } else { &s.root };
            row.last()
                .filter(|p| p.instance == g.servers.installed_count && p.id == id)
                .map(|_| (s.id, ice, row.len() - 1))
        })
        .ok_or("Missing Ob install")?;
    if ice
        && let Some(run) = &g.run
        && run.server == site.0
    {
        if matches!(
            offer.ice,
            Some(crate::approach::AfterTrash::Mic(Phase::ApproachIce))
        ) && run.position == site.2 + 1
        {
            return Err("Unsupported Ob replacement of the approached M.I.C.");
        }
        if run.encounter.is_some() && card(id).id == "rime" {
            return Err("Unsupported Ob Rime boost during an encounter");
        }
    }
    g.identity.ob = None;
    g.phase = offer.resume;
    if ice {
        servers::check_ice_rez(g, id)?;
        g.servers.get_mut(site).unwrap().rezzed = true;
        if card(id).id == "stavka" {
            if let Some(run) = g.run.as_mut() {
                if matches!(offer.ice, Some(crate::approach::AfterTrash::Fired)) {
                    run.ob_rez = Some(offer);
                }
            } else {
                g.identity.ob_rez = Some(offer);
            }
        }
        servers::after_ice_rez(g, site)?;
        let pending = match g.run.as_mut() {
            Some(run) => &mut run.ob_rez,
            None => &mut g.identity.ob_rez,
        };
        if pending.is_some() {
            if g.phase == Phase::IceRez && g.servers.rez_offer == Some(site) {
                return Ok(());
            }
            *pending = None;
        }
    } else {
        servers::roots::rez(g, site, 0)?;
    }
    if g.winner.is_some() {
        return Ok(());
    }
    if g.phase != offer.resume {
        return Err("Unsupported suspended Ob rez effect");
    }
    resume(g, offer)
}

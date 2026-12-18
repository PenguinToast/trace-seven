//! Harmonic ice count rezzed physical copies. Bloop pays before its
//! rez, whereas Wave's optional search starts after its own rez.
use super::*;
use crate::catalog::Kind;

fn active(g: &Game) -> impl Iterator<Item = (Site, &Installed)> + '_ {
    g.servers.iter().flat_map(|s| {
        s.ice.iter().enumerate().filter_map(move |(k, p)| {
            (p.rezzed && card(p.id).subtypes.iter().any(|t| t == "harmonic"))
                .then_some(((s.id, true, k), p))
        })
    })
}

pub(crate) fn count(g: &Game) -> i16 {
    active(g).count() as i16
}

pub(crate) fn charge(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let q = g.servers.get_mut(site).ok_or("Missing Echo")?;
    q.power = q.power.checked_add(1).ok_or("Too many Echo counters")?;
    Ok(())
}

pub(crate) fn options(g: &Game, name: &str, out: &mut Vec<Action>) -> bool {
    let pick = Action {
        kind: "select",
        ..Default::default()
    };
    match name {
        "bloop" => out.extend(active(g).map(|(site, p)| Action {
            site: Some(site),
            id: Some(p.id),
            ..pick
        })),
        "wave" if g.servers.wave_search => {
            let start = out.len();
            for (i, &id) in g.deal.corp.deck.iter().enumerate() {
                if card(id).kind == Kind::Ice {
                    out.push(Action {
                        id: Some(id),
                        stack_slot: Some(i),
                        ..pick
                    });
                }
            }
            out[start..].sort_by_key(|a| a.id);
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..Default::default()
            });
        }
        "wave" => out.extend([true, false].map(|yes| Action {
            kind: "choice",
            answer: Some(yes),
            ..Default::default()
        })),
        _ => return false,
    }
    true
}

pub(crate) fn pay_bloop(
    g: &mut Game,
    site: Site,
    target: Site,
    reveal: fn(&mut Game, Site) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let p = g
        .servers
        .get_mut(target)
        .ok_or("Missing harmonic payment")?;
    p.derez();
    p.seen = true;
    // The Corp already funded the rez. Only reveal Bloop once every
    // listener on the paid harmonic has finished, including manual order.
    crate::rig::hosts::after_derez_on(g, target, site, reveal)
}

pub(super) fn resolve(g: &mut Game, site: Site, a: Action) -> Result<(), &'static str> {
    if card(g.servers.get(site).unwrap().id).id == "bloop" {
        let target = a.site.ok_or("Missing harmonic derez target")?;
        g.phase = Phase::ApproachIce;
        g.servers.rez_offer = None;
        let fee = quote(g, site, g.servers.get(site).unwrap())
            .and_then(|a| a.credit_cost)
            .ok_or("Missing Bloop rez cost")?;
        return fund_rez(g, site, fee, RezCost::Derez(target));
    }
    if a.answer == Some(true) {
        g.servers.wave_search = true;
        // With no ice left, the optional pick has no decision. Searching
        // still shuffles R&D before the interrupted window can continue.
        if g.deal
            .corp
            .deck
            .iter()
            .any(|&id| card(id).kind == Kind::Ice)
        {
            return Ok(());
        }
    }
    if std::mem::take(&mut g.servers.wave_search) {
        let agenda = g.phase == Phase::Agenda || g.servers.rez_resume == Some(Phase::Agenda);
        if agenda
            && g.run
                .as_ref()
                .is_some_and(|r| r.access_server() == "rd" && r.central > 0 && r.index > 1)
        {
            return Err("Unsupported Wave shuffle after prior R&D accesses");
        }
        if let Some(index) = a.stack_slot {
            if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
                return Err("Unsupported Wave reveal reaction");
            }
            let hq = g.deal.corp.hand.len();
            g.deal.corp.hand.push(g.deal.corp.deck.remove(index));
            if agenda && let Some(r) = &mut g.run {
                r.add_hidden_hq(hq..hq + 1);
                if r.access_server() == "rd" {
                    let prior = r.central;
                    r.central_draw(0..0, g.deal.corp.deck.len());
                    r.total = r.total.saturating_sub(prior - r.central);
                }
            }
        }
        if let Some(samples) = &mut g.samples {
            samples.extend((2..=g.deal.corp.deck.len()).rev());
        }
        g.deal.shuffle(true);
    }
    // The old direct Send a Message choice is answered by the agenda.
    // Queued choices return to their frame after the entire search.
    if g.phase == Phase::Agenda {
        g.servers.rez_offer = None;
        return Ok(());
    }
    finish_ice_prompt(g)
}

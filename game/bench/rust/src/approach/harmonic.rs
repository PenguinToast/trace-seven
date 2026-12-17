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

pub(super) fn ordering(g: &Game) -> bool {
    !g.servers.echo_order.is_empty()
}

pub(super) fn order_options(g: &Game, out: &mut Vec<Action>) {
    out.extend(g.servers.echo_order.iter().map(|&site| Action {
        kind: "choice",
        site: Some(site),
        id: Some(g.servers.get(site).unwrap().id),
        purpose: Some("order"),
        trigger: Some("rez"),
        ..Default::default()
    }));
}

pub(crate) fn charge(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let q = g.servers.get_mut(site).ok_or("Missing Echo")?;
    q.power = q.power.checked_add(1).ok_or("Too many Echo counters")?;
    Ok(())
}

pub(super) fn order(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let source = g.servers.rez_offer.ok_or("Missing Echo trigger")?;
    let harmonic = card(g.servers.get(source).ok_or("Missing rezzed ice")?.id)
        .subtypes
        .iter()
        .any(|t| t == "harmonic");
    let queue = &mut g.servers.echo_order;
    let i = queue
        .iter()
        .position(|&s| Some(s) == a.site)
        .ok_or("Unknown Echo")?;
    let next = queue.remove(i);
    if harmonic {
        charge(g, next)?;
    }
    let queue = &mut g.servers.echo_order;
    if queue.len() == 1 {
        let last = queue.pop().unwrap();
        if harmonic {
            charge(g, last)?;
        }
        if g.phase == Phase::IceRez {
            g.phase = Phase::ApproachIce;
        }
        let origin = g
            .servers
            .rez_offer
            .take()
            .ok_or("Missing harmonic source")?;
        crate::servers::after_echo(g, origin)?;
    }
    Ok(())
}

pub(crate) fn on_rez(g: &mut Game, site: Site) -> Result<bool, &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let harmonic = card(id).subtypes.iter().any(|t| t == "harmonic");
    let echoes: Vec<_> = active(g)
        .filter_map(|(s, p)| {
            (card(p.id).id == "echo" && !crate::rig::hosts::attached(g, s, "hush")).then_some(s)
        })
        .collect();
    // Even inert Echo reactions appear in a manual order prompt. They
    // add power only for harmonic ice.
    if echoes.is_empty() {
        return Ok(false);
    }
    // A single inert listener can still require a choice when an ice
    // ability or another card also fires on this rez.
    let printed = super::brasilia::intrinsic(g, site);
    if printed
        || crate::servers::roots::active(g, None, "cybersand_harvester")
        || crate::servers::roots::active(g, None, "working_prototype")
    {
        if g.phase != Phase::ApproachIce
            || g.run.as_ref().is_none_or(|r| r.encounter.is_some())
            || crate::rig::hosts::attached(g, site, "saci")
        {
            return Err("Unsupported nested mixed Echo rez ordering");
        }
        if !printed {
            // Check suppressed text without adding an intrinsic reaction.
            super::on_rez(g, site)?;
        }
        crate::servers::roots::mixed_echo(g, printed.then_some(site), harmonic)?;
        return Ok(true);
    }
    if !harmonic && echoes.len() == 1 {
        return Ok(false);
    }
    if g.run.as_ref().and_then(|r| r.encounter.as_ref()).is_some() {
        return Err("Unsupported Echo changing rows during an encounter");
    }
    if echoes.len() == 1 {
        charge(g, echoes[0])?;
        return Ok(false);
    }
    // Send a Message owns the same rez prompt on score and steal. Only
    // the latter needs a run. Drain the order before resuming either one.
    let message = g.phase == Phase::Agenda
        && g.servers
            .agenda_id()
            .is_some_and(|id| card(id).id == "send_a_message");
    if (g.phase != Phase::ApproachIce && !message) || ordering(g) {
        return Err("Unsupported mixed Echo rez ordering");
    }
    g.servers.rez_offer = Some(site);
    g.servers.echo_order = echoes;
    if !message {
        g.phase = Phase::IceRez;
    }
    Ok(true)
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

pub(crate) fn pay_bloop(g: &mut Game, target: Site) {
    let p = g.servers.get_mut(target).unwrap();
    p.derez();
    p.seen = true;
    crate::rig::hosts::saci(g, target);
}

pub(super) fn resolve(g: &mut Game, site: Site, a: Action) -> Result<(), &'static str> {
    if card(g.servers.get(site).unwrap().id).id == "bloop" {
        let target = a.site.ok_or("Missing harmonic derez target")?;
        g.phase = Phase::ApproachIce;
        g.servers.rez_offer = None;
        let fee = quote(g, site, g.servers.get(site).unwrap())
            .and_then(|a| a.credit_cost)
            .ok_or("Missing Bloop rez cost")?;
        g.credits[0] -= fee;
        pay_bloop(g, target);
        return finish_rez(g, site, true);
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

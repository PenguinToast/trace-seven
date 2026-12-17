//! Click-free Corp installs. Retain the exact source through destination and
//! replacement choices. Only IP Enforcement moves the card before choosing.
use super::*;

pub(super) fn supported(name: &str) -> bool {
    matches!(
        name,
        "ip_enforcement"
            | "kakurenbo"
            | "trust_operation"
            | "retirement_plan"
            | "peer_review"
            | "mitosis"
    )
}

fn incoming(g: &Game) -> Option<CardId> {
    g.effect
        .recovered
        .or_else(|| g.effect.hand.map(|i| g.deal.corp.hand[i]))
        .or_else(|| g.effect.archive.map(|i| g.discard[0][i]))
}

pub(in crate::effects) fn install_focus(g: &Game) -> serde_json::Value {
    use serde_json::json;
    let Some(id) = incoming(g) else {
        return json!(null);
    };
    let mut face = json!({"id":card(id).id});
    if g.effect.archive.is_some_and(|i| !g.archives_public[i]) {
        face["facedown"] = json!(true);
    }
    if let Some(n) = servers::requirement(g, id) {
        face["advancement"] = json!(n);
    }
    face
}

fn maximum(g: &Game) -> i16 {
    g.credits[0].min(i16::from(g.tags))
}

pub(in crate::effects) fn begin_recovery(g: &mut Game) -> Result<(), &'static str> {
    if maximum(g) == 0 {
        pay(g, 0)?;
    }
    Ok(())
}

fn pay(g: &mut Game, x: i16) -> Result<(), &'static str> {
    if !(0..=maximum(g)).contains(&x) {
        return Err("Invalid IP Enforcement price");
    }
    let (slot, id) = g.effect.payment.take().ok_or("Missing IP Enforcement")?;
    if g.deal.corp.hand.get(slot) != Some(&id) {
        return Err("Missing operation in HQ");
    }
    g.credits[0] -= x;
    g.resolving = Some(g.deal.corp.hand.remove(slot));
    remove_tags(g, x as u8, TagEffect::Recover(x))
}

pub(super) fn play(g: &mut Game, name: &str) -> Result<(), &'static str> {
    match name {
        "kakurenbo" => {
            if g.deal.corp.hand.is_empty() {
                return archive(g);
            }
            g.effect.mode = Some("trash");
        }
        "trust_operation" if g.rig.has_kind(Kind::Resource) => g.effect.mode = Some("trash"),
        "peer_review" => {
            if g.deal.corp.hand.is_empty() {
                return review(g);
            }
            g.effect.mode = Some("reveal");
        }
        _ => return offer(g, name),
    }
    Ok(())
}

fn review(g: &mut Game) -> Result<(), &'static str> {
    if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
        return Err("Unsupported Peer Review reveal reaction");
    }
    crate::corp::income(g, 7);
    if g.phase == Phase::Agenda {
        return Ok(());
    }
    offer(g, "peer_review")
}

fn archive(g: &mut Game) -> Result<(), &'static str> {
    if !g.effect.selected.is_empty()
        && card(g.identities[0]).id == "au_co_the_gold_standard_in_clones"
    {
        return Err("Unsupported Au Co mass HQ trash");
    }
    // Simultaneous trash retains the selected order. Keep every original HQ
    // index visible until the Corp has made its entire selection.
    let selected = std::mem::take(&mut g.effect.selected);
    for &i in &selected {
        g.archive(g.deal.corp.hand[i], false);
    }
    let mut slots = selected;
    slots.sort_unstable();
    for i in slots.into_iter().rev() {
        g.deal.corp.hand.remove(i);
    }
    g.archives_public.fill(false);
    offer(g, "kakurenbo")
}

pub(super) fn offer(g: &mut Game, name: &str) -> Result<(), &'static str> {
    g.effect.mode = Some("install");
    let mut choices = Vec::new();
    options(g, name, &mut choices);
    if choices.is_empty() {
        finish(g);
    }
    Ok(())
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    let select = Action {
        kind: "select",
        ..Default::default()
    };
    let pick = Action {
        purpose: Some("install"),
        ..select
    };
    if g.effect.payment.is_some() {
        out.extend((0..=maximum(g)).map(|x| Action {
            kind: "choice",
            purpose: Some("recoverAgenda"),
            contribution: Some(x),
            ..Default::default()
        }));
        return;
    }
    if let Some(id) = incoming(g) {
        servers::quotes(
            g,
            Action {
                kind: "choice",
                id: Some(id),
                purpose: Some("install"),
                ..Default::default()
            },
            out,
        );
        if matches!(name, "peer_review" | "kakurenbo") {
            out.retain(|a| remote_site(a.server));
        }
        for a in out {
            a.id = None;
            if name == "trust_operation" {
                a.credit_cost = Some(0);
            }
        }
        return;
    }
    match (name, g.effect.mode) {
        ("ip_enforcement", _) => {
            for (i, &id) in g.scored[1].iter().enumerate() {
                if card(id).points.map(i16::from) == Some(g.effect.credits) {
                    out.push(Action {
                        runner_score: Some(i),
                        id: Some(id),
                        ..pick
                    });
                }
            }
        }
        ("trust_operation", Some("trash")) => {
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if card(p.id).kind == Kind::Resource {
                    out.push(Action {
                        rig: Some(i),
                        id: Some(p.id),
                        purpose: Some("trash"),
                        ..select
                    });
                }
            }
        }
        ("kakurenbo", Some("trash")) | ("peer_review", Some("reveal")) => {
            let trash = name == "kakurenbo";
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if !g.effect.selected.contains(&i) {
                    out.push(Action {
                        hand: Some(i),
                        id: Some(id),
                        purpose: trash.then_some("trash"),
                        ..select
                    });
                }
            }
            if trash {
                out.push(choice("decline", Some("trash")));
            }
        }
        ("mitosis", _) => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if servers::can_install_new(g, id) {
                    out.push(Action {
                        hand: Some(i),
                        id: Some(id),
                        fixed_server: Some("new"),
                        credit_cost: Some(0),
                        ..pick
                    });
                }
            }
        }
        ("peer_review", _) => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if remote(g, id) {
                    out.push(Action {
                        hand: Some(i),
                        id: Some(id),
                        credit_cost: Some(0),
                        ..pick
                    });
                }
            }
        }
        ("pivot", _) => {
            let mut playable = vec![];
            operation_options(g, &mut playable, true);
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if servers::can_install(g, id) || playable.iter().any(|a| a.hand == Some(i)) {
                    out.push(Action {
                        hand: Some(i),
                        id: Some(id),
                        ..pick
                    });
                }
            }
        }
        _ => {
            for (i, &id) in g.discard[0].iter().enumerate() {
                let eligible = match name {
                    "kakurenbo" => remote(g, id),
                    "retirement_plan" => {
                        card(id).kind != Kind::Upgrade && servers::can_install(g, id)
                    }
                    "trust_operation" => servers::can_install(g, id),
                    _ => false,
                };
                if eligible {
                    out.push(Action {
                        archives: Some(i),
                        id: Some(id),
                        credit_cost: (name == "trust_operation" || card(id).kind != Kind::Ice)
                            .then_some(0),
                        ..pick
                    });
                }
            }
        }
    }
    if g.effect.mode == Some("install")
        && !out.is_empty()
        && matches!(name, "pivot" | "peer_review" | "kakurenbo" | "mitosis")
    {
        out.push(choice("decline", Some("install")));
    }
}

pub(super) fn resolve(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    if g.effect.payment.is_some() {
        return pay(g, a.contribution.ok_or("Missing IP Enforcement price")?);
    }
    if let Some(id) = incoming(g) {
        if card(id).id == "stoke_the_embers" && g.effect.hand.is_none() {
            if matches!(
                card(g.identities[0]).id.as_str(),
                crate::identity::BANGUN | "a_teia_ip_recovery"
            ) || g.identity.top.is_some()
            {
                return Err("Unsupported simultaneous Stoke the Embers install triggers");
            }
            // The operation will resume only after any replacement, reveal
            // and advancement decisions have been made.
            g.effect.stoke = true;
        }
        servers::install(
            g,
            Action {
                id: Some(id),
                hand: g.effect.hand,
                archives: g.effect.archive,
                ..a
            },
        )?;
        return after_corp_install(g);
    }
    match (name, g.effect.mode) {
        ("mitosis", _) => {
            if a.mode == Some("decline") {
                return end_mitosis(g);
            }
            servers::install(
                g,
                Action {
                    server: Some("new"),
                    ..a
                },
            )?;
            return after_corp_install(g);
        }
        ("kakurenbo", Some("trash")) => {
            if let Some(i) = a.hand {
                g.effect.selected.push(i);
                if g.effect.selected.len() < g.deal.corp.hand.len() {
                    return Ok(());
                }
            }
            return archive(g);
        }
        ("trust_operation", Some("trash")) => {
            let i = a.rig.ok_or("Missing Trust Operation resource")?;
            crate::servers::roots::corp_trash(g, i)?;
            if g.rig.memory() > g.rig.max_memory() {
                return Err("Unsupported memory overflow after Trust Operation");
            }
            return offer(g, name);
        }
        ("peer_review", Some("reveal")) => return review(g),
        ("ip_enforcement", _) => {
            let slot = a.runner_score.ok_or("Missing stolen agenda")?;
            let id = g.scored[1][slot];
            if card(id).kind != Kind::Agenda || card(id).id == "project_vacheron" {
                return Err("Unsupported stolen card recovery");
            }
            g.effect.recovered = Some(g.scored[1].remove(slot));
            crate::corp::agendas::removed(g, Side::Runner, slot);
            g.points[1] -= g.effect.credits - i16::from(card(id).id == "let_them_dream");
        }
        ("pivot", _) if a.id.is_some_and(|id| card(id).kind == Kind::Operation) => {
            return contest::commandment(g, a);
        }
        _ if a.mode == Some("decline") => finish(g),
        _ if a.hand.is_some() || a.archives.is_some() => {
            g.effect.hand = a.hand;
            g.effect.archive = a.archives;
        }
        _ => return Err("Invalid operation install choice"),
    }
    Ok(())
}

// Both installs finish before any counters or score/rez restrictions apply.
fn end_mitosis(g: &mut Game) -> Result<(), &'static str> {
    for &site in &g.effect.sites {
        let p = g.servers.get_mut(site).ok_or("Missing Mitosis target")?;
        p.advancement += 2;
        p.extra.mitosis = true;
    }
    finish(g);
    Ok(())
}

pub(super) fn latest(g: &Game) -> Result<servers::Site, &'static str> {
    g.servers
        .iter()
        .find_map(|s| {
            for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                if row
                    .last()
                    .is_some_and(|p| p.instance == g.servers.installed_count)
                {
                    return Some((s.id, ice, row.len() - 1));
                }
            }
            None
        })
        .ok_or("Missing newly installed Corp card")
}

pub(super) fn installed(g: &mut Game, name: &str) -> Result<(), &'static str> {
    let site = match (name, g.effect.site.take()) {
        ("kakurenbo" | "mitosis", Some(original)) => original,
        _ => latest(g)?,
    };
    match name {
        "mitosis" => {
            // Only the operation's own installs count. A Teia may have
            // installed another card before this continuation resumed.
            g.effect.sites.push(site);
            if g.effect.sites.len() == 2 {
                return end_mitosis(g);
            }
            if g.deal
                .corp
                .hand
                .iter()
                .any(|&id| servers::can_install_new(g, id))
            {
                g.phase = Phase::Effect;
                return Ok(());
            }
            return end_mitosis(g);
        }
        "kakurenbo" => g.servers.get_mut(site).unwrap().advancement += 2,
        "ip_enforcement" if g.tags > 0 => g.servers.get_mut(site).unwrap().advancement += 1,
        "trust_operation" => free_rez(g, site)?,
        _ => {}
    }
    if g.winner.is_none() {
        finish(g);
    }
    Ok(())
}

fn free_rez(g: &mut Game, site: servers::Site) -> Result<(), &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let printed = card(id);
    if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
        return Err("Unsupported reveal reaction during Trust Operation");
    }
    g.servers.get_mut(site).unwrap().seen = true;
    g.phase = Phase::Effect;
    match printed.kind {
        // An installed agenda cannot be rezzed and is revealed instead.
        Kind::Agenda => {}
        Kind::Ice => {
            if matches!(printed.id.as_str(), "piranhas" | "biawak") {
                return Err("Unsupported additional Trust Operation rez cost");
            }
            servers::check_ice_rez(g, id)?;
            if servers::ice_rez_condition(g, id) {
                g.servers.get_mut(site).unwrap().rezzed = true;
                servers::after_ice_rez(g, site)?;
            }
        }
        _ => servers::roots::rez(g, site, 0)?,
    }
    if !matches!(g.phase, Phase::Effect | Phase::Finished) {
        return Err("Unsupported simultaneous Trust Operation rez ability");
    }
    Ok(())
}

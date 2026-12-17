//! Operation continuations share the normal install/replacement path.
//! A suspended install still owns its exact copy in HQ or Archives.
use super::*;
use crate::servers;

const INCOME: &str = "gain-4-credits-draw-2-return-1-to-r-d";
const DAMAGE: &str = "deal-net-damage-per-tag-up-to-3";
const DRAW: &str = "draw-and-shuffle";
const ICE: &str = "install-ice-for-free";
const ADVANCE: &str = "place-1-advancement-counter";
const GAIN: &str = "gain-2-credits";

pub(super) fn supported(name: &str) -> bool {
    matches!(
        name,
        "nonequivalent_exchange"
            | "mindscaping"
            | "corporate_hospitality"
            | "top_down_solutions"
            | "business_as_usual"
            | "ip_enforcement"
            | "reanimation_protocol"
            | "oppo_research"
            | "pivot"
            | "argus_crackdown"
            | "cultivate"
            | "key_performance_indicators"
    )
}

fn threat(g: &Game) -> bool {
    g.points[0].max(g.points[1]) >= 3
}

pub(super) fn shuffle(g: &mut Game) {
    if let Some(s) = &mut g.samples {
        s.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
}

pub(super) fn play(g: &mut Game, name: &str) -> Result<(), &'static str> {
    match name {
        "argus_crackdown" => {}
        "cultivate" => {
            g.modes_left = g.deal.corp.deck.len().min(5);
            if g.modes_left > 0 {
                g.effect.mode = Some("trash");
                return Ok(());
            }
        }
        "key_performance_indicators" => {
            g.modes_left = 2;
            return Ok(());
        }
        "nonequivalent_exchange" => {
            g.credits[0] += 5;
            return Ok(());
        }
        "mindscaping" | "business_as_usual" => return Ok(()),
        "corporate_hospitality" => {
            g.credits[0] += 6;
            if !draw_corp(g, 2) || !g.discard[0].is_empty() {
                return Ok(());
            }
        }
        "top_down_solutions" => {
            if !draw_corp(g, 2) {
                return Ok(());
            }
            g.modes_left = 2;
            if can_install(g) {
                return Ok(());
            }
        }
        "ip_enforcement" => {
            if (g.tags > 0 && g.credits[0] > 0)
                || g.scored[1].iter().any(|&id| card(id).points == Some(0))
            {
                return Err("Unsupported IP Enforcement variable payment or agenda recovery");
            }
        }
        "reanimation_protocol" => {
            if g.discard[0].iter().any(|&id| card(id).kind == Kind::Ice) {
                return Ok(());
            }
        }
        "oppo_research" => {
            if g.servers.witch_turn == Some(g.serial)
                || card(g.identities[0]).id == "nuvem_sa_law_of_the_land"
            {
                return Err("Unsupported simultaneous terminal operation triggers");
            }
            if threat(g) && g.credits[0] >= 5 {
                return Err("Unsupported Oppo Research extra tags");
            }
            g.clicks[0] = 0;
            let interrupted = crate::identity::take_tag(g)?;
            g.tags += 1;
            if interrupted {
                return Ok(());
            }
        }
        "pivot" => {
            if threat(g) {
                return Err("Unsupported Pivot nested play");
            }
            if g.deal
                .corp
                .deck
                .iter()
                .any(|&id| matches!(card(id).kind, Kind::Operation | Kind::Agenda))
            {
                return Ok(());
            }
            shuffle(g);
        }
        _ => return Err("Unsupported operation"),
    }
    finish(g);
    Ok(())
}

fn can_install(g: &Game) -> bool {
    g.deal
        .corp
        .hand
        .iter()
        .any(|&id| servers::can_install(g, id))
}

pub(crate) fn after_corp_install(g: &mut Game) -> Result<(), &'static str> {
    if !g.resolving.is_some_and(|id| {
        matches!(
            card(id).id.as_str(),
            "top_down_solutions" | "key_performance_indicators"
        )
    }) || g.phase == Phase::Replace
    {
        return Ok(());
    }
    if !matches!(g.phase, Phase::Effect | Phase::Response) {
        return Err("Unsupported simultaneous operation install trigger");
    }
    g.effect.hand = None;
    if g.effect.mode == Some(ICE) {
        kpi_next(g);
        return Ok(());
    }
    g.modes_left -= 1;
    if g.modes_left > 0 && can_install(g) {
        g.phase = Phase::Effect;
    } else {
        finish(g)
    }
    Ok(())
}

fn business_targets(g: &Game, mode: &'static str, out: &mut Vec<Action>) {
    if mode == "advance" {
        for s in g.servers.iter() {
            for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                for (i, p) in row.iter().enumerate() {
                    let site = Some((s.id, ice, i));
                    if site != g.effect.site && servers::advanceable(p) {
                        out.push(Action {
                            kind: "select",
                            site,
                            id: Some(p.id),
                            purpose: Some("advance"),
                            ..Default::default()
                        });
                    }
                }
            }
        }
        if !out.is_empty() {
            out.push(choice("decline", Some("advance")))
        }
    } else {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if p.virus.unwrap_or(0) > 0 {
                out.push(Action {
                    kind: "select",
                    rig: Some(i),
                    id: Some(p.id),
                    purpose: Some("purge"),
                    ..Default::default()
                })
            }
        }
    }
}

fn business_next(g: &mut Game, mode: &'static str) {
    let mut targets = vec![];
    business_targets(g, mode, &mut targets);
    if targets.is_empty() {
        business_done(g, mode)
    } else {
        g.effect.mode = Some(mode)
    }
}

fn business_done(g: &mut Game, mode: &str) {
    if threat(g) && g.modes_left == 2 {
        g.modes_left = 1;
        g.effect.mode = Some(if mode == "advance" {
            "offer-clear"
        } else {
            "offer-advance"
        });
    } else {
        finish(g)
    }
}

fn business(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let Some(mode) = g.effect.mode else {
        g.modes_left = 2;
        business_next(g, a.mode.ok_or("Missing Business as Usual mode")?);
        return Ok(());
    };
    match mode {
        "offer-advance" | "offer-clear" => {
            if a.answer == Some(true) {
                business_next(
                    g,
                    if mode == "offer-advance" {
                        "advance"
                    } else {
                        "remove-virus"
                    },
                )
            } else {
                finish(g)
            }
            return Ok(());
        }
        "advance" => {
            if let Some(site) = a.site
                && g.effect.site.is_none()
            {
                g.effect.site = Some(site);
                let mut next = vec![];
                business_targets(g, mode, &mut next);
                if !next.is_empty() {
                    return Ok(());
                }
            }
            // Both counters land only after all choices, in selection order.
            for site in [g.effect.site, a.site.filter(|s| Some(*s) != g.effect.site)]
                .into_iter()
                .flatten()
            {
                let p = g
                    .servers
                    .get_mut(site)
                    .ok_or("Missing advancement target")?;
                p.advancement = p.advancement.checked_add(1).ok_or("Advancement overflow")?;
            }
        }
        "remove-virus" => {
            g.rig.pieces[a.rig.ok_or("Missing virus target")?].virus = Some(0);
        }
        _ => return Err("Invalid Business as Usual choice"),
    }
    business_done(g, mode);
    Ok(())
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    let pick = Action {
        kind: "select",
        ..Default::default()
    };
    match name {
        "cultivate" => {
            for (i, &id) in g.deal.corp.deck.iter().take(g.modes_left).enumerate() {
                if !g.effect.selected.contains(&i) {
                    out.push(Action {
                        purpose: g.effect.mode,
                        id: Some(id),
                        stack_slot: Some(i),
                        deck_position: Some(i + 1),
                        ..pick
                    });
                }
            }
            out.sort_by_key(|a| a.id);
        }
        "key_performance_indicators" => match g.effect.mode {
            None => {
                for mode in [DRAW, ICE, ADVANCE, GAIN] {
                    if Some(mode) != g.effect.first_mode {
                        out.push(choice(mode, Some("mode")))
                    }
                }
            }
            Some(DRAW) => {
                for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                    out.push(Action {
                        hand: Some(i),
                        id: Some(id),
                        purpose: Some("recycle"),
                        ..pick
                    });
                }
            }
            Some(ADVANCE) => {
                business_targets(g, "advance", out);
                if out.last().is_some_and(|a| a.mode == Some("decline")) {
                    out.pop();
                }
            }
            Some(ICE) => {
                if let Some(slot) = g.effect.hand {
                    servers::quotes(
                        g,
                        Action {
                            kind: "choice",
                            id: Some(g.deal.corp.hand[slot]),
                            purpose: Some("install"),
                            ..Default::default()
                        },
                        out,
                    );
                    for q in out {
                        q.id = None;
                        q.credit_cost = Some(0)
                    }
                } else {
                    for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                        if card(id).kind == Kind::Ice && servers::can_install(g, id) {
                            out.push(Action {
                                hand: Some(i),
                                id: Some(id),
                                purpose: Some("install"),
                                credit_cost: Some(0),
                                ..pick
                            })
                        }
                    }
                }
            }
            _ => {}
        },
        "nonequivalent_exchange" => optional(out),
        "mindscaping" if g.effect.mode.is_none() => {
            out.extend([INCOME, DAMAGE].map(|m| choice(m, Some("mode"))))
        }
        "mindscaping" => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                out.push(Action {
                    hand: Some(i),
                    id: Some(id),
                    purpose: Some("returnToDeck"),
                    ..pick
                })
            }
        }
        "business_as_usual" => match g.effect.mode {
            None => out.extend(["advance", "remove-virus"].map(|m| choice(m, Some("mode")))),
            Some("offer-advance" | "offer-clear") => {
                out.extend([true, false].map(|answer| Action {
                    kind: "choice",
                    answer: Some(answer),
                    ..Default::default()
                }))
            }
            Some(mode) => business_targets(g, mode, out),
        },
        "top_down_solutions" => {
            if let Some(slot) = g.effect.hand {
                servers::quotes(
                    g,
                    Action {
                        kind: "choice",
                        id: Some(g.deal.corp.hand[slot]),
                        purpose: Some("install"),
                        ..Default::default()
                    },
                    out,
                );
                for q in out {
                    q.id = None
                }
            } else {
                for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                    if servers::can_install(g, id) {
                        out.push(Action {
                            hand: Some(i),
                            id: Some(id),
                            purpose: Some("install"),
                            credit_cost: (card(id).kind != Kind::Ice).then_some(0),
                            ..pick
                        });
                    }
                }
                out.push(choice("decline", Some("install")));
            }
        }
        "reanimation_protocol" if g.effect.server.is_some() => {
            out.extend((0..=10).map(|n| Action {
                kind: "choice",
                contribution: Some(n),
                ..Default::default()
            }))
        }
        "reanimation_protocol" if g.effect.archive.is_some() => {
            let id = g.discard[0][g.effect.archive.unwrap()];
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
            for q in out {
                q.id = None;
                q.credit_cost = None
            }
        }
        "corporate_hospitality" | "reanimation_protocol" => {
            let recover = name == "corporate_hospitality";
            for (i, &id) in g.discard[0].iter().enumerate() {
                if recover || card(id).kind == Kind::Ice {
                    out.push(Action {
                        archives: Some(i),
                        id: Some(id),
                        purpose: Some(if recover { "recover" } else { "install" }),
                        ..pick
                    })
                }
            }
        }
        "pivot" => {
            for (i, &id) in g.deal.corp.deck.iter().enumerate() {
                if matches!(card(id).kind, Kind::Operation | Kind::Agenda) {
                    out.push(Action {
                        stack_slot: Some(i),
                        id: Some(id),
                        purpose: Some("recover"),
                        ..pick
                    });
                }
            }
            out.sort_by_key(|a| a.id);
            out.push(choice("decline", Some("recover")));
        }
        _ => {}
    }
}

pub(super) fn resolve(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    match name {
        "key_performance_indicators" => return kpi(g, a),
        "cultivate" => {
            let i = a.stack_slot.ok_or("Missing Cultivate R&D slot")?;
            match g.effect.mode {
                Some("trash") => {
                    let id = g.deal.corp.deck.remove(i);
                    g.archive(id, false);
                    g.modes_left -= 1;
                    g.effect.mode = Some("recover");
                }
                Some("recover") => {
                    g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
                    g.modes_left -= 1;
                    g.effect.mode = Some("order");
                }
                Some("order") => {
                    g.effect.selected.push(i);
                    if g.effect.selected.len() == g.modes_left {
                        let deck = &mut g.deal.corp.deck;
                        let order: Vec<_> = g.effect.selected.iter().map(|&i| deck[i]).collect();
                        deck[..g.modes_left].copy_from_slice(&order);
                    }
                }
                _ => return Err("Invalid Cultivate choice"),
            }
            if g.effect.selected.len() < g.modes_left {
                return Ok(());
            }
        }
        "nonequivalent_exchange" => {
            if a.answer == Some(true) {
                g.credits[0] += 2;
                g.credits[1] += 2
            }
        }
        "corporate_hospitality" => {
            let i = a.archives.ok_or("Missing Archives recovery")?;
            g.deal.corp.hand.push(g.discard[0].remove(i));
            g.archives_public.remove(i);
        }
        "mindscaping" if g.effect.mode.is_some() => {
            let id = g.deal.corp.hand.remove(a.hand.ok_or("Missing HQ card")?);
            g.deal.corp.deck.insert(0, id);
        }
        "mindscaping" if a.mode == Some(INCOME) => {
            g.credits[0] += 4;
            g.effect.mode = Some(INCOME);
            draw_corp(g, 2);
            return Ok(());
        }
        "mindscaping" => {
            if g.tags > 0 {
                crate::encounter::damage(g, usize::from(g.tags.min(3)))?
            }
            if g.winner.is_some() {
                return Ok(());
            }
        }
        "business_as_usual" => return business(g, a),
        "top_down_solutions" => {
            if let Some(slot) = g.effect.hand {
                servers::install(
                    g,
                    Action {
                        hand: Some(slot),
                        id: Some(g.deal.corp.hand[slot]),
                        ..a
                    },
                )?;
                return after_corp_install(g);
            }
            if let Some(i) = a.hand {
                g.effect.hand = Some(i);
                return Ok(());
            }
        }
        "reanimation_protocol" => {
            if let Some(i) = a.archives {
                g.effect.archive = Some(i);
                return Ok(());
            }
            if let Some(s) = a.server {
                g.effect.server = Some(s);
                return Ok(());
            }
            reanimate(g, a.contribution.ok_or("Missing install discount")?)?;
        }
        "pivot" => {
            if let Some(i) = a.stack_slot {
                g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
            }
            shuffle(g);
        }
        _ => return Err("Unsupported operation choice"),
    }
    finish(g);
    Ok(())
}

fn kpi_next(g: &mut Game) {
    g.effect.mode = None;
    g.modes_left -= 1;
    if g.modes_left == 0 {
        finish(g)
    } else {
        g.phase = Phase::Effect
    }
}

fn kpi(g: &mut Game, a: Action) -> Result<(), &'static str> {
    match g.effect.mode {
        None => {
            let mode = a.mode.ok_or("Missing KPI mode")?;
            g.effect.first_mode = Some(mode);
            g.effect.mode = Some(mode);
            if mode == GAIN {
                g.credits[0] += 2;
            } else {
                if mode == DRAW && !draw_corp(g, 1) {
                    return Ok(());
                }
                let mut targets = vec![];
                options(g, "key_performance_indicators", &mut targets);
                if !targets.is_empty() {
                    return Ok(());
                }
            }
        }
        Some(DRAW) => {
            let id = g
                .deal
                .corp
                .hand
                .remove(a.hand.ok_or("Missing KPI hand slot")?);
            g.deal.corp.deck.insert(0, id);
            shuffle(g);
        }
        Some(ADVANCE) => {
            let p = g
                .servers
                .get_mut(a.site.ok_or("Missing KPI advancement site")?)
                .ok_or("Missing KPI card")?;
            p.advancement = p.advancement.checked_add(1).ok_or("Advancement overflow")?;
        }
        Some(ICE) => {
            if let Some(slot) = g.effect.hand {
                servers::install(
                    g,
                    Action {
                        hand: Some(slot),
                        id: Some(g.deal.corp.hand[slot]),
                        ..a
                    },
                )?;
                return after_corp_install(g);
            }
            g.effect.hand = Some(a.hand.ok_or("Missing KPI ice")?);
            return Ok(());
        }
        _ => return Err("Unsupported KPI choice"),
    }
    kpi_next(g);
    Ok(())
}

fn reanimate(g: &mut Game, discount: i16) -> Result<(), &'static str> {
    let i = g.effect.archive.ok_or("Missing reanimation target")?;
    let id = g.discard[0][i];
    let server = g.effect.server.ok_or("Missing reanimation server")?;
    if server == "new" || !matches!(server, "hq" | "rd" | "archives") {
        return Err("Unsupported remote reanimation install");
    }
    let s = g
        .servers
        .sites
        .iter()
        .position(|s| s.id == server)
        .ok_or("Unknown server")?;
    if !g.servers.sites[s].ice.is_empty() {
        return Err("Unsupported reanimation replacement");
    }
    // An empty central costs zero to protect. Any discount spent there
    // still comes out of the ten credits available for the rez.
    servers::check_ice_rez(g, id)?;
    let cost =
        servers::ice_fee(g, id, discount - 10).ok_or("Unsupported unaffordable reanimation")?;
    g.discard[0].remove(i);
    g.archives_public.remove(i);
    g.servers.installed_count += 1;
    g.servers.sites[s].ice.push(servers::Installed {
        instance: g.servers.installed_count,
        faceup_agenda: false,
        id,
        rezzed: true,
        advancement: 0,
        credit: 0,
        power: 0,
        extra: Default::default(),
        serial: g.serial,
        seen: true,
    });
    g.credits[0] -= cost;
    servers::after_ice_rez(g, (server, true, 0))?;
    if g.phase != Phase::Effect {
        return Err("Unsupported reanimation rez continuation");
    }
    if !card(id).subtypes.iter().any(|s| s == "liability") {
        g.bad_pub += 1;
    }
    Ok(())
}

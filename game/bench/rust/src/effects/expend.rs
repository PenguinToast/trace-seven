//! Printed HQ abilities. The source is already revealed and in Archives
//! during every prompt. An agenda's legal menu entry omits its title.
use super::*;
use crate::servers;

pub(crate) fn begin(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let i = a.hand.ok_or("Missing expend source")?;
    let id = *g.deal.corp.hand.get(i).ok_or("Stale expend source")?;
    let c = card(id);
    if g.credits[0] < 1 || g.clicks[0] == 0 || a.id != (c.kind != Kind::Agenda).then_some(id) {
        return Err("Invalid expend cost or source");
    }
    g.credits[0] -= 1;
    g.clicks[0] -= 1;
    g.deal.corp.hand.remove(i);
    g.archive(id, true);
    if card(g.identities[0]).id == "au_co_the_gold_standard_in_clones" {
        g.servers.clone_power = g.servers.clone_power.saturating_add(1);
    }
    g.effect.expend = Some(id);
    g.phase = Phase::Effect;
    match c.id.as_str() {
        "slash_and_burn_agriculture" | "tree_line" => {}
        "angelique_garza_correa" => {
            if g.points.iter().all(|&n| n < 3) {
                return Err("Angelique requires threat three");
            }
            crate::encounter::damage(g, 1)?;
            if g.winner.is_some() {
                return Ok(());
            }
        }
        "tocsin" => {
            g.effect.mode = Some("barrier");
            if !targets(g, id) {
                g.effect.mode = Some("sentry")
            }
        }
        "descent" => {
            if !draw_corp(g, 1) {
                return Ok(());
            }
            g.modes_left = 2;
        }
        "eminent_domain" => {}
        _ => return Err("Unsupported expend ability"),
    }
    if !targets(g, id) {
        if c.id == "tocsin" {
            operations::shuffle(g)
        }
        finish(g)
    }
    Ok(())
}

pub(crate) fn eminent(g: &Game) -> bool {
    g.effect
        .expend
        .is_some_and(|id| card(id).id == "eminent_domain")
}

fn eminent_options(g: &Game, out: &mut Vec<Action>) {
    let pick = Action {
        kind: "choice",
        purpose: Some("install"),
        ..Default::default()
    };
    if let Some(fee) = servers::eminent_fee(g) {
        let first = fee.min(5);
        out.extend(
            std::iter::once(first)
                .chain((0..=5).filter(|&d| d != first && fee - d <= g.credits[0]))
                .map(|n| Action {
                    kind: "choice",
                    contribution: Some(n),
                    ..Default::default()
                }),
        );
    } else if let Some(i) = g.effect.hand {
        let start = out.len();
        servers::quotes(
            g,
            Action {
                id: Some(g.deal.corp.hand[i]),
                ..pick
            },
            out,
        );
        for option in &mut out[start..] {
            option.id = None;
            option.credit_cost = None;
        }
    } else {
        for (i, &id) in g.deal.corp.hand.iter().enumerate() {
            if servers::can_install(g, id) {
                out.push(Action {
                    kind: "select",
                    id: Some(id),
                    hand: Some(i),
                    ..pick
                });
            }
        }
    }
}

fn eminent_choice(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut menu = vec![];
    eminent_options(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid Eminent Domain decision");
    }
    if let Some(discount) = a.contribution {
        g.effect.credits = 5 - discount;
        g.effect.hand = None;
        let site = servers::eminent_install(g, discount)?;
        g.effect.site = Some(site);
        if g.identity.bangun.is_some() {
            return Ok(());
        }
        return after_eminent(g);
    }
    if let Some(i) = g.effect.hand {
        return servers::install(
            g,
            Action {
                id: Some(g.deal.corp.hand[i]),
                hand: Some(i),
                ..a
            },
        );
    }
    g.effect.hand = a.hand;
    Ok(())
}

pub(crate) fn after_eminent(g: &mut Game) -> Result<(), &'static str> {
    if !matches!(g.phase, Phase::Effect | Phase::Response) || crate::rig::resources::waits(g) {
        return Err("Unsupported Eminent Domain install reactions");
    }
    let site = g.effect.site.ok_or("Missing Eminent Domain site")?;
    let id = g
        .servers
        .get(site)
        .ok_or("Missing Eminent Domain install")?
        .id;
    let c = card(id);
    let discount = g.effect.credits + servers::roots::vovo_discount(g, site.0, site.1);
    let fee = if site.1 {
        if matches!(c.id.as_str(), "piranhas" | "valentao" | "biawak") {
            return Err("Unsupported additional Eminent Domain rez cost");
        }
        servers::ice_fee(g, id, -discount)
    } else if c.kind == Kind::Agenda {
        None
    } else {
        if matches!(c.id.as_str(), "plutus" | "daily_quest" | "hype_machine") {
            return Err("Unsupported conditional Eminent Domain rez");
        }
        Some((c.cost.unwrap_or_default() - discount).max(0))
    };
    if let Some(cost) = fee.filter(|&n| n <= g.credits[0]) {
        if site.1 {
            servers::check_ice_rez(g, id)?;
            g.credits[0] -= cost;
            g.servers.get_mut(site).unwrap().rezzed = true;
            servers::after_ice_rez(g, site)?;
        } else {
            servers::roots::rez(g, site, cost)?;
        }
        if g.servers.rez_offer.is_some() || !matches!(g.phase, Phase::Response | Phase::Effect) {
            return Err("Unsupported nested Eminent Domain rez");
        }
    } else {
        g.servers.get_mut(site).unwrap().seen = true;
        crate::identity::reveal(g);
    }
    finish(g);
    Ok(())
}

fn targets(g: &Game, id: CardId) -> bool {
    let mut menu = vec![];
    options(g, id, &mut menu);
    !menu.is_empty()
}

pub(super) fn options(g: &Game, id: CardId, out: &mut Vec<Action>) {
    let pick = Action {
        kind: "select",
        ..Default::default()
    };
    match card(id).id.as_str() {
        "eminent_domain" => eminent_options(g, out),
        "slash_and_burn_agriculture" | "tree_line" => {
            let ice_only = card(id).kind == Kind::Ice;
            for s in g.servers.iter() {
                for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                    for (i, p) in row.iter().enumerate() {
                        if if ice_only {
                            ice
                        } else {
                            servers::advanceable(p)
                        } {
                            out.push(Action {
                                site: Some((s.id, ice, i)),
                                id: Some(p.id),
                                purpose: Some("advance"),
                                ..pick
                            });
                        }
                    }
                }
            }
        }
        "tocsin" => {
            for (i, &id) in g.deal.corp.deck.iter().enumerate() {
                if card(id)
                    .subtypes
                    .iter()
                    .any(|s| Some(s.as_str()) == g.effect.mode)
                {
                    out.push(Action {
                        id: Some(id),
                        stack_slot: Some(i),
                        ..pick
                    });
                }
            }
            // Sorting conceals R&D order. The private copy index must never
            // be projected as an explicit deck position for a public search.
            out.sort_by_key(|a| a.id);
            if !out.is_empty() {
                out.push(choice("decline", None))
            }
        }
        "descent" => {
            for (hq, zone) in [(true, &g.deal.corp.hand), (false, &g.discard[0])] {
                for (i, &id) in zone.iter().enumerate() {
                    if card(id).kind == Kind::Agenda {
                        out.push(Action {
                            id: Some(id),
                            purpose: Some("recycle"),
                            hand: hq.then_some(i),
                            archives: (!hq).then_some(i),
                            ..pick
                        })
                    }
                }
            }
            if !out.is_empty() {
                out.push(choice("decline", Some("recycle")))
            }
        }
        _ => {}
    }
}

pub(super) fn resolve(g: &mut Game, id: CardId, a: Action) -> Result<(), &'static str> {
    match card(id).id.as_str() {
        "eminent_domain" => return eminent_choice(g, a),
        "slash_and_burn_agriculture" | "tree_line" => {
            let p = g
                .servers
                .get_mut(a.site.ok_or("Missing advancement site")?)
                .ok_or("Missing advancement target")?;
            let count = if card(id).kind == Kind::Ice { 3 } else { 2 };
            p.advancement = p
                .advancement
                .checked_add(count)
                .ok_or("Advancement overflow")?;
        }
        "tocsin" => {
            if let Some(i) = a.stack_slot {
                g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
            }
            if g.effect.mode == Some("barrier") {
                g.effect.mode = Some("sentry");
                if targets(g, id) {
                    return Ok(());
                }
            }
            operations::shuffle(g);
        }
        "descent" => {
            if a.mode != Some("decline") {
                let target = if let Some(i) = a.hand {
                    g.deal.corp.hand.remove(i)
                } else {
                    let i = a.archives.ok_or("Missing Descent target")?;
                    g.reactions
                        .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
                    g.discard[0].remove(i)
                };
                g.deal.corp.deck.insert(0, target);
                g.modes_left -= 1;
                if g.modes_left > 0 && targets(g, id) {
                    return Ok(());
                }
            }
            if g.modes_left < 2 {
                operations::shuffle(g)
            }
        }
        _ => return Err("Unsupported expend choice"),
    }
    finish(g);
    Ok(())
}

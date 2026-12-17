//! Corp card effects with their own selection, cost and continuation.
use super::{Action, Game, Phase, Prompt, Site, Step, active, card, sources};

#[derive(Debug, Clone, Copy)]
pub(super) enum Choice {
    Buy,
    Repair,
    PlutusPayment,
    PlutusForfeit,
    Plutus(Option<usize>),
    Install,
    Destination(usize),
}

pub(super) fn ask(g: &mut Game, site: Site, q: Choice, resume: Phase) {
    Prompt {
        id: g.servers.get(site).unwrap().id,
        site: Some(site),
        step: Step::Utility(q),
        resume,
        first: None,
    }
    .open(g);
}

pub(super) fn borehole(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let n = g
        .servers
        .get_mut(site)
        .unwrap()
        .extra
        .borehole
        .get_or_insert(0);
    *n = n.checked_add(6).ok_or("Too many Borehole counters")?;
    Ok(())
}

pub(crate) fn reduced_service(g: &Game, server: &str) -> i16 {
    sources(g)
        .filter(|(s, p)| s.0 == server && card(p.id).id == "reduced_service")
        .map(|(_, p)| 2 * i16::from(p.power))
        .sum()
}

pub(crate) fn vovo_discount(g: &Game, server: &str, ice: bool) -> i16 {
    if (ice || g.points.iter().any(|&n| n >= 4)) && active(g, Some(server), "vovo_ozetti") {
        2
    } else {
        0
    }
}

pub(super) fn central_success(g: &mut Game, server: &str) -> Result<(), &'static str> {
    if !matches!(server, "hq" | "rd" | "archives") {
        return Ok(());
    }
    let mut changed = false;
    for s in &mut g.servers.sites {
        for p in &mut s.root {
            if p.rezzed && p.power > 0 && card(p.id).id == "reduced_service" {
                if changed || g.phase == Phase::Trigger {
                    return Err("Unsupported simultaneous Reduced Service success");
                }
                p.power -= 1;
                p.extra.spent_power = true;
                changed = true;
            }
        }
    }
    Ok(())
}

// Corp-caused trash only, never a Runner cost or the game's cleanup of a
// host. The first qualifying batch consumes the turn even without an asset.
fn faction_trash(g: &mut Game, pending: bool) -> Result<(), &'static str> {
    if g.servers.first_faction_trash == Some(g.serial) {
        return Ok(());
    }
    g.servers.first_faction_trash = Some(g.serial);
    let mut changed = false;
    for s in &mut g.servers.sites {
        for p in &mut s.root {
            if p.rezzed && card(p.id).id == "storgotic_resonator" {
                if pending || changed {
                    return Err("Unsupported simultaneous Storgotic triggers");
                }
                p.power = p
                    .power
                    .checked_add(1)
                    .ok_or("Too many Storgotic counters")?;
                changed = true;
            }
        }
    }
    Ok(())
}

pub(crate) fn corp_trash(g: &mut Game, i: usize) -> Result<(), &'static str> {
    let faction = &card(g.identities[1]).faction;
    let hit = !faction.starts_with("neutral") && &card(g.rig.pieces[i].id).faction == faction;
    crate::rig::lose_to_corp(g, i);
    if hit {
        faction_trash(g, false)?;
    }
    Ok(())
}

pub(crate) fn damage_trash(
    g: &mut Game,
    start: usize,
    reactions: bool,
) -> Result<(), &'static str> {
    let faction = &card(g.identities[1]).faction;
    if !faction.starts_with("neutral")
        && g.discard[1][start..]
            .iter()
            .any(|&id| &card(id).faction == faction)
    {
        faction_trash(
            g,
            reactions || card(g.identities[0]).id == "au_co_the_gold_standard_in_clones",
        )?;
    }
    Ok(())
}

pub(super) fn plutus(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if g.phase.window().is_none() {
        return Err("Unsupported additional Plutus cost during another effect");
    }
    let payment = match (crate::corp::can_forfeit(g), g.deal.corp.hand.len() >= 3) {
        (true, true) => Choice::PlutusPayment,
        (true, false) => Choice::PlutusForfeit,
        (false, true) => Choice::Plutus(None),
        _ => return Err("Missing Plutus payment"),
    };
    ask(g, site, payment, g.phase);
    Ok(())
}

pub(super) fn installable(g: &Game) -> impl Iterator<Item = Action> + '_ {
    g.deal
        .corp
        .hand
        .iter()
        .enumerate()
        .filter_map(move |(i, &id)| {
            super::super::can_install(g, id).then_some(Action {
                kind: "select",
                purpose: Some("install"),
                id: Some(id),
                hand: Some(i),
                credit_cost: Some(0),
                ..Default::default()
            })
        })
}

pub(super) fn activate(g: &mut Game, site: Site, name: &str) -> Result<(), &'static str> {
    match name {
        "storgotic_resonator" => {
            let p = g.servers.get_mut(site).unwrap();
            p.power -= 1;
            p.extra.spent_power = true;
            g.clicks[0] -= 1;
            crate::encounter::take(
                g,
                1,
                false,
                super::Side::Corp,
                crate::encounter::Resume::CorpAction,
            )?;
        }
        "roughneck_repair_squad" => {
            g.clicks[0] -= 3;
            g.credits[0] += 6;
            if g.bad_pub > 0 {
                ask(g, site, Choice::Repair, Phase::Response);
            }
        }
        "nanoetching_matrix" | "vaporframe_fabricator" => {
            g.servers.get_mut(site).unwrap().extra.click_used = Some(g.serial);
            g.clicks[0] -= 1;
            if name == "nanoetching_matrix" {
                g.credits[0] += 2;
            } else {
                ask(g, site, Choice::Install, Phase::Response);
            }
        }
        "prana_condenser" => {
            if card(g.identities[0]).id == "ob_superheavy_logistics_extract_export_excel" {
                return Err("Unsupported Prana Condenser OB trash");
            }
            g.clicks[0] -= 2;
            let old = super::trash_installed(g, site);
            crate::encounter::take(
                g,
                usize::from(old.power),
                false,
                super::Side::Corp,
                crate::encounter::Resume::CorpAction,
            )?;
        }
        _ => return Err("Invalid utility asset"),
    }
    Ok(())
}

pub(super) fn choices(g: &Game, p: Prompt, q: Choice, out: &mut Vec<Action>) {
    let option = Action {
        kind: "choice",
        ..Default::default()
    };
    match q {
        Choice::Repair => out.extend([true, false].map(|yes| Action {
            answer: Some(yes),
            ..option
        })),
        Choice::Buy => out.extend((0..=g.credits[0].min(4)).map(|n| Action {
            contribution: Some(n),
            ..option
        })),
        Choice::PlutusPayment => out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            purpose: Some("forfeit"),
            ..option
        })),
        Choice::PlutusForfeit => crate::corp::forfeit_choices(g, out),
        Choice::Plutus(second) => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if Some(i) != p.first && Some(i) != second {
                    out.push(Action {
                        kind: "select",
                        purpose: Some("trash"),
                        id: Some(id),
                        hand: Some(i),
                        ..Default::default()
                    });
                }
            }
        }
        Choice::Install => out.extend(installable(g)),
        Choice::Destination(i) => {
            super::super::quotes(
                g,
                Action {
                    id: Some(g.deal.corp.hand[i]),
                    purpose: Some("install"),
                    ..option
                },
                out,
            );
            for a in out {
                a.id = None;
                a.credit_cost = Some(0);
            }
        }
    }
}

pub(super) fn answer(g: &mut Game, p: Prompt, q: Choice, a: Action) -> Result<(), &'static str> {
    let site = p.site.unwrap();
    p.restore(g);
    match q {
        Choice::Repair => {
            if a.answer == Some(true) {
                g.bad_pub -= 1;
            }
        }
        Choice::Buy => {
            let n = a.contribution.unwrap();
            g.credits[0] -= n;
            let source = g.servers.get_mut(site).unwrap();
            source.extra.spent_power = true;
            source.power = source
                .power
                .checked_add(n as u8)
                .ok_or("Too many Reduced Service counters")?;
        }
        Choice::PlutusPayment => {
            let method = if a.answer == Some(true) {
                Choice::PlutusForfeit
            } else {
                Choice::Plutus(None)
            };
            ask(g, site, method, p.resume);
        }
        Choice::PlutusForfeit => {
            crate::corp::forfeit_for_rez(g, a.corp_score.ok_or("Missing Plutus agenda")?)?;
            super::reveal(g, site, 0)?;
        }
        Choice::Plutus(second) => {
            let i = a.hand.unwrap();
            if let (Some(first), Some(second)) = (p.first, second) {
                crate::identity::reveal(g);
                let mut slots = [first, second, i];
                for j in slots {
                    g.archive(g.deal.corp.hand[j], true);
                }
                slots.sort_unstable();
                for j in slots.into_iter().rev() {
                    g.deal.corp.hand.remove(j);
                }
                if card(g.identities[0]).id == "au_co_the_gold_standard_in_clones" {
                    g.servers.clone_power = g.servers.clone_power.saturating_add(1);
                }
                super::reveal(g, site, 0)?;
            } else {
                Prompt {
                    first: p.first.or(Some(i)),
                    step: Step::Utility(Choice::Plutus(p.first.map(|_| i))),
                    ..p
                }
                .open(g);
            }
        }
        Choice::Install => ask(
            g,
            site,
            Choice::Destination(a.hand.unwrap()),
            Phase::Response,
        ),
        Choice::Destination(i) => {
            let id = g.deal.corp.hand[i];
            g.phase = Phase::Effect;
            super::super::install_from_pile(
                g,
                Action {
                    id: Some(id),
                    hand: Some(i),
                    ..a
                },
                false,
                None,
                true,
            )?;
            if g.phase == Phase::Effect {
                g.phase = Phase::Response;
            }
        }
    }
    Ok(())
}

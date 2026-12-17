//! Corp card effects with their own selection, cost and continuation.
use super::{Action, Game, Phase, Prompt, Site, Step, active, card, sources};

#[derive(Debug, Clone, Copy)]
pub(super) enum Choice {
    Buy,
    Repair,
    ObCost,
    ObLiability,
    ObBloop,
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
    // Manual timing asks even when both triggers are mandatory. Leave the
    // original face and counters visible until the Runner has finished.
    let mut pending = Vec::new();
    if crate::identity::flips_on_success(g, server) {
        pending.push(None);
    }
    pending.extend(sources(g).filter_map(|(site, p)| {
        (p.power > 0 && card(p.id).id == "reduced_service").then_some(Some(site))
    }));
    if pending.is_empty() {
        return Ok(());
    }
    if active(g, Some(server), "adrian_seis")
        || active(g, Some(server), "daily_quest")
        || crate::identity::campus_trigger(g, server)
        || (crate::identity::corp(g) == "pravdivost_consulting_political_solutions"
            && g.identity.corp_used != Some(g.serial))
        || g.delayed.manifold == Some(server)
        || (crate::identity::argus(g).is_some() && pending != [None])
    {
        return Err("Unsupported simultaneous central success triggers");
    }
    g.run
        .as_mut()
        .ok_or("Missing successful run")?
        .central_order = pending;
    Ok(())
}

pub(crate) fn resolve_central(g: &mut Game, site: Option<Site>) -> Result<(), &'static str> {
    let run = g.run.as_mut().unwrap();
    let index = run
        .central_order
        .iter()
        .position(|&target| target == site)
        .ok_or("Missing central success trigger")?;
    run.central_order.remove(index);
    let server = run.server;
    if let Some(site) = site {
        let p = g.servers.get_mut(site).ok_or("Missing Reduced Service")?;
        if !p.rezzed || card(p.id).id != "reduced_service" || p.power == 0 {
            return Err("Invalid Reduced Service trigger");
        }
        p.power -= 1;
        p.extra.spent_power = true;
    } else {
        crate::identity::success(g, server);
    }
    Ok(())
}

pub(crate) fn next_central(g: &mut Game) -> Result<bool, &'static str> {
    let run = g.run.as_ref().unwrap();
    match run.central_order.as_slice() {
        [] => return Ok(false),
        [target] if crate::identity::argus(g).is_none() => {
            resolve_central(g, *target)?;
            return Ok(false);
        }
        _ => {}
    }
    Prompt {
        id: g.identities[0],
        site: None,
        first: None,
        step: Step::CentralOrder,
        resume: Phase::ApproachServer,
    }
    .open(g);
    Ok(true)
}

// Corp-caused trash only, never a Runner cost or the game's cleanup of a
// host. The first qualifying batch consumes the turn even without an asset.
fn faction_trash(g: &mut Game) -> Option<Site> {
    if g.servers.first_faction_trash == Some(g.serial) {
        return None;
    }
    g.servers.first_faction_trash = Some(g.serial);
    // Storgotic Resonator is unique. Capture its public site when the
    // batch is trashed, before any Runner effects can recover a card.
    sources(g).find_map(|(site, p)| (card(p.id).id == "storgotic_resonator").then_some(site))
}

pub(crate) fn charge_storgotic(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let p = g
        .servers
        .get_mut(site)
        .filter(|p| p.rezzed && card(p.id).id == "storgotic_resonator")
        .ok_or("Missing Storgotic Resonator")?;
    p.power = p
        .power
        .checked_add(1)
        .ok_or("Too many Storgotic counters")?;
    Ok(())
}

pub(crate) fn corp_trash(g: &mut Game, i: usize) -> Result<(), &'static str> {
    let faction = &card(g.identities[1]).faction;
    let hit = !faction.starts_with("neutral") && &card(g.rig.pieces[i].id).faction == faction;
    crate::rig::lose_to_corp(g, i);
    if hit && let Some(site) = faction_trash(g) {
        charge_storgotic(g, site)?;
    }
    Ok(())
}

pub(crate) fn damage_trash(
    g: &mut Game,
    start: usize,
    reactions: bool,
) -> Result<(), &'static str> {
    if let Some(site) = storgotic(g, start) {
        if reactions {
            return Err("Unsupported simultaneous Storgotic grip trash");
        }
        charge_storgotic(g, site)?;
    }
    Ok(())
}

pub(crate) fn storgotic(g: &mut Game, start: usize) -> Option<Site> {
    let faction = &card(g.identities[1]).faction;
    if !faction.starts_with("neutral")
        && g.discard[1][start..]
            .iter()
            .any(|&id| &card(id).faction == faction)
    {
        return faction_trash(g);
    }
    None
}

pub(super) fn plutus(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if g.phase.window().is_none() && g.identity.ob_rez.is_none() {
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

// The installed replacement is the focus. It is no longer a held R&D card.
pub(crate) fn ob_cost(
    g: &mut Game,
    site: Site,
    offer: crate::identity::ob::Offer,
) -> Result<(), &'static str> {
    if g.identity.ob_rez.is_some() {
        return Err("Unsupported nested Ob rez");
    }
    g.identity.ob_rez = Some(offer);
    ask(g, site, Choice::ObCost, offer.resume);
    Ok(())
}

fn after_payment(g: &mut Game) -> Result<(), &'static str> {
    if crate::rig::offers::waiting_for_barry(g) {
        return Ok(());
    }
    if let Some(offer) = g.identity.ob_rez.take() {
        if g.winner.is_some() {
            return Ok(());
        }
        if g.phase != offer.resume {
            return Err("Unsupported suspended Ob payment reaction");
        }
        return crate::identity::ob::resume(g, offer);
    }
    Ok(())
}

fn pay_ob(g: &mut Game, site: Site, accept: bool) -> Result<(), &'static str> {
    let id = g.servers.get(site).ok_or("Missing Ob replacement")?.id;
    let name = card(id).id.as_str();
    if accept {
        match name {
            "plutus" if crate::rig::fire::blank(g, site.0) => {
                super::rez(g, site, 0)?;
                return after_payment(g);
            }
            "plutus" if crate::corp::can_forfeit(g) || g.deal.corp.hand.len() >= 3 => {
                return plutus(g, site);
            }
            "bloop" if super::super::ice_rez_condition(g, id) => {
                ask(g, site, Choice::ObBloop, g.phase);
                return Ok(());
            }
            "valentao" | "piranhas" => {
                if g.tags > 0 {
                    ask(g, site, Choice::ObLiability, g.phase);
                    return Ok(());
                }
                crate::approach::finish_rez(g, site, true)?;
                return after_payment(g);
            }
            "plutus" | "bloop" => {}
            _ => return Err("Invalid Ob additional cost"),
        }
    }
    // Declined or unaffordable replacements are revealed without rezzing.
    g.servers.get_mut(site).unwrap().seen = true;
    after_payment(g)
}

pub(crate) fn installable(g: &Game) -> impl Iterator<Item = Action> + '_ {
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

// Vaporframe's click and trash abilities share the free HQ installation.
// Only the trash ability restricts the server for non-ice cards.
pub(crate) fn destinations(g: &Game, hand: usize, out: &mut Vec<Action>) {
    let start = out.len();
    super::super::quotes(
        g,
        Action {
            kind: "choice",
            id: Some(g.deal.corp.hand[hand]),
            purpose: Some("install"),
            ..Default::default()
        },
        out,
    );
    for a in &mut out[start..] {
        a.id = None;
        a.credit_cost = Some(0);
    }
}

pub(crate) fn free_install(g: &mut Game, hand: usize, a: Action) -> Result<(), &'static str> {
    let id = g.deal.corp.hand[hand];
    g.phase = Phase::Effect;
    super::super::install_from_pile(
        g,
        Action {
            id: Some(id),
            hand: Some(hand),
            ..a
        },
        false,
        None,
        true,
    )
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
            if crate::identity::corp(g) == "ob_superheavy_logistics_extract_export_excel" {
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
        Choice::ObBloop => {
            crate::approach::harmonic::options(g, "bloop", out);
        }
        Choice::ObLiability => out.extend([true, false].map(|publicity| Action {
            first_option: Some(publicity),
            ..option
        })),
        Choice::ObCost | Choice::Repair => out.extend([true, false].map(|yes| Action {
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
        Choice::Destination(i) => destinations(g, i, out),
    }
}

pub(super) fn answer(g: &mut Game, p: Prompt, q: Choice, a: Action) -> Result<(), &'static str> {
    let site = p.site.unwrap();
    p.restore(g);
    match q {
        Choice::ObCost => return pay_ob(g, site, a.answer == Some(true)),
        Choice::ObBloop => {
            crate::approach::harmonic::pay_bloop(g, a.site.unwrap());
            crate::approach::finish_rez(g, site, true)?;
            return after_payment(g);
        }
        Choice::ObLiability => {
            crate::approach::finish_rez(g, site, a.first_option.unwrap())?;
            return after_payment(g);
        }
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
            return after_payment(g);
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
                if crate::identity::corp(g) == "au_co_the_gold_standard_in_clones" {
                    g.servers.clone_power = g.servers.clone_power.saturating_add(1);
                }
                super::reveal(g, site, 0)?;
                return after_payment(g);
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
            free_install(g, i, a)?;
            if g.phase == Phase::Effect {
                g.phase = Phase::Response;
            }
        }
    }
    Ok(())
}

//! Corp card effects with their own selection, cost and continuation.
use super::{Action, AfterRez, Game, Phase, Prompt, Site, Step, active, card, sources};
use crate::approach::{RezCost, fund_rez, payment::Caller};

#[derive(Debug, Clone, Copy)]
pub(super) enum Choice {
    Buy,
    Repair,
    ObPlutus,
    IceCost(Caller, Option<i16>),
    Liability(Caller, i16),
    Biawak(i16, Caller),
    Bloop(Caller, i16),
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

pub(crate) fn biawak(g: &mut Game, site: Site, cost: i16, parent: Caller) {
    ask(g, site, Choice::Biawak(cost, parent), g.phase);
}

pub(crate) fn confirm_ice(g: &mut Game, site: Site, caller: Caller, cost: Option<i16>) {
    ask(g, site, Choice::IceCost(caller, cost), g.phase);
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
    corp_trash_batch(g, &[i])
}

pub(crate) fn corp_trash_batch(g: &mut Game, targets: &[usize]) -> Result<(), &'static str> {
    if let Some(site) = remove_batch(g, targets) {
        crate::reactions::immediate(g, "trash", g.servers.get(site).unwrap().id);
        charge_storgotic(g, site)?;
    }
    Ok(())
}

/// An operation can remove the Runner's memory source. Match its listeners
/// on the original trash, wait for the game's memory trashes, then restore
/// the interrupted operation before executing its next instruction.
pub(crate) fn operation_trash(
    g: &mut Game,
    targets: &[usize],
    then: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    use crate::reactions::{self, Source, Window};
    let source = remove_batch(g, targets);
    let over = g.rig.memory() > g.rig.max_memory();
    if source.is_none() && !over {
        return then(g);
    }
    let mut window = Window::nested(g, "trash", Phase::Effect, then);
    if let Some(site) = source {
        window.push(Source::installed(g, site)?, "trash", |g, a| {
            charge_storgotic(g, a.site.unwrap())?;
            reactions::resume(g)
        });
    }
    if over {
        window.wait_for_removals(g)?;
        crate::rig::effect_memory(g, reactions::trash_removals_done)
    } else {
        window.start(g)
    }
}

fn remove_batch(g: &mut Game, targets: &[usize]) -> Option<Site> {
    // Only the directly targeted cards have a Corp trash receipt. Hosted
    // children enter the heap with them but are removed by the game.
    let faction = &card(g.identities[1]).faction;
    let hit = !faction.starts_with("neutral")
        && targets
            .iter()
            .any(|&i| &card(g.rig.pieces[i].id).faction == faction);
    match targets {
        [] => return None,
        [i] => crate::rig::lose_to_corp(g, *i),
        _ => crate::rig::lose_batch_to_corp(g, targets.to_vec()),
    }
    if hit { faction_trash(g) } else { None }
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
    if site.1 {
        let id = g.servers.get(site).ok_or("Missing Ob ice")?.id;
        let fee = super::super::ice_rez_condition(g, id).then_some(0);
        confirm_ice(g, site, Caller::Ob, fee);
    } else {
        ask(g, site, Choice::ObPlutus, offer.timing.resume);
    }
    Ok(())
}

fn accept_ice(
    g: &mut Game,
    site: Site,
    caller: Caller,
    fee: Option<i16>,
) -> Result<(), &'static str> {
    let Some(fee) = fee else {
        return caller.reveal(g, site, false);
    };
    match card(g.servers.get(site).unwrap().id).id.as_str() {
        "bloop" => ask(g, site, Choice::Bloop(caller, fee), g.phase),
        "valentao" | "piranhas" if g.tags > 0 => {
            ask(g, site, Choice::Liability(caller, fee), g.phase)
        }
        "valentao" | "piranhas" => return fund_rez(g, site, fee, RezCost::Automatic(caller)),
        _ => return Err("Invalid additional ice cost"),
    }
    Ok(())
}

pub(crate) fn paid_plutus(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if let Some(offer) = g.identity.ob_rez.take() {
        super::rez_with(g, site, 0, AfterRez::Ob(offer))
    } else {
        super::reveal(g, site, 0)
    }
}

fn pay_ob(g: &mut Game, site: Site, accept: bool) -> Result<(), &'static str> {
    let id = g.servers.get(site).ok_or("Missing Ob replacement")?.id;
    let name = card(id).id.as_str();
    if accept {
        match name {
            "plutus" if crate::rig::fire::blank(g, site.0) => {
                return paid_plutus(g, site);
            }
            "plutus" if crate::corp::can_forfeit(g) || g.deal.corp.hand.len() >= 3 => {
                return plutus(g, site);
            }
            "plutus" => {}
            _ => return Err("Invalid Ob additional cost"),
        }
    }
    // Declined or unaffordable replacements are revealed without rezzing.
    g.servers.get_mut(site).unwrap().seen = true;
    let offer = g.identity.ob_rez.take().ok_or("Missing Ob payment")?;
    crate::identity::ob::resume(g, offer)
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

pub(crate) fn free_install(
    g: &mut Game,
    hand: usize,
    a: Action,
    on_trash: bool,
) -> Result<(), &'static str> {
    let id = g.deal.corp.hand[hand];
    g.phase = Phase::Effect;
    super::super::install_from_pile(
        g,
        Action {
            id: Some(id),
            hand: Some(hand),
            ..a
        },
        crate::servers::Caller::Vaporframe { on_trash },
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
        Choice::Bloop(..) => {
            crate::approach::harmonic::options(g, "bloop", out);
        }
        Choice::Liability(..) => out.extend([true, false].map(|publicity| Action {
            first_option: Some(publicity),
            ..option
        })),
        Choice::IceCost(..) | Choice::ObPlutus | Choice::Repair => {
            out.extend([true, false].map(|yes| Action {
                answer: Some(yes),
                ..option
            }))
        }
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
        Choice::Biawak(cost, _) => crate::approach::biawak_choices(g, p.site.unwrap(), cost, out),
        Choice::Install => out.extend(installable(g)),
        Choice::Destination(i) => destinations(g, i, out),
    }
}

pub(super) fn answer(g: &mut Game, p: Prompt, q: Choice, a: Action) -> Result<(), &'static str> {
    let site = p.site.unwrap();
    p.restore(g);
    match q {
        Choice::Biawak(cost, parent) => {
            return crate::approach::pay_biawak(g, site, cost, a, RezCost::Automatic(parent));
        }
        Choice::ObPlutus => return pay_ob(g, site, a.answer == Some(true)),
        Choice::IceCost(caller, fee) => {
            return accept_ice(g, site, caller, fee.filter(|_| a.answer == Some(true)));
        }
        Choice::Bloop(caller, fee) => {
            let target = a.site.ok_or("Missing harmonic payment")?;
            return fund_rez(g, site, fee, RezCost::Derez(caller, target));
        }
        Choice::Liability(caller, fee) => {
            return fund_rez(g, site, fee, RezCost::liability(caller, a)?);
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
            return crate::corp::forfeit_for_rez(
                g,
                a.corp_score.ok_or("Missing Plutus agenda")?,
                crate::corp::AfterForfeit::Plutus(site),
            );
        }
        Choice::Plutus(second) => {
            let i = a.hand.unwrap();
            if let (Some(first), Some(second)) = (p.first, second) {
                crate::identity::reveal(g);
                // The three cards leave HQ together, before Plutus is rezzed.
                g.servers.prompt = Some(p);
                return crate::reactions::hq::trash(g, &[first, second, i], true, |g| {
                    let p = g.servers.prompt.take().ok_or("Missing Plutus rez")?;
                    paid_plutus(g, p.site.ok_or("Missing Plutus site")?)
                });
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
            free_install(g, i, a, false)?;
            if g.phase == Phase::Effect {
                g.phase = Phase::Response;
            }
        }
    }
    Ok(())
}

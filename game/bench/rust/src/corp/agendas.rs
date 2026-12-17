//! Scored-card abilities and choices spanning several copies of the same print.
use super::*;
use crate::{deal::CardId, servers};
use serde_json::{Value, json};

pub(crate) mod dividends;
pub(super) mod order;
pub(crate) mod research;
pub(super) mod search;

#[derive(Debug, Default, Clone)]
pub(crate) struct State {
    pub(crate) lab: Vec<(usize, Option<&'static str>)>,
    // Physical score slots. None is matched but still waiting in the
    // current pass window, Some(serial) has resolved this turn.
    pub(crate) sisyphus: Vec<(usize, Option<u32>)>,
    pub(crate) stegodon: Vec<(usize, u32)>,
    // One counter per scored or stolen Next Big Thing. A spent copy stays
    // in the score area but cannot pay for the ability again.
    charged: Vec<(Side, usize)>,
    // Paid abilities on scored Corp cards. Keep the counter and last-use
    // turn with the individual score slot, including across forfeitures.
    counters: Vec<(usize, u8, Option<u32>)>,
    // Score slots distinguish simultaneous copies. The Corp controls these
    // stolen-active triggers after the Runner's start-of-turn abilities.
    pub(crate) vacheron: Vec<(usize, u8)>,
    pub(crate) countdown: Vec<usize>,
    pub(crate) basalt: Vec<(usize, u8, u32)>,
    pub(super) psi: Option<crate::encounter::psi::Bid>,
    research: Option<research::Search>,
    pub(super) dividends: Vec<(usize, u8)>,
    pub(crate) due: Vec<usize>,
    dividend: Option<dividends::Choice>,
    selected: Vec<usize>,
    recycling: bool,
    runner: Option<usize>,
    queue: Option<order::Queue>,
    question: Option<order::Question>,
    install: Option<Pick>,
    pub(crate) stoke_install: bool,
    search: Option<search::Step>,
    azef: Option<Site>,
    kimberlite: Option<i16>,
    steal: Option<Steal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Steal {
    Order(Option<research::Tucana>),
    Poetri,
    Thule,
    Tucana(research::Tucana),
    Printed,
}

pub(super) fn azef(g: &mut Game, site: Site) -> Result<(), &'static str> {
    // The scoring cost is paid while the agenda is installed. Even a
    // game-winning score waits for a trash-triggered Ob search and rez.
    if g.servers.agenda.is_some() || !roots::installed(g).any(|(s, _)| s != site) {
        return Err("Unavailable Azef scoring cost");
    }
    g.identity.agendas.azef = Some(site);
    offer_agenda(g, g.servers.get(site).unwrap().id);
    Ok(())
}

pub(crate) fn after_azef(g: &mut Game, instance: u32) -> Result<(), &'static str> {
    let site = roots::installed(g)
        .map(|(s, _)| s)
        .find(|&s| g.servers.get(s).unwrap().instance == instance)
        .ok_or("Unsupported Azef replacement during scoring")?;
    paid_score(g, site)
}

#[derive(Debug, Clone, Copy)]
enum Pick {
    Hybrid(Option<usize>),
    Poetri(Option<usize>),
    Top(Option<usize>),
    Powers(Site, Option<(bool, usize)>),
}

pub(crate) fn advance_order(g: &mut Game) -> Option<Result<(), &'static str>> {
    g.identity.agendas.queue.as_ref()?;
    Some(order::next(g))
}

pub(crate) fn next_score_trigger(g: &mut Game) -> Option<Result<(), &'static str>> {
    if !g.servers.power_triggers.is_empty() {
        return Some(roots::rewards::resume(g, Side::Corp));
    }
    advance_order(g)
}

fn steal_prompt(g: &mut Game, id: CardId) {
    g.servers.agenda_turn = Some(g.serial);
    g.run.as_mut().unwrap().stolen_focus = Some(id);
    g.servers.agenda = Some((id, Phase::Access));
    g.phase = Phase::Agenda;
    g.side = Side::Corp;
}

pub(crate) fn order_message(g: &mut Game, id: CardId) {
    // Targets are checked when the ability resolves. In particular, Poétri
    // can supply the first unrezzed ice for Send a Message.
    g.identity.agendas.steal = Some(Steal::Order(None));
    steal_prompt(g, id);
}

pub(crate) fn after_thule(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Runner;
    g.phase = Phase::Access;
    if matches!(g.identity.agendas.steal, Some(Steal::Printed)) {
        let id = g
            .run
            .as_ref()
            .and_then(|r| r.stolen_focus)
            .ok_or("Missing agenda after Thule")?;
        return after_reaction(g, id);
    }
    crate::run::next(g)
}

pub(super) fn after_reaction(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let pending = match g.identity.agendas.steal.take() {
        Some(Steal::Order(_)) => return Err("Unresolved steal trigger order"),
        Some(Steal::Tucana(site)) => {
            research::offer(g, id, Some(site));
            true
        }
        Some(Steal::Poetri) => poetri(g, id),
        Some(Steal::Thule) => return crate::run::breach_cards::thule(g, id),
        Some(Steal::Printed) => super::on_steal(g, id),
        None => false,
    };
    if !pending {
        crate::run::next(g)?;
    }
    Ok(())
}

pub(crate) fn poetri(g: &mut Game, id: CardId) -> bool {
    if !g
        .deal
        .corp
        .hand
        .iter()
        .any(|&id| card(id).kind != Kind::Agenda && servers::can_install(g, id))
    {
        return false;
    }
    g.identity.agendas.install = Some(Pick::Poetri(None));
    steal_prompt(g, id);
    true
}

pub(crate) fn poetri_install(g: &Game) -> bool {
    matches!(g.identity.agendas.install, Some(Pick::Poetri(Some(_))))
}

pub(crate) fn powers(g: &Game) -> bool {
    matches!(g.identity.agendas.install, Some(Pick::Powers(..)))
}

pub(crate) fn hybrid_install(g: &Game) -> bool {
    matches!(g.identity.agendas.install, Some(Pick::Hybrid(Some(_))))
}

impl Pick {
    fn card(self, g: &Game) -> Option<CardId> {
        match self {
            Pick::Hybrid(i) => Some(g.discard[0][i?]),
            Pick::Poetri(i) => Some(g.deal.corp.hand[i?]),
            Pick::Top(i) => Some(g.deal.corp.deck[i?]),
            Pick::Powers(_, i) => {
                let (hq, slot) = i?;
                Some(if hq {
                    g.deal.corp.hand[slot]
                } else {
                    g.discard[0][slot]
                })
            }
        }
    }

    fn choices(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            purpose: Some("install"),
            ..Default::default()
        };
        if let Some(id) = self.card(g) {
            let start = out.len();
            servers::quotes(
                g,
                Action {
                    id: Some(id),
                    ..choice
                },
                out,
            );
            for a in &mut out[start..] {
                a.id = None;
                if matches!(self, Pick::Powers(..)) {
                    a.credit_cost = Some(0);
                }
            }
            return;
        }
        if matches!(self, Pick::Powers(..) | Pick::Top(..)) {
            if matches!(self, Pick::Top(..)) {
                let start = out.len();
                for (i, &id) in g.deal.corp.deck.iter().take(3).enumerate() {
                    if card(id).kind != Kind::Agenda && servers::can_install(g, id) {
                        out.push(Action {
                            kind: "select",
                            id: Some(id),
                            stack_slot: Some(i),
                            deck_position: Some(i + 1),
                            credit_cost: (card(id).kind != Kind::Ice).then_some(0),
                            ..choice
                        });
                    }
                }
                out[start..].sort_by_key(|a| a.id);
            } else {
                for (hq, pile) in [(true, &g.deal.corp.hand), (false, &g.discard[0])] {
                    for (i, &id) in pile.iter().enumerate() {
                        if servers::can_install(g, id) {
                            out.push(Action {
                                kind: "select",
                                id: Some(id),
                                hand: hq.then_some(i),
                                archives: (!hq).then_some(i),
                                credit_cost: Some(0),
                                ..choice
                            });
                        }
                    }
                }
            }
            out.push(Action {
                mode: Some("decline"),
                ..choice
            });
            return;
        }
        let archives = matches!(self, Pick::Hybrid(_));
        let pile = if archives {
            &g.discard[0]
        } else {
            &g.deal.corp.hand
        };
        for (i, &id) in pile.iter().enumerate() {
            if !servers::can_install(g, id)
                || (if archives {
                    g.archives_public[i]
                } else {
                    card(id).kind == Kind::Agenda
                })
            {
                continue;
            }
            out.push(Action {
                kind: "select",
                id: Some(id),
                hand: (!archives).then_some(i),
                archives: archives.then_some(i),
                credit_cost: (card(id).kind != Kind::Ice).then_some(0),
                ..choice
            });
        }
        out.push(Action {
            mode: Some("decline"),
            ..choice
        });
    }

    fn answer(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        if a.mode == Some("decline") {
            return after_install(g);
        }
        let Some(target) = self.card(g) else {
            g.identity.agendas.install = Some(match self {
                Pick::Hybrid(_) => Pick::Hybrid(a.archives),
                Pick::Poetri(_) => Pick::Poetri(a.hand),
                Pick::Top(_) => Pick::Top(a.stack_slot),
                Pick::Powers(site, _) => Pick::Powers(
                    site,
                    Some((a.hand.is_some(), a.hand.or(a.archives).unwrap())),
                ),
            });
            return Ok(());
        };
        let (hand, archives) = match self {
            Pick::Top(_) => (None, None),
            Pick::Powers(_, Some((hq, i))) => (hq.then_some(i), (!hq).then_some(i)),
            Pick::Powers(_, None) => unreachable!(),
            Pick::Poetri(slot) => {
                let run = g.run.as_ref().unwrap();
                if (run.access_server() == "hq" && (run.central > 0 || !run.roots.is_empty()))
                    || (a.server == Some(run.access_server())
                        && card(target).kind != Kind::Ice
                        && !run.roots.is_empty())
                {
                    return Err("Unsupported Poetri replacement during multiaccess");
                }
                let include = a.server == Some(run.access_server())
                    && card(target).kind != Kind::Ice
                    && run.other_root.is_none()
                    && !g.effect.aside_access;
                g.run.as_mut().unwrap().include_root = include;
                (slot, None)
            }
            Pick::Hybrid(slot) => {
                let identity = card(g.identities[0]).id.as_str();
                if (identity == crate::identity::BANGUN && card(target).kind == Kind::Agenda)
                    || (identity == "a_teia_ip_recovery"
                        && card(target).id == "stoke_the_embers"
                        && a.server
                            .is_some_and(|s| s == "new" || s.starts_with("remote")))
                {
                    return Err("Unsupported Hybrid Release install trigger");
                }
                (None, slot)
            }
        };
        // Both The Powers That Be and Hybrid Release can install Stoke
        // from Archives. Preserve the origin across any replacement menu;
        // after placement this slot may already refer to a different card.
        g.identity.agendas.stoke_install =
            archives.is_some() && card(target).id == "stoke_the_embers";
        g.phase = Phase::Effect;
        servers::install(
            g,
            Action {
                id: Some(target),
                stack_slot: if let Pick::Top(i) = self { i } else { None },
                hand,
                archives,
                ..a
            },
        )?;
        after_install(g)
    }
}

pub(crate) fn after_install(g: &mut Game) -> Result<(), &'static str> {
    if g.identity.agendas.dividend.is_some() {
        return dividends::finish(g);
    }
    if g.identity.agendas.research.is_some() {
        return research::after_install(g);
    }
    if g.phase == Phase::Replace
        || (poetri_install(g)
            && g.phase == Phase::RootChoice
            && g.servers.prompt.is_some_and(|p| p.agenda_install()))
    {
        return Ok(());
    }
    // The inclusion decision interrupts Poétri before install reactions
    // and before any remaining steal trigger (e.g. Send a Message).
    if poetri_install(g) && g.run.as_ref().is_some_and(|r| r.include_root) {
        g.side = Side::Runner;
        g.phase = Phase::AccessChoice;
        return Ok(());
    }
    // The Archives copy has already moved. Leave the score queue suspended
    // through A Teia's offer and any replacement on the second install.
    if hybrid_install(g) && card(g.identities[0]).id == "a_teia_ip_recovery" {
        if crate::rig::resources::waits(g) {
            return Err("Unsupported Shelter during A Teia Hybrid Release");
        }
        if g.phase == Phase::Teia {
            return Ok(());
        }
    }
    if !matches!(g.phase, Phase::Effect | Phase::Agenda | Phase::Response) {
        return Err("Unsupported nested agenda install trigger");
    }
    if g.identity.agendas.stoke_install {
        let site = roots::installed(g)
            .find(|&(site, id)| {
                card(id).id == "stoke_the_embers"
                    && g.servers.get(site).unwrap().instance == g.servers.installed_count
            })
            .map(|(site, _)| site)
            .ok_or("Missing newly installed Stoke the Embers")?;
        g.identity.top = Some(crate::identity::top::Stage::Reveal(site));
        g.phase = Phase::Identity;
        return Ok(());
    }
    // Preserve both the agenda and the unresolved score queue. The first
    // root installation interrupts The Powers That Be before the next
    // score trigger, even when the Runner declines Shelter.
    if powers(g) && crate::rig::resources::waits(g) {
        g.phase = Phase::Response;
        return Ok(());
    }
    let (id, resume) = g
        .servers
        .agenda
        .take()
        .ok_or("Missing installation origin")?;
    g.phase = resume;
    match g
        .identity
        .agendas
        .install
        .take()
        .ok_or("Missing installation choice")?
    {
        Pick::Hybrid(_) | Pick::Top(_) | Pick::Powers(..) => crate::identity::after_score(g),
        Pick::Poetri(_) => {
            g.side = Side::Runner;
            after_reaction(g, id)
        }
    }
}

pub(crate) fn charge(g: &mut Game, side: Side) {
    let i = g.scored[side as usize].len() - 1;
    g.identity.agendas.charged.push((side, i));
}

pub(crate) fn load_counters(g: &mut Game, count: u8) {
    let slot = g.scored[0].len() - 1;
    g.identity.agendas.counters.push((slot, count, None));
}

pub(crate) fn can_spend(g: &Game, slot: usize) -> bool {
    g.identity
        .agendas
        .counters
        .iter()
        .any(|&(i, n, used)| i == slot && n > 0 && used != Some(g.serial))
}

pub(crate) fn spend(g: &mut Game, slot: usize) -> Result<u8, &'static str> {
    let (_, n, used) = g
        .identity
        .agendas
        .counters
        .iter_mut()
        .find(|(i, n, used)| *i == slot && *n > 0 && *used != Some(g.serial))
        .ok_or("Unavailable agenda counter")?;
    // Project Yagi-Uda and Lotus Haze can spend additional counters in the same paid window.
    *used = (!matches!(
        card(g.scored[0][slot]).id.as_str(),
        "project_yagi_uda" | "lotus_haze"
    ))
    .then_some(g.serial);
    *n -= 1;
    Ok(*n)
}

pub(crate) fn removed(g: &mut Game, side: Side, i: usize) {
    if side == Side::Corp {
        g.reactions.score_removed(i);
        g.identity.agendas.counters.retain_mut(|(slot, _, _)| {
            if *slot == i {
                return false;
            }
            *slot -= usize::from(*slot > i);
            true
        });
        g.identity.agendas.lab.retain_mut(|(slot, _)| {
            if *slot == i {
                return false;
            }
            *slot -= usize::from(*slot > i);
            true
        });
        g.identity.agendas.sisyphus.retain_mut(|(slot, _)| {
            if *slot == i {
                return false;
            }
            *slot -= usize::from(*slot > i);
            true
        });
        g.identity.agendas.stegodon.retain_mut(|(slot, _)| {
            if *slot == i {
                return false;
            }
            *slot -= usize::from(*slot > i);
            true
        });
        g.identity.agendas.dividends.retain_mut(|(slot, _)| {
            if *slot == i {
                return false;
            }
            if *slot > i {
                *slot -= 1;
            }
            true
        });
        g.identity.agendas.basalt.retain_mut(|(slot, _, _)| {
            if *slot == i {
                return false;
            }
            if *slot > i {
                *slot -= 1;
            }
            true
        });
    }
    if side == Side::Runner {
        g.identity.agendas.vacheron.retain_mut(|(slot, _)| {
            if *slot == i {
                return false;
            }
            if *slot > i {
                *slot -= 1;
            }
            true
        });
    }
    g.identity.agendas.charged.retain_mut(|(s, k)| {
        if *s == side {
            if *k == i {
                return false;
            }
            if *k > i {
                *k -= 1;
            }
        }
        true
    });
}

pub(super) fn abilities(g: &Game, out: &mut Vec<Action>) {
    for side in [Side::Corp, Side::Runner] {
        for (i, &id) in g.scored[side as usize].iter().enumerate() {
            if g.identity.agendas.charged.contains(&(side, i))
                || (!side.is_corp() && g.tags > 0 && card(id).id == "oracle_thinktank")
            {
                out.push(Action {
                    kind: "ability",
                    id: Some(id),
                    corp_score: side.is_corp().then_some(i),
                    runner_score: (!side.is_corp()).then_some(i),
                    ..Default::default()
                });
            }
        }
    }
}

pub(super) fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut options = Vec::new();
    abilities(g, &mut options);
    if g.side != Side::Corp || g.phase != Phase::Action || g.clicks[0] == 0 || !options.contains(&a)
    {
        return Err("Invalid Next Big Thing use");
    }
    let key = if let Some(i) = a.corp_score {
        (Side::Corp, i)
    } else {
        (Side::Runner, a.runner_score.unwrap())
    };
    g.identity.agendas.charged.retain(|k| *k != key);
    g.clicks[0] -= 1;
    if g.deal.draw(true, 4).is_err() {
        g.winner = Some(Side::Runner);
        g.reason = Some("exhaustion");
        g.phase = Phase::Finished;
    } else {
        g.phase = Phase::Response;
        offer_agenda(g, a.id.unwrap());
    }
    Ok(())
}

pub(crate) fn focus(g: &Game) -> Value {
    if crate::identity::hq_trash::ordering(g)
        || matches!(g.identity.agendas.steal, Some(Steal::Order(_)))
    {
        return Value::Null;
    }
    if let Some(s) = g.identity.agendas.dividend {
        return s.focus(g);
    }
    if let Some(s) = g.identity.agendas.research {
        return s.focus(g);
    }
    if let Some(bid @ crate::encounter::psi::Bid::Funding(..)) = g.identity.agendas.psi {
        return bid.focus(g);
    }
    if let Some(site) = g.identity.agendas.azef {
        return g
            .servers
            .get(site)
            .unwrap()
            .projection(true, Some(Side::Corp));
    }
    if g.servers.rez_offer.is_some() {
        return crate::approach::rez_focus(g);
    }
    if let Some(q) = g.identity.agendas.question {
        return q.focus(g);
    }
    if let Some(face) = search::focus(g) {
        return face;
    }
    if let Some(pick) = g.identity.agendas.install {
        if let Some(id) = pick.card(g) {
            let mut face = json!({"id":card(id).id});
            if matches!(pick, Pick::Hybrid(_))
                || matches!(pick,Pick::Powers(_,Some((false,i))) if !g.archives_public[i])
            {
                face["facedown"] = json!(true);
            }
            if let Some(n) = servers::requirement(g, id) {
                face["advancement"] = json!(n);
            }
            return face;
        }
        if let Pick::Powers(site, _) = pick {
            return g
                .servers
                .get(site)
                .unwrap()
                .projection(true, Some(Side::Corp));
        }
        if matches!(pick, Pick::Poetri(_) | Pick::Top(_)) {
            return json!({"id":card(g.identities[0]).id});
        }
    }
    if let Some(i) = g.identity.agendas.runner {
        return g.rig.projection()[i].take();
    }
    let mut face = g.servers.agenda_focus();
    if g.servers
        .agenda_id()
        .is_some_and(|id| card(id).id == "next_big_thing")
    {
        face["counters"] = json!({"agenda":0});
    }
    face
}

pub(super) fn serum(g: &mut Game, id: CardId) {
    g.identity.agendas.recycling = g.deal.corp.hand.is_empty();
    if !g.identity.agendas.recycling || !g.discard[0].is_empty() {
        offer_agenda(g, id);
    } else {
        shuffle(g);
        g.identity.agendas.recycling = false;
    }
}

fn shuffle(g: &mut Game) {
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
}

pub(super) fn hybrid_target(g: &mut Game) -> bool {
    let available = g.discard[0]
        .iter()
        .enumerate()
        .any(|(i, &id)| !g.archives_public[i] && servers::can_install(g, id));
    if available {
        g.identity.agendas.install = Some(Pick::Hybrid(None));
    }
    available
}

fn rezzed(g: &Game) -> impl Iterator<Item = (Site, CardId)> + '_ {
    g.servers.iter().flat_map(|s| {
        [(true, &s.ice), (false, &s.root)]
            .into_iter()
            .flat_map(move |(ice, row)| {
                row.iter()
                    .enumerate()
                    .filter(|(_, p)| p.rezzed)
                    .map(move |(i, p)| ((s.id, ice, i), p.id))
            })
    })
}

pub(super) fn derez_target(g: &Game) -> bool {
    rezzed(g).next().is_some()
}

fn facedown(g: &Game) -> impl Iterator<Item = Site> + '_ {
    g.servers.iter().flat_map(|s| {
        [(true, &s.ice), (false, &s.root)]
            .into_iter()
            .flat_map(move |(ice, row)| {
                row.iter()
                    .enumerate()
                    .filter(|(_, p)| !p.rezzed && !p.faceup())
                    .map(move |(i, _)| (s.id, ice, i))
            })
    })
}

/// Resolve the chosen console only. Keep the stolen card's identity across
/// its optional install or return-to-HQ prompt, never the card's old slot.
pub(crate) fn runner_offer(g: &mut Game, i: usize) -> Result<(), &'static str> {
    let agenda = g
        .run
        .as_ref()
        .and_then(|r| r.stolen_focus)
        .ok_or("Missing stolen agenda")?;
    console(g, i, agenda, Phase::Access)
}

pub(crate) fn runner_score_offer(g: &mut Game, i: usize) -> Result<(), &'static str> {
    let agenda = *g.scored[0].last().ok_or("Missing scored agenda")?;
    console(g, i, agenda, Phase::Trigger)
}

fn console(g: &mut Game, i: usize, agenda: CardId, resume: Phase) -> Result<(), &'static str> {
    let source = g.rig.pieces[i].id;
    let prompt = match card(source).id.as_str() {
        "pantograph" => crate::rig::offers::pantograph(g, source),
        "hermes" => facedown(g).next().is_some(),
        _ => return Err("Invalid steal console"),
    };
    if !prompt {
        return Ok(());
    }
    g.identity.agendas.runner = Some(i);
    g.servers.agenda = Some((agenda, resume));
    g.phase = Phase::Agenda;
    g.side = Side::Runner;
    Ok(())
}

pub(crate) fn resume_steal(g: &mut Game) -> Result<(), &'static str> {
    g.servers.agenda.take().ok_or("Missing stolen agenda")?;
    g.identity.agendas.runner = None;
    g.phase = Phase::Trigger;
    crate::rig::resume_triggers(g)
}

fn hermes(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut menu = Vec::new();
    agenda_options(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid Hermes target");
    }
    let (server, ice, i) = a.site.unwrap();
    let old = if ice {
        crate::rig::hosts::edit_ice(g, server, &[i], None);
        let sites = &mut g.servers.sites;
        let index = sites.iter().position(|s| s.id == server).unwrap();
        let s = &mut sites[index];
        let p = s.ice.remove(i);
        if index >= 3 && s.root.is_empty() && s.ice.is_empty() {
            sites.remove(index);
        }
        p
    } else {
        if let Some(r) = g.run.as_mut()
            && server == r.access_server()
        {
            // The visible access snapshot stays fixed during the current
            // steal. Recount the remaining cards in run::next.
            r.roots.retain_mut(|k| {
                if *k == i {
                    return false;
                }
                if *k > i {
                    *k -= 1;
                }
                true
            });
        }
        g.servers.remove_root((server, false, i), true)
    };
    g.bad_pub += old.extra.hosted_bad_pub;
    let slot = g.deal.corp.hand.len();
    if let Some(r) = &mut g.run {
        r.add_hidden_hq(slot..slot + 1);
    }
    g.deal.corp.hand.push(old.id);
    resume_steal(g)
}

pub(super) fn handles(g: &Game, name: &str) -> bool {
    g.identity.agendas.install.is_some()
        || matches!(g.identity.agendas.steal, Some(Steal::Order(_)))
        || g.identity.agendas.psi.is_some()
        || g.identity.agendas.research.is_some()
        || g.identity.agendas.dividend.is_some()
        || g.identity.agendas.azef.is_some()
        || name == "stoke_the_embers"
        || g.identity.agendas.search.is_some()
        || g.identity.agendas.question.is_some()
        || matches!(
            name,
            "next_big_thing"
                | "longevity_serum"
                | "elivagar_bifurcation"
                | "hybrid_release"
                | "kimberlite_field"
        )
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) -> bool {
    if crate::identity::hq_trash::ordering(g) {
        out.extend(crate::identity::hq_trash::choices(g));
        return true;
    }
    if let Some(Steal::Order(site)) = g.identity.agendas.steal {
        let order = Action {
            kind: "choice",
            purpose: Some("order"),
            trigger: Some("steal"),
            ..Default::default()
        };
        out.push(Action {
            id: g.servers.agenda_id(),
            runner_score: Some(g.scored[1].len() - 1),
            ..order
        });
        out.push(Action {
            id: Some(site.map_or(g.identities[0], |s| s.piece(g).id)),
            site: site.and_then(research::Tucana::site),
            archives: match site {
                Some(research::Tucana::Trashed(i)) => {
                    Some(g.run.as_ref().unwrap().removed_tucana[i].archive)
                }
                _ => None,
            },
            ..order
        });
        return true;
    }
    if let Some(s) = g.identity.agendas.dividend {
        s.options(g, out);
        return true;
    }
    if let Some(s) = g.identity.agendas.research {
        s.options(g, out);
        return true;
    }
    if let Some(bid) = g.identity.agendas.psi {
        bid.options(g, out);
        return true;
    }
    if let Some(i) = g.identity.agendas.runner {
        if card(g.rig.pieces[i].id).id == "pantograph" {
            crate::rig::choices(g, out);
        } else {
            // A location is public. The hidden print is not a legal-action feature.
            out.extend(facedown(g).map(|site| Action {
                kind: "select",
                site: Some(site),
                ..Default::default()
            }));
        }
        return true;
    }
    if let Some(q) = g.identity.agendas.question {
        q.options(g, out);
        return true;
    }
    if let Some(pick) = g.identity.agendas.install {
        pick.choices(g, out);
        return true;
    }
    if let Some(step) = g.identity.agendas.search {
        step.choices(g, out);
        return true;
    }
    if g.identity.agendas.azef.is_some() || name == "stoke_the_embers" {
        let cost = g.identity.agendas.azef;
        let choose = Action {
            kind: "select",
            purpose: Some(if cost.is_some() { "trash" } else { "advance" }),
            ..Default::default()
        };
        for (site, id) in roots::installed(g) {
            if Some(site) != cost {
                out.push(Action {
                    site: Some(site),
                    id: Some(id),
                    ..choose
                });
            }
        }
        if cost.is_none() {
            out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
                rig: Some(i),
                id: Some(p.id),
                ..choose
            }));
        }
        return true;
    }
    if !handles(g, name) {
        return false;
    }
    if name == "kimberlite_field" {
        let pick = Action {
            kind: "select",
            purpose: Some("trash"),
            ..Default::default()
        };
        if let Some(max) = g.identity.agendas.kimberlite {
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if card(p.id).cost.is_some_and(|n| n <= max) {
                    out.push(Action {
                        id: Some(p.id),
                        rig: Some(i),
                        ..pick
                    });
                }
            }
        } else {
            out.extend(rezzed(g).map(|(site, id)| Action {
                site: Some(site),
                id: Some(id),
                ..pick
            }));
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..pick
            });
        }
        return true;
    }
    if name == "elivagar_bifurcation" {
        out.extend(rezzed(g).map(|(site, id)| Action {
            kind: "select",
            site: Some(site),
            id: Some(id),
            ..Default::default()
        }));
        out.push(decline_rez());
        return true;
    }
    let archives = name == "longevity_serum" && g.identity.agendas.recycling;
    let purpose = Some(if archives || name == "next_big_thing" {
        "recycle"
    } else {
        "trash"
    });
    let pile = if archives {
        &g.discard[0]
    } else {
        &g.deal.corp.hand
    };
    for (i, &id) in pile.iter().enumerate() {
        if !g.identity.agendas.selected.contains(&i) {
            out.push(Action {
                kind: "select",
                purpose,
                id: Some(id),
                hand: (!archives).then_some(i),
                archives: archives.then_some(i),
                ..Default::default()
            });
        }
    }
    out.push(Action {
        purpose,
        ..decline_rez()
    });
    true
}

// Trash reactions (including Ob's optional replacement search) complete
// before choosing a Runner card. Price the original copy, not its successor.
pub(crate) fn after_kimberlite(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let max = card(id).cost.unwrap_or_default();
    if g.rig
        .pieces
        .iter()
        .any(|p| card(p.id).cost.is_some_and(|n| n <= max))
    {
        g.identity.agendas.kimberlite = Some(max);
        return Ok(());
    }
    super::finish_agenda(g)
}

pub(super) fn resolve(
    g: &mut Game,
    a: Action,
    id: CardId,
    resume: Phase,
) -> Result<(), &'static str> {
    let name = card(id).id.as_str();
    if crate::identity::hq_trash::ordering(g) {
        return crate::identity::hq_trash::choose(g, a);
    }
    if let Some(Steal::Order(site)) = g.identity.agendas.steal {
        let mut menu = Vec::new();
        options(g, name, &mut menu);
        if !menu.contains(&a) {
            return Err("Invalid steal trigger order");
        }
        g.servers.agenda = None;
        g.side = Side::Runner;
        g.phase = resume;
        let pending = if a.runner_score.is_some() {
            g.identity.agendas.steal = Some(match site {
                Some(t) => Steal::Tucana(t),
                None if crate::identity::corp(g) == "thule_subsea_safety_below" => Steal::Thule,
                None => Steal::Poetri,
            });
            super::on_steal(g, id)
        } else {
            g.identity.agendas.steal = Some(Steal::Printed);
            if let Some(site) = site {
                research::offer(g, id, Some(site));
                true
            } else if crate::identity::corp(g) == "thule_subsea_safety_below" {
                return crate::run::breach_cards::thule(g, id);
            } else {
                poetri(g, id)
            }
        };
        return if pending {
            Ok(())
        } else {
            after_reaction(g, id)
        };
    }
    if let Some(i) = g.identity.agendas.runner {
        return if card(g.rig.pieces[i].id).id == "pantograph" {
            crate::rig::resolve(g, a)
        } else {
            hermes(g, a)
        };
    }
    let mut choices = Vec::new();
    options(g, name, &mut choices);
    if !choices.contains(&a) {
        return Err("Invalid agenda selection");
    }
    if let Some(s) = g.identity.agendas.dividend {
        return s.answer(g, a);
    }
    if let Some(s) = g.identity.agendas.research {
        return s.answer(g, a);
    }
    if let Some(mut bid) = g.identity.agendas.psi.take() {
        if let Some(different) = bid.commit(g, a)? {
            g.phase = resume;
            g.side = Side::Corp;
            g.servers.agenda = None;
            if !crate::encounter::take(
                g,
                1,
                different,
                Side::Corp,
                crate::encounter::Resume::Score(resume),
            )? {
                return crate::identity::after_score(g);
            }
        } else {
            g.identity.agendas.psi = Some(bid);
            g.side = Side::Runner;
        }
        return Ok(());
    }
    if let Some(q) = g.identity.agendas.question.take() {
        return q.answer(g, a, choices.iter().position(|x| *x == a).unwrap(), resume);
    }
    if let Some(pick) = g.identity.agendas.install {
        return pick.answer(g, a);
    }
    if let Some(step) = g.identity.agendas.search.take() {
        return step.resolve(g, a, resume);
    }
    if let Some(site) = g.identity.agendas.azef.take() {
        g.servers.agenda = None;
        g.phase = resume;
        let instance = g.servers.get(site).unwrap().instance;
        let (old, yakov) = roots::trash_for_ob(g, a.site.unwrap());
        if old.rezzed && crate::identity::ob::pause_azef(g, old.id, instance, yakov) {
            return Ok(());
        }
        if yakov.is_some() {
            g.credits[0] += 2;
        }
        return after_azef(g, instance);
    }
    if name == "stoke_the_embers" {
        let count = if let Some(site) = a.site {
            &mut g.servers.get_mut(site).unwrap().advancement
        } else {
            &mut g.rig.pieces[a.rig.unwrap()].advancement
        };
        *count = count
            .checked_add(1)
            .ok_or("Too many advancement counters")?;
        g.phase = resume;
        g.servers.agenda = None;
        super::income(g, 3);
        if g.phase == Phase::Agenda {
            return Ok(());
        }
        return crate::identity::after_score(g);
    }
    if name == "kimberlite_field" {
        if let Some(site) = a.site {
            let old = roots::trash_installed(g, site);
            if crate::identity::ob::pause_kimberlite(g, old.id) {
                return Ok(());
            }
            return after_kimberlite(g, old.id);
        } else if let Some(i) = a.rig {
            g.identity.agendas.kimberlite = None;
            crate::rig::lose_to_corp(g, i);
        }
    } else if name == "elivagar_bifurcation" {
        if let Some(site) = a.site {
            let p = g.servers.get_mut(site).unwrap();
            p.derez();
            p.seen = true;
            crate::rig::hosts::saci(g, site);
        }
    } else {
        let archives = name == "longevity_serum" && g.identity.agendas.recycling;
        if let Some(i) = a.hand.or(a.archives) {
            g.identity.agendas.selected.push(i);
            let limit = if archives {
                g.discard[0].len().min(3)
            } else {
                g.deal.corp.hand.len()
            };
            if g.identity.agendas.selected.len() < limit {
                return Ok(());
            }
        }
        let trash = name == "longevity_serum" && !archives;
        let picks = std::mem::take(&mut g.identity.agendas.selected);
        let start = g.discard[0].len();
        for (j, &original) in picks.iter().enumerate() {
            let i = original - picks[..j].iter().filter(|&&k| k < original).count();
            let target = if archives {
                g.reactions.remove_archive(&mut g.archives_public, i);
                g.discard[0].remove(i)
            } else {
                g.deal.corp.hand.remove(i)
            };
            if trash {
                g.archive(target, false);
            } else {
                g.deal.corp.deck.insert(0, target);
            }
        }
        if trash && !g.discard[0].is_empty() {
            crate::identity::hq_trash::collect(g, start)?;
            g.identity.agendas.recycling = true;
            return Ok(());
        }
        shuffle(g);
        g.identity.agendas.recycling = false;
    }
    g.servers.agenda = None;
    g.phase = resume;
    if name == "next_big_thing" {
        Ok(())
    } else {
        crate::identity::after_score(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn choose(g: &mut Game, predicate: impl Fn(&Action) -> bool) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        g.apply(menu.into_iter().find(predicate).unwrap()).unwrap();
    }

    #[test]
    fn hybrid_resumes_scoring_after_teia_declines_installs_or_replaces_ice() {
        let mut g = crate::menu::test_game(
            Side::Corp,
            &["tithe", "hybrid_release", "offworld_office", "palisade"],
            3,
            10,
        );
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        for _ in 0..2 {
            choose(&mut g, |a| a.kind == "continue");
        }
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        g.serial += 2;
        g.servers.sites[4].root[0].advancement = 2;
        let regenesis = id("regenesis").unwrap();
        g.archive(regenesis, false);
        let budget = (g.clicks[0], g.credits[0]);
        choose(&mut g, |a| a.kind == "score");
        choose(&mut g, |a| a.archives == Some(0));
        let mut empty = g.clone();
        empty.deal.corp.hand.clear();
        choose(&mut empty, |a| a.server == Some("new"));
        choose(&mut g, |a| a.server == Some("new"));
        assert_eq!(g.phase, Phase::Teia);
        assert!(hybrid_install(&g));
        assert!(g.discard[0].is_empty());
        let mut decline = g.clone();
        choose(&mut decline, |a| a.mode == Some("decline"));
        let mut agenda = g.clone();
        choose(&mut agenda, |a| {
            a.hand == Some(0) && a.fixed_server == Some("remote1")
        });
        let original = ("remote3", false, 0);
        let bonus = ("remote1", false, 0);
        assert_eq!(
            agenda.servers.get(bonus).unwrap().id,
            id("offworld_office").unwrap()
        );
        assert!(agenda.servers.teia_no_score(bonus, agenda.serial));
        choose(&mut g, |a| {
            a.hand == Some(1) && a.fixed_server == Some("remote1")
        });
        assert_eq!(g.phase, Phase::Replace);
        assert!(hybrid_install(&g));
        choose(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.servers.sites[3].ice.len(), 2);
        for done in [empty, decline, agenda, g] {
            assert!(!hybrid_install(&done));
            assert!(done.servers.agenda_id().is_none());
            assert_eq!(done.phase, Phase::Response);
            assert_eq!((done.clicks[0], done.credits[0]), budget);
            assert_eq!(done.scored[0], [id("hybrid_release").unwrap()]);
            assert_eq!(done.servers.get(original).unwrap().id, regenesis);
            assert!(!done.servers.teia_no_score(original, done.serial));
        }
    }

    #[test]
    fn azef_orders_yakov_and_ob_before_a_winning_score() {
        let yakov = "yakov_erikovich_avdakov";
        let mut g = crate::menu::test_game(Side::Corp, &[yakov, "azef_protocol"], 3, 14);
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        for _ in 0..2 {
            choose(&mut g, |a| a.kind == "continue");
        }
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.get_mut(("hq", false, 0)).unwrap().rezzed = true;
        g.servers.sites[3].root[0].advancement = 3;
        g.points[0] = 5;
        let hedge = id("hedge_fund").unwrap();
        let tithe = id("tithe").unwrap();
        g.archive(hedge, false);
        g.deal.corp.deck = vec![tithe, hedge];
        let before = g.credits[0];
        choose(&mut g, |a| a.kind == "score");
        let mut used = g.clone();
        used.identity.corp_used = Some(used.serial);
        choose(&mut used, |a| a.kind == "select");
        assert_eq!((used.reason, used.credits[0]), (Some("points"), before + 2));

        choose(&mut g, |a| a.kind == "select");
        assert_eq!((g.points[0], g.credits[0]), (5, before));
        let mut order = Vec::new();
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        assert!(
            order
                .iter()
                .all(|a| a.purpose == Some("order") && a.trigger == Some("trash"))
        );
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!((order[1].id, order[1].archives), (id(yakov).ok(), Some(1)));
        for (first, action) in order.into_iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            let interim = before + if first == 1 { 2 } else { 0 };
            assert_eq!((branch.credits[0], branch.points[0]), (interim, 5));
            let mut decline = branch.clone();
            choose(&mut decline, |a| a.answer == Some(false));
            assert_eq!(decline.reason, Some("points"));
            assert_eq!(decline.credits[0], before + 2);
            choose(&mut branch, |a| a.answer == Some(true));
            choose(&mut branch, |a| a.id == Some(tithe));
            assert_eq!((branch.credits[0], branch.points[0]), (interim, 5));
            choose(&mut branch, |a| a.server == Some("hq"));
            assert!(branch.servers.get(("hq", true, 0)).unwrap().rezzed);
            assert_eq!(branch.reason, Some("points"));
            assert_eq!((branch.credits[0], branch.points[0]), (before + 2, 7));
        }
    }

    #[test]
    fn powers_reveals_only_the_archives_copy_before_resuming_the_score() {
        let mut g = crate::menu::test_game(
            Side::Corp,
            &["the_powers_that_be", "offworld_office", "stoke_the_embers"],
            3,
            10,
        );
        let stoke = id("stoke_the_embers").unwrap();
        g.archive(stoke, true);
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        for _ in 0..2 {
            choose(&mut g, |a| a.kind == "continue");
        }
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        g.servers.sites[3].root[0].rezzed = true;
        g.servers.sites[4].root[0].advancement = 4;
        choose(&mut g, |a| a.kind == "score");
        choose(&mut g, |a| a.id == id("the_powers_that_be").ok());
        let target = ("remote3", false, 0);
        let mut hq = g.clone();
        choose(&mut hq, |a| a.hand == Some(0));
        choose(&mut hq, |a| a.server == Some("new"));
        assert_eq!(hq.discard[0], [stoke]);
        assert_eq!((hq.phase, hq.credits[0]), (Phase::Response, 17));
        assert!(!hq.servers.get(target).unwrap().seen);

        choose(&mut g, |a| a.archives == Some(0));
        choose(&mut g, |a| a.server == Some("new"));
        assert_eq!(g.deal.corp.hand, [stoke]);
        assert!(g.discard[0].is_empty() && g.archives_public.is_empty());
        assert_eq!((g.phase, g.credits[0]), (Phase::Identity, 10));
        assert!(!g.servers.get(target).unwrap().seen);
        for reveal in [false, true] {
            let mut branch = g.clone();
            choose(&mut branch, |a| a.answer == Some(reveal));
            if reveal {
                assert_eq!(branch.credits[0], 10);
                choose(&mut branch, |a| a.site == Some(target));
            }
            let installed = branch.servers.get(target).unwrap();
            assert_eq!(installed.seen, reveal);
            assert_eq!(installed.advancement, u8::from(reveal));
            assert_eq!(branch.credits[0], if reveal { 19 } else { 17 });
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
            assert!(branch.servers.agenda_id().is_none());
            assert!(!powers(&branch));
        }
    }
}

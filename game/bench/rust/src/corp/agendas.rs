//! Scored-card abilities and choices spanning several copies of the same print.
use super::*;
use crate::{deal::CardId, servers};
use serde_json::{Value, json};

pub(super) mod search;

#[derive(Debug, Default, Clone)]
pub(crate) struct State {
    // One counter per scored or stolen Next Big Thing. A spent copy stays
    // in the score area but cannot pay for the ability again.
    charged: Vec<(Side, usize)>,
    selected: Vec<usize>,
    recycling: bool,
    runner: Option<usize>,
    phat: Option<Order>,
    install: Option<Pick>,
    search: Option<search::Step>,
    azef: Option<Site>,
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
enum Order {
    Choose(Site),
    ThenPhat,
    ThenAgenda(CardId),
}

#[derive(Debug, Clone, Copy)]
enum Pick {
    Hybrid(Option<usize>),
    Poetri(Option<usize>),
}

pub(super) fn order_phat(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let site = {
        let mut sources =
            roots::sources(g).filter(|(_, p)| card(p.id).id == "phat_gioan_baotixita");
        let site = sources.next().ok_or("Missing Phat")?.0;
        if sources.next().is_some() {
            return Err("Unsupported simultaneous Phat triggers");
        }
        site
    };
    g.identity.agendas.phat = Some(Order::Choose(site));
    offer_agenda(g, id);
    Ok(())
}

pub(crate) fn next_score_trigger(g: &mut Game) -> Option<Result<(), &'static str>> {
    if !g.servers.power_triggers.is_empty() {
        return Some(roots::rewards::resume(g, Side::Corp));
    }
    match g.identity.agendas.phat.take()? {
        Order::Choose(_) => Some(Err("Missing score trigger order")),
        Order::ThenPhat => Some(roots::phat(g, None, 0)),
        Order::ThenAgenda(id) => Some(resolve_scored(g, id, true)),
    }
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
    g.servers.agenda_turn = Some(g.serial);
    g.run.as_mut().unwrap().stolen_focus = Some(id);
    g.identity.agendas.install = Some(Pick::Poetri(None));
    g.phase = Phase::Access;
    offer_agenda(g, id)
}

impl Pick {
    fn card(self, g: &Game) -> Option<CardId> {
        match self {
            Pick::Hybrid(i) => Some(g.discard[0][i?]),
            Pick::Poetri(i) => Some(g.deal.corp.hand[i?]),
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
            }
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
            });
            return Ok(());
        };
        let (hand, archives) = match self {
            Pick::Poetri(slot) => {
                let run = g.run.as_ref().unwrap();
                if (run.server == "hq" && (run.central > 0 || !run.roots.is_empty()))
                    || (a.server == Some(run.server)
                        && card(target).kind != Kind::Ice
                        && !run.roots.is_empty())
                {
                    return Err("Unsupported Poetri replacement during multiaccess");
                }
                (slot, None)
            }
            Pick::Hybrid(slot) => {
                let identity = card(g.identities[0]).id.as_str();
                if (identity == crate::identity::BANGUN && card(target).kind == Kind::Agenda)
                    || (identity == "a_teia_ip_recovery"
                        && a.server
                            .is_some_and(|s| s == "new" || s.starts_with("remote")))
                {
                    return Err("Unsupported Hybrid Release install trigger");
                }
                (None, slot)
            }
        };
        g.phase = Phase::Effect;
        servers::install(
            g,
            Action {
                id: Some(target),
                hand,
                archives,
                ..a
            },
        )?;
        after_install(g)
    }
}

pub(crate) fn after_install(g: &mut Game) -> Result<(), &'static str> {
    if g.phase == Phase::Replace {
        return Ok(());
    }
    if !matches!(g.phase, Phase::Effect | Phase::Agenda | Phase::Response) {
        return Err("Unsupported nested agenda install trigger");
    }
    let (_, resume) = g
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
        Pick::Hybrid(_) => crate::identity::after_score(g),
        Pick::Poetri(_) => {
            g.side = Side::Runner;
            crate::run::next(g)
        }
    }
}

pub(crate) fn charge(g: &mut Game, side: Side) {
    let i = g.scored[side as usize].len() - 1;
    g.identity.agendas.charged.push((side, i));
}

pub(super) fn removed(g: &mut Game, side: Side, i: usize) {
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
    if matches!(g.identity.agendas.phat, Some(Order::Choose(_))) {
        return Value::Null;
    }
    if let Some(face) = search::focus(g) {
        return face;
    }
    if let Some(pick) = g.identity.agendas.install {
        if let Some(id) = pick.card(g) {
            let mut face = json!({"id":card(id).id});
            if matches!(pick, Pick::Hybrid(_)) {
                face["facedown"] = json!(true);
            }
            if let Some(n) = servers::requirement(g, id) {
                face["advancement"] = json!(n);
            }
            return face;
        }
        if matches!(pick, Pick::Poetri(_)) {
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
    g.servers.agenda = Some((agenda, Phase::Access));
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
    let r = g.run.as_mut().unwrap();
    if r.server == "hq" && r.central > 0 {
        return Err("Unsupported Hermes HQ multiaccess");
    }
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
        if server == r.server {
            if r.roots.contains(&i) {
                r.total -= 1;
            }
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
    g.run.as_mut().unwrap().add_hidden_hq(slot..slot + 1);
    g.deal.corp.hand.push(old.id);
    resume_steal(g)
}

pub(super) fn handles(g: &Game, name: &str) -> bool {
    g.identity.agendas.install.is_some()
        || g.identity.agendas.azef.is_some()
        || name == "stoke_the_embers"
        || g.identity.agendas.search.is_some()
        || matches!(g.identity.agendas.phat, Some(Order::Choose(_)))
        || matches!(
            name,
            "next_big_thing" | "longevity_serum" | "elivagar_bifurcation" | "hybrid_release"
        )
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) -> bool {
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
    if let Some(Order::Choose(site)) = g.identity.agendas.phat {
        let order = Action {
            kind: "choice",
            trigger: Some("score"),
            purpose: Some("order"),
            ..Default::default()
        };
        out.push(Action {
            id: g.servers.agenda_id(),
            corp_score: Some(g.scored[0].len() - 1),
            ..order
        });
        out.push(Action {
            id: Some(g.servers.get(site).unwrap().id),
            site: Some(site),
            ..order
        });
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

pub(super) fn resolve(
    g: &mut Game,
    a: Action,
    id: CardId,
    resume: Phase,
) -> Result<(), &'static str> {
    let name = card(id).id.as_str();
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
    if let Some(Order::Choose(_)) = g.identity.agendas.phat {
        g.phase = resume;
        g.servers.agenda = None;
        if a.site.is_some() {
            g.identity.agendas.phat = Some(Order::ThenAgenda(id));
            return roots::phat(g, None, 0);
        }
        g.identity.agendas.phat = Some(Order::ThenPhat);
        return resolve_scored(g, id, true);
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
        let target = a.site.unwrap();
        if target.1 && g.rig.pieces.iter().any(|p| p.host == Some(target)) {
            return Err("Unsupported Azef hosted ice trash");
        }
        let old = roots::trash_installed(g, target);
        if old.rezzed && crate::identity::ob::pause_azef(g, old.id, instance) {
            return Ok(());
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
        g.credits[0] += 3;
        return super::finish_agenda(g);
    }
    if name == "elivagar_bifurcation" {
        if let Some(site) = a.site {
            let p = g.servers.get_mut(site).unwrap();
            p.rezzed = false;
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
        if trash
            && !picks.is_empty()
            && card(g.identities[0]).id == "au_co_the_gold_standard_in_clones"
        {
            g.servers.clone_power = g.servers.clone_power.saturating_add(1);
        }
        for (j, &original) in picks.iter().enumerate() {
            let i = original - picks[..j].iter().filter(|&&k| k < original).count();
            let target = if archives {
                g.archives_public.remove(i);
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

//! Starter and boosted root actions. A paid action keeps priority with its
//! controller. Game owns the pass count and the next response window.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::{Installed, Site, roots};

pub(crate) mod agendas;
pub(crate) mod monopoly;
pub(crate) mod score_ice;
pub(crate) mod yagi;

pub fn hand_limit(g: &Game) -> usize {
    5 + usize::from(crate::identity::corp(g) == "haas_bioroid_precision_design")
        + 2 * g.scored[0]
            .iter()
            .filter(|&&id| card(id).id == "superconducting_hub")
            .count()
}

// Waiving the rez cost does not waive the card's timing restriction. An
// agenda reaction can suspend either the start or the action phase.
pub(crate) fn rez_timing(g: &Game, name: &str) -> bool {
    match name {
        "daily_quest" => {
            let phase = if g.phase == Phase::Agenda {
                g.servers.agenda.map_or(g.phase, |(_, resume)| resume)
            } else {
                g.phase
            };
            g.active == Side::Corp && matches!(phase, Phase::Response | Phase::Action)
        }
        "front_company" => g.active == Side::Corp,
        _ => true,
    }
}

pub(crate) fn option(g: &Game, site: Site, p: &Installed) -> Option<Action> {
    if p.extra.mitosis && p.serial == g.serial {
        return None;
    }
    if g.side != Side::Corp || (site.1 && g.phase != Phase::Action) {
        return None;
    }
    let c = card(p.id);
    let mut a = Action {
        site: Some(site),
        id: Some(p.id),
        ..Action::default()
    };
    if g.phase == Phase::Action {
        if g.active != Side::Corp || g.clicks[0] == 0 || !p.rezzed || !roots::click(g, site, p) {
            return None;
        }
        a.kind = "ability";
        if c.id == "working_prototype" {
            a.ability_mode = Some("gain");
        }
        return Some(a);
    }
    if !matches!(
        g.phase,
        Phase::Start
            | Phase::Response
            | Phase::End
            | Phase::Initiation
            | Phase::ApproachServer
            | Phase::ApproachIce
            | Phase::Inward
    ) {
        return None;
    }
    if c.kind == Kind::Agenda {
        if g.active != Side::Corp
            || !matches!(g.phase, Phase::Start | Phase::Response)
            || p.advancement < crate::servers::requirement(g, p.id)?
            || g.servers.score_lock_turn == Some(g.serial)
            || g.servers.teia_no_score(site, g.serial)
            || (p.extra.warm_install && p.serial == g.serial)
            || (c.id == "vulnerability_audit" && p.serial == g.serial)
            || (c.id == "azef_protocol"
                && !g
                    .servers
                    .iter()
                    .any(|s| !s.ice.is_empty() || s.root.len() > usize::from(s.id == site.0)))
        {
            return None;
        }
        a.kind = "score";
    } else {
        let fee = match c.id.as_str() {
            _ if crate::rig::fire::blank(g, site.0) => c.cost.unwrap_or(0),
            name if !rez_timing(g, name) => return None,
            "plutus" if g.deal.corp.hand.len() < 3 && !can_forfeit(g) => return None,
            "hype_machine" if g.servers.agenda_turn == Some(g.serial) => 0,
            _ => c.cost.unwrap_or(0),
        };
        let fee = (fee - roots::vovo_discount(g, site.0, false)).max(0);
        if p.rezzed
            || (fee > g.credits[0]
                && (c.kind != Kind::Asset || fee - g.credits[0] > roots::grid_funds(g, site.0)))
        {
            return None;
        }
        a.kind = "rez";
        a.credit_cost = Some(fee);
    }
    Some(a)
}

/// The engine walks sites in creation order and interleaves rez and score
/// choices. The Regolith click ability follows the basic Corp actions.
pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side != Side::Corp {
        return;
    }
    for s in g.servers.iter() {
        if g.phase == Phase::Action {
            for (i, p) in s.ice.iter().enumerate() {
                out.extend(option(g, (s.id, true, i), p));
            }
        }
        if g.run.as_ref().is_some_and(|r| r.server == s.id) {
            for (i, p) in s.ice.iter().enumerate() {
                if let Some(a) = crate::approach::quote(g, (s.id, true, i), p) {
                    out.push(a);
                }
            }
        }
        for (i, p) in s.root.iter().enumerate() {
            if let Some(a) = option(g, (s.id, false, i), p) {
                out.push(a);
                if a.ability_mode == Some("gain") && p.power >= 5 {
                    out.push(Action {
                        ability_mode: Some("return-resource"),
                        ..a
                    });
                }
            }
        }
    }
    if g.phase == Phase::Action && g.clicks[0] > 0 {
        agendas::abilities(g, out);
    }
    roots::paid_options(g, out);
}

pub(crate) fn can_forfeit(g: &Game) -> bool {
    g.scored[0]
        .iter()
        .any(|&id| card(id).id != crate::rig::companions::WORD)
}

pub(crate) fn forfeit_choices(g: &Game, out: &mut Vec<Action>) {
    for (i, &id) in g.scored[0].iter().enumerate() {
        if card(id).id != crate::rig::companions::WORD {
            out.push(Action {
                kind: "select",
                id: Some(id),
                corp_score: Some(i),
                purpose: Some("forfeit"),
                ..Default::default()
            });
        }
    }
}

/// The price is quoted before forfeiting. Greenmail can pay out and
/// offer a draw before either card is rezzed or any credits are spent.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AfterForfeit {
    Biawak(Site, i16, crate::approach::RezCost),
    Plutus(Site),
}

impl AfterForfeit {
    pub(crate) fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        match self {
            Self::Biawak(site, cost, next) => crate::approach::fund_rez(g, site, cost, next),
            Self::Plutus(site) => roots::utility::paid_plutus(g, site),
        }
    }
}

pub(crate) fn forfeit_for_rez(
    g: &mut Game,
    slot: usize,
    after: AfterForfeit,
) -> Result<(), &'static str> {
    let id = *g.scored[0].get(slot).ok_or("Missing agenda to forfeit")?;
    let name = card(id).id.as_str();
    if name == crate::rig::companions::WORD {
        return Err("Card cannot be forfeited");
    }
    if name == "megaprix_qualifier"
        || !g.delayed.operation_parents.is_empty()
        || g.delayed.lockdown.is_some()
    {
        return Err("Unsupported forfeiture with variable points or lingering operation");
    }
    let points = match name {
        "myoshu" => 2,
        "backroom_machinations" => 1,
        _ => i16::from(
            card(id)
                .points
                .ok_or("Unsupported forfeiture of a converted agenda")?,
        ),
    };
    g.scored[0].remove(slot);
    g.points[0] -= points;
    agendas::removed(g, Side::Corp, slot);
    g.servers.removed.push(id);
    if name != "greenmail" {
        return after.resume(g);
    }
    // The forfeited copy itself remains a source for this occurrence.
    let mut window = crate::reactions::Window::forfeit(g.phase, after);
    window.push(crate::reactions::Source::retained(id), "forfeit", |g, _| {
        roots::reaction_income(g, 4)
    });
    window.start(g)
}

pub(crate) fn score(g: &mut Game, site: Site) -> Result<(), &'static str> {
    // beforeScore precedes the additional trash cost, including during Big Deal.
    let p = g.servers.get(site).ok_or("Missing scoring installation")?;
    let azef = card(p.id).id == "azef_protocol";
    if p.serial == g.serial {
        crate::rig::companions::before_score(g);
    }
    if azef {
        return agendas::azef(g, site);
    }
    paid_score(g, site)
}

fn paid_score(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let installed = g.servers.get(site).ok_or("Missing scoring installation")?;
    let id = installed.id;
    let points = i16::from(card(id).points.ok_or("Missing agenda points")?);
    let win = g.points[0] + points >= i16::from(g.goal(Side::Corp));
    let first = g.servers.agenda_turn != Some(g.serial);
    let agenda = g.servers.remove_root(site, !win);
    let older = agenda.serial != g.serial;
    g.scored_older |= older;
    g.scored[0].push(id);
    g.points[0] += points;
    g.scored_this_turn += points as u8;
    g.servers.agenda_turn = Some(g.serial);
    if win {
        g.phase = Phase::Finished;
        g.winner = Some(Side::Corp);
        g.reason = Some("points");
        return Ok(());
    }
    let award = crate::reactions::Score {
        id,
        parent: g.phase,
        advanced: agenda.advancement,
    };
    let mut w = crate::reactions::Window::score(award, finish_score);
    crate::reactions::score::collect(g, &mut w, site.0, &agenda, first)?;
    w.start(g)
}

fn finish_score(g: &mut Game) -> Result<(), &'static str> {
    if g.phase == Phase::Effect && g.resolving.is_some_and(|op| card(op).id == "big_deal") {
        crate::effects::finish(g);
    }
    Ok(())
}

pub(crate) fn zwicky(g: &Game) -> bool {
    card(g.identities[0]).id == "the_zwicky_group_invisible_hands"
        && g.identity.corp_used != Some(g.serial)
}

pub(crate) fn credited(g: &mut Game, n: i16) -> bool {
    g.credits[0] += n;
    n > 0 && credit_listener(g)
}

fn credit_listener(g: &mut Game) -> bool {
    if crate::identity::first_corp(g, "the_zwicky_group_invisible_hands") {
        crate::reactions::immediate(g, "agendaOpCredit", g.identities[0]);
        return true;
    }
    false
}

pub(crate) fn income(g: &mut Game, n: i16) {
    g.credits[0] += n;
    if n > 0 {
        offer_income(g);
    }
}

pub(crate) fn offer_income(g: &mut Game) -> bool {
    credit_listener(g) && offer_agenda(g, g.identities[0])
}

fn resolve_scored(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    // An earlier trigger can change all of these targets. The newly scored
    // copy itself never qualifies as the other Megaprix.
    let c = card(id);
    let available = match c.id.as_str() {
        "above_the_law" => g.rig.has_kind(Kind::Resource),
        "sds_drone_deployment" => g.rig.has_kind(Kind::Program),
        "megaprix_qualifier" => g
            .scored
            .iter()
            .flatten()
            .filter(|&&q| q == id)
            .nth(1)
            .is_some(),
        "elivagar_bifurcation" | "kimberlite_field" => agendas::derez_target(g),
        _ => true,
    };
    if available {
        match c.id.as_str() {
            "project_yagi_uda" => yagi::score(g, crate::reactions::scoring(g)?.advanced),
            "off_the_books"
            | "project_ingatan"
            | "sericulture_expansion"
            | "embedded_reporting" => {
                let excess = crate::reactions::scoring(g)?
                    .advanced
                    .saturating_sub(c.advancement.unwrap());
                let dividend = excess
                    .checked_mul(if c.id == "embedded_reporting" { 2 } else { 1 })
                    .ok_or("Too many agenda counters")?;
                if dividend > 0 {
                    g.identity
                        .agendas
                        .dividends
                        .push((g.scored[0].len() - 1, dividend));
                }
            }
            "next_big_thing" => agendas::charge(g, Side::Corp),
            "remastered_edition" | "proprionegation" => agendas::load_counters(g, 1),
            "lotus_haze" => agendas::load_counters(g, 3),
            "transport_monopoly" => agendas::load_counters(g, 2),
            "flower_sermon" => agendas::load_counters(g, 5),
            "eminent_domain" => agendas::research::offer(g, id, None),
            "architect_deployment_test" => {
                if g.deal
                    .corp
                    .deck
                    .iter()
                    .take(5)
                    .any(|&q| crate::servers::can_install(g, q))
                {
                    agendas::research::offer(g, id, None);
                }
            }
            "the_basalt_spire" => {
                g.identity
                    .agendas
                    .basalt
                    .push((g.scored[0].len() - 1, 2, 0));
            }
            "see_how_they_run" => {
                let resume = g.phase;
                if crate::identity::take_tag(g)? {
                    g.identity.score_tag = Some((resume, Some(id)));
                    return Ok(());
                }
                psi(g, id);
            }
            "azef_protocol" | "orbital_superiority" if c.id == "azef_protocol" || g.tags > 0 => {
                let n = if c.id == "azef_protocol" { 2 } else { 4 };
                crate::encounter::reactions::meat(g, n, crate::encounter::Resume::Score(g.phase))?;
            }
            "stoke_the_embers" => {
                if roots::installed(g).next().is_some() || !g.rig.pieces.is_empty() {
                    offer_agenda(g, id);
                } else {
                    income(g, 3);
                }
            }
            "regenesis" if g.servers.added_archives == Some(g.serial) => {}
            "kingmaking" | "let_them_dream" | "regenesis" => agendas::search::start(g, id),
            "longevity_serum" => agendas::serum(g, id),
            "hybrid_release" => {
                if agendas::hybrid_target(g) {
                    offer_agenda(g, id);
                }
            }
            "offworld_office" => income(g, 7),
            "bellona" => income(g, 5),
            "greenmail" => income(g, 2),
            "artificial_cryptocrash" => g.credits[1] = (g.credits[1] - 7).max(0),
            "melies_city_luxury_line" => g.clicks[0] += 1,
            "lightning_laboratory" => g.identity.agendas.lab.push((g.scored[0].len() - 1, None)),
            "witch_hunt" => {
                use crate::identity::editorial::{Resume, gain};
                g.servers.witches.push(g.scored[0].len() - 1);
                if gain(g, Resume::Score(g.phase)) {
                    return Ok(());
                }
            }
            "luminal_transubstantiation" => {
                g.clicks[0] += 3;
                g.servers.score_lock_turn = Some(g.serial);
            }
            "midnight_3_arcology" => {
                g.servers.skip_discard_turn = Some(g.serial);
                if g.deal.draw(true, 3).is_err() {
                    g.winner = Some(Side::Runner);
                    g.phase = Phase::Finished;
                    g.reason = Some("exhaustion");
                }
            }
            "megaprix_qualifier" => {
                g.points[0] += 1;
                if g.points[0] >= i16::from(g.goal(Side::Corp)) {
                    g.winner = Some(Side::Corp);
                    g.phase = Phase::Finished;
                    g.reason = Some("points");
                }
            }
            "orbital_superiority" | "tomorrows_headline" => {
                let resume = g.phase;
                if crate::identity::take_tag(g)? {
                    g.identity.score_tag = Some((resume, None));
                    return Ok(());
                }
            }
            "sting" | "fujii_asset_retrieval" => {
                let n = if c.id == "sting" {
                    1 + g.scored[1].iter().filter(|&&q| q == id).count()
                } else {
                    2
                };
                crate::encounter::take(
                    g,
                    n,
                    false,
                    Side::Corp,
                    crate::encounter::Resume::Score(g.phase),
                )?;
            }
            "cyberdex_sandbox"
            | "above_the_law"
            | "kimberlite_field"
            | "elivagar_bifurcation"
            | "sds_drone_deployment"
            | "post_truth_dividend"
            | "superconducting_hub"
            | "send_a_message" => {
                offer_agenda(g, id);
            }
            _ => return Err("Unsupported printed score reaction"),
        }
    }
    if g.winner.is_none() && !matches!(g.phase, Phase::Agenda | Phase::Damage) {
        crate::identity::after_score(g)?;
    }
    Ok(())
}

pub(crate) fn psi(g: &mut Game, id: CardId) {
    g.identity.agendas.psi = Some(Default::default());
    offer_agenda(g, id);
}

fn offer_agenda(g: &mut Game, id: CardId) -> bool {
    if card(id).id == "send_a_message" && !g.servers.iter().any(|s| s.ice.iter().any(|p| !p.rezzed))
    {
        return false;
    }
    g.servers.agenda = Some((id, g.phase));
    g.phase = Phase::Agenda;
    g.side = Side::Corp;
    true
}

fn draw_choice(answer: bool) -> Action {
    Action {
        kind: "choice",
        purpose: Some("draw"),
        answer: Some(answer),
        ..Action::default()
    }
}

fn decline_rez() -> Action {
    Action {
        kind: "choice",
        mode: Some("decline"),
        ..Action::default()
    }
}

pub fn agenda_options(g: &Game, out: &mut Vec<Action>) {
    if g.servers.rez_offer.is_some() {
        return crate::approach::rez_options(g, out);
    }
    let Some(id) = g.servers.agenda_id() else {
        return;
    };
    let name = card(id).id.as_str();
    if agendas::options(g, name, out) {
        return;
    }
    if name == "cyberdex_sandbox" {
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            purpose: Some("purge"),
            answer: Some(answer),
            ..Action::default()
        }));
        return;
    }
    if name == "the_basalt_spire" {
        if g.run.as_ref().unwrap().recovering {
            for (i, &q) in g.discard[0].iter().enumerate() {
                out.push(Action {
                    kind: "select",
                    purpose: Some("recover"),
                    archives: Some(i),
                    id: Some(q),
                    ..Action::default()
                });
            }
        } else {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Action::default()
            }));
        }
        return;
    }
    if matches!(
        name,
        "superconducting_hub" | "post_truth_dividend" | "the_zwicky_group_invisible_hands"
    ) {
        out.extend([draw_choice(true), draw_choice(false)]);
        return;
    }
    if matches!(name, "sds_drone_deployment" | "above_the_law") {
        let optional = name == "above_the_law";
        let target = if optional {
            Kind::Resource
        } else {
            Kind::Program
        };
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if card(p.id).kind == target {
                out.push(Action {
                    kind: "select",
                    id: Some(p.id),
                    rig: Some(i),
                    purpose: Some("trash"),
                    ..Action::default()
                });
            }
        }
        if optional {
            out.push(Action {
                purpose: Some("trash"),
                ..decline_rez()
            });
        }
        return;
    }
    for s in g.servers.iter() {
        for (i, p) in s.ice.iter().enumerate() {
            if !p.rezzed {
                out.push(Action {
                    kind: "select",
                    site: Some((s.id, true, i)),
                    id: Some(p.id),
                    ..Action::default()
                });
            }
        }
    }
    out.push(decline_rez());
}

pub fn resolve_agenda(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let (id, resume) = g.servers.agenda.ok_or("No pending agenda")?;
    let name = card(id).id.as_str();
    if g.side == Side::Runner || agendas::handles(g, name) {
        return agendas::resolve(g, a, id, resume);
    } else if name == "cyberdex_sandbox" {
        let mut menu = Vec::new();
        agenda_options(g, &mut menu);
        if !menu.contains(&a) {
            return Err("Invalid Cyberdex Sandbox decision");
        }
        if a.answer == Some(true) {
            // Consume this prompt before an income reaction can open
            // another one. Its score frame remains below the purge.
            g.servers.agenda = None;
            g.phase = resume;
            return crate::rig::hosts::purge_then(g, crate::identity::after_score);
        }
    } else if name == "the_basalt_spire" {
        let run = g.run.as_mut().ok_or("Missing Basalt Spire breach")?;
        if run.recovering {
            let i = a.archives.ok_or("Missing recovery target")?;
            if g.discard[0].get(i).copied() != a.id || a.id.is_none() {
                return Err("Invalid recovery target");
            }
            let next = g.deal.corp.hand.len();
            run.add_hidden_hq(next..next + 1);
            run.recovering = false;
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
            g.deal.corp.hand.push(g.discard[0].remove(i));
        } else if a.answer.ok_or("Missing recovery decision")? {
            run.recovering = true;
            return Ok(());
        }
    } else if matches!(name, "sds_drone_deployment" | "above_the_law") {
        let mut menu = Vec::new();
        agenda_options(g, &mut menu);
        if !menu.contains(&a) {
            return Err("Invalid agenda trash decision");
        }
        if let Some(i) = a.rig {
            roots::corp_trash(g, i)?;
        }
    } else if matches!(
        name,
        "superconducting_hub" | "post_truth_dividend" | "the_zwicky_group_invisible_hands"
    ) {
        let answer = a.answer.ok_or("Missing draw decision")?;
        if a != draw_choice(answer) {
            return Err("Invalid draw decision");
        }
        let count = if name == "superconducting_hub" { 2 } else { 1 };
        if answer && g.deal.draw(true, count).is_err() {
            g.servers.agenda = None;
            g.winner = Some(Side::Runner);
            g.reason = Some("exhaustion");
            g.phase = Phase::Finished;
            return Ok(());
        }
    } else if name == "send_a_message" && g.servers.rez_offer.is_some() {
        crate::approach::rez_choice(g, a)?;
        if g.servers.rez_offer.is_some() {
            return Ok(());
        }
    } else if a != decline_rez() {
        let site = a.site.ok_or("No free rez target")?;
        let q = g.servers.get(site).ok_or("Unknown free rez target")?;
        if !site.1 || a.kind != "select" || a.id != Some(q.id) || q.rezzed {
            return Err("Invalid free rez target");
        }
        crate::servers::supported_ice(q.id)?;
        g.servers.get_mut(site).unwrap().rezzed = true;
        if name == "send_a_message" {
            return roots::rez::single(g, site, roots::rez::AfterRez::Agenda);
        }
        crate::servers::after_ice_rez(g, site)?;
        if g.servers.rez_offer.is_some() || g.phase == Phase::RigChoice {
            return Ok(());
        }
        if g.phase == Phase::Identity {
            if name != "send_a_message" || a.id.is_none_or(|id| card(id).id != "ping") {
                return Err("Unsupported identity reaction after free rez");
            }
            return Ok(());
        }
    }
    finish_agenda(g)
}

pub(crate) fn finish_agenda(g: &mut Game) -> Result<(), &'static str> {
    let (id, resume) = g
        .servers
        .agenda
        .take()
        .ok_or("Missing agenda continuation")?;
    g.phase = resume;
    if crate::reactions::current(g, "purge") {
        return crate::reactions::resume(g);
    }
    if resume == Phase::Access {
        g.side = Side::Runner;
        crate::reactions::resume(g)?;
    } else if resume == Phase::Effect
        && card(id).id == "the_zwicky_group_invisible_hands"
        && !crate::reactions::resolving(g, "score")
    {
        return crate::effects::after_income(g);
    } else {
        crate::identity::after_score(g)?;
    }
    Ok(())
}

fn withdraw(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let p = g.servers.get_mut(site).unwrap();
    let amount = p.credit.min(3);
    g.credits[0] += i16::from(amount);
    p.credit -= amount;
    if p.credit > 0 {
        return Ok(());
    }
    use crate::identity::ob;
    ob::trash(g, site, ob::After::Ability)?;
    Ok(())
}

// Synapse may still be resolving an installation after the Corp paid the tag.
// Keep the agenda in the Runner's score area until those choices finish.
pub(crate) fn recover_oracle(g: &mut Game, i: usize) -> Result<(), &'static str> {
    let id = *g.scored[1].get(i).ok_or("Missing Oracle Thinktank")?;
    if card(id).id != "oracle_thinktank" {
        return Err("Changed Oracle Thinktank source");
    }
    g.points[1] -= 1;
    g.scored[1].remove(i);
    agendas::removed(g, Side::Runner, i);
    g.deal.corp.deck.insert(0, id);
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
    g.phase = Phase::Response;
    Ok(())
}

pub fn apply(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if a.id.is_some_and(|id| card(id).id == "next_big_thing") && a.kind == "ability" {
        return agendas::activate(g, a);
    }
    if let Some(i) = a.runner_score {
        let id = *g.scored[1].get(i).ok_or("Missing stolen agenda")?;
        if g.side != Side::Corp
            || g.phase != Phase::Action
            || g.tags == 0
            || g.clicks[0] == 0
            || a.kind != "ability"
            || Some(id) != a.id
            || card(id).id != "oracle_thinktank"
        {
            return Err("Invalid Oracle Thinktank recovery");
        }
        g.clicks[0] -= 1;
        g.tags -= 1;
        use crate::identity::synapse;
        if synapse::removed(g, synapse::Resume::Oracle(i))? {
            return Ok(());
        }
        return recover_oracle(g, i);
    }
    let site = a.site.ok_or("Missing Corp source")?;
    let p = g.servers.get(site).ok_or("Unknown Corp source")?;
    let quoted = option(g, site, p);
    let prototype_bonus = a.ability_mode == Some("return-resource")
        && p.power >= 5
        && card(p.id).id == "working_prototype"
        && quoted
            == Some(Action {
                ability_mode: Some("gain"),
                ..a
            });
    if quoted != Some(a) && !prototype_bonus {
        return Err("Invalid Corp window action");
    }
    match a.kind {
        "score" => score(g, site)?,
        "rez" => roots::rez(g, site, a.credit_cost.unwrap())?,
        "ability" if card(p.id).id == "regolith_mining_license" => {
            g.clicks[0] -= 1;
            withdraw(g, site)?;
        }
        "ability" => roots::activate(g, a)?,
        _ => return Err("Invalid Corp action"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Registration, id};
    use crate::servers;
    use std::collections::BTreeMap;

    fn roots(names: &[&str]) -> Game {
        let lists: BTreeMap<String, Registration> =
            serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
        let corp = lists["boosted-corp"].expand(Side::Corp).unwrap();
        let runner = lists["boosted-runner"].expand(Side::Runner).unwrap();
        let mut g = Game::new("corp", &corp, &runner).unwrap();
        g.serial = 1;
        g.phase = Phase::Action;
        g.clicks[0] = 3;
        g.deal.corp.hand = names.iter().map(|n| id(n).unwrap()).collect();
        for _ in names {
            let a = Action {
                kind: "play",
                id: Some(g.hand(Side::Corp)[0]),
                hand: Some(0),
                server: Some("new"),
                credit_cost: Some(0),
                ..Action::default()
            };
            servers::install(&mut g, a).unwrap();
        }
        g.phase = Phase::Response;
        g
    }

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        actions
    }

    fn play(g: &mut Game, kind: &str) {
        let a = menu(g).into_iter().find(|a| a.kind == kind).unwrap();
        g.apply(a).unwrap();
    }

    #[test]
    fn lotus_only_moves_eligible_grids_and_can_spend_repeatedly() {
        let mut g = roots(&["lotus_haze", "la_costa_grid", "tranquility_home_grid"]);
        g.identities[0] = id("weyland_consortium_built_to_last").unwrap();
        g.servers.sites[3].root[0].advancement = 4;
        g.servers.sites[4].root[0].rezzed = true;
        play(&mut g, "score");
        // Both grids are remote-only. Even a facedown Region blocks a move.
        assert!(!menu(&g).iter().any(|a| a.corp_score.is_some()));
        g.servers.sites[4].root[0].id = id("project_yagi_uda").unwrap();
        let source = g.servers.sites[3].root[0].instance;
        let ability = menu(&g)
            .into_iter()
            .find(|a| a.corp_score == Some(0))
            .unwrap();
        g.apply(ability).unwrap();
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["counters"]["agenda"], 2);
        play(&mut g, "select");
        let dest = menu(&g);
        assert_eq!(dest.len(), 1);
        assert_eq!(dest[0].mode, Some("remote3"));
        g.apply(dest[0]).unwrap();
        let moved = g.servers.get(("remote3", false, 1)).unwrap();
        assert!(moved.rezzed && moved.instance == source);
        assert_eq!(g.phase, Phase::Response);
        assert!(g.servers.get(("remote2", false, 0)).is_none());
        assert!(agendas::can_spend(&g, 0));
        assert!(!menu(&g).iter().any(|a| a.corp_score.is_some()));
    }

    #[test]
    fn remastered_edition_needs_a_target_and_places_without_advancing() {
        let mut no_targets = roots(&["remastered_edition"]);
        no_targets.servers.sites[3].root[0].advancement = 4;
        play(&mut no_targets, "score");
        assert!(agendas::can_spend(&no_targets, 0));
        assert!(!menu(&no_targets).iter().any(|a| a.corp_score.is_some()));

        let mut g = roots(&["remastered_edition", "project_yagi_uda"]);
        g.identities[0] = id("weyland_consortium_built_to_last").unwrap();
        g.servers.sites[3].root[0].advancement = 4;
        play(&mut g, "score");
        let resources = (g.clicks, g.credits);
        let activate = menu(&g)
            .into_iter()
            .find(|a| a.corp_score == Some(0))
            .unwrap();
        g.apply(activate).unwrap();
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["counters"]["agenda"], 0);
        let options = menu(&g);
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].purpose, Some("advance"));
        g.apply(options[0]).unwrap();
        let p = g.servers.get(("remote2", false, 0)).unwrap();
        assert_eq!((p.advancement, p.extra.last_advance), (1, None));
        assert_eq!((g.clicks, g.credits), resources);
        assert_eq!(g.phase, Phase::Response);
        assert!(!menu(&g).contains(&activate));
    }

    #[test]
    fn next_big_thing_spends_only_the_selected_copy_and_rebases_after_recovery() {
        let mut g = roots(&["next_big_thing"]);
        let agenda = id("next_big_thing").unwrap();
        g.servers.sites[3].root[0].advancement = 5;
        play(&mut g, "score");
        g.scored[1].push(id("oracle_thinktank").unwrap());
        g.scored[1].push(agenda);
        agendas::charge(&mut g, Side::Runner);
        g.tags = 1;
        g.points[1] = 4;
        g.clicks[0] = 3;
        g.phase = Phase::Action;
        let uses = |g: &Game| {
            menu(g)
                .into_iter()
                .filter(|a| a.kind == "ability")
                .collect::<Vec<_>>()
        };
        let offers = uses(&g);
        assert_eq!(offers.len(), 3);
        assert_eq!(offers[0].corp_score, Some(0));
        assert_eq!(offers[1].runner_score, Some(0));
        assert_eq!(offers[2].runner_score, Some(1));
        g.apply(offers[1]).unwrap();
        g.phase = Phase::Action;
        let rebased = uses(&g);
        assert_eq!(rebased[1].runner_score, Some(0));
        g.apply(rebased[1]).unwrap();
        assert_eq!(g.clicks[0], 1);
        assert_eq!(g.phase, Phase::Agenda);
        assert_eq!(agendas::focus(&g)["counters"]["agenda"], 0);
        let hand = g.deal.corp.hand.clone();
        assert_eq!(hand.len(), 4);
        let cards = menu(&g);
        g.apply(cards[2]).unwrap();
        assert!(!menu(&g).contains(&cards[2]));
        g.apply(cards[0]).unwrap();
        g.apply(*menu(&g).last().unwrap()).unwrap();
        assert_eq!(g.deal.corp.hand, [hand[1], hand[3]]);
        assert_eq!(g.phase, Phase::Response);
        g.phase = Phase::Action;
        assert_eq!(uses(&g), [offers[0]]);
    }

    #[test]
    fn longevity_recycles_at_most_three_and_preserves_visibility_of_unselected_archives() {
        let mut g = roots(&["longevity_serum"]);
        g.servers.sites[3].root[0].advancement = 3;
        let op = id("hedge_fund").unwrap();
        let ice = id("palisade").unwrap();
        g.archive(ice, true);
        g.archive(op, false);
        g.deal.corp.hand = vec![op, ice, op];
        play(&mut g, "score");
        let hand = menu(&g);
        g.apply(hand[1]).unwrap();
        g.apply(hand[0]).unwrap();
        g.apply(*hand.last().unwrap()).unwrap();
        assert_eq!(g.deal.corp.hand, [op]);
        assert_eq!(g.discard[0], [ice, op, ice, op]);
        let archives = menu(&g);
        for i in [3, 1, 2] {
            g.apply(archives[i]).unwrap();
        }
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.discard[0], [ice]);
        assert_eq!(g.archives_public, [true]);
    }

    #[test]
    fn end_turn_counters_are_reserved_per_copy_and_ordered_against_the_identity() {
        let mut g = roots(&["sericulture_expansion", "greenmail"]);
        g.identities[0] = id("jinteki_restoring_humanity").unwrap();
        g.servers.sites[3].root[0].advancement = 5;
        g.archive(id("hedge_fund").unwrap(), false);
        play(&mut g, "score");
        let funds = g.credits[0];
        g.phase = Phase::End;
        g.turn_end_reactions().unwrap();
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[1].corp_score, Some(0));
        g.apply(order[1]).unwrap();
        assert_eq!(agendas::focus(&g)["counters"]["agenda"], 2);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(agendas::focus(&g)["counters"]["agenda"], 1);
        let target = menu(&g)
            .into_iter()
            .find(|a| a.id == Some(id("greenmail").unwrap()))
            .unwrap();
        g.apply(target).unwrap();
        assert_eq!(g.servers.get(("remote2", false, 0)).unwrap().advancement, 2);
        assert_eq!((g.credits[0], g.active), (funds + 1, Side::Runner));
    }

    #[test]
    fn warm_install_derezzes_a_pending_partner_and_locks_only_the_new_agenda() {
        let mut g = roots(&["warm_reception", "nico_campaign"]);
        let warm = ("remote1", false, 0);
        let partner = ("remote2", false, 0);
        g.servers.get_mut(warm).unwrap().rezzed = true;
        g.servers.get_mut(partner).unwrap().rezzed = true;
        g.servers.get_mut(partner).unwrap().credit = 8;
        g.deal.corp.hand.push(id("greenmail").unwrap());
        g.phase = Phase::Start;
        let funds = g.credits[0];
        g.turn_start_reactions().unwrap();
        let trigger = menu(&g).into_iter().find(|a| a.site == Some(warm)).unwrap();
        g.apply(trigger).unwrap();
        play(&mut g, "select");
        let destination = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("new"))
            .unwrap();
        g.apply(destination).unwrap();
        let derez = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(partner))
            .unwrap();
        g.apply(derez).unwrap();
        assert!(!g.servers.get(warm).unwrap().rezzed);
        assert!(!g.servers.get(partner).unwrap().rezzed);
        assert_eq!(g.credits[0], funds);
        assert_eq!(g.phase, Phase::Response);
        let site = ("remote3", false, 0);
        g.servers.get_mut(site).unwrap().advancement = 2;
        assert!(option(&g, site, g.servers.get(site).unwrap()).is_none());
        g.serial += 2;
        assert_eq!(
            option(&g, site, g.servers.get(site).unwrap()).unwrap().kind,
            "score"
        );
    }

    #[test]
    fn false_lead_forfeits_before_testing_clicks_and_preserves_other_agendas() {
        let mut g = roots(&["false_lead"]);
        g.servers.sites[3].root[0].advancement = 3;
        play(&mut g, "score");
        g.scored[0].push(id("the_basalt_spire").unwrap());
        g.identity.agendas.basalt.push((1, 2, 0));
        let choices: Vec<_> = menu(&g)
            .into_iter()
            .filter(|a| a.corp_score.is_some())
            .collect();
        assert_eq!(
            choices
                .iter()
                .map(|a| a.corp_score.unwrap())
                .collect::<Vec<_>>(),
            [0, 1]
        );
        for (before, after) in [(1, 1), (2, 0), (4, 2)] {
            let mut b = g.clone();
            b.clicks[1] = before;
            b.passed = true;
            b.apply(choices[0]).unwrap();
            assert!(!b.passed);
            assert_eq!((b.clicks[1], b.points[0]), (after, g.points[0] - 1));
            assert_eq!(b.servers.removed.last().copied(), id("false_lead").ok());
            assert_eq!(b.identity.agendas.basalt, [(0, 2, 0)]);
            assert!(b.apply(choices[0]).is_err());
        }
    }

    #[test]
    fn flower_sermon_draws_before_choosing_and_spends_once_each_turn() {
        let mut g = roots(&["flower_sermon"]);
        g.servers.sites[3].root[0].advancement = 4;
        g.identities[0] = id("hyoubu_institute_absolute_clarity").unwrap();
        let top = id("seamless_launch").unwrap();
        let next = id("send_a_message").unwrap();
        g.deal.corp.deck = vec![top, next];
        let funds = g.credits[0];
        play(&mut g, "score");
        let a = menu(&g)
            .into_iter()
            .find(|a| a.corp_score == Some(0))
            .unwrap();
        let mut exhausted = g.clone();
        exhausted.deal.corp.deck.truncate(1);
        exhausted.apply(a).unwrap();
        assert_eq!(exhausted.winner, Some(Side::Runner));
        assert_eq!(exhausted.reason, Some("exhaustion"));
        g.apply(a).unwrap();
        assert_eq!(g.credits[0], funds + 1);
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["counters"]["agenda"], 4);
        assert_eq!(g.deal.corp.hand, [top, next]);
        assert!(menu(&g).iter().all(|a| a.purpose == Some("returnToDeck")));
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(g.deal.corp.deck, [next]);
        assert_eq!(g.deal.corp.hand, [top]);
        assert!(!menu(&g).contains(&a));
        g.serial += 1;
        assert!(menu(&g).contains(&a));
    }

    #[test]
    fn basalt_spire_mill_pays_nuvem_once_and_recovers_the_selected_copy() {
        let mut g = roots(&["the_basalt_spire"]);
        g.servers.sites[3].root[0].advancement = 5;
        g.identities[0] = id("nuvem_sa_law_of_the_land").unwrap();
        let old = id("seamless_launch").unwrap();
        g.archive(old, true);
        let top = g.deal.corp.deck[0];
        let funds = g.credits[0];
        play(&mut g, "score");
        play(&mut g, "ability");
        assert_eq!(g.credits[0], funds + 2);
        assert_eq!(g.archives_public, [true, false]);
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["counters"]["agenda"], 1);
        let a = menu(&g)[0];
        g.apply(a).unwrap();
        assert_eq!(g.discard[0], [top]);
        assert_eq!(g.deal.corp.hand, [old]);
        assert!(!menu(&g).iter().any(|a| a.corp_score.is_some()));
        g.serial += 2;
        play(&mut g, "ability");
        play(&mut g, "select");
        g.serial += 2;
        assert!(!menu(&g).iter().any(|a| a.corp_score.is_some()));
    }

    #[test]
    fn scoring_psi_keeps_the_first_bid_secret_and_resumes_after_esa() {
        let mut g = roots(&["see_how_they_run"]);
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        g.servers.sites[3].root[0].advancement = 4;
        let funds = g.credits;
        play(&mut g, "score");
        assert_eq!(g.tags, 1);
        let mut other = g.clone();
        g.apply(menu(&g)[2]).unwrap();
        other.apply(menu(&other)[0]).unwrap();
        assert_eq!((g.side, g.credits), (Side::Runner, funds));
        assert_eq!(menu(&g), menu(&other));
        assert_eq!(agendas::focus(&g), agendas::focus(&other));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!((g.credits[0], g.core), (funds[0] - 2, 1));
        assert_eq!(g.phase, Phase::Damage);
        let no = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(false))
            .unwrap();
        g.apply(no).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        other.apply(menu(&other)[0]).unwrap();
        assert_eq!((other.phase, other.core), (Phase::Response, 0));
    }

    #[test]
    fn word_is_a_cost_before_victory_but_a_runner_reward_for_older_agendas() {
        let word = id("word_on_the_street").unwrap();
        let greenmail = id("greenmail").unwrap();
        for same_turn in [false, true] {
            let mut runner = crate::menu::test_game(Side::Runner, &["word_on_the_street"], 4, 10);
            play(&mut runner, "play");
            let mut g = roots(&["greenmail"]);
            g.rig = runner.rig;
            g.servers.sites[3].root[0].advancement = 2;
            let grip = g.deal.runner.hand.len();
            let funds = g.credits[1];
            if same_turn {
                g.points[0] = i16::from(g.goal(Side::Corp)) - 1;
            } else {
                g.serial += 2;
            }
            play(&mut g, "score");
            assert_eq!(
                (g.phase, g.side, g.winner),
                (Phase::Response, Side::Corp, None)
            );
            assert!(g.rig.pieces.is_empty());
            if same_turn {
                assert_eq!(g.points[0], i16::from(g.goal(Side::Corp)) - 1);
                assert_eq!(g.scored[0], [word, greenmail]);
                assert_eq!((g.deal.runner.hand.len(), g.credits[1]), (grip, funds));
                assert!(g.discard[1].is_empty());
                g.scored[0].pop();
                assert!(!can_forfeit(&g));
            } else {
                assert_eq!(g.scored[0], [greenmail]);
                assert_eq!(g.discard[1], [word]);
                assert_eq!(
                    (g.deal.runner.hand.len(), g.credits[1]),
                    (grip + 1, funds + 4)
                );
            }
        }
    }

    #[test]
    fn precision_and_two_other_score_abilities_are_each_resolved_once() {
        let mut g = roots(&["greenmail", "magistrate_revontulet"]);
        g.servers.sites[3].root[0].advancement = 2;
        g.servers.sites[4].root[0].rezzed = true;
        g.identities[0] = id("haas_bioroid_precision_design").unwrap();
        g.archive(id("hedge_fund").unwrap(), false);
        let funds = g.credits;
        play(&mut g, "score");
        let order = menu(&g);
        assert_eq!(order.len(), 3);
        assert_eq!(order[1].id, Some(g.identities[0]));
        g.apply(order[1]).unwrap();
        let recovery = menu(&g)
            .into_iter()
            .find(|a| a.archives == Some(0))
            .unwrap();
        g.apply(recovery).unwrap();
        assert!(g.discard[0].is_empty());
        assert_eq!(g.credits, funds);
        assert_eq!(menu(&g), [order[0], order[2]]);
        g.apply(order[2]).unwrap();
        assert_eq!(g.credits, [funds[0] + 2, funds[1] - 3]);
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
    }

    #[test]
    fn lethal_negative_hand_limit_waits_until_discard_and_can_be_recovered() {
        let mut g = roots(&[]);
        g.core = 5;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Response;
        crate::encounter::take(
            &mut g,
            1,
            true,
            Side::Corp,
            crate::encounter::Resume::Access,
        )
        .unwrap();
        assert_eq!(g.hand_size(Side::Runner), -1);
        assert!(g.winner.is_none());
        let mut saved = g.clone();
        let mut t = crate::menu::test_game(Side::Runner, &["t400_memory_diamond"], 4, 10);
        play(&mut t, "play");
        saved.rig = t.rig;
        saved.after_action_end();
        assert_eq!(saved.phase, Phase::Discard);
        assert!(saved.winner.is_none());
        g.after_action_end();
        assert_eq!((g.winner, g.reason), (Some(Side::Corp), Some("flatline")));
    }

    #[test]
    fn faceup_agendas_do_not_get_score_area_turn_triggers() {
        let mut g = roots(&["project_vacheron", "off_the_books", "lightning_laboratory"]);
        g.identities[0] = id(crate::identity::BANGUN).unwrap();
        for s in &mut g.servers.sites[3..] {
            s.root[0].faceup_agenda = true;
        }
        g.phase = Phase::Start;
        g.turn_start_reactions().unwrap();
        assert_eq!(g.phase, Phase::Response);
        g.phase = Phase::End;
        g.turn_end_reactions().unwrap();
        assert_eq!((g.active, g.phase), (Side::Runner, Phase::Start));
        assert!(g.identity.agendas.lab.is_empty());
        assert!(!crate::reactions::ordering(&g));
    }

    #[test]
    fn sandbox_pays_each_scored_copy_only_for_the_first_purge() {
        for accept in [true, false] {
            let mut g = roots(&["cyberdex_sandbox"]);
            g.servers.sites[3].root[0].advancement = 4;
            let funds = g.credits[0];
            play(&mut g, "score");
            let choice = menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(accept))
                .unwrap();
            assert_eq!(choice.purpose, Some("purge"));
            g.apply(choice).unwrap();
            assert_eq!(g.credits[0], funds + if accept { 4 } else { 0 });
            crate::rig::purge(&mut g).unwrap();
            assert_eq!(g.credits[0], funds + 4);
            g.scored[0].push(id("cyberdex_sandbox").unwrap());
            crate::rig::purge(&mut g).unwrap();
            assert_eq!(g.credits[0], funds + 4);
            g.serial += 1;
            crate::rig::purge(&mut g).unwrap();
            let choices = menu(&g);
            assert_eq!(
                choices.iter().map(|a| a.corp_score).collect::<Vec<_>>(),
                [Some(0), Some(1)]
            );
            assert_eq!(g.credits[0], funds + 4);
            g.apply(choices[1]).unwrap();
            assert_eq!(g.credits[0], funds + 12);
        }
    }

    #[test]
    fn sandbox_income_draw_returns_to_the_original_score_after_both_copies_pay() {
        let mut g = roots(&["cyberdex_sandbox"]);
        g.identities[0] = id("the_zwicky_group_invisible_hands").unwrap();
        g.scored[0].push(id("cyberdex_sandbox").unwrap());
        g.servers.sites[3].root[0].advancement = 4;
        let before = (g.credits[0], g.deal.corp.hand.len(), g.phase);
        play(&mut g, "score");
        let yes = |g: &mut Game| {
            let a = menu(g)
                .into_iter()
                .find(|a| a.answer == Some(true))
                .unwrap();
            g.apply(a).unwrap();
        };
        yes(&mut g);
        let a = menu(&g)
            .into_iter()
            .find(|a| a.corp_score == Some(1))
            .unwrap();
        g.apply(a).unwrap();
        assert_eq!(g.credits[0], before.0 + 4);
        assert_eq!(menu(&g)[0].purpose, Some("draw"));
        assert!(crate::reactions::current(&g, "purge"));
        assert!(crate::reactions::resolving(&g, "score"));
        yes(&mut g);
        assert_eq!(g.credits[0], before.0 + 8);
        assert_eq!(g.deal.corp.hand.len(), before.1 + 1);
        assert_eq!(g.phase, before.2);
        assert!(!crate::reactions::resolving(&g, "score"));
    }

    #[test]
    fn income_operation_turns_off_regenesis_for_the_rest_of_this_turn() {
        let mut g = roots(&["regenesis"]);
        g.servers.sites[3].root[0].advancement = 5;
        g.archive(id("longevity_serum").unwrap(), false);
        g.serial += 2;
        g.deal.corp.hand.push(id("hedge_fund").unwrap());
        g.credits[0] = 5;
        g.phase = Phase::Action;
        let mut before = g.clone();
        play(&mut g, "play");
        assert_eq!(g.servers.added_archives, Some(g.serial));
        play(&mut g, "score");
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.archives_public, [false, true]);
        before.phase = Phase::Response;
        play(&mut before, "score");
        assert_eq!(before.phase, Phase::Agenda);
        assert_eq!(menu(&before)[0].archives, Some(0));
    }

    #[test]
    fn manual_score_order_includes_regenesis_without_a_facedown_target() {
        let mut g = roots(&["regenesis", "phat_gioan_baotixita"]);
        g.servers.sites[3].root[0].advancement = 5;
        g.servers.sites[4].root[0].rezzed = true;
        g.servers.sites[4].root[0].power = 2;
        g.archive(id("regenesis").unwrap(), true);
        play(&mut g, "score");
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].corp_score, Some(0));
        assert_eq!(order[1].site, Some(("remote2", false, 0)));
        g.apply(order[0]).unwrap();
        assert_eq!(menu(&g).len(), 3);
        assert_eq!(g.scored[0].len(), 1);
        assert_eq!(g.archives_public, [true]);
    }

    #[test]
    fn hybrid_and_phat_can_resolve_in_either_order_with_one_free_install() {
        for phat_first in [false, true] {
            let mut g = roots(&["hybrid_release", "phat_gioan_baotixita"]);
            g.servers.sites[3].root[0].advancement = 2;
            g.servers.sites[4].root[0].rezzed = true;
            let target = id("moon_pool").unwrap();
            g.archive(id("hedge_fund").unwrap(), false);
            g.archive(target, true);
            g.archive(target, false);
            let clicks = g.clicks[0];
            let grip = g.deal.runner.hand.len();
            play(&mut g, "score");
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            assert_eq!(order[0].corp_score, Some(0));
            assert_eq!(order[1].site, Some(("remote2", false, 0)));
            g.apply(order[usize::from(phat_first)]).unwrap();
            assert_eq!(g.deal.runner.hand.len(), grip - usize::from(phat_first));
            let candidates = menu(&g);
            assert_eq!(candidates.len(), 2);
            assert_eq!(candidates[0].archives, Some(2));
            g.apply(candidates[0]).unwrap();
            let destination = menu(&g)
                .into_iter()
                .find(|a| a.server == Some("new"))
                .unwrap();
            g.apply(destination).unwrap();
            assert_eq!(g.servers.get(("remote3", false, 0)).unwrap().id, target);
            assert_eq!(g.archives_public, [false, true]);
            assert_eq!(g.clicks[0], clicks);
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.deal.runner.hand.len(), grip - 1);
        }
    }

    #[test]
    fn kimberlite_waits_for_ob_only_when_its_reaction_is_available() {
        for used in [false, true] {
            let mut g = roots(&["kimberlite_field", "regolith_mining_license"]);
            g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
            g.identity.corp_used = used.then_some(g.serial);
            g.servers.sites[3].root[0].advancement = 5;
            g.servers.sites[4].root[0].rezzed = true;
            play(&mut g, "score");
            let pay = menu(&g).into_iter().find(|a| a.site.is_some()).unwrap();
            g.apply(pay).unwrap();
            if !used {
                assert_eq!(g.phase, Phase::Identity);
                let decline = menu(&g)
                    .into_iter()
                    .find(|a| a.answer == Some(false))
                    .unwrap();
                g.apply(decline).unwrap();
            }
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.discard[0], [id("regolith_mining_license").unwrap()]);
        }
    }

    #[test]
    fn plutus_plays_petty_cash_from_archives_and_gains_a_click_after_income() {
        for zwicky in [false, true] {
            let mut g = roots(&["plutus"]);
            g.servers.sites[3].root[0].rezzed = true;
            if zwicky {
                g.identities[0] = id("the_zwicky_group_invisible_hands").unwrap();
            }
            let cash = id("petty_cash").unwrap();
            g.archive(cash, false);
            g.credits[0] = 3;
            g.clicks[0] = 3;
            g.phase = Phase::Start;
            g.turn_start_reactions().unwrap();
            play(&mut g, "select");
            assert_eq!(g.credits[0], 5);
            if zwicky {
                assert_eq!(g.phase, Phase::Agenda);
                assert_eq!(g.clicks[0], 3);
                assert_eq!(g.resolving, Some(cash));
                assert!(g.deal.corp.hand.is_empty());
                g.apply(draw_choice(true)).unwrap();
            }
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.clicks[0], 4);
            assert!(!g.acted);
            assert_eq!(g.deal.corp.hand.len(), if zwicky { 2 } else { 1 });
            assert_eq!(g.servers.removed, [cash]);
            assert!(g.discard[0].is_empty() && g.archives_public.is_empty());
        }
    }

    #[test]
    fn plutus_resumes_start_after_the_transaction_and_removes_it_from_play() {
        for name in ["hedge_fund", "hansei_review"] {
            let mut g = roots(&["plutus", "refuge_campaign"]);
            g.servers.sites[3].root[0].rezzed = true;
            g.servers.sites[4].root[0].rezzed = true;
            let transaction = id(name).unwrap();
            let other = id("ping").unwrap();
            g.archive(other, false);
            g.archive(transaction, false);
            g.credits[0] = 5;
            g.clicks[0] = 3;
            g.deal.corp.hand.push(other);
            let draw = g.deal.corp.deck[0];
            g.phase = Phase::Start;
            g.turn_start_reactions().unwrap();
            let first = menu(&g)
                .into_iter()
                .find(|a| a.id == id("plutus").ok())
                .unwrap();
            g.apply(first).unwrap();
            assert_eq!(menu(&g).len(), 2);
            assert_eq!(menu(&g)[0].archives, Some(1));
            play(&mut g, "select");
            if name == "hansei_review" {
                assert_eq!(g.deal.corp.hand, [other]);
                assert_eq!(g.credits[0], 10);
                play(&mut g, "select");
                assert_eq!(g.discard[0], [other, other]);
                assert_eq!(g.credits[0], 12);
            } else {
                assert_eq!(g.discard[0], [other]);
                assert_eq!(g.credits[0], 11);
            }
            assert_eq!(g.servers.removed, [transaction]);
            assert_eq!(g.deal.corp.hand.last(), Some(&draw));
            assert_eq!(g.clicks[0], 3);
            assert_eq!(g.phase, Phase::Response);
        }
    }

    #[test]
    fn malapert_offers_search_before_looking_for_targets_and_resumes_scoring() {
        let vault = id("malapert_data_vault").unwrap();
        for deck in [vec![], vec![id("the_basalt_spire").unwrap()]] {
            let mut g = roots(&["malapert_data_vault", "offworld_office"]);
            g.identities[0] = id("weyland_consortium_built_to_last").unwrap();
            g.deal.corp.deck = deck.clone();
            g.servers.sites[3].root[0].rezzed = true;
            let mut agenda = g.servers.sites[4].root.pop().unwrap();
            agenda.advancement = 4;
            g.servers.sites[3].root.push(agenda);
            let credits = g.credits[0];
            play(&mut g, "score");
            let first = menu(&g).into_iter().find(|a| a.id == Some(vault)).unwrap();
            g.apply(first).unwrap();
            let options = menu(&g);
            assert_eq!(
                options.iter().map(|a| a.answer).collect::<Vec<_>>(),
                [Some(true), Some(false)]
            );
            for answer in options {
                let mut branch = g.clone();
                branch.apply(answer).unwrap();
                assert_eq!(branch.phase, Phase::Response);
                assert_eq!(branch.credits[0], credits + 7);
                assert_eq!(branch.deal.corp.deck, deck);
                assert!(branch.deal.corp.hand.is_empty());
                assert!(branch.winner.is_none());
            }
        }
    }

    #[test]
    fn tucana_and_basalt_resume_the_other_stolen_trigger_in_either_order() {
        let mut g = roots(&["tucana"]);
        let spire = id("the_basalt_spire").unwrap();
        let tucana = id("tucana").unwrap();
        g.servers.sites[3].root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Access;
        g.scored[1].push(spire);
        g.archive(id("ping").unwrap(), false);
        let mut run = crate::run::Run::default();
        run.server = "remote1";
        g.run = Some(run);
        crate::run::breach_cards::steal_window(&mut g, spire).unwrap();
        let order = menu(&g);
        assert_eq!(
            order.iter().map(|a| a.id).collect::<Vec<_>>(),
            [Some(spire), Some(tucana)]
        );
        for (i, trigger) in order.into_iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(trigger).unwrap();
            let first = agendas::focus(&branch);
            assert_eq!(first["id"], card(trigger.id.unwrap()).id);
            let no = menu(&branch)
                .into_iter()
                .find(|a| a.answer == Some(false))
                .unwrap();
            branch.apply(no).unwrap();
            assert_eq!(branch.phase, Phase::Agenda);
            assert_eq!(agendas::focus(&branch)["id"], card([tucana, spire][i]).id);
            assert_eq!(branch.scored[1], [spire]);
        }
    }

    #[test]
    fn simultaneous_campus_order_is_independent_of_private_central_choice() {
        let mut g = roots(&["adrian_seis"]);
        g.identities[0] = id(crate::identity::MELIES).unwrap();
        let mut piece = g.servers.sites[3].root.pop().unwrap();
        piece.rezzed = true;
        g.servers.sites[0].root.push(piece);
        let mut menus = Vec::new();
        for campus in ["hq", "rd", "archives"] {
            let mut g = g.clone();
            g.identity.campus = Some(campus);
            let mut run = crate::run::Run::default();
            run.server = "hq";
            run.successful = true;
            g.run = Some(run);
            g.active = Side::Runner;
            let mut w = crate::reactions::Window::new("success", Phase::Trigger, |_| Ok(()));
            servers::roots::success(&mut g, "hq", &mut w).unwrap();
            w.start(&mut g).unwrap();
            let mut menu = Vec::new();
            g.actions(&mut menu);
            assert_eq!(menu.len(), 2);
            assert!(menu.iter().all(|a| a.trigger == Some("success")));
            menus.push(menu);
            assert!(!crate::identity::campus_trigger(&g, "remote1"));
        }
        assert!(menus.windows(2).all(|pair| pair[0] == pair[1]));
    }

    #[test]
    fn eminent_domain_splits_discount_between_install_and_rez_once() {
        let mut g = crate::menu::test_game(Side::Corp, &["eminent_domain", "maskirovka"], 2, 4);
        play(&mut g, "expend");
        play(&mut g, "select");
        let hq = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("hq"))
            .unwrap();
        g.apply(hq).unwrap();
        assert_eq!(menu(&g).len(), 6);
        assert_eq!(g.deal.corp.hand, [id("maskirovka").unwrap()]);
        for payment in menu(&g) {
            let mut b = g.clone();
            b.apply(payment).unwrap();
            assert!(b.servers.sites[0].ice[0].rezzed);
            assert_eq!(b.credits[0], 3 - (payment.contribution.unwrap() - 2).max(0));
            assert!(b.deal.corp.hand.is_empty());
        }
    }

    #[test]
    fn salvo_is_optional_and_can_trigger_again_for_the_next_agenda() {
        let mut g = roots(&["salvo_testing", "offworld_office"]);
        for s in &mut g.servers.sites[3..] {
            s.root[0].advancement = card(s.root[0].id).advancement.unwrap();
        }
        play(&mut g, "score");
        let opts = menu(&g);
        assert_eq!(opts.len(), 2);
        assert_eq!(opts[1].answer, Some(false));
        g.apply(opts[1]).unwrap();
        assert_eq!(g.core, 0);
        play(&mut g, "score");
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        let salvo = order.into_iter().find(|a| a.corp_score == Some(0)).unwrap();
        g.apply(salvo).unwrap();
        let credits = g.credits[0];
        let grip = g.deal.runner.hand.len();
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.core, 1);
        assert_eq!(g.deal.runner.hand.len(), grip - 1);
        assert_eq!(g.credits[0], credits + 7);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn architect_top_five_skips_noninstallable_cards_without_shuffling() {
        let mut g = roots(&["architect_deployment_test"]);
        let ice = id("palisade").unwrap();
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 6];
        g.deal.corp.deck[2] = ice;
        g.deal.corp.deck[5] = ice;
        let before = g.deal.corp.deck.clone();
        let counter = g.deal.chance.counter();
        g.servers.sites[3].root[0].advancement = 4;
        play(&mut g, "score");
        let options = menu(&g);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].deck_position, Some(3));
        g.apply(options[1]).unwrap();
        assert_eq!(g.deal.corp.deck, before);
        assert_eq!(g.deal.chance.counter(), counter);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn architect_resolves_retained_tranquility_before_free_rez_or_reveal() {
        let next = id("hedge_fund").unwrap();
        for target in ["nico_campaign", "melies_city_luxury_line"] {
            let mut g = roots(&["architect_deployment_test", "tranquility_home_grid"]);
            g.servers.sites[3].root[0].advancement = 4;
            g.servers.sites[4].root[0].rezzed = true;
            g.serial += 2;
            g.credits[0] = 0;
            let selected = id(target).unwrap();
            g.deal.corp.deck = vec![selected, next];
            play(&mut g, "score");
            play(&mut g, "select");
            let place = menu(&g)
                .into_iter()
                .find(|a| a.server == Some("remote2"))
                .unwrap();
            g.apply(place).unwrap();
            assert_eq!(g.phase, Phase::Replace);
            let mut removed = g.clone();
            play(&mut removed, "select");
            assert_eq!(removed.phase, Phase::Response);
            assert_eq!(removed.credits[0], 0);
            assert_eq!(removed.deal.corp.deck, [next]);

            let keep = menu(&g)
                .into_iter()
                .find(|a| a.mode == Some("decline"))
                .unwrap();
            g.apply(keep).unwrap();
            assert_eq!(g.phase, Phase::RootChoice);
            let site = ("remote2", false, 1);
            let card = g.servers.get(site).unwrap();
            assert_eq!(card.id, selected);
            assert!(!card.rezzed && !card.seen);
            assert_eq!(g.deal.corp.deck, [next]);
            for a in menu(&g) {
                let mut after = g.clone();
                after.apply(a).unwrap();
                let gain = a.first_option.unwrap();
                assert_eq!(after.phase, Phase::Response);
                assert_eq!(after.credits[0], if gain { 2 } else { 0 });
                assert_eq!(after.deal.corp.hand.contains(&next), !gain);
                let card = after.servers.get(site).unwrap();
                if target == "nico_campaign" {
                    assert!(card.rezzed);
                    assert_eq!(card.credit, 9);
                } else {
                    assert!(card.seen && !card.rezzed);
                }
                assert!(after.servers.agenda_id().is_none());
            }
        }
    }

    #[test]
    fn precision_orders_recovery_with_the_printed_score_once() {
        for name in [
            "project_ingatan",
            "offworld_office",
            "superconducting_hub",
            "megaprix_qualifier",
        ] {
            let mut scored = roots(&[name]);
            scored.identities[0] = id("haas_bioroid_precision_design").unwrap();
            let agenda = id(name).unwrap();
            let extra = id("palisade").unwrap();
            scored.archive(extra, false);
            scored.servers.sites[3].root[0].advancement = card(agenda).advancement.unwrap();
            let credits = scored.credits[0];
            play(&mut scored, "score");
            assert_eq!(scored.scored[0], [agenda]);
            let order = menu(&scored);
            assert_eq!(order.len(), 2);
            assert_eq!(order[0].corp_score, Some(0));
            assert_eq!(order[1].id, Some(scored.identities[0]));
            for (i, first) in order.into_iter().enumerate() {
                let mut g = scored.clone();
                g.apply(first).unwrap();
                let draw = name == "superconducting_hub";
                if draw && i == 0 {
                    assert_eq!(g.phase, Phase::Agenda);
                    g.apply(
                        menu(&g)
                            .into_iter()
                            .find(|a| a.answer == Some(false))
                            .unwrap(),
                    )
                    .unwrap();
                }
                assert_eq!(g.phase, Phase::Identity);
                let recover = menu(&g)
                    .into_iter()
                    .find(|a| a.archives == Some(0))
                    .unwrap();
                g.apply(recover).unwrap();
                if draw && i == 1 {
                    assert_eq!(g.phase, Phase::Agenda);
                    g.apply(
                        menu(&g)
                            .into_iter()
                            .find(|a| a.answer == Some(false))
                            .unwrap(),
                    )
                    .unwrap();
                }
                assert_eq!(g.phase, Phase::Response);
                assert_eq!(g.deal.corp.hand, [extra]);
                assert_eq!(
                    g.credits[0],
                    credits + if name == "offworld_office" { 7 } else { 0 }
                );
            }
        }
    }

    #[test]
    fn scoring_locks_and_discard_exceptions_expire_at_the_end_of_the_turn() {
        let mut g = roots(&["luminal_transubstantiation", "greenmail"]);
        for s in &mut g.servers.sites[3..] {
            s.root[0].advancement = 3;
        }
        let clicks = g.clicks[0];
        play(&mut g, "score");
        assert_eq!(g.clicks[0], clicks + 3);
        assert!(menu(&g).iter().all(|a| a.kind != "score"));
        g.serial += 2;
        play(&mut g, "score");
        assert_eq!(g.credits[0], 7);

        let mut g = roots(&["midnight_3_arcology"]);
        g.servers.sites[3].root[0].advancement = 4;
        g.deal.draw(true, 4).unwrap();
        play(&mut g, "score");
        assert_eq!(g.deal.corp.hand.len(), 7);
        for later in [false, true] {
            let mut copy = g.clone();
            copy.phase = Phase::Action;
            copy.clicks[0] = 0;
            if later {
                copy.serial += 2;
            }
            play(&mut copy, "end-turn");
            assert_eq!(copy.phase, if later { Phase::Discard } else { Phase::End });
        }
    }

    #[test]
    fn steal_trigger_tags_and_returns_priority_after_a_real_recovery_shuffle() {
        let mut g = roots(&[]);
        let card = id("oracle_thinktank").unwrap();
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.deal.corp.deck.insert(0, card);
        g.run = Some(crate::run::Run::default());
        let r = g.run.as_mut().unwrap();
        r.server = "rd";
        r.central = 1;
        crate::run::begin_access(&mut g).unwrap();
        play(&mut g, "choice");
        assert_eq!((g.tags, g.points[1], g.phase), (1, 1, Phase::Identity));
        assert_eq!(g.run.as_ref().unwrap().visible_access(&g), None);
        let gain = menu(&g)
            .into_iter()
            .find(|a| a.mode == Some("gain"))
            .unwrap();
        g.apply(gain).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.side, Side::Runner);
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = Phase::Action;
        let before = g.deal.chance.counter();
        let len = g.deal.corp.deck.len();
        play(&mut g, "ability");
        assert!(g.scored[1].is_empty() && g.deal.corp.deck.contains(&card));
        assert_eq!((g.tags, g.points[1], g.clicks[0]), (0, 0, 2));
        assert_eq!(g.deal.chance.counter() - before, len as u64);
    }

    #[test]
    fn oracle_recovery_waits_for_synapse_install_before_moving_and_shuffling() {
        let mut g = roots(&[]);
        g.identities[0] = id("synapse_global_faster_than_thought").unwrap();
        g.phase = Phase::Action;
        g.deal.corp.hand = vec![id("daily_quest").unwrap()];
        g.scored[1].push(id("oracle_thinktank").unwrap());
        g.points[1] = 1;
        g.tags = 1;
        let before = g.deal.chance.counter();
        let len = g.deal.corp.deck.len();
        let ability = menu(&g)
            .into_iter()
            .find(|a| a.runner_score == Some(0))
            .unwrap();
        g.apply(ability).unwrap();
        assert_eq!((g.phase, g.tags, g.points[1]), (Phase::Identity, 0, 1));
        assert_eq!(g.deal.chance.counter(), before);
        play(&mut g, "select");
        assert_eq!((g.scored[1].len(), g.deal.corp.deck.len()), (1, len));
        play(&mut g, "choice");
        assert_eq!(
            (g.phase, g.side, g.points[1]),
            (Phase::Response, Side::Corp, 0)
        );
        assert!(g.scored[1].is_empty() && g.deal.corp.hand.is_empty());
        assert_eq!(g.deal.chance.counter() - before, len as u64);
    }

    #[test]
    fn orbital_tags_or_deals_damage_but_winning_agenda_resolves_first() {
        for (tags, grip, points, remaining, reason) in [
            (0, 3, 0, 3, None),
            (1, 5, 0, 1, None),
            (1, 3, 0, 3, Some("flatline")),
            (1, 3, 5, 3, Some("points")),
        ] {
            let mut g = roots(&["orbital_superiority"]);
            g.tags = tags;
            g.points[0] = points;
            g.deal.runner.hand.truncate(grip);
            g.servers.sites[3].root[0].advancement = 5;
            let before = g.deal.chance.counter();
            play(&mut g, "score");
            assert_eq!(g.tags, 1);
            assert_eq!(g.points[0], points + 2);
            assert_eq!(g.reason, reason);
            assert_eq!(g.deal.runner.hand.len(), remaining);
            assert_eq!(g.deal.chance.counter() - before, (grip - remaining) as u64);
        }
    }

    #[test]
    fn regolith_rezzed_under_light_the_fire_can_be_clicked_for_zero_and_trashed() {
        let mut g = roots(&["regolith_mining_license"]);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.rig.fire_start = Some((id("light_the_fire").unwrap(), None));
        crate::run::accepted_toll(&mut g, "remote1").unwrap();
        play(&mut g, "continue");
        play(&mut g, "rez");
        let mine = &g.servers.sites[3].root[0];
        assert!(mine.rezzed && mine.credit == 0);
        crate::run::finish(&mut g);
        assert!(g.run.is_none());

        g.active = Side::Corp;
        g.side = Side::Corp;
        g.phase = Phase::Action;
        g.clicks[0] = 3;
        let credits = g.credits[0];
        play(&mut g, "ability");
        assert_eq!((g.clicks[0], g.credits[0]), (2, credits));
        assert_eq!(g.discard[0], [id("regolith_mining_license").unwrap()]);
        assert_eq!(g.servers.sites.len(), 3);
    }

    #[test]
    fn a_rez_after_runner_pass_restarts_priority_with_corp() {
        let mut g = roots(&["regolith_mining_license"]);
        g.active = Side::Runner;
        g.side = Side::Runner;
        play(&mut g, "continue");
        assert_eq!(g.side, Side::Corp);
        play(&mut g, "rez");
        assert_eq!(g.side, Side::Corp);
        assert!(!g.passed);
        assert_eq!(g.credits[0], 3);
        assert_eq!(g.servers.sites[3].root[0].credit, 15);
        play(&mut g, "continue");
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
        play(&mut g, "continue");
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Action));
        g.active = Side::Corp;
        g.side = Side::Corp;
        for _ in 0..5 {
            g.phase = Phase::Action;
            g.clicks[0] = 3;
            let actions = menu(&g);
            assert_eq!(actions.last().unwrap().kind, "ability");
            play(&mut g, "ability");
            assert_eq!(g.clicks[0], 2);
        }
        assert_eq!(g.credits[0], 18);
        assert_eq!(g.servers.sites.len(), 3);
        assert_eq!(g.discard[0], [id("regolith_mining_license").unwrap()]);
        g.side = Side::Runner;
        assert!(g.visible_discard(Side::Corp).next().unwrap().is_some());
    }

    #[test]
    fn campaign_pays_after_start_passes_and_draws_before_mandatory_draw() {
        let mut g = roots(&["nico_campaign"]);
        g.phase = Phase::Start;
        play(&mut g, "rez");
        for expected in [6, 3] {
            g.phase = Phase::Start;
            play(&mut g, "continue");
            play(&mut g, "continue");
            assert_eq!(g.servers.sites[3].root[0].credit, expected);
        }
        assert_eq!(g.credits[0], 9);
        assert_eq!(g.deal.corp.hand.len(), 2);
        g.deal.corp.deck.truncate(1);
        g.phase = Phase::Start;
        play(&mut g, "continue");
        play(&mut g, "continue");
        assert_eq!(g.credits[0], 12);
        assert_eq!(g.servers.sites.len(), 3);
        assert_eq!(g.deal.corp.hand.len(), 3);
        assert_eq!(g.discard[0], [id("nico_campaign").unwrap()]);
        assert_eq!(g.winner, Some(Side::Runner));
        assert_eq!(g.reason, Some("exhaustion"));
    }

    #[test]
    fn server_order_interleaves_score_and_rez_and_terminal_win_preempts_reactions() {
        let mut g = roots(&["nico_campaign", "offworld_office", "amaze_amusements"]);
        g.servers.sites[4].root[0].advancement = 4;
        let kinds = |g: &Game| menu(g).iter().map(|a| a.kind).collect::<Vec<_>>();
        assert_eq!(kinds(&g), ["rez", "score", "rez", "continue"]);
        g.phase = Phase::End;
        assert_eq!(kinds(&g), ["rez", "rez", "continue"]);
        g.phase = Phase::Start;
        let mut win = g.clone();
        play(&mut g, "score");
        assert_eq!((g.credits[0], g.points[0]), (12, 2));
        assert_eq!(g.servers.sites.len(), 5);
        assert_eq!(g.servers.sites[4].id, "remote3");
        win.points[0] = 5;
        play(&mut win, "score");
        assert_eq!(win.winner, Some(Side::Corp));
        assert_eq!(win.scored[0], [id("offworld_office").unwrap()]);
        assert_eq!((win.credits[0], win.points[0]), (5, 7));
        assert!(win.servers.sites[4].root.is_empty());
    }

    #[test]
    fn azef_pays_before_scoring_and_ob_precedes_even_a_winning_transfer() {
        let mut g = roots(&["regolith_mining_license", "azef_protocol"]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.sites[3].root[0].rezzed = true;
        g.servers.sites[4].root[0].advancement = 3;
        g.deal.runner.hand.clear();
        play(&mut g, "score");
        assert_eq!(menu(&g).len(), 1);
        assert_eq!(menu(&g)[0].site, Some(("remote1", false, 0)));
        play(&mut g, "select");
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(g.points[0], 0);
        assert_eq!(g.discard[0], vec![id("regolith_mining_license").unwrap()]);
        let decline = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(false))
            .unwrap();
        let mut win = g.clone();
        win.points[0] = 5;
        win.apply(decline).unwrap();
        assert_eq!(win.reason, Some("points"));
        g.apply(decline).unwrap();
        assert_eq!(g.points[0], 2);
        assert_eq!(g.reason, Some("flatline"));
    }

    #[test]
    fn sacrifice_zone_is_optional_each_success_until_an_advancement_is_spent() {
        let mut g = roots(&["sacrifice_zone_expansion"]);
        g.deal.corp.hand.push(id("ping").unwrap());
        g.servers.sites[3].root[0].advancement = 2;
        g.active = Side::Runner;
        g.side = Side::Runner;
        let hand = g.deal.runner.hand.len();
        for answer in [Some(false), Some(true), None] {
            let mut run = crate::run::Run::default();
            run.server = "hq";
            g.run = Some(run);
            crate::run::breach(&mut g).unwrap();
            if let Some(value) = answer {
                assert_eq!(g.phase, Phase::RootChoice);
                assert_eq!(g.side, Side::Corp);
                g.apply(
                    menu(&g)
                        .into_iter()
                        .find(|a| a.answer == Some(value))
                        .unwrap(),
                )
                .unwrap();
            }
            assert_eq!(g.phase, Phase::Access);
            assert_eq!(g.side, Side::Runner);
            assert_eq!(
                g.deal.runner.hand.len(),
                hand - usize::from(answer != Some(false))
            );
            g.apply(
                menu(&g)
                    .into_iter()
                    .find(|a| a.access == Some("leave"))
                    .unwrap(),
            )
            .unwrap();
            assert!(g.run.is_none());
        }
        assert_eq!(g.servers.sites[3].root[0].advancement, 1);
    }

    #[test]
    fn sacrifice_zone_orders_copies_and_resumes_after_a_damage_reaction() {
        for first in [0, 1] {
            let mut g = roots(&["sacrifice_zone_expansion"; 2]);
            g.deal.corp.hand.push(id("ping").unwrap());
            g.deal.runner.hand = vec![id("strike_fund").unwrap()];
            let sites = [("remote1", false, 0), ("remote2", false, 0)];
            for site in sites {
                g.servers.get_mut(site).unwrap().advancement = 2;
            }
            g.active = Side::Runner;
            g.side = Side::Runner;
            let breach = |g: &mut Game| {
                let mut run = crate::run::Run::default();
                run.server = "hq";
                g.run = Some(run);
                crate::run::breach(g).unwrap();
            };
            let answer = |g: &mut Game, yes: bool| {
                let a = menu(g).into_iter().find(|a| a.answer == Some(yes)).unwrap();
                g.apply(a).unwrap();
            };
            breach(&mut g);
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            for (a, site) in order.iter().zip(sites) {
                assert_eq!(a.site, Some(site));
                assert_eq!(a.purpose, Some("order"));
                assert_eq!(a.trigger, Some("success"));
            }
            g.apply(order[first]).unwrap();
            answer(&mut g, true);
            assert_eq!((g.phase, g.side), (Phase::Damage, Side::Runner));
            assert_eq!(g.servers.get(sites[first]).unwrap().advancement, 1);
            answer(&mut g, true);
            assert_eq!((g.phase, g.side), (Phase::RootChoice, Side::Corp));
            answer(&mut g, false);
            assert_eq!(g.phase, Phase::Access);
            let leave = menu(&g)
                .into_iter()
                .find(|a| a.access == Some("leave"))
                .unwrap();
            g.apply(leave).unwrap();

            // Only the copy that declined can still fire on this turn.
            breach(&mut g);
            assert_eq!(g.phase, Phase::RootChoice);
            answer(&mut g, true);
            assert_eq!(g.servers.get(sites[1 - first]).unwrap().advancement, 1);
            assert_eq!(g.reason, Some("flatline"));
        }
    }

    #[test]
    fn argus_orders_with_daily_quest_and_only_pays_before_lethal_damage_if_chosen_first() {
        for ice in [false, true] {
            let mut g = roots(&["daily_quest"]);
            if ice {
                g.deal.corp.hand.push(id("ping").unwrap());
                g.phase = Phase::Action;
                let install = menu(&g)
                    .into_iter()
                    .find(|a| a.server == Some("remote1"))
                    .unwrap();
                g.apply(install).unwrap();
            }
            g.servers.sites[3].root[0].rezzed = true;
            g.active = Side::Runner;
            g.side = Side::Runner;
            g.deal.runner.hand.clear();
            g.servers.removed.push(id("spin_doctor").unwrap());
            g.delayed.lockdown = Some(id("argus_crackdown").unwrap());
            let mut run = crate::run::Run::default();
            run.server = "remote1";
            g.run = Some(run);
            let before = g.credits[1];
            crate::run::breach(&mut g).unwrap();
            assert_eq!(g.credits[1], before);
            let actions = menu(&g);
            assert_eq!(actions.len(), 2);
            assert_eq!(actions[0].site, Some(("remote1", false, 0)));
            assert_eq!(actions[1].corp_other, Some(1));
            for a in actions {
                let mut b = g.clone();
                b.apply(a).unwrap();
                assert_eq!(b.winner, ice.then_some(Side::Corp));
                assert_eq!(
                    b.credits[1],
                    before + if !ice || a.site.is_some() { 2 } else { 0 }
                );
            }
        }
    }

    fn letheia_trash(ob: bool) -> Game {
        let mut g = roots(&["letheia_nisei"]);
        if ob {
            g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        }
        let mut upgrade = g.servers.sites[3].root.pop().unwrap();
        upgrade.rezzed = true;
        g.servers.sites[0].root.push(upgrade);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.deal.corp.hand.push(id("ping").unwrap());
        let mut run = crate::run::Run::default();
        run.server = "hq";
        g.run = Some(run);
        crate::run::breach(&mut g).unwrap();
        for n in [0, 1] {
            let bid = menu(&g)
                .into_iter()
                .find(|a| a.contribution == Some(n))
                .unwrap();
            g.apply(bid).unwrap();
        }
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(true))
            .unwrap();
        g.apply(trash).unwrap();
        assert_eq!(g.discard[0], [id("letheia_nisei").unwrap()]);
        g
    }

    #[test]
    fn letheia_waits_for_ob_and_uses_the_ice_count_before_the_trash() {
        let mut g = letheia_trash(true);
        assert_eq!((g.phase, g.side), (Phase::Identity, Side::Corp));
        assert_eq!(crate::identity::run_phase(&g), "approach-server");
        let rime = id("rime").unwrap();
        g.deal.corp.deck = vec![rime];
        for decision in menu(&g) {
            let mut b = g.clone();
            b.apply(decision).unwrap();
            if decision.answer == Some(true) {
                let ice = menu(&b).into_iter().find(|a| a.id == Some(rime)).unwrap();
                b.apply(ice).unwrap();
                let dest = menu(&b)
                    .into_iter()
                    .find(|a| a.server == Some("hq"))
                    .unwrap();
                b.apply(dest).unwrap();
                assert!(b.servers.sites[0].ice[0].rezzed);
            } else {
                assert_eq!(b.deal.corp.deck, [rime]);
            }
            assert_eq!(b.side, Side::Runner);
            assert_eq!(b.run.as_ref().unwrap().position, 0);
            let options = menu(&b);
            assert_eq!(options.len(), 2);
            assert!(options.iter().all(|a| a.purpose == Some("jackOut")));
            b.apply(
                options
                    .into_iter()
                    .find(|a| a.answer == Some(false))
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(b.phase, Phase::Access);
        }
    }

    #[test]
    fn spin_doctor_exhaustion_keeps_the_interrupted_approach_window() {
        let mut g = roots(&["spin_doctor"]);
        g.deal.corp.hand.push(id("ping").unwrap());
        g.phase = Phase::Action;
        let hq = |g: &Game| {
            menu(g)
                .into_iter()
                .find(|a| a.server == Some("hq"))
                .unwrap()
        };
        g.apply(hq(&g)).unwrap();
        g.deal.corp.deck.truncate(1);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.apply(hq(&g)).unwrap();
        for _ in 0..3 {
            play(&mut g, "continue");
        }
        assert_eq!(g.phase, Phase::ApproachIce);
        let doctor = menu(&g)
            .into_iter()
            .find(|a| a.id == id("spin_doctor").ok() && a.kind == "rez")
            .unwrap();
        g.apply(doctor).unwrap();
        assert_eq!(g.reason, Some("exhaustion"));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "approach-ice"
        );
    }

    #[test]
    fn letheia_without_ice_resumes_success_or_allows_jacking_out() {
        let g = letheia_trash(false);
        for decision in menu(&g) {
            assert_eq!(decision.purpose, Some("jackOut"));
            let mut b = g.clone();
            b.apply(decision).unwrap();
            assert_eq!(b.success, decision.answer == Some(false));
            assert_eq!(
                b.phase,
                if b.success {
                    Phase::Access
                } else {
                    Phase::Response
                }
            );
        }
    }

    #[test]
    fn daily_quest_pays_only_at_its_selected_position_in_success_order() {
        let mut g = roots(&["daily_quest", "kingmaking"]);
        g.identities[0] = id("pravdivost_consulting_political_solutions").unwrap();
        g.servers.sites[3].root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        let mut run = crate::run::Run::default();
        run.server = "remote1";
        g.run = Some(run);
        let previous = g.credits[1];
        crate::run::breach(&mut g).unwrap();
        assert_eq!(g.credits[1], previous);
        assert_eq!(menu(&g).len(), 2);
        for a in menu(&g) {
            let mut branch = g.clone();
            assert_eq!(a.trigger, Some("success"));
            branch.apply(a).unwrap();
            assert_eq!(
                branch.credits[1],
                previous + if a.site.is_some() { 2 } else { 0 }
            );
            play(&mut branch, "select");
            assert_eq!(branch.credits[1], previous + 2);
            assert_eq!(branch.phase, Phase::Access);
            assert_eq!(branch.servers.sites[4].root[0].advancement, 1);
        }
    }

    #[test]
    fn kingmaking_adds_a_small_agenda_without_triggering_its_printed_ability() {
        let mut g = roots(&["kingmaking"]);
        g.servers.sites[3].root[0].advancement = 4;
        let hub = id("superconducting_hub").unwrap();
        let big = id("send_a_message").unwrap();
        g.deal.corp.deck = vec![big, hub];
        play(&mut g, "score");
        let before = g.points[0];
        assert_eq!(menu(&g).len(), 4);
        let mut short = g.clone();
        short.apply(menu(&short)[3]).unwrap();
        assert_eq!(short.winner, Some(Side::Runner));
        assert_eq!(short.reason, Some("exhaustion"));
        assert!(short.deal.corp.hand.is_empty());
        g.apply(menu(&g)[2]).unwrap();
        assert_eq!(menu(&g).len(), 2);
        assert_eq!(menu(&g)[0].hand, Some(1));
        let mut win = g.clone();
        win.points[0] = 6;
        play(&mut win, "select");
        assert_eq!(win.winner, Some(Side::Corp));
        play(&mut g, "select");
        assert_eq!(g.deal.corp.hand, vec![big]);
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.points[0], before + 1);
        assert_eq!(g.scored_this_turn, before as u8);
    }

    #[test]
    fn dream_search_shuffles_even_when_no_agenda_is_taken_and_masks_deck_slots() {
        let mut g = roots(&["let_them_dream"]);
        g.servers.sites[3].root[0].advancement = 4;
        let small = id("superconducting_hub").unwrap();
        let big = id("send_a_message").unwrap();
        let ice = id("ping").unwrap();
        g.deal.corp.deck = vec![small, ice, big, small];
        play(&mut g, "score");
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(menu(&g).len(), 4);
        assert!(menu(&g).iter().all(|a| a.deck_position.is_none()));
        let mut declined = g.clone();
        let before = g.deal.chance.counter();
        declined.apply(menu(&declined)[3]).unwrap();
        assert_eq!(declined.phase, Phase::Response);
        assert_eq!(declined.deal.chance.counter(), before + 3);
        let selected = menu(&g)
            .into_iter()
            .find(|a| a.stack_slot == Some(3))
            .unwrap();
        g.apply(selected).unwrap();
        assert_eq!(agendas::focus(&g)["id"], "superconducting_hub");
        assert_eq!(g.deal.corp.deck, declined.deal.corp.deck);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.deal.corp.hand, [small]);
        assert_eq!(g.deal.corp.deck.len(), 3);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn issuaq_counts_an_older_agenda_only_without_a_basic_advance_this_turn() {
        let mut g = roots(&["blood_in_the_water"]);
        g.identities[0] = id("issuaq_adaptics_sustaining_diversity").unwrap();
        g.serial += 2;
        g.servers.sites[3].root[0].advancement = 5;
        let mut advanced = g.clone();
        advanced.servers.sites[3].root[0].extra.last_advance = Some(g.serial);
        play(&mut advanced, "score");
        assert_eq!([Side::Corp, Side::Runner].map(|s| advanced.goal(s)), [7, 7]);
        g.points[0] = 4;
        play(&mut g, "score");
        assert_eq!([Side::Corp, Side::Runner].map(|s| g.goal(s)), [6, 7]);
        assert_eq!(g.winner, Some(Side::Corp));
    }

    #[test]
    fn hub_draw_is_optional_and_the_original_window_resumes() {
        let mut g = roots(&["superconducting_hub"]);
        g.phase = Phase::Start;
        g.servers.sites[3].root[0].advancement = 3;
        let mut win = g.clone();
        play(&mut g, "score");
        assert_eq!(g.phase, Phase::Agenda);
        assert_eq!(g.points[0], 1);
        assert_eq!(hand_limit(&g), 7);
        assert_eq!(menu(&g), [draw_choice(true), draw_choice(false)]);
        assert_eq!(
            g.servers.agenda_focus(),
            serde_json::json!({"id":"superconducting_hub","advancement":3})
        );
        let mut no = g.clone();
        no.apply(draw_choice(false)).unwrap();
        assert!(no.deal.corp.hand.is_empty());
        assert_eq!(no.phase, Phase::Start);
        let mut short = g.clone();
        short.deal.corp.deck.truncate(1);
        short.apply(draw_choice(true)).unwrap();
        assert_eq!(short.winner, Some(Side::Runner));
        assert_eq!(short.reason, Some("exhaustion"));
        assert!(short.deal.corp.hand.is_empty());
        g.apply(draw_choice(true)).unwrap();
        assert_eq!(g.deal.corp.hand.len(), 2);
        assert_eq!(g.phase, Phase::Start);
        assert_eq!(g.servers.agenda_id(), None);
        win.points[0] = 6;
        play(&mut win, "score");
        assert_eq!(win.winner, Some(Side::Corp));
        assert_eq!(win.servers.agenda_id(), None);
        assert_eq!(hand_limit(&win), 7);
    }

    #[test]
    fn message_offers_only_unrezzed_ice_in_server_order_despite_zero_credits() {
        let mut g = roots(&["send_a_message", "karuna", "palisade"]);
        g.credits[0] = 0;
        g.servers.sites[3].root[0].advancement = 5;
        let mut skip = g.clone();
        skip.servers.sites[4].ice[0].rezzed = true;
        skip.servers.sites[5].ice[0].rezzed = true;
        play(&mut skip, "score");
        assert_eq!(skip.phase, Phase::Response);
        assert_eq!(skip.servers.agenda_id(), None);
        play(&mut g, "score");
        let actions = menu(&g);
        assert_eq!(actions.len(), 3);
        assert_eq!(actions[0].site, Some(("remote2", true, 0)));
        assert_eq!(actions[1].site, Some(("remote3", true, 0)));
        assert_eq!(actions[2], decline_rez());
        let mut decline = g.clone();
        decline.apply(decline_rez()).unwrap();
        assert_eq!(decline.phase, Phase::Response);
        assert!(!decline.servers.sites[3].ice[0].rezzed);
        g.apply(actions[1]).unwrap();
        assert!(g.servers.sites[4].ice[0].rezzed);
        assert_eq!(g.credits[0], 0);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn ordered_companion_income_then_free_rez_returns_to_runner_response() {
        let mut g = roots(&["tithe"]);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.credits[1] = 20;
        g.clicks[1] = 4;
        g.deal.runner.hand = ["paladin_poemu", "trickster_taka"]
            .map(|k| id(k).unwrap())
            .to_vec();
        for _ in 0..2 {
            play(&mut g, "play");
            play(&mut g, "continue");
            play(&mut g, "continue");
        }
        g.deal.corp.deck.insert(0, id("send_a_message").unwrap());
        let run = menu(&g)
            .into_iter()
            .find(|a| a.kind == "run" && a.server == Some("rd"))
            .unwrap();
        g.apply(run).unwrap();
        for _ in 0..7 {
            play(&mut g, "continue");
        }
        play(&mut g, "choice");
        assert_eq!(g.phase, Phase::Trigger);
        for order in menu(&g) {
            let mut branch = g.clone();
            branch.apply(order).unwrap();
            assert_eq!(branch.phase, Phase::Agenda);
            assert_eq!(branch.side, Side::Corp);
            for answer in menu(&branch) {
                let mut resolved = branch.clone();
                resolved.apply(answer).unwrap();
                assert_eq!(resolved.phase, Phase::Response);
                assert_eq!(resolved.side, Side::Runner);
                assert!(resolved.run.is_none());
                assert!(resolved.rig.pieces.iter().all(|p| p.credit == 1));
            }
        }
    }

    #[test]
    fn stolen_message_resumes_the_breach_at_the_remaining_archive_card() {
        let mut g = roots(&["tithe"]);
        let message = id("send_a_message").unwrap();
        let office = id("offworld_office").unwrap();
        g.archive(message, false);
        g.archive(office, false);
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        let run = menu(&g)
            .into_iter()
            .find(|a| a.kind == "run" && a.server == Some("archives"))
            .unwrap();
        g.apply(run).unwrap();
        for _ in 0..16 {
            if g.phase == Phase::SelectAccess {
                break;
            }
            play(&mut g, "continue");
        }
        let access = menu(&g)
            .into_iter()
            .find(|a| a.archives == Some(0))
            .unwrap();
        g.apply(access).unwrap();
        let mut win = g.clone();
        win.points[1] = 4;
        play(&mut win, "choice");
        assert_eq!(win.winner, Some(Side::Runner));
        assert_eq!(win.servers.agenda_id(), None);
        play(&mut g, "choice");
        assert_eq!((g.phase, g.side), (Phase::Agenda, Side::Corp));
        assert_eq!(g.scored[1], [message]);
        assert_eq!(g.servers.agenda_id(), Some(message));
        assert_eq!(g.run.as_ref().unwrap().slot, None);
        play(&mut g, "select");
        assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.focused(&g)), (2, 2, Some(office)));
        assert!(g.servers.sites[3].ice[0].rezzed);
        play(&mut g, "choice");
        assert!(g.run.is_none());
        assert_eq!(g.scored[1], [message, office]);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn campaigns_resolve_in_chosen_order_before_the_mandatory_draw() {
        let mut g = roots(&["nico_campaign"; 3]);
        g.credits[0] = 6;
        g.phase = Phase::Start;
        for _ in 0..3 {
            play(&mut g, "rez");
        }
        g.servers.sites[4].root[0].credit = 3;
        play(&mut g, "continue");
        play(&mut g, "continue");
        let offered = menu(&g);
        assert_eq!(
            (g.phase, g.side, g.credits[0]),
            (Phase::CorpTrigger, Side::Corp, 0)
        );
        assert_eq!(
            offered
                .iter()
                .map(|a| a.site.unwrap().0)
                .collect::<Vec<_>>(),
            ["remote1", "remote2", "remote3"]
        );
        assert!(
            offered
                .iter()
                .all(|a| a.trigger == Some("turnStart") && a.purpose == Some("order"))
        );
        let mut empty = g.clone();
        empty.deal.corp.deck.clear();
        empty.apply(offered[1]).unwrap();
        assert_eq!(
            (empty.credits[0], empty.winner, empty.reason),
            (3, Some(Side::Runner), Some("exhaustion"))
        );
        g.apply(offered[1]).unwrap();
        assert_eq!((g.credits[0], g.hand(Side::Corp).len()), (3, 1));
        assert_eq!(menu(&g), [offered[0], offered[2]]);
        assert!(g.apply(offered[1]).is_err());
        g.apply(offered[2]).unwrap();
        assert_eq!(
            (g.phase, g.credits[0], g.hand(Side::Corp).len()),
            (Phase::Response, 9, 2)
        );
        assert_eq!(g.servers.sites[3].root[0].credit, 6);
        assert_eq!(g.servers.sites[4].root[0].credit, 6);
        assert_eq!(g.discard[0], [id("nico_campaign").unwrap()]);
    }
}

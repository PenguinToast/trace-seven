//! Starter and boosted root actions. A paid action keeps priority with its
//! controller. Game owns the pass count and the next response window.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::{Installed, Site, roots};

pub fn hand_limit(g: &Game) -> usize {
    5 + usize::from(card(g.identities[0]).id == "haas_bioroid_precision_design")
        + 2 * g.scored[0]
            .iter()
            .filter(|&&id| card(id).id == "superconducting_hub")
            .count()
}

pub(crate) fn option(g: &Game, site: Site, p: &Installed) -> Option<Action> {
    if g.side != Side::Corp || site.1 {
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
            || g.servers.teia_no_score(site, g.serial)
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
            "daily_quest" if g.active != Side::Corp || g.phase != Phase::Response => return None,
            "front_company" if g.active != Side::Corp => return None,
            "plutus" if g.deal.corp.hand.len() < 3 && g.scored[0].is_empty() => return None,
            "hype_machine" if g.servers.agenda_turn == Some(g.serial) => 0,
            _ => c.cost.unwrap_or(0),
        };
        if p.rezzed || fee > g.credits[0] {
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
            }
        }
    }
    roots::paid_options(g, out);
}

fn score(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let c = card(id);
    let points = c.points.ok_or("Missing agenda points")? as u8;
    let win = g.points[0] + points >= g.goals[0];
    let intrinsic = match c.id.as_str() {
        "offworld_office" | "send_a_message" | "superconducting_hub" | "orbital_superiority" => {
            true
        }
        "blood_in_the_water"
        | "freedom_of_information"
        | "ontological_dependence"
        | "regulatory_capture"
        | "sacrifice_zone_expansion"
        | "slash_and_burn_agriculture"
        | "vulnerability_audit" => false,
        _ => return Err("Unsupported agenda on score"),
    };
    if !win {
        if roots::active(g, Some(site.0), "malapert_data_vault") {
            return Err("Unsupported Malapert score search");
        }
        match card(g.identities[0]).id.as_str() {
            "haas_bioroid_precision_design" if intrinsic => {
                return Err("Unsupported score trigger ordering");
            }
            "issuaq_adaptics_sustaining_diversity" | "poetri_luxury_brands_all_the_rage" => {
                return Err("Unsupported score identity");
            }
            "the_zwicky_group_invisible_hands" if c.id == "offworld_office" => {
                return Err("Unsupported score credit trigger");
            }
            _ => {}
        }
    }
    // The victory check interrupts the score before reactions and remote
    // cleanup. In particular, a winning Offworld Office pays no credits.
    g.servers.remove_root(site, !win);
    g.scored[0].push(id);
    g.points[0] += points;
    g.scored_this_turn += points;
    g.servers.agenda_turn = Some(g.serial);
    if win {
        g.phase = Phase::Finished;
        g.winner = Some(Side::Corp);
        g.reason = Some("points");
    } else if c.id == "offworld_office" {
        g.credits[0] += 7;
    } else if c.id == "orbital_superiority" {
        if g.tags > 0 {
            crate::encounter::damage(g, 4);
        } else {
            crate::identity::check_tag_install(g)?;
            if card(g.identities[0]).id == "nbn_reality_plus" {
                return Err("Unsupported tag bonus on score");
            }
            g.tags += 1;
        }
    } else if intrinsic {
        offer_agenda(g, id);
    }
    if g.winner.is_none() && g.phase != Phase::Agenda {
        crate::identity::after_score(g)?;
    }
    Ok(())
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

/// Called only after the agenda was transferred and the win checked. The old
/// slot is no longer a valid reference into the accessed pile. Preserve the
/// remaining breach and its ordinal, then resume it after the Corp answers.
pub fn on_steal(g: &mut Game, id: CardId) -> bool {
    g.servers.agenda_turn = Some(g.serial);
    if card(id).id != "send_a_message" || !offer_agenda(g, id) {
        return false;
    }
    g.run.as_mut().unwrap().slot = None;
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
    let Some(id) = g.servers.agenda_id() else {
        return;
    };
    if card(id).id == "superconducting_hub" {
        out.extend([draw_choice(true), draw_choice(false)]);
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
    if card(id).id == "superconducting_hub" {
        let answer = a.answer.ok_or("Missing draw decision")?;
        if a != draw_choice(answer) {
            return Err("Invalid draw decision");
        }
        if answer && g.deal.draw(true, 2).is_err() {
            g.servers.agenda = None;
            g.winner = Some(Side::Runner);
            g.reason = Some("exhaustion");
            g.phase = Phase::Finished;
            return Ok(());
        }
    } else if a != decline_rez() {
        let site = a.site.ok_or("No free rez target")?;
        let q = g.servers.get(site).ok_or("Unknown free rez target")?;
        if !site.1 || a.kind != "select" || a.id != Some(q.id) || q.rezzed {
            return Err("Invalid free rez target");
        }
        crate::servers::check_ice_rez(g, q.id)?;
        g.servers.get_mut(site).unwrap().rezzed = true;
        crate::servers::after_ice_rez(g, site)?;
    }
    g.servers.agenda = None;
    g.phase = resume;
    if resume == Phase::Access {
        g.side = Side::Runner;
        crate::run::next(g)?;
    } else {
        crate::identity::after_score(g)?;
    }
    Ok(())
}

fn withdraw(g: &mut Game, site: Site) -> bool {
    let p = g.servers.get_mut(site).unwrap();
    let amount = p.credit.min(3);
    g.credits[0] += i16::from(amount);
    p.credit -= amount;
    if p.credit > 0 {
        return false;
    }
    let trashed = g.servers.remove_root(site, true);
    g.archive(trashed.id, true);
    true
}

pub fn apply(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let site = a.site.ok_or("Missing Corp source")?;
    let p = g.servers.get(site).ok_or("Unknown Corp source")?;
    if option(g, site, p) != Some(a) {
        return Err("Invalid Corp window action");
    }
    match a.kind {
        "score" => score(g, site)?,
        "rez" => roots::rez(g, site, a.credit_cost.unwrap())?,
        "ability" if card(p.id).id == "regolith_mining_license" => {
            g.clicks[0] -= 1;
            withdraw(g, site);
        }
        "ability" => roots::activate(g, a)?,
        _ => return Err("Invalid Corp action"),
    }
    Ok(())
}

/// After the start priority window and before the mandatory draw. Multiple
/// campaigns ask for an ordering even if each would pay the same amount.
pub fn start(g: &mut Game) -> Result<(), &'static str> {
    roots::start(g)?;
    if g.winner.is_some() || g.phase == Phase::RootChoice {
        return Ok(());
    }
    for s in &g.servers.sites {
        for (i, p) in s.root.iter().enumerate() {
            if p.rezzed && card(p.id).id == "nico_campaign" {
                g.servers.campaigns.push((s.id, false, i));
            }
        }
    }
    if g.servers.campaigns.len() > 1 {
        g.phase = Phase::CorpTrigger;
    } else if let Some(site) = g.servers.campaigns.pop() {
        payout(g, site);
    }
    Ok(())
}

fn payout(g: &mut Game, site: Site) {
    if withdraw(g, site) && g.deal.draw(true, 1).is_err() {
        g.servers.campaigns.clear();
        g.phase = Phase::Finished;
        g.winner = Some(Side::Runner);
        g.reason = Some("exhaustion");
    }
}

fn campaign_trigger(g: &Game, site: Site) -> Action {
    Action {
        kind: "choice",
        id: Some(g.servers.get(site).unwrap().id),
        site: Some(site),
        purpose: Some("order"),
        trigger: Some("turnStart"),
        ..Action::default()
    }
}

pub fn triggers(g: &Game, out: &mut Vec<Action>) {
    out.extend(
        g.servers
            .campaigns
            .iter()
            .map(|&site| campaign_trigger(g, site)),
    );
}

pub fn apply_trigger(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let index = g
        .servers
        .campaigns
        .iter()
        .position(|&site| campaign_trigger(g, site) == a)
        .ok_or("Invalid campaign trigger")?;
    let site = g.servers.campaigns.remove(index);
    payout(g, site);
    // The last remaining trigger is automatic. A final payout can exhaust
    // R&D before another campaign or the mandatory draw gets to resolve.
    if g.servers.campaigns.len() == 1 {
        let last = g.servers.campaigns.pop().unwrap();
        payout(g, last);
    }
    if g.servers.campaigns.is_empty() && g.winner.is_none() {
        g.after_start();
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

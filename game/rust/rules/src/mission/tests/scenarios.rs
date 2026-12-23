//! Story regressions drive the same deal, turn and access windows as ordinary
//! games. A neutral list keeps incidental card abilities out of the deadlines.
use super::*;
use crate::{Action, Deck, Finish};

fn scenario(name: &str) -> Game {
    let deck = |identity, filler, n| Deck {
        identity: id(identity).unwrap(),
        format: "open".into(),
        copies: vec![id(filler).unwrap(); n],
    };
    let mut g = Game::recorded_deal(
        "mission",
        [
            deck("the_syndicate_profit_over_principle", "hedge_fund", 40),
            deck("the_catalyst_convention_breaker", "sure_gamble", 30),
        ],
        Some((Mission::new(name).unwrap(), Default::default())),
    )
    .unwrap();
    g.apply(Action::Keep).unwrap();
    g.apply(Action::Keep).unwrap();
    for _ in 0..10 {
        if g.phase == Phase::Action {
            g.corp.credits = 30;
            g.runner.credits = 30;
            return g;
        }
        g.apply(Continue).unwrap();
    }
    panic!("No opening action");
}

fn next_turn(g: &mut Game) {
    let start = g.serial;
    for _ in 0..50 {
        if g.winner.is_some() || (g.serial != start && g.phase == Phase::Action) {
            return;
        }
        let legal = g.actions();
        let action = [Action::EndTurn, Action::Credit, Continue]
            .into_iter()
            .find(|a| legal.contains(a))
            .unwrap_or_else(|| legal[0].clone());
        g.apply(action).unwrap();
    }
    panic!("Turn did not end");
}

fn finish_run(g: &mut Game) {
    for _ in 0..50 {
        if g.winner.is_some() || (g.run.is_none() && g.phase != Phase::Response) {
            return;
        }
        let legal = g.actions();
        let action = [
            Continue,
            Encounter(Choice::Steal),
            Encounter(Choice::Leave),
            Answer(false),
        ]
        .into_iter()
        .find(|a| legal.contains(a))
        .unwrap_or_else(|| legal[0].clone());
        g.apply(action).unwrap();
    }
    panic!("Run on {:?} did not end", g.run.as_ref().map(|r| &r.server));
}

fn access(g: &mut Game, site: &str) {
    assert!(g.winner.is_none());
    g.apply(Run(site.into())).unwrap();
    finish_run(g);
}

fn archive(g: &mut Game, name: &str) {
    let card = g.create_copy(id(name).unwrap()).unwrap();
    g.corp.discard.push(card);
}

#[test]
fn receipt_requires_hq_and_waits_for_both_archives_accesses() {
    let mut g = scenario("receipt");
    next_turn(&mut g);
    access(&mut g, "archives");
    g.apply(Run("hq".into())).unwrap();
    let jack = Encounter(Choice::JackOut);
    for _ in 0..20 {
        if g.actions().contains(&jack) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    g.apply(jack).unwrap();
    finish_run(&mut g);
    assert_eq!(progress(&g), Progress::Receipt([0]));
    access(&mut g, "hq");
    assert_eq!(g.mission_view().unwrap().targets, ["archives"]);
    archive(&mut g, "offworld_office");
    archive(&mut g, "offworld_office");
    g.apply(Run("archives".into())).unwrap();
    let mut accesses = 0;
    for _ in 0..30 {
        if g.winner.is_some() {
            break;
        }
        assert_eq!(progress(&g), Progress::Receipt([1]));
        let menu = g.actions();
        if menu.contains(&Encounter(Choice::Steal)) {
            accesses += 1;
            if accesses == 2 {
                g = restore_match(&g);
            }
        }
        g.apply(if menu.contains(&Continue) {
            Continue
        } else {
            menu[0].clone()
        })
        .unwrap();
    }
    assert_eq!(accesses, 2);
    assert_eq!(g.runner.points, 4);
    assert!(!matches!(
        g.outcome.as_deref().map(|o| &o.detail),
        Some(Finish::Agenda { .. })
    ));
    assert_eq!(progress(&g), Progress::Receipt([2]));
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.reason.as_deref(), Some("missionComplete"));
}

fn restore_match(g: &Game) -> Game {
    let mut restored: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    restored.bind("mission", ["open"; 2]).unwrap();
    assert_eq!(restored.actions(), g.actions());
    restored
}

#[test]
fn terms_counts_one_breach_each_round_and_resets_at_corp_start() {
    let mut g = scenario("terms");
    for round in 1..=3 {
        assert_eq!(progress(&g), Progress::Terms(round - 1, 0));
        next_turn(&mut g);
        access(&mut g, "rd");
        if round < 3 {
            access(&mut g, "rd");
        }
        assert_eq!(progress(&g), Progress::Terms(round, 1));
        next_turn(&mut g);
    }
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn license_needs_an_hq_breach_and_no_tags_at_the_same_runner_turn_end() {
    let mut g = scenario("license");
    next_turn(&mut g);
    g.corp.deck[0].id = id("offworld_office").unwrap();
    access(&mut g, "rd");
    access(&mut g, "hq");
    g.tag(1).unwrap();
    g.settle().unwrap();
    assert_eq!(progress(&g), Progress::License(2, 1, 1));
    next_turn(&mut g);
    next_turn(&mut g);
    g.apply(Action::RemoveTag).unwrap();
    assert_eq!(progress(&g), Progress::License(2, 0, 0));
    next_turn(&mut g);
    next_turn(&mut g);
    access(&mut g, "hq");
    assert_eq!(g.winner, None);
    next_turn(&mut g);
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn a_third_protected_breach_loses_vault_clinic_or_seal() {
    for (name, target) in [("vault", "hq"), ("clinic", "rd"), ("seal", "archives")] {
        let mut g = scenario(name);
        next_turn(&mut g);
        access(&mut g, if target == "hq" { "rd" } else { "hq" });
        for n in 1..=3 {
            access(&mut g, target);
            assert_eq!(
                progress(&g),
                match name {
                    "vault" => Progress::Vault(0, n),
                    "clinic" => Progress::Clinic(0, n),
                    _ => Progress::Seal(0, n),
                }
            );
        }
        assert_eq!(g.winner, Some(Runner));
        assert_eq!(g.reason.as_deref(), Some("missionBreach"));
    }
}

#[test]
fn vault_defense_counts_six_complete_runner_turns() {
    let mut g = scenario("vault");
    for i in 0..6 {
        next_turn(&mut g);
        assert_eq!(progress(&g), Progress::Vault(i, 0));
        assert_eq!(g.winner, None);
        next_turn(&mut g);
    }
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(progress(&g), Progress::Vault(6, 0));
}

#[test]
fn photo_checks_archive_size_before_the_steal_changes_it() {
    let mut g = scenario("photo");
    next_turn(&mut g);
    while g.corp.discard.len() < 6 {
        archive(&mut g, "hedge_fund");
    }
    access(&mut g, "archives");
    assert_eq!(g.winner, None);
    archive(&mut g, "offworld_office");
    access(&mut g, "archives");
    assert_eq!(g.corp.discard.len(), 6);
    assert_eq!(progress(&g), Progress::Photo([7]));
    assert_eq!(g.winner, Some(Runner));
}

fn prevent_one(g: &mut Game, n: u8) {
    assert_eq!(g.winner, None);
    let uid = install(g, "decoy");
    g.tag(n.into()).unwrap();
    g.settle().unwrap();
    g.apply(Answer(true)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
}

#[test]
fn fraud_records_landed_tags_despite_removal_in_either_score_order() {
    let mut g = scenario("fraud");
    prevent_one(&mut g, 3);
    g.remove_tags_by(Runner, 2).unwrap();
    g.settle().unwrap();
    scored(&mut g, "offworld_office", "remote1");
    assert_eq!(progress(&g), Progress::Fraud(2, 1));
    prevent_one(&mut g, 2);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.winner, Some(Corp));
    let mut g = scenario("fraud");
    prevent_one(&mut g, 4);
    assert_eq!(progress(&g), Progress::Fraud(3, 0));
    scored(&mut g, "offworld_office", "remote1");
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn renew_needs_points_and_all_centrals_while_seal_needs_four_points() {
    let mut g = scenario("renew");
    next_turn(&mut g);
    for site in ["rd", "archives", "hq"] {
        access(&mut g, site);
    }
    assert_eq!(progress(&g), Progress::Renew(1, 1, 1, 0));
    g.corp.deck[0].id = id("send_a_message").unwrap();
    access(&mut g, "rd");
    assert_eq!(g.winner, Some(Runner));

    let mut g = scenario("seal");
    scored(&mut g, "offworld_office", "remote1");
    assert_eq!(progress(&g), Progress::Seal(2, 0));
    scored(&mut g, "offworld_office", "remote2");
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn timed_objectives_end_only_after_the_final_turn() {
    for (name, turns, winner) in [("renew", 20, Corp), ("seal", 15, Runner)] {
        let mut g = scenario(name);
        for _ in 0..turns {
            assert_eq!(g.winner, None);
            next_turn(&mut g);
        }
        assert_eq!(g.winner, Some(winner));
        assert_eq!(g.reason.as_deref(), Some("missionDeadline"));
    }
}

#[test]
fn an_off_site_pinhole_trash_counts_only_once_for_its_remote() {
    let mut g = scenario("envelopes");
    defend(&mut g, "remote1");
    let first = remote(&mut g, "nico_campaign", "remote1");
    g.piece_mut(first).unwrap().rezzed = false;
    next_turn(&mut g);
    access(&mut g, "remote1");
    assert_eq!(progress(&g), Progress::Envelopes([0]));
    let pinhole = |g: &mut Game| {
        let pinhole = g.create_copy(id("pinhole_threading").unwrap()).unwrap();
        let source = pinhole.uid;
        g.runner.hand.push(pinhole);
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a,Action::Play{uid,..} if *uid==source))
            .unwrap();
        g.apply(play).unwrap();
        let hq = Action::Runner(crate::runner::Choice::Run("hq".into()));
        if g.actions().contains(&hq) {
            g.apply(hq).unwrap();
        }
        for _ in 0..24 {
            let menu = g.actions();
            if let Some(a) = menu
                .iter()
                .find(|a| matches!(a, Encounter(Choice::Trash(_))))
            {
                g.apply(a.clone()).unwrap();
                break;
            }
            let answer = [Action::Select(first), Continue, Answer(true)]
                .into_iter()
                .find(|a| menu.contains(a))
                .unwrap_or_else(|| menu[0].clone());
            g.apply(answer).unwrap();
        }
        finish_run(g);
        assert!(g.corp.discard.iter().any(|p| p.uid == first));
    };
    let mut last = g.clone();
    let mission = last.mission.as_mut().unwrap();
    mission.visit("remote2");
    mission.visit("remote3");
    pinhole(&mut last);
    assert_eq!(progress(&last), Progress::Envelopes([3]));
    assert_eq!(last.winner, Some(Runner));
    assert_eq!(last.reason.as_deref(), Some("missionComplete"));
    pinhole(&mut g);
    assert_eq!(progress(&g), Progress::Envelopes([1]));
    remote(&mut g, "offworld_office", "remote1");
    access(&mut g, "remote1");
    assert_eq!(progress(&g), Progress::Envelopes([1]));
    remote(&mut g, "offworld_office", "remote2");
    access(&mut g, "remote2");
    let third = remote(&mut g, "nico_campaign", "remote3");
    g.piece_mut(third).unwrap().rezzed = false;
    assert_eq!(g.mission_view().unwrap().targets, ["remote3"]);
    next_turn(&mut g);
    next_turn(&mut g);
    pass_to_access(&mut g, "remote3");
    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    finish_run(&mut g);
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(progress(&g), Progress::Envelopes([3]));
}

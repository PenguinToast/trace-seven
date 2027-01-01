use super::*;
use crate::{
    Action::{Answer, Continue, Encounter, Run, Score},
    Phase, id,
    run::Choice,
    test_support::{install, restore, table},
};

fn story(name: &str) -> Game {
    let mut g = table();
    g.mission = Some(Mission::new(name).unwrap());
    g
}

fn progress(g: &Game) -> Progress {
    g.mission_view().unwrap().progress
}

fn pass_to_access(g: &mut Game, site: &str) {
    g.apply(Run(site.into())).unwrap();
    for _ in 0..24 {
        if g.run.as_ref().is_some_and(|r| r.breach.access.is_some()) {
            return;
        }
        g.apply(Continue).unwrap();
    }
    panic!("failed to reach access");
}

fn finish_turn(g: &mut Game) {
    g.phase = Phase::End;
    g.side = g.active;
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
}

fn remote(g: &mut Game, name: &str, site: &str) -> Uid {
    let uid = install(g, name);
    let card = g.server_mut("hq").unwrap().root.pop().unwrap();
    g.ensure_server(site).unwrap();
    g.server_mut(site).unwrap().root.push(card);
    uid
}

fn defend(g: &mut Game, site: &str) {
    install(g, "palisade");
    let mut ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
    ice.rezzed = false;
    g.ensure_server(site).unwrap();
    g.server_mut(site).unwrap().ice.push(ice);
}

fn scored(g: &mut Game, name: &str, site: &str) -> Uid {
    let uid = remote(g, name, site);
    let n = g.requirement(g.piece(uid).unwrap());
    g.piece_mut(uid).unwrap().advancement = n;
    g.phase = Phase::Response;
    g.active = Corp;
    g.side = Corp;
    g.apply(Score(uid)).unwrap();
    uid
}

#[test]
fn theft_waits_for_the_remaining_agenda_reaction_after_resume() {
    let mut g = story("theft");
    // Send a Message may rez ice, including after being stolen.
    g.corp.deck[0].id = id("send_a_message").unwrap();
    let ice = install(&mut g, "palisade");
    g.piece_mut(ice).unwrap().rezzed = false;
    pass_to_access(&mut g, "rd");
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.winner, None);
    let mut g = restore(&g);
    g.apply(Answer(false)).unwrap();
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.reason.as_deref(), Some("missionComplete"));
}

#[test]
fn envelopes_waits_for_a_redirected_off_site_trash_and_its_access_observers() {
    let mut g = story("envelopes");
    let mission = g.mission.as_mut().unwrap();
    mission.visit("remote1");
    mission.visit("remote2");
    let target = remote(&mut g, "marilyn_campaign", "remote3");
    let audrey = install(&mut g, "audrey_v2");
    g.trash_accessed(target).unwrap();
    g.settle().unwrap();
    assert_eq!(progress(&g), Progress::Envelopes([2]));
    let mut g = restore(&g);
    g.apply(Answer(true)).unwrap();
    assert_eq!(progress(&g), Progress::Envelopes([3]));
    assert_eq!(g.piece(audrey).unwrap().virus, 1);
    assert_eq!(g.reason.as_deref(), Some("missionComplete"));
}

#[test]
fn envelopes_remembers_distinct_remote_roots_even_when_the_last_card_is_removed() {
    let mut g = story("envelopes");
    // Adding a card directly to the score area is neither stealing nor trashing.
    remote(&mut g, "nightmare_archive", "remote4");
    pass_to_access(&mut g, "remote4");
    g.apply(Answer(true)).unwrap();
    assert_eq!(g.runner.points, -1);
    assert_eq!(progress(&g), Progress::Envelopes([0]));

    for i in 1..=3 {
        let site = format!("remote{i}");
        remote(&mut g, "nico_campaign", &site);
        g.phase = Phase::Action;
        pass_to_access(&mut g, &site);
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Trash(_))))
            .unwrap();
        g.apply(action).unwrap();
        assert_eq!(progress(&g), Progress::Envelopes([i]));
        assert!(g.server(&site).is_none());
    }
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn fraud_counts_tag_events_even_after_removal_and_waits_for_the_corp_reward() {
    let mut g = story("fraud");
    g.corp.identity.id = id("nbn_reality_plus").unwrap();
    g.tag(3).unwrap();
    g.settle().unwrap();
    g.apply(Answer(true)).unwrap();
    g.runner.tags = 0;
    g.this_turn.received_tag = false;
    scored(&mut g, "tomorrows_headline", "remote1");
    assert_eq!(g.winner, None);
    assert_eq!(progress(&g), Progress::Fraud(4, 1));
    g.apply(Answer(true)).unwrap();
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn fraud_waits_for_the_last_tags_reward_when_the_agenda_was_already_scored() {
    let mut g = story("fraud");
    g.corp.identity.id = id("nbn_reality_plus").unwrap();
    scored(&mut g, "offworld_office", "remote1");
    g.tag(3).unwrap();
    g.settle().unwrap();
    assert_eq!(progress(&g), Progress::Fraud(3, 1));
    assert_eq!(g.winner, None);

    let mut gain = restore(&g);
    gain.apply(Answer(true)).unwrap();
    assert_eq!(gain.corp.credits, g.corp.credits + 2);
    assert_eq!(gain.winner, Some(Corp));
    let mut draw = restore(&g);
    draw.apply(Answer(false)).unwrap();
    assert_eq!(draw.corp.hand.len(), g.corp.hand.len() + 2);
    assert_eq!(draw.winner, Some(Corp));
}

#[test]
fn ballots_counts_distinct_servers_while_line_requires_ice_on_the_scored_server() {
    let mut ballots = story("ballots");
    defend(&mut ballots, "remote1");
    scored(&mut ballots, "offworld_office", "remote1");
    scored(&mut ballots, "offworld_office", "remote1");
    assert_eq!(progress(&ballots), Progress::Ballots([1]));
    assert!(!ballots.mission_view().unwrap().targets.contains(&"remote1"));
    ballots.goal = 7;
    scored(&mut ballots, "offworld_office", "remote2");
    assert_eq!(ballots.winner, Some(Corp));
    assert_eq!(ballots.reason.as_deref(), Some("missionComplete"));

    let mut line = story("line");
    scored(&mut line, "offworld_office", "remote1");
    assert_eq!(progress(&line), Progress::Line([0]));
    let uid = remote(&mut line, "offworld_office", "remote2");
    defend(&mut line, "remote2");
    assert!(!line.server("remote2").unwrap().ice[0].rezzed);
    let before = line.corp.credits;
    line.piece_mut(uid).unwrap().advancement = 4;
    line.apply(Score(uid)).unwrap();
    assert_eq!(line.corp.credits, before + 7);
    assert_eq!(progress(&line), Progress::Line([1]));
    assert_eq!(line.winner, Some(Corp));
}

fn breach(g: &mut Game, site: &str, count: usize) {
    let m = g.mission.as_mut().unwrap();
    m.begin_breach(count);
    m.breach(site, g.active, g.turn, g.serial);
    g.check_mission(None);
}

#[test]
fn receipt_requires_the_order_and_terms_counts_rd_once_per_round() {
    let mut g = story("receipt");
    breach(&mut g, "archives", 0);
    assert_eq!(g.mission_view().unwrap().targets, ["hq"]);
    breach(&mut g, "hq", 0);
    assert_eq!(g.mission_view().unwrap().targets, ["archives"]);
    breach(&mut g, "archives", 0);
    assert_eq!(g.winner, Some(Runner));

    let mut g = story("terms");
    for i in 1..=3 {
        g.turn = i;
        breach(&mut g, "rd", 0);
        breach(&mut g, "rd", 0);
        assert_eq!(progress(&g), Progress::Terms(i, 1));
    }
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn license_requires_the_same_runner_turn_points_and_no_tags() {
    let mut g = story("license");
    g.runner.points = 2;
    breach(&mut g, "hq", 0);
    g.runner.tags = 1;
    finish_turn(&mut g);
    assert_eq!(g.winner, None);
    g.runner.tags = 0;
    finish_turn(&mut g);
    assert_eq!(progress(&g), Progress::License(2, 0, 0));
    breach(&mut g, "hq", 0);
    assert_eq!(g.winner, None);
    finish_turn(&mut g);
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn defense_tracks_only_the_protected_pile_and_completed_runner_turns() {
    for (name, site) in [("vault", "hq"), ("clinic", "rd")] {
        let mut g = story(name);
        breach(&mut g, "archives", 0);
        for _ in 0..2 {
            breach(&mut g, site, 0);
        }
        assert_eq!(
            progress(&g),
            if site == "hq" {
                Progress::Vault(0, 2)
            } else {
                Progress::Clinic(0, 2)
            }
        );
        let mut lost = g.clone();
        breach(&mut lost, site, 0);
        assert_eq!(lost.reason.as_deref(), Some("missionBreach"));
        for _ in 0..11 {
            finish_turn(&mut g);
        }
        assert_eq!(g.winner, Some(Corp));
    }
}

#[test]
fn photo_freezes_the_starting_size_and_timed_goals_prioritize_completion() {
    let mut photo = story("photo");
    breach(&mut photo, "archives", 7);
    assert_eq!(progress(&photo), Progress::Photo([7]));
    assert_eq!(photo.winner, Some(Runner));

    let mut renew = story("renew");
    renew.turn = 10;
    for site in CENTRALS {
        breach(&mut renew, site, 0);
    }
    let mut expired = renew.clone();
    finish_turn(&mut expired);
    assert_eq!(expired.reason.as_deref(), Some("missionDeadline"));
    renew.runner.points = 3;
    finish_turn(&mut renew);
    assert_eq!(renew.winner, Some(Runner));

    let mut seal = story("seal");
    seal.turn = 8;
    seal.active = Corp;
    let mut expired = seal.clone();
    finish_turn(&mut expired);
    assert_eq!(expired.winner, Some(Runner));
    seal.corp.points = 4;
    finish_turn(&mut seal);
    assert_eq!(seal.winner, Some(Corp));
}

mod scenarios;

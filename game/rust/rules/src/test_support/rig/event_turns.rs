//! Runner event rewards with run limits, turn boundaries and delayed costs.
use super::runner_table::{Pick::*, Table};
use crate::{Action, Side};

fn all_centrals(t: &mut Table) {
    for site in ["hq", "rd", "archives"] {
        t.b.game.this_turn.successful.push(site.into());
    }
}

#[test]
fn another_day_another_paycheck_counts_both_score_areas_on_a_failed_trace() {
    for win in [false, true] {
        let mut t = Table::new("another_day_another_paycheck");
        let uid = t.add("project_atlas");
        let mut atlas = t.b.game.take(uid).unwrap();
        atlas.faceup = true;
        t.b.game.corp.points = 2;
        t.b.game.corp.scored.push(atlas);
        t.add("hostile_takeover");
        t.play();
        t.run("hq", &[Number(2), Number(if win { 2 } else { 0 })]);
        assert_eq!(t.b.game.runner.points, 1);
        assert_eq!(t.b.game.corp.credits, 28);
        assert_eq!(t.b.game.runner.credits, t.balance + i16::from(win));
    }
}

#[test]
fn encore_grants_one_extra_runner_turn_before_restoring_alternation() {
    let mut t = Table::new("encore");
    all_centrals(&mut t);
    t.play();
    assert!(t.b.game.runner.removed.iter().any(|p| p.uid == t.source));
    t.end_turn();
    assert_eq!(t.b.game.active, Side::Runner);
    assert_eq!(t.b.game.runner.clicks, 4);
    t.end_turn();
    assert_eq!(t.b.game.active, Side::Corp);
}

#[test]
fn notoriety_scores_the_event_itself_for_a_point() {
    let mut t = Table::new("notoriety");
    all_centrals(&mut t);
    t.play();
    assert!(t.b.game.runner.scored.iter().any(|p| p.uid == t.source));
    assert_eq!(t.b.game.runner.points, 1);
}

#[test]
fn freedom_through_equality_scores_alongside_the_first_steal() {
    let mut t = Table::new("freedom_through_equality");
    t.add("project_atlas");
    t.play();
    assert_eq!(t.b.game.runner.points, 0);
    t.run("hq", &[]);
    assert!(t.b.game.runner.scored.iter().any(|p| p.uid == t.source));
    assert_eq!(t.b.game.runner.points, 3);
}

#[test]
fn populist_rally_reduces_only_the_next_corp_allotment() {
    let mut t = Table::new("populist_rally");
    t.rig("scrubber");
    t.play();
    t.end_turn();
    assert_eq!(t.b.game.corp.clicks, 2);
    t.end_turn();
    t.end_turn();
    assert_eq!(t.b.game.corp.clicks, 3);
}

#[test]
fn peace_in_our_time_pays_both_seats_and_blocks_basic_and_event_runs_until_next_turn() {
    let mut t = Table::new("peace_in_our_time");
    let next = t.add("dirty_laundry");
    t.play();
    assert_eq!(t.b.game.runner.credits, t.balance + 10);
    assert_eq!(t.b.game.corp.credits, 35);
    assert!(
        !t.b.game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Run(_)))
    );
    let blocked = t.add("dirty_laundry");
    // A blocked run has a single forced skip under Smart priority.
    t.play_card(blocked, &[]);
    assert!(t.discarded(blocked));
    assert_eq!(t.b.game.runner.clicks, 4);
    assert_eq!(
        t.b.game.runner.credits,
        t.balance + 10 - super::cost("dirty_laundry")
    );
    assert!(t.b.game.this_turn.ran.is_empty());
    assert!(t.b.game.this_turn.successful.is_empty());
    t.end_turn();
    t.end_turn();
    t.play_card(next, &[Site("hq")]);
    assert_eq!(t.b.game.this_turn.successful.len(), 1);
}

#[test]
fn power_to_the_people_pays_only_the_first_agenda_access() {
    let mut t = Table::new("power_to_the_people");
    t.add("project_atlas");
    t.add("project_atlas");
    t.play();
    t.run("hq", &[]);
    assert_eq!(t.b.game.runner.credits, t.balance + 7);
    t.run("hq", &[]);
    assert_eq!(t.b.game.runner.points, 4);
    assert_eq!(t.b.game.runner.credits, t.balance + 7);
}

#[test]
fn three_steps_ahead_pays_at_turn_end_for_both_successes_on_the_same_central() {
    let mut t = Table::new("three_steps_ahead");
    t.put("ice_wall", "rd", true);
    t.play();
    t.run("rd", &[]);
    t.run("archives", &[]);
    t.run("archives", &[]);
    assert_eq!(t.b.game.runner.credits, t.balance);
    t.end_turn();
    assert_eq!(t.b.game.runner.credits, t.balance + 2 + 4);
}

#[test]
fn corporate_grant_taxes_the_first_install_only() {
    let mut t = Table::new("corporate_grant");
    let a = t.add("cleaver");
    let b = t.add("cleaver");
    t.play();
    for install in [a, b] {
        t.play_card(install, &[]);
        assert_eq!(t.b.game.corp.credits, 29);
    }
}

#[test]
fn system_outage_exempts_the_compulsory_draw_and_taxes_a_basic_draw() {
    let mut t = Table::new("system_outage");
    t.play();
    t.end_turn();
    assert_eq!(t.b.game.corp.credits, 30);
    t.b.kind("draw");
    assert_eq!(t.b.game.corp.credits, 29);
}

#[test]
fn net_celebrity_funds_one_trash_per_turn_and_refills() {
    let mut t = Table::new("net_celebrity");
    t.put("pad_campaign", "new", false);
    t.put("pad_campaign", "new", false);
    t.play();
    t.run("remote1", &[Access("trash")]);
    t.run("remote2", &[Access("trash")]);
    assert_eq!(t.b.game.runner.credits, t.balance - 7);
    t.end_turn();
    t.end_turn();
    let target = t.put("pad_campaign", "new", false);
    let before = t.b.game.runner.credits;
    let site =
        t.b.game
            .servers
            .iter()
            .find(|s| s.root.iter().any(|p| p.uid == target))
            .unwrap()
            .id
            .clone();
    t.run(&site, &[Access("trash")]);
    assert_eq!(t.b.game.runner.credits, before - 3);
}

#[test]
fn first_run_strength_effects_change_the_cost_of_breaking_two_barriers_only_once() {
    for print in ["system_seizure", "scrubbed"] {
        let mut t = Table::new(print);
        t.rig("corroder");
        t.rez("wall_of_static");
        t.rez("wall_of_static");
        t.play();
        for spent in [3, 7] {
            t.run("hq", &[Kind("dynamic-ability"), Kind("dynamic-ability")]);
            assert_eq!(t.b.game.runner.credits, t.balance - spent);
        }
    }
}

#[test]
fn corporate_scandal_opens_blackmail_without_adding_a_bad_publicity_counter() {
    let mut t = Table::new("corporate_scandal");
    let event = t.add("blackmail");
    t.put("ice_wall", "hq", false);
    t.add("project_atlas");
    assert!(
        !t.b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Play{uid,..} if *uid==event))
    );
    t.play();
    t.play_card(event, &[Site("hq")]);
    assert_eq!(t.b.game.bad_pub, 0);
    assert_eq!(t.b.game.runner.points, 2);
}

fn scored(t: &mut Table, seat: Side, name: &str) -> crate::Uid {
    let uid = t.add(name);
    let mut agenda = t.b.game.take(uid).unwrap();
    agenda.faceup = true;
    let player = t.b.game.player_mut(seat);
    player.points += agenda.id.card().points.unwrap();
    player.scored.push(agenda);
    uid
}

#[test]
fn syn_attack_keeps_the_unselected_hq_copy_on_either_branch() {
    for draw in [false, true] {
        let mut t = Table::new("syn_attack");
        let a = t.add("ice_wall");
        let b = t.add("hedge_fund");
        let c = t.add("hedge_fund");
        t.b.kind("play");
        t.finish_with(&[Answer(draw)], &[Card(a), Card(b)]);
        let corp = &t.b.game.corp;
        assert_eq!(corp.hand.len(), if draw { 7 } else { 1 });
        assert!(corp.hand.iter().any(|p| p.uid == c));
        assert_eq!(corp.discard.len(), if draw { 0 } else { 2 });
    }
}

#[test]
fn frame_job_cannot_give_publicity_without_a_runner_forfeit() {
    let mut t = Table::new("frame_job");
    let corp = scored(&mut t, Side::Corp, "project_atlas");
    t.play();
    assert!(t.discarded(t.source));
    assert_eq!(t.b.game.bad_pub, 0);
    assert_eq!(t.b.game.corp.scored[0].uid, corp);
}

#[test]
fn frame_job_forfeits_only_the_selected_stolen_agenda() {
    let mut t = Table::new("frame_job");
    let a = scored(&mut t, Side::Runner, "project_atlas");
    let b = scored(&mut t, Side::Runner, "hostile_takeover");
    t.play_with(&[Card(a)]);
    assert_eq!(t.b.game.bad_pub, 1);
    assert_eq!(t.b.game.runner.points, 1);
    assert_eq!(t.b.game.runner.scored.len(), 1);
    assert_eq!(t.b.game.runner.scored[0].uid, b);
}

#[test]
fn a_purge_restores_the_point_lost_to_political_graffiti() {
    let mut t = Table::new("political_graffiti");
    let target = scored(&mut t, Side::Corp, "project_atlas");
    scored(&mut t, Side::Corp, "hostile_takeover");
    t.play_with(&[Card(target)]);
    assert_eq!(t.piece().host, Some(target));
    assert_eq!(t.b.game.corp.points, 2);
    t.end_turn();
    t.b.kind("purge");
    t.finish(&[]);
    assert!(t.discarded(t.source));
    assert_eq!(t.b.game.corp.points, 3);
}

#[test]
fn price_of_freedom_sacrifices_one_connection_to_block_the_next_advance_action() {
    let mut t = Table::new("the_price_of_freedom");
    let paid = t.rig("kati_jones");
    t.rig("professional_contacts");
    let agenda = t.put("project_atlas", "new", false);
    t.play_with(&[Card(paid)]);
    assert!(t.b.game.runner.removed.iter().any(|p| p.uid == t.source));
    assert!(t.discarded(paid));
    t.end_turn();
    assert!(!t.b.game.actions().contains(&Action::Advance(agenda)));
}

#[test]
fn apocalypse_trashes_installed_corp_cards_and_releases_facedown_program_memory() {
    let mut t = Table::new("apocalypse");
    let asset = t.put("pad_campaign", "new", false);
    let ice = t.rez("ice_wall");
    let program = t.rig("cleaver");
    all_centrals(&mut t);
    t.play();
    for uid in [asset, ice] {
        assert!(t.b.game.corp.discard.iter().any(|p| p.uid == uid));
    }
    assert!(t.in_rig(program));
    assert!(!t.b.game.piece(program).unwrap().faceup);
    assert_eq!(crate::runner::memory(&t.b.game), 0);
}

#[test]
fn employee_strike_discloses_and_releases_identity_suppression() {
    let mut t = Table::new("employee_strike");
    let replacement = t.add("traffic_jam");
    t.play();
    let identity = |t: &Table| {
        crate::view::view(&t.b.game,Side::Corp,&t.b.game.actions())["corp"]["identity"]["suppressed"].clone()
    };
    assert_eq!(identity(&t)["source"], t.print);
    t.play_card(replacement, &[]);
    assert!(identity(&t).is_null());
}

#[test]
fn rumor_mill_suppresses_only_unique_non_region_cards_until_replaced() {
    let mut t = Table::new("rumor_mill");
    let unique = t.put("jackson_howard", "new", true);
    let ordinary = t.put("pad_campaign", "new", true);
    let replacement = t.add("traffic_jam");
    t.play();
    assert!(t.b.game.suppressed(unique));
    assert!(!t.b.game.suppressed(ordinary));
    t.play_card(replacement, &[]);
    assert!(!t.b.game.suppressed(unique));
}

#[test]
fn government_investigations_excludes_the_secret_two_credit_wager() {
    let mut t = Table::new("government_investigations");
    let event = t.add("rigged_results");
    t.rez("ice_wall");
    t.play();
    let uid = t.b.game.uid(event);
    t.b.choose(|a| a["card"] == uid && a["kind"] == "play");
    assert_eq!(t.b.game.actions().len(), 2);
    let bid = |n| Action::Runner(crate::runner::Choice::Amount(n));
    assert!(!t.b.game.actions().contains(&bid(2)));
    for _ in 0..2 {
        let index =
            t.b.game
                .actions()
                .iter()
                .position(|a| *a == bid(1))
                .unwrap();
        t.b.choose_index(index, None);
    }
    t.finish(&[]);
    assert_eq!(
        t.b.game.runner.credits,
        t.balance - super::cost("rigged_results") - 1
    );
    assert!(t.b.game.this_turn.successful.is_empty());
}

fn rez_during_run(t: &mut Table, server: &str, uid: crate::Uid) {
    t.b.run(server);
    let target = t.b.game.uid(uid);
    let rez = |a: &serde_json::Value| a["kind"] == "rez" && a["card"] == target;
    // Pass an intervening approach prompt before opening the paid window.
    if !t.b.offers().iter().any(rez) {
        t.b.kind("continue");
    }
    t.b.choose(rez);
}

#[test]
fn interdiction_only_locks_non_ice_rezzes_during_runner_turns() {
    let mut t = Table::new("interdiction");
    let pad = t.put("pad_campaign", "new", false);
    let ice = t.put("ice_wall", "hq", false);
    t.play();
    rez_during_run(&mut t, "hq", ice);
    t.finish(&[]);
    assert!(t.b.game.piece(ice).unwrap().rezzed);
    let asset = t.b.game.piece(pad).unwrap();
    assert!(!asset.rezzed);
    let print = asset.id;
    assert!(
        t.b.game
            .rez_minimum(print, super::cost("pad_campaign"))
            .is_err()
    );
    t.end_turn();
    assert!(
        t.b.game
            .rez_minimum(print, super::cost("pad_campaign"))
            .is_ok()
    );
}

#[test]
fn hacktivist_meeting_spends_the_only_hq_card_then_forbids_the_next_rez() {
    let mut t = Table::new("hacktivist_meeting");
    let first = t.put("pad_campaign", "new", false);
    let second = t.put("pad_campaign", "new", false);
    let hq = t.add("hedge_fund");
    t.play();
    rez_during_run(&mut t, "remote1", first);
    t.finish(&[Access("leave")]);
    assert!(t.b.game.piece(first).unwrap().rezzed);
    assert!(t.b.game.corp.discard.iter().any(|p| p.uid == hq));
    let print = t.b.game.piece(second).unwrap().id;
    assert!(
        t.b.game
            .rez_minimum(print, super::cost("pad_campaign"))
            .is_err()
    );
}

#[test]
fn itinerant_protesters_reduces_hand_size_by_the_publicity_total_until_replaced() {
    let mut t = Table::new("itinerant_protesters");
    t.b.game.bad_pub = 2;
    t.play();
    assert_eq!(t.b.game.hand_limit(Side::Corp), 3);
    let other = t.add("traffic_jam");
    t.play_card(other, &[]);
    assert_eq!(t.b.game.hand_limit(Side::Corp), 5);
}

#[test]
fn traffic_jam_adds_advancement_only_for_matching_scored_titles() {
    let mut t = Table::new("traffic_jam");
    scored(&mut t, Side::Corp, "hostile_takeover");
    let matching = t.put("hostile_takeover", "new", false);
    let other = t.put("project_atlas", "new", false);
    t.b.game.piece_mut(matching).unwrap().advancement = 2;
    t.play();
    t.end_turn();
    for uid in [matching, other] {
        assert_eq!(t.b.game.requirement(t.b.game.piece(uid).unwrap()), 3);
    }
    assert!(!t.b.game.actions().contains(&Action::Score(matching)));
    let target = t.b.game.uid(matching);
    t.b.choose(|a| a["kind"] == "advance" && a["card"] == target);
    assert!(t.b.game.actions().contains(&Action::Score(matching)));
}

#[test]
fn unscheduled_maintenance_limits_corp_ice_installations_for_a_single_turn() {
    let mut t = Table::new("unscheduled_maintenance");
    let a = t.add("ice_wall");
    let b = t.add("ice_wall");
    t.play();
    t.end_turn();
    let target = t.b.game.uid(a);
    t.b.choose(|row| row["kind"] == "play" && row["card"] == target && row["server"] == "hq");
    assert!(t.b.game.installed().any(|p| p.uid == a));
    let offered = |t: &Table| {
        t.b.game
            .actions()
            .iter()
            .any(|action| matches!(action,Action::Install{uid,..} if *uid==b))
    };
    assert!(!offered(&t));
    t.end_turn();
    t.end_turn();
    assert!(offered(&t));
}

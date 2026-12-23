use super::*;
use std::collections::BTreeMap;

fn fixture() -> Board {
    let h = at(8, "swift", 3, Job::Evidence, Some(Contact::Journalist));
    let mut d = deal(&h, "audit");
    let (palisade, agenda, gamble) = (
        id("palisade").unwrap(),
        id("offworld_office").unwrap(),
        id("sure_gamble").unwrap(),
    );
    d.corp.identity = id("the_syndicate_profit_over_principle").unwrap();
    d.runner.identity = id("the_catalyst_convention_breaker").unwrap();
    d.corp.cards = BTreeMap::from([(palisade, 40), (agenda, 1)]);
    d.runner.cards = BTreeMap::from([(gamble, 30)]);
    d.setup.runner.hand = [gamble; 2];
    d.setup.rig.clear();
    d.setup.rig_power.clear();
    d.setup.servers = vec![trace7_heist::setup::Server {
        id: "remote1",
        ice: vec![],
        root: Some(vec![agenda]),
    }];
    let mut b = board("audit", h, d);
    if b.game.phase == Phase::Mulligan {
        b.kind("keep");
    }
    b.until_action();
    b
}

#[test]
fn only_the_original_audit_agenda_can_be_recovered_after_a_facedown_move() {
    let mut b = fixture();
    let uid = hardware(&b);
    assert_eq!(raid(&b)["project"], "remote1");
    assert!(!raid(&b).to_string().contains("offworld_office"));
    top(&mut b, "offworld_office");
    breach(&mut b, "rd");
    assert_eq!(raid(&b)["progress"], 1);
    assert_eq!(raid(&b)["project"], "remote1");
    hide(&mut b, uid);
    assert_eq!(raid(&b)["project"], "archives");
    assert_eq!(raid(&b)["targets"], json!(["hq", "archives"]));
    breach(&mut b, "archives");
    assert_eq!(raid(&b)["targets"], json!(["hq"]));
    assert_eq!(raid(&b)["project"], "stolen");
    breach(&mut b, "hq");
    choose_action(&mut b, Action::RaidPayout(Payload::Publish));
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(raid(&b)["payload"], "publish");
}

#[test]
fn completing_both_reports_allows_exactly_one_payout_and_no_free_hardware() {
    for choice in [Payload::Sell, Payload::Publish] {
        let mut b = fixture();
        breach(&mut b, "remote1");
        assert_eq!(raid(&b)["progress"], 0);
        breach(&mut b, "hq");
        breach(&mut b, "rd");
        assert!(b.game.winner.is_none());
        assert_eq!(
            b.game.actions(),
            [
                Action::RaidPayout(Payload::Sell),
                Action::RaidPayout(Payload::Publish)
            ]
        );
        choose_action(&mut b, Action::RaidPayout(choice));
        assert_eq!(raid(&b)["bonus"], true);
        let saved = b.game.heist.as_ref().unwrap().attempt().clone();
        assert_eq!(saved.payload, Some(choice));
        let second = next(saved, Stolen, None);
        assert!(second.route.control()[1].is_empty());
        let finale = hq(second);
        assert_eq!(finale.caches, 1);
        let start = play(finale, "audit");
        assert_eq!(
            start.game.runner.credits,
            if choice == Payload::Sell { 16 } else { 7 }
        );
        assert_eq!(start.game.bad_pub, u8::from(choice == Payload::Publish));
    }
}

#[test]
fn scoring_the_project_blocks_a_bonus_but_cannot_block_a_central_victory() {
    let mut b = fixture();
    let uid = hardware(&b);
    edit(&mut b, uid).advancement = 4;
    b.game.award(uid, Corp).unwrap();
    b.game.settle().unwrap();
    assert_eq!(raid(&b)["project"], "scored");
    assert_eq!(b.game.corp.points, 2);
    breach(&mut b, "hq");
    breach(&mut b, "rd");
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(raid(&b)["bonus"], false);
    assert!(raid(&b)["payload"].is_null());
}

#[test]
fn a_central_theft_completes_the_job_safely_without_paying_the_unstolen_project() {
    let mut b = fixture();
    top(&mut b, "offworld_office");
    breach(&mut b, "hq");
    breach(&mut b, "rd");
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(raid(&b)["bonus"], false);
    assert!(raid(&b)["payload"].is_null());
}

#[test]
fn a_points_win_auto_publishes_only_when_both_reports_and_the_project_are_secured() {
    for complete in [false, true] {
        let mut b = fixture();
        breach(&mut b, "hq");
        if complete {
            breach(&mut b, "remote1");
            top(&mut b, "offworld_office");
        }
        b.game.runner.points = 5;
        breach(&mut b, if complete { "rd" } else { "remote1" });
        assert_eq!(b.game.reason.as_deref(), Some("points"));
        assert_eq!(raid(&b)["bonus"], complete);
        assert_eq!(
            raid(&b)["payload"],
            if complete {
                json!("publish")
            } else {
                Value::Null
            }
        );
    }
}

#[test]
fn a_resolved_safe_exit_cannot_be_reopened_by_a_later_project_score() {
    let mut b = fixture();
    let uid = hardware(&b);
    edit(&mut b, uid).advancement = 4;
    breach(&mut b, "hq");
    breach(&mut b, "rd");
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(b.game.reason.as_deref(), Some("jobComplete"));
    assert_eq!(b.game.corp.points, 0);
    assert_eq!(raid(&b)["bonus"], false);
    assert!(raid(&b)["payload"].is_null());
    assert!(b.game.actions().is_empty());
    assert!(b.game.apply(Action::Score(uid)).is_err());
    assert_eq!(b.game.winner, Some(Runner));
}

#[test]
fn urgent_advance_tokens_do_not_report_the_hidden_ice_or_agenda() {
    let deal_audit = |n, j: bool| {
        at(
            n,
            STARTER,
            1,
            Job::Evidence,
            j.then_some(Contact::Journalist),
        )
    };
    for (n, contact, urgent) in [
        (7, false, true),
        (6, true, true),
        (7, true, true),
        (5, false, false),
        (8, true, false),
    ] {
        let h = deal_audit(n, contact);
        let mut b = play(h, "morning-cloud");
        let v = frame(&b, Runner);
        assert_eq!(v["corp"]["credits"], 9);
        let s = server(&v, "remote1");
        assert_ne!(s["ice"][0]["rezzed"], true);
        assert!(s["ice"][0]["id"].is_null());
        assert!(s["root"][0]["id"].is_null());
        let expected = if urgent { json!(2) } else { Value::Null };
        assert_eq!(s["root"][0]["counters"]["advancement"], expected);
        assert_eq!(raid(&b)["projectAdvancement"], expected);
        assert!(raid(&b)["plan"].is_null());
        assert!(raid(&b)["ice"].is_null());
        assert_eq!(raid(&b)["scouted"], json!([]));
        b.kind("keep");
        assert!(server(&frame(&b, Runner), "remote1")["ice"][0]["id"].is_null());
        assert!(raid(&b)["ice"].is_null());
        let uid = hardware(&b);
        hide(&mut b, uid);
        assert_eq!(raid(&b)["project"], "archives");
        assert!(raid(&b)["projectAdvancement"].is_null());
    }
    let next = next(deal_audit(7, false), Lost, None);
    assert_eq!(play(next.clone(), "morning-cloud").game.corp.credits, 9);
    assert_eq!(hq(next).route.opponent_level(), 2);
}

use super::*;
use trace7_live::manual::observation::OfferKind;

fn walkthrough(key: &str, save_credit: bool) -> Walk {
    let mut walk = Walk::open(key);
    for (n, step) in walk.script.steps.iter().enumerate() {
        let (v, mut i) = walk.cue(n);
        if save_credit && step.allow.is_some() {
            i = v
                .offers
                .iter()
                .position(|a| a.kind == "credit" && step.accepts(&v, a))
                .unwrap();
        }
        let a = &v.offers[i];
        if key == "corpIntro" && a.kind == "play" {
            match print(a) {
                Some("palisade") => {
                    assert_eq!(a.server.as_deref(), Some("new"));
                    assert_eq!(v.servers.len(), 3);
                    assert!(v.hand.iter().any(|card| Some(&card.uid) == a.card.as_ref()));
                }
                Some("offworld_office") => {
                    let server = v
                        .servers
                        .iter()
                        .find(|s| Some(&s.id) == a.server.as_ref())
                        .unwrap();
                    assert_eq!(server.ice[0].id.unwrap().name(), "palisade");
                    assert!(!server.ice[0].rezzed && server.root.is_empty());
                    assert_eq!(v.corp.credits, 9);
                }
                _ => {}
            }
        }
        walk.submit(walk.pick(i)).unwrap();
    }
    walk
}

#[test]
fn remote_lesson_scores_behind_the_rezzed_barrier_and_finishes_the_payout() {
    let walk = walkthrough("corpIntro", false);
    let v = walk.view(Corp);
    assert_eq!(v["corp"]["goal"], 7);
    assert_eq!(v["runner"]["goal"], 7);
    assert_eq!(v["turn"], 2);
    assert_eq!(v["winner"], "corp");
    assert_eq!(v["winCondition"], "missionComplete");
    assert_eq!(v["corp"]["points"], 2);
    assert_eq!(v["corp"]["scored"][0]["id"], "offworld_office");
    assert_eq!(v["corp"]["credits"], 10);
    assert_eq!(site(&v, "remote1")["ice"][0]["rezzed"], true);
}

fn act(walk: &mut Walk, kind: &str) {
    let v = walk.seat();
    let index = v
        .offers
        .iter()
        .position(|a| a.kind == kind && print(a) == Some("offworld_office"))
        .unwrap();
    walk.play(walk.pick(index));
}

#[test]
fn starter_can_finish_the_agenda_with_three_clicks_and_keep_playing() {
    let mut walk = walkthrough("corpGame", false);
    let v = walk.view(Corp);
    assert!(v.get("mission").is_none());
    assert_eq!(v["turn"], 3);
    assert_eq!(v["decision"], "corp");
    assert_eq!(v["corp"]["goal"], 6);
    assert_eq!(v["corp"]["credits"], 3);
    assert_eq!(v["corp"]["clicks"], 3);
    assert_ne!(site(&v, "rd")["ice"][0]["rezzed"], true);
    for kind in ["advance", "advance", "advance", "score"] {
        act(&mut walk, kind);
    }
    let v = walk.view(Corp);
    assert_eq!(v["corp"]["points"], 2);
    assert_eq!(v["corp"]["credits"], 7);
    assert!(v.get("winner").is_none());
}

#[test]
fn taking_the_extra_credit_delays_scoring_by_a_turn() {
    let mut walk = walkthrough("corpGame", true);
    let v = walk.view(Corp);
    let remote = site(&v, "remote1");
    assert_eq!(remote["ice"][0]["rezzed"], true);
    assert_eq!(remote["root"][0]["id"], "offworld_office");
    assert_eq!(
        remote["root"][0]["counters"]["advancement"]
            .as_u64()
            .unwrap_or(0),
        0
    );
    assert_eq!(v["corp"]["credits"], 5);
    for _ in 0..3 {
        act(&mut walk, "advance");
    }
    let v = walk.seat();
    assert_eq!(v.corp.clicks, 0);
    assert!(!v.offers.iter().any(|a| a.kind == "score"));
}

fn strike(grip: usize, draw: bool, immediate: bool) -> Value {
    let mut walk = Walk::open("corpFlatline");
    let mut after = Value::Null;
    for (n, step) in walk.script.steps.iter().enumerate() {
        let (v, mut i) = walk.cue(n);
        let pick = &v.offers[i];
        if grip == 4 && print(pick) == Some("sure_gamble") {
            // A counterfactual opponent choice outside the scripted policy.
            i = v.offers.iter().position(|a| a.kind == "credit").unwrap();
            walk.play(walk.pick(i));
            walk.session
                .completed(Progress::Complete, &walk.game)
                .unwrap();
            walk.session.revision += 1;
            continue;
        }
        if draw && pick.mode.as_deref() == Some("gain")
            || immediate && pick.kind == "trash-resource"
        {
            i = v.offers.iter().position(|a| step.accepts(&v, a)).unwrap();
        }
        let a = &v.offers[i];
        after = walk.submit(walk.pick(i)).unwrap();
        let runner = &after["runner"];
        match a.kind {
            OfferKind::Rez => {
                assert_eq!(runner["clicks"], 0);
                assert_eq!(runner["tags"], 1);
                let hand = runner["hand"].as_array().unwrap();
                assert_eq!(hand.len(), grip);
                assert!(hand.iter().all(|p| p.get("id").is_none()));
            }
            OfferKind::TrashResource => {
                assert_eq!(after["corp"]["clicks"], v.corp.clicks - 1);
                assert_eq!(after["corp"]["credits"], v.corp.credits - 2);
                assert_eq!(runner["tags"], 1);
                assert!(has(&runner["discard"], "telework_contract"));
                assert!(!has(&after["rig"], "telework_contract"));
            }
            _ if print(a) == Some("end_of_the_line") => {
                assert_eq!(after["corp"]["credits"], v.corp.credits - 3);
                assert_eq!(runner["tags"], 0);
                if after.get("winner").is_some() {
                    break;
                }
            }
            _ => {}
        }
    }
    after
}

#[test]
fn end_of_the_line_removes_the_tag_and_flatlines_a_three_card_grip() {
    let v = strike(3, false, false);
    assert_eq!(v["winner"], "corp");
    assert_eq!(v["winCondition"], "flatline");
    assert_eq!(v["reason"], "Flatline");
    assert_eq!(
        v["flatline"],
        json!({"kind":"damage","source":"end_of_the_line","type":"meat","amount":4,"grip":3,"tags":0})
    );
}

#[test]
fn either_reward_funds_the_attack_with_or_without_trashing_the_resource() {
    for draw in [false, true] {
        for immediate in [false, true] {
            let v = strike(3, draw, immediate);
            assert_eq!(v["winCondition"], "flatline");
            assert_eq!(
                v["corp"]["credits"],
                (if draw { 7 } else { 9 }) - 3 - if immediate { 0 } else { 2 }
            );
            assert_eq!(has(&v["rig"], "telework_contract"), immediate);
        }
    }
}

#[test]
fn a_fourth_card_leaves_an_empty_grip_and_the_runner_survives() {
    let v = strike(4, false, false);
    assert_eq!(v["runner"]["hand"], json!([]));
    assert!(v.get("winner").is_none() && v.get("flatline").is_none());
}

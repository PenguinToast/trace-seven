//! Distinguish a self-removal cost, an effect removing other copies, and
//! the destination of the original play. Recover the prompt before choosing.
use super::*;
use trace7_live::manual::{
    Action,
    Side::{Corp, Runner},
};

#[test]
fn removal_precedes_the_private_archives_choice_and_never_reports_a_trash() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "deck":["hedge_fund"],"discard":[{"id":"bellona","faceup":false}]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]}]
    }))
    .unwrap();
    let g = game.trusted_game();
    let spin = &g.servers.iter().find(|s| s.id == "remote1").unwrap().root[0];
    let handle = g.handle(spin);
    let uid = spin.uid;
    let target = g.corp.discard[0].uid;
    let before = submit(&mut game, Action::Ability { uid, index: 0 });
    let runner = &before[Runner as usize];
    let [removed] = runner["events"].as_array().unwrap().as_slice() else {
        panic!("unexpected movements: {}", runner["events"])
    };
    assert_eq!(removed["kind"], "remove");
    assert_eq!(removed["uid"], handle);
    assert_eq!(removed["from"], "remote1");
    assert_eq!(removed["action"]["kind"], "ability");
    assert_eq!(removed["action"]["uid"], handle);
    assert_eq!(runner["corp"]["other"][0]["otherZone"], "removed");
    assert!(runner["logMessages"].as_array().is_none_or(Vec::is_empty));
    assert!(runner["actions"].as_array().is_none_or(Vec::is_empty));
    assert!(!runner.to_string().contains("bellona"));
    assert!(game.menu(Corp).contains(&Action::Select(target)));
    let after = submit(&mut game, Action::Select(target));
    let runner = &after[Runner as usize];
    assert!(!runner.to_string().contains("bellona"));
    let [shuffle] = runner["events"].as_array().unwrap().as_slice() else {
        panic!("unexpected follow-up: {}", runner["events"])
    };
    assert_eq!(shuffle["kind"], "shuffle");
    assert_eq!(shuffle["count"], 1);
    assert_eq!(shuffle["from"], "discard");
    assert_eq!(shuffle["action"], removed["action"]);
}

#[test]
fn shuffling_the_grip_and_heap_excludes_the_play_and_removes_only_the_top_five() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,
            "deck":["carmen","sure_gamble","jailbreak","unity","mayfly","daily_casts","diesel","corroder"],
            "hand":["ashen_epilogue","cleaver"],"discard":["overclock"]}
    })).unwrap();
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        if !game.menu(actor).contains(&Action::Continue) {
            break;
        }
        submit(&mut game, Action::Continue);
    }
    let play = game
        .menu(Runner)
        .iter()
        .find(|a| matches!(a, Action::Play { .. }))
        .unwrap_or_else(|| panic!("no play offered in {:?}", game.menu(Runner)))
        .clone();
    let Action::Play { uid, .. } = play else {
        unreachable!()
    };
    let views = submit(&mut game, play);
    let runner = &game.trusted_game().runner;
    assert!(runner.deck.is_empty() && runner.discard.is_empty());
    assert_eq!(runner.hand.len(), 5);
    assert_eq!(runner.removed.len(), 6);
    assert!(runner.removed.iter().any(|p| p.uid == uid));
    assert!(!runner.hand.iter().any(|p| p.uid == uid));
    for v in views {
        let events = v["events"].as_array().unwrap();
        let left: Vec<_> = events.iter().filter(|e| e["kind"] == "remove").collect();
        assert_eq!(left.len(), 5);
        assert!(
            left.iter()
                .all(|e| e["zone"] == "deck" && e["id"] != "ashen_epilogue")
        );
        let last = events.last().unwrap();
        assert_eq!(last["kind"], "resolve");
        assert_eq!(last["id"], "ashen_epilogue");
        assert_eq!(last["destination"], "removed");
        assert!(left.iter().all(|e| e["action"] == last["action"]));
    }
}

#[test]
fn a_granted_hq_install_cannot_signal_whether_the_returned_asset_was_selected() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"install-after-return","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "hand":["nico_campaign"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"janaina_jk_dumont_kindelan","rezzed":true,"counters":{"credit":3}}]}]
    })).unwrap();
    for _ in 0..2 {
        if !game
            .menu(game.trusted_game().side)
            .contains(&Action::Continue)
        {
            break;
        }
        submit(&mut game, Action::Continue);
    }
    let g = game.trusted_game();
    let uid = g.server("remote1").unwrap().root[0].uid;
    let other = g.corp.hand[0].uid;
    let slots = Slots::capture(&game);
    let projections = [uid, other].map(|target| {
        use crate::native::matches::selective::binding;
        use trace7_live::manual::Activity;
        let mut branch = game.clone();
        branch.begin_recording();
        for action in [Action::Ability { uid, index: 0 }, Action::Select(target)] {
            let index = branch.menu(Corp).iter().position(|a| *a == action).unwrap();
            branch.apply(Corp, branch.revision(), index).unwrap();
        }
        if let Some(index) = branch.menu(Corp).iter().position(|a|
            matches!(a, Action::Install {uid, server:Some(site),..} if *uid == target && site == "new")
        ) {
            branch.apply(Corp, branch.revision(), index).unwrap();
        }
        let at = binding(&branch);
        let (_, frame) = at.save_step(&branch, branch.trusted_game().activity(), None).unwrap();
        let (restored, activity) = at.resume_step::<Activity>(&frame).unwrap();
        let mut facts = Events::derive(&restored, &activity);
        facts.bind_slots(&slots);
        let [corp, runner] = SIDES.map(|viewer| {
            let mut v = board::view(&restored, viewer);
            facts.project(&restored, viewer, Corp, "ability", &mut v);
            v
        });
        let event = |v:&Value| v["events"].as_array().unwrap().iter()
            .find(|e|e["kind"]=="install").cloned().unwrap_or_else(||panic!("no install after {:?}", branch.menu(Corp)));
        assert_eq!(event(&corp)["id"], game.trusted_game().piece(target).unwrap().id.name());
        let exposed = event(&runner);
        assert!(exposed.get("id").is_none() && exposed.get("handUid").is_none());
        assert_eq!(exposed["source"], "janaina_jk_dumont_kindelan");
        (exposed["source"].clone(),exposed["action"].clone(),exposed["cause"].clone(),runner["logMessages"].clone())
    });
    assert_eq!(projections[0], projections[1]);
}

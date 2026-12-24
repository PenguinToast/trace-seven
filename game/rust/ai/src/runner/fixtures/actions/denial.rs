use super::*;
use crate::tests::pilot::deck;

// tests/ai/remoteDenial.test.ts
#[test]
fn probe_the_occupied_remote_unless_the_corp_can_recover_an_operation() {
    for (spent, cash, killer, guard, target) in [
        (false, 3, false, "drafter", "remote1"),
        (true, 3, false, "drafter", "rd"),
        (true, 3, false, "scatter_field", "rd"),
        (true, 2, false, "drafter", "remote1"),
        (true, 3, true, "drafter", "remote1"),
    ] {
        let mut p = access_position(json!({
            "corp":{"identity":deck("nrdb99046").identity.name(),"credits":cash,
                "discard":if spent {vec!["fully_operational"]} else {vec![]}},
            "runner":{"identity":deck("nrdb99237").identity.name(),"credits":8,
                "hand":["sure_gamble","sure_gamble","sure_gamble","clean_getaway"]},
            "rig":if killer {vec![json!({"id":"revolver","counters":{"power":6}})]} else {vec![]},
            "servers":[{"id":"remote1","root":[{"id":"wage_workers","rezzed":false}],
                "ice":[{"id":guard,"rezzed":false}]}]
        }));
        if spent {
            p.game.corp.discard[0].faceup = true;
        }
        p.opponent = registered("nrdb99046");
        p.choose(|a| a.kind == "play" && a.id == id("clean_getaway").ok());
        let chosen = p.pick();
        assert_eq!(chosen.pick_purpose, Some("run"));
        assert_eq!(
            chosen.mode.as_deref(),
            Some(target),
            "{spent} {cash} {killer} {guard}"
        );
    }
}

#[test]
fn pay_for_the_final_asset_if_it_denies_an_advancement_from_a_defended_server() {
    for (iced, spent, trash) in [
        (true, false, true),
        (false, false, false),
        (true, true, false),
    ] {
        let mut p = access_position(json!({
            "corp":{"identity":deck("nrdb99046").identity.name(),"credits":0,
                "discard":if spent {vec!["flood_the_market"]} else {vec![]}},
            "runner":{"identity":deck("nrdb99237").identity.name(),"credits":6},
            "servers":[{"id":"remote1","root":[{"id":"refuge_campaign","rezzed":false}],
                "ice":if iced{vec![json!({"id":"scatter_field","rezzed":false})]}else{vec![]}}]
        }));
        if spent {
            p.game.corp.discard[0].faceup = true;
        }
        p.opponent = List::from(
            ["refuge_campaign", "scatter_field", "flood_the_market"]
                .map(|name| (id(name).unwrap(), 1)),
        );
        let target = p.game.server("remote1").unwrap().root[0].uid;
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(
            p.game.corp.discard.iter().any(|c| c.uid == target),
            trash,
            "{iced} {spent}"
        );
    }
}

#[test]
fn a_last_installment_is_worth_denying_if_it_funds_the_winning_score() {
    // Three clicks next turn. A 3/2 needs all three. An unadvanced 4/2
    // can't finish, and a funded 3/2 doesn't depend on this last credit.
    for (agenda, cash, bank, trash) in [
        ("project_vitruvius", 2, 1, true),
        ("project_vitruvius", 3, 1, false),
        ("offworld_office", 2, 1, false),
        ("offworld_office", 2, 9, true),
    ] {
        let mut p = access_position(json!({
            "corp":{"credits":cash, "deck":vec!["hedge_fund";8]},
            "runner":{"credits":12},
            "servers":[{"id":"remote1","root":[{"id":"adonis_campaign","rezzed":true}]},
                       {"id":"remote2","root":[{"id":agenda,"rezzed":false}]}]
        }));
        let campaign = &mut p.game.server_mut("remote1").unwrap().root[0];
        campaign.credits = bank;
        let uid = campaign.uid;
        p.game.server_mut("remote2").unwrap().root[0].faceup = true;
        p.game.corp.points = p.game.goal - 2;
        p.opponent = List::from([
            (id(agenda).unwrap(), 1),
            (id("adonis_campaign").unwrap(), 1),
        ]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(seat.start_income(), i64::from(bank.min(3)));
        assert_eq!(seat.run("remote1", 0) > 0, trash, "{agenda} {cash} {bank}");
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(
            p.game.corp.discard.iter().any(|c| c.uid == uid),
            trash,
            "{agenda} {cash} {bank}"
        );
    }
}

#[test]
fn a_remembered_asset_quotes_the_live_fee_before_another_run() {
    let mut p = access_position(json!({
        "runner":{"credits":15,"hand":["imp","career_fair","indexing","hacktivist_meeting"]},
        "corp":{"credits":9},
        "servers":[{"id":"remote1","root":[{"id":"encryption_protocol","rezzed":true}]},
                   {"id":"remote2","root":[{"id":"pad_campaign","rezzed":false}]}]
    }));
    p.opponent = List::from(
        ["encryption_protocol", "pad_campaign", "project_vitruvius"]
            .map(|name| (id(name).unwrap(), 3)),
    );
    let fee = |p: &Pilot| {
        p.observe()
            .servers
            .iter()
            .find(|s| s.id == "remote2")
            .unwrap()
            .root[0]
            .trash_cost
    };
    // An unidentified install never leaks even whether it has a price.
    assert_eq!(fee(&p), None);
    p.apply(Action::Run("remote2".into()));
    settle(&mut p);
    assert_eq!(fee(&p), Some(5));
    assert_ne!(p.pick().server.as_deref(), Some("remote2"));
    let quote = |p: &Pilot| {
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        seat.run("remote2", 0)
    };
    assert!(quote(&p) <= 0);
    // The same remembered copy is worth a second visit at the new price.
    p.game.server_mut("remote1").unwrap().root[0].rezzed = false;
    assert_eq!(fee(&p), Some(4));
    assert!(quote(&p) > 0);
    p.apply(Action::Run("remote2".into()));
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("pad_campaign").unwrap())
    );
}

#[test]
fn an_unspent_trash_tool_makes_a_taxed_asset_playable_again() {
    let mut p = access_position(json!({
        "runner":{"credits":15,"hand":["indexing","career_fair"]}, "rig":["imp"],
        "corp":{"credits":9},
        "servers":[{"id":"remote1","root":[{"id":"encryption_protocol","rezzed":true}]},
                   {"id":"remote2","root":[{"id":"pad_campaign","rezzed":true}]}]
    }));
    p.opponent = List::from([(id("pad_campaign").unwrap(), 3)]);
    let quote = |p: &Pilot| {
        let v = p.observe();
        Seat::new(&v, &p.memory, p.context()).run("remote2", 0)
    };
    p.game.rig[0].virus = 0;
    assert!(quote(&p) <= 0);
    p.game.rig[0].virus = 1;
    p.game.rig[0].used = Some(p.game.serial);
    assert!(quote(&p) <= 0);
    p.game.rig[0].used = None;
    assert!(quote(&p) > 0);
    p.apply(Action::Run("remote2".into()));
    settle(&mut p);
    assert_eq!(p.game.rig[0].virus, 0);
    assert_eq!(p.game.runner.credits, 15);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("pad_campaign").unwrap())
    );
}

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

//! The attacker's perspective in tests/ai/contest.test.ts.
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::json;
use trace7_rules::{Side::Runner, id};

fn rig(rig: serde_json::Value, hand: &[&str], hq: &[&str], ice: Vec<serde_json::Value>) -> Pilot {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8],"hand":hq},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":6,"deck":vec!["sure_gamble";8],"hand":hand},
        "servers":[{"id":"hq","ice":ice}],
        "rig":rig
    }));
    p.until_action();
    p.game.goal = 6;
    p
}

#[test]
fn a_single_expensive_access_can_wait_for_a_wider_breach_unless_points_are_threatened() {
    let mut p = rig(
        json!([{"id":"conduit","counters":{"virus":2}}]),
        &["jailbreak"],
        &[],
        vec![],
    );
    p.game.runner.points = 4;
    p.opponent = [
        ("offworld_office", 3),
        ("end_of_the_line", 2),
        ("hedge_fund", 3),
    ]
    .into_iter()
    .map(|(name, n)| (id(name).unwrap(), n))
    .collect();
    let bonus = |p: &Pilot, via: Option<&str>, clicks: i64| {
        let v = p.observe();
        let mut m = Memory::default();
        m.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(&v, &m, p.context());
        let access = match via {
            Some("conduit") => Access::Virus,
            Some("jailbreak") => Access::Extra(1),
            _ => Access::None,
        };
        let after = Approach {
            unbroken: false,
            corp_credits: 0,
            risk: 0,
            anonymous: 0,
            discard_stop: 0.,
            clicks,
            credits: 2,
            program_spent: 0,
            run_stealth: 0,
            drained: 0,
            grip: 3,
            pending_install: false,
        };
        seat.closing_pressure(
            seat.server("rd"),
            access,
            via.and_then(|name| id(name).ok()),
            &after,
            crate::runner::closing::Receipts {
                bank: v.runner.credits,
                ..Default::default()
            },
        )
    };
    assert_eq!(bonus(&p, None, 0), 0.);
    assert!(bonus(&p, Some("conduit"), 0) > 0.);
    assert!(bonus(&p, Some("jailbreak"), 0) > 0.);
    let mut rotary = p.game.rig[0].clone();
    p.game.rotate(&mut rotary);
    rotary.uid = rotary.handle.try_into().unwrap();
    rotary.id = id("rotary").unwrap();
    rotary.virus = 0;
    p.game.rig.push(rotary);
    assert_eq!(bonus(&p, None, 0), 0.);
    assert!(bonus(&p, None, 1) > 0.);
    p.game.corp.points = 4;
    assert!(bonus(&p, None, 0) > 0.);
}

#[test]
fn preserve_the_last_four_credits_until_the_single_hq_prize_is_likely() {
    let mut p = rig(
        json!(["buzzsaw"]),
        &[],
        &["the_basalt_spire", "hedge_fund", "hedge_fund"],
        vec![json!({"id":"afshar","rezzed":true}); 2],
    );
    p.game.runner.points = 5;
    p.game.corp.points = 2;
    p.game.runner.credits = 4;
    p.game.runner.clicks = 2;
    p.opponent = [("afshar", 2), ("the_basalt_spire", 1), ("hedge_fund", 10)]
        .into_iter()
        .map(|(name, n)| (id(name).unwrap(), n))
        .collect();
    let pick = |p: &Pilot| {
        let mut v = p.observe();
        assert_eq!(v.side, Runner);
        v.offers
            .retain(|a| a.kind == "credit" || a.kind == "run" && a.server.as_deref() == Some("hq"));
        assert_eq!(v.offers.len(), 2);
        let d = decide(&v, &Memory::default(), p.context()).unwrap();
        v.offers[d.index].kind
    };
    assert_eq!(pick(&p), "credit");
    p.game.corp.points += 1;
    assert_eq!(pick(&p), "credit");
    let c = &mut p.game.corp;
    for mut card in c.deck.split_off(1).into_iter().chain(c.hand.split_off(1)) {
        assert_eq!(card.id, id("hedge_fund").unwrap());
        card.faceup = true;
        c.discard.push(card)
    }
    assert_eq!(pick(&p), "run");
}

//! tests/ai/runnerDraw.test.ts
use super::*;

fn basic(p: &Pilot) -> Observation {
    let mut v = p.observe();
    v.offers.retain(|a| matches!(a.kind, "credit" | "draw"));
    v
}

#[test]
fn a_stranded_tagged_runner_digs_only_when_an_out_remains_and_removal_cannot_be_funded() {
    let mut p = access_position(
        json!({"clicks":1,"runner":{"credits":0,"tags":1,"hand":["carmen","unity"],"deck":["jailbreak","cleaver","mayfly","marjanah"]}}),
    );
    p.game.runner.deck.truncate(4);
    p.opponent = list(json!({"hedge_fund":3}));
    p.own = list(json!({"carmen":1,"unity":1,"jailbreak":1,"cleaver":1,"mayfly":1,"marjanah":1}));
    let pick = |p: &Pilot| {
        let v = basic(p);
        v.offers[crate::decide(&v, &p.memory, p.context()).unwrap().index].kind
    };
    assert_eq!(pick(&p), "draw");
    p.game.runner.clicks = 3;
    assert_eq!(pick(&p), "credit");
    p.game.runner.clicks = 1;
    let event = p.game.runner.deck.remove(0);
    assert_eq!(event.id, print("jailbreak"));
    p.game.runner.discard.push(event);
    assert_eq!(pick(&p), "credit");
}

#[test]
fn a_draw_before_access_can_replace_the_run_event_spent_from_grip() {
    for (event, need) in [("tailgate", true), ("jailbreak", false)] {
        let mut p = access_position(json!({"runner":{"hand":["unity",event]}}));
        p.opponent = list(json!({"fujii_asset_retrieval":1}));
        assert_eq!(
            inspect(&p, |s| s.draw_for_pressure()).is_some(),
            need,
            "{event}"
        );
    }
}

#[test]
fn raising_a_grip_based_score_cost_depends_on_funding_and_unseen_copies() {
    let mut p = access_position(
        json!({"clicks":1,"runner":{"hand":["carmen","unity"]},"corp":{"credits":1,"hand":["blood_in_the_water"]}}),
    );
    p.opponent = list(json!({"blood_in_the_water":1}));
    let need = |p: &Pilot| inspect(p, |s| s.draw_for_pressure());
    assert_eq!(need(&p), None);
    p.game.corp.credits = 2;
    assert!(need(&p).is_some());
    let mut agenda = p.game.corp.hand.remove(0);
    agenda.faceup = true;
    p.game.corp.discard.push(agenda);
    assert_eq!(need(&p), None);
}

#[test]
fn a_winning_steal_prevents_retaliation_after_access_but_never_an_ambush() {
    let mut p = access_position(
        json!({"runner":{"hand":["unity"]},"servers":[{"id":"remote1","root":[{"id":"offworld_office","rezzed":false,"counters":{"advancement":2}}]}]}),
    );
    let check = |p: &mut Pilot, name: &str, n: u16| {
        p.opponent = List::from([(print(name), n)]);
        inspect(p, |s| {
            (s.ambush_buffer(s.server("remote1")), s.run("remote1", 0))
        })
    };
    let safe = check(&mut p, "offworld_office", 2);
    assert_eq!(safe.0, 0);
    assert!(safe.1 > 60, "{safe:?}");
    let trap = check(&mut p, "urtica_cipher", 1);
    assert!(trap.1 < 0, "{trap:?}");
    assert_eq!(check(&mut p, "fujii_asset_retrieval", 1).0, 2);
    p.game.runner.points = p.game.goal - 1;
    assert_eq!(check(&mut p, "fujii_asset_retrieval", 1).0, 0);
    assert_eq!(check(&mut p, "urtica_cipher", 1).0, 4);
}

#[test]
fn the_first_paid_draw_rebate_is_spent_once_in_real_and_projected_turns() {
    let mut p = access_position(
        json!({"clicks":3,"rig":["symmetrical_visage"],"runner":{"credits":1,"hand":vec!["diesel";4]}}),
    );
    p.opponent = list(json!({"hedge_fund":3}));
    let v = basic(&p);
    assert_eq!(v.runner.basic_draw_rewards, [1, 0]);
    let projected = Seat::new(&v, &p.memory, p.context());
    let (sources, mut bank) = projected.setup_actions();
    let (i, draw) = sources
        .iter()
        .enumerate()
        .find(|(_, s)| v.offers[s.action].kind == "draw")
        .unwrap();
    bank.pay(&projected, draw, i).unwrap();
    assert_eq!(bank.credits, 2);
    bank.pay(&projected, draw, i).unwrap();
    assert_eq!(bank.credits, 2);
    let next = crate::decide(&v, &p.memory, p.context()).unwrap();
    assert_eq!(v.offers[next.index].kind, "draw");
    p.memory = next.memory;
    p.choose(|a| a.kind == "draw");
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 2);
    let second = basic(&p);
    assert_eq!(second.runner.basic_draw_rewards, [0, 0]);
    let next = crate::decide(&second, &p.memory, p.context()).unwrap();
    assert_eq!(second.offers[next.index].kind, "credit");
    p.memory = next.memory;
    // Hold all other inputs fixed when advancing the once-per-turn clock.
    let card = p.game.runner.hand.pop().unwrap();
    p.game.runner.deck.insert(0, card);
    p.game.runner.credits = 1;
    p.game.runner.clicks = 3;
    p.game.turn += 1;
    p.game.serial += 2;
    let third = basic(&p);
    assert_eq!(third.runner.basic_draw_rewards, [1, 0]);
    assert_eq!(
        third.offers[crate::decide(&third, &p.memory, p.context()).unwrap().index].kind,
        "draw"
    );
}

#[test]
fn cash_in_a_stored_refill_without_spending_a_click_or_stranding_link_payoffs() {
    for (rig, held, refill) in [
        (vec!["sports_hopper", "tech_trader"], "mimic", true),
        (vec!["sports_hopper", "underworld_contact"], "mimic", false),
        (vec!["sports_hopper", "creeper"], "mimic", false),
        (vec!["sports_hopper"], "globalsec_security_clearance", false),
        (
            vec![
                "sports_hopper",
                "tech_trader",
                "sports_hopper",
                "underworld_contact",
            ],
            "mimic",
            true,
        ),
    ] {
        let mut p = access_position(json!({
            "clicks":1, "rig":rig,
            "runner":{"identity":"armand_geist_walker_tech_lord","credits":3,"hand":[held]}
        }));
        p.game.phase = Phase::Response;
        p.game.combine().unwrap();
        let i = inspect(&p, |s| {
            let draw = s.view.offers.iter().position(|a| a.kind == "draw").unwrap();
            s.substitute_draw(draw)
        });
        assert_eq!(i.is_some(), refill, "{rig:?} {held}");
        if let Some(i) = i {
            p.apply(p.game.actions()[i].clone());
            settle(&mut p);
            assert_eq!(p.game.runner.hand.len(), 5);
            assert_eq!(p.game.runner.credits, 4);
            assert_eq!(p.game.runner.clicks, 1);
        }
    }
}

#[test]
fn a_requested_draw_uses_a_dedicated_charge_while_the_grip_has_room() {
    let mut p = access_position(json!({
        "clicks":3, "rig":[{"id":"dr_nuka_vrolyck","counters":{"power":2}}],
        "runner":{"hand":["carmen","unity"]}
    }));
    let substitute = |p: &Pilot| {
        inspect(p, |s| {
            let draw = s.view.offers.iter().position(|a| a.kind == "draw").unwrap();
            s.substitute_draw(draw)
        })
    };
    let i = substitute(&p).unwrap();
    p.apply(p.game.actions()[i].clone());
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 5);
    assert_eq!(p.game.runner.clicks, 2);
    assert_eq!(p.game.rig[0].power, 1);
    assert_eq!(substitute(&p), None);

    let mut p = access_position(json!({
        "clicks":3, "rig":[{"id":"dr_nuka_vrolyck","counters":{"power":2}}],
        "runner":{"hand":vec!["unity";4]}
    }));
    assert!(substitute(&p).is_some());
    p.game.runner.clicks = 1;
    assert_eq!(substitute(&p), None);
}

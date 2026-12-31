//! Fixed expected prices are independent of the legal offers. Exercise the
//! actual decisions as well, since two forecasts can agree on a wrong cost.
use super::allocation::inspect;
use super::*;
use crate::runner::access::{Breach, Funding, Outcome};
use trace7_rules::Side::Corp;

fn reach(p: &mut Pilot, phase: &str) {
    for _ in 0..50 {
        if p.game.side == Runner && p.observe().phase == phase {
            return;
        }
        p.pass();
    }
    panic!("Did not reach {phase}");
}

#[test]
fn both_seats_forecast_the_duration_of_the_strength_actually_bought() {
    for (breaker, wall, hardware, inner, retry) in [
        ("corroder", "bastion", false, 3, 3),
        ("gordian_blade", "lotus_field", false, 1, 3),
        ("corroder", "bastion", true, 1, 1),
    ] {
        let mut p = access_position(json!({
            "runner":{"credits":6},
            "rig": if hardware {vec![breaker, "gebrselassie"]} else {vec![breaker]},
            "servers":[{"id":"hq","ice":[{"id":wall,"rezzed":true},{"id":wall,"rezzed":true}]}]
        }));
        if hardware {
            p.game.rig[1].host = Some(p.game.rig[0].uid);
        }
        p.apply(Action::Run("hq".into()));
        reach(&mut p, "encounter-ice");
        assert_eq!(p.choose(|a| a.auto_break).credit_cost, 3);
        assert_eq!(p.game.runner.credits, 3);
        for side in [Runner, Corp] {
            inspect(&mut p, side, |s| {
                let target = &s.server("hq").ice[0];
                let due = |seat: &Seat<'_>| seat.breaker_price(&seat.view.rig[0], target);
                assert_eq!(due(s), Some(inner));
                assert_eq!(
                    s.attack_break(&s.view.rig[0], target, 0, false)
                        .map(|q| q.credits),
                    Some(inner)
                );
                assert_eq!(
                    s.with_access_scope(AccessScope::NextRun(None), due),
                    Some(retry)
                );
                assert_eq!(
                    s.with_access_scope(AccessScope::NextRunnerTurn, due),
                    Some(3)
                );
            });
        }
        reach(&mut p, "movement");
        reach(&mut p, "encounter-ice");
        assert_eq!(p.choose(|a| a.auto_break).credit_cost, inner);
        assert_eq!(i64::from(p.game.runner.credits), 3 - inner);
    }
}

#[test]
fn tremolo_counts_the_projected_faceup_rig_and_pays_one_per_activation() {
    let mut p = access_position(json!({
        "runner":{"credits":1},
        "rig":["tremolo","marrow","ghosttongue"],
        "corp":{"hand":["offworld_office"]},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            let ice = &s.server("hq").ice[0];
            let tool = s.rig().find(|p| p.id == id("tremolo").ok()).unwrap();
            let hardware = s.rig().find(|p| p.id == id("marrow").ok()).unwrap();
            assert_eq!(s.breaker_price(tool, ice), Some(1));
            assert_eq!(s.breaker_price_at(tool, ice, 1, 3), Some(2));
            s.with_rig(s.balances(), &[&hardware.uid], None, |less| {
                assert_eq!(less.breaker_price(tool, ice), Some(2));
            });
        });
    }
    p.game.rig[2].faceup = false;
    inspect(&mut p, Runner, |s| {
        assert_eq!(
            s.breaker_price(s.rig().next().unwrap(), &s.server("hq").ice[0]),
            Some(2)
        );
    });
    p.game.rig[2].faceup = true;
    p.apply(Action::Run("hq".into()));
    reach(&mut p, "encounter-ice");
    let paid = p.choose(|a| a.auto_break);
    assert_eq!(paid.credit_cost, 1);
    assert_eq!(p.game.runner.credits, 0);
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn a_success_or_a_runner_trash_changes_this_turn_but_a_run_event_only_this_run() {
    let mut p = access_position(json!({
        "rig":["marjanah","boi_tata","sang_kancil","all_nighter"],
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true},
          {"id":"tithe","rezzed":true},{"id":"enigma","rezzed":true}]}]
    }));
    let due = |s: &Seat<'_>| {
        let ice = &s.server("rd").ice;
        let quote = |name: &str, i, strength| {
            let tool = s.rig().find(|p| p.id == id(name).ok()).unwrap();
            s.breaker_price_at(tool, &ice[i], strength, 1).unwrap()
        };
        (
            quote("marjanah", 0, 1),
            quote("boi_tata", 1, 4),
            quote("sang_kancil", 2, 4),
        )
    };
    inspect(&mut p, Runner, |s| assert_eq!(due(s), (2, 5, 4)));
    p.choose(|a| a.kind == "ability" && a.id == id("all_nighter").ok());
    settle(&mut p);
    inspect(&mut p, Runner, |s| assert_eq!(due(s), (2, 3, 4)));
    p.apply(Action::Run("archives".into()));
    settle(&mut p);
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            assert_eq!(due(s), (1, 3, 4));
            let event = id("jailbreak").unwrap();
            assert_eq!(
                s.with_access_scope(AccessScope::NextRun(Some(event)), due),
                (1, 3, 2)
            );
            assert_eq!(
                s.with_access_scope(AccessScope::NextRun(None), due),
                (1, 3, 4)
            );
            assert_eq!(
                s.with_access_scope(AccessScope::NextRunnerTurn, due),
                (2, 5, 4)
            );
        });
    }
}

#[test]
fn resolved_and_local_fees_stack_once_then_the_resolved_fee_expires() {
    let mut p = access_position(json!({
        "rig":["tremolo","marrow","ghosttongue"],
        "servers":[{"id":"hq","root":[{"id":"midway_station_grid","rezzed":true}],
            "ice":[{"id":"ice_wall","rezzed":true},{"id":"interrupt_0","rezzed":true}]}]
    }));
    p.apply(Action::Run("hq".into()));
    reach(&mut p, "encounter-ice");
    p.pass();
    reach(&mut p, "movement");
    reach(&mut p, "encounter-ice");
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            let due = |s: &Seat<'_>| s.breaker_price(s.rig().next().unwrap(), s.ice().unwrap());
            assert_eq!(due(s), Some(4));
            assert_eq!(
                s.with_access_scope(AccessScope::NextRun(None), due),
                Some(2)
            );
        });
    }
    assert_eq!(p.choose(|a| a.auto_break).credit_cost, 4);
    assert_eq!(p.game.runner.credits, 26);
}

#[test]
fn two_regoliths_in_hq_require_three_credits_and_refund_only_after_the_first_trash() {
    let asset = id("regolith_mining_license").unwrap();
    let target = Seen {
        id: Some(asset),
        ..Default::default()
    };
    let mut p = access_position(json!({
        "rig":["demolisher","hq_interface"],"runner":{"credits":3},
        "corp":{"hand":["regolith_mining_license","regolith_mining_license"]}
    }));
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            assert_eq!(s.pile_trash_price(asset), Some(2));
            let before = Funding {
                cash: 1,
                ..Default::default()
            };
            assert!(s.purchase(&target, false, true, before).is_none());
            let mut b = Breach::start(
                s,
                Funding {
                    cash: 3,
                    ..Default::default()
                },
                3,
            );
            for remaining in [2, 0] {
                assert_eq!(
                    b.visit(s, s.server("hq"), &target, false),
                    Some(Outcome::Trash)
                );
                assert_eq!(b.funds.cash, remaining);
            }
        });
    }
    p.apply(Action::Run("hq".into()));
    for remaining in [2, 0] {
        reach(&mut p, "access");
        let v = p.observe();
        assert!(v.offers.iter().any(|o| o.access == Some(AccessKind::Leave)));
        let paid = p.choose(|a| a.access == Some(AccessKind::Trash));
        assert_eq!(paid.credit_cost, 2);
        assert_eq!(p.game.runner.credits, remaining);
    }
    settle(&mut p);
    assert_eq!(p.game.corp.discard.len(), 2);
    assert_eq!(p.game.runner.credits, 0);
    inspect(&mut p, Runner, |s| {
        let again = s
            .purchase(
                &target,
                false,
                true,
                Funding {
                    cash: 2,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(again.cash, 0);
    });
}

#[test]
fn a_pile_pays_global_and_run_taxes_but_never_installation_or_root_taxes() {
    let asset = id("regolith_mining_license").unwrap();
    let mut p = access_position(json!({
        "corp":{"identity":"industrial_genomics_growing_solutions","discard":[
          {"id":"hedge_fund","faceup":false},{"id":"hedge_fund","faceup":true}],
          "deck":["regolith_mining_license"]},
        "rig":["demolisher"],
        "servers":[{"id":"hq","root":[{"id":"oaktown_grid","rezzed":true}]},
          {"id":"remote1","root":[{"id":"encryption_protocol","rezzed":true}]},
          {"id":"rd","ice":[{"id":"reboot_curator","rezzed":true}]}]
    }));
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            assert_eq!(s.pile_trash_price(asset), Some(3));
            assert_eq!(
                s.projected_trash_price(asset, Some(s.server("rd"))),
                Some(4)
            );
            assert_eq!(
                s.projected_trash_price(asset, Some(s.server("hq"))),
                Some(7)
            );
        });
    }
    p.apply(Action::Run("rd".into()));
    reach(&mut p, "encounter-ice");
    inspect(&mut p, Runner, |s| {
        assert_eq!(s.pile_trash_price(asset), Some(5));
        assert_eq!(
            s.with_access_scope(AccessScope::NextRun(None), |next| next
                .pile_trash_price(asset)),
            Some(3)
        );
    });
    assert_eq!(p.game.trash_cost(&p.game.corp.deck[0]), Some(5));
}

#[test]
fn first_action_discount_expires_and_cannot_make_a_negative_price() {
    let asset = id("regolith_mining_license").unwrap();
    let mut p = access_position(json!({
        "rig":["reboot_gyrodrive_soles","demolisher"],
        "corp":{"hand":["regolith_mining_license"]},
        "servers":[{"id":"remote1","root":[{"id":"regolith_mining_license","rezzed":true}]}]
    }));
    let costs = |s: &Seat<'_>| {
        let card = &s.server("remote1").root[0];
        assert_eq!(s.pile_trash_price(id("spin_doctor").unwrap()), Some(0));
        (s.pile_trash_price(asset), s.trash_price(card, asset, true))
    };
    inspect(&mut p, Runner, |s| assert_eq!(costs(s), (Some(0), Some(0))));
    p.apply(Action::Run("hq".into()));
    reach(&mut p, "access");
    let v = p.observe();
    assert_eq!(
        v.offers
            .iter()
            .find(|o| o.access == Some(AccessKind::Trash))
            .unwrap()
            .credit_cost,
        0
    );
    inspect(&mut p, Runner, |s| {
        assert_eq!(costs(s), (Some(0), Some(0)));
        assert_eq!(
            s.with_access_scope(AccessScope::NextRun(None), |next| next
                .pile_trash_price(asset)),
            Some(2)
        );
    });
    p.choose(|a| a.access == Some(AccessKind::Leave));
    settle(&mut p);
    inspect(&mut p, Runner, |s| {
        assert_eq!(s.pile_trash_price(asset), Some(2));
        assert_eq!(
            s.trash_price(&s.server("remote1").root[0], asset, true),
            Some(2)
        );
    });
}

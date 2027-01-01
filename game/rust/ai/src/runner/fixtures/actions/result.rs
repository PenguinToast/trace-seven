//! Access forecasts and settlement from tests/ai/accessResult.test.ts.
use super::*;
use crate::{
    prizes::SiteTax,
    runner::access::{Breach, Funding, Outcome},
};
use trace7_live::manual::view::view;
use trace7_rules::Side::Corp;

fn remaining(p: &Pilot) -> (i64, i64, i64, i64) {
    let r = &p.game.runner;
    (
        i64::from(r.credits),
        i64::from(r.clicks),
        r.hand.len() as i64,
        i64::from(r.points),
    )
}

#[test]
fn access_scope_revealed_title_stops_reservations_for_this_run_only() {
    let mut p = access_position(json!({
        "corp":{"hand":["napd_contract"]},
        "servers":[
            {"id":"remote1","root":["napd_contract",{"id":"red_herrings","rezzed":true}]},
            {"id":"hq","root":[{"id":"perfect_recall","rezzed":true}]}
        ]
    }));
    let print = id("napd_contract").unwrap();
    let source = trace7_rules::Source::from(&p.game.server("hq").unwrap().root[0]);
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    p.apply(Action::Run("remote1".into()));
    for protected in [false, true] {
        if protected {
            p.game.run.as_mut().unwrap().protect_print(print, source);
        }
        for side in [Corp, Runner] {
            p.game.side = side;
            let mut v = p.observe();
            v.access_total = Some(2);
            v.access_index = 1;
            v.access_server = Some("remote1".to_owned());
            let s = Seat::new(&v, &p.memory, p.context());
            let site = s.server("remote1");
            let charge = s.future_steal(site, print);
            assert_eq!(charge, (!protected).then_some((9, 0, 0)));
            assert_eq!(s.future_steal(s.server("hq"), print).is_none(), protected);
            assert!(
                s.future_steal(s.server("hq"), id("project_atlas").unwrap())
                    .is_some()
            );
            assert_eq!(
                s.return_steal(
                    site,
                    prize::Agenda::candidate(&s, site, print),
                    SiteTax::installed(site)
                )
                .unwrap()
                .credits,
                9
            );
            if side == Runner {
                assert_eq!(
                    s.remaining_steal_fee(&site.root[1]),
                    if protected { 0 } else { 9 }
                );
            }
        }
    }
}

#[test]
fn access_scope_projects_event_prevention_before_launch_and_drops_it_on_return() {
    let mut p = access_position(json!({
        "corp":{"hand":["obokata_protocol"]},
        "servers":[{"id":"hq","root":[{"id":"ben_musashi","rezzed":true}]}],
        "runner":{"hand":vec!["sure_gamble"; 6]}
    }));
    let print = id("obokata_protocol").unwrap();
    let noble = id("the_noble_path").unwrap();
    let mut event = p.game.runner.deck.pop().unwrap();
    event.id = noble;
    let source = event.uid;
    for running in [false, true] {
        if running {
            p.game.side = Runner;
            p.apply(Action::Run("hq".into()));
            p.game.runner.resolving.push(event.clone());
            p.game.run.as_mut().unwrap().source = Some(source);
        }
        for side in [Corp, Runner] {
            p.game.side = side;
            let v = p.observe();
            let seat = Seat::new(&v, &p.memory, p.context());
            let charge = |s: &Seat<'_>| s.future_steal(s.server("hq"), print);
            assert_eq!(charge(&seat), (!running).then_some((0, 0, 6)));
            assert_eq!(
                seat.with_access_scope(AccessScope::NextRun(Some(noble)), charge),
                None
            );
            assert_eq!(
                seat.with_access_scope(AccessScope::NextRun(None), charge),
                Some((0, 0, 6))
            );
        }
    }
}

#[test]
fn trashing_an_upgrade_leaves_its_steal_tax_only_until_the_run_ends() {
    for (name, tax) in [
        (
            "reboot_red_herrings",
            SiteTax {
                credits: 5,
                ..Default::default()
            },
        ),
        (
            "strongbox",
            SiteTax {
                clicks: 1,
                ..Default::default()
            },
        ),
        (
            "reboot_ben_musashi",
            SiteTax {
                net: 2,
                ..Default::default()
            },
        ),
        (
            "daniela_jorge_inacio",
            SiteTax {
                grip: 2,
                ..Default::default()
            },
        ),
        (
            "old_hollywood_grid",
            SiteTax {
                copy: true,
                ..Default::default()
            },
        ),
    ] {
        let mut p = access_position(json!({
            "runner":{"hand":vec!["sure_gamble";5]},
            "corp":{"deck":["project_atlas"]},
            "rig":["neutralize_all_threats"],
            "servers":[{"id":"rd","root":[{"id":name,"rezzed":true}]}]
        }));
        let upgrade = id(name).unwrap();
        let agenda = id("project_atlas").unwrap();
        p.opponent = List::from([(upgrade, 1), (agenda, 1), (id("hedge_fund").unwrap(), 8)]);
        let initial = p.observe();
        let s = Seat::new(&initial, &p.memory, p.context());
        let rd = s.server("rd");
        let purchase = s
            .purchase(
                &rd.root[0],
                true,
                true,
                Funding {
                    cash: 30,
                    cards: 5,
                    ..Default::default()
                },
            )
            .expect("mandatory trash");
        let projected = s.future_steal(rd, agenda);
        let mut b = breach(&s);
        assert_eq!(b.visit(&s, rd, &rd.root[0], true), Some(Outcome::Trash));
        assert_eq!(b.return_tax, Some(SiteTax::default()));
        let top = Seen {
            id: Some(agenda),
            ..Default::default()
        };
        assert_eq!(
            b.visit(&s, rd, &top, false),
            Some(if tax.copy {
                Outcome::Leave
            } else {
                Outcome::Steal
            })
        );
        assert_eq!(SiteTax::active(rd), tax);
        assert_eq!(SiteTax::active(s.server("hq")), SiteTax::default());
        assert_eq!(projected.is_none(), tax.copy, "{name}");
        let (cash, clicks, cards) = projected.unwrap_or_default();
        let expected = (
            purchase.cash - cash,
            3 - clicks,
            purchase.cards - cards,
            if tax.copy { 0 } else { 2 },
        );
        assert_eq!((b.funds.cash, b.clicks, b.funds.cards, b.points), expected);
        let handle = rd.root[0].uid.clone();
        p.apply(Action::Run("rd".into()));
        let mut checked = false;
        for _ in 0..100 {
            if p.game.phase == Phase::Action || p.game.winner.is_some() {
                break;
            }
            let v = p.observe();
            if v.offers.iter().any(|a| {
                a.pick_purpose == Some(PickPurpose::Access) && a.card.as_ref() == Some(&handle)
            }) {
                p.choose(|a| {
                    a.pick_purpose == Some(PickPurpose::Access) && a.card.as_ref() == Some(&handle)
                });
            } else if v.accessing.as_ref().and_then(Visible::print) == Some(agenda)
                && v.offers.iter().any(|a| a.access.is_some())
            {
                let seat = Seat::new(&v, &p.memory, p.context());
                let rd = seat.server("rd");
                assert_eq!(rd.lingering, [upgrade]);
                assert_eq!(SiteTax::active(rd), tax);
                assert_eq!(seat.future_steal(rd, agenda), projected);
                let wire = view(&p.game, Runner, &p.game.actions());
                let board: Value =
                    serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
                let site = board["servers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|s| s["id"] == "rd")
                    .unwrap();
                assert_eq!(site["persistentUpgrades"], json!([name]));
                checked = true;
                p.choose(|a| {
                    a.access
                        == Some(if tax.copy {
                            AccessKind::Leave
                        } else {
                            AccessKind::Steal
                        })
                });
            } else if p.game.actions().contains(&Action::Continue) {
                p.pass();
            } else if p.game.side == Runner {
                p.step();
            } else {
                p.apply(p.game.actions().remove(0));
            }
        }
        assert!(checked, "{name}");
        assert_eq!(remaining(&p), expected, "{name}");
        let end = p.observe();
        assert_eq!(
            SiteTax::active(end.servers.iter().find(|s| s.id == "rd").unwrap()),
            SiteTax::default()
        );
    }
}

#[test]
fn an_exposed_upgrade_can_deny_a_payable_steal_only_when_funded() {
    for funded in [true, false] {
        let mut p = access_position(json!({
            "corp":{"credits":i16::from(funded),"deck":["napd_contract"]},
            "runner":{"credits":7},
            "servers":[{"id":"rd","root":["red_herrings"]}]
        }));
        p.game.runner.points = 4;
        p.game.server_mut("rd").unwrap().root[0].runner_seen = true;
        let prize = id("napd_contract").unwrap();
        p.opponent = List::from([
            (id("hedge_fund").unwrap(), 8),
            (id("red_herrings").unwrap(), 1),
            (prize, 1),
        ]);
        let mut prior = p.observe();
        prior.phase = "choice";
        prior.offers.truncate(1);
        prior.offers[0].id = Some(prize);
        prior.offers[0].deck_position = Some(1);
        p.memory.knowledge.observe(&prior, ARCHITECT, true);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let site = seat.server("rd");
        let (credits, clicks, cards) = seat.future_steal(site, prize).unwrap();
        assert_eq!((credits, clicks, cards), (if funded { 9 } else { 4 }, 0, 0));
        assert_eq!(credits <= v.runner.credits, !funded);
        assert_eq!(site.root[0].seen_id, id("red_herrings").ok());
        let run = seat.winning_run().map(|i| &v.offers[i]);
        assert_eq!(
            run.is_some_and(|a| a.kind == "run" && a.server.as_deref() == Some("rd")),
            !funded
        );
        let mut b = breach(&seat);
        let prize = Seen {
            id: Some(prize),
            ..Default::default()
        };
        assert_eq!(
            b.visit(&seat, site, &prize, false),
            Some(if funded {
                Outcome::Leave
            } else {
                Outcome::Steal
            })
        );
        assert_eq!(b.points >= v.runner.goal, !funded);
        assert!(site.root[0].id.is_none() && !site.root[0].rezzed);
    }
}

#[test]
fn mandatory_trash_waits_until_a_payable_central_steal() {
    let mut p = access_position(json!({
        "corp":{"deck":["napd_contract"]},
        "runner":{"credits":9},
        "rig":["neutralize_all_threats"],
        "servers":[{"id":"rd","root":[{"id":"red_herrings","rezzed":true}]}]
    }));
    let prize = id("napd_contract").unwrap();
    p.opponent = List::from([
        (id("hedge_fund").unwrap(), 8),
        (id("red_herrings").unwrap(), 1),
        (prize, 1),
    ]);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let site = seat.server("rd");
    let fee = seat.future_steal(site, prize).unwrap();
    assert_eq!(fee, (9, 0, 0));
    let mut b = breach(&seat);
    let card = Seen {
        id: Some(prize),
        ..Default::default()
    };
    assert_eq!(b.visit(&seat, site, &card, false), Some(Outcome::Steal));
    assert_eq!(
        b.visit(&seat, site, &site.root[0], true),
        Some(Outcome::Leave)
    );
    assert_eq!((b.points, b.funds.cash), (2, 0));
    p.apply(Action::Run("rd".into()));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.id == prize));
    assert_eq!(p.game.runner.points, 2);
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(
        p.game.server("rd").unwrap().root[0].id.name(),
        "red_herrings"
    );
}

#[test]
fn installed_surcharges_and_an_unfunded_first_trash_consume_the_directive() {
    let mut p = access_position(json!({
        "runner":{"credits":4},
        "rig":["neutralize_all_threats"],
        "servers":[{"id":"remote1","root":[{"id":"reboot_dedicated_response_team","rezzed":true}]},
                   {"id":"remote2","root":[{"id":"encryption_protocol","rezzed":true}]}]
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let team = &seat.server("remote1").root[0];
    let quote = |cash| {
        seat.purchase(
            team,
            true,
            true,
            Funding {
                cash,
                ..Default::default()
            },
        )
    };
    assert!(!v.runner.trashable_access);
    let mut b = breach(&seat);
    assert_eq!(
        b.visit(&seat, seat.server("remote1"), team, true),
        Some(Outcome::Leave)
    );
    assert!(b.trashable);
    assert!(quote(4).is_none());
    assert_eq!(quote(5).unwrap().cash, 0);
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 4);
    assert!(p.observe().runner.trashable_access);
    assert!(p.game.trashable_access_visible_to(Runner));
    assert!(!p.game.trashable_access_visible_to(Corp));
    let wire = |side| serde_json::to_value(view(&p.game, side, &p.game.actions())).unwrap();
    assert_eq!(wire(Runner)["runner"]["trashableAccess"], true);
    assert!(wire(Corp)["runner"].get("trashableAccess").is_none());
    p.game.serial += 1;
    assert!(!p.observe().runner.trashable_access);
}

#[test]
fn preserve_a_funded_last_click_transaction_when_paying_to_trash_from_hq() {
    let asset = id("spin_doctor").unwrap();
    for (event, temporary, remove, cash) in [
        ("diesel", 0, true, 4),
        ("sure_gamble", 0, false, 6),
        ("sure_gamble", 1, true, 5),
    ] {
        let mut p = access_position(json!({
            "clicks":2,"corp":{"hand":["spin_doctor"]},
            "runner":{"credits":6,"hand":[event,"corroder","mimic"]}
        }));
        p.opponent = List::from([(id("hedge_fund").unwrap(), 8), (asset, 1)]);
        p.game.bad_pub = temporary;
        p.apply(Action::Run("hq".into()));
        settle(&mut p);
        assert_eq!(p.game.runner.clicks, 1);
        assert_eq!(p.game.runner.credits, cash, "{event}, {temporary}");
        assert_eq!(p.game.corp.discard.iter().any(|c| c.id == asset), remove);
        if event == "sure_gamble" {
            // Both lines leave the same transaction payable this turn.
            assert!(
                p.observe()
                    .offers
                    .iter()
                    .any(|a| a.kind == "play" && a.id == id(event).ok())
            );
        }
    }
}

#[test]
fn recurring_credits_cover_a_forced_hq_trash_before_ordinary_cash() {
    for forced in [false, true] {
        let mut rig = vec![json!({"id":"scrubber","counters":{"credit":2}})];
        if forced {
            rig.push(json!("neutralize_all_threats"));
        }
        let mut p = access_position(json!({
            "corp":{"hand":["private_contracts"]},"runner":{"credits":3},"rig":rig
        }));
        let asset = id("private_contracts").unwrap();
        p.opponent = List::from([(id("hedge_fund").unwrap(), 8), (asset, 1)]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let seen = Seen {
            id: Some(asset),
            ..Default::default()
        };
        let funds = Funding {
            cash: 3,
            ..Default::default()
        };
        let mut b = breach(&seat);
        assert_eq!(
            b.visit(&seat, seat.server("hq"), &seen, false),
            Some(if forced {
                Outcome::Trash
            } else {
                Outcome::Leave
            })
        );
        let bought = seat.purchase(&seen, false, forced, funds);
        assert_eq!(bought.is_some(), forced);
        let after = bought.unwrap_or(funds);
        assert_eq!(after.restricted_spent, if forced { 2 } else { 0 });
        p.apply(Action::Run("hq".into()));
        settle(&mut p);
        assert_eq!(i64::from(p.game.runner.credits), after.cash);
        assert_eq!(p.game.corp.discard.len(), usize::from(forced));
        assert_eq!(
            p.observe().rig[0].counters.credit,
            2 - after.restricted_spent
        );
        assert_eq!(v.corp.hand_size, 1);
    }
}

#[test]
fn an_archives_asset_even_behind_an_operation_consumes_the_first_trash() {
    for asset in [false, true] {
        let mut heap = vec!["hedge_fund"];
        if asset {
            heap.push("pad_campaign");
        }
        let mut p = access_position(json!({
            "corp":{"discard":heap,"deck":["private_contracts","napd_contract"]},
            "runner":{"identity":"adam_compulsive_hacker","credits":5},
            "rig":["neutralize_all_threats","r_d_interface"]
        }));
        let prize = id("napd_contract").unwrap();
        let contracts = id("private_contracts").unwrap();
        p.opponent = List::from([
            (id("hedge_fund").unwrap(), 9),
            (prize, 1),
            (contracts, 1),
            (id("pad_campaign").unwrap(), u16::from(asset)),
        ]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let mut b = breach(&seat);
        for c in &v.corp.discard {
            assert_eq!(
                b.visit(&seat, seat.server("archives"), c, false),
                Some(Outcome::Leave)
            );
        }
        let rd = seat.server("rd");
        let asset_hit = Seen {
            id: Some(contracts),
            ..Default::default()
        };
        let win = Seen {
            id: Some(prize),
            ..Default::default()
        };
        assert_eq!(
            b.visit(&seat, rd, &asset_hit, false),
            Some(if asset {
                Outcome::Leave
            } else {
                Outcome::Trash
            })
        );
        assert_eq!(
            b.visit(&seat, rd, &win, false),
            Some(if asset {
                Outcome::Steal
            } else {
                Outcome::Leave
            })
        );
        p.apply(Action::Run("archives".into()));
        settle(&mut p);
        assert_eq!(p.observe().runner.trashable_access, asset);
        p.apply(Action::Run("rd".into()));
        settle(&mut p);
        assert_eq!(
            p.game.corp.discard.iter().any(|c| c.id == contracts),
            !asset
        );
        assert_eq!(p.game.runner.scored.iter().any(|c| c.id == prize), asset);
        assert_eq!(p.game.runner.points, if asset { 2 } else { 0 });
        let fee = if asset {
            4
        } else {
            contracts.card().trash.unwrap()
        };
        assert_eq!(p.game.runner.credits, 5 - fee);
        assert_eq!(p.observe().runner.credits, b.funds.cash);
        assert_eq!(p.observe().runner.points, b.points);
    }
}

fn breach(seat: &Seat<'_>) -> Breach {
    Breach::start(
        seat,
        Funding {
            cash: seat.credits,
            temporary: seat.view.corp.bad_pub,
            cards: seat.hand.len() as i64,
            ..Default::default()
        },
        seat.clicks - 1,
    )
}

#[test]
fn archives_skip_on_access_damage_and_pay_first_agenda_damage_once() {
    let mut p = access_position(json!({
        "runner":{"hand":["sure_gamble","sure_gamble","sure_gamble"],"credits":1},
        "corp":{"identity":"jinteki_personal_evolution","discard":["fetal_ai","project_atlas"]},
        "servers":[{"id":"remote1","root":[{"id":"phat_gioan_baotixita","rezzed":true}]}]
    }));
    p.game.bad_pub = 1;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let archives = seat.server("archives");
    let mut b = breach(&seat);
    assert_eq!(
        b.visit(&seat, archives, &v.corp.discard[0], false),
        Some(Outcome::Steal)
    );
    assert_eq!(b.funds.cards, 1);
    assert_eq!(
        b.visit(&seat, archives, &v.corp.discard[1], false),
        Some(Outcome::Steal)
    );
    assert_eq!(
        (b.funds.cash, b.funds.temporary, b.funds.cards, b.points),
        (0, 0, 0, 4)
    );
    assert_eq!(v.corp.discard.len() as i64 - b.claims.count, 0);
}

#[test]
fn one_steal_per_turn_still_allows_recovering_a_point_tax_by_trashing_its_source() {
    let mut p = access_position(json!({
        "corp":{"identity":"haarpsichord_studios_entertainment_unleashed","discard":["project_atlas","project_atlas"]},
        "rig":["brain_chip"],
        "servers":[{"id":"remote1","root":[{"id":"the_board","rezzed":true}]}]
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let archives = seat.server("archives");
    let mut b = breach(&seat);
    assert_eq!(
        b.visit(&seat, archives, &v.corp.discard[0], false),
        Some(Outcome::Steal)
    );
    assert_eq!(b.points, 1);
    assert_eq!(
        b.visit(&seat, archives, &v.corp.discard[1], false),
        Some(Outcome::Leave)
    );
    let remote = seat.server("remote1");
    assert_eq!(
        b.visit(&seat, remote, &remote.root[0], true),
        Some(Outcome::Trash)
    );
    assert_eq!(b.points, 4);
    p.apply(Action::Run("archives".into()));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 1);
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert_eq!(p.observe().runner.limit, v.runner.limit + 4);
    assert_eq!(p.observe().runner.points, b.points);
}

#[test]
fn an_agenda_stolen_after_trashing_the_board_enters_at_full_value() {
    for (board, gained) in [("the_board", 2), ("reboot_the_board", 1)] {
        let mut p = access_position(json!({
            "corp":{"discard":["project_atlas"]},
            "servers":[{"id":"remote1","root":[{"id":board,"rezzed":true}]}]
        }));
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let remote = seat.server("remote1");
        let mut b = breach(&seat);
        assert_eq!(
            b.visit(&seat, remote, &remote.root[0], true),
            Some(Outcome::Trash)
        );
        assert_eq!(b.points, gained);
        assert_eq!(
            b.visit(&seat, seat.server("archives"), &v.corp.discard[0], false),
            Some(Outcome::Steal)
        );
        assert_eq!(b.points, gained + 2);
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(p.observe().runner.points, gained);
        p.apply(Action::Run("archives".into()));
        settle(&mut p);
        assert_eq!(p.observe().runner.points, gained + 2);
    }
}

#[test]
fn an_unknown_damage_discard_with_a_draw_trigger_cannot_guarantee_a_follow_up() {
    let p = access_position(json!({
        "runner":{"hand":["ive_had_worse","sure_gamble"]},"corp":{"discard":["shock"]}
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let mut b = breach(&seat);
    assert_eq!(
        b.visit(&seat, seat.server("archives"), &v.corp.discard[0], false),
        None
    );
    assert_eq!(b.funds.cards, 2);
}

#[test]
fn an_unknown_archives_is_free_only_without_reveal_hazards_or_jack_out_income() {
    for (extra, jack, free) in [
        (None, false, true),
        (Some("cyberdex_virus_suite"), false, false),
        (Some("shock"), false, false),
        (None, true, false),
    ] {
        let mut rig = vec!["corroder"];
        if jack {
            rig.push("au_revoir");
        }
        let mut p = access_position(json!({
            "corp":{"discard":["hedge_fund","project_atlas","sds_drone_deployment","hedge_fund","project_atlas"]},
            "rig":rig
        }));
        p.game.runner.points = 5;
        for card in &mut p.game.corp.discard {
            card.faceup = false;
        }
        p.opponent = List::from([
            (id("hedge_fund").unwrap(), 10),
            (id("project_atlas").unwrap(), 2),
            (id("sds_drone_deployment").unwrap(), 1),
        ]);
        if let Some(print) = extra {
            p.opponent.insert(id(print).unwrap(), 1);
        }
        let v = p.observe();
        assert_eq!(v.corp.discard.len(), 5);
        assert!(v.corp.discard.iter().all(|p| p.print().is_none()));
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(
            seat.free_archives_access(seat.server("archives")),
            free,
            "{extra:?} {jack}"
        );
    }
}

#[test]
fn stacked_taxes_are_cleared_in_order_and_a_spare_click_saves_the_steal_fee() {
    for (clicks, cash, wins, guard, agenda) in [
        (2, 6, true, "strongbox", "napd_contract"),
        (2, 5, false, "strongbox", "napd_contract"),
        (3, 5, true, "strongbox", "napd_contract"),
        (2, 5, true, "old_hollywood_grid", "project_atlas"),
    ] {
        let mut p = access_position(json!({
            "clicks":clicks,
            "runner":{"credits":cash,"scored":["project_vitruvius","project_vitruvius"]},
            "corp":{"scored":["project_vitruvius","project_vitruvius"]},
            "servers":[{"id":"remote1","root":[
                {"id":guard,"rezzed":true},
                {"id":"red_herrings","rezzed":true},
                {"id":agenda,"counters":{"advancement":2}}
            ]}]
        }));
        let prize = id(agenda).unwrap();
        p.opponent = List::from([
            (id("hedge_fund").unwrap(), 8),
            (id(guard).unwrap(), 1),
            (id("red_herrings").unwrap(), 1),
            (prize, 1),
        ]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let site = seat.server("remote1");
        let mut b = breach(&seat);
        let mut stored = vec![];
        let mut seen = Seen {
            id: Some(prize),
            ..Default::default()
        };
        seen.counters.advancement = 2;
        assert_eq!(b.visit(&seat, site, &seen, true), Some(Outcome::Leave));
        for card in [&site.root[1], &site.root[0]] {
            if b.visit(&seat, site, card, true) == Some(Outcome::Trash) {
                stored.push(card.id.unwrap());
            }
        }
        assert_eq!(b.points, v.runner.goal - 2);
        let next = seat.return_steal(
            site,
            prize::Agenda::installed(prize, &seen),
            b.return_tax.expect("at least the cash tax"),
        );
        assert_eq!(
            next.is_some_and(|fee| fee.credits <= b.funds.cash && fee.clicks < b.clicks),
            wins,
            "{clicks}/{cash}/{guard}"
        );
        let visit = |p: &mut Pilot| {
            if wins {
                let chosen = p.step();
                assert_eq!(
                    chosen.server.as_deref(),
                    Some("remote1"),
                    "{clicks}/{cash}/{guard} {chosen:?}"
                );
            } else {
                p.apply(Action::Run("remote1".into()));
            }
        };
        visit(&mut p);
        let mut order = vec![];
        for _ in 0..100 {
            if p.game.phase == Phase::Action || p.game.winner.is_some() {
                break;
            }
            let state = p.observe();
            if state.phase == "access" {
                order.push(state.accessing.unwrap().id.unwrap().name());
            }
            if p.game.side == Runner {
                p.step();
            } else if p.game.actions().contains(&Action::Continue) {
                p.pass();
            } else {
                p.apply(p.game.actions().remove(0));
            }
        }
        assert_eq!(order, [agenda, "red_herrings", guard]);
        assert_eq!(
            p.observe().runner.credits,
            b.funds.cash,
            "{clicks}/{cash}/{guard}"
        );
        assert_eq!(p.observe().runner.clicks, b.clicks);
        assert_eq!(
            p.game.corp.discard.iter().map(|c| c.id).collect::<Vec<_>>(),
            stored
        );
        visit(&mut p);
        settle(&mut p);
        assert_eq!(p.game.winner == Some(Runner), wins);
    }
}

#[test]
fn a_global_steal_limit_removes_blind_agenda_rewards_but_preserves_growth() {
    let p = access_position(json!({
        "corp":{"hand":["project_atlas"],"deck":["project_atlas","hedge_fund","hedge_fund"]},
        "rig":["medium"]
    }));
    let mut v = p.observe();
    let rank = |v: &trace7_rules::observation::Observation, server: &str| {
        Seat::new(v, &p.memory, p.context()).run(server, 0)
    };
    let open = rank(&v, "rd");
    v.runner.steal_limits.all = true;
    let charge = rank(&v, "rd");
    assert!(charge > 0 && charge < open);
    assert!(rank(&v, "hq") <= 0);
    v.rig.clear();
    assert!(rank(&v, "rd") <= 0);
}

#[test]
fn a_spent_limit_releases_the_reserve_for_unknown_accesses() {
    let p = access_position(json!({
        "servers":[{"id":"rd","root":[{"id":"red_herrings","rezzed":true}]}]
    }));
    let mut v = p.observe();
    v.access_server = Some("rd".into());
    v.access_index = 1;
    v.access_total = Some(2);
    for (spent, expected) in [(false, 5), (true, 0)] {
        v.runner.steal_limits.outside_archives = spent;
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.remaining_steal_fee(&Seen::default()), expected);
    }
}

#[test]
fn the_remote_entry_fee_and_a_paid_steal_share_one_purse() {
    for (bank, temporary, wins) in [(4, 0, false), (5, 0, true), (4, 1, true)] {
        let mut p = access_position(json!({
            "corp":{"identity":"gagarin_deep_space_expanding_the_horizon"},
            "runner":{"credits":bank},
            "servers":[{"id":"remote1","root":["napd_contract"]}]
        }));
        p.game.runner.points = p.game.goal - 2;
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.bad_pub = temporary;
        let prize = id("napd_contract").unwrap();
        p.opponent.insert(prize, 1);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let room = seat.server("remote1");
        assert_eq!(seat.known_steal_cost(room).unwrap().credits, 5);
        let steal = seat.steal_taxes(room).steal_cost(0, definition(prize));
        assert_eq!(seat.root_entry_fee(room) + steal.credits, 5);
        let mut b = breach(&seat);
        assert_eq!(
            b.visit(&seat, room, &room.root[0], true),
            Some(if wins { Outcome::Steal } else { Outcome::Leave })
        );
        if wins {
            assert_eq!(b.funds.cash + b.funds.temporary, 0);
            p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}

#[test]
fn a_paid_trash_changes_the_grip_and_the_observers_for_the_next_visit() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "runner":{"hand":vec!["sure_gamble"; 4],"credits":15},
            "servers":[
                {"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]},
                {"id":"remote2","root":[{"id":"hostile_architecture","rezzed":true}]}
            ]
        }),
        &[("hostile_infrastructure", 1), ("hostile_architecture", 1)],
    );
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let mut b = breach(&s);
    for site in ["remote1", "remote2"] {
        let room = s.server(site);
        assert_eq!(b.visit(&s, room, &room.root[0], true), Some(Outcome::Trash));
        assert_eq!(b.funds.cards, 1);
    }
    let predicted = b.funds.cash;
    for room in ["remote1", "remote2"] {
        super::historical_damage::attack(&mut p, room);
        assert_eq!(p.game.runner.hand.len(), 1);
    }
    assert_eq!(p.game.runner.credits as i64, predicted);
}

// A printed price and a per-advancement tax are one steal quote, regardless
// of how many other cards share the root or how the entry was funded.
#[test]
fn the_steal_quote_and_the_access_spend_agree_at_each_threshold() {
    for (taxing, rate) in [("utopia_fragment", 2i64), ("reboot_utopia_fragment", 3)] {
        for (cash, temporary) in [(1i64, 0i64), (2, 0), (3, 0), (4, 0), (1, 1), (1, 2)] {
            for mixed in [false, true] {
                let mut root = vec![json!({"id":"project_atlas","counters":{"advancement":1}})];
                if mixed {
                    root.push(json!({"id":"sansan_city_grid","rezzed":true}));
                }
                let mut p = access_position(json!({
                    "corp":{"scored":[taxing]},
                    "runner":{"credits":cash},
                    "servers":[{"id":"remote1","root":root}]
                }));
                p.game.bad_pub = temporary as u8;
                p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
                let v = p.observe();
                let seat = Seat::new(&v, &p.memory, p.context());
                let site = seat.server("remote1");
                let expected = if cash + temporary >= rate {
                    (Outcome::Steal, cash - (rate - temporary).max(0), 2)
                } else {
                    (Outcome::Leave, cash, 0)
                };
                let quote = seat.future_steal(site, id("project_atlas").unwrap());
                assert_eq!(quote, Some((rate, 0, 0)));
                let mut branch = breach(&seat);
                let outcome = branch.visit(&seat, site, &site.root[0], true).unwrap();
                assert_eq!((outcome, branch.funds.cash, branch.points), expected);
                p.apply(Action::Run("remote1".into()));
                settle(&mut p);
                let actual = p.observe();
                assert_eq!(
                    (actual.runner.credits, actual.runner.points),
                    (expected.1, expected.2)
                );
            }
        }
    }
}

#[test]
fn the_host_offer_uses_the_balance_after_paying_for_access() {
    for (cash, win) in [(4, false), (5, true)] {
        let mut p = access_position(json!({
            "corp":{"identity":"gagarin_deep_space_expanding_the_horizon"},
            "runner":{"credits":cash},
            "rig":["film_critic"],
            "servers":[{"id":"remote1","root":["napd_contract"]}]
        }));
        p.game.goal = 2;
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(p.game.winner == Some(Runner), win);
        assert_eq!(p.game.runner.credits, if win { 0 } else { 3 });
        assert_eq!(
            p.game.hosted.iter().any(|p| p.id.name() == "napd_contract"),
            !win
        );
    }
}

#[test]
fn suppressing_the_specific_agenda_keeps_its_visible_advancement_tax() {
    let mut p = access_position(json!({
        "corp":{"scored":["utopia_fragment"]},
        "runner":{"credits":8},
        "servers":[{"id":"remote1","root":[{"id":"napd_contract","counters":{"advancement":2}},{"id":"cyberdex_virus_suite","rezzed":true}]}]
    }));
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    let mut v = p.observe();
    for (suppressed, cost) in [(false, 8), (true, 4)] {
        let room = v.servers.iter_mut().find(|s| s.id == "remote1").unwrap();
        room.root[0].suppressed = suppressed;
        let seat = Seat::new(&v, &p.memory, p.context());
        let site = seat.server("remote1");
        assert_eq!(
            seat.future_steal(site, id("napd_contract").unwrap()),
            Some((cost, 0, 0))
        );
        let mut b = breach(&seat);
        assert_eq!(
            b.visit(&seat, site, &site.root[0], true),
            Some(Outcome::Steal)
        );
        assert_eq!((b.funds.cash, b.points), (8 - cost, 2));
    }
}

#[test]
fn only_the_active_lockdown_taxes_a_steal() {
    for (active, price) in [(true, 6), (false, 0)] {
        let mut p = access_position(json!({
            "corp":{"hand":["napd_cordon"]},
            "runner":{"credits":6},
            "servers":[{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":1}}]}]
        }));
        let mut cordon = p.game.corp.hand.pop().unwrap();
        cordon.faceup = true;
        if active {
            p.game.corp.resolving.push(cordon);
        } else {
            p.game.corp.removed.push(cordon);
        }
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let site = s.server("remote1");
        assert_eq!(
            s.future_steal(site, id("project_atlas").unwrap()),
            Some((price, 0, 0))
        );
        let mut b = breach(&s);
        assert_eq!(b.visit(&s, site, &site.root[0], true), Some(Outcome::Steal));
        assert_eq!((b.funds.cash, b.points), (6 - price, 2));
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        let actual = p.observe();
        assert_eq!(
            (actual.runner.credits, actual.runner.points),
            (6 - price, 2)
        );
    }
}

const HAARP: &str = "haarpsichord_studios_entertainment_unleashed";
const REBOOT_HAARP: &str = "reboot_haarpsichord_studios_entertainment_unleashed";

#[test]
fn a_limited_steal_is_not_a_second_visible_archives_prize() {
    for (identity, wins) in [(HAARP, false), (REBOOT_HAARP, true)] {
        let mut p = access_position(json!({
            "corp":{"identity":identity,"discard":["project_atlas","project_atlas"]},
            "runner":{"scored":["priority_requisition"]}
        }));
        p.game.goal = 6;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let site = s.server("archives");
        assert_eq!(s.visible_win(site), wins);
        assert_eq!(s.finishing_run().is_some_and(|(_, certain)| certain), wins);
        let mut b = breach(&s);
        for card in &v.corp.discard {
            b.visit(&s, site, card, false).unwrap();
        }
        let expected = if wins { 7 } else { 5 };
        assert_eq!(b.points, expected);
        p.apply(Action::Run("archives".into()));
        settle(&mut p);
        assert_eq!(p.game.runner.points as i64, expected);
    }
}

#[test]
fn two_remote_steals_share_a_single_allowance_for_either_identity() {
    for identity in [HAARP, REBOOT_HAARP] {
        let mut p = access_position(json!({
            "corp":{"identity":identity},
            "runner":{"scored":["priority_requisition"]},
            "servers":[{"id":"remote1","root":["project_atlas"]},{"id":"remote2","root":["project_atlas"]}]
        }));
        p.game.goal = 7;
        let sites = ["remote1", "remote2"];
        for server in sites {
            p.game.server_mut(server).unwrap().root[0].runner_seen = true;
        }
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert!(!s.finishing_run().is_some_and(|(_, certain)| certain));
        let mut b = breach(&s);
        for server in sites {
            let site = s.server(server);
            b.visit(&s, site, &site.root[0], true).unwrap();
        }
        assert_eq!(b.points, 5);
        for server in sites {
            p.apply(Action::Run(server.into()));
            settle(&mut p);
        }
        assert_eq!(p.game.runner.points, 5);
    }
}

#[test]
fn only_the_reboot_identity_allows_an_archives_steal_and_a_remote_in_either_order() {
    for identity in [HAARP, REBOOT_HAARP] {
        for first in ["archives", "remote1"] {
            let mut p = access_position(json!({
                "corp":{"identity":identity,"discard":["project_atlas"]},
                "runner":{"scored":["priority_requisition"]},
                "servers":[{"id":"remote1","root":["project_atlas"]}]
            }));
            p.game.goal = 7;
            p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
            let v = p.observe();
            let s = Seat::new(&v, &p.memory, p.context());
            let both = identity == REBOOT_HAARP;
            assert_eq!(s.finishing_run().is_some_and(|(_, certain)| certain), both);
            let second = if first == "archives" {
                "remote1"
            } else {
                "archives"
            };
            let mut b = breach(&s);
            for server in [first, second] {
                let site = s.server(server);
                let remote = server == "remote1";
                let card = if remote {
                    &site.root[0]
                } else {
                    &v.corp.discard[0]
                };
                b.visit(&s, site, card, remote).unwrap();
            }
            let expected = if both { 7 } else { 5 };
            assert_eq!(b.points, expected);
            for server in [first, second] {
                p.apply(Action::Run(server.into()));
                settle(&mut p);
            }
            assert_eq!(p.game.runner.points as i64, expected);
        }
    }
}

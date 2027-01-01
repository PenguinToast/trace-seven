use super::super::super::roots::{choose_action, has};
use super::*;
use crate::Action;
use trace7_cards::Central;

fn board_limit(b: &Board, name: &str) -> Value {
    let v = frame(b, Runner);
    let pieces = v["rig"].as_array().unwrap().iter().chain(
        v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["root"].as_array().unwrap()),
    );
    pieces.into_iter().find(|p| p["id"] == name).unwrap()["turnLimits"][0]["used"].clone()
}

fn play_event(b: &mut Board, name: &str, cost: i16, lane: &str) {
    let uid = hand(b, name);
    choose_action(b, Action::Play { uid, cost });
    resolve(b, |_, a| a["server"] == lane);
}

#[test]
fn a_crosslink_click_spends_the_first_run_bonus_so_pichacao_returns_on_the_next_gain() {
    let mut b = ready(&[Crosslink, Workbench], &[]);
    let host = install(&mut b, "palisade", "hq");
    let graffiti = hand(&mut b, "pichacao");
    crate::runner::install_free(&mut b.game, graffiti).unwrap();
    resolve(&mut b, |b, a| a["target"] == b.game.handle(piece(b, host)));
    assert_eq!(piece(&b, graffiti).host, Some(host));

    let limits = |b: &Board| {
        let v = frame(b, Runner);
        let hosted = &server(&v, "hq")["ice"][0]["hosted"][0];
        assert_eq!(hosted["id"], "pichacao");
        [
            board_limit(b, "heist_hardware_crosslink"),
            hosted["turnLimits"][0]["used"].clone(),
        ]
    };
    let before = b.game.runner.clicks;
    assert_eq!(limits(&b), [json!(false), json!(false)]);
    make_run(&mut b, "archives", false);
    assert_eq!(b.game.runner.clicks, before + 1);
    assert_eq!(used(&b), json!(["crosslink", "workbench"]));
    assert_eq!(limits(&b), [json!(true), json!(true)]);
    start_run(&mut b, "hq");
    resolve(&mut b, |_, a| a["answer"] == true);
    assert_eq!(b.game.runner.clicks, before + 2);
    assert!(has(&b.game.runner.hand, graffiti));
}

#[test]
fn tailwind_cannot_fund_the_event_itself_and_recharges_after_a_stopped_run() {
    let mut b = ready(&[Slipstream, Workbench], &[]);
    make_run(&mut b, "archives", false);
    assert_eq!(used(&b), json!([]));
    live(&mut b, "palisade", "hq");
    resolve(&mut b, |_, _| false);
    b.game.runner.credits = 0;
    let uid = hand(&mut b, "tread_lightly");
    let event = Action::Play { uid, cost: 1 };
    assert!(!b.game.actions().contains(&event));
    b.game.runner.credits = 1;
    choose_action(&mut b, event);
    resolve(&mut b, |_, a| a["server"] == "hq");
    assert!(
        !b.game
            .this_turn
            .successful
            .servers()
            .iter()
            .any(|s| s == "hq")
    );
    assert_eq!(b.game.runner.credits, 4);
    assert_eq!(used(&b), json!(["slipstream"]));
    play_event(&mut b, "tread_lightly", 1, "hq");
    assert_eq!(b.game.runner.credits, 3);
    end_turn(&mut b);
    end_turn(&mut b);
    assert_eq!(used(&b), json!([]));
    let before = b.game.runner.credits;
    play_event(&mut b, "jailbreak", 0, "rd");
    assert_eq!(b.game.runner.credits, before + 4);
}

#[test]
fn workbench_ignores_non_programs_and_pays_once_after_a_program_is_installed() {
    let mut b = ready(&[Slipstream, Workbench], &[]);
    on_rig(&mut b, "daily_casts");
    assert_eq!(used(&b), json!([]));
    let size = b.game.runner.hand.len();
    let uid = hand(&mut b, "makler");
    let cost = piece(&b, uid).id.card().cost.unwrap();
    b.game.runner.credits = cost;
    choose_action(
        &mut b,
        Action::Install {
            uid,
            server: None,
            cost,
        },
    );
    resolve(&mut b, |_, _| false);
    assert!(has(&b.game.rig, uid));
    assert_eq!(b.game.runner.credits, 2);
    assert_eq!(b.game.runner.hand.len(), size + 1);
    assert_eq!(used(&b), json!(["workbench"]));
    on_rig(&mut b, "unity");
    assert_eq!(b.game.runner.credits, 2);
    assert_eq!(b.game.runner.hand.len(), size + 1);
}

#[test]
fn the_corp_workbench_counts_any_runner_install_and_tailwind_requires_no_successful_run() {
    let mut b = ready(&[], &[Slipstream, Workbench]);
    let before = b.game.corp.credits;
    install(&mut b, "palisade", "hq");
    assert_eq!(used(&b), json!([]));
    assert_eq!(board_limit(&b, "heist_upgrade_workbench"), false);
    on_rig(&mut b, "daily_casts");
    on_rig(&mut b, "makler");
    assert_eq!(used(&b), json!(["workbench"]));
    assert_eq!(board_limit(&b, "heist_upgrade_workbench"), true);
    assert_eq!(b.game.corp.credits, before + 2);
    assert_eq!(systems(&b)["endCredits"]["slipstream"], 2);
    end_turn(&mut b);
    assert_eq!(board_limit(&b, "heist_upgrade_workbench"), false);
    assert_eq!(b.game.corp.credits, before + 4);
    end_turn(&mut b);
    let balance = b.game.corp.credits;
    let bench = b
        .game
        .installed()
        .find(|p| p.id.name() == "heist_upgrade_workbench")
        .unwrap()
        .uid;
    b.game.trash_unpreventable(Runner, bench).unwrap();
    b.game.settle().unwrap();
    on_rig(&mut b, "unity");
    make_run(&mut b, "archives", false);
    assert_eq!(systems(&b)["endCredits"]["slipstream"], 0);
    end_turn(&mut b);
    assert_eq!(b.game.corp.credits, balance);
}

fn lift(b: &mut Board, uid: Uid) {
    b.game.return_to_hand(uid).unwrap();
    b.game.settle().unwrap();
    assert!(has(&b.game.runner.hand, uid));
}

fn reinstall(b: &mut Board, uid: Uid) {
    crate::runner::install_free(&mut b.game, uid).unwrap();
    b.game.settle().unwrap();
    assert!(has(&b.game.rig, uid));
}

#[test]
fn offline_hardware_cannot_claim_a_missed_first_program_or_first_breach() {
    for (key, lane) in [(Switchboard, Central::Hq), (Index, Central::Rd)] {
        let mut b = ready(&[key, Workbench], &[]);
        let mut alternate = b.reopen();
        assert_eq!(accesses(&mut alternate, lane), 2);
        let cards = b
            .game
            .rig
            .iter()
            .filter(|p| p.id.card().kind == Kind::Hardware)
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        assert_eq!(cards.len(), 2);
        for &uid in &cards {
            lift(&mut b, uid);
        }
        on_rig(&mut b, "makler");
        assert_eq!(accesses(&mut b, lane), 1);
        assert_eq!(used(&b), json!([]));
        for uid in cards {
            reinstall(&mut b, uid);
        }
        assert_eq!(used(&b), json!([key, Workbench]));
        let credits = b.game.runner.credits;
        let size = b.game.runner.hand.len();
        on_rig(&mut b, "unity");
        assert_eq!(accesses(&mut b, lane), 1);
        assert_eq!(b.game.runner.credits, credits);
        assert_eq!(b.game.runner.hand.len(), size);
        assert_eq!(
            board_limit(&b, &format!("heist_hardware_{}", key.key())),
            true
        );
    }
}

#[test]
fn a_missed_second_hq_breach_leaves_the_echo_loop_repeat_available_for_rd() {
    let mut b = ready(&[Afterimage, Workbench], &[]);
    let card = b
        .game
        .rig
        .iter()
        .find(|p| p.id.name() == "heist_hardware_afterimage")
        .unwrap()
        .uid;
    lift(&mut b, card);
    accesses(&mut b, Hq);
    accesses(&mut b, Hq);
    reinstall(&mut b, card);
    accesses(&mut b, Rd);
    assert_eq!(systems(&b)["repeatTargets"], json!(["rd"]));
    let balance = b.game.runner.credits;
    accesses(&mut b, Rd);
    assert_eq!(b.game.runner.credits, balance + 2);
    assert_eq!(used(&b), json!(["afterimage"]));
}

#[test]
fn rezzing_probe_or_workbench_late_cannot_recover_the_first_qualifying_refund() {
    let mut b = ready(&[], &[Probe, Workbench]);
    let upgrades = b
        .game
        .installed()
        .filter(|p| p.id.card().kind == Kind::Upgrade)
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    assert_eq!(upgrades.len(), 2);
    for &uid in &upgrades {
        b.game.derez(uid).unwrap();
    }
    let rez = |b: &mut Board, server: &str| {
        let uid = install(b, "palisade", server);
        start_run(b, server);
        resolve(b, |b, a| {
            a["kind"] == "rez" && a["card"] == b.game.handle(piece(b, uid))
        });
        assert!(piece(b, uid).rezzed);
    };
    b.game.corp.credits = 20;
    on_rig(&mut b, "daily_casts");
    rez(&mut b, "archives");
    assert_eq!(used(&b), json!([]));
    for uid in upgrades {
        b.game.complete_rez(uid, 0).unwrap();
    }
    assert_eq!(used(&b), json!(["probe", "workbench"]));
    let credits = b.game.corp.credits;
    on_rig(&mut b, "makler");
    rez(&mut b, "rd");
    assert_eq!(b.game.corp.credits, credits - 3);
}

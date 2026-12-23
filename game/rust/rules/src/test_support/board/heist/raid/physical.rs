use super::*;
use trace7_catalog::{CURRENT_CARD_POOL, Scope};
use trace7_heist::System;

fn start() -> Attempt {
    first(1, STARTER, 1)
}
fn enter(h: Attempt) -> Board {
    open(h, "systems-board")
}
fn switchboard(b: &Board) -> bool {
    raid(b)["systems"]["corp"]
        .as_array()
        .unwrap()
        .contains(&json!("switchboard"))
}
fn clear(b: &mut Board, actor: Side, uid: Uid) {
    b.game.trash_unpreventable(actor, uid).unwrap();
    b.game.settle().unwrap();
    assert!(!b.game.installed().any(|p| p.uid == uid));
}

#[test]
fn the_initial_rezzed_guard_hides_its_face_after_derez() {
    let mut b = enter(hq(first(2, STARTER, 4)));
    let uid = b
        .game
        .servers
        .iter()
        .flat_map(|s| &s.ice)
        .find(|p| p.rezzed)
        .unwrap()
        .uid;
    let expected = json!(piece(&b, uid).id);
    let face = |b: &Board| {
        let v = frame(b, Runner);
        v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["ice"].as_array().unwrap())
            .find(|v| v["uid"] == b.game.handle(piece(b, uid)))
            .unwrap()["id"]
            .clone()
    };
    assert_eq!(face(&b), expected);
    b.game.derez(uid).unwrap();
    assert!(face(&b).is_null());
    b.game.complete_rez(uid, 0).unwrap();
    assert_eq!(face(&b), expected);
}

#[test]
fn the_actual_prize_is_public_but_outside_constructed_play_and_recoverable_from_archives() {
    let mut b = enter(start());
    let prize = hardware(&b);
    let print = piece(&b, prize).id;
    assert_eq!(print.name(), "heist_agenda_switchboard");
    assert_eq!(
        server(&frame(&b, Runner), "remote1")["root"][0]["id"],
        print.name()
    );
    let scope = Scope::new(CURRENT_CARD_POOL, Some("open")).unwrap();
    assert!(!scope.all().contains(&print));
    assert!(!scope.nameable(true).contains(&print));
    b.game.award(prize, Runner).unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.runner.points, 1);
    assert_eq!(raid(&b)["systemTarget"]["status"], "stolen");
    assert_eq!(raid(&b)["systems"]["runner"], json!([]));
    breach(&mut b, "archives");
    breach(&mut b, "hq");
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(raid(&b)["bonus"], true);
    let mut lab = enter(next(start(), Stolen, None));
    let hardware_copy = lab
        .game
        .rig
        .iter()
        .find(|p| p.id.name() == "heist_hardware_switchboard")
        .unwrap();
    assert_eq!(hardware_copy.id.card().kind, Kind::Hardware);
    let uid = hardware_copy.uid;
    assert_eq!(raid(&lab)["systems"]["runner"], json!(["switchboard"]));
    clear(&mut lab, Corp, uid);
    assert_eq!(raid(&lab)["systems"]["runner"], json!([]));

    let mut b = enter(start());
    let prize = hardware(&b);
    clear(&mut b, Corp, prize);
    assert_eq!(raid(&b)["systemTarget"]["status"], "archives");
    breach(&mut b, "archives");
    assert_eq!(raid(&b)["systemTarget"]["status"], "stolen");
    breach(&mut b, "hq");
    assert_eq!(raid(&b)["bonus"], true);
}

#[test]
fn both_seats_see_the_extra_grip_size_only_while_the_hardware_is_installed() {
    let mut h = start();
    let job = h.route.job;
    h.route
        .sites
        .iter_mut()
        .find(|s| s.job == job)
        .unwrap()
        .system = System::Haven;
    let mut b = enter(next(h, Stolen, None));
    let haven = b
        .game
        .rig
        .iter()
        .find(|p| p.id.name() == "heist_hardware_haven")
        .unwrap();
    let uid = haven.uid;
    for side in [Corp, Runner] {
        let r = &frame(&b, side)["runner"];
        assert_eq!(r["handSize"], 7);
        assert_eq!(
            r["handSizeSources"],
            json!([{"id":haven.id,"uid":b.game.handle(haven),"amount":2}])
        );
    }
    clear(&mut b, Corp, uid);
    let v = frame(&b, Runner);
    assert_eq!(v["runner"]["handSize"], 5);
    assert!(v["runner"].get("handSizeSources").is_none());
}

#[test]
fn a_scored_system_still_pays_cash_but_the_finale_upgrade_requires_its_own_active_copy() {
    let mut b = enter(start());
    let prize = hardware(&b);
    edit(&mut b, prize).advancement = 4;
    b.game.award(prize, Corp).unwrap();
    b.game.settle().unwrap();
    assert_eq!(raid(&b)["systemTarget"]["status"], "scored");
    assert_eq!(b.game.corp.points, 1);
    breach(&mut b, "archives");
    breach(&mut b, "hq");
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(raid(&b)["bonus"], false);
    let mut h = hq(next(next(start(), Scored, None), Off, None));
    assert_eq!(deal(&h, "systems-board").setup.runner.credits, 13);
    assert!(h.route.control()[0].contains(&System::Switchboard));
    h.loadout.gear = Some(["makler", "sang_kancil"].map(|p| id(p).unwrap()));
    let mut boss = enter(h);
    let card = boss
        .game
        .server("hq")
        .unwrap()
        .root
        .iter()
        .find(|p| p.id.name() == "heist_upgrade_switchboard")
        .unwrap();
    assert!(card.rezzed);
    let uid = card.uid;
    assert!(switchboard(&boss));
    let mut during = boss.reopen();
    run::start(
        &mut during.game,
        "remote1",
        None,
        trace7_cards::Run {
            suppress_root: true,
            ..trace7_cards::Run::ANY
        },
    )
    .unwrap();
    assert!(switchboard(&during));
    during.game.run.as_mut().unwrap().server = "hq".into();
    assert!(!switchboard(&during));
    assert!(switchboard(&boss));
    boss.game.derez(uid).unwrap();
    let v = frame(&boss, Runner);
    let upgrade = server(&v, "hq")["root"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["uid"] == boss.game.handle(piece(&boss, uid)))
        .unwrap();
    assert!(upgrade.get("id").is_none());
    assert!(!switchboard(&boss));
    boss.game.complete_rez(uid, 0).unwrap();
    assert!(switchboard(&boss));
    clear(&mut boss, Runner, uid);
    assert!(!switchboard(&boss));
}

#[test]
fn four_upgrades_share_the_table_with_the_scoring_remote_after_three_misses() {
    let mut b = enter(hq(start()));
    let copies = b
        .game
        .servers
        .iter()
        .flat_map(|s| {
            s.root
                .iter()
                .filter(|p| p.id.name().starts_with("heist_upgrade_"))
                .map(|p| (s.id.as_str(), p.id.name()))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        copies,
        [
            ("hq", "heist_upgrade_switchboard"),
            ("rd", "heist_upgrade_index"),
            ("archives", "heist_upgrade_perimeter"),
            ("remote1", "heist_upgrade_express")
        ]
    );
    let root = &b.game.server("remote1").unwrap().root;
    assert!(root.iter().any(|p| p.id.card().kind != Kind::Upgrade));
    assert_eq!(raid(&b)["systems"]["corp"].as_array().unwrap().len(), 4);
    let express = root
        .iter()
        .find(|p| p.id.name() == "heist_upgrade_express")
        .unwrap()
        .uid;
    clear(&mut b, Runner, express);
    assert_eq!(
        raid(&b)["systems"]["corp"],
        json!(["switchboard", "index", "perimeter"])
    );
}

#[test]
fn a_contract_requires_the_runner_to_trash_the_designated_rezzed_upgrade() {
    let h = at(3, "swift", 1, Job::Warehouse, Some(Contact::Courier));
    for by in [None, Some(Corp), Some(Runner)] {
        let mut b = enter(h.clone());
        if let Some(side) = by {
            let p = b
                .game
                .server("rd")
                .unwrap()
                .root
                .iter()
                .find(|p| p.id.card().kind == Kind::Upgrade)
                .unwrap();
            assert!(p.rezzed);
            assert_eq!(p.id.card().trash, Some(3));
            let uid = p.uid;
            clear(&mut b, side, uid);
            assert_eq!(
                raid(&b)["systemTarget"]["status"],
                if side == Runner { "stolen" } else { "removed" }
            );
        } else {
            breach(&mut b, "rd");
            assert_eq!(raid(&b)["systemTarget"]["status"], "installed");
        }
        breach(&mut b, "archives");
        breach(&mut b, "hq");
        assert_eq!(b.game.winner, Some(Runner));
        assert_eq!(raid(&b)["bonus"], by == Some(Runner));
    }
}

//! tests/engine/programInstall.test.ts. Every transaction is restored from
//! its authenticated state and its original journal before comparing seats.
use super::*;
use crate::native::matches::{
    plan::{Choice as Selection, Plan},
    playback,
    selective::restore,
    timing::Timing,
};
use trace7_rules::runner::Choice;

fn table(rig: &[&str], hand: &[&str], discard: &[&str], servers: Value) -> Table {
    Table::position(json!({
        "id":"quoted", "target":{"kind":"points"}, "side":"runner", "clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":20,
            "hand":hand,"discard":discard,"deck":["sure_gamble"]},
        "servers":servers,"rig":rig
    }))
}

fn offer(t: &Table, action: impl Fn(&Action) -> bool) -> usize {
    t.game
        .menu(Runner)
        .iter()
        .position(action)
        .unwrap_or_else(|| panic!("{:?}", t.game.menu(Runner)))
}

fn views(t: &Table, policy: &Timing) -> [Value; 2] {
    SIDES.map(|seat| {
        let mut v = board::view(&t.game, seat);
        policy.expose(seat, &mut v);
        v
    })
}

fn private(views: &[Value; 2], key: &str) {
    let runner = &views[Runner as usize];
    assert!(!runner[key].is_null(), "{key}");
    assert!(views[Corp as usize][key].is_null(), "{key}");
    let public = perspective::project(views, "public").unwrap();
    assert!(public[key].is_null(), "{key}");
    assert!(
        playback::compact(runner.clone())
            .unwrap()
            .get(key)
            .is_none()
    );
}

#[test]
fn the_review_is_private_but_the_recorded_selection_keeps_both_original_targets() {
    let mut t = table(&["cleaver", "rezeki"], &["unity"], &[], json!([]));
    for _ in 0..6 {
        if t.game
            .menu(Runner)
            .iter()
            .any(|a| matches!(a, Action::Install { .. }))
        {
            break;
        }
        t.apply(Action::Continue);
    }
    let i = offer(&t, |a| matches!(a, Action::Install { .. }));
    // An identical install at the same revision must not silently lose
    // either a single requested review or the standing preference.
    for key in ["review-programs", "stop/program-install/always", "windows"] {
        let mut policy = Timing::smart();
        policy.update(Runner, key).unwrap();
        let mut game = t.game.clone();
        policy.configure(&mut game);
        let install = Selection::single(&game, Runner, i).unwrap();
        let mut changed = game.clone();
        assert!(
            install
                .clone()
                .play_step(&mut changed, Runner, &mut Timing::smart())
                .is_err()
        );
        assert_eq!(game.revision(), changed.revision());
        assert_eq!(changed.trusted_game().runner.credits, 20);
        install.play_step(&mut game, Runner, &mut policy).unwrap();
        assert!(game.trusted_game().program_under_review().is_some());
    }
    t.game
        .apply_review(Runner, t.game.revision(), i, None)
        .unwrap();
    t.game = restore(&t.game);
    private(&views(&t, &Timing::smart()), "programInstall");
    let g = t.game.trusted_game();
    let ids: Vec<_> = g.rig.iter().map(|p| g.handle(p)).collect();
    let i = offer(&t, |a| *a == Action::Runner(Choice::Replace(g.rig[0].uid)));
    let choice = Selection::planned(&t.game, Runner, i, Plan::Install(ids.clone())).unwrap();
    let selected = choice.selected().unwrap();
    let group = playback::Group::program_removals(g, selected.replacements().unwrap()).unwrap();
    choice.apply(&mut t.game, Runner).unwrap();
    let movement = group.movement("runner");
    assert_eq!(movement["kind"], "select");
    assert_eq!(movement["purpose"], "trash");
    assert_eq!(movement["source"]["id"], "unity");
    assert_eq!(
        movement["targets"],
        json!([
            {"id":"cleaver","uid":ids[0]}, {"id":"rezeki","uid":ids[1]}
        ])
    );
}

#[test]
fn only_the_runner_controls_program_reviews_and_neither_setting_survives_in_replay() {
    let mut t = table(&["cleaver", "madani"], &["docklands_pass"], &[], json!([]));
    let mut policy = Timing::smart();
    policy.update(Runner, "review-programs").unwrap();
    policy.configure(&mut t.game);
    private(&views(&t, &policy), "reviewPrograms");
    let mut policy = Timing::smart();
    let always = "stop/program-install/always";
    assert!(policy.update(Corp, always).is_err());
    assert!(policy.update(Runner, "stop/program-install/pass").is_err());
    policy.update(Runner, always).unwrap();
    policy.configure(&mut t.game);
    let seats = views(&t, &policy);
    assert_eq!(seats[Runner as usize]["stops"]["program-install"], "always");
    assert!(seats[Corp as usize]["stops"]["program-install"].is_null());
    assert!(
        perspective::project(&seats, "public")
            .unwrap()
            .get("stops")
            .is_none()
    );
    assert!(
        playback::compact(seats[Runner as usize].clone())
            .unwrap()
            .get("stops")
            .is_none()
    );
}

#[test]
fn the_hosted_install_retains_the_muse_action_and_cause_under_both_review_policies() {
    for key in ["stop/program-install/always", "windows"] {
        let mut t = table(&[], &["muse"], &["unity"], json!([]));
        let g = t.game.trusted_game();
        let host = g.runner.hand[0].uid;
        let held = g.runner.discard[0].uid;
        t.choose(|a| matches!(a, Action::Install { uid, .. } if *uid == host));
        let mut timing = Timing::smart();
        timing.update(Runner, key).unwrap();
        timing.configure(&mut t.game);
        t.step(Action::Runner(Choice::Area(
            trace7_live::manual::cards::selection::ProgramArea::Heap,
        )));
        t.step(Action::Runner(Choice::Pick(held)));
        let g = t.game.trusted_game();
        assert_eq!(g.piece(held).unwrap().host, Some(host));
        let view = &t.last()[Runner as usize];
        assert!(view["programInstall"].is_null());
        let install = view["events"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|e| e["kind"] == "install")
            .unwrap();
        assert_eq!(install["host"], g.uid(host));
        assert_eq!(install["uid"], g.uid(held));
        assert_eq!(install["action"]["uid"], g.uid(host));
        let cause = json!({"kind":"card","id":"muse","uid":g.uid(host)});
        assert!(
            view["logMessages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|line| line["cause"] == cause && line["action"] == install["action"])
        );
    }
}

#[test]
fn moving_a_trojan_keeps_its_installation_and_public_action_while_hiding_the_destination_print() {
    let mut t = table(
        &[],
        &["hush"],
        &[],
        json!([
            {"id":"hq","ice":["palisade"]},
            {"id":"rd","ice":[{"id":"vertigo","rezzed":false}]}
        ]),
    );
    let g = t.game.trusted_game();
    let first = g.server("hq").unwrap().ice[0].uid;
    let second = g.server("rd").unwrap().ice[0].uid;
    let card = g.runner.hand[0].uid;
    t.choose(|a| matches!(a, Action::Install { uid, .. } if *uid == card));
    t.step(Action::Runner(Choice::Host(first)));
    let g = t.game.trusted_game();
    assert_eq!(g.piece(card).unwrap().host, Some(first));
    let installed = g.piece(card).unwrap().installed;
    let copy = g.uid(card);
    let destination = g.uid(second);
    t.choose(|a| matches!(a, Action::Ability { uid, .. } if *uid == card));
    if t.game
        .menu(Runner)
        .contains(&Action::Runner(Choice::Pick(second)))
    {
        t.step(Action::Runner(Choice::Pick(second)));
    }
    let g = t.game.trusted_game();
    assert_eq!(g.uid(card), copy);
    assert_eq!(g.piece(card).unwrap().installed, installed);
    assert_eq!(g.piece(card).unwrap().host, Some(second));
    for seat in ["corp", "runner", "public"] {
        let frames = t
            .frames
            .iter()
            .map(|frame| frame.view(seat))
            .collect::<Vec<_>>();
        let receipts = frames
            .iter()
            .flat_map(|v| v["boardReceipts"].as_array().into_iter().flatten())
            .collect::<Vec<_>>();
        let movement = receipts
            .iter()
            .find(|r| r["kind"] == "move" && r["uid"] == copy && r["host"] == destination)
            .unwrap_or_else(|| panic!("{seat} {receipts:?}"));
        let click = receipts
            .iter()
            .find(|r| r["kind"] == "clicks" && r["action"]["uid"] == copy)
            .unwrap();
        assert_eq!(movement["action"], click["action"]);
        assert!(movement["event"].is_string());
        let event = frames
            .iter()
            .flat_map(|v| v["events"].as_array().into_iter().flatten())
            .find(|e| e["eventId"] == movement["event"])
            .expect("the move is linked to a public event");
        assert_eq!(event["action"], click["action"]);
        assert_eq!(
            event["cause"],
            json!({"kind":"card","id":"hush","uid":copy})
        );
        assert!(!event.to_string().to_lowercase().contains("vertigo"));
        let entry = frames
            .iter()
            .flat_map(|v| v["logMessages"].as_array().into_iter().flatten())
            .find(|line| {
                line["action"] == movement["action"]
                    && line["message"]["key"] == "{card} hosts {card2}"
            })
            .unwrap_or_else(|| panic!("{seat} {:?}", frames.last().unwrap()["logMessages"]));
        assert_eq!(
            entry["cause"],
            json!({"kind":"card","id":"hush","uid":copy})
        );
        assert!(!entry.to_string().to_lowercase().contains("vertigo"));
    }
}

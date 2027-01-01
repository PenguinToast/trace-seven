use super::*;
use crate::view::{action, view};

pub(super) fn remote(g: &mut Game, name: &str, cards: &[(&str, bool)]) -> Vec<Uid> {
    let mut site = crate::Server {
        id: name.into(),
        root: vec![],
        ice: vec![],
    };
    let mut ids = vec![];
    for &(card, rezzed) in cards {
        let uid = install(g, card);
        let mut p = g.take(uid).unwrap();
        p.rezzed = rezzed;
        if p.id.card().kind == Kind::Ice {
            site.ice.push(p);
        } else {
            site.root.push(p);
        }
        ids.push(uid);
    }
    g.servers.push(site);
    ids
}

fn activate(g: &mut Game, uid: Uid) {
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
}

fn choose_remote(g: &mut Game) {
    let route = g
        .actions()
        .into_iter()
        .find(|a| action(g, a)["mode"] == "remote1")
        .unwrap();
    g.apply(route).unwrap();
}

#[test]
fn remote_cost_is_paid_only_once_and_the_root_is_blank_through_rez_and_success() {
    let mut g = table();
    let uid = install(&mut g, "light_the_fire");
    let activate = Action::Ability { uid, index: 0 };
    assert!(!g.actions().contains(&activate));
    let ids = remote(
        &mut g,
        "remote1",
        &[("spin_doctor", false), ("manegarm_skunkworks", true)],
    );
    let elsewhere = remote(&mut g, "remote2", &[("offworld_office", false)]);
    let row = action(&g, &activate);
    let cost = serde_json::json!({"key":"{first} + {second}","args":{
        "first":{"key":"Spend {0}","args":{"0":{"key":"{0}[click]","args":{"0":1}}}},
        "second":{"key":"{first} + {second}","args":{
            "first":{"key":"Trash this card"},
            "second":{"key":"{0} core damage","args":{"0":1}}
        }}
    }});
    assert_eq!(
        row["labelMessage"],
        serde_json::json!({"key":"{cost} · {effect}","args":{
            "cost":cost,
            "effect":{"key":"{effect} · {detail}","args":{
                "effect":{"key":"Run a remote"},
                "detail":{"key":"Root cards lose abilities · Trash them on success"}
            }}
        }})
    );
    assert_eq!(row["dynamic"], "resource-action");
    assert!(row.get("runTargets").is_none());
    assert!(row.get("pickVerbMessage").is_none());
    let hand = g.runner.hand.len();
    g.apply(activate).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.runner.core, 1);
    assert_eq!(g.runner.hand.len(), hand - 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    let menu = view(&g, Runner, &g.actions());
    assert_eq!(menu["promptMessage"]["key"], "Run a remote");
    assert!(menu["focus"].is_null() && menu["runSource"].is_null());
    assert_eq!(menu["actions"].as_array().unwrap().len(), 2);
    assert_eq!(menu["actions"][0]["pickPurpose"], "run");
    assert_eq!(menu["actions"][1]["mode"], "remote2");
    choose_remote(&mut g);
    let mut g = restore(&g);
    assert_eq!(g.runner.core, 1);
    for side in [Corp, Runner] {
        let board = view(&g, side, &[]);
        let face = &board["servers"][3]["root"][0];
        assert_eq!(
            face["suppressed"],
            serde_json::json!({"source":"light_the_fire","until":"run"})
        );
        assert_eq!(face["id"].is_string(), side == Corp);
        assert!(board["servers"][4]["root"][0]["suppressed"].is_null());
    }
    g.apply(Continue).unwrap();
    let rez = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Rez{uid,..} if *uid==ids[0]))
        .unwrap();
    let hq = g.corp.hand.len();
    g.apply(rez).unwrap();
    assert_eq!(g.corp.hand.len(), hq);
    assert!(!g.actions().contains(&Action::Ability {
        uid: ids[0],
        index: 0
    }));
    for _ in 0..12 {
        if g.run.is_none() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert!(g.run.is_none());
    assert_eq!(g.this_turn.successful.servers(), ["remote1"]);
    assert!(g.server("remote1").is_none());
    assert!(g.this_turn.trashed_corp);
    assert_eq!(
        g.corp.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        ids
    );
    assert_eq!(g.server("remote2").unwrap().root[0].uid, elsewhere[0]);
}

#[test]
fn light_the_fire_blanks_rez_credits_at_both_depths_of_the_root() {
    for hosted in [true, false] {
        let mut g = table();
        let fire = install(&mut g, "light_the_fire");
        let mut cards = vec![("ice_wall", false), ("mumba_temple", true)];
        if hosted {
            cards.push(("worlds_plaza", true));
        }
        let ids = remote(&mut g, "remote1", &cards);
        let (ice, temple) = (ids[0], ids[1]);
        g.corp.credits = 0;
        let p = g.piece_mut(temple).unwrap();
        p.credits = 2;
        p.host = ids.get(2).copied();
        assert_eq!(g.rez_funds(ice), 2);
        activate(&mut g, fire);
        choose_remote(&mut g);
        let mut g = restore(&g);
        assert_eq!(g.rez_funds(ice), 0);
        pass(&mut g, Window::ApproachIce);
        g.apply(Continue).unwrap();
        let rez = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == ice));
        assert!(rez.is_none());
        assert_eq!(g.piece(temple).unwrap().credits, 2);
    }
}

#[test]
fn light_the_fire_directly_trashes_the_entire_root_including_a_hosted_asset() {
    let mut g = table();
    let source = install(&mut g, "light_the_fire");
    // Store the parent first. Both are targeted and must independently
    // pay Death and Taxes, even though host loss would look the same in Archives.
    let ids = remote(
        &mut g,
        "remote1",
        &[("worlds_plaza", true), ("mumba_temple", true)],
    );
    g.piece_mut(ids[1]).unwrap().host = Some(ids[0]);
    let mut current = g.corp.deck.pop().unwrap();
    current.id = id("death_and_taxes").unwrap();
    let taxes = current.uid;
    g.corp.resolving.push(current);
    g.announce_current(Corp, taxes, false).unwrap();
    activate(&mut g, source);
    // First the activation cost trashes Light the Fire itself.
    g.apply(Action::Answer(true)).unwrap();
    choose_remote(&mut g);
    let before = g.corp.credits;
    for _ in 0..12 {
        if g.prompt.is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    for n in 1..=2 {
        g = restore(&g);
        assert_eq!(g.prompt.unwrap().source, taxes);
        if n == 1 {
            let order = g.actions();
            assert_eq!(order.len(), 2);
            assert!(
                order
                    .iter()
                    .all(|a| g.ordered_instruction(a).is_some_and(|t| t.source == taxes))
            );
            for pick in order {
                let mut branch = restore(&g);
                branch.apply(pick).unwrap();
                branch.apply(Action::Answer(false)).unwrap();
                branch.apply(Action::Answer(true)).unwrap();
                assert_eq!(branch.corp.credits, before + 1);
                assert!(branch.run.is_none() && branch.prompt.is_none());
            }
            g.apply(g.actions().pop().unwrap()).unwrap();
        }
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.corp.credits, before + n);
    }
    assert!(g.run.is_none() && g.prompt.is_none());
    assert!(
        ids.iter()
            .all(|uid| g.corp.discard.iter().any(|p| p.uid == *uid))
    );
}

#[test]
fn root_suppression_moves_with_the_run_and_ends_with_it() {
    let mut g = table();
    let uid = install(&mut g, "light_the_fire");
    let ids = remote(
        &mut g,
        "remote1",
        &[("urtica_cipher", false), ("palisade", false)],
    );
    let hq = install(&mut g, "bellona");
    activate(&mut g, uid);
    choose_remote(&mut g);
    assert!(g.suppressed(ids[0]));
    assert!(!g.suppressed(ids[1]));
    assert_eq!(g.steal_fee(g.piece(hq).unwrap()), 5);
    current(&mut g).unwrap().server = "hq".into();
    assert!(!g.suppressed(ids[0]));
    assert_eq!(g.steal_fee(g.piece(hq).unwrap()), 0);
    finish(&mut g).unwrap();
    assert!(!g.suppressed(hq));
}

#[test]
fn prevented_trash_does_not_restore_an_access_ability() {
    let mut g = table();
    let uid = install(&mut g, "light_the_fire");
    let root = remote(&mut g, "remote1", &[("urtica_cipher", false)])[0];
    activate(&mut g, uid);
    choose_remote(&mut g);
    current(&mut g).unwrap().run_effects_mut().locked = true;
    let mut g = restore(&g);
    let grip = g.runner.hand.len();
    pass(&mut g, Window::Access);
    assert_eq!(g.this_turn.successful.servers(), ["remote1"]);
    assert_eq!(g.runner.hand.len(), grip);
    assert_eq!(g.server("remote1").unwrap().root[0].uid, root);
    assert!(!g.this_turn.trashed_corp);
    let menu = crate::view::view(&g, Runner, &g.actions());
    assert_eq!(menu["pickHintMessage"]["args"]["0"]["key"], "trash");
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn cost_reactions_complete_before_choosing_a_server_and_flatline_stops_the_run() {
    let mut g = table();
    let uid = install(&mut g, "light_the_fire");
    remote(&mut g, "remote1", &[("offworld_office", false)]);
    g.runner.hand.clear();
    let mut fatal = g.clone();
    activate(&mut fatal, uid);
    assert_eq!(fatal.winner, Some(Corp));
    assert!(fatal.run.is_none() && fatal.runner_pending.is_none());

    let mut p = g.runner.deck.pop().unwrap();
    p.id = id("steelskin_scarring").unwrap();
    g.runner.hand.push(p);
    activate(&mut g, uid);
    assert!(g.runner.hand.is_empty());
    let mut g = restore(&g);
    g.apply(Action::Runner(crate::runner::Choice::Confirm(true)))
        .unwrap();
    assert_eq!(g.runner.hand.len(), 2);
    choose_remote(&mut g);
    assert_eq!(g.runner.core, 1);
    assert_eq!(g.runner.clicks, 3);
}

#[test]
fn destroying_the_server_cancels_breach_but_keeps_other_success_triggers() {
    let mut g = table();
    let source = install(&mut g, "light_the_fire");
    let console = install(&mut g, "endurance");
    let agenda = remote(&mut g, "remote1", &[("offworld_office", false)])[0];
    activate(&mut g, source);
    choose_remote(&mut g);
    pass(&mut g, Window::Success);
    let mut g = restore(&g);
    let prior_handle = g.uid(agenda);
    let order = |uid| Encounter(Choice::Order(uid));
    assert_eq!(g.actions(), [order(console), order(source)]);
    g.apply(order(source)).unwrap();
    assert_eq!(g.piece(console).unwrap().power, 1);
    assert!(g.corp.discard.iter().any(|p| p.uid == agenda));
    let g = restore(&g);
    assert_ne!(prior_handle, g.uid(agenda));
    let runner = view(&g, Runner, &[]);
    let corp = view(&g, Corp, &[]);
    assert!(runner["corp"]["discard"][0]["id"].is_null());
    assert!(runner["corp"]["discard"][0]["advancement"].is_null());
    assert_eq!(corp["corp"]["discard"][0]["id"], "offworld_office");
    assert_eq!(corp["corp"]["discard"][0]["facedown"], true);
    assert_eq!(g.runner.points, 0);
    assert!(g.run.is_none() && g.this_turn.breached.is_empty());
}

#[test]
fn a_blocked_event_can_finish_and_explains_only_public_restrictions() {
    let mut g = table();
    let cards = remote(
        &mut g,
        "remote1",
        &[("front_company", false), ("palisade", false)],
    );
    let mut event = g.runner.deck.pop().unwrap();
    event.id = id("bravado").unwrap();
    let uid = event.uid;
    g.runner.hand.push(event);
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play{uid:h,..} if *h==uid))
        .unwrap();
    let first = action(&g, &play);
    assert_eq!(first["runTargets"][0], "remote1");
    assert!(first.get("playWarningMessage").is_none());
    g.piece_mut(cards[0]).unwrap().rezzed = true;
    let blocked = action(&g, &play);
    assert_eq!(blocked["runTargets"].as_array().unwrap().len(), 0);
    g.apply(play).unwrap();
    let mut g = restore(&g);
    let menu = g.actions();
    assert_eq!(menu.len(), 1);
    let v = view(&g, Runner, &menu);
    let reason = &v["prohibitedRuns"]["remote1"];
    assert_eq!(
        reason["args"]["1"]["key"],
        "The first run each turn cannot be made against a remote server."
    );
    assert_eq!(reason, &blocked["playWarningMessage"]["args"]["0"]);
    let only = &v["actions"][0];
    assert_eq!(only["labelMessage"]["key"], "Continue without running");
    assert!(only.get("mode").is_none());
    assert!(v.get("runSource").is_none());
    let corp = view(&g, Corp, &menu);
    assert!(corp.get("runSource").is_none());
    assert!(corp.get("prohibitedRuns").is_none());
    g.apply(menu[0].clone()).unwrap();
    assert!(g.this_turn.ran.is_empty());
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
}

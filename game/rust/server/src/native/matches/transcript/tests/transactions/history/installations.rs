//! Plan a replacement at the same decision as the ordinary picker, then
//! reopen the authenticated decision before and after submitting the plan.
use super::*;
use crate::native::matches::selective::restore;
use trace7_rules::{Game, Occurrence, Phase, Uid};
mod visibility;

fn prepared(corp: Value, runner: Value, servers: Value, side: &str) -> Table {
    let mut data = json!({
        "id":"quoted", "side":side, "clicks":if side=="runner" {4} else {3},
        "target":{"kind":"points"},
        "corp":{"identity":SYNDICATE,"credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":8,"deck":["diesel"]},
        "servers":servers
    });
    for (seat, patch) in [("corp", corp), ("runner", runner)] {
        data[seat]
            .as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
    }
    let mut t = Table::position(data);
    for _ in 0..4 {
        if t.game.trusted_game().phase == Phase::Action {
            return t;
        }
        t.apply(Action::Continue);
    }
    panic!("did not reach the action phase")
}

fn setup(corp: Value, servers: Value) -> Table {
    prepared(corp, json!({}), servers, "corp")
}

fn offer(t: &Table, id: &str, site: &str) -> Action {
    let g = t.game.trusted_game();
    t.game
        .menu(Corp)
        .iter()
        .find(|a| {
            g.server_install(a)
                .is_some_and(|(uid, s, _)| s == site && g.piece(uid).unwrap().id.name() == id)
        })
        .unwrap_or_else(|| panic!("{id} at {site}, got {:?}", t.game.menu(Corp)))
        .clone()
}

fn quote(t: &Table, a: &Action) -> Value {
    view::action(t.game.trusted_game(), a)
}

fn use_plan(t: &mut Table, a: Action, ids: &[String]) -> Activity {
    let mut facts = Activity::default();
    t.commit(a, binding(&t.game), |m, side, index| {
        m.apply_install(side, m.revision(), index, ids).unwrap();
        facts = m.trusted_game().activity().clone();
    });
    facts
}

fn copies(g: &Game, site: &str) -> Vec<Uid> {
    g.server(site).unwrap().ice.iter().map(|p| p.uid).collect()
}

fn layered() -> Table {
    setup(
        json!({"hand":["ping"],"credits":2}),
        json!([{"id":"rd",
        "ice":[{"id":"palisade","hosted":["saci"]},"whitespace","palisade"]}]),
    )
}

#[test]
fn one_replacement_batch_keeps_the_same_layers_and_spends_the_click_at_install_start() {
    let mut planned = layered();
    let mut manual = layered();
    let t = &mut planned;
    let a = offer(t, "ping", "rd");
    assert_eq!(
        quote(t, &a)["serverInstall"],
        json!({"server":"rd","zone":"ice","cost":3,"minimum":1,"costsByRemoval":[3,2,1,0]})
    );
    assert!(
        quote(t, &offer(t, "ping", "hq"))
            .get("serverInstall")
            .is_none()
    );
    assert!(t.game.menu(Runner).is_empty());
    let g = t.game.trusted_game();
    let [inner, middle, outer] = copies(g, "rd")[..] else {
        panic!()
    };
    let incoming = g.corp.hand[0].uid;
    let hosted = g.rig[0].uid;
    assert_eq!(g.rig[0].host, Some(inner));
    let ids = [g.uid(outer), g.uid(inner)];
    let mut saved = restore(&t.game);
    let i = saved.menu(Corp).iter().position(|b| *b == a).unwrap();
    saved
        .apply_install(Corp, saved.revision(), i, &ids)
        .unwrap();
    let facts = use_plan(t, a.clone(), &ids);
    for side in [Corp, Runner] {
        assert_eq!(saved.view(side), t.game.view(side));
    }
    let g = t.game.trusted_game();
    assert_eq!(copies(g, "rd"), [middle, incoming]);
    assert_eq!(g.corp.credits, 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == hosted));
    let removals = facts
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Trash { card, by, .. } => Some((card.uid, by, e.origin.invocation)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(removals.len(), 3, "{removals:?}");
    for uid in [inner, outer, hosted] {
        let (_, by, batch) = removals.iter().find(|(id, ..)| *id == uid).unwrap();
        assert_eq!(*batch, removals[0].2);
        if uid == hosted {
            assert!(by.is_none());
        }
    }
    manual.apply(a);
    let prompt = manual.last().clone();
    assert!(
        prompt[0]["promptMessage"].to_string().contains("afford"),
        "{}",
        prompt[0]["promptMessage"]
    );
    manual.apply(Action::Select(outer));
    manual.apply(Action::Select(inner));
    manual.apply(Action::Answer(false));
    for (i, side) in [Corp, Runner].into_iter().enumerate() {
        assert_eq!(t.last()[i]["clickChanges"], prompt[i]["clickChanges"]);
        assert!(manual.last()[i].get("clickChanges").is_none());
        let board = |m: &ManualMatch| {
            let mut v = m.view(side).unwrap();
            v.as_object_mut().unwrap().remove("actions");
            v
        };
        assert_eq!(board(&t.game), board(&manual.game));
        assert_eq!(t.game.menu(side), manual.game.menu(side));
    }
}

fn rejected(t: &mut Table, seat: trace7_live::manual::Side, a: &Action, ids: &[String]) {
    let before = [Corp, Runner].map(|s| t.game.view(s));
    let generation = t.game.revision();
    let index = t.game.menu(Corp).iter().position(|b| b == a).unwrap();
    assert!(t.game.check_install(seat, index, ids).is_err());
    assert!(t.game.apply_install(seat, generation, index, ids).is_err());
    assert_eq!(generation, t.game.revision());
    assert_eq!(before, [Corp, Runner].map(|s| t.game.view(s)));
    assert_eq!(&t.game.menu(Corp)[index], a);
}

#[test]
fn invalid_replacements_are_atomic_and_a_committed_install_cannot_be_repeated() {
    let mut t = setup(
        json!({"hand":["whitespace"],"credits":1}),
        json!([{"id":"rd","ice":["palisade","palisade"],"root":["anoetic_void"]},{"id":"hq","ice":["ping"]}]),
    );
    let g = t.game.trusted_game();
    let inner = g.handle(&g.server("rd").unwrap().ice[0]);
    let elsewhere = g.handle(&g.server("hq").unwrap().ice[0]);
    let upgrade = g.handle(&g.server("rd").unwrap().root[0]);
    let incoming = g.handle(&g.corp.hand[0]);
    let clicks = g.corp.clicks;
    let generation = t.game.revision();
    let a = offer(&t, "whitespace", "rd");
    let mut detached = quote(&t, &a);
    detached["serverInstall"]["minimum"] = 0.into();
    assert_ne!(detached, quote(&t, &a));
    for bad in [
        vec![],
        vec![elsewhere.clone()],
        vec![upgrade.clone()],
        vec![incoming],
        vec![inner.clone(); 2],
        vec!["missing".into()],
    ] {
        rejected(&mut t, Corp, &a, &bad);
    }
    let one = [inner];
    rejected(&mut t, Runner, &a, &one);
    assert!(
        crate::native::matches::plan::Request::parse(
            Corp,
            &json!({"key":"concede","trashInstalled":one})
        )
        .is_err()
    );
    rejected(&mut t, Corp, &Action::Credit, &[]);
    let fresh = offer(&t, "whitespace", "new");
    rejected(&mut t, Corp, &fresh, &[]);
    let i = t.game.menu(Corp).iter().position(|b| *b == a).unwrap();
    use_plan(&mut t, a, &one);
    let g = t.game.trusted_game();
    assert_eq!((g.corp.credits, g.corp.clicks), (0, clicks - 1));
    assert_eq!(g.handle(&g.server("hq").unwrap().ice[0]), elsewhere);
    assert_eq!(g.handle(&g.server("rd").unwrap().root[0]), upgrade);
    assert!(t.game.apply_install(Corp, generation, i, &one).is_err());
}

#[test]
fn keeping_every_ice_opens_manual_payment_and_does_not_answer_the_next_install() {
    let mut t = setup(
        json!({"hand":["whitespace","ping"],"credits":1}),
        json!([{"id":"rd","ice":["palisade","ping"]},{"id":"remote1","root":[{"id":"cybersand_harvester","rezzed":true,"counters":{"credit":2}}]}]),
    );
    t.game.set_manual_funding([true, false]);
    let a = offer(&t, "whitespace", "rd");
    assert_eq!(
        quote(&t, &a)["serverInstall"],
        json!({"server":"rd","zone":"ice","cost":2,"minimum":0,"costsByRemoval":[2,1,0]})
    );
    use_plan(&mut t, a, &[]);
    let prompt = &t.last()[0]["promptMessage"];
    assert_eq!(
        prompt["args"]["1"],
        json!({"key":"@card","args":{"0":"Cybersand Harvester"}})
    );
    assert_eq!(
        prompt["key"],
        "Pay {0} · How many from {1} ({2} available)?"
    );
    t.apply(Action::Funding(1));
    let g = t.game.trusted_game();
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.server("remote1").unwrap().root[0].credits, 1);
    for _ in 0..4 {
        if t.game.trusted_game().phase == Phase::Action {
            break;
        }
        t.apply(Action::Continue);
    }
    let next = offer(&t, "ping", "rd");
    assert_eq!(quote(&t, &next)["serverInstall"]["minimum"], 2);
    t.apply(next);
    assert!(t.last()[0]["promptMessage"].to_string().contains("afford"));
}

#[test]
fn a_region_replaces_the_old_region_before_any_other_selected_root() {
    let mut t = setup(
        json!({"hand":["tranquility_home_grid"]}),
        json!([{"id":"remote1","root":["nico_campaign","la_costa_grid"],"ice":["ping"]}]),
    );
    let g = t.game.trusted_game();
    let room = g.server("remote1").unwrap();
    let old = g.handle(&room.root[1]);
    let asset = g.handle(&room.root[0]);
    let guard = g.handle(&room.ice[0]);
    let a = offer(&t, "tranquility_home_grid", "remote1");
    let mut detached = quote(&t, &a);
    assert_eq!(
        detached["serverInstall"],
        json!({"server":"remote1","zone":"root","required":[old],"minimum":0,"cost":0})
    );
    assert_eq!(detached["replaces"], json!([room.root[1].id.card().title]));
    detached["serverInstall"]["required"] = json!([]);
    assert_ne!(detached, quote(&t, &a));
    for bad in [
        vec![],
        vec![asset.clone()],
        vec![old.clone(), guard.clone()],
        vec![old.clone(); 2],
    ] {
        rejected(&mut t, Corp, &a, &bad);
    }
    let facts = use_plan(&mut t, a, &[asset, old]);
    let g = t.game.trusted_game();
    let room = g.server("remote1").unwrap();
    assert_eq!(room.root.len(), 1);
    assert_eq!(room.root[0].id.name(), "tranquility_home_grid");
    assert_eq!(room.ice.len(), 1);
    assert_eq!(g.handle(&room.ice[0]), guard);
    assert_eq!(
        g.corp
            .discard
            .iter()
            .map(|p| p.id.name())
            .collect::<Vec<_>>(),
        ["la_costa_grid", "nico_campaign"]
    );
    let batches = facts
        .events
        .iter()
        .filter(|e| matches!(e.fact, Occurrence::Trash { .. }))
        .map(|e| e.origin.invocation)
        .collect::<Vec<_>>();
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0], batches[1]);
}

#[test]
fn a_forced_sacrifice_waits_unless_the_plan_names_that_copy() {
    for planned in [false, true] {
        let mut t = setup(
            json!({"hand":["ping"],"credits":0}),
            json!([{"id":"rd","ice":["palisade"]}]),
        );
        let g = t.game.trusted_game();
        let old = g.server("rd").unwrap().ice[0].uid;
        let incoming = g.corp.hand[0].uid;
        let handle = g.uid(old);
        let a = offer(&t, "ping", "rd");
        assert_eq!(quote(&t, &a)["serverInstall"]["minimum"], 1);
        if planned {
            use_plan(&mut t, a, &[handle]);
        } else {
            t.apply(a);
            assert_eq!(copies(t.game.trusted_game(), "rd"), [old]);
            assert_eq!(t.game.menu(Corp), [Action::Select(old)]);
            assert!(t.game.menu(Runner).is_empty());
            let pick = quote(&t, &Action::Select(old));
            assert_eq!(pick["pickPurpose"], "replace");
            assert_eq!(pick["card"], handle);
            t.apply(Action::Select(old));
        }
        let g = t.game.trusted_game();
        assert_eq!(copies(g, "rd"), [incoming]);
        assert!(g.corp.discard.iter().any(|p| p.uid == old));
        assert_eq!(g.corp.credits, 0);
    }
}

#[test]
fn a_search_discount_is_quoted_once_on_the_occupied_destination_even_after_restore() {
    let mut t = setup(
        json!({"hand":["secure_and_protect"],"deck":["palisade","hedge_fund"]}),
        json!([{"id":"rd","ice":["ping","ping","ping","ping"]}]),
    );
    let g = t.game.trusted_game();
    let incoming = g
        .corp
        .deck
        .iter()
        .find(|p| p.id.name() == "palisade")
        .unwrap()
        .uid;
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(Action::Select(incoming));
    let a = offer(&t, "palisade", "rd");
    assert_eq!(
        quote(&t, &a)["serverInstall"],
        json!({"server":"rd","zone":"ice","cost":1,"minimum":0,"costsByRemoval":[1,0,0,0,0]})
    );
    assert!(
        quote(&t, &offer(&t, "palisade", "hq"))
            .get("serverInstall")
            .is_none()
    );
    let cash = t.game.trusted_game().corp.credits;
    let mut resumed = Table::new(restore(&t.game));
    resumed.apply(a.clone());
    resumed.apply(Action::Answer(false));
    use_plan(&mut t, a, &[]);
    for game in [&t, &resumed] {
        let g = game.game.trusted_game();
        assert_eq!(g.corp.credits, cash - 1);
        assert_eq!(copies(g, "rd").last(), Some(&incoming));
        let board = game.game.view(Runner).unwrap();
        let rd = board["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "rd")
            .unwrap();
        assert_eq!(
            rd["ice"].as_array().unwrap().last().unwrap(),
            &json!({"uid":g.uid(incoming),"seenId":"palisade"})
        );
    }
}

#[test]
fn reanimation_defers_the_rez_discount_split_until_the_selected_layer_leaves() {
    let mut t = setup(
        json!({"hand":["reanimation_protocol"],"discard":["palisade"]}),
        json!([{"id":"rd","ice":["ping","whitespace"]}]),
    );
    t.game.set_manual_funding([true, false]);
    let g = t.game.trusted_game();
    let incoming = g.corp.discard[0].uid;
    let clear = copies(g, "rd")[1];
    let handle = g.uid(clear);
    t.choose(|a| matches!(a, Action::Play { .. }));
    if t.game.menu(Corp).contains(&Action::Select(incoming)) {
        t.apply(Action::Select(incoming));
    }
    let a = offer(&t, "palisade", "rd");
    assert_eq!(
        quote(&t, &a)["serverInstall"],
        json!({"server":"rd","zone":"ice","minimum":0})
    );
    let cash = t.game.trusted_game().corp.credits;
    use_plan(&mut t, a, &[handle]);
    assert!(
        t.game
            .trusted_game()
            .corp
            .discard
            .iter()
            .any(|p| p.uid == clear)
    );
    assert_eq!(
        t.last()[0]["promptMessage"]["key"],
        "Divide the install and rez discount"
    );
    t.apply(Action::CorpChoice(
        trace7_rules::corp_extra::orders::Choice::Amount(0),
    ));
    let g = t.game.trusted_game();
    assert_eq!(g.corp.credits, cash - 1);
    assert!(g.piece(incoming).unwrap().rezzed);
}

#[test]
fn the_free_follow_up_is_a_separate_plan_bound_to_the_other_remote() {
    let mut t = setup(
        json!({"identity":"a_teia_ip_recovery","hand":["anoetic_void","nico_campaign","ping"]}),
        json!([{"id":"remote1","root":["offworld_office"]},{"id":"remote2","root":["offworld_office","la_costa_grid"]}]),
    );
    let g = t.game.trusted_game();
    let first = g.server("remote1").unwrap().root[0].uid;
    let other = g.server("remote2").unwrap();
    let second = other.root[0].uid;
    let guard = other.root[1].uid;
    let next = g.corp.hand[1].uid;
    let ice = g.corp.hand[2].uid;
    let handle = g.uid(second);
    let a = offer(&t, "anoetic_void", "remote1");
    assert_eq!(
        quote(&t, &a)["serverInstall"],
        json!({"server":"remote1","zone":"root","minimum":0,"cost":0})
    );
    use_plan(&mut t, a, &[]);
    let picked = Action::Select(next);
    assert!(
        t.game.menu(Corp).contains(&picked),
        "{:?}",
        t.game.menu(Corp)
    );
    let empty = quote(&t, &Action::Select(ice));
    assert_eq!(empty["fixedServer"], "remote2");
    assert!(empty.get("serverInstall").is_none());
    let choice = quote(&t, &picked);
    assert_eq!(choice["kind"], "select");
    assert_eq!(choice["fixedServer"], "remote2");
    assert_eq!(
        choice["serverInstall"],
        json!({"server":"remote2","zone":"root","cost":0,"minimum":0,"required":[handle]})
    );
    use_plan(&mut t, picked, &[handle]);
    let g = t.game.trusted_game();
    let root = &g.server("remote2").unwrap().root;
    assert!(root.iter().any(|p| p.uid == guard));
    assert!(root.iter().any(|p| p.uid == next));
    assert!(g.score_locks.iter().any(|lock| lock.target == Some(next)));
    assert!(
        g.server("remote1")
            .unwrap()
            .root
            .iter()
            .any(|p| p.uid == first)
    );
    assert!(g.corp.discard.iter().any(|p| p.uid == second));
}

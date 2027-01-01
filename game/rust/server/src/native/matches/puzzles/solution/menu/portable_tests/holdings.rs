use super::*;
use crate::native::matches::puzzles::solution;

fn held() -> ManualMatch {
    let game=ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10},
        "rig":[{"id":"madani","hosted":["cleaver","cleaver"]}]
    })).unwrap();
    let actor = |a: &Action| matches!(a, Action::Ability { index: 1, .. });
    let mut game = reach(game, actor);
    let i = game.menu(Runner).iter().position(actor).unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    game
}

#[test]
fn identical_held_programs_replay_the_selected_copy_only() {
    let parent = held();
    let g = parent.trusted_game();
    let copies = g.hosted.iter().map(|p| p.uid).collect::<Vec<_>>();
    assert_eq!(copies.len(), 2);
    let view = parent.view(Runner).unwrap();
    let menu = Menu::new(&parent, Runner).unwrap();
    assert!(parent.menu(Corp).is_empty());
    for (position, &uid) in copies.iter().enumerate() {
        let path = format!("rig.1.hosted.{}", position + 1);
        let i = menu
            .seat
            .offers
            .iter()
            .position(|o| o.card.as_deref() == Some(&g.uid(uid)))
            .unwrap();
        assert_eq!(solution::location(&view, &path).unwrap()["uid"], g.uid(uid));
        let step = menu.record(i).unwrap();
        assert_eq!(json!(step)["card"]["uid"], path);
        assert_eq!(menu.index(&step), Some(i));
        for mut loaded in [parent.clone(), restore(&parent)] {
            step.selection(&loaded)
                .unwrap()
                .apply(&mut loaded, Runner)
                .unwrap();
            let after = restore(&loaded);
            let g = after.trusted_game();
            assert_eq!(g.hosted.len(), 1);
            assert_eq!(g.hosted[0].uid, copies[1 - position]);
            assert!(g.rig.iter().any(|p| p.uid == uid && p.host.is_none()));
            assert_eq!(
                g.runner.credits,
                10 - g.piece(uid).unwrap().id.card().cost.unwrap()
            );
            assert!(step.selection(&after).is_err());
        }
    }
}

fn attach_condition(occupied: bool) -> ManualMatch {
    let tenants: Vec<_> = occupied.then_some("kati_jones").into_iter().collect();
    let game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,
                  "hand":["on_the_lam"],"deck":["diesel"]},
        "rig":[{"id":"off_campus_apartment","hosted":tenants}]
    })).unwrap();
    let play = |a: &Action| matches!(a, Action::Play { .. });
    let mut game = reach(game, play);
    let before = Menu::new(&game, Runner).unwrap();
    let first = "rig.1.hosted.1";
    let contact = before.location(first).map(|p| p.uid.to_owned());
    assert_eq!(contact.is_some(), occupied);
    assert!(before.location("rig.1.hosted.2").is_none());
    let i = game.menu(Runner).iter().position(play).unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    // With just one legal resource, the mandatory instruction resolves
    // without opening a picker. A second resource requires a selection.
    if occupied {
        game = reach(game, |a| matches!(a, Action::Select(_)));
        let targets = Menu::new(&game, Runner).unwrap();
        let i = targets
            .seat
            .offers
            .iter()
            .position(|o| o.id.is_some_and(|id| id.name() == "off_campus_apartment"))
            .unwrap();
        game.apply(Runner, game.revision(), i).unwrap();
    }
    let game = reach(game, |a| matches!(a, Action::Credit));
    if let Some(contact) = contact {
        assert_eq!(
            Menu::new(&game, Runner)
                .unwrap()
                .location(first)
                .unwrap()
                .uid,
            contact
        );
    }
    game
}

#[test]
fn held_conditions_neither_supply_nor_remove_installed_counter_piles() {
    use crate::native::matches::puzzles::Condition;
    for occupied in [false, true] {
        let game = attach_condition(occupied);
        for game in [&game, &restore(&game)] {
            let g = game.trusted_game();
            let mut counter = json!({"zone":"rig","hosts":[{"id":"off_campus_apartment"}],"counter":"virus","equals":0});
            let rule = |v| serde_json::from_value::<Condition>(v).unwrap();
            let held = rule(
                json!({"zone":"rig","hosts":[{"id":"off_campus_apartment"}],"card":"on_the_lam","equals":1}),
            );
            assert!(held.matches(g));
            assert_eq!(json!(held.preview(g)), json!({"matches":true,"value":1}));
            let empty = rule(counter.clone());
            assert!(empty.matches(g));
            assert_eq!(json!(empty.preview(g)), json!({"matches":true,"value":0}));
            counter["hosts"][0]["id"] = json!("muse");
            let absent = rule(counter);
            assert!(!absent.matches(g));
            assert_eq!(json!(absent.preview(g)), json!({"matches":false}));
        }
    }
}

#[test]
fn a_condition_does_not_renumber_an_existing_installation_on_the_same_host() {
    let game = attach_condition(true);
    let installed = "rig.1.hosted.1";
    let held = "rig.1.hosted.2";
    let contact = Menu::new(&game, Runner)
        .unwrap()
        .location(installed)
        .unwrap()
        .uid
        .to_owned();
    for g in [&game, &restore(&game)] {
        let menu = Menu::new(g, Runner).unwrap();
        let board = g.view(Runner).unwrap();
        assert_eq!(menu.location(installed).unwrap().uid, contact);
        for (path, print) in [(installed, "kati_jones"), (held, "on_the_lam")] {
            let face = menu.location(path).unwrap();
            assert_eq!(face.print.unwrap().name(), print);
            assert_eq!(solution::location(&board, path).unwrap()["uid"], face.uid);
            assert_eq!(menu.slot_of(face.uid).as_deref(), Some(path));
        }
    }
}

#[test]
fn an_identity_address_consumes_every_step_and_never_recovers_a_hidden_print() {
    let game = held();
    let mut menu = Menu::new(&game, Runner).unwrap();
    for bad in [
        "runner.identity.1.hosted.999",
        "runner.identity.1.hosted.",
        "corp.identity.1.hosted.0",
        "rig.1.hosted.01",
        "rig.1.hosted.1.hosted.1",
        "runner.identity.2",
        "rig.1.hosted.+1",
    ] {
        assert!(menu.location(bad).is_none(), "{bad}");
    }
    // A different position has a visible back under an identity. Only
    // that actor's face, if any, may be used by a portable printed choice.
    menu.seat.runner.identity_held = std::mem::take(&mut menu.seat.rig[0].held);
    let first = &mut menu.seat.runner.identity_held[0];
    first.id = None;
    let hidden = first.uid.clone();
    let path = "runner.identity.1.hosted.1";
    assert_eq!(menu.slot_of(&hidden).as_deref(), Some(path));
    assert_eq!(menu.location(path).unwrap().uid, hidden);
    assert!(menu.visible_print(&hidden).is_none());
    assert_eq!(
        menu.location("runner.identity.1.hosted.2")
            .unwrap()
            .print
            .unwrap()
            .name(),
        "cleaver"
    );
}

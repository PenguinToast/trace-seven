use super::*;

// tests/ai/caissa.test.ts
fn board(setup: Value) -> Pilot {
    let mut p = access_position(setup);
    p.own =
        List::from(["deep_red", "knight", "bishop", "pawn", "rook"].map(|n| (id(n).unwrap(), 2)));
    p
}

fn install(p: &mut Pilot, name: &str) -> u32 {
    let copy = p
        .game
        .runner
        .hand
        .iter()
        .find(|c| c.id.name() == name)
        .unwrap()
        .uid;
    let key = p.game.uid(copy);
    p.choose(|a| a.kind == "play" && a.card.as_ref() == Some(&key));
    settle(p);
    copy
}

#[test]
fn weaken_a_code_gate_into_range_and_tax_the_deeper_unrezzed_server() {
    let mut p = board(json!({
        "rig":["deep_red","yog_0"],
        "runner":{"hand":["bishop","rook"]},
        "servers":[{"id":"rd","ice":["tollbooth"]},{"id":"hq","ice":[
            {"id":"ice_wall","rezzed":false},{"id":"ice_wall","rezzed":false}]}]
    }));
    let gate = p.game.server("rd").unwrap().ice[0].uid;
    let bishop = install(&mut p, "bishop");
    let rook = install(&mut p, "rook");
    assert_eq!(p.game.piece(bishop).unwrap().host, Some(gate));
    let v = p.observe();
    assert_eq!(
        v.servers.iter().find(|s| s.id == "rd").unwrap().ice[0].strength,
        Some(3)
    );
    let target = p.game.piece(rook).unwrap().host;
    assert!(
        p.game
            .server("hq")
            .unwrap()
            .ice
            .iter()
            .any(|i| Some(i.uid) == target)
    );
}

#[test]
fn promote_from_the_heap_after_one_success_on_a_different_server() {
    let mut p = board(json!({
        "rig":["deep_red"],
        "runner":{"hand":["pawn","rook"],"discard":["knight"]},
        "servers":[{"id":"hq","ice":["wall_of_static"]},{"id":"rd","ice":[
            {"id":"ice_wall","rezzed":false},{"id":"ice_wall","rezzed":false}]}]
    }));
    let wall = p.game.server("hq").unwrap().ice[0].uid;
    let knight = p.game.runner.discard[0].uid;
    let pawn = install(&mut p, "pawn");
    assert_eq!(p.game.piece(pawn).unwrap().host, Some(wall));
    p.apply(Action::Run("archives".into()));
    settle(&mut p);
    assert!(p.game.runner.discard.iter().any(|p| p.uid == pawn));
    assert_eq!(p.game.piece(knight).unwrap().host, Some(wall));
}

#[test]
fn install_then_move_a_breaker_before_contesting_a_score() {
    for free in [false, true] {
        let mut p = board(json!({
            "clicks": if free {2} else {3},
            "runner":{"credits":9,"hand":["reboot_knight","mimic","mimic","mimic"]},
            "rig": if free {vec!["deep_red"]} else {vec![]},
            "servers":[{"id":"remote1","ice":["enigma"],"root":[{"id":"project_beale","counters":{"advancement":2}}]}]
        }));
        p.opponent = List::from([
            (id("enigma").unwrap(), 1),
            (id("project_beale").unwrap(), 2),
        ]);
        let prize = p.game.server("remote1").unwrap().root[0].uid;
        let clicks = p.game.runner.clicks;
        for _ in 0..clicks {
            p.step();
            settle(&mut p);
        }
        assert!(p.game.runner.scored.iter().any(|a| a.uid == prize));
    }
}

#[test]
fn move_a_breaker_to_a_scoring_remote_when_the_old_route_is_covered() {
    let mut p = board(json!({
        "rig":["deep_red"],
        "runner":{"hand":["knight","corroder","deep_red","corroder","corroder","pawn"]},
        "servers":[{"id":"rd","ice":["ice_wall"]},
            {"id":"remote1","ice":["enigma"],"root":[{"id":"project_beale","counters":{"advancement":2}}]}]
    }));
    let slot = p
        .game
        .servers
        .iter()
        .position(|s| s.id == "remote1")
        .unwrap();
    let remote = p.game.servers.remove(slot);
    let wall = p.game.server("rd").unwrap().ice[0].uid;
    let knight = install(&mut p, "knight");
    assert_eq!(p.game.piece(knight).unwrap().host, Some(wall));
    install(&mut p, "corroder");
    let code = remote.ice[0].uid;
    let prize = remote.root[0].uid;
    p.game.servers.insert(slot, remote);
    assert_eq!(p.game.runner.clicks, 2);
    for _ in 0..2 {
        p.step();
        settle(&mut p);
    }
    assert_eq!(p.game.piece(knight).unwrap().host, Some(code));
    assert!(p.game.runner.scored.iter().any(|p| p.uid == prize));
}

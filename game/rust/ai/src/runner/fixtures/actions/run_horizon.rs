//! Hard policy decisions across an opponent's scoring window.
use super::*;

// routeHorizon:58
#[test]
fn an_imminent_loss_forces_a_costly_central_breach_only_with_a_separate_winning_agenda() {
    let mut p = access_position(json!({
        "clicks":1,
        "runner":{"credits":4,"hand":["surfer","surfer","surfer","surfer","sure_gamble"]},
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":4},
        "rig":["corroder"],
        "servers":[{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":1}}],"ice":["enigma"]},
            {"id":"hq","ice":["enigma"]},{"id":"rd","ice":["wall_of_static","wall_of_static"]}]
    }));
    p.game.corp.points = p.game.goal - 2;
    p.game.runner.points = p.game.goal - 2;
    for n in [1, 2] {
        p.opponent = List::from([
            (id("project_atlas").unwrap(), n),
            (id("hedge_fund").unwrap(), 9 - n),
            (id("wall_of_static").unwrap(), 2),
            (id("enigma").unwrap(), 2),
        ]);
        let a = p.pick();
        assert_eq!(a.server.as_deref() == Some("rd"), n == 2, "{n} {a:?}");
    }
}

// routeHorizon:86
#[test]
fn the_installation_names_a_subtype_to_contest_the_imminent_score() {
    let mut p = access_position(json!({
        "clicks":2,
        "runner":{"credits":8,"hand":["chameleon"]},
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":7},
        "servers":[{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":1}}],"ice":["enigma"]},
            {"id":"hq","ice":["ice_wall"]},{"id":"rd","ice":["ice_wall"]}]
    }));
    p.game.corp.points = p.game.goal - 2;
    p.opponent = List::from([
        (id("enigma").unwrap(), 1),
        (id("ice_wall").unwrap(), 2),
        (id("project_atlas").unwrap(), 2),
    ]);
    let agenda = p.game.server("remote1").unwrap().root[0].uid;
    let tool = p.game.runner.hand[0].uid;
    p.step();
    settle(&mut p);
    assert!(p.game.rig.iter().any(|c| c.uid == tool));
    let mut empty = crate::intent::Intent::default();
    empty.observe(&p.observe(), ARCHITECT);
    assert_eq!(p.memory.intent, empty);
    p.step();
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == agenda));
}

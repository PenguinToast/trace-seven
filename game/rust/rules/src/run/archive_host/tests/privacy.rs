//! CR 7.3.2a and 7.4.6d. Only cards present when Archives was revealed
//! are public before access. A matching ice cannot influence a hidden offer.
use super::*;
use crate::{
    Occurrence,
    Side::{Corp, Runner},
    view::view,
};
use serde_json::Value;

fn board(g: &Game, side: Side) -> Value {
    view(g, side, &g.actions())
}

#[track_caller]
fn answer(g: &mut Game, accesses: &mut usize, predicate: impl Fn(&Value) -> bool) {
    let prior = board(g, g.side);
    let index = prior["actions"]
        .as_array()
        .unwrap()
        .iter()
        .position(predicate)
        .unwrap_or_else(|| panic!("no such choice {:?} in {}", g.actions(), prior["actions"]));
    let mut resumed = restore(g);
    for side in [Runner, Corp] {
        assert_eq!(board(g, side), board(&resumed, side));
    }
    resumed.begin_recording();
    resumed.apply(g.actions()[index].clone()).unwrap();
    *accesses += resumed
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, Occurrence::Accessed { .. }))
        .count();
    *g = resumed;
}

#[test]
fn mid_breach_purge_conceals_both_candidates_through_the_competing_replacements() {
    let mut g = table();
    crate::run::configure(&mut g, [false; 2]);
    let host = install(&mut g, "heliamphora");
    let remove = install(&mut g, "archives_interface");
    let cup = install(&mut g, "cupellation");
    let shield = install(&mut g, "sacrificial_construct");
    let wall = install(&mut g, "ice_wall");
    let mut purge = g.corp.deck.pop().unwrap();
    purge.id = id("cyberdex_virus_suite").unwrap();
    let public = purge.uid;
    g.corp.discard.push(purge);
    g.corp.deck.extend(g.corp.hand.drain(2..));
    g.corp.hand[0].id = id("ice_wall").unwrap();
    g.corp.hand[1].id = id("napd_contract").unwrap();
    let copy = g.corp.hand[0].uid;
    let agenda = g.corp.hand[1].uid;
    let card = &mut g.runner.hand[0];
    card.id = id("immolation_script").unwrap();
    let play = Action::Play {
        uid: card.uid,
        cost: card.id.card().cost.unwrap_or_default(),
    };
    g.apply(play).unwrap();
    let mut accesses = 0;
    for _ in 0..12 {
        if g.actions().contains(&Action::Continue) {
            g.apply(Action::Continue).unwrap();
        } else if g
            .actions()
            .contains(&Action::Encounter(Choice::Archives(public)))
        {
            g.apply(Action::Encounter(Choice::Archives(public)))
                .unwrap();
        } else {
            break;
        }
    }
    let tool = g.uid(host);
    let other = g.uid(remove);
    let yes = |a: &Value| a["answer"] == true;
    let no = |a: &Value| a["answer"] == false;
    answer(&mut g, &mut accesses, |a| a["card"] == tool);
    answer(&mut g, &mut accesses, no);
    let shown = board(&g, Runner);
    assert_eq!(
        shown["promptMessage"]["args"]["0"],
        crate::view::printed_title(id("cyberdex_virus_suite").unwrap())
    );
    answer(&mut g, &mut accesses, no);
    assert_eq!(g.side, Corp);
    assert_eq!(board(&g, Corp)["focus"]["uid"], g.uid(public));
    answer(&mut g, &mut accesses, yes);
    answer(&mut g, &mut accesses, |a| a["card"] == tool);
    assert!(g.runner.discard.iter().any(|p| p.uid == shield));
    answer(&mut g, &mut accesses, |a| a["access"] == "leave");

    let order = board(&g, Runner);
    let offers = order["actions"].as_array().unwrap();
    assert_eq!(offers.len(), 2, "{offers:?}");
    for action in offers {
        assert_eq!(action["labelMessage"]["key"], "Facedown card");
        for field in ["id", "accessSource", "pickVerbMessage", "archives"] {
            assert!(action.get(field).is_none(), "{action}");
        }
    }
    let hidden = g.uid(copy);
    answer(&mut g, &mut accesses, |a| a["card"] == hidden);
    for target in [copy, agenda] {
        let before = board(&g, Runner);
        assert!(g.corp.discard.iter().any(|p| p.uid == target && !p.faceup));
        assert!(
            before["focus"]["id"].is_null() && before["accessing"].is_null(),
            "{before}"
        );
        let choices = before["actions"].as_array().unwrap();
        assert_eq!(choices.len(), 2, "{choices:?}");
        for uid in [&tool, &other] {
            assert!(choices.iter().any(|a| a["card"] == *uid));
        }
        answer(&mut g, &mut accesses, |a| a["card"] == tool);
        assert_eq!(
            board(&g, Runner)["promptMessage"]["args"]["0"]["key"],
            "a facedown card"
        );
        answer(&mut g, &mut accesses, no);
        let prompt = &board(&g, Runner)["promptMessage"];
        assert_eq!(prompt["key"], "Remove {0} from the game?");
        assert_eq!(prompt["args"]["0"]["key"], "a facedown card");
        answer(&mut g, &mut accesses, |a| a["answer"] == (target == agenda));
        if target == copy {
            assert_eq!(board(&g, Runner)["focus"]["id"], "ice_wall");
            assert!(!g.piece(copy).unwrap().faceup);
            answer(&mut g, &mut accesses, |a| {
                a["accessSource"] == "cupellation"
            });
        }
    }
    assert!(g.installed().any(|p| p.uid == wall));
    assert_eq!(
        g.hosted
            .iter()
            .filter(|p| p.host == Some(cup))
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [copy]
    );
    assert!(g.corp.removed.iter().any(|p| p.uid == agenda));
    assert_eq!(accesses, 2);
    assert_eq!(g.runner.points, 0);
}

//! Planned installation parameters are private, source-bound decisions.
//! Exercise the legal menu after a real memory checkpoint.
use super::*;
use crate::{List, tests::pilot::Pilot};
use serde_json::{Value, json};
use trace7_rules::observation::{OfferKind, PickPurpose};
use trace7_rules::{Action, Phase, Side::Runner, Uid, id};

fn board(hand: &[&str], servers: Value, cash: i16, rig: &[&str]) -> Pilot {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":cash,"deck":vec!["sure_gamble";8],"hand":hand},
        "servers":servers,"rig":rig
    }));
    p.game.turn = 1;
    p.game.serial = 2;
    p.game.goal = 6;
    p.game.phase = Phase::Action;
    p.opponent = List::from([(id("enigma").unwrap(), 2), (id("hedge_fund").unwrap(), 8)]);
    p
}

fn settle(p: &mut Pilot) {
    for _ in 0..96 {
        if p.game.winner.is_some() || p.game.phase == Phase::Action {
            return;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            let menu = p.game.actions();
            p.apply(if menu.contains(&Action::Continue) {
                Action::Continue
            } else {
                menu[0].clone()
            });
        }
    }
    panic!("installation did not resolve at {:?}", p.game.phase)
}

fn install(p: &mut Pilot, title: &str, choice: Parameter) -> Uid {
    let uid = p
        .game
        .runner
        .hand
        .iter()
        .find(|p| p.id.name() == title)
        .unwrap()
        .uid;
    let source = p.game.uid(uid);
    let v = p.observe();
    let i = v
        .offers
        .iter()
        .position(|a| a.kind == OfferKind::Play && a.card.as_ref() == Some(&source))
        .unwrap();
    let mut intent = Intent::default();
    intent.observe(&v, p.level);
    intent.remember_for(&Seat::new(&v, &p.memory, p.context()), &v.offers[i]);
    let Some(Goal {
        want: Want::Install(plan),
        ..
    }) = &mut intent.goal
    else {
        panic!("missing installation plan for {title}")
    };
    // Supply the planner's chosen instance, including stale parameters.
    plan.finish = Some(choice);
    p.memory.intent = intent;
    p.memory = serde_json::from_slice(&serde_json::to_vec(&p.memory).unwrap()).unwrap();
    p.apply(p.game.actions()[i].clone());
    settle(p);
    assert!(p.memory.intent.goal.is_none(), "{title}");
    uid
}

#[test]
fn follow_the_selected_ice_among_identical_copies_for_marks_and_hosts() {
    let mut p = board(
        &["femme_fatale", "parasite"],
        json!([
            {"id":"rd","ice":["enigma"]},{"id":"hq","ice":["enigma"]}
        ]),
        30,
        &[],
    );
    let target = p.game.server("hq").unwrap().ice[0].uid;
    let key = p.game.uid(target);
    let femme = install(&mut p, "femme_fatale", Parameter::Ice(key.clone()));
    let v = p.observe();
    let face = v.rig.iter().find(|c| c.uid == p.game.uid(femme)).unwrap();
    assert_eq!(face.marked_ice.as_ref(), Some(&key));
    let parasite = install(&mut p, "parasite", Parameter::Ice(key));
    assert_eq!(p.game.piece(parasite).unwrap().host, Some(target));
}

#[test]
fn honor_power_and_server_choices_and_replan_a_removed_server() {
    let mut p = board(
        &["atman", "cyber_cypher", "cyber_cypher"],
        json!([{"id":"rd","ice":["enigma"]}]),
        30,
        &[],
    );
    let copy = install(&mut p, "atman", Parameter::Power(3));
    assert_eq!(p.game.piece(copy).unwrap().power, 3);
    for (requested, actual) in [("hq", "hq"), ("removed", "rd")] {
        let copy = install(&mut p, "cyber_cypher", Parameter::Server(requested.into()));
        assert!(
            p.game
                .runner_state
                .designated
                .iter()
                .any(|(source, site)| *source == copy && site == actual),
            "{requested}: {:?}",
            p.game.runner_state.designated
        );
    }
}

#[test]
fn weaken_the_stronger_guard_then_fund_exact_strength_and_the_winning_steal() {
    let mut p = board(
        &["parasite", "atman"],
        json!([{"id":"remote1",
        "ice":["wall_of_static","enigma"],"root":["napd_contract"]}]),
        12,
        &["grimoire"],
    );
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    p.game.runner.points = 4;
    p.opponent =
        List::from(["napd_contract", "wall_of_static", "enigma"].map(|n| (id(n).unwrap(), 1)));
    let wall = p.game.server("remote1").unwrap().ice[0].uid;
    let virus = p
        .game
        .runner
        .hand
        .iter()
        .find(|c| c.id.name() == "parasite")
        .unwrap()
        .uid;
    let breaker = p
        .game
        .runner
        .hand
        .iter()
        .find(|c| c.id.name() == "atman")
        .unwrap()
        .uid;
    let initial = p.observe();
    let plan = Seat::new(&initial, &p.memory, p.context()).bound_install();
    assert!(
        plan.is_some_and(|p| p.turn == 0),
        "missing two-program plan for a winning steal: {:?}, {} points, {} credits, {} clicks",
        initial
            .servers
            .iter()
            .find(|s| s.id == "remote1")
            .unwrap()
            .root[0]
            .id,
        initial.runner.points,
        initial.runner.credits,
        initial.runner.clicks
    );
    let mut actions = vec![];
    for _ in 0..4 {
        let action = p.step();
        actions.push((action.kind, action.id.map(|id| id.name())));
        settle(&mut p);
        if p.game.winner.is_some() {
            break;
        }
    }
    assert_eq!(p.game.winner, Some(Runner), "{actions:?}");
    assert_eq!(p.game.piece(virus).unwrap().host, Some(wall));
    assert_eq!(p.game.piece(breaker).unwrap().power, 2);
    assert_eq!(p.game.runner.credits, 0);
}

// tests/ai/historicalBreakers.test.ts:91
#[test]
fn reorder_a_declaration_and_validate_both_physical_copy_and_live_target() {
    let p = board(
        &["cyber_cypher", "cyber_cypher"],
        json!([
            {"id":"remote1","root":["project_atlas"]},
            {"id":"rd","ice":[{"id":"enigma","rezzed":true}]}
        ]),
        30,
        &[],
    );
    let mut view = p.observe();
    let first = view.hand[0].uid.clone();
    let other = view.hand[1].uid.clone();
    let mut memory = p.memory.clone();
    memory.intent = Intent {
        turn: view.turn,
        goal: Some(Goal {
            source: first.clone(),
            want: Want::Install(Install {
                finish: Some(Parameter::Server("remote1".into())),
                ..Default::default()
            }),
        }),
        ..Default::default()
    };
    view.phase = "choice";
    view.focus = Some(Seen {
        id: id("cyber_cypher").ok(),
        uid: first.clone(),
        ..Default::default()
    });
    view.offers = ["remote1", "rd"]
        .into_iter()
        .map(|name| Offer {
            kind: OfferKind::Choice,
            mode: Some(name.into()),
            pick_purpose: Some(PickPurpose::TargetServer),
            ..Default::default()
        })
        .collect();
    let result = |v: &Observation| {
        let decision = crate::decide(v, &memory, p.context()).unwrap();
        v.offers[decision.index].mode.clone().unwrap()
    };
    assert_eq!(result(&view), "remote1");
    view.offers.reverse();
    assert_eq!(result(&view), "remote1");
    view.focus.as_mut().unwrap().uid = other;
    assert_eq!(result(&view), "rd");
    view.focus.as_mut().unwrap().uid = first;
    view.offers.pop();
    assert_eq!(result(&view), "rd");
}

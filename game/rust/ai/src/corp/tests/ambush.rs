//! Linked decisions on opposite seats with a private memory per policy.
//! Only the Runner gets the explicitly declared opposing deck list.
use super::office::*;
use crate::{List, Memory};
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
};

fn run(t: &mut Office, server: &str) {
    t.game.active = Runner;
    t.game.side = Runner;
    t.apply(Action::Run(server.into()));
}

fn resolve(t: &mut Office, opponent: List, swap: bool) -> usize {
    let mut runner = Memory::default();
    let mut swaps = 0;
    for _ in 0..96 {
        if t.game.winner.is_some() || t.game.phase == Phase::Action && t.game.run.is_none() {
            return swaps;
        }
        let actions = t.game.actions();
        let view = t.game.observe(t.game.side, &actions).unwrap();
        let switch =
            view.focus.as_ref().and_then(|p| p.id).map(|id| id.name()) == Some("toshiyuki_sakai");
        if t.game.side == Corp && switch {
            swaps += 1;
            assert!(swaps <= 2, "recurring swap loop");
        }
        if let Some(pass) = actions.iter().find(|a| **a == Action::Continue) {
            t.apply(pass.clone());
        } else if t.game.side == Corp && switch && swap {
            t.choose(|a| a.id.is_some_and(|id| id.name() == "toshiyuki_sakai"));
        } else if t.game.side == Corp {
            t.step();
        } else {
            let mut context = t.context();
            context.opponent = (!opponent.is_empty()).then_some(&opponent);
            context.own = None;
            let d = crate::decide(&view, &runner, context).unwrap();
            runner = d.memory;
            t.apply(actions[d.index].clone());
        }
    }
    panic!("unresolved encounter: {:?}", t.game.actions())
}

#[test]
fn conceal_steal_costs_until_the_server_holds_an_agenda() {
    for print in ["red_herrings", "strongbox"] {
        for prize in [true, false] {
            let mut t = Office::standard();
            let gate = t.put(print, "new");
            if prize {
                t.put("project_atlas", "remote1");
            }
            run(&mut t, "remote1");
            for _ in 0..32 {
                if t.game.run.is_none() || t.game.side == Runner && t.observe().accessing.is_some()
                {
                    break;
                }
                if t.game.side == Corp {
                    t.step();
                } else {
                    let menu = t.game.actions();
                    t.apply(
                        menu.iter()
                            .find(|a| **a == Action::Continue)
                            .unwrap_or(&menu[0])
                            .clone(),
                    );
                }
            }
            assert_eq!(t.piece(gate).rezzed, prize, "{print}");
        }
    }
}

#[test]
fn posted_bounty_keeps_the_point_unless_the_tag_buys_a_funded_finish() {
    for cash in [2, 3] {
        let mut t = Office::standard();
        let bounty = t.put("posted_bounty", "new");
        t.game.piece_mut(bounty).unwrap().advancement = 3;
        t.add("scorched_earth");
        t.add("diesel");
        t.game.corp.clicks = 1;
        t.game.corp.credits = cash;
        t.apply(Action::Score(bounty));
        t.settle();
        assert_eq!(t.scored(bounty), cash == 2);
        assert_eq!(t.game.runner.tags, u16::from(cash == 3));
    }
}

#[test]
fn hangeki_selects_a_loaded_ambush_and_runner_concedes_to_survive() {
    let mut t = Office::standard();
    t.game.last_runner.trashed_corp = true;
    t.put("pad_campaign", "new");
    let trap = t.put("project_junebug", "new");
    t.game.piece_mut(trap).unwrap().advancement = 2;
    t.add("diesel");
    let attack = t.add("hangeki");
    t.choose(|a| a.id.is_some_and(|id| id.name() == "hangeki"));
    resolve(
        &mut t,
        pool(&[("project_junebug", 1), ("pad_campaign", 1), ("hangeki", 1)]),
        false,
    );
    assert!(t.game.runner.scored.iter().any(|p| p.uid == attack));
    assert_eq!(t.game.runner.hand.len(), 1);
}

#[test]
fn shi_kyu_threatens_a_flatline_and_runner_takes_the_negative_point() {
    let mut t = Office::standard();
    t.game.corp.credits = 8;
    t.add("shi_kyu");
    t.add("diesel");
    t.add("sure_gamble");
    run(&mut t, "hq");
    resolve(&mut t, List::new(), false);
    assert_eq!(t.game.corp.credits, 5);
    assert_eq!(t.game.runner.hand.len(), 2);
    assert_eq!(t.game.runner.points, -1);
}

#[test]
fn sakai_moves_counters_to_an_ambush_and_runner_refuses_the_unknown_replacement() {
    let mut t = Office::standard();
    let sakai = t.put("toshiyuki_sakai", "new");
    t.game.piece_mut(sakai).unwrap().advancement = 2;
    let trap = t.add("project_junebug");
    t.add("pad_campaign");
    t.add("toshiyuki_sakai");
    t.add("priority_requisition");
    t.add("diesel");
    t.game.corp.clicks = 0;
    assert_eq!(t.pick().kind, "end-turn");
    assert!(!t.piece(sakai).rezzed);
    run(&mut t, "remote1");
    resolve(
        &mut t,
        pool(&[
            ("project_junebug", 1),
            ("toshiyuki_sakai", 2),
            ("priority_requisition", 1),
            ("pad_campaign", 1),
        ]),
        false,
    );
    assert_eq!(t.site(trap), "remote1");
    assert_eq!(t.piece(trap).advancement, 2);
    assert_eq!(t.game.runner.hand.len(), 1);
}

#[test]
fn either_seat_can_halt_repeated_sakai_swaps() {
    for opponent_swaps in [true, false] {
        let mut t = Office::standard();
        t.put("toshiyuki_sakai", "new");
        t.add("toshiyuki_sakai");
        t.add("priority_requisition");
        run(&mut t, "remote1");
        let count = resolve(
            &mut t,
            pool(&[("toshiyuki_sakai", 2), ("priority_requisition", 1)]),
            opponent_swaps,
        );
        assert_eq!(count, if opponent_swaps { 2 } else { 1 });
        assert!(t.game.runner.scored.is_empty());
    }
}

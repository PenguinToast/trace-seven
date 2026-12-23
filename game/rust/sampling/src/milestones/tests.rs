use super::*;
use crate::run_audit::tests::{Pair, pair};
use serde_json::json;
use trace7_rules::{
    Side::{Corp, Runner},
    id,
};

fn opening(side: Side) -> Pair {
    let mut p = pair(
        side,
        4,
        json!([
            {"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":3}}]},
            {"id":"remote2","root":["offworld_office"],"ice":["palisade"]},
        ]),
        json!(["sure_gamble"]),
        json!(["hedge_fund", "sprint"]),
    );
    p.both(|g| g.corp.credits = 4);
    p
}

// neuralMilestones:35
#[test]
fn only_the_selected_agenda_copy_receives_credit_before_the_deadline() {
    let mut p = opening(Corp);
    let first = p.game.server("remote1").unwrap().root[0].uid;
    let second = p.game.server("remote2").unwrap().root[0].uid;
    let earlier = Action::Advance(first);
    assert!(p.game.actions().contains(&earlier));
    p.labels.selected(&p.game, &earlier, true);
    p.both(|g| g.turn += 2);
    let slot = p.game.uid(second);
    let other = p.step(|a| a.kind == "advance" && a.card.as_ref() == Some(&slot));
    let slot = p.game.uid(first);
    let scored = p.step(|a| a.kind == "advance" && a.card.as_ref() == Some(&slot));
    p.step(|a| a.kind == "score");
    assert!(p.game.corp.scored.iter().any(|c| c.uid == first));
    p.game.win(Corp, "concession");
    let outcome = p.labels.outcomes(&p.game).unwrap();
    assert!(outcome.runner.is_empty());
    assert_eq!(
        outcome.corp,
        [
            AgendaOutcome {
                prompt: 0,
                scored: false,
                stolen: false
            },
            AgendaOutcome {
                prompt: other + 1,
                scored: false,
                stolen: false
            },
            AgendaOutcome {
                prompt: scored + 1,
                scored: true,
                stolen: false
            },
        ]
    );
}

// neuralMilestones:50
#[test]
fn basic_runs_count_ice_stops_automatic_archives_accesses_and_steals_separately() {
    let mut p = opening(Runner);
    let blocked = p.run("remote2");
    let archives = p.run("archives");
    let steal = p.run("remote1");
    assert!(
        p.game
            .runner
            .scored
            .iter()
            .any(|c| c.id == id("offworld_office").unwrap())
    );
    p.game.win(Runner, "concession");
    let outcome = p.labels.outcomes(&p.game).unwrap();
    assert!(outcome.corp.is_empty());
    assert_eq!(
        outcome.runner,
        [
            AttackOutcome {
                prompt: blocked,
                accessed: false,
                stole: false
            },
            AttackOutcome {
                prompt: archives,
                accessed: true,
                stole: false
            },
            AttackOutcome {
                prompt: steal,
                accessed: true,
                stole: true
            },
        ]
    );
}

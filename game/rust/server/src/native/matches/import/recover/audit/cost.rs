//! Older writers could ask the Runner to pay an unaffordable encounter
//! cost. Retain the question on the recorded ice, never the illegal option.
use super::{Bindings, Boundary};
use trace7_rules::{Game, RecoveryStop, run::Window};

pub(super) fn encounter(b: &Boundary, g: &Game, links: &Bindings) -> Option<RecoveryStop> {
    let next = &b.following;
    if b.phase() != Some("choice")
        || b.actor() != Some("runner")
        || next["actor"] != "runner"
        || next["kind"] != "choice"
        || next["purpose"] != "mode"
    {
        return None;
    }
    let run = g.run.as_ref()?;
    if run.phase != Window::EncounterIce || b.board["run"]["server"] != run.server {
        return None;
    }
    let ice = g.piece(run.ice?)?;
    let mut answer = next.clone();
    links.resolve(&mut answer).ok()?;
    let source = &answer["source"];
    (source["id"] == ice.id.name() && source["uid"] == g.handle(ice))
        .then_some(RecoveryStop::EncounterCost(ice.uid))
}

#[test]
fn a_retained_cost_cannot_follow_another_copy_of_the_same_ice() {
    use serde_json::json;
    use trace7_live::manual::view::view;
    use trace7_rules::{Action, Phase, Side, id};

    let mut g = super::bindings::duplicate_deal();
    g.phase = Phase::Action;
    g.side = Side::Runner;
    g.active = Side::Runner;
    g.runner.clicks = 4;
    g.runner.hand.truncate(2);
    for server in ["hq", "rd"] {
        let mut ice = g.corp.hand.pop().unwrap();
        ice.id = id("semak_samun").unwrap();
        ice.faceup = true;
        ice.rezzed = true;
        g.server_mut(server).unwrap().ice.push(ice);
    }
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..8 {
        if g.run.as_ref().unwrap().phase == Window::EncounterIce {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let mut prior = view(&g, Side::Corp, &[]);
    prior["runner"] = view(&g, Side::Runner, &[])["runner"].take();
    let mut links = Bindings::default();
    links.verify(&g, &prior).unwrap();
    let source = |server| {
        let p = &g.server(server).unwrap().ice[0];
        json!({"id":p.id.name(),"uid":g.handle(p)})
    };
    let mut b = Boundary {
        board: json!({"decision":"runner","phase":"choice","run":{"server":"hq"}}),
        following: json!({"actor":"runner","kind":"choice","purpose":"mode",
            "mode":"end","source":source("hq")}),
    };
    assert_eq!(
        encounter(&b, &g, &links),
        Some(RecoveryStop::EncounterCost(
            g.server("hq").unwrap().ice[0].uid
        ))
    );
    b.following["source"] = source("rd");
    assert_eq!(encounter(&b, &g, &links), None);
}

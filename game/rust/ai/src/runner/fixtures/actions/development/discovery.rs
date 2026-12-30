//! tests/ai/runnerDiscovery.test.ts. Recalculate the first action using
//! public data after every decision, including newly seen cards.
use super::*;
use std::collections::BTreeSet;

fn finish(mut p: Pilot) -> BTreeSet<String> {
    let mut steps = Vec::new();
    for _ in 0..8 {
        if p.game.winner.is_some() || p.game.active != Runner {
            break;
        }
        let a = step(&mut p);
        steps.push(a.id.map_or(a.kind.key(), |id| id.name()).to_owned());
        if let Some(s) = a.server {
            steps.push(s);
        }
    }
    assert_eq!(p.game.winner, Some(Runner), "{steps:?}");
    steps.into_iter().collect()
}
fn scoring(position: Value, list_: Value) -> Pilot {
    let mut p = access_position(position);
    if let Some(site) = p.game.server_mut("remote1") {
        site.root[0].faceup = true;
    }
    p.game.runner.points = p.game.goal - 3;
    p.opponent = list(list_);
    p
}

#[test]
fn gain_a_click_and_cash_out_before_installing_both_required_classes() {
    let mut p = scoring(
        json!({
            "runner":{"credits":0,"hand":["corroder","gordian_blade"]},
            "rig":["kati_jones","all_nighter"],
            "servers":[{"id":"remote1","root":["ikawah_project"],
                "ice":[{"id":"ice_wall","rezzed":true},{"id":"enigma","rezzed":true}]}]
        }),
        json!({"ikawah_project":3,"ice_wall":3,"enigma":3}),
    );
    p.game.rig[0].credits = 6;
    assert!(inspect(&p, |s| s.winning_run().is_none()
        && s.install_pair().is_none()));
    p.game.rig[0].credits = 12;
    assert!(inspect(&p, |s| s.install_pair().is_some()));
    assert_eq!(
        finish(p),
        BTreeSet::from(
            [
                "all_nighter",
                "kati_jones",
                "corroder",
                "gordian_blade",
                "run",
                "remote1"
            ]
            .map(String::from)
        )
    );
}

#[test]
fn a_charged_program_supplies_the_missing_steal_click_only_once() {
    let mut p = scoring(
        json!({
            "clicks":1, "runner":{"credits":2},
            "rig":[{"id":"upya","counters":{"power":2}}],
            "servers":[{"id":"remote1","root":["ikawah_project"]}]
        }),
        json!({"ikawah_project":3}),
    );
    assert!(inspect(&p, |s| s.winning_run().is_none()));
    p.game.rig[0].power = 6;
    inspect(&p, |s| {
        let action = &s.view.offers[s.winning_run().unwrap()];
        assert_eq!(action.id, Some(print("upya")));
        assert!(s.runner_click(action) > 0);
        assert!(
            s.earn(crate::runner::planning::Spend {
                clicks: 3,
                ..Default::default()
            })
            .is_none()
        );
    });
    assert_eq!(step(&mut p).id, Some(print("upya")));
    assert_eq!(p.game.rig[0].power, 3);
    assert_eq!(p.game.runner.clicks, 2);
    finish(p);
}

#[test]
fn draw_and_income_satisfy_both_the_barrier_and_the_steal() {
    let p = scoring(
        json!({
            "runner":{"credits":0,"hand":["diesel"]},"clicks":3,
            "rig":["corroder","professional_contacts"],
            "servers":[{"id":"remote1","root":["obokata_protocol"],"ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        json!({"obokata_protocol":3,"ice_wall":3}),
    );
    assert!(inspect(&p, |s| s.winning_run().is_some()));
    assert_eq!(p.game.goal - p.game.runner.points, 3);
    finish(p);
}

#[test]
fn use_the_current_face_for_the_tag_price_even_before_a_removal_is_offered() {
    let mut p = scoring(
        json!({
            "corp":{"identity":"sync_everything_everywhere"},
            "runner":{"credits":1,"tags":3,"hand":["easy_mark"]},"clicks":4,
            "rig":[{"id":"armitage_codebusting","counters":{"credit":12}},"all_nighter"]
        }),
        json!({"scorched_earth":2}),
    );
    assert_eq!(p.observe().runner.remove_tag_price, Some(3));
    assert!(!inspect(&p, |s| s.can_clear_tag_after(4, 8)));
    assert!(inspect(&p, |s| s.can_clear_tag_after(8, 8)));
    p.game.corp.identity.face = 1;
    assert_eq!(p.observe().runner.remove_tag_price, Some(2));
    assert!(inspect(&p, |s| s.can_clear_tag_after(4, 8)));
    let mut steps = BTreeSet::new();
    for _ in 0..6 {
        let a = step(&mut p);
        steps.insert(a.id.map_or(a.kind.key(), |id| id.name()).to_owned());
    }
    assert_eq!(p.game.runner.tags, 0, "{steps:?}");
    assert_eq!(
        steps,
        BTreeSet::from(
            [
                "armitage_codebusting",
                "all_nighter",
                "easy_mark",
                "remove-tag"
            ]
            .map(String::from)
        )
    );
}

fn dig(p: &Pilot) -> crate::runner::planning::dig::Dig {
    inspect(p, |s| {
        assert!(s.winning_run().is_none());
        s.winning_dig().expect("affordable unobserved outs")
    })
}

#[test]
fn reverse_the_unknown_stack_without_changing_the_choice_or_the_odds() {
    let mut p = scoring(
        json!({
            "runner":{"credits":6,"hand":["easy_mark","easy_mark","easy_mark","easy_mark","diesel"],
                "deck":["corroder","sure_gamble","sure_gamble","sure_gamble"]},
            "servers":[{"id":"remote1","root":["ikawah_project"],"ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        json!({"ikawah_project":3,"ice_wall":3}),
    );
    p.game.runner.deck.truncate(4);
    p.own = list(json!({"sure_gamble":3,"easy_mark":4,"diesel":1,"corroder":1}));
    let first = dig(&p);
    assert_eq!(first.draws, 3);
    assert_eq!(first.probability, 0.75);
    assert_eq!(first.outs, [print("corroder")]);
    assert_eq!(p.pick().id, Some(print("diesel")));
    p.game.runner.deck.reverse();
    assert_eq!(dig(&p), first);
    assert_eq!(p.pick().id, Some(print("diesel")));
    p.game.runner.deck.reverse();
    finish(p);
}

#[test]
fn a_bypass_remains_an_out_when_an_install_would_spend_the_last_click() {
    let mut p = scoring(
        json!({
            "runner":{"credits":6,"hand":vec!["easy_mark";4],
                "deck":["inside_job","corroder","sure_gamble","sure_gamble"]},"clicks":2,
            "servers":[{"id":"remote1","root":["send_a_message"],"ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        json!({"send_a_message":3,"ice_wall":3}),
    );
    p.game.runner.deck.truncate(4);
    p.own = list(json!({"sure_gamble":2,"easy_mark":4,"inside_job":1,"corroder":1}));
    let first = dig(&p);
    assert_eq!(first.draws, 1);
    assert_eq!(first.probability, 0.25);
    assert_eq!(first.outs, [print("inside_job")]);
    assert_eq!(p.pick().kind, "draw");
    finish(p);
}

#[test]
fn multiaccess_can_justify_a_draw_without_claiming_hidden_points() {
    let mut p = scoring(
        json!({
            "runner":{"credits":12,"hand":["easy_mark","easy_mark","easy_mark","easy_mark","diesel"],
                "deck":["corroder","armitage_codebusting","armitage_codebusting"]},"clicks":3,
            "corp":{"deck":["hedge_fund","send_a_message","ice_wall","send_a_message","ice_wall","send_a_message","hedge_fund","hedge_fund"]},
            "rig":["r_d_interface"],"servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        json!({"send_a_message":3,"hedge_fund":3,"ice_wall":3}),
    );
    p.game.runner.deck.truncate(3);
    p.game.corp.deck.truncate(8);
    p.own = list(
        json!({"armitage_codebusting":2,"easy_mark":4,"diesel":1,"corroder":1,"r_d_interface":1}),
    );
    assert_eq!(dig(&p).outs, [print("corroder")]);
    finish(p);
}

#[test]
fn hold_a_bypass_for_the_hidden_outer_layer_while_buying_the_inner_answer() {
    let mut p = access_position(json!({
        "runner":{"credits":6,"hand":["corroder","inside_job"]},"clicks":2,
        "servers":[{"id":"remote1","root":[{"id":"project_beale","counters":{"advancement":1}}],
            "ice":[{"id":"ice_wall","rezzed":true},{"id":"enigma","rezzed":false}]}]
    }));
    let prize = p.game.server("remote1").unwrap().root[0].uid;
    p.opponent = list(json!({"project_beale":3,"ice_wall":1,"enigma":3}));
    for name in ["corroder", "inside_job"] {
        let a = step(&mut p);
        assert_eq!(a.id, Some(print(name)), "{}", a.kind);
    }
    assert!(p.game.runner.scored.iter().any(|p| p.uid == prize));
}

//! tests/ai/runnerDig.test.ts
use super::*;

fn scoring(stack: &[&str], event: &str, identity: &str) -> Pilot {
    let hand = [
        "easy_mark",
        "easy_mark",
        "easy_mark",
        "armitage_codebusting",
        event,
    ];
    let mut p = access_position(json!({
        "runner":{"identity":identity,"credits":12,"hand":hand,"deck":stack},
        "servers":[{"id":"remote1","root":["send_a_message"],
                     "ice":[{"id":"ice_wall","rezzed":true},{"id":"enigma","rezzed":true}]}],
    }));
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    p.game.runner.points = p.game.goal - 3;
    p.game.runner.deck.truncate(stack.len());
    for name in hand.iter().chain(stack) {
        *p.own.entry(print(name)).or_default() += 1;
    }
    p.opponent = list(json!({"send_a_message":3,"ice_wall":3,"enigma":3}));
    p
}
const ID: &str = "the_catalyst_convention_breaker";
fn dig(p: &Pilot) -> Option<crate::runner::planning::dig::Dig> {
    inspect(p, |s| s.winning_dig())
}
fn win(p: &mut Pilot, n: usize) {
    let actions = (0..n)
        .map(|_| step(p))
        .map(|a| (a.kind, a.id))
        .collect::<Vec<_>>();
    assert_eq!(p.game.winner, Some(Runner), "{actions:?}");
}

#[test]
fn the_hand_with_both_decoders_counts_once_and_only_real_draws_change_the_plan() {
    let mut p = scoring(
        &["corroder", "gordian_blade", "sure_gamble", "yog_0"],
        "diesel",
        ID,
    );
    let mut first = dig(&p).unwrap();
    let start = p.pick();
    assert_eq!(start.id, Some(print("diesel")));
    assert_eq!(p.observe().offers[first.action], start);
    assert!(inspect(&p, |s| s.winning_run().is_none()));
    assert_eq!(first.draws, 3);
    assert!(first.outs.is_empty());
    let sets = |p: &mut Vec<Vec<PrintId>>| {
        for line in &mut *p {
            line.sort_by_key(|p| p.name());
        }
        p.sort_by_key(|v| v[1].name());
    };
    sets(&mut first.sets);
    assert_eq!(
        first.sets,
        vec![
            vec![print("corroder"), print("gordian_blade")],
            vec![print("corroder"), print("yog_0")]
        ]
    );
    assert_eq!(first.probability, 0.75);
    p.game.runner.deck.reverse();
    let mut next = dig(&p).unwrap();
    sets(&mut next.sets);
    assert_eq!(next, first);
    assert_eq!(start, p.pick());
    p.game.runner.deck.reverse();
    assert_eq!(step(&mut p), start);
    assert_eq!(p.game.runner.deck[0].id, print("yog_0"));
    win(&mut p, 3)
}

#[test]
fn a_bypass_event_starts_the_run_with_no_click_for_the_second_install() {
    let mut p = scoring(
        &["corroder", "inside_job", "gordian_blade", "sure_gamble"],
        "diesel",
        ID,
    );
    p.game.runner.clicks = 3;
    let plan = dig(&p).unwrap();
    assert_eq!(plan.probability, 0.5);
    assert_eq!(
        plan.sets,
        vec![vec![print("corroder"), print("inside_job")]]
    );
    assert_eq!(step(&mut p).id, Some(print("diesel")));
    win(&mut p, 2);
}

#[test]
fn a_certain_draw_still_needs_clicks_and_funding_for_both_breaks() {
    let mut p = scoring(&["corroder", "gordian_blade"], "diesel", ID);
    assert_eq!(dig(&p).unwrap().probability, 1.);
    p.game.runner.clicks = 3;
    assert!(dig(&p).is_none());
    p.game.runner.clicks = 4;
    p.game.runner.credits = 6;
    assert!(dig(&p).is_none());
}

#[test]
fn after_one_basic_draw_only_the_missing_fracter_remains_an_out() {
    let mut p = scoring(&["inside_job", "corroder"], "sure_gamble", ID);
    let first = dig(&p).unwrap();
    assert!(first.follow_draw);
    assert_eq!(first.probability, 1.);
    assert_eq!(step(&mut p).kind, "draw");
    assert_eq!(dig(&p).unwrap().outs, vec![print("corroder")]);
    assert_eq!(step(&mut p).kind, "draw");
    win(&mut p, 2);
}

#[test]
fn a_second_program_install_can_save_the_click_to_run() {
    let mut p = scoring(
        &["corroder", "gordian_blade", "sure_gamble"],
        "diesel",
        "hayley_kaplan_universal_scholar",
    );
    p.game.runner.clicks = 3;
    assert_eq!(
        dig(&p).unwrap().sets,
        vec![vec![print("corroder"), print("gordian_blade")]]
    );
    step(&mut p);
    step(&mut p);
    assert_eq!(p.game.runner.clicks, 1);
    win(&mut p, 1);
}

#[test]
fn the_first_equipment_discount_is_used_once_and_enigma_cannot_take_a_spent_click() {
    let mut p = scoring(
        &["corroder", "gordian_blade", "sure_gamble"],
        "diesel",
        "reboot_kate_mac_mccaffrey_digital_tinker",
    );
    p.game.runner.credits = 6;
    assert!(dig(&p).is_none());
    p.game.runner.credits = 7;
    assert_eq!(
        dig(&p).unwrap().sets,
        vec![vec![print("corroder"), print("gordian_blade")]]
    );
    for _ in 0..3 {
        step(&mut p);
    }
    assert_eq!(p.game.runner.credits, 2);
    win(&mut p, 1)
}

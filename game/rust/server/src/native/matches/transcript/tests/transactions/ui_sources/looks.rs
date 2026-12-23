use super::*;

#[test]
fn the_looking_seat_receives_two_distinct_positions_for_duplicate_prints() {
    let mut t = table(
        "runner",
        json!({"deck":["hedge_fund","hedge_fund","offworld_office"]}),
        json!({"hand":["chrysopoeian_skimming"]}),
        json!([]),
    );
    t.choose(|a| matches!(a, Action::Play { .. }));
    let look = events(&t, "runner", "look");
    assert_eq!(look.len(), 1);
    assert_eq!(look[0]["deck"], "corp");
    assert_eq!(
        look[0]["ids"],
        json!(["hedge_fund", "hedge_fund", "offworld_office"])
    );
    for seat in ["corp", "public"] {
        assert!(events(&t, seat, "look").is_empty());
        let peek = events(&t, seat, "peek");
        assert_eq!(peek.len(), 1, "{seat} {:?}", t.lines(seat));
        assert_eq!(peek[0]["count"], 3);
        assert_eq!(peek[0]["deck"], "corp");
        assert!(peek[0].get("ids").is_none());
        assert_eq!(peek[0]["cause"], json!({"kind":"rule","rule":"look"}));
        assert!(!peek[0].to_string().contains("chrysopoeian_skimming"));
    }
}

#[test]
fn declining_or_accepting_a_private_look_yields_the_same_opponent_events() {
    let answer = |yes| {
        let mut t = table(
            "runner",
            json!({}),
            json!({"rig":["prognostic_q_loop"],"deck":["diesel","mayfly"]}),
            json!([]),
        );
        t.step(Action::Run("hq".into()));
        t.step(Action::Answer(yes));
        assert_eq!(events(&t, "runner", "look").len(), usize::from(yes));
        assert!(events(&t, "corp", "peek").is_empty());
        t.last()[0]["events"].clone()
    };
    assert_eq!(answer(false), answer(true));
}

#[test]
fn the_stack_picker_and_the_opponent_receive_different_authorized_look_data() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"deck":["mayfly","diesel","sure_gamble"],"hand":["blueberry_diesel"]}),
        json!([]),
    );
    t.choose(|a| matches!(a, Action::Play { .. }));
    let look = events(&t, "runner", "look");
    assert_eq!(look.len(), 1);
    assert_eq!(look[0]["ids"], json!(["mayfly", "diesel"]));
    assert!(!t.game.menu(Runner).is_empty());
    for seat in ["corp", "public"] {
        let peek = events(&t, seat, "peek");
        assert_eq!(peek.len(), 1, "{seat}");
        assert_eq!(peek[0]["count"], 2);
        assert_eq!(peek[0]["deck"], "runner");
        assert!(peek[0].get("ids").is_none());
    }
}

use super::*;

fn encounter(b: &mut Board) {
    b.game.runner.credits = 10;
    b.hold(Runner, "encounter-ice");
    act(b, Runner);
    b.run("hq");
    roots::through(b, |b| {
        b.game.side == Runner && b.game.window() == Some("encounter-ice")
    });
}

fn pick(b: &mut Board, source: Uid, indices: &[usize], mode: &str) {
    let uid = b.game.uid(source);
    let rows = b.offers();
    let index = rows
        .iter()
        .position(|row| {
            row["card"] == uid
                && row["breakQuote"].is_object()
                && (row["abilityMode"] == mode || row["dynamic"] == mode)
        })
        .unwrap_or_else(|| panic!("missing {mode} in {rows:?}"));
    b.choose_index(index, Some(indices));
}

#[test]
fn the_selected_pair_of_end_the_run_rows_costs_five_without_breaking_the_tag() {
    let mut b = board(Runner);
    let breaker = place(&mut b, "cleaver", "");
    live(&mut b, "pharos", "hq");
    encounter(&mut b);
    let acts = offers(&b, breaker);
    assert!(
        acts.iter().any(|a| a["dynamic"] == "auto-pump-and-break"),
        "{acts:?}"
    );
    pick(&mut b, breaker, &[1, 2], "pump");
    let r = b.game.run.as_ref().unwrap();
    assert_eq!(
        r.subs.iter().map(|s| s.broken).collect::<Vec<_>>(),
        [false, true, true]
    );
    assert_eq!(b.game.runner.credits, 5);
}

#[test]
fn the_last_leech_counter_removes_only_its_own_activation() {
    let mut b = board(Runner);
    let leech = place(&mut b, "leech", "");
    edit(&mut b, leech).virus = 2;
    let tutor = place(&mut b, "self_modifying_code", "");
    top(&mut b, "cleaver");
    let pharos = live(&mut b, "pharos", "hq");
    encounter(&mut b);
    for left in [1, 0] {
        let weaken = &offers(&b, leech)[0];
        assert_eq!(
            weaken["quickAbility"]["spend"],
            json!({"type":"virus","count":1}),
            "{weaken}"
        );
        assert_eq!(
            offers(&b, tutor)[0]["terms"]["boardPrice"],
            json!({"credits":2,"trash":true})
        );
        b.choose(|a| a == weaken);
        assert_eq!(piece(&b, leech).virus, left);
        assert_eq!(run::strength(&b.game, pharos), Some(3 + left));
    }
    assert!(offers(&b, leech).is_empty());
}

#[test]
fn an_empty_power_mode_does_not_consume_a_trash_break() {
    let mut b = board(Runner);
    let gun = place(&mut b, "revolver", "");
    edit(&mut b, gun).power = 1;
    live(&mut b, "karuna", "hq");
    encounter(&mut b);
    b.choose(|a| a["dynamic"] == "pump");
    pick(&mut b, gun, &[0], "power");
    assert_eq!(piece(&b, gun).power, 0);
    let menu = offers(&b, gun);
    assert!(!menu.iter().any(|a| a["abilityMode"] == "power"));
    assert!(menu.iter().any(|a| a["abilityMode"] == "trash"), "{menu:?}");
    assert!(installed(&b, gun));
}

#[test]
fn two_hosted_breakers_and_a_fracter_quote_three_different_full_breaks() {
    let mut b = board(Runner);
    let gauss = place(&mut b, "gauss", "");
    let ice = live(&mut b, "palisade", "hq");
    let [first, second] = [0, 1].map(|_| {
        let uid = attach(&mut b, ice, "botulus");
        edit(&mut b, uid).virus = 1;
        uid
    });
    encounter(&mut b);
    for uid in [gauss, first, second] {
        let menu = offers(&b, uid);
        let breaks = menu
            .iter()
            .filter(|a| a["dynamic"] == "auto-pump-and-break")
            .collect::<Vec<_>>();
        assert_eq!(breaks.len(), 1, "{menu:?}");
        if uid == gauss {
            assert_eq!(breaks[0]["boostCredits"], 2);
        }
    }
    let second_handle = b.game.uid(second);
    b.choose(|a| a["card"] == second_handle && a["dynamic"] == "auto-pump-and-break");
    assert_eq!(piece(&b, first).virus, 1);
    assert_eq!(piece(&b, second).virus, 0);
}

#[test]
fn permanent_power_unlocks_row_choices_without_marking_granted_boosts_repeatable() {
    for name in ["study_guide", "hyperbaric"] {
        for grant in [false, true] {
            let mut b = board(Runner);
            let source = place(&mut b, name, "");
            edit(&mut b, source).power = 1;
            if grant {
                attach(&mut b, source, "dedicated_processor");
            }
            live(&mut b, "enigma", "hq");
            encounter(&mut b);
            let quotes = offers(&b, source);
            assert_eq!(quotes.len(), if grant { 2 } else { 1 }, "{name} {quotes:?}");
            let toggles = quotes
                .iter()
                .filter(|a| a["quickAbility"].is_object())
                .collect::<Vec<_>>();
            assert_eq!(toggles.len(), 1);
            b.choose(|a| a == toggles[0]);
            let now = offers(&b, source);
            assert!(
                now.iter().any(|a| a["breakQuote"].is_object()),
                "{name} {now:?}"
            );
            assert_eq!(
                now.iter().filter(|a| a["quickAbility"].is_object()).count(),
                1
            );
        }
    }
}

#[test]
fn a_diviner_risk_preview_can_use_only_the_owners_current_grip_and_the_printed_prices() {
    let mut b = board(Runner);
    live(&mut b, "diviner", "hq");
    encounter(&mut b);
    assert_eq!(frame(&b, Runner)["runner"]["hand"], json!([]));
    for name in ["carmen", "gauss"] {
        let uid = hand(&mut b, name);
        assert_eq!(face(&b, Runner, uid)["id"], name);
        assert!(!frame(&b, Corp)["runner"]["hand"].to_string().contains(name));
    }
    assert_eq!(
        piece(&b, b.game.runner.hand[1].uid).id.card().cost.unwrap() % 2,
        1
    );
    assert_eq!(
        piece(&b, b.game.runner.hand[0].uid).id.card().cost.unwrap() % 2,
        0
    );
}

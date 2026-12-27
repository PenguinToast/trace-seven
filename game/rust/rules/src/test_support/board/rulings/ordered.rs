//! Score and installation order, including hidden Archives eligibility.
use super::*;

fn yes(rows: &[Value]) -> Option<usize> {
    rows.iter().position(|a| a["answer"] == true)
}

fn steal(b: &mut Board, server: &str, pay: bool) {
    act(b, Runner);
    b.run(server);
    resolve(b, |b, a| {
        a.iter().position(|m| m["access"] == "steal").or_else(|| {
            pay.then(|| {
                b.game
                    .actions()
                    .iter()
                    .position(|m| *m == Action::Answer(true))
                    .or_else(|| yes(a))
            })
            .flatten()
        })
    });
}

// orderCorp:5
#[test]
fn the_remote_access_charge_precedes_the_reveal_and_excludes_hq() {
    ruling!(
        [21],
        "Gagarin charges before revealing a remote, but never for a central card"
    );
    let mut b = board(Runner);
    identity(&mut b, "gagarin_deep_space_expanding_the_horizon");
    let prize = install(&mut b, "hostile_takeover", "new");
    let remote = site(&b, prize);
    b.game.runner.credits = 0;
    steal(&mut b, &remote, true);
    assert!(installed(&b, prize));
    assert!(!piece(&b, prize).runner_seen);
    hand(&mut b, "hostile_takeover");
    steal(&mut b, "hq", true);
    assert_eq!(b.game.runner.points, 1);
    b.game.runner.credits = 1;
    steal(&mut b, &remote, false);
    assert!(installed(&b, prize));
    steal(&mut b, &remote, true);
    assert_eq!((b.game.runner.points, b.game.runner.credits), (2, 0));
}

// orderCorp:22
#[test]
fn two_tagged_steals_enable_damage_then_trashing_the_board_restores_both_points() {
    let mut b = board(Corp);
    identity(&mut b, "argus_security_protection_guaranteed");
    let control = live(&mut b, "the_board", "new");
    let traffic = hand(&mut b, "traffic_accident");
    grip(&mut b, 4);
    b.game.runner.credits = 9;
    for _ in 0..2 {
        act(&mut b, Corp);
        assert!(!playable(&b, traffic));
        top(&mut b, "hostile_takeover");
        steal(&mut b, "rd", true);
    }
    assert_eq!(b.game.runner.points, 0);
    let size = b.game.runner.hand.len();
    act(&mut b, Corp);
    play_copy(&mut b, traffic);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.hand.len(), size - 2);
    let remote = site(&b, control);
    act(&mut b, Runner);
    b.run(&remote);
    resolve(&mut b, |_, a| a.iter().position(|m| m["access"] == "trash"));
    assert_eq!(b.game.runner.points, 4);
}

// orderCorp:40
#[test]
fn yale_can_spend_the_identity_counter_on_an_agenda_without_printed_counters() {
    let mut b = board(Corp);
    identity(&mut b, "titan_transnational_investing_in_your_future");
    let mark = live(&mut b, "mark_yale", "new");
    let target = score(&mut b, "hostile_takeover");
    resolve(&mut b, |b, a| card(b, a, target).or_else(|| yes(a)));
    let before = b.game.corp.credits;
    assert_eq!(piece(&b, target).agenda, 1);
    ability(&mut b, mark, 1);
    resolve(&mut b, |b, a| card(b, a, target));
    assert_eq!(b.game.corp.credits, before + 3);
    assert_eq!(piece(&b, target).agenda, 0);
}

// orderCorp:53
#[test]
fn archives_places_an_advancement_that_can_move_between_two_defenders() {
    let mut b = board(Runner);
    live(&mut b, "constellation_protocol", "new");
    let a = install(&mut b, "ice_wall", "rd");
    let other = install(&mut b, "ice_wall", "hq");
    roots::archived(&mut b, "space_camp");
    act(&mut b, Runner);
    b.run("archives");
    resolve(&mut b, |b, rows| card(b, rows, a).or_else(|| yes(rows)));
    assert_eq!(piece(&b, a).advancement, 1);
    b.game.begin_turn(Corp).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, rows| {
        card(b, rows, a)
            .or_else(|| card(b, rows, other))
            .or_else(|| yes(rows))
    });
    assert_eq!(
        (piece(&b, a).advancement, piece(&b, other).advancement),
        (0, 1)
    );
}

// orderCorp:64
#[test]
fn installing_a_second_layer_can_use_local_recurring_credits_and_keep_the_first() {
    let mut b = board(Corp);
    let team = live(&mut b, "dedicated_technician_team", "rd");
    let wall = live(&mut b, "ice_wall", "rd");
    let second = hand(&mut b, "viktor_1_0");
    act(&mut b, Corp);
    b.game.corp.credits = 0;
    let action = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,server:Some(s),..} if *uid==second && s=="rd"))
        .unwrap();
    exact(&mut b, action);
    resolve(&mut b, |_, _| None);
    assert_eq!(piece(&b, team).credits, 1);
    assert!(installed(&b, wall));
    assert_eq!(site(&b, second), "rd");
}

// orderCorp:84
#[test]
fn the_twins_pay_a_matching_hq_copy_to_repeat_the_broken_wall() {
    let mut b = board(Runner);
    live(&mut b, "the_twins", "rd");
    live(&mut b, "ice_wall", "rd");
    let spare = hand(&mut b, "ice_wall");
    install(&mut b, "corroder", "");
    act(&mut b, Runner);
    b.run("rd");
    let mut broken = false;
    resolve(&mut b, |b, rows| {
        if let Some(i) = card(b, rows, spare) {
            return Some(i);
        }
        if b.game.side == Corp {
            return yes(rows);
        }
        if !broken && let Some(i) = rows.iter().position(|a| a["kind"] == "dynamic-ability") {
            broken = true;
            return Some(i);
        }
        None
    });
    assert!(broken);
    assert!(has(&b.game.corp.discard, spare));
    assert!(b.game.run.is_none());
    assert!(b.game.successful.servers().is_empty());
}

// orderCorp:96
#[test]
fn housekeeping_discards_once_and_both_cyberdex_windows_purge() {
    let mut b = board(Corp);
    play(&mut b, "housekeeping");
    resolve(&mut b, |_, _| None);
    let victim = hand(&mut b, "sure_gamble");
    hand(&mut b, "sure_gamble");
    let size = b.game.runner.hand.len();
    act(&mut b, Runner);
    let program = install(&mut b, "datasucker", "");
    resolve(&mut b, |b, a| card(b, a, victim));
    assert!(has(&b.game.runner.discard, victim));
    install(&mut b, "mimic", "");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.hand.len(), size - 1);
    let suite = live(&mut b, "cyberdex_virus_suite", "new");
    let server = site(&b, suite);
    edit(&mut b, program).virus = 2;
    act(&mut b, Runner);
    b.run(&server);
    resolve(&mut b, |b, a| {
        (b.game.side == Corp).then(|| yes(a)).flatten()
    });
    assert_eq!(piece(&b, program).virus, 0);
    edit(&mut b, program).virus = 3;
    act(&mut b, Corp);
    ability(&mut b, suite, 0);
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.corp.discard, suite));
    assert_eq!(piece(&b, program).virus, 0);
}

fn precision() -> (Board, Uid) {
    let mut b = board(Corp);
    let design = identity(&mut b, "haas_bioroid_precision_design");
    (b, design)
}

// scoreOrder:25
#[test]
fn no_target_leaves_an_optional_archives_recovery_without_ordering() {
    for name in [
        "sds_drone_deployment",
        "above_the_law",
        "send_a_message",
        "megaprix_qualifier",
    ] {
        let (mut b, design) = precision();
        let target = roots::archived(&mut b, "hedge_fund");
        score(&mut b, name);
        assert_eq!(b.game.prompt.map(|q| q.source), Some(design), "{name}");
        choose(&mut b, target);
        assert!(has(&b.game.corp.hand, target));
    }
}

// scoreOrder:38
#[test]
fn only_recovery_and_salvo_need_ordering_after_a_score_without_excess() {
    let (mut b, design) = precision();
    let salvo = scored(&mut b, Corp, "salvo_testing");
    let target = roots::archived(&mut b, "hedge_fund");
    score(&mut b, "project_ingatan");
    let mut orders = 0;
    resolve(&mut b, |b, rows| {
        if rows.iter().any(|a| a["pickPurpose"] == "order") {
            orders += 1;
            assert_eq!(rows.len(), 2);
            assert!(card(b, rows, salvo).is_some());
            return card(b, rows, design);
        }
        card(b, rows, target)
    });
    assert_eq!(orders, 1);
    assert!(has(&b.game.corp.hand, target));
    assert_eq!(b.game.runner.core, 0);
}

// scoreOrder:56
#[test]
fn a_score_can_supply_an_initially_missing_archives_target() {
    let (mut b, design) = precision();
    let operation = hand(&mut b, "hedge_fund");
    assert!(b.game.corp.discard.is_empty());
    score(&mut b, "longevity_serum");
    let mut chosen = false;
    let mut recovered = false;
    resolve(&mut b, |b, a| {
        assert!(a.iter().all(|m| m["pickPurpose"] != "order"));
        if b.game.prompt.is_some_and(|q| q.source == design) {
            assert!(has(&b.game.corp.discard, operation));
            recovered = true;
            return card(b, a, operation);
        }
        if !chosen && let Some(i) = card(b, a, operation) {
            assert!(has(&b.game.corp.hand, operation));
            chosen = true;
            return Some(i);
        }
        pass(a)
    });
    assert!(chosen && recovered);
    assert!(has(&b.game.corp.hand, operation));
}

// scoreOrder:80
#[test]
fn a_hidden_archive_slot_needs_the_same_order_even_if_not_installable() {
    for name in ["hedge_fund", "palisade"] {
        let (mut b, design) = precision();
        let archived = roots::archived(&mut b, name);
        let hybrid = score(&mut b, "hybrid_release");
        let mut orders = 0;
        resolve(&mut b, |b, a| {
            if a.iter().any(|m| m["pickPurpose"] == "order") {
                assert!(card(b, a, hybrid).is_some());
                orders += 1;
                return card(b, a, design);
            }
            card(b, a, archived)
        });
        assert_eq!(orders, 1, "{name}");
        assert!(has(&b.game.corp.hand, archived));
    }
}

// scoreOrder:98
#[test]
fn two_identical_purge_payments_allow_a_draw_only_after_the_first() {
    for observer in ["none", "ready", "spent", "manual"] {
        let mut b = board(Corp);
        if observer != "none" {
            identity(&mut b, "the_zwicky_group_invisible_hands");
        }
        if observer == "spent" {
            let source = hand(&mut b, "hedge_fund");
            b.game.card_gain(source, Corp, 9).unwrap();
            settle(&mut b);
            resolve(&mut b, |_, _| None);
        }
        let first = scored(&mut b, Corp, "cyberdex_sandbox");
        let second = scored(&mut b, Corp, "cyberdex_sandbox");
        let money = b.game.corp.credits;
        let cards = b.game.corp.hand.len();
        b.game.manual_windows[Corp as usize] = observer == "manual";
        b.game.purge().unwrap();
        b.game.resolve_forced().unwrap();
        let mut orders = 0;
        let mut draws = 0;
        resolve(&mut b, |b, a| {
            if card(b, a, first).is_some() {
                orders += 1;
                return card(b, a, second);
            }
            if let Some(i) = yes(a) {
                draws += 1;
                assert_eq!(b.game.corp.credits, money + 4);
                return Some(i);
            }
            None
        });
        assert_eq!(orders, usize::from(observer == "manual"), "{observer}");
        assert_eq!(b.game.corp.credits, money + 8);
        assert_eq!(draws, usize::from(matches!(observer, "ready" | "manual")));
        assert_eq!(b.game.corp.hand.len(), cards + draws);
    }
}

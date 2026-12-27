//! Paid windows and pending instructions at the boundaries of a turn.
use super::*;
use crate::priority::{self, Decision, Mode};

// engine:574
#[test]
fn root_tolls_rez_after_jacking_out_is_offered_and_can_only_discard_hq_cards() {
    ruling!(
        [510, 526, 527],
        "root upgrade rez follows the jack-out choice, Anoetic Void cannot pay with itself"
    );
    for print in ["manegarm_skunkworks", "anoetic_void"] {
        let mut b = board(Runner);
        let root = install(&mut b, print, "hq");
        let costs = [hand(&mut b, "hedge_fund"), hand(&mut b, "ice_wall")];
        hand(&mut b, "palisade");
        act(&mut b, Runner);
        b.run("hq");
        let mut offered_exit = false;
        let mut paid = 0;
        resolve(&mut b, |b, rows| {
            let menu = b.game.actions();
            if menu.contains(&Action::Encounter(run::Choice::JackOut)) {
                offered_exit = true;
                return menu.iter().position(|a| *a == Action::Continue);
            }
            if b.game.window() == Some("approach-server")
                && b.game.side == Corp
                && !piece(b, root).rezzed
            {
                assert!(offered_exit);
                return rows
                    .iter()
                    .position(|m| m["kind"] == "rez" && m["card"] == b.game.uid(root));
            }
            if rows.iter().any(|a| a["pickPurpose"] == "trash") {
                assert_eq!(b.game.side, Corp);
                assert!(rows.iter().all(|m| m["card"] != b.game.uid(root)));
                let uid = costs[paid];
                paid += 1;
                return card(b, rows, uid);
            }
            if print == "anoetic_void" && b.game.side == Corp {
                return menu.iter().position(|a| *a == Action::Answer(true));
            }
            menu.iter()
                .position(|a| *a == Action::Encounter(run::Choice::EndRun))
        });
        assert!(offered_exit && piece(&b, root).rezzed, "{print}");
        assert_eq!(paid, if print == "anoetic_void" { 2 } else { 0 });
        for uid in costs {
            assert_eq!(has(&b.game.corp.discard, uid), print == "anoetic_void");
        }
    }
}

// engine:601
#[test]
fn each_seat_has_their_own_standing_stop_before_and_after_the_first_action() {
    let mut b = table();
    b.game.manual_windows = [true; 2];
    for (step, (side, kind)) in [
        (Corp, "keep"),
        (Runner, "keep"),
        (Corp, "continue"),
        (Runner, "continue"),
        (Corp, "continue"),
        (Runner, "continue"),
        (Corp, "credit"),
    ]
    .into_iter()
    .enumerate()
    {
        let menu = b.game.actions();
        assert_eq!(
            priority::policy(&b.game, &menu, Mode::Always, false),
            Decision::Stop
        );
        assert_eq!(b.game.side, side);
        let current = frame(&b, side);
        assert_eq!(
            current["decision"],
            if side == Corp { "corp" } else { "runner" }
        );
        let other = frame(&b, if side == Corp { Runner } else { Corp });
        assert!(other["actions"].as_array().is_none_or(Vec::is_empty));
        let pick = b
            .offers()
            .iter()
            .position(|a| a["kind"] == kind)
            .expect(kind);
        b.game.apply(menu[pick].clone()).unwrap();
        if matches!(step, 3 | 6) {
            assert_eq!(frame(&b, Runner)["phase"], "response");
        }
    }
}

// engine:620
#[test]
fn a_pending_distribution_is_cancelled_by_derez_or_by_replacing_the_source() {
    for replace in [true, false] {
        let mut b = board(Corp);
        let otto = live(&mut b, "otto_campaign", "new");
        let server = site(&b, otto);
        let warm = live(&mut b, "warm_reception", "new");
        let nico = hand(&mut b, "nico_campaign");
        let before = (b.game.corp.credits, b.game.corp.clicks);
        b.game.begin_recording();
        b.game.corp_start_triggers().unwrap();
        settle(&mut b);
        resolve(&mut b, |b, rows| {
            if rows.iter().any(|a| a["pickPurpose"] == "order") {
                return card(b, rows, warm);
            }
            if let Some(i) = card(b, rows, nico) {
                return if replace { Some(i) } else { pass(rows) };
            }
            rows.iter()
                .position(|m| m["server"] == server)
                .or_else(|| card(b, rows, otto))
        });
        assert_eq!(has(&b.game.corp.discard, otto), replace);
        assert_eq!(installed(&b, otto), !replace);
        assert_eq!(installed(&b, nico), replace);
        assert!(!piece(&b, otto).rezzed);
        assert_eq!((b.game.corp.credits, b.game.corp.clicks), before);
    }
}

// engine:644
#[test]
fn full_stops_allow_an_optional_memory_trash_before_install_payment() {
    let mut b = board(Runner);
    let old = install(&mut b, "unity", "");
    let new = hand(&mut b, "cleaver");
    let pool = b.game.runner.credits;
    let price = piece(&b, new).id.card().cost.unwrap();
    b.game.manual_windows[Runner as usize] = true;
    let play = b
        .game
        .actions()
        .into_iter()
        .find(|m| matches!(m,Action::Install{uid,..}if *uid==new))
        .unwrap();
    let quote = b.game.program_review(&play).unwrap();
    assert!(!quote.required && quote.targets.contains(&old));
    exact(&mut b, play);
    assert_eq!(b.game.runner.credits, pool);
    choose(&mut b, old);
    assert_eq!(b.game.runner.credits, pool - price);
    assert!(has(&b.game.runner.discard, old));
    assert!(installed(&b, new));
}

use super::*;
use crate::corp_extra::orders::Choice;

#[test]
fn next_level_clearance_sacrifices_only_rezzed_next_ice_and_advances_any_card() {
    let mut b = board(Corp);
    let first = live(&mut b, "next_bronze", "rd");
    let second = live(&mut b, "next_silver", "hq");
    let hidden = install(&mut b, "next_silver", "rd");
    let other = live(&mut b, "enigma", "archives");
    b.game.corp.credits = 6;
    play(&mut b, "reboot_next_level_clearance");
    resolve(&mut b, |_, _| None);
    assert!(piece(&b, first).rezzed && piece(&b, second).rezzed);
    assert_eq!(piece(&b, other).advancement, 0);
    play(&mut b, "reboot_next_level_clearance");
    resolve(&mut b, |b, a| {
        if card(b, a, second).is_some() {
            assert!(card(b, a, hidden).is_none() && card(b, a, other).is_none());
        }
        [first, second, other]
            .into_iter()
            .find_map(|uid| card(b, a, uid))
    });
    assert!(has(&b.game.corp.discard, first) && has(&b.game.corp.discard, second));
    assert!(installed(&b, hidden));
    assert_eq!(piece(&b, other).advancement, 2);
}

#[test]
fn due_diligence_checks_both_restrictions_and_pays_before_removing_flare() {
    let mut b = setup(Corp);
    let op = hand(&mut b, "reboot_due_diligence");
    let flare = top(&mut b, "reboot_carrington_flare");
    b.game.corp.credits = 8;
    assert!(!b.game.can_play(piece(&b, op).id));
    assert!(!b.game.can_play(piece(&b, flare).id));
    b.game.runner.tags = 1;
    b.game.last_runner.attempted = true;
    let n = b.game.runner.hand.len();
    play(&mut b, "reboot_due_diligence");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.credits, 7);
    assert!(has(&b.game.corp.deck, flare));
    b.game.corp.credits = 8;
    play_copy(&mut b, op);
    resolve(&mut b, |b, a| card(b, a, flare));
    assert_eq!(b.game.corp.credits, 0);
    assert_eq!(b.game.runner.hand.len(), n - 2);
    assert!(has(&b.game.corp.removed, flare));
}

#[test]
fn dark_pool_changes_strength_and_stops_the_run_only_after_paid_income() {
    for (search, found) in [(false, false), (true, false), (true, true)] {
        let mut b = board(Runner);
        let ice = live(&mut b, "reboot_dark_pool", "rd");
        let op = top(&mut b, "reboot_natural_monopoly");
        b.game.corp.credits = 14;
        let deck = ids(&b.game.corp.deck);
        assert_eq!(run::strength(&b.game, ice), Some(3));
        start_run(&mut b, "rd");
        resolve(&mut b, |b, a| {
            if b.game.side == Corp {
                if let Some(i) = next(b, Action::Answer(search)) {
                    return Some(i);
                }
                if found && let Some(i) = card(b, a, op) {
                    return Some(i);
                }
            }
            None
        });
        if !search {
            assert_eq!(ids(&b.game.corp.deck), deck)
        }
        assert_eq!(has(&b.game.corp.deck, op), !found);
        assert_eq!(has(&b.game.corp.discard, op), found);
        assert_eq!(b.game.corp.credits, if found { 20 } else { 14 });
        assert_eq!(run::strength(&b.game, ice), Some(if found { 4 } else { 3 }));
        assert_eq!(b.game.this_turn.successful.is_empty(), found);
    }
}

#[test]
fn microtransactions_deducts_the_grip_and_retrospective_counts_agenda_titles_once() {
    let mut b = setup(Corp);
    b.game.corp.credits = 10;
    let n = b.game.runner.hand.len() as i16;
    play(&mut b, "reboot_microtransactions");
    assert_eq!(b.game.corp.credits, 17 - n);
    for name in ["hostile_takeover", "hostile_takeover", "false_lead"] {
        scored(&mut b, Corp, name);
    }
    play(&mut b, "reboot_retrospective");
    assert_eq!(b.game.corp.credits, 22 - n);
}

#[test]
fn terminal_current_ends_click_actions_and_counts_the_full_advancement_before_leaving() {
    let mut b = board(Corp);
    let agenda = add(&mut b, "false_lead", 0);
    edit(&mut b, agenda).advancement = 5;
    let current = play(&mut b, "reboot_double_down");
    assert_eq!(b.game.corp.clicks, 0);
    assert_eq!(b.game.current(Corp).unwrap().uid, current);
    b.game.runner.credits = 2;
    let bank = b.game.corp.credits;
    b.game.award(agenda, Corp).unwrap();
    settle(&mut b);
    assert!(has(&b.game.corp.discard, current));
    assert_eq!((b.game.runner.credits, b.game.corp.credits), (0, bank + 5));
}

#[test]
fn rate_hike_can_pay_for_a_search_decline_or_refuse_an_unaffordable_ask() {
    let mut b = setup(Corp);
    let card = top(&mut b, "enigma");
    b.game.corp.credits = 3;
    b.game.runner.credits = 1;
    for (bid, accept, credits) in [(2, false, (3, 0)), (2, true, (1, 0)), (3, false, (1, 1))] {
        if bid == 3 {
            b.game.runner.credits = 4
        }
        play(&mut b, "reboot_rate_hike");
        exact(&mut b, Action::CorpChoice(Choice::Amount(bid)));
        if bid == 3 {
            assert!(next(&b, Action::Answer(true)).is_none());
        } else {
            boolean(&mut b, accept);
            if accept {
                choose(&mut b, card)
            }
            assert_eq!(has(&b.game.corp.deck, card), !accept);
            assert_eq!(has(&b.game.corp.hand, card), accept);
        }
        assert_eq!((b.game.corp.credits, b.game.runner.credits), credits);
    }
}

#[test]
fn a_broke_runner_can_completely_deny_the_search_or_set_a_price_of_zero() {
    let mut b = setup(Corp);
    let card = top(&mut b, "enigma");
    exact(&mut b, Action::Credit);
    b.game.runner.credits = 0;
    let bank = b.game.corp.credits;
    let op = play(&mut b, "reboot_rate_hike");
    let a = b.offers();
    assert_eq!(a[0]["mode"], 0);
    let denied = a
        .iter()
        .position(|v| v["amountOffer"]["preferred"] == true)
        .unwrap();
    assert_eq!(a[denied]["mode"], bank + 1);
    let mut fork = b.reopen();
    b.choose_index(denied, None);
    assert_eq!((b.game.corp.credits, b.game.runner.credits), (bank, 0));
    assert!(has(&b.game.corp.discard, op) && has(&b.game.corp.deck, card));
    fork.choose_index(0, None);
    boolean(&mut fork, true);
    choose(&mut fork, card);
    assert_eq!(fork.game.corp.credits, bank);
    assert_eq!(fork.game.corp.hand.last().unwrap().uid, card);
}

#[test]
fn crunch_time_limits_rez_price_and_leaves_rd_untouched_for_archives() {
    let mut b = board(Corp);
    let ice = discard(&mut b, "enigma");
    let expensive = discard(&mut b, "janus_1_0");
    let before = ids(&b.game.corp.deck);
    play(&mut b, "reboot_crunch_time");
    boolean(&mut b, false);
    assert!(next(&b, Action::Select(expensive)).is_none());
    if !has(&b.game.corp.hand, ice) {
        choose(&mut b, ice)
    }
    assert!(has(&b.game.corp.hand, ice));
    assert_eq!(ids(&b.game.corp.deck), before);
    let wall = top(&mut b, "ice_wall");
    play(&mut b, "reboot_crunch_time");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.deck.len(), before.len() + 1);
    play(&mut b, "reboot_crunch_time");
    boolean(&mut b, true);
    choose(&mut b, wall);
    assert!(has(&b.game.corp.hand, wall));
}

#[test]
fn mise_en_place_resumes_its_second_distinct_mode_after_reordering() {
    let mut b = setup(Corp);
    let target = top(&mut b, "enigma");
    top(&mut b, "next_silver");
    exact(&mut b, Action::Credit);
    let operation = play(&mut b, "reboot_mise_en_place");
    b.choose(|v| v["mode"] == "arrange");
    choose(&mut b, target);
    b.choose_index(0, None);
    assert_eq!(b.game.corp.deck[0].uid, target);
    assert!(!b.offers().iter().any(|v| v["mode"] == "arrange"));
    b.choose(|v| v["mode"] == "draw");
    assert!(has(&b.game.corp.hand, target));
    choose(&mut b, target);
    assert!(has(&b.game.corp.deck, target));
    assert!(has(&b.game.corp.discard, operation));
}

#[test]
fn reinstalling_expensive_ice_leaves_one_credit_available_for_purge() {
    let mut b = board(Corp);
    let ice = live(&mut b, "janus_1_0", "rd");
    let virus = install(&mut b, "datasucker", "");
    edit(&mut b, virus).virus = 3;
    b.game.corp.credits = 1;
    play(&mut b, "reboot_mise_en_place");
    b.choose(|v| v["mode"] == "reinstall");
    if next(&b, Action::Select(ice)).is_some() {
        choose(&mut b, ice);
    }
    b.choose(|v| v["server"] == "hq");
    b.choose(|v| v["mode"] == "purge");
    assert!(piece(&b, ice).rezzed);
    assert_eq!(site(&b, ice), "hq");
    assert_eq!(b.game.corp.credits, 0);
    assert_eq!(piece(&b, virus).virus, 0);
}

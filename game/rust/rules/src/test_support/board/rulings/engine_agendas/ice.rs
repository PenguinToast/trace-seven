use super::*;
use crate::run::Choice as Row;
use crate::test_support::board::ice_rows::{encounter, fire, play as settle_row};

fn defender(name: &str) -> (Board, Uid) {
    let mut b = board(Runner);
    grip(&mut b, 5);
    let p = live(&mut b, name, "rd");
    encounter(&mut b.game, p);
    (b, p)
}

fn stopped(b: &Board) -> bool {
    b.game
        .run
        .as_ref()
        .is_none_or(|r| r.phase == run::Window::RunEnd)
}

fn pay(b: &mut Board, yes: bool) {
    settle_row(&mut b.game, |_, a| {
        a.iter()
            .find(|x| {
                matches!(
                    (yes, x),
                    (true, Action::Encounter(Row::Pay(_)))
                        | (false, Action::Encounter(Row::EndRun | Row::Resolve(_)))
                ) || **x == Action::Answer(yes)
            })
            .cloned()
    })
}

#[test]
fn a_tagged_scout_turns_into_a_toll_of_one_credit_per_tag() {
    for take_tag in [false, true] {
        let (mut b, scout) = defender("reboot_talent_scout");
        fire(&mut b.game, scout, 0);
        pay(&mut b, !take_tag);
        assert_eq!(stopped(&b), !take_tag);
        assert_eq!(b.game.runner.tags, u16::from(take_tag));
        if !take_tag {
            continue;
        }
        b.game.run = None;
        act(&mut b, Corp);
        emit(&mut b, scout, crate::Event::TurnStarted);
        assert_eq!(piece(&b, scout).id.name(), "reboot_red_carpet");
        act(&mut b, Runner);
        encounter(&mut b.game, scout);
        for index in 0..2 {
            fire(&mut b.game, scout, index)
        }
        assert_eq!(b.game.runner.tags, 3);
        b.game.runner.credits = 6;
        for payment in [true, false] {
            fire(&mut b.game, scout, 2);
            pay(&mut b, payment);
            assert_eq!(stopped(&b), !payment);
            assert_eq!(b.game.runner.credits, 3);
        }
    }
}

#[test]
fn bowstring_accepts_three_to_continue_or_ends_the_run_without_charging() {
    for payment in [false, true] {
        let (mut b, source) = defender("reboot_bowstring");
        b.game.runner.credits = 3;
        fire(&mut b.game, source, 0);
        pay(&mut b, payment);
        assert_eq!(stopped(&b), !payment);
        assert_eq!(b.game.runner.credits, if payment { 0 } else { 3 });
    }
}

#[test]
fn bouncer_and_kwolek_check_fracters_but_only_a_decoder_allows_doublespeak_breaks() {
    let mut b = board(Runner);
    let bounce = install(&mut b, "reboot_bouncer", "rd");
    let k = install(&mut b, "reboot_kwolek", "rd");
    let d = live(&mut b, "reboot_doublespeak", "rd");
    let bank = b.game.corp.credits;
    encounter(&mut b.game, d);
    b.game.rez(bounce, 0).unwrap();
    settle_row(&mut b.game, |_, _| None);
    assert!(stopped(&b));
    assert_eq!(b.game.corp.credits, bank + 2);
    for decoder in [false, true] {
        let mut fork = b.reopen();
        fork.game.run = None;
        act(&mut fork, Runner);
        if decoder {
            install(&mut fork, "gordian_blade", "");
        }
        encounter(&mut fork.game, d);
        assert_eq!(fork.game.break_limits(d).total > 0, decoder);
    }
    b.game.run = None;
    act(&mut b, Runner);
    install(&mut b, "corroder", "");
    assert_eq!(
        b.game.rez_quote(piece(&b, k)).unwrap().paid,
        piece(&b, k).id.card().cost.unwrap() - 4
    );
    b.game.rez(k, 0).unwrap();
    settle(&mut b);
    install(&mut b, "crypsis", "");
    assert_eq!(
        run::strength(&b.game, k),
        Some(piece(&b, k).id.card().strength.unwrap() + 4)
    );
}

#[test]
fn thicket_offers_only_on_itself_and_charges_the_selected_grip_card_for_one_row() {
    for here in [false, true] {
        let mut b = board(Runner);
        grip(&mut b, 5);
        let ice = live(&mut b, "reboot_thicket", "rd");
        let other = live(&mut b, "ice_wall", "rd");
        encounter(&mut b.game, if here { ice } else { other });
        let choice = Action::Encounter(Row::GripBreak);
        let index = next(&b, choice);
        assert_eq!(index.is_some(), here);
        if !here {
            continue;
        }
        let card = b.game.runner.hand.last().unwrap().uid;
        b.choose_index(index.unwrap(), Some(&[0]));
        exact(&mut b, Action::Select(card));
        assert!(has(&b.game.runner.discard, card));
        assert_eq!(b.game.runner.hand.len(), 4);
        assert_eq!(
            b.game
                .run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .filter(|s| s.broken)
                .count(),
            1
        );
    }
}

#[test]
fn anglerfish_clears_all_advancements_then_reapplies_one_after_damage() {
    let (mut b, source) = defender("reboot_anglerfish");
    edit(&mut b, source).advancement = 3;
    b.game.begin_recording();
    b.game.trigger(source, crate::Event::Encountered).unwrap();
    b.game.settle().unwrap();
    assert_eq!(piece(&b, source).advancement, 0);
    let mut changes = b.game.activity().events.iter().filter(|e| {
        matches!(
            e.fact,
            crate::Occurrence::Counter { .. } | crate::Occurrence::Damage { .. }
        )
    });
    let spent = changes.next().unwrap();
    assert!(matches!(spent.fact, crate::Occurrence::Counter {
        card, kind: crate::CounterKind::Advancement, delta: -3, remaining: 0, ..
    } if card.uid == source));
    let hit = changes.next().unwrap();
    assert!(matches!(
        hit.fact,
        crate::Occurrence::Damage { amount: 1, .. }
    ));
    assert!(changes.next().is_none());
    assert_eq!(spent.origin.cause.source().unwrap().uid, source);
    assert_eq!(spent.origin, hit.origin);
    fire(&mut b.game, source, 0);
    assert_eq!(b.game.runner.hand.len(), 3);
    assert_eq!(piece(&b, source).advancement, 1);
}

#[test]
fn only_real_advancements_are_removed_when_an_encounter_counts_virtual_ones() {
    for grid in [false, true] {
        let (mut b, source) = defender("reboot_anglerfish");
        if grid {
            live(&mut b, "satellite_grid", "rd");
        }
        b.game.begin_recording();
        b.game.trigger(source, crate::Event::Encountered).unwrap();
        b.game.settle().unwrap();
        assert_eq!(b.game.runner.hand.len(), if grid { 4 } else { 5 });
        assert_eq!(piece(&b, source).advancement, 0);
        assert!(!b.game.activity().events.iter().any(|e| matches!(
            e.fact,
            crate::Occurrence::Counter {
                kind: crate::CounterKind::Advancement,
                ..
            }
        )));
    }
}

#[test]
fn snickerdoodle_pays_and_draws_then_trashes_itself_after_tagging() {
    let (mut b, source) = defender("reboot_snickerdoodle");
    let bank = b.game.corp.credits;
    let n = b.game.corp.hand.len();
    fire(&mut b.game, source, 0);
    pay(&mut b, true);
    assert_eq!(b.game.corp.hand.len(), n + 1);
    assert_eq!(b.game.corp.credits, bank + 3);
    fire(&mut b.game, source, 1);
    assert_eq!(b.game.runner.tags, 1);
    assert!(has(&b.game.corp.discard, source));
}

#[test]
fn curator_tax_survives_source_removal_and_only_no_clicks_ends_the_run() {
    for clicks in [0, 1] {
        let (mut b, source) = defender("reboot_curator");
        let pad = hand(&mut b, "pad_campaign");
        let base = piece(&b, pad).id.card().trash.unwrap();
        b.game.trigger(source, crate::Event::Encountered).unwrap();
        b.game.settle().unwrap();
        b.game.runner.clicks = clicks;
        fire(&mut b.game, source, 0);
        assert_eq!(b.game.runner.clicks, 0);
        assert_eq!(stopped(&b), clicks == 0);
        if clicks == 0 {
            continue;
        }
        b.game.return_to_hand(source).unwrap();
        assert_eq!(b.game.trash_cost(piece(&b, pad)), Some(base + 2));
        assert_eq!(b.game.trash_cost(piece(&b, source)), None);
        b.game.run = None;
        assert_eq!(b.game.trash_cost(piece(&b, pad)), Some(base));
    }
}

#[test]
fn waldemar_includes_itself_and_caps_at_six_rezzed_bioroids() {
    let mut b = board(Corp);
    let ice = live(&mut b, "reboot_waldemar_1_0", "rd");
    let rows = |b: &Board| run::live_subroutines(&b.game, piece(b, ice)).count();
    assert_eq!(rows(&b), 1);
    for _ in 0..6 {
        live(&mut b, "eli_1_0", "rd");
    }
    assert_eq!(rows(&b), 6);
}

#[test]
fn rasmin_taxes_a_pass_and_sisters_can_hide_an_unrezzed_card_before_access() {
    for (payment, hide) in [(false, false), (true, false), (true, true)] {
        let mut b = board(Runner);
        let sisters = live(&mut b, "reboot_the_sisters", "new");
        let server = site(&b, sisters);
        let prize = install(&mut b, "project_vitruvius", &server);
        install(&mut b, "ice_wall", &server);
        live(&mut b, "reboot_rasmin_bridger", &server);
        let before = b.game.runner.credits;
        start_run(&mut b, &server);
        let choice = Action::Encounter(if payment {
            Row::Pay(1)
        } else {
            Row::Resolve(trace7_cards::ice::Penalty::EndRun)
        });
        roots::through(&mut b, |b| next(b, choice.clone()).is_some());
        exact(&mut b, choice);
        if payment {
            if hide {
                roots::select(&mut b, sisters, prize);
            } else {
                roots::decline(&mut b, sisters);
            }
        } else {
            finish(&mut b);
        }
        assert_eq!(b.game.runner.credits, before - i16::from(payment));
        assert_eq!(b.game.this_turn.successful.is_empty(), !payment);
        assert_eq!(installed(&b, prize), !hide);
        assert_eq!(b.game.corp.deck[0].uid == prize, hide);
    }
}

#[test]
fn billboard_requires_a_live_ad_and_almenara_can_spend_only_once() {
    let (mut b, source) = defender("reboot_almenara");
    let ad = install(&mut b, "pad_campaign", "new");
    let sign = install(&mut b, "reboot_billboard", "rd");
    let quote = |b: &Board| b.game.rez_quote(piece(b, sign)).unwrap().paid;
    let before = quote(&b);
    b.game.rez(ad, 0).unwrap();
    settle(&mut b);
    assert_eq!(quote(&b), before - 2);
    let credits = b.game.corp.credits;
    for yes in [false, true] {
        b.game.trigger(source, crate::Event::PassedIce).unwrap();
        b.game.settle().unwrap();
        pay(&mut b, yes);
        assert_eq!(b.game.corp.credits, credits - i16::from(yes));
        assert_eq!(b.game.runner.tags, u16::from(yes));
        assert_eq!(piece(&b, source).power, i16::from(!yes));
    }
    b.game.trigger(source, crate::Event::PassedIce).unwrap();
    b.game.settle().unwrap();
    assert!(b.game.prompt.is_none());
    assert_eq!(piece(&b, source).power, 0);
}

#[test]
fn tenuki_reuses_a_chosen_ap_row_and_allows_its_payment() {
    for can_pay in [true, false] {
        let mut b = board(Runner);
        grip(&mut b, 5);
        let source = live(&mut b, "reboot_tenuki", "rd");
        let ap = live(&mut b, "reboot_mastiff", "hq");
        encounter(&mut b.game, source);
        let credits = if can_pay { 5 } else { 0 };
        b.game.runner.credits = credits;
        fire(&mut b.game, source, 0);
        settle_row(&mut b.game, |_, a| {
            a.iter()
                .find(|x| **x == Action::Select(ap) || **x == Action::Encounter(Row::Pay(1)))
                .cloned()
        });
        assert_eq!(b.game.runner.credits, credits - i16::from(can_pay));
        assert_eq!(b.game.runner.hand.len(), if can_pay { 5 } else { 4 });
    }
}

#[test]
fn each_mastiff_row_accepts_an_independent_credit_or_net_damage_choice() {
    for payments in [[true, false, true], [false, true, false]] {
        let (mut b, source) = defender("reboot_mastiff");
        for (i, payment) in payments.into_iter().enumerate() {
            let before = b.game.runner.credits;
            let count = b.game.runner.hand.len();
            fire(&mut b.game, source, i);
            pay(&mut b, payment);
            assert_eq!(b.game.runner.credits, before - i16::from(payment));
            assert_eq!(b.game.runner.hand.len(), count - usize::from(!payment));
        }
    }
}

#[test]
fn bouncing_the_only_fracter_allows_the_next_bouncer_to_fire_on_rez() {
    let mut b = board(Runner);
    let source = live(&mut b, "reboot_anklebiter", "rd");
    let first = install(&mut b, "reboot_bouncer", "rd");
    let second = install(&mut b, "reboot_bouncer", "rd");
    let breaker = install(&mut b, "corroder", "");
    encounter(&mut b.game, source);
    b.game.rez(first, 0).unwrap();
    settle_row(&mut b.game, |_, _| None);
    assert!(!stopped(&b));
    fire(&mut b.game, source, 0);
    settle_row(&mut b.game, |_, _| Some(Action::Select(breaker)));
    assert!(has(&b.game.runner.hand, breaker));
    b.game.rez(second, 0).unwrap();
    settle_row(&mut b.game, |_, _| None);
    assert!(stopped(&b));
}

#[test]
fn a_lost_click_applies_to_tulpa_for_that_run_and_to_chronal_next_turn() {
    let mut b = board(Corp);
    let ice = live(&mut b, "reboot_tulpa", "rd");
    claim(&mut b, "reboot_chronal_retrofitting", 0);
    resolve(&mut b, |_, _| None);
    pass_turn(&mut b);
    let strength = run::strength(&b.game, ice).unwrap();
    start_run(&mut b, "hq");
    b.game.lose_clicks(Runner, 1).unwrap();
    assert_eq!(run::strength(&b.game, ice), Some(strength + 2));
    resolve(&mut b, |_, _| None);
    start_run(&mut b, "archives");
    assert_eq!(run::strength(&b.game, ice), Some(strength));
    resolve(&mut b, |_, _| None);
    pass_turn(&mut b);
    assert_eq!(b.game.corp.clicks, 4);
}

#[test]
fn mandatory_tag_prevention_forces_talent_scout_to_end_the_run() {
    let (mut b, source) = defender("reboot_talent_scout");
    identity(&mut b, "jesminder_sareen_girl_behind_the_curtain");
    fire(&mut b.game, source, 0);
    pay(&mut b, false);
    assert!(stopped(&b));
    assert_eq!(b.game.runner.tags, 0);
}

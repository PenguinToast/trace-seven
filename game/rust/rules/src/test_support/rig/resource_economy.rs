//! tests/matches/resources.test.ts — opening upkeep, activated income,
//! turn boundaries and all companion choices after two agenda steals.
use super::{resource_table::*, *};
use crate::{Action, Side::Runner, runner};

fn balances(b: &Board) -> (i16, u8, usize) {
    let p = &b.game.runner;
    (p.credits, p.clicks, p.hand.len())
}

fn hosted(p: &Piece) -> i16 {
    if p.credits == 0 { p.power } else { p.credits }
}

fn invest(b: &mut Board, amount: i16) {
    until(b, |b| b.offers().iter().any(|a| a["mode"] == amount));
    b.mode(amount);
}

// resources:5
#[test]
fn each_prediction_applies_to_the_same_event_on_top() {
    use crate::Kind::*;
    let types = [
        Event, Hardware, Program, Resource, Agenda, Asset, Ice, Operation, Upgrade, Identity,
    ];
    assert_eq!(trace7_cards::selection::CARD_TYPES, types);
    for (i, ty) in types.into_iter().enumerate() {
        let mut b = deal(&["oracle_may"], &[], json!({}));
        act(&mut b, "oracle_may");
        pick(&mut b, Action::Runner(runner::Choice::Amount(i as i16)));
        ready(&mut b, Runner);
        let correct = ty == Event;
        assert_eq!(b.game.runner.credits, if correct { 22 } else { 20 });
        assert_eq!(b.game.runner.discard.len(), usize::from(!correct));
        assert_eq!(b.game.runner.hand.len(), 5 + usize::from(correct));
    }
}

// resources:28
#[test]
fn leaving_the_breaker_is_distinct_from_selling_it() {
    for sell in [true, false] {
        let mut b = deal(&["aesops_pawnshop", "cleaver"], &[], json!({}));
        let uid = installed(&b, "cleaver").unwrap().uid;
        let key = b.game.uid(uid);
        until(&mut b, |b| b.offers().iter().any(|a| a["card"] == key));
        if sell {
            target(&mut b, uid);
        } else {
            b.decline();
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, if sell { 23 } else { 20 });
        assert_eq!(b.game.rig.len(), if sell { 1 } else { 2 });
    }
}

// resources:45
#[test]
fn each_optional_upkeep_can_be_accepted_or_declined() {
    for print in [
        "lewi_guilherme",
        "joshua_b",
        "jackpot",
        "woman_in_the_red_dress",
        "amelia_earhart",
    ] {
        for yes in [true, false] {
            let mut b = deal(
                &[print],
                &[],
                json!({"rigPower":{print:3},"corp":{"credits":18}}),
            );
            answer(&mut b, yes);
            ready(&mut b, Runner);
            match print {
                "lewi_guilherme" => {
                    assert_eq!(b.game.runner.credits, 20 - i16::from(yes));
                    assert_eq!(b.game.rig.len(), usize::from(yes));
                }
                "joshua_b" => assert_eq!(b.game.runner.clicks, 4 + u8::from(yes)),
                "jackpot" => assert_eq!(installed(&b, print).unwrap().credits, i16::from(yes)),
                "woman_in_the_red_dress" => {
                    assert_eq!(b.game.corp.hand.len(), 5 + usize::from(yes))
                }
                _ => {
                    assert_eq!(b.game.corp.credits, if yes { 11 } else { 21 });
                    assert_eq!(b.game.rig.len(), usize::from(!yes));
                }
            }
        }
    }
}

// resources:64
#[test]
fn depositing_zero_retains_the_empty_account_and_withdrawing_removes_it() {
    for n in [0, 1] {
        let mut b = deal(&["algo_trading"], &[], json!({}));
        invest(&mut b, n);
        let stored = installed(&b, "algo_trading").unwrap().credits;
        assert_eq!(b.game.runner.credits, 20 - stored);
        assert_eq!(stored, n);
        if stored > 0 {
            act(&mut b, "algo_trading");
            assert_eq!(b.game.runner.credits, 20);
            assert!(b.game.rig.is_empty());
        }
    }
}

// resources:79
#[test]
fn consuming_the_heap_copy_is_required_for_the_credit_gain() {
    for take in [true, false] {
        let mut b = deal(
            &["bloo_moose"],
            &[],
            json!({"runner":{"discard":["sure_gamble"]}}),
        );
        let uid = b.game.runner.discard[0].uid;
        let key = b.game.uid(uid);
        until(&mut b, |b| b.offers().iter().any(|a| a["card"] == key));
        if take {
            target(&mut b, uid);
        } else {
            b.decline();
        }
        assert_eq!(b.game.runner.discard.len(), usize::from(!take));
        assert_eq!(b.game.runner.credits, if take { 22 } else { 20 });
    }
}

// resources:94
#[test]
fn three_companion_credits_trigger_the_correct_upkeep_cost_or_self_trash() {
    for print in [
        "fencer_fueno",
        "mystic_maemi",
        "trickster_taka",
        "paladin_poemu",
    ] {
        for keep in [true, false] {
            let mut b = from_piles(
                &[print, "cleaver"],
                &[],
                json!({}),
                "sure_gamble",
                "offworld_office",
            );
            run_at(&mut b, "rd");
            run_at(&mut b, "rd");
            ready(&mut b, Runner);
            assert_eq!(installed(&b, print).unwrap().credits, 3);
            end_runner(&mut b);
            if print == "paladin_poemu" {
                let uid = installed(&b, if keep { "cleaver" } else { print })
                    .unwrap()
                    .uid;
                target(&mut b, uid);
            } else {
                answer(&mut b, keep);
            }
            assert_eq!(installed(&b, print).is_some(), keep);
            assert_eq!(
                installed(&b, "cleaver").is_some(),
                !(keep && print == "paladin_poemu")
            );
            assert_eq!(
                b.game.runner.tags,
                u8::from(keep && print == "trickster_taka")
            );
            assert_eq!(
                b.game.runner.hand.len(),
                if keep && print == "mystic_maemi" {
                    4
                } else {
                    5
                }
            );
            assert_eq!(
                b.game.runner.credits,
                if keep && print == "fencer_fueno" {
                    21
                } else {
                    22
                }
            );
        }
    }
}

// resources:115
#[test]
fn trading_a_grip_program_draws_one_and_gains_one() {
    for take in [true, false] {
        let mut b = deal(&["reboot_karim_hamdan"], &["leech"], json!({}));
        until(&mut b, |b| {
            b.offers()
                .iter()
                .any(|a| a["id"] == "leech" && a["kind"] == "select")
        });
        if take {
            b.card("leech");
        } else {
            b.decline();
        }
        assert_eq!(b.game.runner.discard.len(), usize::from(take));
        assert_eq!(b.game.runner.credits, 20 + i16::from(take));
        assert_eq!(b.game.runner.hand.len(), 5);
    }
}

// resources:140
#[test]
fn opening_turn_modifiers_apply_with_two_link_and_two_power() {
    for (print, credits, clicks, hand) in [
        ("beach_party", 20, 3, 5),
        ("starlight_crusade_funding", 20, 3, 5),
        ("hard_at_work", 22, 3, 5),
        ("wyldside", 20, 3, 7),
        ("data_folding", 21, 4, 5),
        ("underworld_contact", 21, 4, 5),
        ("drug_dealer", 19, 4, 6),
        ("order_of_sol", 1, 4, 5),
        ("activist_support", 20, 4, 5),
        ("the_black_file", 20, 4, 5),
        ("stim_dealer", 20, 4, 4),
    ] {
        let start = if print == "order_of_sol" { 0 } else { 20 };
        let mut b = deal(
            &[print, "access_to_globalsec", "access_to_globalsec"],
            &[],
            json!({"rigPower":{print:2},"runner":{"credits":start}}),
        );
        ready(&mut b, Runner);
        assert_eq!(balances(&b), (credits, clicks, hand), "{print}");
        match print {
            "activist_support" => assert_eq!((b.game.runner.tags, b.game.bad_pub), (1, 1)),
            "beach_party" => assert_eq!(runner::hand_size(&b.game), 10),
            "the_black_file" => assert!(installed(&b, print).is_none()),
            "stim_dealer" => assert_eq!(b.game.runner.core, 1),
            _ => {}
        }
    }
}

// resources:153
#[test]
fn beth_switches_from_credits_to_cards_to_clicks_at_the_three_thresholds() {
    for (balance, expected) in [(5, (21, 4, 5)), (10, (20, 4, 6)), (15, (20, 5, 5))] {
        let mut b = deal(
            &["beth_kilrain_chang"],
            &[],
            json!({"corp":{"credits":balance}}),
        );
        ready(&mut b, Runner);
        assert_eq!(balances(&b), expected);
    }
}

// resources:174
#[test]
fn each_resource_spends_its_printed_click_cost_and_grants_the_reward() {
    for (print, credits, clicks, hand) in [
        ("duggars", 20, 0, 15),
        ("all_nighter", 20, 5, 5),
        ("professional_contacts", 21, 3, 6),
        ("rent_rioters", 29, 1, 5),
        ("tri_maf_contact", 22, 3, 5),
        ("fall_guy", 22, 4, 5),
        ("the_artist", 22, 3, 5),
        ("hannah_wheels_pilintra", 20, 5, 5),
    ] {
        let mut b = deal(&[print], &[], json!({}));
        act(&mut b, print);
        assert_eq!(balances(&b), (credits, clicks, hand), "{print}");
    }
}

// resources:187
#[test]
fn installation_loads_a_balance_and_activation_spends_it() {
    for (print, credits, left, clicks, hand) in [
        ("armitage_codebusting", 21, 10, 2, 4),
        ("liberated_account", 18, 12, 2, 4),
        ("rogue_trading", 26, 12, 1, 4),
        ("dr_nuka_vrolyck", 19, 1, 2, 7),
        ("telework_contract", 22, 6, 2, 4),
    ] {
        let mut b = deal(&[], &[print], json!({}));
        let uid = play(&mut b, print);
        act(&mut b, print);
        assert_eq!(balances(&b), (credits, clicks, hand), "{print}");
        assert_eq!(hosted(b.game.piece(uid).unwrap()), left);
        assert_eq!(b.game.runner.tags, u8::from(print == "rogue_trading"));
    }
}

// resources:203
#[test]
fn the_first_payment_occurs_on_the_turn_after_install() {
    for (print, credits, left, hand) in [
        ("daily_casts", 22, 6, 4),
        ("earthrise_hotel", 19, 2, 6),
        ("crowdfunding", 24, 2, 4),
        ("open_market", 22, 5, 4),
        ("zona_sul_shipping", 21, 1, 4),
    ] {
        let mut b = deal(&[], &[print], json!({}));
        let uid = play(&mut b, print);
        end_runner(&mut b);
        ready(&mut b, Runner);
        assert_eq!(
            (b.game.runner.credits, b.game.runner.hand.len()),
            (credits, hand),
            "{print}"
        );
        assert_eq!(hosted(b.game.piece(uid).unwrap()), left);
        if print == "zona_sul_shipping" {
            act(&mut b, print);
            assert_eq!(b.game.runner.credits, 22);
        }
    }
}

// resources:216
#[test]
fn taking_the_banked_amount_and_collecting_one_per_turn_are_distinct() {
    let mut b = deal(&["kati_jones", "smartware_distributor"], &[], json!({}));
    act(&mut b, "kati_jones");
    act(&mut b, "smartware_distributor");
    assert_eq!(installed(&b, "kati_jones").unwrap().credits, 3);
    assert_eq!(b.game.runner.credits, 20);
    end_runner(&mut b);
    mode(&mut b, "kati_jones", "take");
    assert_eq!(b.game.runner.credits, 26);
    assert_eq!(installed(&b, "smartware_distributor").unwrap().credits, 2);
}

// resources:228
#[test]
fn only_the_first_banked_click_is_refunded() {
    let mut b = deal(
        &["temple_of_the_liberated_mind", "chatterjee_university"],
        &["juli_moreira_lee"],
        json!({}),
    );
    let juli = play(&mut b, "juli_moreira_lee");
    act(&mut b, "temple_of_the_liberated_mind");
    act(&mut b, "chatterjee_university");
    assert_eq!(b.game.runner.clicks, 2);
    assert_eq!(b.game.piece(juli).unwrap().power, 3);
    mode(&mut b, "temple_of_the_liberated_mind", "gain-click");
    assert_eq!(b.game.runner.clicks, 3);
    assert_eq!(installed(&b, "chatterjee_university").unwrap().power, 1);
}

// resources:240
#[test]
fn depletion_trashes_the_income_source_and_the_resulting_empty_grip_grants_a_click() {
    let mut b = deal(
        &["emptied_mind"],
        &["dadiana_chacon", "theophilius_bagbiter"],
        json!({"runner":{"credits":1}}),
    );
    let uid = play(&mut b, "dadiana_chacon");
    end_runner(&mut b);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 5);
    play(&mut b, "theophilius_bagbiter");
    ready(&mut b, Runner);
    assert!(b.game.runner.discard.iter().any(|p| p.uid == uid));
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.runner.credits, 0);
    end_runner(&mut b);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.clicks, 5);
}

// resources:256
#[test]
fn taking_the_trade_tag_immediately_removes_two_installed_resources() {
    let mut b = deal(
        &["zona_sul_shipping"],
        &["rachel_beckman", "rogue_trading", "data_leak_reversal"],
        json!({}),
    );
    play(&mut b, "rachel_beckman");
    play(&mut b, "rogue_trading");
    end_runner(&mut b);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.clicks, 5);
    run_at(&mut b, "archives");
    play(&mut b, "data_leak_reversal");
    act(&mut b, "rogue_trading");
    let top = b.game.corp.deck[0].uid;
    act(&mut b, "data_leak_reversal");
    assert_eq!(b.game.runner.tags, 1);
    for print in ["zona_sul_shipping", "rachel_beckman"] {
        assert!(installed(&b, print).is_none());
    }
    assert!(b.game.corp.discard.iter().any(|p| p.uid == top));
}

// resources:274
#[test]
fn the_two_payouts_trade_the_same_tag_and_apply_distinct_trash_rewards() {
    let mut b = deal(
        &[
            "friend_of_a_friend",
            "friend_of_a_friend",
            "tech_trader",
            "wasteland",
        ],
        &[],
        json!({}),
    );
    mode(&mut b, "friend_of_a_friend", "take-tag");
    ready(&mut b, Runner);
    assert_eq!((b.game.runner.tags, b.game.runner.credits), (1, 31));
    act(&mut b, "friend_of_a_friend");
    ready(&mut b, Runner);
    assert_eq!((b.game.runner.tags, b.game.runner.credits), (0, 37));
}

// resources:286
#[test]
fn two_separate_copies_grant_the_payment_and_then_clear_the_tag() {
    let mut b = deal(
        &["no_free_lunch", "no_free_lunch"],
        &["jarogniew_mercs"],
        json!({}),
    );
    play(&mut b, "jarogniew_mercs");
    mode(&mut b, "no_free_lunch", "gain");
    mode(&mut b, "no_free_lunch", "remove-tag");
    assert_eq!(
        (
            b.game.runner.credits,
            b.game.runner.tags,
            b.game.runner.clicks
        ),
        (23, 0, 3)
    );
}

// resources:296
#[test]
fn the_second_deposit_can_cross_the_interest_threshold() {
    let mut b = deal(&["algo_trading"], &[], json!({}));
    invest(&mut b, 3);
    end_runner(&mut b);
    invest(&mut b, 3);
    ready(&mut b, Runner);
    assert_eq!(installed(&b, "algo_trading").unwrap().credits, 8);
    assert_eq!(b.game.runner.credits, 18);
}

// resources:306
#[test]
fn the_fifth_run_cashes_out_even_if_the_first_three_were_last_turn() {
    let mut b = deal(&[], &["side_hustle"], json!({}));
    let uid = play(&mut b, "side_hustle");
    for _ in 0..3 {
        run_at(&mut b, "archives");
    }
    assert_eq!(b.game.piece(uid).unwrap().credits, 4);
    end_runner(&mut b);
    for _ in 0..2 {
        run_at(&mut b, "archives");
    }
    ready(&mut b, Runner);
    assert!(b.game.runner.discard.iter().any(|p| p.uid == uid));
    assert_eq!(b.game.runner.credits, 24);
    assert_eq!(b.game.runner.hand.len(), 5);
}

// resources:320
#[test]
fn the_sale_also_resolves_the_printed_trash_penalty() {
    for print in ["rolodex", "tri_maf_contact"] {
        let mut b = deal(&["aesops_pawnshop", print], &[], json!({}));
        let top = b.game.runner.deck[0].uid;
        let card = installed(&b, print).unwrap().uid;
        target(&mut b, card);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, 23);
        let lost = print == "rolodex";
        let pile = if lost {
            &b.game.runner.discard
        } else {
            &b.game.runner.deck
        };
        assert!(pile.iter().any(|p| p.uid == top));
        assert_eq!(b.game.runner.hand.len(), if lost { 5 } else { 2 });
        assert_eq!(b.game.runner.discard.len(), 4);
    }
}

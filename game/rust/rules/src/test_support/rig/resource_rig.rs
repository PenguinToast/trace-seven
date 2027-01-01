//! tests/matches/resourcesRig.test.ts. Track the original copy across every
//! move, including when the same design appears at several stack positions.
use super::{resource_table::*, *};
use crate::{
    Action,
    Side::{Corp, Runner},
    Uid, runner,
};

fn with_stack(rig: &[&str], grip: &[&str], stack: &str) -> Board {
    from_piles(rig, grip, json!({}), stack, "hedge_fund")
}
fn grip(b: &Board, print: &str) -> Uid {
    b.game
        .runner
        .hand
        .iter()
        .find(|p| p.id.name() == print)
        .unwrap()
        .uid
}
fn select(b: &mut Board, print: &str, take: bool) {
    let listed = |a: &Value| a["id"] == print && a["kind"] == "select";
    until(b, |b| b.offers().iter().any(listed));
    if take {
        b.choose(listed);
    } else {
        b.choose(|a| a["mode"] == "decline" || a["answer"] == false);
    }
}

// resourcesRig:6
#[test]
fn installing_the_second_copy_from_grip_still_costs_the_full_price() {
    for yes in [true, false] {
        let mut b = deal(&["bazaar"], &["cyberfeeder", "cyberfeeder"], json!({}));
        play(&mut b, "cyberfeeder");
        select(&mut b, "cyberfeeder", yes);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, if yes { 16 } else { 18 });
        assert_eq!(b.game.rig.len(), if yes { 3 } else { 2 });
    }
}

// resourcesRig:17
#[test]
fn declining_the_search_keeps_the_stack_order_but_searching_for_zero_shuffles() {
    for n in [0, 1, -1] {
        let mut b = with_stack(&["paige_piper"], &[], "cyberfeeder");
        let card = play(&mut b, "cyberfeeder");
        let stack = |b: &Board| b.game.runner.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
        let before = stack(&b);
        pick(&mut b, Action::Runner(runner::Choice::Amount(n)));
        assert_eq!(stack(&b) == before, n < 0);
        ready(&mut b, Runner);
        assert!(b.game.rig.iter().any(|p| p.uid == card));
        assert_eq!(!b.game.runner.discard.is_empty(), n > 0);
    }
}

// resourcesRig:30
#[test]
fn the_installed_virus_can_decline_the_extra_counter() {
    for yes in [true, false] {
        let mut b = deal(&["cookbook"], &["conduit"], json!({}));
        let p = play(&mut b, "conduit");
        answer(&mut b, yes);
        assert_eq!(b.game.piece(p).unwrap().virus, i16::from(yes));
    }
}

// resourcesRig:40
#[test]
fn both_activation_discounts_apply_to_the_selected_program_only() {
    for print in ["the_artist", "chatterjee_university"] {
        let mut b = deal(
            &[print],
            &["cleaver", "unity"],
            json!({"rigPower":{print:1}}),
        );
        mode(&mut b, print, "install");
        b.card("cleaver");
        ready(&mut b, Runner);
        assert!(installed(&b, "cleaver").is_some());
        assert_eq!(b.game.runner.credits, 18);
    }
}

// resourcesRig:49
#[test]
fn the_powered_heap_shuffle_only_recycles_a_selected_card() {
    for yes in [true, false] {
        let mut b = deal(
            &["the_back"],
            &[],
            json!({"runner":{"discard":["clone_chip"]},"rigPower":{"the_back":1}}),
        );
        act(&mut b, "the_back");
        select(&mut b, "clone_chip", yes);
        ready(&mut b, Runner);
        assert_eq!(
            b.game
                .runner
                .deck
                .iter()
                .any(|p| p.id.name() == "clone_chip"),
            yes
        );
    }
}

#[test]
fn heap_return_is_committed_before_the_next_optional_pick() {
    let mut b = deal(
        &["the_back"],
        &[],
        json!({"runner":{"discard":["clone_chip","simulchip"]},"rigPower":{"the_back":1}}),
    );
    act(&mut b, "the_back");
    let first = b
        .game
        .runner
        .discard
        .iter()
        .find(|p| p.id.name() == "clone_chip")
        .unwrap()
        .uid;
    let cursor = b.game.random_index;
    select(&mut b, "clone_chip", true);
    assert_eq!(b.game.runner.deck[0].uid, first);
    assert_eq!(b.game.random_index, cursor);
    assert!(!b.game.actions().contains(&Action::Select(first)));
    select(&mut b, "simulchip", false);
    ready(&mut b, Runner);
    assert!(b.game.random_index > cursor);
    assert!(
        b.game
            .runner
            .discard
            .iter()
            .any(|p| p.id.name() == "simulchip")
    );
    assert_eq!(
        b.game.runner.deck.iter().filter(|p| p.uid == first).count(),
        1
    );
}

// resourcesRig:62
#[test]
fn a_program_trashed_as_payment_can_be_reinstalled_by_the_same_ability() {
    let mut b = deal(&["reclaim"], &["cleaver"], json!({}));
    let p = grip(&b, "cleaver");
    act(&mut b, "reclaim");
    target(&mut b, p);
    target(&mut b, p);
    ready(&mut b, Runner);
    assert_eq!(installed(&b, "cleaver").unwrap().uid, p);
    assert_eq!(b.game.runner.credits, 17);
}

// resourcesRig:72
#[test]
fn playing_the_selected_event_from_the_heap_pays_two_clicks() {
    let mut b = deal(
        &["same_old_thing"],
        &[],
        json!({"runner":{"discard":["sure_gamble","easy_mark"]}}),
    );
    act(&mut b, "same_old_thing");
    b.card("sure_gamble");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 24);
    assert_eq!(b.game.runner.clicks, 2);
}

// resourcesRig:81
#[test]
fn even_an_unsuccessful_search_removes_the_selected_payment() {
    for yes in [true, false] {
        let mut b = with_stack(&["rosetta_2_0", "cleaver", "leech"], &[], "unity");
        act(&mut b, "rosetta_2_0");
        b.card("cleaver");
        select(&mut b, "unity", yes);
        ready(&mut b, Runner);
        assert!(installed(&b, "cleaver").is_none());
        assert_eq!(installed(&b, "unity").is_some(), yes);
    }
}

// resourcesRig:93
#[test]
fn hardware_search_costs_two_clicks_even_if_no_card_is_taken() {
    for yes in [true, false] {
        let mut b = with_stack(&["tyson_observatory"], &[], "cyberfeeder");
        act(&mut b, "tyson_observatory");
        select(&mut b, "cyberfeeder", yes);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.clicks, 2);
        assert_eq!(b.game.runner.hand.len(), 5 + usize::from(yes));
    }
}

// resourcesRig:104
#[test]
fn the_virus_can_be_skipped_held_or_returned_on_the_next_turn() {
    for choice in ["skip", "take", "keep"] {
        let mut b = with_stack(&[], &["asmund_pudlat"], "leech");
        let uid = play(&mut b, "asmund_pudlat");
        select(&mut b, "leech", choice != "skip");
        assert_eq!(
            b.game.hosted.iter().filter(|p| p.host == Some(uid)).count(),
            usize::from(choice != "skip")
        );
        end_runner(&mut b);
        if choice != "skip" {
            select(&mut b, "leech", choice == "take");
        }
        ready(&mut b, Runner);
        assert_eq!(
            b.game.runner.hand.len(),
            if choice == "take" { 5 } else { 4 }
        );
        let zone = if choice == "keep" {
            &b.game.rig
        } else {
            &b.game.runner.discard
        };
        assert!(zone.iter().any(|p| p.uid == uid));
    }
}

// resourcesRig:119
#[test]
fn the_supplier_holds_the_hardware_until_the_optional_discounted_install() {
    for yes in [true, false] {
        let mut b = deal(
            &["the_supplier"],
            &["cyberfeeder", "daily_casts"],
            json!({}),
        );
        act(&mut b, "the_supplier");
        b.card("cyberfeeder");
        end_runner(&mut b);
        select(&mut b, "cyberfeeder", yes);
        ready(&mut b, Runner);
        assert_eq!(installed(&b, "cyberfeeder").is_some(), yes);
        assert_eq!(b.game.runner.credits, 23);
    }
}

// resourcesRig:133
#[test]
fn operating_a_host_keeps_the_first_and_second_programs_distinct() {
    for print in ["paules_cafe", "personal_workshop", "london_library"] {
        let mut b = deal(&[print], &["leech", "cleaver", "unity"], json!({}));
        let library = print == "london_library";
        let workshop = print == "personal_workshop";
        let first = grip(&b, if library { "cleaver" } else { "leech" });
        let second = grip(&b, "unity");
        act(&mut b, print);
        target(&mut b, first);
        assert!(b.game.piece(first).unwrap().host.is_some());
        mode(&mut b, print, if library { "install-grip" } else { "host" });
        if !library {
            target(&mut b, second);
        }
        mode(
            &mut b,
            print,
            if library {
                "return"
            } else if workshop {
                "remove-power"
            } else {
                "install"
            },
        );
        target(&mut b, first);
        ready(&mut b, Runner);
        let zone = if library {
            &b.game.runner.hand
        } else {
            &b.game.rig
        };
        assert!(zone.iter().any(|p| p.uid == first && p.host.is_none()));
        if workshop || library {
            let power = b.game.piece(second).unwrap().power;
            end_runner(&mut b);
            ready(&mut b, Runner);
            if library {
                assert!(b.game.runner.discard.iter().any(|p| p.uid == second));
            } else {
                assert_eq!(b.game.piece(second).unwrap().power, power - 1);
            }
        }
    }
}

fn order_stack(b: &mut Board, reverse: bool) {
    while !b.game.actions().is_empty()
        && b.game
            .actions()
            .iter()
            .all(|a| matches!(a, Action::Select(_)))
    {
        let n = b.game.actions().len();
        b.choose_index(if reverse { n - 1 } else { 0 }, None);
    }
}

// resourcesRig:166
#[test]
fn ordering_the_remaining_programs_also_happens_when_levy_is_declined() {
    for yes in [true, false] {
        let mut b = with_stack(&["levy_advanced_research_lab"], &[], "leech");
        ready(&mut b, Runner);
        let first = b.game.runner.deck[0].uid;
        act(&mut b, "levy_advanced_research_lab");
        select(&mut b, "leech", yes);
        order_stack(&mut b, false);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.hand.len(), 5 + usize::from(yes));
        assert_ne!(b.game.runner.deck[0].uid, first);
    }
}

// resourcesRig:180
#[test]
fn reversing_the_top_five_preserves_their_exact_physical_identities() {
    let mut b = deal(&[], &["rolodex"], json!({}));
    ready(&mut b, Runner);
    let five = |b: &Board| {
        b.game
            .runner
            .deck
            .iter()
            .take(5)
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    };
    let mut expected = five(&b);
    expected.reverse();
    play(&mut b, "rolodex");
    order_stack(&mut b, true);
    ready(&mut b, Runner);
    assert_eq!(five(&b), expected);
}

// resourcesRig:195
#[test]
fn returning_one_card_to_the_stack_preserves_the_total_after_drawing() {
    for (print, n) in [("mr_li", 6), ("blockade_runner", 7), ("the_class_act", 6)] {
        let mut b = deal(&[print], &[], json!({}));
        ready(&mut b, Runner);
        if print == "the_class_act" {
            b.kind("draw");
        } else {
            act(&mut b, print);
        }
        b.card("sure_gamble");
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.hand.len(), n);
        assert_eq!(b.game.runner.deck.len(), 16 - n);
    }
}

// resourcesRig:206
#[test]
fn a_peek_spends_one_counter_even_when_the_top_card_stays() {
    for bottom in [true, false] {
        let mut b = deal(&[], &["angel_arena"], json!({}));
        let top = b.game.runner.deck[0].uid;
        play(&mut b, "angel_arena");
        b.choose(|a| a["amountOffer"]["value"] == 2);
        act(&mut b, "angel_arena");
        answer(&mut b, bottom);
        let stack = &b.game.runner.deck;
        assert_eq!(
            if bottom {
                stack.last().unwrap()
            } else {
                &stack[0]
            }
            .uid,
            top
        );
        assert_eq!(installed(&b, "angel_arena").unwrap().power, 1);
    }
}

// resourcesRig:220
#[test]
fn a_non_virus_trojan_may_return_to_grip_to_fund_the_resource() {
    for yes in [true, false] {
        let mut b = deal(
            &["urban_art_vernissage"],
            &["hush"],
            json!({"servers":[{"id":"rd","ice":["ice_wall"]}]}),
        );
        let uid = play(&mut b, "hush");
        end_runner(&mut b);
        select(&mut b, "hush", yes);
        let zone = if yes {
            &b.game.runner.hand
        } else {
            &b.game.rig
        };
        assert!(zone.iter().any(|p| p.uid == uid));
        assert_eq!(
            installed(&b, "urban_art_vernissage").unwrap().credits,
            if yes { 2 } else { 0 }
        );
    }
}

// resourcesRig:231
#[test]
fn blanking_a_link_only_affects_the_current_turn() {
    let mut b = deal(&["dr_lovegood", "access_to_globalsec"], &[], json!({}));
    let uid = installed(&b, "access_to_globalsec").unwrap().uid;
    target(&mut b, uid);
    assert_eq!(runner::link(&b.game), 0);
    end_runner(&mut b);
    assert_eq!(runner::link(&b.game), 1);
}

// resourcesRig:240
#[test]
fn hosting_the_chosen_identity_increases_memory() {
    let mut b = deal(&[], &["dj_fenris"], json!({}));
    let uid = play(&mut b, "dj_fenris");
    pick(&mut b, Action::Name(id("chaos_theory_wunderkind").unwrap()));
    assert_eq!(runner::max_memory(&b.game), 5);
    assert!(b.game.rig.iter().any(|p| p.uid == uid));
}

// resourcesRig:248
#[test]
fn recovery_consumes_all_three_power_and_returns_the_selected_neutral_card() {
    let mut b = deal(
        &["district_99"],
        &[],
        json!({"rigPower":{"district_99":3},"runner":{"discard":["sure_gamble","dirty_laundry"]}}),
    );
    act(&mut b, "district_99");
    b.card("dirty_laundry");
    assert!(
        b.game
            .runner
            .hand
            .iter()
            .any(|p| p.id.name() == "dirty_laundry")
    );
    assert_eq!(installed(&b, "district_99").unwrap().power, 0);
}

// resourcesRig:257
#[test]
fn the_counter_moves_to_only_the_selected_program_of_two_identical_viruses() {
    let mut b = deal(&["virus_breeding_ground", "leech", "leech"], &[], json!({}));
    run_at(&mut b, "archives");
    act(&mut b, "virus_breeding_ground");
    let to = b.game.rig[2].uid;
    target(&mut b, to);
    assert_eq!(
        b.game.rig.iter().map(|p| p.virus).collect::<Vec<_>>(),
        [0, 1, 2]
    );
}

// resourcesRig:269
#[test]
fn the_corp_only_gets_a_veto_after_the_runner_spends_both_counters() {
    for choice in ["skip", "yes", "no"] {
        let name = "the_nihilist";
        let mut b = deal_as(
            &[name, "solidarity_badge"],
            &["leech"],
            json!({}),
            "sure_gamble",
            "hedge_fund",
            Some("epiphany_analytica_nations_undivided"),
        );
        play(&mut b, "leech");
        end_runner(&mut b);
        answer(&mut b, choice != "skip");
        assert_eq!(
            installed(&b, name).unwrap().virus,
            if choice == "skip" { 2 } else { 0 }
        );
        let size = b.game.corp.deck.len();
        if choice != "skip" {
            answer(&mut b, choice == "yes");
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.hand.len(), if choice == "no" { 6 } else { 4 });
        assert_eq!(b.game.corp.deck.len(), size - usize::from(choice == "yes"));
        // The Corp trashes its own card to veto the draw. Neither observer
        // should count this as a Runner trash or consume its first opportunity.
        assert_eq!(installed(&b, "solidarity_badge").unwrap().power, 0);
        assert_eq!(b.game.corp.identity.power, 0);
        assert!(!b.game.this_turn.trashed_corp);
    }
}

// resourcesRig:285
#[test]
fn turning_up_a_program_installs_it_but_turning_up_an_event_trashes_it() {
    for event in [true, false] {
        let mut b = with_stack(
            &["assimilator", "hunting_grounds"],
            &[],
            if event { "sure_gamble" } else { "cleaver" },
        );
        act(&mut b, "hunting_grounds");
        let card = b.game.rig[1].uid;
        act(&mut b, "assimilator");
        target(&mut b, card);
        let zone = if event {
            &b.game.runner.discard
        } else {
            &b.game.rig
        };
        assert!(zone.iter().any(|p| p.uid == card));
        assert_eq!(b.game.rig.iter().filter(|p| !p.faceup).count(), 2);
    }
}

// resourcesRig:297
#[test]
fn two_virus_copies_can_split_the_payment_before_the_corp_declines() {
    let mut b = deal(&["the_nihilist"], &["leech"], json!({}));
    let leech = play(&mut b, "leech");
    run_at(&mut b, "archives");
    end_runner(&mut b);
    answer(&mut b, true);
    target(&mut b, leech);
    answer(&mut b, false);
    assert_eq!(installed(&b, "the_nihilist").unwrap().virus, 1);
    assert_eq!(b.game.piece(leech).unwrap().virus, 0);
    assert_eq!(b.game.runner.hand.len(), 6);
}

// resourcesRig:310
#[test]
fn the_second_hosted_program_installs_and_the_rest_are_trashed() {
    let mut b = with_stack(&[], &["street_peddler"], "cleaver");
    let uid = play(&mut b, "street_peddler");
    ready(&mut b, Runner);
    let card = b
        .game
        .hosted
        .iter()
        .filter(|p| p.host == Some(uid))
        .nth(1)
        .unwrap()
        .uid;
    act(&mut b, "street_peddler");
    target(&mut b, card);
    ready(&mut b, Runner);
    assert!(b.game.rig.iter().any(|p| p.uid == card));
    assert_eq!(b.game.runner.credits, 18);
    assert_eq!(b.game.runner.discard.len(), 3);
}

// resourcesRig:323
#[test]
fn the_installation_turn_draw_resolves_at_the_end_of_the_turn() {
    let mut b = deal(&[], &["the_class_act"], json!({}));
    play(&mut b, "the_class_act");
    b.game.runner_state.this_turn.mark = Some("archives".into());
    end_runner(&mut b);
    until(&mut b, |b| b.offers().iter().any(|a| a["kind"] == "select"));
    let mut b = b.reopen();
    assert_eq!(
        b.game.runner_state.this_turn.mark.as_deref(),
        Some("archives")
    );
    b.card("sure_gamble");
    ready(&mut b, Corp);
    assert!(b.game.runner_state.this_turn.mark.is_none());
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.hand.len(), 8);
}

// resourcesRig:332
#[test]
fn a_charged_resource_and_the_writer_cash_out_independently_after_the_breaker_bonus() {
    let mut b = deal(
        &[
            "environmental_testing",
            "technical_writer",
            "cybertrooper_talut",
            "stoneship_chart_room",
        ],
        &["cleaver"],
        json!({"rigPower":{"environmental_testing":2}}),
    );
    play(&mut b, "cleaver");
    ready(&mut b, Runner);
    assert_eq!(
        strength(&b, "cleaver"),
        id("cleaver").unwrap().card().strength.unwrap() + 2
    );
    assert_eq!(installed(&b, "environmental_testing").unwrap().power, 3);
    mode(&mut b, "stoneship_chart_room", "charge");
    act(&mut b, "technical_writer");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 27);
    assert!(installed(&b, "environmental_testing").is_none());
}

// resourcesRig:349
#[test]
fn installing_a_virus_sabotages_the_top_card_and_taxes_the_next_purge() {
    let mut b = deal(&["avgustina_ivanovskaya", "fester"], &["leech"], json!({}));
    ready(&mut b, Runner);
    let top = b.game.corp.deck[0].uid;
    let leech = play(&mut b, "leech");
    b.decline();
    run_at(&mut b, "archives");
    end_runner(&mut b);
    ready(&mut b, Corp);
    assert!(b.game.corp.discard.iter().any(|p| p.uid == top));
    assert_eq!(b.game.piece(leech).unwrap().virus, 1);
    let bank = b.game.corp.credits;
    b.kind("purge");
    assert_eq!(b.game.corp.credits, bank - 2);
    assert_eq!(b.game.piece(leech).unwrap().virus, 0);
}

// resourcesRig:366
#[test]
fn the_market_can_fund_two_hosted_connections_or_expire_before_the_second() {
    for spend in [true, false] {
        let mut b = deal(
            &["off_campus_apartment"],
            &["open_market", "professional_contacts", "film_critic"],
            json!({"runner":{"credits":2}}),
        );
        let market = play(&mut b, "open_market");
        let apt = installed(&b, "off_campus_apartment").unwrap().uid;
        let host = |b: &mut Board, print: &str| {
            let uid = play(b, print);
            if b.game.piece(uid).unwrap().host.is_none() {
                target(b, apt);
            }
            ready(b, Runner);
            assert_eq!(b.game.piece(uid).unwrap().host, Some(apt));
        };
        host(&mut b, "professional_contacts");
        assert_eq!(b.game.runner.hand.len(), 4);
        assert_eq!(b.game.piece(market).unwrap().credits, 1);
        if spend {
            host(&mut b, "film_critic");
            assert_eq!(b.game.runner.credits, 0);
            assert_eq!(b.game.runner.hand.len(), 4);
        } else {
            end_runner(&mut b);
            ready(&mut b, Runner);
            assert_eq!(b.game.runner.credits, 3);
        }
        assert!(b.game.runner.discard.iter().any(|p| p.uid == market));
    }
}

#[test]
fn a_sole_host_or_project_uses_the_same_legal_target_on_both_timing_settings() {
    for (name, workshop) in [("personal_workshop", true), ("london_library", false)] {
        let mut b = deal(&[name], &["unity"], json!({}));
        let uid = grip(&b, "unity");
        if workshop {
            ready(&mut b, Runner);
            let mut manual = b.reopen();
            manual.game.manual_windows[Runner as usize] = true;
            act(&mut manual, name);
            assert_eq!(manual.game.legal_actions(), [Action::Select(uid)]);
            let mut manual = manual.reopen();
            target(&mut manual, uid);
            act(&mut b, name);
            let host = installed(&b, name).unwrap().uid;
            for resolved in [&b, &manual] {
                assert!(
                    resolved
                        .game
                        .hosted
                        .iter()
                        .any(|p| p.uid == uid && p.host == Some(host))
                );
            }
        }
        ready(&mut b, Runner);
        let mut explicit = b.reopen();
        explicit.game.manual_windows[Runner as usize] = true;
        if workshop {
            for board in [&mut b, &mut explicit] {
                end_runner(board);
                until(board, |b| {
                    b.game.side == Runner
                        && matches!(b.game.phase, crate::Phase::Action | crate::Phase::Choice)
                });
            }
        } else {
            act(&mut b, name);
            act(&mut explicit, name);
        }
        let actions = explicit.game.actions();
        assert_eq!(actions, [crate::Action::Select(uid)]);
        assert_eq!(explicit.game.automation().selection(&actions), None);
        let mut smart = explicit.reopen();
        smart.game.manual_windows[Runner as usize] = false;
        assert_eq!(actions, smart.game.actions());
        assert_eq!(smart.game.automation().selection(&actions), Some(0));
        explicit.game.manual_windows[Runner as usize] = false;
        target(&mut explicit, uid);
        ready(&mut explicit, Runner);
        ready(&mut b, Runner);
        assert_eq!(b.game.actions(), explicit.game.actions());
        assert_eq!(b.game.runner.credits, explicit.game.runner.credits);
        let card = b.game.piece(uid).unwrap();
        let other = explicit.game.piece(uid).unwrap();
        assert_eq!((card.power, card.host), (other.power, other.host));
    }
}

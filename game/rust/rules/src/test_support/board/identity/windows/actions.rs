use super::*;

#[test]
fn resolving_an_operation_offers_the_top_card_to_zwicky_or_nuvem() {
    for (print, nuvem) in [
        ("the_zwicky_group_invisible_hands", false),
        ("nuvem_sa_law_of_the_land", true),
    ] {
        for accept in [true, false] {
            let mut b = table();
            identity(&mut b, print);
            let op = hand(&mut b, "hedge_fund");
            start(&mut b, Corp);
            let next = b.game.corp.deck[0].uid;
            choose(&mut b, op);
            boolean(&mut b, accept);
            let corp = &b.game.corp;
            assert!(has(
                if !accept {
                    &corp.deck
                } else if nuvem {
                    &corp.discard
                } else {
                    &corp.hand
                },
                next
            ));
            assert_eq!(corp.credits, if nuvem && accept { 11 } else { 9 });
        }
    }
}

#[test]
fn remote_install_reactions_keep_their_face_and_destination_constraints() {
    for print in [
        "bangun_when_disaster_strikes",
        "a_teia_ip_recovery",
        "asa_group_security_through_vigilance",
    ] {
        for accept in [false, true] {
            let mut b = table();
            identity(&mut b, print);
            let office = hand(&mut b, "offworld_office");
            let wall = hand(&mut b, "ice_wall");
            start(&mut b, Corp);
            choose(&mut b, office);
            if print.starts_with("bangun") {
                boolean(&mut b, accept);
                assert_eq!(b.game.piece(office).unwrap().faceup, accept);
            } else {
                optional(&mut b, wall, accept);
                if accept {
                    assert_eq!(site(&b, office) == site(&b, wall), print.starts_with("asa"));
                } else {
                    assert!(has(&b.game.corp.hand, wall));
                }
            }
        }
    }
}

#[test]
fn exposing_an_install_requires_consent_then_a_chance_to_pay() {
    for (request, pay) in [(true, false), (true, true), (false, false)] {
        let mut b = table();
        let source = identity(&mut b, "419_amoral_scammer");
        let wall = hand(&mut b, "ice_wall");
        start(&mut b, Corp);
        let handle = b.game.uid(wall);
        b.choose(|row| row["card"] == handle && row["server"] == "hq" && row["kind"] == "play");
        assert_eq!(b.game.side, Runner);
        boolean(&mut b, request);
        if request {
            assert_eq!(b.game.side, Corp);
            assert_eq!(b.game.prompt.as_ref().unwrap().source, source);
            boolean(&mut b, pay);
        }
        assert_eq!(b.game.phase, Phase::Action);
        assert_eq!(
            revealed(&b).contains(&id("ice_wall").unwrap()),
            request && !pay
        );
        assert_eq!(b.game.piece(wall).unwrap().runner_seen, request && !pay);
        assert_eq!(b.game.corp.credits, if pay { 4 } else { 5 });
    }
}

#[test]
fn hayley_can_buy_the_second_copy_without_an_extra_click() {
    for accept in [true, false] {
        let mut b = table();
        identity(&mut b, "hayley_kaplan_universal_scholar");
        let first = hand(&mut b, "akamatsu_mem_chip");
        let second = hand(&mut b, "akamatsu_mem_chip");
        start(&mut b, Runner);
        choose(&mut b, first);
        optional(&mut b, second, accept);
        assert!(has(
            if accept {
                &b.game.rig
            } else {
                &b.game.runner.hand
            },
            second
        ));
        assert_eq!(b.game.runner.credits, if accept { 3 } else { 4 });
        assert_eq!(b.game.runner.clicks, 3);
    }
}

#[test]
fn topan_discounts_a_breaker_and_deals_damage() {
    let mut b = table();
    let target = hand(&mut b, "cleaver");
    let me = identity(&mut b, "topan_ormas_leader");
    start(&mut b, Runner);
    let before = b.game.runner.hand.len();
    choose(&mut b, me);
    choose(&mut b, target);
    assert!(has(&b.game.rig, target));
    assert_eq!(b.game.runner.credits, 7 - cost("cleaver"));
    assert_eq!(b.game.runner.hand.len(), before - 2);
}

#[test]
fn hyoubu_wont_disclose_a_different_zone_if_a_reveal_choice_is_stale() {
    use trace7_cards::orders::modes::ModeId::{Grip, Stack};
    for remaining in [Some(Grip), Some(Stack), None] {
        let mut b = table();
        let me = identity(&mut b, "hyoubu_institute_absolute_clarity");
        start(&mut b, Corp);
        let r = &mut b.game.runner;
        if remaining != Some(Grip) {
            r.discard.append(&mut r.hand)
        }
        if remaining != Some(Stack) {
            r.discard.append(&mut r.deck)
        }
        let Some(pile) = remaining else {
            assert!(
                !b.game
                    .actions()
                    .iter()
                    .any(|a| matches!(a, Action::Ability{uid,..} if *uid==me))
            );
            continue;
        };
        choose(&mut b, me);
        let mut b = b.reopen();
        let stale = if pile == Grip { Stack } else { Grip };
        let before = b.game.random_index;
        let action = Action::CorpChoice(Choice::Mode(pile));
        assert_eq!(b.game.actions().as_slice(), std::slice::from_ref(&action));
        assert!(
            b.game
                .apply(Action::CorpChoice(Choice::Mode(stale)))
                .is_err()
        );
        assert_eq!(b.game.random_index, before);
        assert!(revealed(&b).is_empty());
        exact(&mut b, action);
        assert_eq!(revealed(&b).len(), 1);
        assert_eq!(b.game.corp.credits, 6);
    }
}

#[test]
fn kabonesa_can_miss_then_rent_and_remove_two_different_breakers() {
    let mut b = table();
    let me = identity(&mut b, "kabonesa_wu_netspace_thrillseeker");
    let first = top(&mut b, "cleaver");
    let second = top(&mut b, "unity");
    b.game.runner.credits = 10;
    start(&mut b, Runner);
    for pick in [None, Some(first), Some(second)] {
        choose(&mut b, me);
        if let Some(uid) = pick {
            choose(&mut b, uid)
        } else {
            decline(&mut b)
        }
    }
    assert_eq!(b.game.runner.credits, 12 - cost("cleaver") - cost("unity"));
    through(&mut b, |b| pending(b) && offered(b, second));
    choose(&mut b, second);
    // An explicit confirmation of the sole remaining removal is inert.
    if pending(&b) {
        assert_eq!(b.game.actions(), [Action::Select(first)]);
        choose(&mut b, first);
    }
    assert!(has(&b.game.runner.removed, first));
    assert!(has(&b.game.runner.removed, second));
}

#[test]
fn saraswati_advances_at_a_new_or_an_existing_remote() {
    for existing in [false, true] {
        let mut b = table();
        let wall = install(&mut b, "ice_wall", "new");
        let me = identity(&mut b, "saraswati_mnemonics_endless_exploration");
        let office = hand(&mut b, "offworld_office");
        start(&mut b, Corp);
        choose(&mut b, me);
        choose(&mut b, office);
        let server = if existing { site(&b, wall) } else { "new" }.to_owned();
        destination(&mut b, &server);
        assert_eq!(site(&b, office) == site(&b, wall), existing);
        assert_eq!(b.game.piece(office).unwrap().advancement, 1);
        assert_eq!(b.game.corp.credits, 4);
    }
}

#[test]
fn synapse_gains_credits_and_removes_the_tag_even_without_installing() {
    for take in [true, false] {
        let mut b = table();
        let me = identity(&mut b, "synapse_global_faster_than_thought");
        let wall = hand(&mut b, "ice_wall");
        b.game.runner.tags = 1;
        start(&mut b, Corp);
        choose(&mut b, me);
        optional(&mut b, wall, take);
        if take {
            destination(&mut b, "hq");
        }
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.corp.clicks, 2);
        assert_eq!(b.game.corp.credits, 7);
        assert_eq!(
            b.game
                .servers
                .iter()
                .any(|s| s.id == "hq" && has(&s.ice, wall)),
            take
        );
    }
}

#[test]
fn the_active_corp_chooses_its_tag_reward_before_the_runner_installs() {
    for gain in [true, false] {
        let mut b = table();
        identity(&mut b, "nbn_reality_plus");
        identity(&mut b, "sebastiao_souza_pessoa_activist_organizer");
        let resource = hand(&mut b, "kati_jones");
        let op = hand(&mut b, "sea_source");
        b.game.this_turn.successful.push("hq".into());
        start(&mut b, Corp);
        choose(&mut b, op);
        exact(&mut b, Action::Bid(0));
        exact(&mut b, Action::Bid(0));
        let count = b.game.corp.hand.len();
        let bank = b.game.corp.credits;
        assert_eq!(b.game.side, Corp);
        boolean(&mut b, gain);
        assert_eq!(b.game.side, Runner);
        optional(&mut b, resource, gain);
        assert_eq!(b.game.corp.hand.len(), count + if gain { 0 } else { 2 });
        assert_eq!(b.game.corp.credits, bank + if gain { 2 } else { 0 });
        assert_eq!(b.game.runner.tags, 1);
        assert!(has(
            if gain {
                &b.game.rig
            } else {
                &b.game.runner.hand
            },
            resource
        ));
    }
}

#[test]
fn ob_distinguishes_passing_searching_installing_and_paying_additional_rez_costs() {
    for pick in ["pass", "decline", "install", "rez"] {
        let mut b = table();
        let old = live(&mut b, "ansel_1_0", "rd");
        let next = top(&mut b, "piranhas");
        top(&mut b, "hedge_fund");
        identity(&mut b, "ob_superheavy_logistics_extract_export_excel");
        let op = hand(&mut b, "liquidation");
        start(&mut b, Corp);
        choose(&mut b, op);
        choose(&mut b, old);
        assert!(has(&b.game.corp.discard, old));
        boolean(&mut b, pick != "pass");
        if pick != "pass" {
            assert!(offered(&b, next));
        }
        let install = matches!(pick, "install" | "rez");
        if pick == "decline" {
            decline(&mut b);
        }
        if install {
            choose(&mut b, next);
            destination(&mut b, "hq");
            boolean(&mut b, pick == "rez");
            assert_eq!(site(&b, next), "hq");
        } else {
            assert!(has(&b.game.corp.deck, next));
        }
        assert_eq!(b.game.piece(next).unwrap().rezzed, pick == "rez");
        assert_eq!(b.game.bad_pub, u8::from(pick == "rez"));
        assert_eq!(b.game.corp.credits, 7);
    }
}

#[test]
fn hyoubu_reveals_exactly_one_print_from_the_chosen_zone() {
    use trace7_cards::orders::modes::ModeId::{Grip, Stack};
    for pile in [Grip, Stack] {
        let mut b = table();
        let me = identity(&mut b, "hyoubu_institute_absolute_clarity");
        start(&mut b, Corp);
        let pool = if pile == Grip {
            &b.game.runner.hand[..]
        } else {
            &b.game.runner.deck[..1]
        };
        let expected = pool.iter().map(|p| p.id).collect::<Vec<_>>();
        choose(&mut b, me);
        let mut b = b.reopen();
        assert_eq!(
            b.game.actions(),
            [Grip, Stack].map(|pile| Action::CorpChoice(Choice::Mode(pile)))
        );
        exact(&mut b, Action::CorpChoice(Choice::Mode(pile)));
        assert_eq!(b.game.corp.credits, 6);
        let ids = revealed(&b);
        assert_eq!(ids.len(), 1);
        assert!(expected.contains(&ids[0]));
        for seat in [crate::Side::Corp, crate::Side::Runner] {
            let prefix = b.game.runner_state.stack.for_seat(seat);
            if pile == Grip {
                assert!(prefix.top.is_empty());
            } else {
                assert_eq!(prefix.top, [ids[0]]);
            }
        }
    }
}

#[test]
fn mirrormorphs_bonus_action_excludes_earlier_actions() {
    for (pick, credits) in [
        (Choice::Gain(1), 7),
        (Choice::Different, 5),
        (Choice::Decline, 6),
    ] {
        let mut b = deal("rules", "mirrormorph_endless_iteration", "starter");
        let me = b.game.corp.identity.uid;
        let office = hand(&mut b, "offworld_office");
        start(&mut b, Corp);
        exact(&mut b, Action::Credit);
        exact(&mut b, Action::Draw);
        choose(&mut b, office);
        assert_eq!(b.game.prompt.as_ref().unwrap().source, me);
        let advance = pick == Choice::Different;
        exact(&mut b, Action::CorpChoice(pick));
        if advance {
            let menu = b.game.actions();
            assert!(menu.contains(&Action::Advance(office)));
            assert!(!menu.contains(&Action::Credit) && !menu.contains(&Action::Draw));
            exact(&mut b, Action::Advance(office));
        }
        assert_eq!(b.game.corp.credits, credits);
        assert_eq!(
            b.game.piece(office).unwrap().advancement,
            i16::from(advance)
        );
    }
}

#[test]
fn corp_identity_bonuses_follow_the_qualifying_action() {
    for print in [
        "haas_bioroid_engineering_the_future",
        "near_earth_hub_broadcast_center",
        "weyland_consortium_built_to_last",
        "weyland_consortium_building_a_better_world",
    ] {
        let mut b = table();
        let office = hand(&mut b, "offworld_office");
        let op = hand(&mut b, "hedge_fund");
        identity(&mut b, print);
        start(&mut b, Corp);
        let count = b.game.corp.hand.len();
        if print.ends_with("_world") {
            choose(&mut b, op);
            assert_eq!(b.game.corp.credits, 10);
        } else {
            choose(&mut b, office);
            if print.ends_with("_last") {
                exact(&mut b, Action::Advance(office));
            }
            let near = print.starts_with("near");
            assert_eq!(b.game.corp.credits, if near { 5 } else { 6 });
            assert_eq!(b.game.corp.hand.len(), if near { count } else { count - 1 });
        }
    }
}

#[test]
fn palana_gets_one_credit_for_vics_two_draws() {
    let mut b = table();
    identity(&mut b, "palana_foods_sustainable_growth");
    let me = identity(&mut b, "virtual_intelligence_p_i_you_can_call_me_vic");
    b.game.runner.tags = 1;
    start(&mut b, Runner);
    choose(&mut b, me);
    exact(&mut b, Action::Draw);
    assert_eq!(b.game.runner.tags, 0);
    assert_eq!(b.game.runner.hand.len(), 7);
    assert_eq!(b.game.corp.credits, 6);
    assert_eq!(b.game.runner.credits, 4);
}

fn saw_top(b: &Board) -> bool {
    let expected = id("hedge_fund").unwrap();
    b.game.activity().events.iter().any(|e| {
        matches!(&e.fact, Occurrence::Look { side: Runner, deck: Corp, ids, .. } if ids.contains(&expected))
    })
}

#[test]
fn hardware_and_heap_install_reactions_observe_both_parts_of_clone_chip() {
    for print in [
        "az_mccaffrey_mechanical_prodigy",
        "hiram_0mission_svensson_shadow_of_the_past",
        "armand_geist_walker_tech_lord",
        "exile_streethawk",
        "noise_hacker_extraordinaire",
    ] {
        let mut b = table();
        let chip = hand(&mut b, "clone_chip");
        let leech = discard(&mut b, "leech");
        let next = top(&mut b, "hedge_fund");
        identity(&mut b, print);
        start(&mut b, Runner);
        choose(&mut b, chip);
        assert_eq!(
            b.game.runner.credits,
            5 - cost("clone_chip") + i16::from(print.starts_with("az"))
        );
        if print.starts_with("hiram") {
            assert!(saw_top(&b));
        }
        let grip = b.game.runner.hand.len();
        choose(&mut b, chip);
        let mut looked = saw_top(&b);
        if !has(&b.game.rig, leech) {
            choose(&mut b, leech);
            looked |= saw_top(&b);
        }
        assert!(has(&b.game.runner.discard, chip));
        assert!(has(&b.game.rig, leech));
        if print.starts_with("hiram") {
            assert!(looked);
        }
        if print.starts_with("noise") {
            assert!(has(&b.game.corp.discard, next));
        }
        if print.starts_with("exile") || print.starts_with("armand") {
            assert_eq!(b.game.runner.hand.len(), grip + 1);
        }
    }
}

#[test]
fn expending_tree_line_rewards_nuvem_or_au_co() {
    for print in [
        "nuvem_sa_law_of_the_land",
        "au_co_the_gold_standard_in_clones",
    ] {
        let mut b = table();
        let wall = install(&mut b, "ice_wall", "rd");
        identity(&mut b, print);
        let tree = hand(&mut b, "tree_line");
        start(&mut b, Corp);
        let next = b.game.corp.deck[0].uid;
        let handle = b.game.uid(tree);
        b.choose(|a| a["card"] == handle && a["kind"] == "expend");
        if b.game.actions() == [Action::Select(wall)] {
            choose(&mut b, wall);
        }
        if print.starts_with("nuvem") {
            boolean(&mut b, true);
            assert!(has(&b.game.corp.discard, next));
            assert_eq!(b.game.corp.credits, 6);
        } else {
            assert_eq!(b.game.corp.identity.power, 1);
        }
        assert_eq!(b.game.piece(wall).unwrap().advancement, 3);
        assert!(has(&b.game.corp.discard, tree));
    }
}

#[test]
fn ken_and_azmari_both_receive_the_run_event_reward() {
    let mut b = table();
    identity(&mut b, "azmari_edtech_shaping_the_future");
    identity(&mut b, "ken_express_tenma_disappeared_clone");
    let event = hand(&mut b, "inside_job");
    through(&mut b, pending);
    exact(&mut b, Action::CorpChoice(Choice::Type(Kind::Event)));
    turn(&mut b, Runner);
    let bank = b.game.corp.credits;
    choose(&mut b, event);
    assert_eq!(b.game.runner.credits, 6 - cost("inside_job"));
    assert_eq!(b.game.corp.credits, bank + 2);
}

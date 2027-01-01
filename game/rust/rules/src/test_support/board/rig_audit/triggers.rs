use super::*;

fn ending(b: &mut Board) {
    runner::turn_end(&mut b.game).unwrap();
    settle(b);
}

fn action_end(b: &mut Board) {
    runner::notify(&mut b.game, Event::RunnerActionPhaseEnded).unwrap();
    settle(b);
}

fn score(b: &mut Board) {
    let agenda = scored(b, "azef_protocol", Corp);
    runner::notify_on(&mut b.game, Event::Scored, Some(agenda)).unwrap();
    settle(b);
}

fn corp_action(b: &mut Board) {
    let g = &mut b.game;
    g.side = Corp;
    g.active = Corp;
    g.phase = Phase::Response;
    g.passed = true;
    g.combine().unwrap();
}

// auditRigChoices:75
#[test]
fn refusing_the_turn_start_offer_preserves_both_piles_the_rig_and_clicks() {
    for name in [
        "aesops_pawnshop",
        "amelia_earhart",
        "bloo_moose",
        "globalsec_security_clearance",
        "jackpot",
        "jak_sinclair",
        "joshua_b",
        "motivation",
        "qianju_pt",
        "solidarity_badge",
        "the_nihilist",
        "tsakhia_bankhar_gantulga",
        "chop_bot_3000",
        "alarm_clock",
        "friday_chip",
        "urban_art_vernissage",
    ] {
        let mut b = table();
        let imp = rig(&mut b, "imp");
        let heap = discard(&mut b, "sure_gamble");
        let card = top(&mut b, "tread_lightly");
        if name == "globalsec_security_clearance" {
            rig(&mut b, "access_to_globalsec");
        }
        if name == "urban_art_vernissage" {
            let wall = live(&mut b, "ice_wall", "rd");
            let hush = hand(&mut b, "hush");
            begin_install(&mut b, hush);
            take(&mut b, wall);
            finish(&mut b);
        }
        let p = rig(&mut b, name);
        match name {
            "amelia_earhart" | "solidarity_badge" => edit(&mut b, p).power = 3,
            "friday_chip" => edit(&mut b, p).virus = 1,
            _ => {}
        }
        let before = counters(&b, p);
        start(&mut b);
        if b.game
            .actions()
            .contains(&Action::Runner(Pick::Assign(None)))
        {
            assign(&mut b, None);
        } else {
            order_listeners(&mut b);
            assert!(chooser(&b).is_some(), "{name}: {:?}", b.game.actions());
            decline(&mut b);
        }
        finish(&mut b);
        assert_eq!(
            (
                b.game.runner.credits,
                b.game.corp.credits,
                b.game.runner.clicks
            ),
            (30, 30, 4),
            "{name}"
        );
        assert!(b.game.this_turn.ran.is_empty());
        assert_eq!(b.game.runner.deck[0].uid, card);
        assert!(installed(&b, p) && installed(&b, imp));
        assert!(has(&b.game.runner.discard, heap));
        assert_eq!(counters(&b, p), before, "{name}");
        assert_eq!(piece(&b, imp).virus, 2);
        if name == "qianju_pt" {
            b.game.tag(1).unwrap();
            settle(&mut b);
            assert_eq!(b.game.runner.tags, 1);
        }
        if name == "joshua_b" {
            ending(&mut b);
            assert_eq!(b.game.runner.tags, 0);
        }
    }
}

// auditRigChoices:114
#[test]
fn companions_may_be_trashed_even_with_resources_for_the_upkeep() {
    for name in ["trickster_taka", "fencer_fueno", "mystic_maemi"] {
        let mut b = table();
        let p = rig(&mut b, name);
        let held = hand(&mut b, "sure_gamble");
        edit(&mut b, p).credits = 3;
        ending(&mut b);
        decline(&mut b);
        finish(&mut b);
        assert!(has(&b.game.runner.discard, p) && has(&b.game.runner.hand, held));
        assert_eq!((b.game.runner.tags, b.game.runner.credits), (0, 30));
    }
}

// auditRigChoices:128
#[test]
fn removing_a_tag_instead_of_drawing_trashes_only_the_selected_sacrifice() {
    for chop in [true, false] {
        let mut b = table();
        rig(
            &mut b,
            if chop {
                "chop_bot_3000"
            } else {
                "underdome_irregulars"
            },
        );
        let sacrifice = rig(&mut b, "corroder");
        let drawn = top(&mut b, "sure_gamble");
        b.game.runner.tags = 2;
        live(&mut b, "ice_wall", "rd");
        if chop {
            start(&mut b);
            take(&mut b, sacrifice);
        } else {
            action_end(&mut b);
        }
        exact(
            &mut b,
            Action::Runner(Pick::Mode(crate::runner::Mode::RemoveTags)),
        );
        finish(&mut b);
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(b.game.runner.deck[0].uid, drawn);
        assert_eq!(has(&b.game.runner.discard, sacrifice), chop);
        assert_eq!(installed(&b, sacrifice), !chop);
    }
}

// auditRigChoices:142
#[test]
fn valentina_may_take_cash_while_tagged() {
    let mut b = table();
    b.game.runner.points = 3;
    b.game.runner.tags = 1;
    let p = hand(&mut b, "valentina_ferreira_carvalho");
    begin_install(&mut b, p);
    exact(
        &mut b,
        Action::Runner(Pick::Mode(crate::runner::Mode::Gain)),
    );
    finish(&mut b);
    assert_eq!((b.game.runner.credits, b.game.runner.tags), (32, 1));
}

// auditRigChoices:225
#[test]
fn refusing_an_install_trigger_preserves_copies_and_virus_counters() {
    for name in [
        "lilypad",
        "cookbook",
        "bazaar",
        "lago_paranoa_shelter",
        "replicator",
        "bling",
    ] {
        let mut b = table();
        rig(&mut b, name);
        let held = hand(&mut b, "akamatsu_mem_chip");
        let next = top(&mut b, "akamatsu_mem_chip");
        let card = match name {
            "lago_paranoa_shelter" => "pad_campaign",
            "bazaar" | "replicator" => "akamatsu_mem_chip",
            _ => "imp",
        };
        let target = if card == "pad_campaign" {
            install(&mut b, card, "new")
        } else {
            let uid = hand(&mut b, card);
            begin_install(&mut b, uid);
            uid
        };
        order_listeners(&mut b);
        assert!(chooser(&b).is_some(), "{name}: {:?}", b.game.actions());
        decline(&mut b);
        finish(&mut b);
        assert!(installed(&b, target));
        assert!(has(&b.game.runner.hand, held));
        assert_eq!(b.game.runner.deck[0].uid, next);
        assert_eq!(b.game.runner.credits, 30);
        if card == "imp" {
            assert_eq!(piece(&b, target).virus, 2);
        }
    }
}

// auditRigChoices:243
#[test]
fn declining_agenda_reactions_preserves_the_steal_and_any_mandatory_income() {
    for name in [
        "daeg_first_net_cat",
        "pantograph",
        "turntable",
        "jackpot",
        "film_critic",
    ] {
        let mut b = table();
        let p = rig(&mut b, name);
        let corp = scored(&mut b, "hostile_takeover", Corp);
        let offered = hand(&mut b, "akamatsu_mem_chip");
        let hotel = rig(&mut b, "earthrise_hotel");
        let stolen = hand(&mut b, "project_atlas");
        if name == "jackpot" {
            edit(&mut b, p).credits = 2;
        }
        b.run("hq");
        through(&mut b, |b| {
            chooser(b).is_some() && b.game.phase != Phase::Action
        });
        decline(&mut b);
        finish(&mut b);
        assert!(installed(&b, p));
        assert!(has(&b.game.runner.scored, stolen), "{name}");
        assert!(has(&b.game.corp.scored, corp));
        assert!(has(&b.game.runner.hand, offered));
        assert_eq!(piece(&b, hotel).power, 3);
        assert_eq!(
            b.game.runner.credits,
            if name == "pantograph" { 31 } else { 30 }
        );
        if name == "jackpot" {
            assert_eq!(piece(&b, p).credits, 2);
        }
    }
}

// auditRigChoices:264
#[test]
fn declining_a_trash_trigger_leaves_counters_empty_after_paying() {
    for name in ["district_99", "mache", "friday_chip"] {
        let mut b = table();
        let p = rig(&mut b, name);
        if name == "district_99" {
            let target = hand(&mut b, "corroder");
            b.game.trash_by(Runner, target).unwrap();
            settle(&mut b);
            assert!(has(&b.game.runner.discard, target));
        } else {
            let target = install(&mut b, "pad_campaign", "new");
            b.present();
            b.run("remote1");
            let trash = Action::Encounter(run::Choice::Trash(4));
            through(&mut b, |b| b.game.actions().contains(&trash));
            exact(&mut b, trash);
            assert!(has(&b.game.corp.discard, target));
            assert_eq!(b.game.runner.credits, 26);
        }
        decline(&mut b);
        finish(&mut b);
        assert_eq!((piece(&b, p).virus, piece(&b, p).power), (0, 0));
    }
}

// auditRigChoices:283
#[test]
fn turn_end_can_leave_the_heap_and_rig_alone_after_three_successes() {
    for name in ["supercorridor", "jeitinho", "crowdfunding"] {
        let mut b = table();
        let heap = name == "crowdfunding";
        let p = if heap {
            discard(&mut b, name)
        } else {
            rig(&mut b, name)
        };
        for site in ["hq", "rd", "archives"] {
            b.game.this_turn.successful.push(site.into());
        }
        ending(&mut b);
        order_listeners(&mut b);
        assert!(chooser(&b).is_some(), "{name}: {:?}", b.game.actions());
        decline(&mut b);
        finish(&mut b);
        assert_eq!((b.game.runner.credits, b.game.runner.points), (30, 0));
        assert_eq!(installed(&b, p), !heap);
        assert_eq!(has(&b.game.runner.discard, p), heap);
    }
}

// auditRigChoices:297
#[test]
fn declining_after_tag_removal_does_not_spend_counters_or_install() {
    for name in ["amanuensis", "thunder_art_gallery"] {
        let mut b = table();
        let p = rig(&mut b, name);
        let held = hand(&mut b, "corroder");
        b.game.runner.tags = 1;
        if name == "amanuensis" {
            edit(&mut b, p).power = 1;
        }
        b.game.remove_tags_by(Runner, 1).unwrap();
        settle(&mut b);
        decline(&mut b);
        finish(&mut b);
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.runner.credits, 30);
        assert_eq!(b.game.runner.hand.len(), 1);
        assert!(has(&b.game.runner.hand, held));
        if name == "amanuensis" {
            assert_eq!(piece(&b, p).power, 1);
        }
    }
}

// auditRigAlternatives:13
#[test]
fn refusing_acacia_allows_the_purge_but_keeps_the_hardware() {
    let mut b = table();
    let p = rig(&mut b, "acacia");
    let imp = rig(&mut b, "imp");
    b.game.purge_for(0).unwrap();
    settle(&mut b);
    decline(&mut b);
    finish(&mut b);
    assert!(installed(&b, p));
    assert_eq!(piece(&b, imp).virus, 0);
    assert_eq!(b.game.runner.credits, 30);
}

// auditRigAlternatives:34
#[test]
fn blackguard_can_decline_or_forfeit_the_agenda_to_rez_archer() {
    for pay in [false, true] {
        let mut b = table();
        rig(&mut b, "blackguard");
        let agenda = scored(&mut b, "hostile_takeover", Corp);
        let ice = install(&mut b, "archer", "hq");
        b.game.expose(ice).unwrap();
        settle(&mut b);
        if pay {
            if offered(&b, agenda).is_some() {
                take(&mut b, agenda);
            } else {
                yes(&mut b);
            }
        } else {
            decline(&mut b);
        }
        finish(&mut b);
        assert_eq!(piece(&b, ice).rezzed, pay);
        assert_eq!(has(&b.game.corp.scored, agenda), !pay);
        assert_eq!(b.game.corp.credits, if pay { 26 } else { 30 });
    }
}

// auditRigAlternatives:47
#[test]
fn declining_zamba_income_still_exposes_the_wall() {
    let mut b = table();
    rig(&mut b, "zamba");
    let wall = install(&mut b, "ice_wall", "rd");
    b.game.expose(wall).unwrap();
    settle(&mut b);
    decline(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 30);
    assert!(piece(&b, wall).runner_seen);
}

// auditRigAlternatives:57
#[test]
fn zero_counters_trash_arena_immediately_and_the_bag_only_at_end_of_turn() {
    let mut b = table();
    let arena = hand(&mut b, "angel_arena");
    play(&mut b, arena);
    amount(&mut b, 0);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, arena));
    let bag = hand(&mut b, "bug_out_bag");
    play(&mut b, bag);
    amount(&mut b, 0);
    finish(&mut b);
    assert!(installed(&b, bag));
    ending(&mut b);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, bag));
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.runner.credits, 30);
}

// auditRigAlternatives:81
#[test]
fn algo_trading_can_move_zero_then_one_then_two_credits() {
    let mut b = table();
    let p = rig(&mut b, "algo_trading");
    for n in 0..=2 {
        start(&mut b);
        amount(&mut b, n);
        finish(&mut b);
    }
    assert_eq!(b.game.runner.credits, 27);
    assert_eq!(piece(&b, p).credits, 3);
}

// auditRigAlternatives:88
#[test]
fn jackpot_is_trashed_for_zero_or_the_entire_balance() {
    for n in [0, 2] {
        let mut b = table();
        let p = rig(&mut b, "jackpot");
        edit(&mut b, p).credits = 2;
        hand(&mut b, "project_atlas");
        b.run("hq");
        through(&mut b, |b| {
            b.game.actions().contains(&Action::Runner(Pick::Amount(n)))
        });
        amount(&mut b, n);
        finish(&mut b);
        assert!(has(&b.game.runner.discard, p));
        assert_eq!(b.game.runner.credits, 30 + n);
    }
}

// auditRigAlternatives:109
#[test]
fn paying_lewi_preserves_the_smaller_hq_limit() {
    let mut b = table();
    let p = rig(&mut b, "lewi_guilherme");
    start(&mut b);
    yes(&mut b);
    finish(&mut b);
    assert!(installed(&b, p));
    assert_eq!(b.game.runner.credits, 29);
    assert_eq!(b.game.hand_limit(Corp), 4);
}

// auditRigAlternatives:125
#[test]
fn cacophony_can_hold_then_force_all_three_sabotage_cards_from_rd() {
    let mut b = table();
    let p = rig(&mut b, "cacophony");
    let hq = hand(&mut b, "project_atlas");
    edit(&mut b, p).power = 2;
    let n = b.game.corp.deck.len();
    action_end(&mut b);
    decline(&mut b);
    finish(&mut b);
    assert_eq!(b.game.corp.deck.len(), n);
    assert_eq!(piece(&b, p).power, 2);
    action_end(&mut b);
    yes(&mut b);
    finish(&mut b);
    assert_eq!(b.game.corp.deck.len(), n - 3);
    assert_eq!(piece(&b, p).power, 0);
    assert!(has(&b.game.corp.hand, hq));
}

// auditRigAlternatives:139
#[test]
fn sabotage_can_spend_an_hq_card_then_split_between_both_zones() {
    let mut b = table();
    hand(&mut b, "sure_gamble");
    rig(&mut b, "marrow");
    b.game.this_turn.successful.push("hq".into());
    let bomb = rig(&mut b, "time_bomb");
    let a = hand(&mut b, "project_atlas");
    let c = hand(&mut b, "hostile_takeover");
    let n = b.game.corp.deck.len();
    score(&mut b);
    order_listeners(&mut b);
    take(&mut b, a);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, a));
    assert_eq!(b.game.corp.deck.len(), n);
    edit(&mut b, bomb).power = 3;
    start(&mut b);
    order_listeners(&mut b);
    take(&mut b, c);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, c));
    assert_eq!(b.game.corp.deck.len(), n - 2);
    assert!(has(&b.game.runner.discard, bomb));
}

// auditRigAlternatives:157
#[test]
fn kasi_may_remain_unscored_on_the_fourth_eligible_run() {
    let mut b = table();
    let p = rig(&mut b, "kasi_string");
    edit(&mut b, p).power = 3;
    install(&mut b, "pad_campaign", "new");
    b.present();
    b.run("remote1");
    through(&mut b, |b| chooser(b).is_some());
    decline(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.points, 0);
    assert!(installed(&b, p));
    assert_eq!(piece(&b, p).power, 3);
}

// auditRigAlternatives:169
#[test]
fn declining_councilman_leaves_the_asset_rezzed() {
    let mut b = table();
    let p = rig(&mut b, "councilman");
    let t = live(&mut b, "pad_campaign", "new");
    decline(&mut b);
    finish(&mut b);
    assert!(piece(&b, t).rezzed);
    assert!(installed(&b, p));
    assert_eq!(b.game.runner.credits, 30);
}

// auditRigAlternatives:178
#[test]
fn declining_the_free_rez_when_muertos_leaves_play_still_draws() {
    let mut b = table();
    let p = rig(&mut b, "muertos_gang_member");
    let t = install(&mut b, "pad_campaign", "new");
    let card = top(&mut b, "sure_gamble");
    ability(&mut b, p);
    decline(&mut b);
    finish(&mut b);
    assert!(!piece(&b, t).rezzed);
    assert!(has(&b.game.runner.hand, card));
}

// auditRigAlternatives:221
#[test]
fn declining_flip_switch_preserves_the_successful_trace() {
    let mut b = table();
    rig(&mut b, "the_archivist");
    let p = rig(&mut b, "flip_switch");
    b.game.corp.credits = 6;
    score(&mut b);
    assert_eq!(b.game.side, Runner);
    decline(&mut b);
    assert_eq!(b.game.side, Corp);
    exact(&mut b, Action::Bid(3));
    exact(&mut b, Action::Bid(0));
    finish(&mut b);
    assert_eq!(b.game.corp.credits, 3);
    assert_eq!(b.game.bad_pub, 0);
    assert!(installed(&b, p));
}

// auditRigAlternatives:233
#[test]
fn tallie_can_stay_silent_after_the_black_ops_damage() {
    let mut b = table();
    rig(&mut b, "tallie_perrault");
    b.game.runner.tags = 1;
    for _ in 0..4 {
        hand(&mut b, "sure_gamble");
    }
    corp_action(&mut b);
    let op = hand(&mut b, "scorched_earth");
    play(&mut b, op);
    decline(&mut b);
    finish(&mut b);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.bad_pub, 0);
    assert_eq!(b.game.runner.tags, 1);
}

// auditRigAlternatives:245
#[test]
fn declining_pad_tap_spends_its_opportunity() {
    let mut b = table();
    rig(&mut b, "pad_tap");
    corp_action(&mut b);
    let first = hand(&mut b, "hedge_fund");
    play(&mut b, first);
    decline(&mut b);
    finish(&mut b);
    let second = hand(&mut b, "hedge_fund");
    play(&mut b, second);
    assert!(chooser(&b).is_none());
    finish(&mut b);
    assert_eq!((b.game.runner.credits, b.game.corp.credits), (30, 38));
}

// auditRigAlternatives:255
#[test]
fn comet_can_leave_a_playable_event_in_the_grip() {
    let mut b = table();
    rig(&mut b, "comet");
    let held = hand(&mut b, "sure_gamble");
    let played = hand(&mut b, "sure_gamble");
    play(&mut b, played);
    decline(&mut b);
    finish(&mut b);
    assert!(has(&b.game.runner.hand, held));
    assert_eq!(b.game.runner.credits, 34);
}

// auditRigAlternatives:360
#[test]
fn beth_pays_one_reward_at_each_credit_threshold() {
    for (bank, credit, draw, click) in [
        (4, 0, 0, 0),
        (5, 1, 0, 0),
        (9, 1, 0, 0),
        (10, 0, 1, 0),
        (14, 0, 1, 0),
        (15, 0, 0, 1),
    ] {
        let mut b = table();
        rig(&mut b, "beth_kilrain_chang");
        b.game.corp.credits = bank;
        start(&mut b);
        finish(&mut b);
        assert_eq!(
            (
                b.game.runner.credits,
                b.game.runner.hand.len(),
                b.game.runner.clicks
            ),
            (30 + credit, draw, 4 + click)
        );
    }
}

// auditRigAlternatives:372
#[test]
fn analyzer_funds_only_the_program() {
    let mut b = table();
    let p = rig(&mut b, "ice_analyzer");
    live(&mut b, "ice_wall", "rd");
    b.present();
    b.game.runner.credits = 1;
    let program = hand(&mut b, "corroder");
    let hardware = hand(&mut b, "rabbit_hole");
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..}if *uid==hardware))
    );
    play(&mut b, program);
    finish(&mut b);
    assert!(installed(&b, program));
    assert_eq!(piece(&b, p).credits, 0);
    assert_eq!(b.game.runner.credits, 0);
}

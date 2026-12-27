use super::super::kitara::effect;
use super::*;

// flashpointCorp:35
#[test]
fn georgia_follows_the_new_server_and_only_net_damage_mills() {
    let mut b = table();
    identity(&mut b, "jinteki_potential_unleashed");
    let georgia = live(&mut b, "georgia_emelyov", "hq");
    use_card(&mut b, georgia, &[Site("rd")]);
    assert_eq!(site(&b, georgia), "rd");
    action(&mut b, Runner);
    grip(&mut b, "sure_gamble", 5);
    let second = top(&mut b, "diesel");
    let first = top(&mut b, "sure_gamble");
    start_run(&mut b, "rd");
    run::finish(&mut b.game).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, first));
    assert_eq!(b.game.runner.hand.len(), 4);
    b.game.damage_from(georgia, 1, Damage::Meat).unwrap();
    settle(&mut b);
    assert!(has(&b.game.runner.deck, second));
}

// flashpointCorp:51
#[test]
fn two_installed_trashes_produce_one_trace_and_news_requires_a_prior_run() {
    let mut b = table();
    identity(&mut b, "nbn_controlling_the_message");
    for _ in 0..2 {
        let target = install(&mut b, "pad_campaign", "new");
        b.game.trash_by(Runner, target).unwrap();
        settle(&mut b);
        complete(&mut b, &[Branch(true), Answer(true)]);
    }
    assert_eq!(b.game.runner.tags, 1);
    let news = hand(&mut b, "hard_hitting_news");
    assert!(!playable(&b, news));
    b.game.ran_last_turn = true;
    assert!(playable(&b, news));
    play_card(&mut b, news, &[]);
    assert_eq!(b.game.runner.tags, 5);
}

// flashpointCorp:63
#[test]
fn architects_rezzes_a_second_bioroid_for_free_and_wetwork_adds_core_before_its_native_rows() {
    let mut b = table();
    identity(&mut b, "haas_bioroid_architects_of_tomorrow");
    let other = install(&mut b, "eli_1_0", "rd");
    live(&mut b, "eli_1_0", "rd");
    let before = b.game.corp.credits;
    let breaker = put(&mut b, "corroder");
    encounter(&mut b, "rd");
    let full = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Encounter(AccessChoice::FullBreak{uid,..})if *uid==breaker))
        .unwrap();
    exact(&mut b, full);
    until(&mut b, &[Card(other), Branch(true), Answer(true)], |b| {
        piece(b, other).rezzed
    });
    assert_eq!(b.game.corp.credits, before);
    complete(&mut b, &[]);
    action(&mut b, Corp);
    cast(&mut b, "wetwork_refit", &[Card(other)]);
    let rows = run::live_subroutines(&b.game, piece(&b, other)).collect::<Vec<_>>();
    assert_eq!(rows.len(), 3);
    assert!(
        matches!(rows[0].instruction,trace7_cards::ice::Subroutine::Damage(hit) if hit.kind==Damage::Core)
    );
}

// flashpointCorp:79
#[test]
fn rose_moves_the_advancement_and_slee_counts_each_unbroken_row_while_damage_happens_once() {
    let mut b = table();
    identity(&mut b, "weyland_consortium_builder_of_nations");
    let rose = live(&mut b, "anson_rose", "new");
    let slee = live(&mut b, "chief_slee", "new");
    start_triggers(&mut b, &[]);
    let a = install(&mut b, "eli_1_0", "rd");
    b.game.rez(a, 0).unwrap();
    settle(&mut b);
    complete(&mut b, &[Number(1), Branch(true), Answer(true)]);
    assert_eq!(
        (piece(&b, a).advancement, piece(&b, rose).advancement),
        (1, 0)
    );
    grip(&mut b, "sure_gamble", 5);
    b.game.runner.clicks = 6;
    attack(&mut b, "rd", &[]);
    encounter(&mut b, "rd");
    exact(&mut b, Action::Encounter(AccessChoice::ClickBreak(1)));
    exact(&mut b, Action::Encounter(AccessChoice::Sub(0)));
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 4);
    assert_eq!(piece(&b, slee).power, 3);
}

// flashpointCorp:99
#[test]
fn the_first_rez_consumes_the_tag_discount_and_drops_strength_below_the_threshold() {
    let mut b = table();
    live(&mut b, "watchdog", "new");
    live(&mut b, "sandburg", "new");
    let ice = install(&mut b, "eli_1_0", "hq");
    b.game.runner.tags = 2;
    b.game.corp.credits = 10;
    let base = piece(&b, ice).id.card().strength.unwrap();
    assert_eq!(run::strength(&b.game, ice), Some(base + 2));
    assert_eq!(b.game.ice_rez_cost(piece(&b, ice)), Some(1));
    rez(&mut b, ice, 1);
    assert_eq!(b.game.corp.credits, 9);
    assert_eq!(run::strength(&b.game, ice), Some(base));
    let next = install(&mut b, "eli_1_0", "rd");
    assert_eq!(b.game.ice_rez_cost(piece(&b, next)), Some(3));
}

// flashpointCorp:113
#[test]
fn collapse_accepts_a_resource_hatchet_returns_hardware_and_loyalty_trashes_out_of_faction() {
    let mut b = table();
    identity(&mut b, "kate_mac_mccaffrey_digital_tinker");
    b.game.corp.credits = 30;
    let cash = put(&mut b, "armitage_codebusting");
    let chip = put(&mut b, "akamatsu_mem_chip");
    let daily = put(&mut b, "daily_casts");
    b.game.runner.credits = 6;
    effect(
        &mut b,
        "financial_collapse",
        &[Card(cash), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.runner.discard, cash));
    assert_eq!(b.game.runner.credits, 6);
    effect(&mut b, "hatchet_job", &[Card(chip)]);
    assert!(has(&b.game.runner.hand, chip));
    live(&mut b, "pad_campaign", "new");
    effect(&mut b, "enforcing_loyalty", &[Card(daily)]);
    assert!(has(&b.game.runner.discard, daily));
}

// flashpointCorp:131
#[test]
fn hellion_trashes_two_nonprograms_and_lockdown_removes_both_copies() {
    let mut b = table();
    b.game.runner_state.access_trash = Some(b.game.serial - 1);
    let first = put(&mut b, "daily_casts");
    let second = put(&mut b, "daily_casts");
    let third = put(&mut b, "armitage_codebusting");
    cast(&mut b, "hellion_beta_test", &[Card(first), Card(second)]);
    assert!(has(&b.game.runner.discard, first) && has(&b.game.runner.discard, second));
    assert!(installed(&b, third));
    cast(&mut b, "ark_lockdown", &[Print("daily_casts"), Card(first)]);
    assert!(has(&b.game.runner.removed, first) && has(&b.game.runner.removed, second));
}

// flashpointCorp:144
#[test]
fn observe_spends_a_tag_best_defense_checks_cost_and_boom_still_sees_two_tags() {
    let mut b = table();
    b.game.corp.credits = 25;
    b.game.runner.tags = 3;
    let first = put(&mut b, "daily_casts");
    let second = put(&mut b, "armitage_codebusting");
    put(&mut b, "armitage_codebusting");
    b.game.runner.credits = 5;
    cast(&mut b, "observe_and_destroy", &[Card(first)]);
    assert_eq!(b.game.runner.tags, 2);
    assert!(has(&b.game.runner.discard, first));
    cast(&mut b, "best_defense", &[Card(second)]);
    assert!(has(&b.game.runner.discard, second));
    grip(&mut b, "sure_gamble", 9);
    cast(&mut b, "boom", &[]);
    assert_eq!(b.game.runner.hand.len(), 2);
}

// flashpointCorp:163
#[test]
fn replacement_currents_expire_before_new_modifiers_and_door_to_door_checks_current_tags() {
    let mut b = table();
    let outage = cast(&mut b, "service_outage", &[]);
    action(&mut b, Runner);
    assert_eq!(
        run::fees::quote(&b.game, b.game.server("rd").unwrap()).credits,
        1
    );
    action(&mut b, Corp);
    cast(&mut b, "scarcity_of_resources", &[]);
    assert!(has(&b.game.corp.discard, outage));
    let a = hand(&mut b, "daily_casts");
    for cost in [5, 3] {
        action(&mut b, Runner);
        assert!(
            b.game.actions().contains(&Action::Install {
                uid: a,
                cost,
                server: None
            }),
            "{:?}",
            b.game.actions()
        );
        action(&mut b, Corp);
        if cost == 5 {
            cast(&mut b, "enforced_curfew", &[]);
        }
    }
    assert_eq!(b.game.hand_limit(Runner), 4);
    cast(&mut b, "door_to_door", &[]);
    action(&mut b, Runner);
    grip(&mut b, "sure_gamble", 4);
    for n in 0..2 {
        b.game.serial += 2;
        let source = b.game.current(Corp).unwrap().uid;
        b.game.trigger(source, Event::OpponentTurnStarted).unwrap();
        settle(&mut b);
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(b.game.runner.hand.len(), 5 - n);
    }
}

// flashpointCorp:185
#[test]
fn two_deposits_grow_the_fund_then_liquidation_sells_two_rezzed_assets() {
    let mut b = table();
    let fund = live(&mut b, "c_i_fund", "new");
    b.game.corp.credits = 10;
    for _ in 0..2 {
        b.game.serial += 2;
        start_triggers(&mut b, &[Number(3), Branch(true), Answer(true)]);
    }
    assert_eq!(piece(&b, fund).credits, 8);
    use_card(&mut b, fund, &[]);
    assert_eq!(b.game.corp.credits, 10);
    let a = live(&mut b, "pad_campaign", "new");
    let c = live(&mut b, "watchdog", "new");
    let op = cast(&mut b, "liquidation", &[Card(a), Card(c)]);
    assert!(has(&b.game.corp.discard, a) && has(&b.game.corp.discard, c));
    assert_eq!(
        b.game.corp.credits,
        16 - trace7_catalog::id("liquidation")
            .unwrap()
            .card()
            .cost
            .unwrap_or(0)
    );
    assert!(has(&b.game.corp.discard, op));
}

// flashpointCorp:202
#[test]
fn five_credits_keep_only_two_random_hq_cards() {
    let mut b = table();
    let belsky = live(&mut b, "alexa_belsky", "new");
    grip(&mut b, "hedge_fund", 5);
    b.game.runner.credits = 5;
    use_card(&mut b, belsky, &[Number(5)]);
    assert_eq!(b.game.corp.hand.len(), 2);
    assert_eq!(b.game.runner.credits, 0);
}

// flashpointCorp:210
#[test]
fn prisec_tags_and_damages_then_drone_screen_bypasses_meat_protection() {
    let mut b = fixture(Runner);
    grip(&mut b, "sure_gamble", 5);
    let trap = install(&mut b, "prisec", "rd");
    access(&mut b, trap, &[Branch(true), Answer(true), Access("leave")]);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 4);
    live(&mut b, "drone_screen", "rd");
    let coat = put(&mut b, "plascrete_carapace");
    start_run(&mut b, "rd");
    until(&mut b, &[Card(coat)], |b| b.game.runner.hand.len() < 4);
    assert!(installed(&b, coat));
    assert_eq!(b.game.runner.hand.len(), 3);
}

// flashpointCorp:224
#[test]
fn nihongai_swaps_at_exact_depth_and_manta_rewards_a_poor_successful_run() {
    let mut b = fixture(Runner);
    let grid = live(&mut b, "nihongai_grid", "rd");
    b.game.runner.credits = 5;
    deck(&mut b, "hedge_fund", 5);
    let t = b.game.corp.deck[3].uid;
    let q = hand(&mut b, "ice_wall");
    attack(
        &mut b,
        "rd",
        &[
            Branch(true),
            Answer(true),
            Card(t),
            Card(q),
            Access("leave"),
        ],
    );
    assert_eq!(b.game.corp.deck[3].uid, q);
    assert!(has(&b.game.corp.hand, t));
    b.game.trash(grid).unwrap();
    settle(&mut b);
    live(&mut b, "manta_grid", "rd");
    b.game.runner.clicks = 1;
    attack(&mut b, "rd", &[Access("leave")]);
    assert_eq!(b.game.next_clicks, 1);
}

// flashpointCorp:240
#[test]
fn special_report_replaces_its_selection_and_preemptive_action_recycles_only_three() {
    let mut b = table();
    let q = hand(&mut b, "ice_wall");
    grip(&mut b, "hedge_fund", 4);
    deck(&mut b, "tithe", 6);
    cast(
        &mut b,
        "special_report",
        &[Card(q), Kind("done"), Answer(false)],
    );
    assert_eq!(b.game.corp.hand.len(), 5);
    assert!(has(&b.game.corp.deck, q));
    let x = archived(&mut b, "hedge_fund");
    let y = archived(&mut b, "pad_campaign");
    let z = archived(&mut b, "pad_campaign");
    let op = cast(&mut b, "preemptive_action", &[Card(x), Card(y), Card(z)]);
    assert!([x, y, z].into_iter().all(|u| has(&b.game.corp.deck, u)));
    assert!(has(&b.game.corp.removed, op));
}

// flashpointCorp:257
#[test]
fn hasty_relocation_pays_with_the_top_card_and_preserves_all_three_selection_positions() {
    let mut b = table();
    deck(&mut b, "hedge_fund", 6);
    let first = top(&mut b, "ice_wall");
    let ids = ["pad_campaign", "tithe", "archer"].map(|name| hand(&mut b, name));
    cast(&mut b, "hasty_relocation", &ids.map(Card));
    assert!(has(&b.game.corp.discard, first));
    assert_eq!(
        b.game
            .corp
            .deck
            .iter()
            .take(3)
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        ids
    );
}

// flashpointCorp:275
#[test]
fn friends_finishes_both_installs_before_ending_the_action_phase() {
    let mut b = table();
    let a = archived(&mut b, "watchdog");
    let c = archived(&mut b, "eli_1_0");
    launch(&mut b, "friends_in_high_places");
    until(&mut b, &[Card(a), Card(c), Site("new")], |b| {
        installed(b, c)
    });
    assert!(installed(&b, a) && installed(&b, c));
}

// flashpointCorp:290
#[test]
fn psychokinesis_installs_a_remote_upgrade_and_violet_gains_eight_and_draws_four() {
    let mut b = table();
    b.game.corp.credits = 25;
    live(&mut b, "pad_campaign", "new");
    deck(&mut b, "hedge_fund", 8);
    let u = top(&mut b, "drone_screen");
    cast(&mut b, "psychokinesis", &[Card(u), Site("new")]);
    assert!(installed(&b, u));
    assert!(!matches!(site(&b, u).as_str(), "rd" | "hq" | "archives"));
    // Psychokinesis is terminal. Continue with the next available Corp action.
    action(&mut b, Corp);
    b.game.corp.clicks = 3;
    let before = b.game.corp.credits;
    let hand_size = b.game.corp.hand.len();
    let v = hand(&mut b, "violet_level_clearance");
    let cost = price(&b, v);
    play_card(&mut b, v, &[]);
    assert_eq!(b.game.corp.credits, before + 8 - cost);
    assert_eq!(b.game.corp.hand.len(), hand_size + 4);
}

// flashpointCorp:305
#[test]
fn stinson_waives_the_transaction_price_while_nasx_invests_part_of_the_income() {
    let mut b = table();
    let bryan = live(&mut b, "bryan_stinson", "new");
    let nasx = live(&mut b, "nasx", "new");
    let a = archived(&mut b, "hedge_fund");
    archived(&mut b, "hedge_fund");
    b.game.corp.credits = 0;
    b.game.runner.credits = 5;
    use_card(
        &mut b,
        bryan,
        &[Card(a), Number(2), Answer(true), Branch(true)],
    );
    assert_eq!(b.game.corp.credits, 7);
    assert_eq!(piece(&b, nasx).power, 2);
    assert!(has(&b.game.corp.removed, a));
    use_card(&mut b, nasx, &[]);
    assert_eq!(b.game.corp.credits, 11);
}

// flashpointCorp:323
#[test]
fn transaction_current_stays_active_then_leaves_the_game_even_after_stinson_is_trashed() {
    ruling!(
        [119],
        "Bryan keeps a Transaction current active and removes it on expiry even after leaving play"
    );
    let mut b = table();
    let bryan = live(&mut b, "bryan_stinson", "new");
    b.game.runner.credits = 5;
    let current = archived(&mut b, "paywall_implementation");
    use_card(&mut b, bryan, &[Card(current)]);
    assert_eq!(b.game.current(Corp).map(|p| p.uid), Some(current));
    b.game.trash(bryan).unwrap();
    settle(&mut b);
    action(&mut b, Runner);
    hand(&mut b, "hostile_takeover");
    breach(&mut b, Central::Hq, &[Access("steal")]);
    assert!(has(&b.game.corp.removed, current));
    assert!(b.game.current(Corp).is_none());
}

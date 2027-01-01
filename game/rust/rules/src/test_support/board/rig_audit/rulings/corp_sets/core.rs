use super::*;

// coreCorp:5
#[test]
fn making_news_funds_a_trace_after_sea_source_spends_the_last_pool_credit() {
    let mut b = table();
    let id = identity(&mut b, "nbn_making_news");
    edit(&mut b, id).credits = 2;
    let op = hand(&mut b, "sea_source");
    b.game.corp.credits = price(&b, op);
    b.game.last_runner.successful.ensure_total(1);
    b.game.runner.credits = 4;
    assert_eq!(b.game.reserved_install_funds(), b.game.corp.credits);
    assert_eq!(pay::corp::trace_funds(&b.game), b.game.corp.credits + 2);
    play(&mut b, op);
    exact(&mut b, Action::Bid(2));
    exact(&mut b, Action::Bid(4));
    complete(&mut b, &[]);
    assert_eq!(piece(&b, id).credits, 0);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.credits, 0);
}

// coreCorp:20
#[test]
fn beta_test_installs_and_rezzes_two_free_ice_then_trashes_the_remaining_card() {
    let mut b = table();
    let trap = top(&mut b, "snare");
    let first = top(&mut b, "archer");
    let second = top(&mut b, "palisade");
    b.game.corp.credits = 0;
    let id = award(
        &mut b,
        "accelerated_beta_test",
        &[
            Card(first),
            Card(second),
            Branch(true),
            Answer(true),
            Site("new"),
        ],
    );
    assert!(has(&b.game.corp.discard, trap));
    assert!(piece(&b, first).rezzed && piece(&b, second).rezzed);
    assert!(has(&b.game.corp.scored, id));
}

// coreCorp:33
#[test]
fn zaibatsu_rezzes_and_spends_one_to_prevent_an_expose_without_trashing_itself() {
    let mut b = table();
    let source = install(&mut b, "zaibatsu_loyalty", "new");
    let trap = install(&mut b, "project_junebug", "new");
    b.game.corp.credits = 6;
    b.game.expose(trap).unwrap();
    settle(&mut b);
    guard(&mut b, 1);
    complete(&mut b, &[]);
    assert!(piece(&b, source).rezzed);
    assert!(!piece(&b, trap).runner_seen);
    assert_eq!(b.game.corp.credits, 5 - price(&b, source));
}

// coreCorp:44
#[test]
fn trashing_red_herrings_while_accessing_rd_retains_a_local_fee_only_until_run_end() {
    let mut b = fixture(Runner);
    let up = live(&mut b, "red_herrings", "rd");
    let rd = top(&mut b, "breaking_news");
    let hq = hand(&mut b, "hostile_takeover");
    action(&mut b, Runner);
    b.run("rd");
    until(&mut b, &[Card(up), Access("trash")], |b| {
        has(&b.game.corp.discard, up)
    });
    assert_eq!(b.game.steal_fee(piece(&b, rd)), 5);
    assert_eq!(b.game.steal_fee(piece(&b, hq)), 0);
    complete(&mut b, &[Access("leave")]);
    assert_eq!(b.game.steal_fee(piece(&b, rd)), 0);
}

// coreCorp:58
#[test]
fn astroscript_and_sansan_score_breaking_news_for_one_advancement_then_expire_its_tags() {
    let mut b = table();
    let astro = award(&mut b, "astroscript_pilot_program", &[]);
    let grid = live(&mut b, "sansan_city_grid", "new");
    let place = site(&b, grid);
    let news = install(&mut b, "breaking_news", &place);
    use_card(&mut b, astro, &[Card(news)]);
    assert_eq!(piece(&b, news).advancement, 1);
    assert_eq!(b.game.requirement(piece(&b, news)), 1);
    score(&mut b, news, &[]);
    assert_eq!(b.game.runner.tags, 2);
    b.game.corp.clicks = 0;
    exact(&mut b, Action::EndTurn);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.tags, 0);
}

// coreCorp:73
#[test]
fn engineering_pays_once_during_mirrormorph_campaign_income_ends_on_trash_then_archived_memories_returns_it()
 {
    let mut b = table();
    identity(&mut b, "haas_bioroid_engineering_the_future");
    let pad = hand(&mut b, "pad_campaign");
    let adonis = hand(&mut b, "adonis_campaign");
    let station = hand(&mut b, "research_station");
    let op = hand(&mut b, "shipment_from_mirrormorph");
    let cost = price(&b, op);
    b.game.corp.credits = 6;
    play_card(
        &mut b,
        op,
        &[Card(pad), Card(adonis), Card(station), Site("new")],
    );
    assert_eq!(b.game.corp.credits, 7 - cost);
    assert_eq!(site(&b, station), "hq");
    for uid in [pad, adonis, station] {
        rez(&mut b, uid, 0)
    }
    assert_eq!(b.game.hand_limit(Corp), 7);
    let before = b.game.corp.credits;
    for _ in 0..4 {
        for id in [pad, adonis] {
            fire(&mut b, id, Event::TurnStarted, &[])
        }
    }
    assert_eq!(b.game.corp.credits, before + 16);
    assert!(has(&b.game.corp.discard, adonis));
    cast(&mut b, "archived_memories", &[Card(adonis)]);
    assert!(has(&b.game.corp.hand, adonis));
}

// coreCorp:96
#[test]
fn ghost_branch_enables_tagged_operations_and_caps_the_psychographics_payment() {
    let mut b = table();
    b.game.corp.credits = 12;
    grip(&mut b, "sure_gamble", 6);
    let burn = hand(&mut b, "scorched_earth");
    let close = hand(&mut b, "closed_accounts");
    assert!(!playable(&b, burn) && !playable(&b, close));
    let ghost = install(&mut b, "ghost_branch", "new");
    edit(&mut b, ghost).advancement = 3;
    access(
        &mut b,
        ghost,
        &[Access("leave"), Branch(true), Answer(true)],
    );
    play_card(&mut b, close, &[]);
    assert_eq!(b.game.runner.credits, 0);
    let target = install(&mut b, "private_security_force", "new");
    let before = b.game.corp.credits;
    cast(&mut b, "psychographics", &[Card(target), Number(3)]);
    assert_eq!(b.game.corp.credits, before - 3);
    assert_eq!(b.game.runner.tags, 3);
    assert_eq!(piece(&b, target).advancement, 3);
    edit(&mut b, target).advancement += 1;
    score(&mut b, target, &[]);
    use_card(&mut b, target, &[]);
    play_card(&mut b, burn, &[]);
    assert_eq!(b.game.runner.hand.len(), 1);
}

// coreCorp:123
#[test]
fn kaguya_advances_two_distinct_traps_before_they_charge_for_damage_and_program_trash() {
    let mut b = table();
    let bug = install(&mut b, "project_junebug", "new");
    let trap = install(&mut b, "aggressive_secretary", "new");
    let program = put(&mut b, "cleaver");
    grip(&mut b, "sure_gamble", 4);
    cast(&mut b, "shipment_from_kaguya", &[Card(bug), Card(trap)]);
    for target in [bug, trap] {
        assert_eq!(piece(&b, target).advancement, 1)
    }
    b.game.corp.credits = 3;
    for target in [bug, trap] {
        access(
            &mut b,
            target,
            &[Access("leave"), Card(program), Branch(true), Answer(true)],
        );
    }
    assert_eq!(b.game.corp.credits, 0);
    assert!(has(&b.game.runner.discard, program));
    assert_eq!(b.game.runner.hand.len(), 2);
}

// coreCorp:140
#[test]
fn takeover_enables_negotiation_then_a_transaction_pays_weyland_and_bounty_can_be_forfeited() {
    let mut b = table();
    identity(&mut b, "weyland_consortium_building_a_better_world");
    let op = hand(&mut b, "aggressive_negotiation");
    let cost = price(&b, op);
    let money = top(&mut b, "beanstalk_royalties");
    assert!(!playable(&b, op));
    let before = b.game.corp.credits;
    award(&mut b, "hostile_takeover", &[]);
    assert_eq!(b.game.corp.credits, before + 7);
    play_card(&mut b, op, &[Card(money)]);
    assert!(has(&b.game.corp.hand, money));
    play_card(&mut b, money, &[]);
    assert_eq!(b.game.corp.credits, before + 11 - cost);
    let bounty = award(&mut b, "posted_bounty", &[Branch(true), Answer(true)]);
    assert_eq!(b.game.bad_pub, 2);
    assert_eq!(b.game.runner.tags, 1);
    assert!(!has(&b.game.corp.scored, bounty));
}

// coreCorp:161
#[test]
fn local_rez_discount_and_strength_are_scoped_and_only_troubleshooters_bonus_expires() {
    let mut b = table();
    let outer = install(&mut b, "palisade", "hq");
    let other = install(&mut b, "palisade", "rd");
    live(&mut b, "akitaro_watanabe", "hq");
    live(&mut b, "experiential_data", "hq");
    let boost = live(&mut b, "corporate_troubleshooter", "hq");
    let before = b.game.corp.credits;
    let cost = price(&b, outer);
    assert_eq!(
        b.game.discounted_rez_cost(piece(&b, outer), 0).unwrap(),
        cost - 2
    );
    rez(&mut b, outer, cost - 2);
    assert_eq!(b.game.corp.credits, before - cost + 2);
    award(
        &mut b,
        "priority_requisition",
        &[Card(other), Branch(true), Answer(true)],
    );
    assert!(piece(&b, other).rezzed);
    use_card(&mut b, boost, &[Card(outer), Number(2)]);
    assert_eq!(strength(&b, outer), strength(&b, other) + 3);
    assert!(has(&b.game.corp.discard, boost));
    b.game.begin_turn(Corp).unwrap();
    action(&mut b, Corp);
    assert_eq!(strength(&b, outer), strength(&b, other) + 1);
    let source = live(&mut b, "security_subcontract", "new");
    use_card(&mut b, source, &[Card(outer)]);
    assert!(has(&b.game.corp.discard, outer));
    assert_eq!(b.game.corp.credits, before - cost + 4);
}

// coreCorp:184
#[test]
fn personal_evolution_nisei_then_neural_emp_requires_a_previous_run_even_when_it_failed() {
    let mut b = table();
    identity(&mut b, "jinteki_personal_evolution");
    grip(&mut b, "sure_gamble", 2);
    let n = award(&mut b, "nisei_mk_ii", &[]);
    assert_eq!(b.game.runner.hand.len(), 1);
    action(&mut b, Runner);
    action(&mut b, Runner);
    b.run("rd");
    until(&mut b, &[], |b| offered(b, n).is_some());
    take(&mut b, n);
    complete(&mut b, &[]);
    assert!(b.game.run.is_none() && !successful(&b, "rd"));
    assert_eq!(piece(&b, n).agenda, 0);
    action(&mut b, Corp);
    let emp = hand(&mut b, "neural_emp");
    assert!(!playable(&b, emp));
    b.game.last_runner.attempted = true;
    play_card(&mut b, emp, &[]);
    assert!(b.game.runner.hand.is_empty());
}

// coreCorp:205
#[test]
fn snare_cannot_fire_in_archives_but_can_charge_and_fire_in_rd() {
    let mut b = fixture(Runner);
    grip(&mut b, "sure_gamble", 3);
    b.game.corp.credits = 4;
    discard(&mut b, "snare");
    breach(
        &mut b,
        Central::Archives,
        &[Access("leave"), Branch(true), Answer(true)],
    );
    assert_eq!(b.game.runner.tags, 0);
    top(&mut b, "snare");
    breach(
        &mut b,
        Central::Rd,
        &[Access("leave"), Branch(true), Answer(true)],
    );
    assert_eq!(b.game.corp.credits, 0);
    assert_eq!(b.game.runner.tags, 1);
    assert!(b.game.runner.hand.is_empty());
}

// coreCorp:218
#[test]
fn precognition_places_biotic_first_then_anonymous_tip_draws_it_to_fund_melange() {
    let mut b = table();
    let mine = live(&mut b, "melange_mining_corp", "new");
    let biotic = top(&mut b, "biotic_labor");
    deck(&mut b, "pad_campaign", 4);
    cast(&mut b, "precognition", &[Card(biotic)]);
    assert_eq!(b.game.corp.deck[0].uid, biotic);
    cast(&mut b, "anonymous_tip", &[]);
    assert!(has(&b.game.corp.hand, biotic));
    b.game.corp.credits = 4;
    b.game.corp.clicks = 2;
    play_card(&mut b, biotic, &[]);
    use_card(&mut b, mine, &[]);
    assert_eq!(b.game.corp.clicks, 0);
    assert_eq!(b.game.corp.credits, 7);
}

// coreCorp:235
#[test]
fn beta_test_rezzes_the_first_ice_for_free_then_mirrormorph_pays_for_the_second() {
    let mut b = table();
    let beta = agenda(&mut b, "accelerated_beta_test", "new");
    let mirror = hand(&mut b, "shipment_from_mirrormorph");
    let next = hand(&mut b, "ice_wall");
    deck(&mut b, "hedge_fund", 2);
    let first = top(&mut b, "ice_wall");
    score(
        &mut b,
        beta,
        &[Card(first), Site("hq"), Branch(true), Answer(true)],
    );
    assert_eq!(site(&b, first), "hq");
    assert!(piece(&b, first).rezzed);
    let before = b.game.corp.credits;
    let cost = price(&b, mirror);
    play_card(
        &mut b,
        mirror,
        &[Card(next), Site("hq"), Branch(false), Answer(false)],
    );
    assert_eq!(site(&b, next), "hq");
    assert!(!piece(&b, next).rezzed);
    assert_eq!(b.game.corp.credits, before - 1 - cost);
}

// coreCorp:266
#[test]
fn decoy_interrupts_breaking_news_to_leave_exactly_one_tag() {
    let mut b = table();
    let news = agenda(&mut b, "breaking_news", "new");
    let decoy = put(&mut b, "decoy");
    score(&mut b, news, &[Card(decoy), Branch(true), Answer(true)]);
    assert!(has(&b.game.runner.discard, decoy));
    assert_eq!(b.game.runner.tags, 1);
}

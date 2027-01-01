use super::super::kitara::effect;
use super::*;

// sansanCorp:7
#[test]
fn root_discounts_and_trash_taxes_exclude_the_protecting_ice() {
    let mut b = table();
    let bay = live(&mut b, "breaker_bay_grid", "new");
    let server = site(&b, bay);
    let asset = install(&mut b, "capital_investors", &server);
    let ice = install(&mut b, "viktor_1_0", &server);
    assert_eq!(b.game.root_rez_cost(piece(&b, asset)), Some(0));
    assert_eq!(b.game.ice_rez_cost(piece(&b, ice)), Some(3));
    live(&mut b, "brain_taping_warehouse", "new");
    b.game.runner.clicks = 2;
    assert_eq!(b.game.ice_rez_cost(piece(&b, ice)), Some(1));
    rez(&mut b, asset, 0);
    let before = b.game.corp.credits;
    use_card(&mut b, asset, &[]);
    let trash = b.game.trash_cost(piece(&b, ice));
    live(&mut b, "oaktown_grid", &server);
    assert_eq!(
        b.game.trash_cost(piece(&b, asset)),
        piece(&b, asset).id.card().trash.map(|n| n + 3)
    );
    assert_eq!(b.game.trash_cost(piece(&b, ice)), trash);
    live(&mut b, "expo_grid", &server);
    start_triggers(&mut b, &[]);
    assert_eq!(b.game.corp.credits, before + 3);
}

// sansanCorp:29
#[test]
fn the_full_break_shrinks_the_grip_and_underway_prevents_both_exposure_and_bypass() {
    let mut b = fixture(Runner);
    identity(&mut b, "cybernetics_division_humanity_upgraded");
    live(&mut b, "cybernetics_court", "new");
    live(&mut b, "valley_grid", "rd");
    let wall = live(&mut b, "ice_wall", "rd");
    let breaker = put(&mut b, "corroder");
    attack(&mut b, "rd", &[Want::BreakWith(breaker), Access("leave")]);
    assert_eq!(b.game.hand_limit(Corp), 8);
    assert_eq!(b.game.hand_limit(Runner), 3);
    b.game.derez(wall).unwrap();
    assert!(b.game.can_expose(piece(&b, wall)) && run::can_bypass(&b.game, wall));
    live(&mut b, "underway_grid", "rd");
    assert!(!b.game.can_expose(piece(&b, wall)));
    assert!(!run::can_bypass(&b.game, wall));
}

// sansanCorp:44
#[test]
fn blacklist_locks_the_heap_without_hiding_titles_from_the_event_tax() {
    let mut b = fixture(Runner);
    let lock = live(&mut b, "blacklist", "new");
    live(&mut b, "student_loans", "new");
    let event = discard(&mut b, "sure_gamble");
    let program = discard(&mut b, "mimic");
    let second = hand(&mut b, "sure_gamble");
    action(&mut b, Runner);
    assert!(b.game.actions().contains(&Action::Play {
        uid: second,
        cost: 7
    }));
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Play{uid,..}if *uid==event))
    );
    assert!(!runner::heap_installable(&b.game, program));
    assert!(b.game.heap_locked());
    assert!(has(&b.game.runner.discard, event));
    b.game.trash(lock).unwrap();
    settle(&mut b);
    assert!(runner::heap_installable(&b.game, program));
}

// sansanCorp:59
#[test]
fn startup_finds_the_sponsor_that_reinstalls_it_on_score() {
    let mut b = table();
    let startup = live(&mut b, "tech_startup", "new");
    let sponsor = top(&mut b, "team_sponsorship");
    start_triggers(
        &mut b,
        &[Branch(true), Answer(true), Card(sponsor), Site("new")],
    );
    assert!(has(&b.game.corp.discard, startup));
    assert!(installed(&b, sponsor));
    rez(&mut b, sponsor, 0);
    award(
        &mut b,
        "hostile_takeover",
        &[Card(startup), Site("new"), Branch(true), Answer(true)],
    );
    assert!(installed(&b, startup));
}

// sansanCorp:70
#[test]
fn spend_two_to_recruit_two_distinct_sysops() {
    let mut b = table();
    let a = top(&mut b, "marcus_batty");
    let duplicate = top(&mut b, "marcus_batty");
    let c = top(&mut b, "ryon_knight");
    b.game.corp.credits = 6;
    cast(
        &mut b,
        "recruiting_trip",
        &[Number(2), Card(a), Card(duplicate), Card(c)],
    );
    assert_eq!(b.game.corp.credits, 4);
    assert!(has(&b.game.corp.hand, a) && has(&b.game.corp.hand, c));
    assert!(has(&b.game.corp.deck, duplicate));
}

// sansanCorp:79
#[test]
fn town_requires_a_forfeit_and_bypasses_trash_protection() {
    let mut b = table();
    let town = install(&mut b, "corporate_town", "new");
    let can_rez = |b: &Board| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..}if *uid==town))
    };
    assert!(!can_rez(&b));
    let a = agenda_counters(&mut b, "hostile_takeover", 0);
    let keep = agenda_counters(&mut b, "hostile_takeover", 0);
    assert!(can_rez(&b));
    b.choose(|a| a["kind"] == "rez");
    complete(&mut b, &[Card(a)]);
    assert!(piece(&b, town).rezzed);
    assert!(!has(&b.game.corp.scored, a) && has(&b.game.corp.scored, keep));
    let resource = put(&mut b, "kati_jones");
    let protection = put(&mut b, "fall_guy");
    start_triggers(
        &mut b,
        &[Card(resource), Card(protection), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.runner.discard, resource) && installed(&b, protection));
}

fn during(b: &mut Board, uid: Uid) {
    until(b, &[], |b| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid:u,..}if *u==uid))
    });
    super::super::super::ability(b, uid);
}

// sansanCorp:92
#[test]
fn ryon_knight_needs_no_clicks_left_and_only_the_first_core_damage_gets_an_extra_hit() {
    let mut b = table();
    cast(&mut b, "defective_brainchips", &[]);
    let knight = live(&mut b, "ryon_knight", "rd");
    grip(&mut b, "sure_gamble", 5);
    action(&mut b, Runner);
    b.game.runner.clicks = 1;
    start_run(&mut b, "rd");
    b.game.side = Corp;
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..}if *uid==knight))
    );
    b.game.runner.clicks = 0;
    during(&mut b, knight);
    assert_eq!(b.game.runner.core, 2);
    b.game
        .damage_from(b.game.corp.identity.uid, 1, Damage::Core)
        .unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.core, 3);
}

// sansanCorp:105
#[test]
fn trash_costs_capture_advancement_before_removing_each_asset() {
    let mut b = table();
    let ground = live(&mut b, "test_ground", "new");
    let a = live(&mut b, "ice_wall", "rd");
    let c = live(&mut b, "ice_wall", "hq");
    edit(&mut b, ground).advancement = 2;
    use_card(&mut b, ground, &[Card(a), Card(c)]);
    assert!(!piece(&b, a).rezzed && !piece(&b, c).rezzed);
    let allele = live(&mut b, "allele_repression", "new");
    let from = hand(&mut b, "hedge_fund");
    edit(&mut b, allele).advancement = 1;
    use_card(&mut b, allele, &[Card(from), Card(ground)]);
    assert!(has(&b.game.corp.hand, ground) && has(&b.game.corp.discard, from));
    let expose = live(&mut b, "expose", "new");
    b.game.bad_pub = 3;
    edit(&mut b, expose).advancement = 2;
    use_card(&mut b, expose, &[]);
    assert_eq!(b.game.bad_pub, 1);
}

fn batty(b: &mut Board, source: Uid) {
    action(b, Runner);
    b.hold(Corp, "approach-ice");
    b.run("rd");
    during(b, source);
    exact(b, Action::Bid(1));
    exact(b, Action::Bid(0));
}

// sansanCorp:123
#[test]
fn the_selected_walls_subroutine_immediately_ends_the_run_after_unequal_bids() {
    let mut b = fixture(Runner);
    let source = live(&mut b, "marcus_batty", "rd");
    let wall = live(&mut b, "ice_wall", "rd");
    live(&mut b, "data_raven", "rd");
    batty(&mut b, source);
    complete(&mut b, &[Card(wall)]);
    assert!(b.game.run.is_none());
    assert!(!successful(&b, "rd"));
    assert_eq!(b.game.runner.tags, 0);
}

// sansanCorp:133
#[test]
fn batty_fires_exactly_one_tithe_subroutine_for_each_selection() {
    for row in [0, 1] {
        let mut b = fixture(Runner);
        grip(&mut b, "sure_gamble", 5);
        let source = live(&mut b, "marcus_batty", "rd");
        let ice = live(&mut b, "tithe", "rd");
        let credits = b.game.corp.credits;
        batty(&mut b, source);
        let selected = Action::CorpChoice(crate::corp_extra::orders::Choice::Subroutine(row));
        until(&mut b, &[Card(ice)], |b| {
            b.game.actions().contains(&selected)
        });
        exact(&mut b, selected);
        assert_eq!(b.game.runner.hand.len(), 4 + usize::from(row));
        assert_eq!(b.game.corp.credits, credits - 1 + row as i16);
    }
}

// sansanCorp:165
#[test]
fn declining_the_run_scores_one_and_back_channels_converts_every_advancement() {
    let mut b = table();
    effect(
        &mut b,
        "an_offer_you_cant_refuse",
        &[Branch(false), Answer(false)],
    );
    assert_eq!(b.game.corp.points, 1);
    assert_eq!(b.game.corp.scored[0].id.name(), "an_offer_you_cant_refuse");
    let target = install(&mut b, "hostile_takeover", "new");
    install(&mut b, "ice_wall", "hq");
    edit(&mut b, target).advancement = 3;
    let before = b.game.corp.credits;
    effect(&mut b, "back_channels", &[Card(target)]);
    assert_eq!(b.game.corp.credits, before + 9);
    assert!(has(&b.game.corp.discard, target));
}

// sansanCorp:178
#[test]
fn the_faceup_casting_call_agenda_tags_on_access_even_when_stealing_is_prohibited() {
    let mut b = table();
    let a = hand(&mut b, "hostile_takeover");
    let op = cast(&mut b, "casting_call", &[Card(a), Site("new")]);
    assert!(piece(&b, a).faceup);
    assert_eq!(piece(&b, op).host, Some(a));
    let server = site(&b, a);
    live(&mut b, "old_hollywood_grid", &server);
    action(&mut b, Runner);
    access(&mut b, a, &[Access("steal")]);
    assert_eq!((b.game.runner.tags, b.game.runner.points), (2, 0));
}

// sansanCorp:197
#[test]
fn franchise_scores_on_access_steals_are_taxed_and_limited_and_placement_skips_archives() {
    let mut b = table();
    identity(&mut b, "haarpsichord_studios_entertainment_unleashed");
    live(&mut b, "franchise_city", "new");
    cast(&mut b, "predictive_algorithm", &[]);
    action(&mut b, Runner);
    b.game.runner.credits = 2;
    top(&mut b, "hostile_takeover");
    breach(&mut b, Central::Rd, &[Access("steal")]);
    assert_eq!(b.game.corp.points, 1);
    assert_eq!(b.game.runner.credits, 0);
    hand(&mut b, "hostile_takeover");
    breach(&mut b, Central::Hq, &[Access("steal")]);
    assert_eq!(b.game.runner.points, 1);
    let before = b.game.corp.credits;
    top(&mut b, "product_placement");
    breach(&mut b, Central::Rd, &[Access("leave")]);
    archived(&mut b, "product_placement");
    breach(&mut b, Central::Archives, &[Access("leave")]);
    assert_eq!(b.game.corp.credits, before + 2);
}

// sansanCorp:214
#[test]
fn only_the_first_net_hit_allows_a_choice_and_the_draw_cap_only_applies_on_runner_turns() {
    let mut b = table();
    let id = identity(&mut b, "chronos_protocol_selective_mind_mapping");
    grip(&mut b, "diesel", 5);
    let chosen = hand(&mut b, "sure_gamble");
    net(&mut b, id, 2, &[Branch(true), Answer(true), Card(chosen)]);
    assert!(has(&b.game.runner.discard, chosen));
    b.game.damage_from(id, 1, Damage::Net).unwrap();
    settle(&mut b);
    assert!(done(&b));
    live(&mut b, "genetics_pavilion", "new");
    let grip = b.game.runner.hand.len();
    deck(&mut b, "sure_gamble", 8);
    b.game.draw(Runner, 3).unwrap();
    assert_eq!(b.game.runner.hand.len(), grip + 3);
    action(&mut b, Runner);
    b.game.runner_state.this_turn.drawn = 0;
    b.game.draw(Runner, 1).unwrap();
    b.game.draw(Runner, 3).unwrap();
    assert_eq!(b.game.runner.hand.len(), grip + 5);
}

// sansanCorp:232
#[test]
fn plaza_rezzes_the_hosted_asset_for_free_then_public_support_scores_on_turn_three() {
    let mut b = table();
    let plaza = live(&mut b, "worlds_plaza", "new");
    let support = hand(&mut b, "public_support");
    hand(&mut b, "capital_investors");
    let before = b.game.corp.credits;
    use_card(&mut b, plaza, &[Card(support)]);
    assert_eq!(piece(&b, support).host, Some(plaza));
    assert!(piece(&b, support).rezzed);
    assert_eq!(b.game.corp.credits, before);
    for _ in 0..3 {
        b.game.serial += 2;
        start_triggers(&mut b, &[]);
    }
    assert!(has(&b.game.corp.scored, support));
}

use super::*;

// honorCorp:10
#[test]
fn harmony_lowers_both_victory_thresholds_and_hiro_stops_limiting_the_grip_after_trash() {
    let mut b = table();
    identity(&mut b, "harmony_medtech_biomedical_pioneer");
    let hiro = live(&mut b, "chairman_hiro", "new");
    live(&mut b, "mental_health_clinic", "new");
    for side in [Runner, Corp] {
        assert_eq!(b.game.goal_for(side), b.game.goal - 1);
    }
    assert_eq!(b.game.hand_limit(Runner), 4);
    b.game.runner.credits = 6;
    access(&mut b, hiro, &[Access("trash")]);
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(b.game.hand_limit(Runner), 6);
}

// honorCorp:24
#[test]
fn tennin_checks_last_turn_success_and_neotokyo_rewards_only_the_first_advancement() {
    let mut b = table();
    identity(&mut b, "tennin_institute_the_secrets_within");
    let grid = live(&mut b, "neotokyo_grid", "new");
    let server = site(&b, grid);
    let agenda = install(&mut b, "hostile_takeover", &server);
    let before = b.game.corp.credits;
    for blocked in [true, false] {
        b.game.last_runner = Default::default();
        b.game.last_runner.ensure_successes(usize::from(blocked));
        start_triggers(&mut b, &[Card(agenda), Branch(true), Answer(true)]);
        assert_eq!(piece(&b, agenda).advancement, i16::from(!blocked));
    }
    b.game.place_advancement(grid, 1).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, before + 1);
}

// honorCorp:41
#[test]
fn psychic_field_plays_psi_on_expose_and_access_and_nisei_pays_for_each() {
    let mut b = table();
    identity(&mut b, "nisei_division_the_next_generation");
    let field = install(&mut b, "psychic_field", "new");
    grip(&mut b, "sure_gamble", 5);
    let before = b.game.corp.credits;
    b.game.expose(field).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, before + 1);
    run::access_root(&mut b.game, field).unwrap();
    settle(&mut b);
    exact(&mut b, Action::Bid(1));
    complete(&mut b, &[Access("leave")]);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.corp.credits, before + 1);
}

// honorCorp:53
#[test]
fn shi_kyu_never_fires_in_rd_but_charges_three_in_archives_for_the_negative_agenda() {
    let mut b = table();
    b.game.corp.credits = 5;
    let trap = top(&mut b, "shi_kyu");
    breach(&mut b, Central::Rd, &[Access("leave")]);
    assert_eq!(b.game.corp.credits, 5);
    let q = b.game.corp.deck.remove(0);
    assert_eq!(q.uid, trap);
    b.game.corp.discard.push(q);
    breach(
        &mut b,
        Central::Archives,
        &[Number(3), Branch(false), Answer(false)],
    );
    assert_eq!(b.game.corp.credits, 2);
    assert_eq!(b.game.runner.points, -1);
}

// honorCorp:64
#[test]
fn mushin_lock_spans_the_runner_turn_without_preventing_the_plan_b_score() {
    let mut b = table();
    let plan = hand(&mut b, "plan_b");
    let target = top(&mut b, "hostile_takeover");
    cast(&mut b, "fast_track", &[Card(target)]);
    cast(&mut b, "mushin_no_shin", &[Card(plan)]);
    assert_eq!(piece(&b, plan).advancement, 3);
    assert!(b.game.rez_locked(plan));
    b.game.begin_turn(Runner).unwrap();
    action(&mut b, Runner);
    assert!(b.game.rez_locked(plan));
    access(
        &mut b,
        plan,
        &[Access("leave"), Card(target), Branch(true), Answer(true)],
    );
    assert_eq!(b.game.corp.points, 1);
    top(&mut b, "hedge_fund");
    b.game.begin_turn(Corp).unwrap();
    b.present();
    complete(&mut b, &[]);
    assert!(!b.game.rez_locked(plan));
}

// honorCorp:81
#[test]
fn tori_replaces_the_whole_first_net_damage_and_the_second_hit_stays_net() {
    let mut b = fixture(Runner);
    let tori = live(&mut b, "tori_hanzo", "rd");
    grip(&mut b, "sure_gamble", 5);
    b.game.corp.credits = 5;
    start_run(&mut b, "rd");
    b.game.damage_from(tori, 3, Damage::Net).unwrap();
    settle(&mut b);
    until(&mut b, &[Card(tori), Branch(true), Answer(true)], |b| {
        b.game.runner.core == 1
    });
    assert_eq!(b.game.runner.hand.len(), 4);
    net(&mut b, tori, 2, &[Access("leave")]);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert_eq!(b.game.corp.credits, 3);
}

// honorCorp:94
#[test]
fn tenma_swaps_only_the_two_chosen_ice_and_portfolio_counts_the_single_nonempty_root() {
    let mut b = table();
    let line = live(&mut b, "tenma_line", "new");
    let first = install(&mut b, "ice_wall", "rd");
    let second = install(&mut b, "ice_wall", "new");
    let spare = install(&mut b, "enigma", "hq");
    let remote = site(&b, second);
    use_card(&mut b, line, &[Card(first), Card(second)]);
    assert_eq!(site(&b, second), "rd");
    assert_eq!(site(&b, first), remote);
    assert_eq!(site(&b, spare), "hq");
    let before = b.game.corp.credits;
    cast(&mut b, "diversified_portfolio", &[]);
    assert_eq!(b.game.corp.credits, before);
}

// honorCorp:111
#[test]
fn cerebral_cast_allows_accepting_a_tag_instead_of_core_damage_after_winning_psi() {
    let mut b = table();
    b.game.runner.credits = 5;
    let op = hand(&mut b, "cerebral_cast");
    assert!(!playable(&b, op));
    cast(&mut b, "medical_research_fundraiser", &[]);
    assert_eq!(b.game.runner.credits, 8);
    b.game.last_runner.successful.ensure_total(1);
    play(&mut b, op);
    exact(&mut b, Action::Bid(1));
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.core, 0);
}

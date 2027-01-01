//! Encounter replacements, nested subroutines and heap outcomes.
use super::*;

// Borealis:387
#[test]
fn threat_is_rechecked_for_the_second_encounter_of_the_same_ice() {
    ruling!(s_dobrado);
    for lower in [true, false] {
        let mut b = fixture(Runner);
        b.game.runner.clicks = 4;
        let trap = live(&mut b, "ganked", "hq");
        let ice = live(&mut b, "palisade", "hq");
        b.game.corp.points = 4;
        launch(&mut b, "s_dobrado");
        let mut bypassed = 0;
        for _ in 0..64 {
            bypassed += b
                .game
                .activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, Occurrence::Bypassed { .. }))
                .count();
            if done(&b) {
                break;
            }
            if lower && bypassed > 0 {
                b.game.corp.points = 2;
            }
            step(&mut b, &[Card(trap), Card(ice), Site("hq"), Answer(true)]);
        }
        assert_eq!(bypassed, if lower { 1 } else { 2 });
        assert_eq!(b.game.runner.clicks, if lower { 3 } else { 2 });
    }
}

// Borealis:407
#[test]
fn the_katorga_run_needs_no_heap_card_and_cannot_recur_itself() {
    ruling!(katorga_breakout);
    let mut b = fixture(Runner);
    let source = cast(&mut b, "katorga_breakout", &[]);
    assert_eq!(b.game.this_turn.successful.len(), 1);
    assert_eq!(b.game.runner.discard.len(), 1);
    assert!(has(&b.game.runner.discard, source));
    assert!(b.game.runner.hand.is_empty());
}

// Borealis:414
#[test]
fn raindrops_only_counts_resolved_subroutines_but_always_pays_three() {
    ruling!(raindrops_resolved_rows);
    for (wall, n) in [(None, 0), (Some("logjam"), 1), (Some("engram_flush"), 2)] {
        let mut b = fixture(Runner);
        deck(&mut b, "sure_gamble", 4);
        if let Some(wall) = wall {
            live(&mut b, wall, "hq");
        }
        cast(&mut b, "raindrops_cut_stone", &[Site("hq")]);
        assert_eq!(b.game.runner.hand.len(), n);
        assert_eq!(b.game.runner.credits, 22);
    }
}

// Borealis:444
#[test]
fn firing_after_zato_trashes_colossus_counts_for_raindrops_without_bankhar_or_advancements() {
    ruling!(raindrops_zato);
    let mut b = fixture(Runner);
    let grid = live(&mut b, "zato_city_grid", "new");
    let remote = site(&b, grid);
    let wall = live(&mut b, "colossus", &remote);
    edit(&mut b, wall).advancement = 3;
    put(&mut b, "tsakhia_bankhar_gantulga");
    start(&mut b);
    complete(&mut b, &[Site(&remote)]);
    deck(&mut b, "sure_gamble", 3);
    cast(
        &mut b,
        "raindrops_cut_stone",
        &[Site(&remote), Card(grid), Card(wall), Answer(true)],
    );
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 1);
    assert!(has(&b.game.corp.discard, wall));
}

// Borealis:457
#[test]
fn the_first_encounter_uses_up_bankhar_even_when_bypassed_and_the_damage_belongs_to_the_corp() {
    ruling!(bankhar_first_encounter);
    for bypass in [false, true] {
        let mut b = fixture(Runner);
        let source = put(&mut b, "tsakhia_bankhar_gantulga");
        live(&mut b, "palisade", "hq");
        live(&mut b, "palisade", "hq");
        hand(&mut b, "sure_gamble");
        start(&mut b);
        complete(&mut b, &[Site("hq")]);
        let marked = |b: &Board, side| {
            crate::view::view(&b.game, side, &b.game.actions())["choices"]
                .as_array()
                .is_some_and(|a| {
                    a.iter()
                        .any(|v| v["server"] == "hq" && v["source"] == b.game.uid(source))
                })
        };
        assert!(marked(&b, Corp));
        if bypass {
            cast(&mut b, "s_dobrado", &[Site("hq"), Answer(true)]);
        } else {
            b.run("hq");
            complete(&mut b, &[]);
        }
        assert!(b.game.this_turn.successful.is_empty());
        assert_eq!(b.game.runner.hand.len(), usize::from(bypass));
        if !bypass {
            assert_eq!(
                b.game.runner_state.this_turn.damaged_by_corp,
                Some(b.game.serial)
            );
        }
        assert!(!marked(&b, Runner));
        b.run("hq");
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.hand.len(), usize::from(bypass));
    }
}

// Borealis:476
#[test]
fn the_off_server_wall_in_a_nested_encounter_still_deals_damage_instead_of_ending_the_run() {
    ruling!(bankhar_konjin);
    let mut b = fixture(Runner);
    put(&mut b, "tsakhia_bankhar_gantulga");
    live(&mut b, "konjin", "hq");
    let wall = live(&mut b, "palisade", "rd");
    hand(&mut b, "sure_gamble");
    start(&mut b);
    complete(&mut b, &[Site("hq")]);
    b.run("hq");
    for _ in 0..48 {
        if done(&b) {
            break;
        }
        let bid = i16::from(b.game.side == Corp);
        step(&mut b, &[Card(wall), Number(bid), Answer(true)]);
    }
    assert_eq!(b.game.runner_state.this_turn.encounter_count, 2);
    assert!(successful(&b, "hq"));
    assert!(b.game.runner.hand.is_empty());
}

// Borealis:488
#[test]
fn asmund_can_decline_or_host_two_subtypes_and_trashes_only_during_upkeep() {
    ruling!(asmund_pudlat);
    for host in [true, false] {
        let mut b = fixture(Runner);
        let source = hand(&mut b, "asmund_pudlat");
        deck(&mut b, "conduit", 2);
        deck(&mut b, "revolver", 1);
        begin_install(&mut b, source);
        let prefer = if host {
            vec![Print("conduit"), Print("revolver"), Answer(true)]
        } else {
            vec![Answer(false)]
        };
        complete(&mut b, &prefer);
        let kinds = b
            .game
            .hosted
            .iter()
            .filter(|p| p.host == Some(source))
            .map(|p| p.id)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(kinds.len(), if host { 2 } else { 0 });
        assert!(installed(&b, source));
        for _ in 0..2 {
            start(&mut b);
            complete(&mut b, &[Print("conduit"), Print("revolver"), Branch(true)]);
        }
        assert!(has(&b.game.runner.discard, source));
        assert_eq!(b.game.runner.hand.len(), if host { 2 } else { 0 });
    }
}

// Borealis:502
#[test]
fn a_replaced_first_marked_breach_does_not_pay_info_bounty() {
    ruling!(info_bounty);
    let mut b = fixture(Runner);
    put(&mut b, "info_bounty");
    let bank = put(&mut b, "security_testing");
    start(&mut b);
    complete(&mut b, &[Site("hq"), Answer(true)]);
    b.game.runner_state.this_turn.mark = Some("hq".into());
    b.run("hq");
    complete(&mut b, &[Card(bank), Answer(true)]);
    assert_eq!(b.game.runner.credits, 22);
    assert!(b.game.this_turn.breached.is_empty());
}

// Borealis:518
#[test]
fn declining_spark_returns_the_chosen_program_and_every_other_set_aside_card() {
    ruling!(spark_of_inspiration);
    let mut b = fixture(Runner);
    let program = top(&mut b, "cleaver");
    deck(&mut b, "sure_gamble", 3);
    cast(&mut b, "spark_of_inspiration", &[Answer(false)]);
    assert_eq!(b.game.runner.deck.len(), 4);
    assert!(has(&b.game.runner.deck, program));
}

// Borealis:526
#[test]
fn a_scored_nonagenda_does_not_enable_distributed_tracing() {
    ruling!(distributed_tracing);
    let mut b = fixture(Runner);
    let card = hand(&mut b, "nightmare_archive");
    breach(&mut b, Central::Hq, &[Branch(true)]);
    assert!(has(&b.game.runner.scored, card));
    action(&mut b, Corp);
    b.game.last_runner.stole = b.game.this_turn.stole;
    let op = hand(&mut b, "distributed_tracing");
    assert!(!playable(&b, op));
}

// Borealis:534
#[test]
fn a_virtual_tag_is_not_a_removable_tag_and_the_click_penalty_stacks() {
    ruling!(hypoxia);
    let mut b = fixture(Corp);
    put(&mut b, "paparazzi");
    assert!(b.game.is_tagged());
    assert_eq!(b.game.runner.tags, 0);
    let end = hand(&mut b, "end_of_the_line");
    assert!(!playable(&b, end));
    b.game.runner.tags = 1;
    b.game.next_clicks = -1;
    hand(&mut b, "cleaver");
    cast(&mut b, "hypoxia", &[]);
    assert_eq!(b.game.next_clicks, -2);
}

// Borealis:544
#[test]
fn only_the_first_hendrik_can_be_prevented_by_exhausting_the_remaining_clicks() {
    ruling!(mr_hendrik);
    let mut b = fixture(Runner);
    let a = live(&mut b, "mr_hendrik", "hq");
    let c = live(&mut b, "mr_hendrik", "hq");
    hand(&mut b, "sure_gamble");
    complete(&mut b, &[]);
    breach(&mut b, Central::Hq, &[Card(a), Card(c), Answer(true)]);
    assert_eq!(b.game.runner.clicks, 0);
    assert_eq!(b.game.runner.core, 1);
    assert_eq!(b.game.corp.credits, 16);
}

// Borealis:555
#[test]
fn an_empty_simulation_reset_still_shuffles_rd() {
    ruling!(simulation_reset);
    let mut b = fixture(Corp);
    let card = top(&mut b, "hedge_fund");
    let handle = b.game.uid(card);
    cast(&mut b, "simulation_reset", &[Number(0), Answer(false)]);
    assert!(b.game.corp.discard.is_empty());
    assert_ne!(b.game.uid(card), handle);
}

// Borealis:604
#[test]
fn the_optional_exchange_bonus_reaches_both_players_or_neither() {
    ruling!(nonequivalent_exchange);
    for bonus in [0, 2] {
        let mut b = fixture(Corp);
        let op = cast(&mut b, "nonequivalent_exchange", &[Answer(bonus > 0)]);
        assert_eq!(
            b.game.corp.credits,
            25 + bonus - piece(&b, op).id.card().cost.unwrap()
        );
        assert_eq!(b.game.runner.credits, 20 + bonus);
    }
}

// Borealis:612
#[test]
fn a_granted_subroutine_survives_zato_while_the_departed_ice_drops_out_of_play() {
    ruling!(zato_granted_row);
    let mut b = fixture(Runner);
    let grid = live(&mut b, "zato_city_grid", "new");
    let target = site(&b, grid);
    let ice = live(&mut b, "envelopment", &target);
    complete(&mut b, &[]);
    b.run(&target);
    until(&mut b, &[Card(grid)], |b| {
        b.game.actions().iter().any(|a| {
            matches!(
                a,
                Action::CorpChoice(crate::corp_extra::orders::Choice::Subroutine(_))
            )
        })
    });
    let r = b.game.run.as_ref().unwrap();
    assert_eq!(r.subs.iter().filter(|s| !s.broken).count(), 5);
    b.choose_index(0, None);
    complete(&mut b, &[Answer(true)]);
    assert!(has(&b.game.corp.discard, ice));
    assert!(b.game.this_turn.successful.is_empty());
}

// Borealis:679
#[test]
fn joy_ride_draws_on_success_and_keeps_the_rd_breach() {
    ruling!(joy_ride);
    let mut b = fixture(Runner);
    let prize = top(&mut b, "offworld_office");
    deck(&mut b, "sure_gamble", 5);
    cast(&mut b, "joy_ride", &[Access("steal")]);
    assert_eq!(b.game.runner.hand.len(), 5);
    assert!(has(&b.game.runner.scored, prize));
}

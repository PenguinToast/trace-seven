//! Resource changes, reveal order and run rewards.
use super::*;

#[test]
fn ive_had_worse_draws_the_next_three_stack_cards_without_damage() {
    let mut b = runner();
    let expected = hand_ids(&b.game.runner.deck[..3]);
    resolve(&mut b, "ive_had_worse", &[]);
    assert_eq!(hand_ids(&b.game.runner.hand), expected);
    assert_eq!(b.game.runner.core, 0);
}

#[test]
fn mars_for_martians_counts_only_installed_clans_and_all_tags() {
    let mut b = runner();
    install(&mut b, "clan_vengeance", "");
    install(&mut b, "daily_casts", "");
    ready(&mut b, Runner);
    let other = hand(&mut b, "clan_vengeance");
    b.game.runner.tags = 3;
    let draw = b.game.runner.deck[0].uid;
    resolve(&mut b, "mars_for_martians", &[]);
    assert_eq!(b.game.runner.credits, 33 - cost("mars_for_martians"));
    assert_eq!(hand_ids(&b.game.runner.hand), [other, draw]);
}

#[test]
fn office_supplies_applies_link_before_either_payout() {
    for draw in [true, false] {
        let mut b = opening();
        install(&mut b, "access_to_globalsec", "");
        start(&mut b, Runner);
        b.game.runner.credits = 2;
        resolve(&mut b, "office_supplies", &[Branch(!draw)]);
        assert_eq!(b.game.runner.credits, if draw { 0 } else { 4 });
        assert_eq!(b.game.runner.hand.len(), if draw { 4 } else { 0 });
    }
}

#[test]
fn wiretaps_publicly_reveals_each_hq_copy_without_moving_it() {
    let mut b = runner();
    let atlas = hand(&mut b, "project_atlas");
    let wall = hand(&mut b, "ice_wall");
    let ids = [wall, atlas].map(|uid| piece(&b, uid).id);
    launch(&mut b, "executive_wiretaps");
    // A Reveal is visible to both seats. A private Look would not satisfy this.
    assert_eq!(reveals(&b), ids);
    assert_eq!(hand_ids(&b.game.corp.hand), [wall, atlas]);
}

#[test]
fn declining_insight_keeps_the_four_revealed_cards_in_order() {
    let mut b = runner();
    top(&mut b, "project_atlas");
    let top = hand_ids(&b.game.corp.deck[..4]);
    let expected: Vec<_> = top.iter().map(|&uid| piece(&b, uid).id).collect();
    launch(&mut b, "insight");
    let mut seen = reveals(&b);
    answer(&mut b, Answer(false));
    seen.extend(reveals(&b));
    assert_eq!(seen, expected);
    assert_eq!(hand_ids(&b.game.corp.deck[..4]), top);
}

#[test]
fn out_of_the_ashes_can_be_declined_and_later_used_from_the_heap() {
    let mut b = runner();
    let card = resolve(&mut b, "out_of_the_ashes", &[Site("hq")]);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
    assert!(has(&b.game.runner.discard, card));
    for again in [false, true] {
        end_runner(&mut b);
        ready(&mut b, Corp);
        for _ in 0..3 {
            b.kind("credit");
        }
        b.kind("end-turn");
        b.finish_script("out_of_the_ashes", &[Answer(again)], &[Site("hq")]);
        assert_eq!(has(&b.game.runner.discard, card), !again);
        assert_eq!(removed(&b, card), again);
        if again {
            assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
        } else {
            assert!(b.game.this_turn.ran.is_empty());
        }
    }
}

#[test]
fn diversion_transfers_the_three_remaining_credits_and_replaces_hq() {
    let mut b = runner();
    let atlas = hand(&mut b, "project_atlas");
    b.game.corp.credits = 3;
    resolve(&mut b, "diversion_of_funds", &[Number(3)]);
    assert_eq!(b.game.corp.credits, 0);
    assert_eq!(b.game.runner.credits, 33 - cost("diversion_of_funds"));
    assert_eq!(b.game.runner.points, 0);
    assert!(has(&b.game.corp.hand, atlas));
}

#[test]
fn embezzle_pays_only_for_the_matching_hq_type_and_never_steals() {
    for (n, print, other) in [
        (crate::Kind::Ice, "ice_wall", "crisium_grid"),
        (crate::Kind::Operation, "hedge_fund", "project_atlas"),
        (crate::Kind::Upgrade, "crisium_grid", "ice_wall"),
    ] {
        let mut b = runner();
        let hit = hand(&mut b, print);
        let protected = hand(&mut b, other);
        launch(&mut b, "embezzle");
        until(&mut b, |b| {
            b.offers()
                .iter()
                .enumerate()
                .any(|(i, a)| CardType(n).offered(b, a, i))
        });
        answer(&mut b, CardType(n));
        let seen = reveals(&b);
        assert_eq!(seen.len(), 2);
        assert!(seen.contains(&id(print).unwrap()) && seen.contains(&id(other).unwrap()));
        assert!(has(&b.game.corp.discard, hit));
        assert!(has(&b.game.corp.hand, protected));
        assert_eq!(b.game.runner.credits, 34 - cost("embezzle"));
        assert_eq!(b.game.runner.points, 0);
    }
}

#[test]
fn glut_cipher_still_replaces_when_there_are_too_few_archived_cards() {
    let mut b = runner();
    let atlas = discard(&mut b, "project_atlas");
    resolve(&mut b, "glut_cipher", &[]);
    assert_eq!(b.game.this_turn.successful.servers(), ["archives"]);
    assert!(has(&b.game.corp.discard, atlas));
    assert_eq!(b.game.runner.points, 0);
}

#[test]
fn mad_dash_only_awards_the_event_on_its_own_steal() {
    let mut b = runner();
    let a = hand(&mut b, "mad_dash");
    let second = hand(&mut b, "mad_dash");
    let loss = hand(&mut b, "sure_gamble");
    hand(&mut b, "project_atlas");
    event(&mut b, a, &[Site("hq")]);
    assert_eq!(b.game.runner.points, 3);
    assert!(has(&b.game.runner.scored, a));
    event(&mut b, second, &[Site("hq")]);
    assert_eq!(b.game.runner.points, 3);
    assert!(has(&b.game.runner.discard, loss) && has(&b.game.runner.discard, second));
}

#[test]
fn injection_attack_boosts_only_the_selected_breaker_during_the_run() {
    let mut b = opening();
    let a = install(&mut b, "corroder", "");
    let other = install(&mut b, "mimic", "");
    live(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    launch(&mut b, "injection_attack");
    choose(&mut b, a);
    answer(&mut b, Site("hq"));
    until(&mut b, |b| {
        b.game.run.as_ref().is_some_and(|r| r.ice.is_some())
    });
    assert_eq!(crate::run::strength(&b.game, a).unwrap(), 4);
    assert_eq!(crate::run::strength(&b.game, other).unwrap(), 3);
    ready(&mut b, Runner);
    assert_eq!(crate::run::strength(&b.game, a).unwrap(), 2);
}

#[test]
fn cold_read_breaks_from_an_empty_pool_then_trashes_the_user() {
    let mut b = opening();
    let breaker = install(&mut b, "corroder", "");
    live(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    b.game.runner.credits = cost("cold_read");
    resolve(&mut b, "cold_read", &[Site("hq"), Kind("dynamic-ability")]);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
    assert_eq!(b.game.runner.credits, 0);
    assert!(has(&b.game.runner.discard, breaker));
}

#[test]
fn compile_installs_from_the_heap_free_and_returns_the_exact_copy_to_the_bottom() {
    let mut b = opening();
    let breaker = discard(&mut b, "corroder");
    live(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    launch(&mut b, "compile");
    b.finish_script(
        "compile",
        &[Site("hq"), Area(trace7_cards::selection::ProgramArea::Heap)],
        &[Card(breaker)],
    );
    assert!(b.installs.contains(&breaker));
    assert_eq!(b.game.runner.deck.last().unwrap().uid, breaker);
    assert_eq!(b.game.runner.credits, 30 - cost("compile"));
}

#[test]
fn leave_no_trace_derezzes_only_the_newly_rezzed_ice_on_a_failed_run() {
    let mut b = opening();
    let old = live(&mut b, "ice_wall", "hq");
    let new = install(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    resolve(&mut b, "leave_no_trace", &[Site("hq"), Kind("rez")]);
    assert_eq!(b.game.corp.credits, 29);
    assert!(piece(&b, old).rezzed);
    assert!(!piece(&b, new).rezzed);
    assert!(b.game.this_turn.successful.is_empty());
}

#[test]
fn wildcat_gives_the_runner_exactly_the_reward_chosen_by_the_corp() {
    for draw in [false, true] {
        let mut b = runner();
        launch(&mut b, "wildcat_strike");
        assert_eq!(b.game.side, Corp);
        answer(&mut b, Mode(if draw { "draw" } else { "gain" }));
        assert_eq!(b.game.runner.hand.len(), if draw { 4 } else { 0 });
        assert_eq!(
            b.game.runner.credits,
            30 - cost("wildcat_strike") + if draw { 0 } else { 6 }
        );
    }
}

#[test]
fn deuces_wild_can_remove_a_tag_and_gain_credits_without_running_or_exposing() {
    let mut b = runner();
    b.game.runner.tags = 2;
    resolve(&mut b, "deuces_wild", &[Mode("tag"), Mode("gain")]);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.credits, 33 - cost("deuces_wild"));
    assert!(b.game.this_turn.ran.is_empty());
    assert!(reveals(&b).is_empty());
}

#[test]
fn bahia_bands_can_remove_a_tag_then_draw_instead_of_installing() {
    let mut b = runner();
    b.game.runner.tags = 2;
    resolve(
        &mut b,
        "bahia_bands",
        &[Site("hq"), Mode("remove-1-tag"), Mode("draw-2-cards")],
    );
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(b.game.rig.is_empty());
}

#[test]
fn in_the_groove_rewards_discounted_installs_but_not_printed_zero() {
    let mut b = runner();
    resolve(&mut b, "in_the_groove", &[]);
    let balance = b.game.runner.credits;
    let card = hand(&mut b, "corroder");
    crate::runner::install_free(&mut b.game, card).unwrap();
    b.game.resolve_forced().unwrap();
    b.present();
    b.finish_script("in_the_groove", &[Mode("gain-1-credit")], &[]);
    assert_eq!(b.game.runner.credits, balance + 1);
    let printed_zero = hand(&mut b, "sacrificial_construct");
    play(&mut b, printed_zero);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, balance + 1);
    assert!(b.game.runner.hand.is_empty());
}

#[test]
fn two_passed_ice_can_fund_the_into_the_depths_install() {
    let mut b = opening();
    let card = top(&mut b, "corroder");
    install(&mut b, "ice_wall", "hq");
    install(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    b.game.runner.credits = cost("into_the_depths");
    resolve(
        &mut b,
        "into_the_depths",
        &[
            Site("hq"),
            Mode("gain-4-credits"),
            Mode("install-a-program-from-the-stack"),
            Card(card),
        ],
    );
    assert!(installed(&b, card));
    assert_eq!(b.game.runner.credits, 2);
}

#[test]
fn meeting_of_minds_can_reveal_only_a_virtual_card_without_searching() {
    let mut b = runner();
    let target = hand(&mut b, "dreamnet");
    let leave = hand(&mut b, "kati_jones");
    let original = b.game.runner.deck[0].uid;
    resolve(
        &mut b,
        "meeting_of_minds",
        &[Branch(true), Answer(false), Card(target)],
    );
    assert_eq!(b.game.runner.credits, 31 - cost("meeting_of_minds"));
    assert_eq!(b.game.runner.deck[0].uid, original);
    assert!(has(&b.game.runner.hand, leave));
    assert_eq!(reveals(&b), [id("dreamnet").unwrap()]);
}

#[test]
fn successful_traces_deny_the_runner_all_three_rewards() {
    let mut b = runner();
    b.game.runner.clicks += 5;
    run(&mut b, "archives");
    hand(&mut b, "project_atlas");
    resolve(&mut b, "white_hat", &[Number(0), Number(0)]);
    assert!(reveals(&b).is_empty());
    resolve(&mut b, "black_hat", &[Number(0), Number(0)]);
    resolve(&mut b, "another_day_another_paycheck", &[]);
    hand(&mut b, "project_atlas");
    let before = b.game.runner.credits;
    b.run("hq");
    b.finish_script("paycheck", &[Number(3), Number(0)], &[]);
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(b.game.runner.credits, before);
}

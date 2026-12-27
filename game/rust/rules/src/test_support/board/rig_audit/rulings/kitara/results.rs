use super::*;

// Kitara:689
#[test]
fn assets_move_directly_to_score_without_firing_agenda_scored() {
    let mut b = turn(Corp);
    let gene = live(&mut b, "gene_splicer", "new");
    let flag = live(&mut b, "false_flag", "new");
    let echo = live(&mut b, "echo_chamber", "new");
    edit(&mut b, gene).advancement = 3;
    edit(&mut b, flag).advancement = 7;
    grip(&mut b, "sure_gamble", 5);
    for uid in [gene, flag] {
        run::access_root(&mut b.game, uid).unwrap();
        settle(&mut b);
        complete(&mut b, &[Access("leave"), Branch(true), Answer(true)]);
    }
    assert_eq!(b.game.runner.hand.len(), 2);
    assert_eq!(b.game.runner.tags, 3);
    b.game.corp.clicks = 5;
    action(&mut b, Corp);
    for card in [gene, flag, echo] {
        ability(&mut b, card);
        assert!(has(&b.game.corp.scored, card));
    }
    assert_eq!(b.game.corp.scored.len(), 3);
    assert_eq!(b.game.corp.clicks, 0);
    assert!(!b.game.scored_this_turn);
}

// Kitara:704
#[test]
fn warfare_has_a_threshold_market_forces_is_capped_and_high_profile_scales_with_tags() {
    let mut b = turn(Corp);
    let econ = hand(&mut b, "economic_warfare");
    assert!(!playable(&b, econ));
    b.game.successful_last_turn = true;
    b.game.runner.credits = 7;
    grip(&mut b, "sure_gamble", 5);
    for _ in 0..2 {
        effect(&mut b, "economic_warfare", &[]);
    }
    assert_eq!(b.game.runner.credits, 3);
    b.game.runner.tags = 2;
    let n = b.game.corp.credits;
    effect(&mut b, "market_forces", &[]);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.corp.credits, n + 3);
    effect(&mut b, "high_profile_target", &[]);
    assert_eq!(b.game.runner.hand.len(), 1);
}

// Kitara:722
#[test]
fn nyashia_spends_one_power_for_an_extra_access_and_upya_spends_three_for_two_clicks() {
    ruling!(
        [297],
        "Nyashia spends a counter to extend a breach and Upya spends three successes for two clicks"
    );
    let mut b = turn(Runner);
    b.game.runner.clicks = 6;
    let up = put(&mut b, "upya");
    let ny = put(&mut b, "nyashia");
    for extra in [false, false, true] {
        let before = b.accesses.len();
        b.run("rd");
        // An earlier Upya trigger grants a power counter. Decide separately
        // whether Nyashia should spend one at breach, after the success.
        let confirm = Action::Runner(Pick::Confirm(extra));
        until(
            &mut b,
            &[Branch(true), Answer(true)],
            |b| matches!(b.game.runner_pending, Some(runner::Pending::AccessPower { source, .. }) if source == ny),
        );
        exact(&mut b, confirm);
        complete(&mut b, &[]);
        assert_eq!(b.accesses.len() - before, 1 + usize::from(extra));
    }
    assert_eq!(piece(&b, ny).power, 2);
    assert_eq!(piece(&b, up).power, 3);
    let n = b.game.runner.clicks;
    ability(&mut b, up);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.clicks, n + 1);
    assert_eq!(piece(&b, up).power, 0);
}

// Kitara:739
#[test]
fn replacing_the_first_install_current_changes_later_install_and_trash_payments() {
    ruling!(
        [294],
        "Corporate Grant applies to the first install. Replacing it with Death and Taxes pays on later installs and trashes"
    );
    let mut b = turn(Runner);
    b.game.runner.credits = 15;
    b.game.corp.credits = 15;
    let grant = cast(&mut b, "corporate_grant", &[]);
    let first = b.game.corp.credits;
    put(&mut b, "mimic");
    put(&mut b, "daily_casts");
    assert_eq!(b.game.corp.credits, first - 1);
    action(&mut b, Corp);
    cast(&mut b, "death_and_taxes", &[]);
    assert!(has(&b.game.runner.discard, grant));
    live(&mut b, "technoco", "new");
    action(&mut b, Runner);
    let breaker = hand(&mut b, "corroder");
    let (corp, runner) = (b.game.corp.credits, b.game.runner.credits);
    play(&mut b, breaker);
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert_eq!(
        b.game.runner.credits,
        runner - piece(&b, breaker).id.card().cost.unwrap() - 1
    );
    assert_eq!(b.game.corp.credits, corp + 2);
    b.game.trash_by(Runner, breaker).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert_eq!(b.game.corp.credits, corp + 3);
}

// Kitara:758
#[test]
fn black_hat_extends_the_breach_and_kill_switch_damage_precedes_the_steal() {
    let mut b = turn(Runner);
    grip(&mut b, "sure_gamble", 4);
    launch(&mut b, "black_hat");
    until(&mut b, &[], |b| {
        b.game.side == Runner && b.game.actions().contains(&Action::Bid(4))
    });
    exact(&mut b, Action::Bid(4));
    complete(&mut b, &[]);
    let agendas: [Uid; 3] = std::array::from_fn(|_| top(&mut b, "hostile_takeover"));
    b.run("rd");
    complete(&mut b, &[Access("steal")]);
    assert!(agendas.iter().all(|&id| has(&b.game.runner.scored, id)));
    action(&mut b, Corp);
    let switch = cast(&mut b, "kill_switch", &[]);
    let target = top(&mut b, "offworld_office");
    action(&mut b, Runner);
    breach(&mut b, Central::Rd, &[Access("steal")]);
    assert_eq!(b.game.runner.core, 1);
    assert!(has(&b.game.runner.scored, target));
    assert!(has(&b.game.corp.discard, switch));
}

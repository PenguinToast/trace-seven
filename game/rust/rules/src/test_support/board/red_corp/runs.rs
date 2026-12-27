use super::*;

fn defend(b: &mut Board, site: &str, source: Uid) {
    explicit(b, Action::Run(site.into()));
    for _ in 0..16 {
        if b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..}if *uid==source))
        {
            activate(b, source);
            return;
        }
        explicit(b, Action::Continue);
    }
    panic!("missing defending ability")
}

// redCorp:123
#[test]
fn defense_lifts_only_one_facedown_copy_and_whampoa_bottoms_the_card_used_to_pay() {
    let mut b = corp();
    let defense = live(&mut b, "defense_construct", "archives");
    let whampoa = live(&mut b, "whampoa_reclamation", "new");
    let one = archived(&mut b, "ice_wall");
    let two = archived(&mut b, "ice_wall");
    edit(&mut b, defense).advancement = 1;
    as_runner(&mut b);
    defend(&mut b, "archives", defense);
    until(&mut b, &[Card(one)], |b| has(&b.game.corp.hand, one));
    assert!(has(&b.game.corp.discard, two));
    until(&mut b, &[], |b| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..}if *uid==whampoa))
    });
    activate(&mut b, whampoa);
    complete(&mut b, &[Card(one)]);
    assert_eq!(b.game.corp.deck.last().unwrap().uid, one);
}

fn break_with(b: &mut Board, breaker: Uid) {
    let key = b.game.uid(breaker);
    during(b, |a| a["card"] == key && !a["breakQuote"].is_null());
}

// redCorp:138
#[test]
fn breaking_the_modified_katana_reacts_once_per_subroutine_then_passing_boosts_its_strength() {
    let mut b = corp();
    let ice = live(&mut b, "neural_katana", "rd");
    live(&mut b, "ice_wall", "hq");
    live(&mut b, "synth_dna_modification", "new");
    live(&mut b, "henry_phillips", "rd");
    live(&mut b, "fractal_threat_matrix", "rd");
    let mimic = install(&mut b, "mimic", "");
    play(&mut b, "rover_algorithm");
    complete(&mut b, &[Card(ice)]);
    b.game.runner.tags = 1;
    let deck = b.game.runner.deck.len();
    let grip = b.game.runner.hand.len();
    let cash = b.game.corp.credits;
    let strength = run::strength(&b.game, ice).unwrap();
    as_runner(&mut b);
    b.run("rd");
    break_with(&mut b, mimic);
    assert_eq!(b.game.runner.deck.len(), deck - 2);
    assert_eq!(b.game.runner.hand.len(), grip - 1);
    assert_eq!(b.game.corp.credits, cash + 2);
    complete(&mut b, &[]);
    assert_eq!(run::strength(&b.game, ice), Some(strength + 1));
}

// redCorp:161
#[test]
fn the_install_lock_applies_to_both_sides_and_the_boost_expires_at_run_end() {
    let mut b = corp();
    let jam = live(&mut b, "signal_jamming", "rd");
    let helheim = live(&mut b, "helheim_servers", "rd");
    let ice = live(&mut b, "ice_wall", "rd");
    let pad = hand(&mut b, "pad_campaign");
    let casts = hand(&mut b, "daily_casts");
    let strength = run::strength(&b.game, ice).unwrap();
    as_runner(&mut b);
    let payment = b.game.corp.hand.last().unwrap().uid;
    defend(&mut b, "rd", helheim);
    until(&mut b, &[Card(payment)], |b| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..}if *uid==jam))
    });
    assert_eq!(run::strength(&b.game, ice), Some(strength + 2));
    activate(&mut b, jam);
    assert_eq!(b.game.install_destinations(piece(&b, pad)).count(), 0);
    assert!(runner_rules::install_free(&mut b.game, casts).is_err());
    complete(&mut b, &[]);
    assert_eq!(run::strength(&b.game, ice), Some(strength));
}

// redCorp:178
#[test]
fn redirecting_to_hq_allows_the_defending_plaza_to_pay_for_ice_and_analyzer_to_reward_it() {
    let mut b = corp();
    let id = identity(&mut b, "aginfusion_new_miracles_for_a_new_world");
    install(&mut b, "pad_campaign", "new");
    let outer = install(&mut b, "ice_wall", "rd");
    let wall = install(&mut b, "ice_wall", "hq");
    let plaza = live(&mut b, "khondi_plaza", "hq");
    live(&mut b, "traffic_analyzer", "hq");
    as_runner(&mut b);
    defend(&mut b, "rd", id);
    b.choose(|a| a["server"] == "hq" || a["mode"] == "hq");
    assert!(has(&b.game.corp.discard, outer));
    assert_eq!(b.game.run.as_ref().unwrap().server, "hq");
    b.game.corp.credits = 0;
    b.game.rez(wall, 1).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(piece(&b, wall).rezzed);
    assert_eq!(piece(&b, plaza).credits, 0);
    assert_eq!(b.game.corp.credits, 1);
}

// redCorp:331
#[test]
fn the_first_of_two_bellamy_losses_allows_seidr_to_recover_exactly_one_card() {
    let mut b = corp();
    identity(&mut b, "seidr_laboratories_destiny_defined");
    let recover = archived(&mut b, "ice_wall");
    let other = archived(&mut b, "ice_wall");
    live(&mut b, "ice_wall", "rd");
    live(&mut b, "mason_bellamy", "rd");
    let cleaver = install(&mut b, "cleaver", "");
    as_runner(&mut b);
    for _ in 0..2 {
        // Isolate the click losses from the cost of the second run.
        b.game.runner.clicks += u8::from(b.game.runner.clicks < 4);
        b.run("rd");
        break_with(&mut b, cleaver);
        complete(&mut b, &[Card(recover), Branch(true), Answer(true)]);
    }
    assert_eq!(b.game.corp.deck[0].uid, recover);
    assert!(has(&b.game.corp.discard, other));
    assert_eq!(b.game.runner.clicks, 1);
}

// redCorp:368
#[test]
fn accepting_a_lynn_tag_triggers_stone_before_black_level_buys_a_jack_out() {
    let mut b = corp();
    live(&mut b, "mr_stone", "new");
    live(&mut b, "k_p_lynn", "rd");
    let clearance = live(&mut b, "black_level_clearance", "rd");
    as_runner(&mut b);
    let size = b.game.runner.hand.len();
    let cash = b.game.corp.credits;
    b.run("rd");
    until(&mut b, &[Branch(true)], |b| b.game.runner.tags == 1);
    assert_eq!(b.game.runner.hand.len(), size - 1);
    complete(&mut b, &[Branch(false)]);
    assert!(b.game.run.is_none());
    assert_eq!(b.game.corp.credits, cash + 5);
    assert!(has(&b.game.corp.discard, clearance));
}

// redCorp:473
#[test]
fn aginfusion_passes_the_unrezzed_outer_layer_without_an_extra_rez_window() {
    ruling!(
        [229],
        "AgInfusion passes the outermost unrezzed ice without another rez window"
    );
    let mut b = corp();
    let id = identity(&mut b, "aginfusion_new_miracles_for_a_new_world");
    let discarded = install(&mut b, "ice_wall", "rd");
    let passed = install(&mut b, "ice_wall", "hq");
    as_runner(&mut b);
    explicit(&mut b, Action::Run("rd".into()));
    for _ in 0..48 {
        let menu = b.game.actions();
        assert!(
            menu.iter()
                .all(|a| !matches!(a,Action::Rez{uid,..}if *uid==passed))
        );
        if b.game.run.is_none() {
            break;
        }
        let i = choose_preferred(&b, &[Card(id), Site("hq"), Access("leave")])
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or(0);
        explicit(&mut b, menu[i].clone());
    }
    assert!(b.game.run.is_none());
    assert!(has(&b.game.corp.discard, discarded));
    assert_eq!(b.game.successful.servers(), ["hq"]);
}

// redCorp:532
#[test]
fn a_single_jack_out_only_rewards_one_of_two_clearances() {
    ruling!(
        [218],
        "Jacking out to one Black Level Clearance leaves a second copy installed without another reward"
    );
    let mut b = corp();
    let copies = [
        live(&mut b, "black_level_clearance", "rd"),
        live(&mut b, "black_level_clearance", "rd"),
    ];
    as_runner(&mut b);
    let money = b.game.corp.credits;
    let hand = b.game.corp.hand.len();
    b.run("rd");
    complete(&mut b, &[Card(copies[0]), Branch(false), Answer(false)]);
    assert!(b.game.run.is_none());
    assert_eq!(b.game.corp.credits, money + 5);
    assert_eq!(b.game.corp.hand.len(), hand + 1);
    assert_eq!(copies.iter().filter(|&&uid| installed(&b, uid)).count(), 1);
    assert_eq!(
        copies
            .iter()
            .filter(|&&uid| has(&b.game.corp.discard, uid))
            .count(),
        1
    );
}

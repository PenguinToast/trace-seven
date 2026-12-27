//! Timing, resource and install interactions.
use super::*;

// Early:242
#[test]
fn the_second_name_waits_for_damage_reactions_that_replenish_the_grip() {
    ruling!(
        [391],
        "Complete Image waits for the damage-triggered draw before naming a second target (I’ve Had Worse fixture)"
    );
    let mut b = fixture(Corp);
    b.game.runner.points = 3;
    b.game.successful_last_turn = true;
    let card = hand(&mut b, "steelskin_scarring");
    let print = piece(&b, card).id;
    deck(&mut b, "sure_gamble", 2);
    launch(&mut b, "complete_image");
    for size in [1, 2] {
        until(&mut b, &[Answer(true)], |b| {
            b.game.actions().contains(&Action::Name(print))
        });
        assert_eq!(b.game.runner.hand.len(), size);
        exact(&mut b, Action::Name(print));
    }
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 1);
}

// Early:279
#[test]
fn moshing_always_excludes_the_card_being_played_from_its_grip_cost() {
    ruling!([401], "Moshing cannot be its own additional cost");
    let mut b = fixture(Runner);
    let m = hand(&mut b, "moshing");
    grip(&mut b, "sure_gamble", 2);
    assert!(!playable(&b, m));
    hand(&mut b, "cleaver");
    deck(&mut b, "sure_gamble", 3);
    play(&mut b, m);
    until(&mut b, &[], |b| {
        assert!(offered(b, m).is_none());
        done(b)
    });
    assert_eq!(b.game.runner.discard.len(), 4);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// Early:293
#[test]
fn the_install_payment_precedes_the_new_hardware_listening_for_companions() {
    ruling!(
        [406],
        "Keiko is inactive when a companion pays its install cost"
    );
    let mut b = fixture(Runner);
    let source = put(&mut b, "paladin_poemu");
    edit(&mut b, source).credits = 1;
    b.game.runner.credits = 2;
    let target = hand(&mut b, "keiko");
    b.choose(|a| a["kind"] == "play" && a["id"] == "keiko");
    complete(&mut b, &[]);
    assert!(installed(&b, target));
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(piece(&b, source).credits, 0);
}

// Early:302
#[test]
fn spending_a_hardware_credit_is_use_but_a_mandatory_hardware_trigger_is_not() {
    ruling!(
        [414],
        "Mandatory hardware resolution is not use, but spending its hosted credits is (Cyberfeeder fixture)"
    );
    let mut b = fixture(Runner);
    let resource = put(&mut b, "the_back");
    let bank = put(&mut b, "touchstone");
    edit(&mut b, bank).credits = 1;
    let penny = put(&mut b, "pennyshaver");
    b.run("hq");
    complete(&mut b, &[]);
    assert_eq!(piece(&b, resource).power, 0);
    assert_eq!(piece(&b, penny).credits, 1);
    // Force the hosted credit, independently of the policy's suggestion
    // to preserve Stealth for later in the run.
    b.game.runner.credits = 0;
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    pay::debit(&mut b.game, 1).unwrap();
    settle(&mut b);
    assert_eq!(piece(&b, bank).credits, 0);
    assert_eq!(piece(&b, resource).power, 1);
}

// Early:315
#[test]
fn harmony_replenishes_an_empty_stack_and_is_removed() {
    ruling!(
        [415],
        "Harmony can replenish an empty stack and always removes itself"
    );
    let mut b = fixture(Runner);
    let a = discard(&mut b, "cleaver");
    discard(&mut b, "cleaver");
    let event = cast(&mut b, "harmony_ar_therapy", &[Card(a)]);
    assert_eq!(b.game.runner.deck.len(), 1);
    assert!(has(&b.game.runner.removed, event));
    assert!(!installed(&b, event));
}

// Early:323
#[test]
fn an_ai_subtype_gained_after_install_does_not_revoke_the_installed_breaker_bonus() {
    ruling!(
        [420],
        "Talut remembers AI status at install (Adjusted Matrix fixture)"
    );
    let mut b = fixture(Runner);
    put(&mut b, "cybertrooper_talut");
    let program = put(&mut b, "cleaver");
    let base = piece(&b, program).id.card().strength.unwrap();
    let addon = hand(&mut b, "adjusted_matrix");
    begin_install(&mut b, addon);
    complete(&mut b, &[Card(program)]);
    assert_eq!(piece(&b, addon).host, Some(program));
    assert_eq!(strength(&b, program), base + 2);
}

// Early:330
#[test]
fn the_cafe_counts_a_unique_connection_but_not_a_single_copy_of_a_nonunique_one() {
    ruling!(
        [421],
        "Café discounts unique connections, not singleton copies of nonunique connections"
    );
    let mut b = fixture(Runner);
    let cafe = put(&mut b, "paules_cafe");
    let unique = put(&mut b, "cybertrooper_talut");
    let non = put(&mut b, "smartware_distributor");
    assert!(piece(&b, unique).id.card().unique);
    assert!(!piece(&b, non).id.card().unique);
    let program = hand(&mut b, "carmen");
    ability(&mut b, cafe);
    complete(&mut b, &[Card(program)]);
    assert_eq!(piece(&b, program).host, Some(cafe));
    exact(
        &mut b,
        Action::Ability {
            uid: cafe,
            index: 1,
        },
    );
    complete(&mut b, &[Card(program)]);
    assert_eq!(b.game.runner.credits, 15);
    assert!(installed(&b, program));
}

// Early:343
#[test]
fn a_digital_identity_collects_its_credit_even_with_an_empty_stack() {
    ruling!(
        [423],
        "DreamNet pays a digital identity even with an empty stack (digital identity fixture)"
    );
    let mut b = fixture(Runner);
    put(&mut b, "dreamnet");
    identity(&mut b, "apex_invasive_predator");
    b.run("rd");
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, 21);
}

// Early:350
#[test]
fn an_icebreaker_only_lockdown_excludes_identity_and_bioroid_click_breaks() {
    ruling!(
        [429],
        "NEXT Activation Command prevents bioroid and identity breaks (Quetzal fixture)"
    );
    let mut b = fixture(Corp);
    let id = identity(&mut b, "quetzal_free_spirit");
    cast(&mut b, "next_activation_command", &[]);
    let ice = live(&mut b, "bran_1_0", "hq");
    complete(&mut b, &[]);
    action(&mut b, Runner);
    b.run("hq");
    until(&mut b, &[], |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::EncounterIce)
    });
    assert!(b.game.actions().iter().all(
        |a| !matches!(a,Action::Encounter(AccessChoice::Break{uid,..}) if *uid==id||*uid==ice)
    ));
    assert!(b.game.run.as_ref().unwrap().subs.iter().all(|s| !s.broken));
}

// Early:361
#[test]
fn remote_only_grids_are_illegal_in_centrals_and_the_bonus_is_once_per_server() {
    ruling!(
        [430, 437, 1104, 1348],
        "Remote-only grids cannot install in centrals, and Tranquility counts per server"
    );
    let mut b = fixture(Corp);
    for name in ["la_costa_grid", "tranquility_home_grid"] {
        let uid = hand(&mut b, name);
        assert!(!b.game.actions().iter().any(|a|matches!(a, Action::Install{uid:action,server:Some(site),..}if *action==uid&&site=="hq")));
        assert!(has(&b.game.corp.hand, uid));
    }
    let grid = live(&mut b, "tranquility_home_grid", "new");
    let first = site(&b, grid);
    assert_eq!(b.game.corp.credits, 20);
    let ice = live(&mut b, "palisade", "new");
    let second = site(&b, ice);
    b.game.installed_roots.clear();
    live(&mut b, "nico_campaign", &first);
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, 22);
    let grid = b.game.server_mut(&first).unwrap().root.remove(0);
    b.game.server_mut(&second).unwrap().root.push(grid);
    live(&mut b, "nico_campaign", &second);
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, 24);
}

// Early:389
#[test]
fn kakurenbo_turns_upturned_archives_facedown_and_rotates_the_public_handle() {
    ruling!(
        [436],
        "Kakurenbo obscures formerly distinguishable Archives cards"
    );
    let mut b = fixture(Corp);
    let card = discard(&mut b, "hedge_fund");
    let old = b.game.uid(card);
    cast(&mut b, "kakurenbo", &[]);
    assert!(!piece(&b, card).faceup);
    assert_ne!(b.game.uid(card), old);
}

// Early:398
#[test]
fn digital_rights_management_requires_a_previous_turn_without_a_successful_hq_run() {
    ruling!(
        [441],
        "DRM requires a previous Runner turn with no successful HQ run"
    );
    let mut b = fixture(Corp);
    let op = hand(&mut b, "digital_rights_management");
    b.game.serial = 1;
    assert!(!playable(&b, op));
    b.game.serial = 3;
    assert!(playable(&b, op));
    b.game.successful_servers_last_turn.push("hq".into());
    assert!(!playable(&b, op));
}

// Early:408
#[test]
fn a_grid_may_advance_an_ordinary_wall_but_taxes_each_ice_only_once() {
    ruling!(
        [449],
        "Cayambe places advancement on non-advanceable ice and taxes that ice once (Border Control fixture)"
    );
    let mut b = fixture(Corp);
    let wall = live(&mut b, "palisade", "hq");
    let grid = live(&mut b, "cayambe_grid", "hq");
    complete(&mut b, &[]);
    b.game.trigger(grid, Event::TurnStarted).unwrap();
    settle(&mut b);
    complete(&mut b, &[Answer(true), Card(wall)]);
    assert_eq!(piece(&b, wall).advancement, 1);
    edit(&mut b, wall).advancement += 1;
    edit(&mut b, wall).rezzed = false;
    action(&mut b, Runner);
    b.run("hq");
    complete(&mut b, &[Answer(true)]);
    assert_eq!(b.game.runner.credits, 18);
}

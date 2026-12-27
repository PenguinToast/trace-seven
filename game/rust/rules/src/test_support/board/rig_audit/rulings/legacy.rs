//! Legacy Runner event rulings exercise actual installs, payments and runs.
use super::*;

mod charges;
mod currents;
mod follow_ups;

fn runner_board() -> Board {
    let mut b = fixture(Runner);
    b.game.serial = 7;
    b.game.runner.clicks = 4;
    b.game.runner.credits = 30;
    b.game.corp.credits = 30;
    identity(&mut b, "iain_stirling_retired_spook");
    deck(&mut b, "hedge_fund", 10);
    deck(&mut b, "sure_gamble", 12);
    b
}

fn damage(b: &mut Board, n: usize, kind: Damage, picks: &[Want<'_>]) {
    let from = b.game.corp.identity.uid;
    b.game.damage_from(from, n, kind).unwrap();
    settle(b);
    complete(b, picks);
}

fn attack(b: &mut Board, server: &str, picks: &[Want<'_>]) {
    complete(b, &[]);
    b.run(server);
    complete(b, picks);
}

fn cost(b: &Board, uid: Uid) -> i16 {
    piece(b, uid).id.card().cost.unwrap()
}

fn strength(b: &Board, uid: Uid) -> i16 {
    run::strength(&b.game, uid).unwrap()
}

fn hand_ids(pile: &[crate::Piece]) -> Vec<Uid> {
    pile.iter().map(|p| p.uid).collect()
}

fn install_in_run(b: &mut Board, uid: Uid) {
    runner::install_free(&mut b.game, uid).unwrap();
    settle(b);
}

fn revealed(b: &Board, uid: Uid) -> bool {
    b.game
        .activity()
        .events
        .iter()
        .any(|e| matches!(&e.fact, Occurrence::Reveal{ids,..}if ids.contains(&piece(b,uid).id)))
}

// Legacy:40
#[test]
fn activation_orders_cannot_rez_a_discount_source_before_paying_for_the_ice() {
    ruling!(
        [1, 564],
        "Forged Activation Orders pays full cost without a rez window for Akitaro Watanabe"
    );
    let mut b = runner_board();
    let ice = install(&mut b, "wall_of_static", "rd");
    let grid = install(&mut b, "akitaro_watanabe", "rd");
    launch(&mut b, "forged_activation_orders");
    until(&mut b, &[Card(ice), Branch(true), Answer(true)], |b| {
        assert!(
            !b.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Rez{uid,..}if *uid==grid))
        );
        done(b)
    });
    assert!(piece(&b, ice).rezzed);
    assert_eq!(b.game.corp.credits, 30 - cost(&b, ice));
}

// Legacy:52
#[test]
fn a_single_pawnshop_trigger_sells_exactly_one_hardware_copy() {
    ruling!(
        [5],
        "Aesop’s single start trigger sells only one of two hardware cards"
    );
    let mut b = runner_board();
    put(&mut b, "aesops_pawnshop");
    let sold = put(&mut b, "akamatsu_mem_chip");
    let other = put(&mut b, "akamatsu_mem_chip");
    start(&mut b);
    complete(
        &mut b,
        &[Card(sold), Card(other), Answer(true), Branch(true)],
    );
    assert_eq!(b.game.runner.credits, 33);
    assert!(has(&b.game.runner.discard, sold) && installed(&b, other));
}

// Legacy:63
#[test]
fn security_testing_must_survive_the_run_and_does_not_consume_the_first_hq_breach() {
    ruling!(
        [10, 471],
        "Security Testing must survive to replace the breach, and leaves Docklands Pass available"
    );
    for trash in [false, true] {
        let mut b = runner_board();
        let p = put(&mut b, "security_testing");
        put(&mut b, "docklands_pass");
        start(&mut b);
        complete(&mut b, &[Site("hq"), Mode("hq"), Answer(true)]);
        grip(&mut b, "project_atlas", 2);
        b.run("hq");
        if trash {
            assert!(!successful(&b, "hq"));
            b.game.trash_by(Runner, p).unwrap();
            settle(&mut b);
        }
        complete(
            &mut b,
            &[Card(p), Answer(true), Branch(true), Access("steal")],
        );
        if !trash {
            assert_eq!(b.game.runner.points, 0);
            attack(&mut b, "hq", &[Access("steal")]);
        }
        assert_eq!(b.game.runner.points, 4);
        assert_eq!(b.game.runner.credits, if trash { 30 } else { 32 });
    }
}

// Legacy:84
#[test]
fn lethal_meat_damage_precedes_all_three_draw_triggers() {
    ruling!(
        [28],
        "Four meat damage flatlines three copies of I’ve Had Worse before drawing"
    );
    let mut b = runner_board();
    grip(&mut b, "ive_had_worse", 3);
    let count = b.game.runner.deck.len();
    damage(&mut b, 4, Damage::Meat, &[]);
    assert_eq!(b.game.reason.as_deref(), Some("flatline"));
    assert_eq!(b.game.runner.deck.len(), count);
}

// Legacy:93
#[test]
fn a_negative_hq_limit_discards_the_whole_hand_without_a_flatline() {
    ruling!(
        [29],
        "At six bad publicity the Corp discards the entire HQ and stays alive"
    );
    let mut b = runner_board();
    cast(&mut b, "itinerant_protesters", &[]);
    b.game.bad_pub = 6;
    assert_eq!(
        5 + b.game.corp_hand_sources().map(|(_, n)| n).sum::<i16>(),
        -1
    );
    action(&mut b, Corp);
    grip(&mut b, "hedge_fund", 5);
    b.game.corp.clicks = 1;
    exact(&mut b, Action::Credit);
    if b.game.actions().contains(&Action::EndTurn) {
        exact(&mut b, Action::EndTurn)
    }
    until(&mut b, &[], |b| b.game.active == Runner);
    assert!(b.game.corp.hand.is_empty());
    assert!(b.game.winner.is_none());
}

// Legacy:111
#[test]
fn enhanced_vision_reveals_a_copy_but_does_not_leave_hq_visible_during_access() {
    ruling!(
        [31],
        "Enhanced Vision reveals a random HQ card but does not keep it visible during the breach"
    );
    let mut b = runner_board();
    put(&mut b, "enhanced_vision");
    let a = hand(&mut b, "hedge_fund");
    let c = hand(&mut b, "pad_campaign");
    let mut shown = false;
    let mut accessed = false;
    b.run("hq");
    until(&mut b, &[], |b| {
        shown |= revealed(b, a) || revealed(b, c);
        if b.game.run.as_ref().is_some_and(|r| r.access.is_some()) {
            accessed = true;
            let view = crate::view::view(&b.game, Runner, &b.game.actions());
            assert_eq!(
                view["corp"]["hand"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|p| p["id"].is_string())
                    .count(),
                1
            );
        }
        done(b)
    });
    assert!(shown && accessed);
}

// Legacy:129
#[test]
fn breaker_boosts_capture_eligible_copies_and_conditions_at_run_start() {
    ruling!(
        [35, 252],
        "Only the icebreakers installed at run start get +2 despite later grip or rig changes"
    );
    for print in ["pushing_the_envelope", "lean_and_mean"] {
        for qualifies in [true, false] {
            let mut b = runner_board();
            let breaker = put(&mut b, "corroder");
            put(&mut b, "mimic");
            put(&mut b, "yog_0");
            put(&mut b, "akamatsu_mem_chip");
            let late = discard(&mut b, "paperclip");
            let extra = (!qualifies).then(|| put(&mut b, "datasucker"));
            grip(&mut b, "sure_gamble", if qualifies { 2 } else { 3 });
            launch(&mut b, print);
            until(&mut b, &[Site("rd")], |b| b.game.run.is_some());
            if let Some(card) = extra {
                b.game.trash_by(Runner, card).unwrap();
                let p = b.game.runner.hand.pop().unwrap();
                b.game.runner.discard.push(p);
            } else {
                hand(&mut b, "sure_gamble");
            }
            let expected = if qualifies { 4 } else { 2 };
            assert_eq!(strength(&b, breaker), expected);
            let p = b.game.take(late).unwrap();
            b.game.runner.hand.push(p);
            install_in_run(&mut b, late);
            assert_eq!(strength(&b, late), 1);
            assert_eq!(strength(&b, breaker), expected);
            complete(&mut b, &[]);
            assert_eq!(strength(&b, breaker), 2);
        }
    }
}

// Legacy:160
#[test]
fn bio_modeled_network_leaves_exactly_one_point_for_net_shield() {
    ruling!(
        [37],
        "Bio-Modeled Network leaves one net damage which Net Shield prevents"
    );
    let mut b = runner_board();
    let bio = put(&mut b, "bio_modeled_network");
    let shield = put(&mut b, "net_shield");
    damage(
        &mut b,
        4,
        Damage::Net,
        &[Card(bio), Card(shield), Branch(true)],
    );
    assert!(has(&b.game.runner.discard, bio) && installed(&b, shield));
    assert_eq!(b.game.runner.credits, 29);
    assert!(b.game.winner.is_none());
}

// Legacy:171
#[test]
fn counter_surveillance_still_charges_after_eater_but_cannot_grant_access() {
    ruling!(
        [44],
        "Counter Surveillance accesses nothing if unable to pay or after Eater; Eater still requires payment"
    );
    for eater in [false, true] {
        let mut b = runner_board();
        let resource = put(&mut b, "counter_surveillance");
        top(&mut b, "project_atlas");
        let mut choices = vec![Site("rd"), Number(2), Branch(true)];
        if eater {
            let breaker = put(&mut b, "eater");
            live(&mut b, "ice_wall", "rd");
            choices.insert(0, Want::BreakWith(breaker));
        }
        b.game.runner.credits = if eater { 3 } else { 1 };
        b.game.runner.tags = 2;
        ability(&mut b, resource);
        exact(&mut b, Action::Runner(Pick::Run("rd".into())));
        complete(&mut b, &choices);
        assert!(b.accesses.is_empty());
        assert!(successful(&b, "rd"));
        assert_eq!(b.game.runner.credits, if eater { 0 } else { 1 });
    }
}

// Legacy:192
#[test]
fn mobius_pays_at_the_second_success_before_the_second_access() {
    ruling!(
        [45],
        "Möbius pays immediately on the second success before the second access"
    );
    let mut b = runner_board();
    let event = launch(&mut b, "mobius");
    let post = 30 - cost(&b, event);
    let mut cash = vec![];
    until(&mut b, &[Branch(true), Answer(true)], |b| {
        if b.game.run.as_ref().is_some_and(|r| r.access.is_some()) {
            cash.push(b.game.runner.credits);
        }
        done(b)
    });
    assert_eq!(cash, [post, post + 4]);
}
mod access;
mod interrupts;

mod mumbad;
mod reboot_events;

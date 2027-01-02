//! Reboot rigs, current printed rules and their interactions with older cards.
use super::super::super::ability as activate;
use super::*;

fn desk() -> Board {
    let mut b = fixture(Runner);
    b.game.serial = 7;
    b.game.runner.credits = 30;
    b.game.corp.credits = 30;
    b.game.runner.clicks = 4;
    b
}

fn clear(b: &mut Board, uid: Uid) {
    b.game.trash(uid).unwrap();
    settle(b);
    complete(b, &[]);
}

// rebootRunner:26
#[test]
fn the_rez_tax_becomes_breaker_money_on_the_same_wall_and_reverts_on_trash() {
    let mut b = desk();
    let wall = install(&mut b, "ice_wall", "rd");
    let chip = put(&mut b, "reboot_molotov");
    assert_eq!(b.game.ice_rez_cost(piece(&b, wall)), Some(3));
    rez(&mut b, wall, 3);
    assert_eq!(piece(&b, chip).id.name(), "reboot_blaze");
    assert_eq!(piece(&b, chip).host, Some(wall));
    assert_eq!(strength(&b, wall), 0);
    assert_eq!(runner::memory(&b.game), 0);
    let breaker = put(&mut b, "corroder");
    encounter(&mut b, "rd");
    assert_eq!(pay::ability(&b.game, breaker), b.game.runner.credits + 1);
    clear(&mut b, wall);
    assert!(has(&b.game.runner.discard, chip));
    assert_eq!(piece(&b, chip).id.name(), "reboot_molotov");
}

// rebootRunner:45
#[test]
fn restricted_memory_delays_the_flip_and_its_discount_expires_at_capacity() {
    let mut b = desk();
    let p = put(&mut b, "reboot_subsidized_processor");
    put(&mut b, "reboot_negative_space");
    let test = hand(&mut b, "corroder");
    assert_eq!(runner::cost(&b.game, piece(&b, test)), 1);
    for _ in 0..4 {
        put(&mut b, "corroder");
    }
    assert_eq!(runner::memory(&b.game), 4);
    assert_eq!(runner::unused_memory(&b.game), 2);
    assert_eq!(piece(&b, p).id.name(), "reboot_subsidized_processor");
    put(&mut b, "reboot_hype");
    put(&mut b, "reboot_hype");
    assert_eq!(piece(&b, p).id.name(), "reboot_borrowed_storage");
    assert_eq!(runner::max_memory(&b.game), 7);
    assert_eq!(runner::cost(&b.game, piece(&b, test)), 2);
}

// rebootRunner:61
#[test]
fn heap_install_permissions_and_chronicle_apply_to_the_additional_cost_after_discount() {
    let mut b = desk();
    identity(&mut b, "reboot_sonia_nahar_steadfast_salvager");
    let chip = put(&mut b, "reboot_chronicle");
    let p = discard(&mut b, "reboot_hype");
    let other = discard(&mut b, "corroder");
    let cost = |b: &Board| runner::extra_cost(&b.game, piece(b, p));
    let menu = b.game.actions();
    let install = Action::Install {
        uid: p,
        cost: 1,
        server: None,
    };
    assert!(menu.contains(&install), "{menu:?}");
    assert!(
        !menu
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..} if *uid==other))
    );
    let n = b.game.runner.credits;
    exact(&mut b, install);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, n - 1);
    assert_eq!(piece(&b, p).id.name(), "reboot_hope");
    assert_eq!(b.game.runner.identity.power, 1);
    deck(&mut b, "hedge_fund", 2);
    attack(&mut b, "rd", &[Access("leave")]);
    assert_eq!(b.accesses, ["rd", "rd"]);
    fire(&mut b, p, Event::Stolen, &[]);
    assert_eq!(piece(&b, p).id.name(), "reboot_hype");
    assert!(has(&b.game.runner.discard, p));
    assert_eq!(cost(&b), 0);
    clear(&mut b, chip);
    assert_eq!(cost(&b), 1);
    cast(&mut b, "modded", &[Card(p)]);
    assert_eq!(piece(&b, p).id.name(), "reboot_hope");
    assert_eq!(b.game.runner.identity.power, 2);
}

// rebootRunner:89
#[test]
fn a_marked_agenda_is_trashed_instead_of_stolen_by_either_source() {
    for termite in [true, false] {
        let mut b = desk();
        identity(&mut b, "reboot_the_horde_defiant_disenfrancistos");
        if termite {
            put(&mut b, "reboot_termite");
        } else {
            b.game.runner.identity.power = 4;
        }
        let target = top(&mut b, "offworld_office");
        attack(&mut b, "rd", &[]);
        assert!(has(&b.game.corp.discard, target));
        assert_eq!(b.game.runner.identity.power, if termite { 1 } else { 5 });
        assert!(b.game.runner.scored.is_empty());
    }
}

// rebootRunner:104
#[test]
fn first_central_trash_and_every_trash_count_different_events() {
    let mut b = desk();
    put(&mut b, "reboot_human_rights_riot");
    put(&mut b, "reboot_glee");
    put(&mut b, "reboot_termite");
    let n = b.game.runner.credits;
    deck(&mut b, "ice_wall", 2);
    hand(&mut b, "hedge_fund");
    let chosen = hand(&mut b, "ice_wall");
    attack(&mut b, "rd", &[Card(chosen)]);
    assert!(has(&b.game.corp.discard, chosen));
    assert_eq!(b.game.runner.credits, n + 3);
    attack(&mut b, "rd", &[]);
    assert_eq!(b.game.runner.credits, n + 4);
}

// rebootRunner:121
#[test]
fn declining_preserves_the_counter_and_spending_the_last_one_still_bottoms_the_card() {
    let mut b = desk();
    let p = put(&mut b, "reboot_refragmenter");
    edit(&mut b, p).power = 1;
    deck(&mut b, "diesel", 3);
    top(&mut b, "hedge_fund");
    let target = top(&mut b, "ice_wall");
    attack(&mut b, "rd", &[Access("leave"), Branch(false)]);
    assert_eq!(piece(&b, p).power, 1);
    assert_eq!(b.game.corp.deck[0].uid, target);
    assert!(b.game.runner.hand.is_empty());
    attack(&mut b, "rd", &[Access("leave"), Branch(true)]);
    assert_eq!(b.game.corp.deck.last().unwrap().uid, target);
    assert!(has(&b.game.runner.discard, p));
    assert_eq!(b.game.runner.hand.len(), 2);
}

// rebootRunner:158
#[test]
fn rezzing_cheap_ice_on_a_central_run_trashes_both_cards_then_jacks_out() {
    let mut b = desk();
    grip(&mut b, "sure_gamble", 3);
    let ice = install(&mut b, "ice_wall", "rd");
    let rig = put(&mut b, "reboot_p4inappl3");
    action(&mut b, Runner);
    b.hold(Corp, "approach-ice");
    b.run("rd");
    complete(&mut b, &[Kind("rez")]);
    assert!(has(&b.game.runner.discard, rig));
    assert!(has(&b.game.corp.discard, ice));
    assert_eq!(b.game.runner.core, 1);
    assert!(!successful(&b, "rd") && b.game.run.is_none());
}

// rebootRunner:171
#[test]
fn temporary_run_credits_expire_alongside_one_power_and_one_core() {
    let mut b = desk();
    grip(&mut b, "sure_gamble", 3);
    let p = put(&mut b, "reboot_stim_graft");
    use_card(&mut b, p, &[Site("archives"), Mode("archives")]);
    assert!(successful(&b, "archives"));
    assert_eq!(b.game.runner.core, 1);
    assert_eq!((piece(&b, p).power, piece(&b, p).credits), (5, 0));
}

// rebootRunner:183
#[test]
fn a_designated_run_survives_the_final_counter_and_self_trash() {
    for server in ["hq", "rd", "archives"] {
        let mut b = desk();
        let p = hand(&mut b, "reboot_calling_card");
        begin_install(&mut b, p);
        complete(&mut b, &[Site(server), Mode(server)]);
        let credits = b.game.runner.credits;
        for _ in 0..3 {
            fire(&mut b, p, Event::TurnStarted, &[]);
        }
        assert!(successful(&b, server));
        assert!(has(&b.game.runner.discard, p));
        assert_eq!(b.game.runner.credits, credits + 6);
    }
}

#[test]
fn a_designated_run_waits_for_trash_protection_and_survives_restore() {
    let mut b = desk();
    let guard = put(&mut b, "fall_guy");
    let card = hand(&mut b, "reboot_calling_card");
    begin_install(&mut b, card);
    complete(&mut b, &[Site("rd"), Mode("rd")]);
    edit(&mut b, card).power = 1;
    let credits = b.game.runner.credits;
    b.game.trigger(card, Event::TurnStarted).unwrap();
    settle(&mut b);
    assert_eq!(piece(&b, card).power, 0);
    assert!(b.game.run.is_none());
    assert_eq!(b.game.runner.credits, credits);
    for side in [Corp, Runner] {
        let view = crate::view::view(&b.game, side, &b.game.actions());
        let reminder = view["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["source"] == b.game.uid(card))
            .unwrap();
        assert_eq!(reminder["server"], "rd");
        assert_eq!(reminder["effectMessage"]["args"]["0"], 6);
    }
    for protect in [false, true] {
        let mut resumed = b.reopen();
        let choice = if protect {
            runner::Choice::Pick(card)
        } else {
            runner::Choice::Pass
        };
        exact(&mut resumed, Action::Runner(choice));
        complete(&mut resumed, &[]);
        assert_eq!(installed(&resumed, guard), !protect);
        assert_eq!(installed(&resumed, card), protect);
        assert!(successful(&resumed, "rd"));
        assert_eq!(resumed.game.runner.credits, credits + 6);
    }
}

// rebootRunner:196
#[test]
fn remodulator_refunds_spent_and_lost_clicks_but_excludes_the_initiating_click() {
    let mut b = desk();
    grip(&mut b, "sure_gamble", 3);
    put(&mut b, "reboot_synaptic_remodulator");
    b.game.runner.clicks = 5;
    b.game.spend(Runner, 1).unwrap();
    start_run(&mut b, "rd");
    b.game.spend(Runner, 1).unwrap();
    b.game.lose_clicks(Runner, 2).unwrap();
    let n = b.game.runner.credits;
    complete(&mut b, &[]);
    assert!(successful(&b, "rd"));
    assert_eq!(b.game.runner.credits, n + 3);
}

// rebootRunner:211
#[test]
fn depletion_trashes_lab_rat_but_a_purged_stable_remains_in_play() {
    let mut b = desk();
    let lab = put(&mut b, "reboot_lab_rat");
    let trojan = put(&mut b, "reboot_trojan_stable");
    let n = b.game.runner.credits;
    assert_eq!(b.game.hand_limit(Runner), 0);
    start(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, n + 5);
    edit(&mut b, trojan).virus = 0;
    for _ in 0..4 {
        b.game.serial += 2;
        start(&mut b);
        complete(&mut b, &[]);
    }
    assert_eq!(b.game.runner.credits, n + 13);
    assert!(has(&b.game.runner.discard, lab));
    assert!(installed(&b, trojan));
    assert_eq!(b.game.hand_limit(Runner), 5);
}

fn usable(b: &Board, uid: Uid) -> bool {
    b.game
        .actions()
        .iter()
        .any(|a| matches!(a,Action::Ability{uid:u,..} if *u==uid))
}

// rebootRunner:228
#[test]
fn the_sixth_central_access_repeats_one_selected_reward_then_stays_spent_on_hq() {
    use trace7_cards::modes::Key::{CorpLoss, Draw, Gain, GainClick, TrashNextAccess};
    for mode in [Gain, Draw, GainClick, CorpLoss, TrashNextAccess] {
        let mut b = desk();
        identity(&mut b, "reboot_the_horde_defiant_disenfrancistos");
        b.game.runner.identity.power = 5;
        let target = top(&mut b, "ice_wall");
        hand(&mut b, "hedge_fund");
        hand(&mut b, "sure_gamble");
        top(&mut b, "diesel");
        start_run(&mut b, "rd");
        until(&mut b, &[], |b| b.game.actions().len() == 5);
        exact(&mut b, Action::Runner(crate::runner::Choice::Mode(mode)));
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.credits, 30 + 2 * i16::from(mode == Gain));
        assert_eq!(
            b.game.runner.hand.len(),
            1 + usize::from(mode == Draw) - usize::from(mode == GainClick)
        );
        assert_eq!(b.game.runner.clicks, 4 + u8::from(mode == GainClick));
        assert_eq!(b.game.corp.credits, 30 - i16::from(mode == CorpLoss));
        assert_eq!(has(&b.game.corp.discard, target), mode == TrashNextAccess);
        assert_eq!(has(&b.game.corp.deck, target), mode != TrashNextAccess);
        assert_eq!(b.game.runner.identity.power, 0);
        attack(&mut b, "hq", &[]);
        assert_eq!(b.game.runner.identity.power, 0);
    }
}

fn agent(b: &mut Board, print: &str) -> Uid {
    let p = hand(b, "reboot_neutralizing_agent");
    begin_install(b, p);
    exact(b, Action::Name(trace7_catalog::id(print).unwrap()));
    complete(b, &[]);
    p
}
const TRASH: Want<'static> = Want::AccessSource("reboot_neutralizing_agent");

// rebootRunner:249
#[test]
fn three_named_access_trashes_score_a_point_and_enable_the_end_turn_draw() {
    let mut b = desk();
    let p = agent(&mut b, "diviner");
    put(&mut b, "reboot_snikr");
    top(&mut b, "diesel");
    deck(&mut b, "hedge_fund", 3);
    for _ in 0..3 {
        let card = top(&mut b, "diviner");
        attack(&mut b, "rd", &[TRASH]);
        assert!(has(&b.game.corp.discard, card));
    }
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.runner.clicks, 1);
    use_card(&mut b, p, &[]);
    assert!(has(&b.game.runner.scored, p));
    assert_eq!(b.game.runner.points, 1);
    if b.game.active == Runner {
        exact(&mut b, Action::EndTurn);
        complete(&mut b, &[]);
    }
    assert_eq!(b.game.runner.hand.len(), 1);
}

// rebootRunner:277
#[test]
fn bagbiter_blocks_connections_but_elysium_keeps_its_counter_through_a_steal() {
    let mut b = desk();
    identity(&mut b, "reboot_dionysus_bagbiter_luxe_larcenist");
    let k = hand(&mut b, "kati_jones");
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(*a,Action::Install{uid,..} if uid==k))
    );
    scored(&mut b, "offworld_office", Runner);
    let p = put(&mut b, "reboot_elysium");
    assert_eq!(piece(&b, p).credits, 1);
    assert_eq!(runner::max_memory(&b.game), 6);
    let agenda = top(&mut b, "offworld_office");
    top(&mut b, "ice_wall");
    attack(&mut b, "rd", &[Access("steal")]);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(piece(&b, p).credits, 1);
}

// rebootRunner:294
#[test]
fn spending_a_program_for_an_extra_access_lets_hype_cash_in_on_the_steal() {
    let mut b = desk();
    put(&mut b, "reboot_furnace");
    let hype = put(&mut b, "reboot_hype");
    let program = put(&mut b, "corroder");
    top(&mut b, "offworld_office");
    top(&mut b, "ice_wall");
    deck(&mut b, "sure_gamble", 4);
    let n = b.game.runner.credits;
    attack(&mut b, "rd", &[Answer(false), Branch(false)]);
    assert!(installed(&b, program) && b.game.runner.scored.is_empty());
    assert_eq!(b.game.runner.credits, n, "declining the first run");
    b.run("rd");
    until(&mut b, &[], |b| {
        b.game.actions().contains(&Action::Select(program))
    });
    exact(&mut b, Action::Select(program));
    complete(&mut b, &[Access("steal")]);
    for card in [hype, program] {
        assert!(has(&b.game.runner.discard, card));
    }
    assert_eq!(b.game.runner.credits, n + 5);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// rebootRunner:314
#[test]
fn three_click_survey_trades_draws_for_credits_as_each_power_is_spent() {
    let mut b = desk();
    let p = put(&mut b, "reboot_cartographer");
    deck(&mut b, "sure_gamble", 12);
    let n = b.game.runner.credits;
    for turn in 0..4 {
        b.game.runner.clicks = 2;
        assert!(!usable(&b, p));
        b.game.runner.clicks = 3;
        b.present();
        activate(&mut b, p);
        assert_eq!(b.game.runner.clicks, 0);
        assert_eq!(b.game.runner.hand.len(), [4, 7, 9, 10][turn]);
        action(&mut b, Runner);
    }
    assert_eq!(b.game.runner.credits, n + 14);
    assert!(has(&b.game.runner.discard, p));
}

// rebootRunner:332
#[test]
fn karim_can_decline_then_exchange_and_zdnet_pays_once_after_a_successful_central() {
    let mut b = desk();
    let karim = put(&mut b, "reboot_karim_hamdan");
    let zd = put(&mut b, "reboot_zdnet_access");
    let t = hand(&mut b, "corroder");
    top(&mut b, "sure_gamble");
    let n = b.game.runner.credits;
    fire(
        &mut b,
        karim,
        Event::TurnStarted,
        &[Answer(false), Branch(false)],
    );
    assert!(has(&b.game.runner.hand, t));
    assert_eq!(b.game.runner.credits, n);
    fire(&mut b, karim, Event::TurnStarted, &[Card(t)]);
    assert!(has(&b.game.runner.discard, t));
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(b.game.runner.credits, n + 1);
    assert!(!usable(&b, zd));
    attack(&mut b, "archives", &[]);
    use_card(&mut b, zd, &[]);
    assert_eq!(b.game.runner.credits, n + 4);
    assert_eq!(piece(&b, zd).credits, 12);
    assert!(!usable(&b, zd));
}

// rebootRunner:357
#[test]
fn marked_ambush_is_trashed_before_its_intrinsic_access_ability() {
    let mut b = desk();
    identity(&mut b, "reboot_the_horde_defiant_disenfrancistos");
    b.game.runner.identity.power = 4;
    let target = top(&mut b, "shock");
    grip(&mut b, "sure_gamble", 3);
    attack(&mut b, "rd", &[]);
    assert!(has(&b.game.corp.discard, target));
    assert_eq!(b.game.runner.hand.len(), 3);
}

// rebootRunner:370
#[test]
fn losing_a_restricted_memory_source_transfers_its_penalty_to_ordinary_memory() {
    let mut b = desk();
    let p = put(&mut b, "reboot_negative_space");
    b.game.runner.tags = 1;
    action(&mut b, Corp);
    launch(&mut b, "bad_times");
    exact(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Memory {
            virus: 0,
            chess: 0,
            utility: 2,
        }),
    );
    complete(&mut b, &[]);
    assert_eq!(runner::max_memory(&b.game), 4);
    assert_eq!(runner::unused_memory(&b.game), 4);
    clear(&mut b, p);
    assert_eq!(runner::max_memory(&b.game), 2);
}

// rebootRunner:381
#[test]
fn first_click_trash_discount_survives_reopening_but_expires_for_the_next_run() {
    let mut b = desk();
    hand(&mut b, "sure_gamble");
    put(&mut b, "reboot_gyrodrive_soles");
    let t = top(&mut b, "pad_campaign");
    let n = b.game.runner.credits;
    attack(&mut b, "rd", &[Access("trash")]);
    assert_eq!(b.game.runner.credits, n - 2);
    assert!(has(&b.game.corp.discard, t));
    top(&mut b, "pad_campaign");
    attack(&mut b, "rd", &[Access("trash")]);
    assert_eq!(b.game.runner.credits, n - 6);
}

// rebootRunner:402
#[test]
fn molotov_flips_but_cannot_attach_to_an_ice_prohibiting_hosts() {
    let mut b = desk();
    let ice = install(&mut b, "tithonium", "rd");
    let p = put(&mut b, "reboot_molotov");
    rez(&mut b, ice, 0);
    assert_eq!(piece(&b, p).id.name(), "reboot_blaze");
    assert_eq!(piece(&b, p).host, None);
    assert_eq!(Some(strength(&b, ice)), piece(&b, ice).id.card().strength);
}

// rebootRunner:410
#[test]
fn a_named_trash_counts_even_when_the_corp_reshuffles_the_campaign_after_restore() {
    let mut b = desk();
    let t = live(&mut b, "marilyn_campaign", "new");
    let server = site(&b, t);
    let p = agent(&mut b, "marilyn_campaign");
    action(&mut b, Runner);
    exact(&mut b, Action::Credit);
    attack(&mut b, &server, &[TRASH, Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.deck, t));
    assert_eq!(piece(&b, p).power, 1);
}
mod patches;

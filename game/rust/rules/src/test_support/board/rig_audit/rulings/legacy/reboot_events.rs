//! Runner-event interactions from tests/engine/rebootRunnerEvents.test.ts.
//! Journal projections for the current and the grouped opening are exercised
//! by the native match tests with authenticated frame reconstruction.
use super::*;

fn board() -> Board {
    let mut b = runner_board();
    b.game.runner.credits = 40;
    b
}

// RebootEvents:22
#[test]
fn created_events_are_removed_after_play_bottoming_or_trash() {
    let mut b = board();
    for (source, target) in [
        ("reboot_stolen_contacts", "easy_mark"),
        ("reboot_fuzzing", "tinkering"),
        ("reboot_smashing_spree", "reboot_demolition_run"),
    ] {
        cast(&mut b, source, &[]);
        let copies: Vec<_> = b
            .game
            .runner
            .hand
            .iter()
            .filter(|p| p.id.name() == target)
            .map(|p| p.uid)
            .collect();
        assert_eq!(copies.len(), 3);
        let [played, stacked, trashed] = copies.try_into().unwrap();
        if target == "easy_mark" {
            let before = b.game.runner.credits;
            play(&mut b, played);
            complete(&mut b, &[]);
            assert_eq!(b.game.runner.credits, before + 3);
            assert!(has(&b.game.runner.removed, played));
        }
        b.game.begin_recording();
        assert!(!b.game.hand_to_deck(stacked, true).unwrap());
        assert!(b.game.activity().events.iter().any(|entry| matches!(
            entry.fact,
            Occurrence::Removed { card, from: crate::Location::Hand, public: true, .. } if card.uid == stacked
        )));
        b.game.trash_by(Runner, trashed).unwrap();
        settle(&mut b);
        let events = &b.game.activity().events;
        let trash = events
            .iter()
            .find(|entry| {
                matches!(
                    entry.fact, Occurrence::Trash { card, .. } if card.uid == trashed
                )
            })
            .unwrap();
        assert!(events.iter().any(|entry| matches!(
            entry.fact,
            Occurrence::Removed { card, from: crate::Location::Hand, public: true, .. }
                if card.uid == trashed && entry.parent == Some(trash.id)
        )));
        for uid in [stacked, trashed] {
            assert!(has(&b.game.runner.removed, uid));
            assert!(!has(&b.game.runner.deck, uid));
            assert!(!has(&b.game.runner.discard, uid));
        }
    }
}

#[test]
fn moshing_accepts_created_cards_as_payment_and_keeps_their_trash_causes_separate() {
    let mut b = board();
    cast(&mut b, "reboot_stolen_contacts", &[]);
    let copies = hand_ids(&b.game.runner.hand);
    cast(
        &mut b,
        "moshing",
        &copies.iter().copied().map(Card).collect::<Vec<_>>(),
    );
    let events = &b.game.activity().events;
    assert_eq!(b.game.runner.hand.len(), 3);
    for uid in copies {
        assert!(has(&b.game.runner.removed, uid));
        assert!(!has(&b.game.runner.discard, uid));
        let trash = events
            .iter()
            .find(|entry| {
                matches!(
                    entry.fact,
                    Occurrence::Trash { card, by: Some(Runner), from: crate::Location::Hand, .. }
                        if card.uid == uid
                )
            })
            .unwrap();
        assert!(events.iter().any(|entry| matches!(
            entry.fact, Occurrence::Removed { card, .. }
                if card.uid == uid && entry.parent == Some(trash.id)
        )));
    }
}

#[test]
fn damage_removes_a_created_event_but_still_trashes_it_for_aniccam() {
    let mut b = board();
    put(&mut b, "aniccam");
    // Start a fresh turn's damage case without spending Aniccam's first
    // event trigger on the event that created these copies.
    for _ in 0..2 {
        b.game
            .create_event(crate::id("easy_mark").unwrap())
            .unwrap();
    }
    let drawn = b.game.runner.deck[0].uid;
    let mut b = b.reopen();
    b.game.begin_recording();
    damage(&mut b, 1, Damage::Net, &[]);
    let events = &b.game.activity().events;
    let (hit, lost) = events
        .iter()
        .find_map(|entry| match &entry.fact {
            Occurrence::Damage { lost, .. } if lost.len() == 1 => Some((entry.id, lost[0].uid)),
            _ => None,
        })
        .unwrap();
    assert!(events.iter().any(|entry| matches!(
        entry.fact,
        Occurrence::Removed { card, from: crate::Location::Hand, public: true, .. }
            if card.uid == lost && entry.parent == Some(hit)
    )));
    let runner = &b.game.runner;
    assert!(has(&runner.removed, lost));
    assert!(!has(&runner.discard, lost));
    assert!(has(&runner.hand, drawn));
    assert_eq!(runner.hand.len(), 2);
}

#[test]
fn damage_preserves_chosen_loss_order_across_heap_and_removal() {
    let mut b = board();
    cast(&mut b, "reboot_stolen_contacts", &[]);
    let created = b.game.runner.hand[0].uid;
    let ordinary = hand(&mut b, "easy_mark");
    b.game.begin_recording();
    b.game
        .suffer_damage_with(2, Damage::Meat, &[created, ordinary], None, Corp)
        .unwrap();
    assert!(b.game.activity().events.iter().any(|entry| matches!(
        &entry.fact,
        Occurrence::Damage { lost, .. }
            if lost.iter().map(|card| card.uid).collect::<Vec<_>>() == [created, ordinary]
    )));
    let runner = &b.game.runner;
    assert!(has(&runner.discard, ordinary));
    assert!(!has(&runner.discard, created));
    assert!(has(&runner.removed, created));
    assert!(!has(&runner.removed, ordinary));
}

// RebootEvents:45
#[test]
fn mako_hosts_before_the_deal_then_transfers_purges_declines_and_spends_all_viruses() {
    use crate::test_support::board::identity::{deal, start as open_turn};
    let mut b = deal(
        "mako",
        "reboot_mako_shuusei_black_sheep",
        "history:reboot-new_normal:",
    );
    for name in [
        "reboot_market_disruption",
        "reboot_bad_seed",
        "reboot_fuzzing",
        "reboot_for_the_laughs",
        "reboot_downsizing",
    ] {
        let offers = b.game.actions();
        assert!(
            b.game
                .hosted
                .iter()
                .all(|p| !offers.contains(&Action::Name(p.id)))
        );
        assert!(b.game.runner.hand.is_empty());
        exact(&mut b, Action::Name(crate::id(name).unwrap()));
    }
    assert_eq!(b.game.hosted.len(), 5);
    assert!(b.game.hosted.iter().all(|p| !p.faceup));
    let event = b.game.hosted[0].uid;
    assert!(
        !crate::view::view(&b.game, Corp, &b.game.actions())
            .to_string()
            .contains("reboot_market_disruption")
    );
    open_turn(&mut b, Runner);
    attack(&mut b, "archives", &[]);
    assert!(b.game.has_purge_effect());
    let ground = put(&mut b, "virus_breeding_ground");
    edit(&mut b, ground).virus = 1;
    let me = b.game.runner.identity.uid;
    ability(&mut b, ground);
    complete(&mut b, &[Card(me)]);
    assert_eq!(b.game.runner.identity.virus, 2);
    b.game.purge().unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner_state.purged_counters, 2);
    assert_eq!(b.game.runner.identity.virus, 0);
    assert_eq!(b.game.hosted.len(), 5);
    b.game.runner.identity.virus = 3;
    attack(&mut b, "archives", &[]);
    assert_eq!(b.game.runner.identity.virus, 4);
    let corp = b.game.corp.credits;
    attack(&mut b, "archives", &[Card(event)]);
    assert_eq!(b.game.runner.identity.virus, 0);
    assert_eq!(b.game.corp.credits, corp - 2);
    assert!(has(&b.game.runner.removed, event));
}

// RebootEvents:119
#[test]
fn only_the_first_central_each_turn_charges_the_current_before_the_steal_payout() {
    let mut b = board();
    let uid = cast(&mut b, "reboot_on_the_trail", &[]);
    let before = b.game.runner.credits;
    for turn in 1..=3 {
        b.game.this_turn.successful.clear();
        b.game.serial += 2;
        b.game.runner.clicks = 4;
        for _ in 0..2 {
            attack(&mut b, "archives", &[]);
            assert_eq!(
                b.game.runner.credits,
                before + if turn == 3 { 3 } else { 0 }
            );
        }
    }
    assert_eq!(piece(&b, uid).id.name(), "reboot_moment_of_truth");
    hand(&mut b, "offworld_office");
    attack(&mut b, "hq", &[]);
    assert_eq!(b.game.runner.credits, before + 10);
    let front = b.game.runner.discard.iter().find(|p| p.uid == uid).unwrap();
    assert_eq!(front.id.name(), "reboot_on_the_trail");
}

// RebootEvents:140
#[test]
fn the_breaker_install_requires_the_reversed_event_to_remain_in_play() {
    let mut b = board();
    let event = cast(&mut b, "reboot_futureproofing", &[Site("hq")]);
    assert!(successful(&b, "hq"));
    assert_eq!(piece(&b, event).id.name(), "reboot_epiph4ny");
    assert!(installed(&b, event));
    b.game.runner.credits = 0;
    let gamble = hand(&mut b, "sure_gamble");
    assert!(!playable(&b, gamble));
    let breaker = hand(&mut b, "corroder");
    play(&mut b, breaker);
    complete(&mut b, &[]);
    assert!(installed(&b, breaker));
    assert_eq!(piece(&b, event).credits, 5);
    b.game.trash(event).unwrap();
    settle(&mut b);
    assert_eq!(
        b.game
            .runner
            .discard
            .iter()
            .find(|p| p.uid == event)
            .unwrap()
            .id
            .name(),
        "reboot_futureproofing"
    );
}

// RebootEvents:158
#[test]
fn cloudburst_can_be_declined_and_its_strength_bonus_leaves_with_the_host() {
    let mut b = board();
    let target = top(&mut b, "reboot_gs_sherman_m3");
    let ordinary = top(&mut b, "corroder");
    let initial = piece(&b, target).id.card().strength.unwrap();
    cast(&mut b, "reboot_cloudburst", &[]);
    assert!(has(&b.game.runner.deck, target));
    let event = launch(&mut b, "reboot_cloudburst");
    until(&mut b, &[], |b| offered(b, target).is_some());
    assert!(offered(&b, ordinary).is_none());
    complete(&mut b, &[Card(target)]);
    assert!(installed(&b, target));
    assert_eq!(piece(&b, event).host, Some(target));
    assert_eq!(strength(&b, target), initial + 1);
    b.game.trash(target).unwrap();
    settle(&mut b);
    assert!(has(&b.game.runner.discard, event));
}

// RebootEvents:170
#[test]
fn the_mixer_can_bottom_its_own_draw_and_all_three_events_recur_on_score() {
    let mut b = board();
    let mixer = hand(&mut b, "reboot_company_mixer");
    let q = b.game.runner.deck[0].uid;
    let size = b.game.runner.hand.len();
    let dots = discard(&mut b, "reboot_connect_the_dots");
    let laughs = discard(&mut b, "reboot_for_the_laughs");
    play(&mut b, mixer);
    complete(&mut b, &[Card(q)]);
    assert_eq!(b.game.runner.deck.last().unwrap().uid, q);
    assert_eq!(b.game.runner.hand.len(), size);
    runner::notify(&mut b.game, Event::Scored).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    for uid in [mixer, dots, laughs] {
        assert!(has(&b.game.runner.hand, uid));
    }
}

#[test]
fn simultaneous_heap_recursions_preserve_the_score_window_and_each_copy() {
    let mut b = board();
    let first = discard(&mut b, "reboot_for_the_laughs");
    let second = discard(&mut b, "reboot_for_the_laughs");
    runner::notify(&mut b.game, Event::Scored).unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.offers().len(), 2);
    for uid in [first, second] {
        let mut branch = b.reopen();
        let handle = branch.game.uid(uid);
        branch.choose(|a| a["card"] == handle && a["trigger"] == "score");
        assert!(has(&branch.game.runner.hand, first));
        assert!(has(&branch.game.runner.hand, second));
    }
}

// RebootEvents:182
#[test]
fn repurpose_cannot_start_until_three_installs_can_be_trashed_together() {
    let mut b = board();
    let event = hand(&mut b, "reboot_repurpose");
    let a = put(&mut b, "corroder");
    let c = put(&mut b, "gordian_blade");
    assert!(!playable(&b, event));
    let m = put(&mut b, "mimic");
    assert!(playable(&b, event));
    let keep = put(&mut b, "daily_casts");
    let size = b.game.runner.hand.len();
    play(&mut b, event);
    complete(&mut b, &[Card(a), Card(c), Card(m)]);
    assert_eq!(b.game.runner.hand.len(), size + 6);
    assert_eq!(hand_ids(&b.game.rig), [keep]);
}

// RebootEvents:196
#[test]
fn all_four_terminal_run_choices_resume_and_the_last_one_ends_the_action_phase() {
    let mut b = board();
    b.kind("credit");
    launch(&mut b, "reboot_by_popular_demand");
    let mut choices = 0;
    let mut successes = Vec::new();
    for _ in 0..60 {
        if b.game.active != Runner
            || (b.game.runner.clicks == 0
                && b.game.run.is_none()
                && b.game.runner.resolving.is_empty())
        {
            break;
        }
        let run = Action::Runner(Pick::Run("archives".into()));
        if b.game.actions().contains(&run) {
            choices += 1;
            exact(&mut b, run);
        } else {
            step(&mut b, &[]);
        }
        // Smart may already have passed through discard and opened the next turn.
        for event in &b.game.activity().events {
            if let Occurrence::SuccessfulRun(server) = &event.fact {
                successes.push(server.clone());
            }
        }
    }
    assert_eq!(choices, 4);
    assert_eq!(successes, ["archives"; 4]);
    assert_eq!(b.game.runner.clicks, 0);
}

// RebootEvents:215
#[test]
fn neither_income_nor_the_install_discount_counts_the_rd_root() {
    let mut b = board();
    put(&mut b, "r_d_interface");
    install(&mut b, "red_herrings", "rd");
    complete(&mut b, &[]);
    let dots = hand(&mut b, "reboot_connect_the_dots");
    let size = b.game.runner.hand.len();
    let price = cost(&b, dots);
    let credits = b.game.runner.credits;
    play(&mut b, dots);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, credits - price + 2);
    assert_eq!(b.game.runner.hand.len(), size);
    let hw = top(&mut b, "hq_interface");
    cast(&mut b, "reboot_reverse_engineering", &[]);
    assert!(has(&b.game.runner.deck, hw));
    let event = launch(&mut b, "reboot_reverse_engineering");
    let before = b.game.runner.credits;
    complete(&mut b, &[Card(hw)]);
    assert!(installed(&b, hw));
    assert_eq!(before - b.game.runner.credits, cost(&b, hw) - 2);
    assert!(has(&b.game.runner.discard, event));
}

// RebootEvents:235
#[test]
fn only_the_first_access_in_hq_can_trash_for_free() {
    let mut b = board();
    put(&mut b, "hq_interface");
    let pair = [(); 2].map(|_| hand(&mut b, "hedge_fund"));
    cast(
        &mut b,
        "reboot_for_the_laughs",
        &[Want::AccessSource("reboot_for_the_laughs")],
    );
    assert_eq!(
        pair.into_iter()
            .filter(|p| has(&b.game.corp.discard, *p))
            .count(),
        1
    );
}

// RebootEvents:247
#[test]
fn multitasking_discounts_each_install_but_both_menus_exclude_programs() {
    let mut b = board();
    let hw = hand(&mut b, "hq_interface");
    let res = hand(&mut b, "daily_casts");
    let prog = hand(&mut b, "corroder");
    cast(&mut b, "reboot_multitasking", &[Site("hq")]);
    assert!(has(&b.game.runner.hand, hw) && has(&b.game.runner.hand, res));
    launch(&mut b, "reboot_multitasking");
    for uid in [hw, res] {
        until(&mut b, &[Site("hq")], |b| offered(b, uid).is_some());
        assert!(offered(&b, prog).is_none());
        let before = b.game.runner.credits;
        take(&mut b, uid);
        until(&mut b, &[], |b| installed(b, uid));
        assert_eq!(before - b.game.runner.credits, cost(&b, uid) - 2);
    }
    complete(&mut b, &[]);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"; 2]);
}

// RebootEvents:263
#[test]
fn stakeout_takes_the_run_for_free_and_charges_only_the_chosen_nonrun() {
    for credits in [1, 2] {
        let mut b = board();
        let run = top(&mut b, "dirty_laundry");
        let other = top(&mut b, "easy_mark");
        let missed = top(&mut b, "corroder");
        b.game.runner.credits = credits;
        cast(&mut b, "reboot_stakeout", &[Card(other)]);
        assert!(has(&b.game.runner.hand, run));
        assert!(has(&b.game.runner.hand, other));
        assert!(has(&b.game.runner.deck, missed));
        assert_eq!(b.game.runner.credits, credits - 1);
    }
}

// RebootEvents:277
#[test]
fn bad_seed_targets_facedown_ice_downsizing_taxes_twice_and_monday_needs_an_empty_bank() {
    let mut b = board();
    let ice = install(&mut b, "ice_wall", "rd");
    cast(&mut b, "reboot_bad_seed", &[Card(ice)]);
    assert_eq!(piece(&b, ice).virus, 1);
    assert!(!piece(&b, ice).rezzed);
    cast(&mut b, "reboot_downsizing", &[]);
    let before = b.game.corp.credits;
    for event in [Event::Advanced, Event::Purged] {
        runner::notify(&mut b.game, event).unwrap();
        settle(&mut b);
        complete(&mut b, &[]);
    }
    assert_eq!(b.game.corp.credits, before - 2);
    let monday = cast(&mut b, "reboot_blue_monday", &[]);
    assert_eq!(b.game.runner.credits, 3);
    start(&mut b);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, monday));
    b.game.runner.credits = 0;
    start(&mut b);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.hand, monday));
}

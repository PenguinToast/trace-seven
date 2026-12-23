use super::*;
use crate::{
    id,
    test_support::{install, restore, table},
};

fn play(g: &mut Game, name: &str) -> Uid {
    let p = &mut g.runner.hand[0];
    p.id = id(name).unwrap();
    let uid = p.uid;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid:id,..}|Action::Play{uid:id,..} if *id==uid))
        .unwrap();
    g.apply(action).unwrap();
    uid
}

fn advance(g: &mut Game) {
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.phase, Phase::Action);
}

#[test]
fn adding_power_does_not_spend_the_once_per_turn_paid_ability() {
    let mut g = table();
    let uid = install(&mut g, "temple_of_the_liberated_mind");
    let gain = Action::Ability { uid, index: 1 };
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert!(g.actions().contains(&gain));
    let mut g = restore(&g);
    g.apply(gain.clone()).unwrap();
    assert_eq!(g.runner.clicks, 4);
    assert_eq!(g.piece(uid).unwrap().power, 0);
    g.piece_mut(uid).unwrap().power = 1;
    g.side = Runner;
    assert!(!g.actions().contains(&gain));
}

#[test]
fn two_click_draws_spend_counters_and_trash_the_source_on_the_last_payment() {
    let mut g = table();
    let uid = install(&mut g, "dr_nuka_vrolyck");
    g.trigger(uid, Event::Installed).unwrap();
    g.settle().unwrap();
    let before = g.runner.hand.len();
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 1);
    advance(&mut g);
    let mut g = restore(&g);
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(g.runner.hand.len(), before + 6);
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
}

#[test]
fn genetics_counts_damage_instances_across_a_saved_checkpoint() {
    let mut g = table();
    install(&mut g, "synthetic_blood");
    install(&mut g, "gene_conditioning_shoppe");
    for (n, draws) in [(2, 1), (1, 1), (1, 0)] {
        let before = g.runner.hand.len();
        g.damage(n, trace7_cards::behavior::Damage::Net).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.hand.len(), before - n + draws);
        g = restore(&g);
    }
}

#[test]
fn stack_search_replays_the_shuffled_result_and_discounted_install_without_an_extra_click() {
    let mut g = table();
    install(&mut g, "dzmz_optimizer");
    g.successful.push("archives".into());
    let mut ids = Vec::new();
    for (p, name) in g.runner.deck.iter_mut().zip(["unity", "carmen", "carmen"]) {
        p.id = id(name).unwrap();
        ids.push(p.uid);
    }
    let event = play(&mut g, "mutual_favor");
    assert_eq!(
        g.actions(),
        vec![
            Action::Runner(Choice::Reveal(ids[1])),
            Action::Runner(Choice::Reveal(ids[2])),
            Action::Runner(Choice::Reveal(ids[0])),
            Action::Runner(Choice::Decline),
        ]
    );
    assert!(g.runner.discard.is_empty());
    assert_eq!(g.runner.resolving[0].uid, event);
    let random = g.random_index;
    g = restore(&g);
    g.apply(Action::Runner(Choice::Reveal(ids[2]))).unwrap();
    assert!(g.random_index > random);
    let random = g.random_index;
    let credits = g.runner.credits;
    let old_handle = g.piece(ids[2]).unwrap().handle;
    g = restore(&g);
    assert_eq!(
        g.actions(),
        vec![
            Action::Runner(Choice::Install(true)),
            Action::Runner(Choice::Install(false))
        ]
    );
    let mut declined = g.clone();
    declined
        .apply(Action::Runner(Choice::Install(false)))
        .unwrap();
    assert!(
        declined
            .runner
            .hand
            .iter()
            .any(|p| p.uid == ids[2] && !p.faceup)
    );
    assert_eq!(declined.runner.credits, credits);
    g.apply(Action::Runner(Choice::Install(true))).unwrap();
    assert_eq!(g.runner.discard[0].uid, event);
    assert!(g.runner.resolving.is_empty());
    let program = g.rig.last().unwrap();
    assert_eq!(program.uid, ids[2]);
    assert_eq!(program.handle, old_handle);
    let printed = program.id.card().cost.unwrap();
    assert_eq!(g.runner.credits, credits - (printed - 3).max(0));
    assert_eq!(printed_cost(&g, program.id), printed - 2);
    assert_eq!(g.random_index, random);
    assert_eq!(g.runner.clicks, 3);
}

#[test]
fn selected_programs_and_payment_wait_for_commit() {
    let mut g = table();
    let old: Vec<_> = (0..4).map(|_| install(&mut g, "unity")).collect();
    assert_eq!(memory(&g), max_memory(&g));
    let before = g.runner.credits;
    let incoming = play(&mut g, "cleaver");
    assert!(!g.actions().contains(&Action::Runner(Choice::Keep)));
    assert!(g.apply(Action::Runner(Choice::Keep)).is_err());
    g.apply(Action::Runner(Choice::Replace(old[0]))).unwrap();
    g = restore(&g);
    assert_eq!(g.rig.len(), old.len());
    assert_eq!(g.runner.credits, before);
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Replace(old[0])))
    );
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    let p = g.rig.last().unwrap();
    assert_eq!(p.uid, incoming);
    assert_eq!(g.runner.credits, before - p.id.card().cost.unwrap());
    assert_eq!(g.runner.discard[0].uid, old[0]);
    assert_eq!(g.runner.clicks, 3);
}

#[test]
fn only_unattempted_centrals_are_offered_on_the_paid_run() {
    let mut g = table();
    g.ran.push("rd".into());
    let uid = play(&mut g, "red_team");
    advance(&mut g);
    let activation = Action::Ability { uid, index: 0 };
    let mut exhausted = g.clone();
    exhausted.ran.extend(["hq".into(), "archives".into()]);
    assert!(!exhausted.actions().contains(&activation));
    g.apply(activation).unwrap();
    assert_eq!(
        g.actions(),
        vec![
            Action::Runner(Choice::Run("hq".into())),
            Action::Runner(Choice::Run("archives".into()))
        ]
    );
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Run("hq".into()))).unwrap();
    assert_eq!(g.run.as_ref().unwrap().source, Some(uid));
    assert_eq!(g.piece(uid).unwrap().credits, 12);
    assert_eq!(g.runner.clicks, 2);
}

#[test]
fn hosted_credit_payout_is_once_per_turn_and_trashes_only_when_empty() {
    let mut g = table();
    let uid = play(&mut g, "telework_contract");
    let credits = g.runner.credits;
    assert_eq!(g.piece(uid).unwrap().credits, 9);
    let payout = Action::Ability { uid, index: 0 };
    for turn in 1..=3 {
        advance(&mut g);
        g.apply(payout.clone()).unwrap();
        g = restore(&g);
        assert_eq!(g.runner.credits, credits + turn * 3);
        assert_eq!(g.piece(uid).unwrap().credits, 9 - turn * 3);
        assert_eq!(g.runner.discard.iter().any(|p| p.uid == uid), turn == 3);
        if turn < 3 {
            advance(&mut g);
            assert!(!g.actions().contains(&payout));
            g.serial += 2;
            g.phase = Phase::Response;
        }
    }
}

#[test]
fn hardware_loss_interrupts_other_seat_until_a_minimal_set_is_committed() {
    let mut g = table();
    let old: Vec<_> = (0..6).map(|_| install(&mut g, "unity")).collect();
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.phase = Phase::Response;
    assert!(enforce_memory(&mut g));
    g.apply(Action::Runner(Choice::Trash(old[0]))).unwrap();
    g = restore(&g);
    assert_eq!(g.rig.len(), 6);
    assert!(!g.actions().contains(&Action::Runner(Choice::Trash(old[0]))));
    g.apply(Action::Runner(Choice::Trash(old[1]))).unwrap();
    assert_eq!(g.rig.len(), 4);
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn virus_install_orders_survive_interrupt_and_derez_only_after_the_third_counter() {
    for own_first in [false, true] {
        let mut g = table();
        let ice = install(&mut g, "palisade");
        let resource = install(&mut g, "cookbook");
        let program = play(&mut g, "tranquilizer");
        g = restore(&g);
        g.apply(Action::Runner(Choice::Host(ice))).unwrap();
        let first = if own_first { program } else { resource };
        assert_eq!(
            g.actions(),
            vec![
                Action::Runner(Choice::Order(program)),
                Action::Runner(Choice::Order(resource))
            ]
        );
        g.apply(Action::Runner(Choice::Order(first))).unwrap();
        assert_eq!(g.piece(program).unwrap().virus, i16::from(own_first));
        g = restore(&g);
        g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
        assert_eq!(g.piece(program).unwrap().virus, 2);
        assert!(g.piece(ice).unwrap().rezzed);
        assert_eq!(g.phase, Phase::Response);
        g.phase = Phase::Start;
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.piece(program).unwrap().virus, 3);
        assert!(!g.piece(ice).unwrap().rezzed);
        g.trash(ice).unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == program));
    }
}

#[test]
fn score_can_suspend_corp_priority_through_grip_install_host_and_memory() {
    let mut g = table();
    install(&mut g, "pantograph");
    install(&mut g, "unity");
    let ice = install(&mut g, "palisade");
    g.runner.hand[0].id = id("botulus").unwrap();
    let incoming = g.runner.hand[0].uid;
    let cost = g.runner.hand[0].id.card().cost.unwrap();
    g.runner.credits = cost - 1;
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.phase = Phase::Response;
    notify(&mut g, Event::Scored).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, cost);
    assert_eq!(
        g.actions(),
        vec![
            Action::Runner(Choice::Pick(incoming)),
            Action::Runner(Choice::Pass)
        ]
    );
    for choice in [Choice::Pick(incoming), Choice::Host(ice), Choice::Keep] {
        g = restore(&g);
        g.apply(Action::Runner(choice)).unwrap();
    }
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.phase, Phase::Response);
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.runner.clicks, 4);
    assert_eq!(g.piece(incoming).unwrap().host, Some(ice));
    assert_eq!(g.piece(incoming).unwrap().virus, 1);
}

#[test]
fn swapping_ice_across_servers_preserves_the_physical_host_and_its_counters() {
    let mut g = table();
    g.runner.identity.id = id("tao_salonga_telepresence_magician").unwrap();
    let a = install(&mut g, "palisade");
    let b = install(&mut g, "bran_1_0");
    let outer = g.servers[0].ice.pop().unwrap();
    g.servers[1].ice.push(outer);
    let program = install(&mut g, "botulus");
    g.piece_mut(program).unwrap().host = Some(a);
    g.piece_mut(program).unwrap().virus = 2;
    g.phase = Phase::Response;
    notify(&mut g, Event::Stolen).unwrap();
    g.settle().unwrap();
    let mut smart = g.clone();
    smart.manual_windows = [false; 2];
    smart.apply(Action::Runner(Choice::Pick(a))).unwrap();
    assert!(smart.runner_pending.is_none());
    assert_eq!(smart.servers[0].ice[0].uid, b);
    assert_eq!(smart.servers[1].ice[0].uid, a);
    g.apply(Action::Runner(Choice::Pick(a))).unwrap();
    g = restore(&g);
    assert_eq!(g.actions(), vec![Action::Runner(Choice::Pick(b))]);
    g.apply(Action::Runner(Choice::Pick(b))).unwrap();
    assert_eq!(g.servers[0].ice[0].uid, b);
    assert_eq!(g.servers[1].ice[0].uid, a);
    assert_eq!(g.piece(program).unwrap().host, Some(a));
    assert_eq!(g.piece(program).unwrap().virus, 2);
}

#[test]
fn declining_access_income_preserves_the_once_per_turn_offer() {
    let mut g = table();
    g.runner.identity.id = id("zahya_sadeghi_versatile_smuggler").unwrap();
    install(&mut g, "docklands_pass");
    let initial = g.runner.credits;
    for (round, yes) in [false, true, false].into_iter().enumerate() {
        if round != 0 {
            advance(&mut g);
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass_run(&mut g);
        if round < 2 {
            g = restore(&g);
            assert!(
                matches!(g.runner_pending,Some(Pending::AccessCredits{amount,..}) if usize::try_from(amount).unwrap()==2-round)
            );
            if round == 0 {
                let mut accept = g.clone();
                accept.apply(Action::Runner(Choice::Confirm(true))).unwrap();
                assert_eq!(accept.runner.credits, initial + 2);
            }
            g.apply(Action::Runner(Choice::Confirm(yes))).unwrap();
        }
        assert_eq!(g.runner.credits, initial + i16::from(round != 0));
        assert_eq!(
            g.runner.identity.used,
            if round == 0 { None } else { Some(g.serial) }
        );
        assert_eq!(g.phase, Phase::Response);
    }
}

#[test]
fn single_program_review_survives_host_choice_then_expires() {
    let mut g = table();
    g.manual_windows[Runner as usize] = false;
    g.runner_state.review_programs = true;
    // Smart timing automatically selects a lone host.
    let other = install(&mut g, "tithe");
    let ice = install(&mut g, "palisade");
    let old = install(&mut g, "unity");
    let old_handle = g.runner.hand[0].handle;
    let uid = play(&mut g, "botulus");
    assert_eq!(
        g.actions(),
        [other, ice].map(|host| Action::Runner(Choice::Host(host)))
    );
    assert!(g.runner_state.review_programs);
    g = restore(&g);
    g.apply(Action::Runner(Choice::Host(ice))).unwrap();
    assert!(!g.runner_state.review_programs);
    g.apply(Action::Runner(Choice::Replace(old))).unwrap();
    assert_eq!(g.phase, Phase::Response);
    assert_eq!(g.piece(uid).unwrap().handle, old_handle);
    assert_eq!(g.piece(uid).unwrap().host, Some(ice));
    advance(&mut g);
    play(&mut g, "cleaver");
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn damage_trash_draw_resolves_before_the_next_name_is_requested() {
    let mut g = table();
    let print = id("steelskin_scarring").unwrap();
    g.runner.hand.truncate(1);
    g.runner.hand[0].id = print;
    g.runner.points = 3;
    g.successful_last_turn = true;
    g.corp.credits = 12;
    let operation = operation(&mut g, "complete_image");
    assert!(g.corp.discard.is_empty());
    assert_eq!(g.corp.resolving[0].uid, operation);
    g.apply(Action::Name(print)).unwrap();
    assert_eq!(g.side, Runner);
    assert!(g.runner.hand.is_empty());
    assert!(matches!(
        g.runner_pending,
        Some(Pending::TrashReward {
            reward: Effect::Draw(2),
            ..
        })
    ));
    g = restore(&g);
    g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.runner.hand.len(), 2);
    g.apply(Action::Name(print)).unwrap();
    assert!(g.winner.is_none());
    // Complete Image is Terminal. Its final naming choice ends the action phase.
    assert_eq!(g.phase, Phase::End);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.corp.clicks, 0);
    assert_eq!(g.corp.discard[0].uid, operation);
    assert!(g.corp.resolving.is_empty());
}

#[test]
fn repeated_mark_is_public_reused_and_consumes_only_one_random_draw() {
    let mut g = table();
    let before = g.random_index;
    play(&mut g, "carpe_diem");
    let mark = g.runner_state.mark.clone().unwrap();
    assert!(matches!(mark.as_str(), "hq" | "rd" | "archives"));
    assert_eq!(g.random_index, before + 1);
    g = restore(&g);
    g.apply(Action::Runner(Choice::Confirm(false))).unwrap();
    advance(&mut g);
    let event = play(&mut g, "carpe_diem");
    assert_eq!(g.random_index, before + 1);
    g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
    let run = g.run.as_ref().unwrap();
    assert_eq!(run.server, mark);
    assert_eq!(run.source, Some(event));
    assert_eq!(g.runner.resolving[0].uid, event);
    g = restore(&g);
    pass_run(&mut g);
    assert!(g.run.is_none());
    assert!(g.runner.resolving.is_empty());
    assert_eq!(g.runner.discard.last().unwrap().uid, event);
}

#[test]
fn retained_breakers_fund_the_install_after_program_replacement() {
    let mut g = table();
    let breaker = install(&mut g, "unity");
    let others: Vec<_> = (0..3).map(|_| install(&mut g, "fermenter")).collect();
    let print = id("principia").unwrap();
    g.runner.credits = print.card().cost.unwrap() - 1;
    play(&mut g, "principia");
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Replace(breaker)))
    );
    assert!(g.apply(Action::Runner(Choice::Replace(breaker))).is_err());
    g.apply(Action::Runner(Choice::Replace(others[1]))).unwrap();
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert!(g.rig.iter().any(|p| p.uid == breaker));
}

#[test]
fn run_start_threshold_pays_out_and_trashes_before_drawing() {
    let mut g = table();
    let uid = play(&mut g, "side_hustle");
    assert_eq!(g.piece(uid).unwrap().credits, 1);
    advance(&mut g);
    g.piece_mut(uid).unwrap().credits = 5;
    let (hand, credits) = (g.runner.hand.len(), g.runner.credits);
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(g.runner.hand.len(), hand + 1);
    assert_eq!(g.runner.credits, credits + 6);
    assert_eq!(g.runner.discard.last().unwrap().uid, uid);
    assert!(g.run.is_some());
}

#[test]
fn double_events_require_two_clicks_and_a_grip_discard_is_not_a_trash() {
    let mut g = table();
    g.runner.clicks = 1;
    g.runner.hand[0].id = id("lucky_find").unwrap();
    let uid = g.runner.hand[0].uid;
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Play{uid:offered,..} if *offered==uid))
    );
    g.runner.clicks = 2;
    play(&mut g, "lucky_find");
    assert_eq!(g.runner.clicks, 0);
    advance(&mut g);
    let credits = g.runner.credits;
    g.draw(Runner, 2).unwrap();
    g.runner.hand[0].id = id("strike_fund").unwrap();
    let uid = g.runner.hand[0].uid;
    g.apply(Action::EndTurn).unwrap();
    g.apply(Action::Discard(uid)).unwrap();
    assert_eq!(g.phase, Phase::End);
    assert_eq!(g.runner.credits, credits);
}

fn operation(g: &mut Game, name: &str) -> Uid {
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.phase = Phase::Action;
    g.corp.clicks = 3;
    let p = &mut g.corp.hand[0];
    p.id = id(name).unwrap();
    let uid = p.uid;
    let cost = p.id.card().cost.unwrap();
    g.apply(Action::Play { uid, cost }).unwrap();
    uid
}

#[test]
fn publicity_funds_each_run_without_increasing_the_runner_pool() {
    let mut g = table();
    g.corp.credits = 9;
    let uid = operation(&mut g, "vulture_fund");
    assert_eq!(g.corp.discard[0].uid, uid);
    assert_eq!(g.corp.credits, 16);
    assert_eq!(g.bad_pub, 1);
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    let pool = g.runner.credits;
    for action in 0..2 {
        if action != 0 {
            advance(&mut g);
        }
        g.apply(Action::Run("hq".into())).unwrap();
        assert_eq!(g.run.as_ref().unwrap().credits, 1);
        run::payment(&mut g, 1).unwrap();
        assert_eq!(g.runner.credits, pool);
        pass_run(&mut g);
        assert!(g.run.is_none());
    }
}

fn pass_run(g: &mut Game) {
    for _ in 0..32 {
        if g.phase != Phase::Run {
            return;
        }
        let leave = Action::Encounter(run::Choice::Leave);
        let action = if g.actions().contains(&leave) {
            leave
        } else {
            Action::Continue
        };
        g.apply(action).unwrap();
    }
    panic!("run did not reach a decision")
}

#[test]
fn returning_ice_trashes_hosted_programs_then_allows_a_separate_run() {
    let mut g = table();
    let ice = install(&mut g, "palisade");
    let host = g.piece(ice).unwrap().handle;
    let p = install(&mut g, "botulus");
    g.piece_mut(p).unwrap().host = Some(ice);
    let root = install(&mut g, "pad_campaign");
    g.runner.hand[0].id = id("reprise").unwrap();
    assert!(!g.can_play(g.runner.hand[0].id));
    g.stolen_this_turn = true;
    let event = play(&mut g, "reprise");
    assert_eq!(g.runner_state.played_run, Some(g.serial));
    assert_eq!(
        g.actions(),
        [ice, root].map(|uid| Action::Runner(Choice::Pick(uid)))
    );
    g = restore(&g);
    g.apply(Action::Runner(Choice::Pick(ice))).unwrap();
    let moved = g.corp.hand.last().unwrap();
    assert_eq!(moved.uid, ice);
    assert_ne!(moved.handle, host);
    assert!(!moved.rezzed && !moved.runner_seen);
    assert_eq!(g.runner.discard[0].uid, p);
    assert!(!g.trashed_corp_this_turn);
    g = restore(&g);
    let mut declined = g.clone();
    declined
        .apply(Action::Runner(Choice::Confirm(false)))
        .unwrap();
    assert_eq!(declined.runner.discard.last().unwrap().uid, event);
    g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
    g.apply(Action::Runner(Choice::Run("archives".into())))
        .unwrap();
    assert_eq!(g.run.as_ref().unwrap().source, Some(event));
    assert_eq!(g.runner.clicks, 3);
    pass_run(&mut g);
    assert_eq!(g.runner.discard.last().unwrap().uid, event);
}

#[test]
fn uninstall_cost_resolves_memory_before_reinstalling_with_the_printed_discount() {
    let mut g = table();
    assert!(!g.can_play(id("rejig").unwrap()));
    let hw = install(&mut g, "t400_memory_diamond");
    let old = install(&mut g, "unity");
    for _ in 0..4 {
        install(&mut g, "unity");
    }
    assert_eq!(memory(&g), max_memory(&g));
    let original = g.piece(hw).unwrap().handle;
    g.runner.credits = 0;
    let event = play(&mut g, "rejig");
    g.apply(Action::Runner(Choice::Pick(hw))).unwrap();
    assert!(matches!(g.runner_pending, Some(Pending::OverMemory { .. })));
    assert_ne!(g.piece(hw).unwrap().handle, original);
    g = restore(&g);
    g.apply(Action::Runner(Choice::Trash(old))).unwrap();
    assert_eq!(g.actions(), [Action::Runner(Choice::Pick(hw))]);
    g = restore(&g);
    g.apply(Action::Runner(Choice::Pick(hw))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == hw));
    assert_eq!((g.runner.clicks, g.runner.credits), (3, 0));
    assert_eq!(g.runner.discard.last().unwrap().uid, event);
    assert_eq!(printed_cost(&g, id("t400_memory_diamond").unwrap()), 2);
}

#[test]
fn equal_hand_draw_interrupts_an_ending_turn_only_when_eligible() {
    let mut g = table();
    g.runner.identity.id = id("lat_ethical_freelancer").unwrap();
    g.phase = Phase::End;
    g.apply(Action::Continue).unwrap();
    let mut unequal = g.clone();
    unequal.corp.hand.pop();
    unequal.apply(Action::Continue).unwrap();
    assert_eq!(unequal.active, Side::Corp);
    let cards = g.runner.hand.len();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.active, Runner);
    assert_eq!(g.side, Runner);
    g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), cards + 1);
    assert_eq!(g.active, Side::Corp);
}

#[test]
fn first_draw_selection_resumes_at_turn_end_and_remains_private() {
    let mut g = table();
    let source = install(&mut g, "the_class_act");
    let serial = g.serial;
    g.piece_mut(source).unwrap().installed = serial;
    g.phase = Phase::End;
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.phase, Phase::Choice);
    let mut g = restore(&g);
    let choices = g.actions();
    assert_eq!(choices.len(), 5);
    let private = crate::view::view(&g, Runner, &choices);
    assert_eq!(private["pickHint"], "Draw the other 4 cards.");
    let public = crate::view::view(&g, Side::Corp, &[]);
    assert!(public["actions"].as_array().unwrap().is_empty());
    assert!(public.get("pickHint").is_none());
    let chosen = g.runner.deck[1].uid;
    g.apply(Action::Select(chosen)).unwrap();
    assert_eq!(g.runner.deck.last().unwrap().uid, chosen);
    assert_eq!(g.runner.hand.len(), 9);
    assert_eq!(g.active, Side::Corp);
    assert_eq!(g.phase, Phase::Start);
}

mod depths;
mod ordering;

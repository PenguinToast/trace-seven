//! Optional triggers retain their place while a sibling changes affordability.
//! Exercise both planned orders and answers resumed at a decision boundary.
use crate::{
    Action::{self, Answer, Continue, Select},
    Game, Phase, Server,
    Side::{self, Corp, Runner},
    TriggerPlan, Uid, id, priority,
    run::Window,
    runner,
    test_support::{install, restore, table},
};

// As in the match driver, submit exactly the same offered action to the
// live and restored games and compare both the next choices and hidden state.
fn submit(g: &mut Game, actions: &[Action]) {
    let menu = g.actions();
    assert!(
        actions.iter().all(|a| menu.contains(a)),
        "{actions:?} absent from {menu:?}"
    );
    let apply = |game: &mut Game| match actions {
        [action] => game.apply_and_offer(action.clone()),
        _ => game.apply_order(actions, TriggerPlan::Order),
    };
    let mut resumed = restore(g);
    assert_eq!(apply(&mut resumed).unwrap(), apply(g).unwrap());
    assert_eq!(
        serde_json::to_value(resumed).unwrap(),
        serde_json::to_value(g).unwrap()
    );
}

fn step(g: &mut Game, action: Action) {
    submit(g, &[action]);
}

fn finish(g: &mut Game) {
    for _ in 0..2 {
        if g.phase == Phase::Response {
            step(g, Continue);
        }
    }
    assert_eq!(g.phase, Phase::Action);
    assert!(g.run.is_none());
}

fn begin(g: &mut Game, side: Side) {
    if side == Corp {
        g.active = Corp;
        g.side = Corp;
        g.phase = Phase::Mulligan;
        step(g, Action::Keep);
        step(g, Action::Keep);
    } else {
        g.begin_turn(side).unwrap();
    }
    step(g, Continue);
    step(g, Continue);
}

fn order(source: Uid) -> Action {
    Action::Runner(runner::Choice::Order(source))
}

// Hold the same earned opportunity across different changes. Inspect
// the actual payout as well as the identity of the remaining work.
#[test]
fn activity_must_be_continuous_until_triggering_but_not_afterward() {
    use crate::{Event::RunnerCreditAction, triggers::CorpInstruction};
    for record in [false, true] {
        for change in ["relocate", "derez", "blank", "trigger"] {
            let mut g = table();
            let uid = install(&mut g, "cpc_generator");
            let pool = g.corp.credits;
            if record {
                g.begin_recording();
            }
            if change == "trigger" {
                g.trigger(uid, RunnerCreditAction).unwrap();
            } else {
                g.queue_instructions(
                    RunnerCreditAction,
                    None,
                    vec![CorpInstruction::new(uid, RunnerCreditAction)],
                );
            }
            let caller = g.boundary();
            match change {
                "relocate" => {
                    let card = g.server_mut("hq").unwrap().root.pop().unwrap();
                    g.server_mut("rd").unwrap().root.push(card);
                }
                "blank" => {
                    g.runner_state.muted.push((uid, g.serial));
                    g.retire_blanked_observers();
                    g.runner_state.muted.clear();
                }
                _ => {
                    g.mark_derezzed(Runner, uid).unwrap();
                    g.piece_mut(uid).unwrap().rezzed = true;
                }
            }
            assert_eq!(caller, g.boundary());
            let mut cold = restore(&g);
            for branch in [&mut g, &mut cold] {
                branch.settle().unwrap();
                branch.settle().unwrap();
                let earned = matches!(change, "trigger" | "relocate");
                assert_eq!(branch.corp.credits, pool + i16::from(earned), "{change}");
                assert_eq!(branch.boundary(), Default::default());
            }
        }
    }
}

#[test]
fn returning_to_the_heap_cannot_reclaim_a_pending_recovery() {
    use crate::Event::BrokeAtStartFromHeap;
    let mut g = table();
    let mut card = g.runner.deck.pop().unwrap();
    card.id = id("reboot_blue_monday").unwrap();
    let uid = card.uid;
    let recovery = runner::Trigger::new(&g, &card, BrokeAtStartFromHeap, None).unwrap();
    g.runner.discard.push(card);
    runner::queue_observers(&mut g, vec![recovery]).unwrap();
    for route in ["stay", "hand", "stack"] {
        let mut child = restore(&g);
        match route {
            "hand" => {
                let card = child.take(uid).unwrap();
                child.runner.hand.push(card);
                let card = child.take(uid).unwrap();
                child.runner.discard.push(card);
            }
            "stack" => {
                child.shuffle_hand_and_discard(Runner);
                let index = child.runner.deck.iter().position(|p| p.uid == uid).unwrap();
                let card = child.take_deck_at(Runner, index);
                child.runner.discard.push(card);
            }
            _ => {}
        }
        let moved = route != "stay";
        let mut reopened = restore(&child);
        reopened.settle().unwrap();
        assert_eq!(reopened.runner.hand.iter().any(|p| p.uid == uid), !moved);
        assert_eq!(reopened.runner.discard.iter().any(|p| p.uid == uid), moved);
    }
}

#[test]
fn first_runner_credit_orders_each_rezzed_generator_once_across_restore() {
    let mut g = table();
    let [a, b, hidden] = ["remote1", "remote2", "remote3"].map(|site| {
        let uid = install(&mut g, "cpc_generator");
        let mut remote = Server::new(site.into());
        remote
            .root
            .push(g.server_mut("hq").unwrap().root.pop().unwrap());
        g.servers.push(remote);
        uid
    });
    g.piece_mut(hidden).unwrap().rezzed = false;
    let (corp, runner) = (g.corp.credits, g.runner.credits);
    step(&mut g, Action::Credit);
    assert_eq!(g.side, Corp);
    assert_eq!((g.corp.credits, g.runner.credits), (corp, runner + 1));
    let menu = g.legal_actions();
    assert_eq!(menu, [Select(a), Select(b)]);
    let bindings = |game: &Game| {
        menu.iter()
            .map(|offer| game.order_binding(offer).unwrap())
            .collect::<Vec<_>>()
    };
    let bound = bindings(&g);
    assert_ne!(bound[0].0, bound[1].0);
    let board = crate::view::view(&g, Corp, &menu);
    for (i, uid) in [a, b].into_iter().enumerate() {
        assert_eq!(bound[i].1, uid);
        assert_eq!(bound[i].2, Some(crate::Event::RunnerCreditAction));
        assert_eq!(g.order_subject(&menu[i]), Some(g.runner.identity.uid));
        assert_eq!(board["actions"][i]["trigger"], "basicCredit");
    }
    let mut resumed = restore(&g);
    resumed.manual_windows[Corp as usize] = false;
    assert_eq!(resumed.legal_actions(), menu);
    assert_eq!(bindings(&resumed), bound);
    for (mut branch, order) in [(g, [a, b]), (resumed, [b, a])] {
        branch.begin_recording();
        branch.apply(Select(order[0])).unwrap();
        let gains = branch
            .activity()
            .events
            .iter()
            .filter_map(|entry| match entry.fact {
                crate::Occurrence::Credits(t) if t.side == Corp => {
                    Some((entry.origin.cause.source().unwrap().uid, t.delta))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(gains, order.map(|uid| (uid, 1)));
        assert_eq!(branch.corp.credits, corp + 2);
        assert_eq!(branch.piece(hidden).unwrap().used, None);
        let mut next = restore(&branch);
        finish(&mut next);
        step(&mut next, Action::Credit);
        assert!(next.trigger_order().is_empty());
        assert_eq!(
            (next.corp.credits, next.runner.credits),
            (corp + 2, runner + 2)
        );
    }
}

fn runner_start(credits: i16, other: &str, funding: Option<&str>) -> (Game, Uid, Uid) {
    let mut g = table();
    g.runner.identity.id = id("adam_compulsive_hacker").unwrap();
    let program = install(&mut g, "algernon");
    let source = install(&mut g, other);
    if let Some(print) = funding {
        install(&mut g, print);
    }
    g.runner.credits = credits;
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 1;
    step(&mut g, Action::Credit);
    finish(&mut g);
    step(&mut g, Action::EndTurn);
    for _ in 0..4 {
        step(&mut g, Continue);
    }
    assert_eq!(g.active, Runner);
    (g, program, source)
}

#[test]
fn a_planned_turn_order_rechecks_after_losing_money() {
    let (mut g, program, dealer) = runner_start(2, "drug_dealer", None);
    submit(&mut g, &[order(dealer), order(program)]);
    finish(&mut g);
    assert_eq!((g.runner.credits, g.runner.clicks), (1, 4));
    assert_eq!(g.piece(program).unwrap().used, None);
    assert!(!g.requires_schedule_reader());
}

#[test]
fn the_program_can_go_first_or_spend_exactly_the_remaining_credits() {
    let (mut first, program, _) = runner_start(2, "drug_dealer", None);
    step(&mut first, order(program));
    step(&mut first, Answer(true));
    finish(&mut first);
    assert_eq!((first.runner.credits, first.runner.clicks), (0, 5));

    let (mut after, _, dealer) = runner_start(3, "drug_dealer", None);
    step(&mut after, order(dealer));
    assert_eq!(after.runner.credits, 2);
    for buy in [true, false] {
        let mut resumed = restore(&after);
        step(&mut resumed, Answer(buy));
        finish(&mut resumed);
        assert_eq!(
            (resumed.runner.credits, resumed.runner.clicks),
            if buy { (0, 5) } else { (2, 4) }
        );
    }
}

#[test]
fn income_can_enable_an_optional_trigger_in_the_same_window() {
    let (mut g, _, _) = runner_start(1, "rezeki", None);
    let menu = g.actions();
    assert!(priority::take_reaction(&mut g, &menu).unwrap());
    g.settle().unwrap();
    assert_eq!(g.runner.credits, 2);
    step(&mut g, Answer(true));
    finish(&mut g);
    assert_eq!((g.runner.credits, g.runner.clicks), (0, 5));
}

#[test]
fn only_recurring_credits_eligible_for_program_abilities_count() {
    for (source, usable) in [("multithreader", true), ("spinal_modem", false)] {
        let (mut g, _, dealer) = runner_start(2, "drug_dealer", Some(source));
        step(&mut g, order(dealer));
        if usable {
            step(&mut g, Answer(true));
        }
        finish(&mut g);
        let card = g.rig.iter().find(|p| p.id.name() == source).unwrap();
        assert_eq!(g.runner.credits, 1);
        assert_eq!(card.credits, if usable { 0 } else { 2 });
        assert_eq!(g.runner.clicks, if usable { 5 } else { 4 });
    }
}

#[test]
fn a_resumed_unaffordable_offer_still_allows_declining() {
    let (mut g, _, dealer) = runner_start(3, "drug_dealer", None);
    step(&mut g, order(dealer));
    g.runner.credits = 1;
    let mut resumed = restore(&g);
    assert_eq!(resumed.actions(), [Answer(false)]);
    step(&mut resumed, Answer(false));
    finish(&mut resumed);
    assert_eq!((resumed.runner.credits, resumed.runner.clicks), (1, 4));
}

#[test]
fn advancing_a_root_consumes_the_last_credit_before_the_power_offer() {
    let mut g = table();
    let embolus = install(&mut g, "embolus");
    let premiere = install(&mut g, "early_premiere");
    let agenda = install(&mut g, "hostile_takeover");
    let mut remote = Server::new("remote1".into());
    let mut card = g.server_mut("hq").unwrap().root.pop().unwrap();
    card.rezzed = false;
    remote.root.push(card);
    g.servers.push(remote);
    g.corp.credits = 1;
    begin(&mut g, Corp);
    step(&mut g, Select(premiere));
    step(&mut g, Select(agenda));
    finish(&mut g);
    assert_eq!(g.piece(agenda).unwrap().advancement, 1);
    assert_eq!(g.piece(embolus).unwrap().power, 0);
    assert_eq!((g.corp.credits, g.corp.hand.len()), (0, 6));
}

#[test]
fn campaign_income_can_fund_a_counter_before_mandatory_draw() {
    let mut g = table();
    let embolus = install(&mut g, "embolus");
    install(&mut g, "pad_campaign");
    g.corp.credits = 0;
    begin(&mut g, Corp);
    let menu = g.actions();
    assert!(priority::take_reaction(&mut g, &menu).unwrap());
    g.settle().unwrap();
    assert_eq!(g.corp.hand.len(), 5);
    step(&mut g, Answer(true));
    finish(&mut g);
    assert_eq!(g.piece(embolus).unwrap().power, 1);
    assert_eq!((g.corp.credits, g.corp.hand.len()), (0, 6));
}

fn encounter(g: &mut Game) {
    step(g, Action::Run("hq".into()));
    for _ in 0..12 {
        if g.run
            .as_ref()
            .is_some_and(|r| r.phase == Window::EncounterIce)
        {
            return;
        }
        step(g, Continue);
    }
    panic!("did not reach encounter");
}

#[test]
fn full_break_orders_the_protecting_ice_observers_with_their_original_subject() {
    let mut g = table();
    let wall = install(&mut g, "ice_wall");
    let grid = install(&mut g, "valley_grid");
    let matrix = install(&mut g, "fractal_threat_matrix");
    let breaker = install(&mut g, "corroder");
    let (size, limit) = (g.runner.deck.len(), g.hand_limit(Runner));
    encounter(&mut g);
    let offer = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(crate::run::Choice::Break { uid, .. }) if *uid == breaker))
        .unwrap();
    g.apply_break(offer, &g.uid(wall), vec![0]).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.actions(), [Select(grid), Select(matrix)]);
    assert_eq!((g.runner.deck.len(), g.hand_limit(Runner)), (size, limit));
    let mut g = restore(&g);
    for action in g.actions() {
        assert_eq!(g.order_subject(&action), Some(wall));
        assert_eq!(g.ordered_event(&action), Some(crate::Event::FullBreakHere));
    }
    step(&mut g, Select(matrix));
    assert_eq!(
        (g.runner.deck.len(), g.hand_limit(Runner)),
        (size - 2, limit - 1)
    );
    assert!(g.trigger_order().is_empty());
}

#[test]
fn subtype_painters_cannot_pay_twice_with_the_same_credits() {
    for first in [0, 1] {
        let mut g = table();
        let ice = install(&mut g, "rototurret");
        let programs = ["laamb", "engolo"].map(|print| install(&mut g, print));
        g.runner.credits = 2;
        encounter(&mut g);
        step(&mut g, order(programs[first]));
        step(&mut g, Answer(true));
        assert_eq!(g.window(), Some("encounter-ice"));
        assert_eq!(g.runner.credits, 0);
        let ice = g.piece(ice).unwrap();
        for (index, subtype) in ["barrier", "code gate"].into_iter().enumerate() {
            assert_eq!(g.ice_has_type(ice, subtype), index == first);
            assert_eq!(
                g.piece(programs[index]).unwrap().used == Some(g.serial),
                index == first
            );
        }
    }
}

#[test]
fn the_first_weak_break_funds_a_followup_break() {
    use crate::run::Choice;
    let mut g = table();
    let ice = install(&mut g, "tithe");
    install(&mut g, "the_tungsten_tailor");
    let e3 = install(&mut g, "e3_feedback_implants");
    let mimic = install(&mut g, "mimic");
    g.runner.credits = 1;
    g.corp.credits = 0;
    encounter(&mut g);
    let single = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Break { uid, .. }) if *uid == mimic))
        .unwrap();
    let handle = g.uid(ice);
    g.apply_break(single, &handle, vec![0]).unwrap();
    assert_eq!(g.offered_break().unwrap().source, e3);
    assert_eq!(g.runner.credits, 1);
    g.apply_break(Answer(true), &handle, vec![1]).unwrap();
    // Resolve the entire run. A mistakenly unbroken credit subroutine
    // would only change the Corp's balance after the paid window closes.
    for _ in 0..32 {
        if g.run.is_none() {
            break;
        }
        let menu = g.actions();
        let pass = if menu.contains(&Continue) {
            Continue
        } else {
            assert_eq!(menu.len(), 1);
            menu[0].clone()
        };
        g.apply(pass).unwrap();
    }
    assert!(g.run.is_none());
    assert_eq!(g.runner_state.this_turn.weak_break, Some(g.serial));
    assert_eq!((g.runner.credits, g.corp.credits), (0, 0));
}

#[test]
fn only_the_clearances_with_remaining_clicks_may_look() {
    let mut g = table();
    g.runner.identity.id = id("sunny_lebeau_security_specialist").unwrap();
    let wyldside = install(&mut g, "wyldside");
    let qianju = install(&mut g, "qianju_pt");
    let clearances = [(); 3].map(|_| install(&mut g, "globalsec_security_clearance"));
    begin(&mut g, Runner);
    g.apply(order(wyldside)).unwrap();
    g.apply(order(qianju)).unwrap();
    g.apply(Answer(true)).unwrap();
    let mut looks = 0;
    for &source in &clearances {
        if g.actions().contains(&order(source)) {
            g.apply(order(source)).unwrap();
        }
        if let Some(p) = g.prompt {
            assert!(clearances.contains(&p.source));
            looks += 1;
            g.apply(Answer(true)).unwrap();
        }
    }
    assert_eq!((g.runner.clicks, looks), (0, 2));
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn two_hq_trashes_cannot_pay_the_same_observer_twice() {
    let mut g = table();
    g.pool_version = 5;
    install(&mut g, "overseer_matrix");
    g.corp.credits = 1;
    for i in 0..2 {
        g.corp.hand[0].id = id("ice_wall").unwrap();
        g.trash_by(Runner, g.corp.hand[0].uid).unwrap();
        assert_eq!(g.corp.discard.len(), i + 1);
    }
    g.settle().unwrap();
    g.apply(Answer(true)).unwrap();
    assert_eq!((g.runner.tags, g.corp.credits), (1, 0));
    assert!(g.prompt.is_none());
}

#[test]
fn a_trash_reward_can_pay_for_a_tag_on_the_same_trash() {
    let mut g = table();
    g.pool_version = 5;
    let matrix = install(&mut g, "overseer_matrix");
    let income = install(&mut g, "yakov_erikovich_avdakov");
    let root = install(&mut g, "red_herrings");
    g.piece_mut(root).unwrap().rezzed = false;
    g.corp.credits = 0;
    g.trash_by(Runner, root).unwrap();
    g.settle().unwrap();
    // Both reactions are pending before the player chooses their order.
    // Only the payout can resolve usefully at zero credits.
    assert_eq!(g.trigger_order(), [matrix, income]);
    let mut manual = restore(&g);
    step(&mut manual, Select(income));
    g.manual_windows = [false; 2];
    g.resolve_forced().unwrap();
    assert_eq!(manual.actions(), g.actions());
    for game in [&mut g, &mut manual] {
        step(game, Answer(true));
        assert_eq!((game.runner.tags, game.corp.credits), (1, 1));
    }
}

#[test]
fn a_repeat_encounter_trace_can_spend_the_credit_needed_to_tag_on_pass() {
    for funds in [1, 2] {
        let mut g = table();
        g.runner.identity.id = id("sunny_lebeau_security_specialist").unwrap();
        let ice = install(&mut g, "reboot_almenara");
        g.piece_mut(ice).unwrap().power = 1;
        let twins = install(&mut g, "the_twins");
        let mut site = g.server_mut("hq").unwrap();
        let root = std::mem::take(&mut site.root);
        let protection = std::mem::take(&mut site.ice);
        site = g.server_mut("rd").unwrap();
        site.ice = protection;
        site.root = root;
        let copy = g.corp.hand[0].uid;
        g.corp.hand[0].id = id("reboot_almenara").unwrap();
        install(&mut g, "security_nexus");
        g.corp.credits = funds;
        g.apply(Action::Run("rd".into())).unwrap();
        let run = g.run.as_mut().unwrap();
        run.phase = Window::Movement;
        run.ice = Some(ice);
        g.pass_ice_reactions(crate::run::at_pass::Passage::Unencountered(ice))
            .unwrap();
        g.settle().unwrap();
        g.apply(Select(twins)).unwrap();
        g.apply(Select(copy)).unwrap();
        g.apply(Answer(true)).unwrap();
        g.apply(Action::Bid(1)).unwrap();
        g.apply(Action::Bid(3)).unwrap();
        // Finish the manual paid window of the bypassed nested encounter
        // before resuming the interrupted pass-ice reactions.
        for _ in 0..2 {
            if g.run.as_ref().is_some_and(|r| r.phase == Window::Displaced) {
                g.apply(Continue).unwrap();
            }
        }
        if funds == 2 {
            let menu = g.actions();
            let view = g.observe(crate::Side::Corp, &menu).unwrap();
            let bill = |a| {
                let offer = &view.offers[menu.iter().position(|m| *m == a).unwrap()];
                (offer.credit_cost, offer.counters_spent)
            };
            assert_eq!(bill(Answer(true)), (1, 1));
            assert_eq!(bill(Answer(false)), (0, 0));
            let mut decline = crate::test_support::restore(&g);
            step(&mut decline, Answer(false));
            assert_eq!(decline.corp.credits, 1);
            assert_eq!(decline.piece(ice).unwrap().power, 1);
            assert_eq!(decline.runner.tags, 0);
            step(&mut g, Answer(true));
        }
        assert!(g.corp.discard.iter().any(|p| p.uid == copy));
        assert_eq!(g.runner_state.this_turn.encounter_count, 1);
        assert_eq!(g.runner.tags, u16::from(funds == 2));
        assert_eq!(g.piece(ice).unwrap().power, i16::from(funds == 1));
        assert_eq!(g.corp.credits, 0);
        assert!(g.prompt.is_none());
    }
}

#[test]
fn selling_hardware_to_avoid_a_tag_can_fund_a_second_prevention() {
    let mut g = table();
    let hall = install(&mut g, "new_angeles_city_hall");
    let forger = install(&mut g, "forger");
    install(&mut g, "tech_trader");
    g.runner.credits = 1;
    g.tag(2).unwrap();
    g.settle().unwrap();
    if g.actions().contains(&order(forger)) {
        g.apply(order(forger)).unwrap();
    }
    g.apply(Answer(true)).unwrap();
    assert_eq!(g.prompt.unwrap().source, hall);
    g.apply(Action::Runner(runner::Choice::Amount(1))).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == forger));
    assert_eq!((g.runner.credits, g.runner.tags), (0, 0));
}

#[test]
fn selling_the_network_funds_net_shield_in_the_same_damage_instance() {
    let mut g = table();
    let network = install(&mut g, "bio_modeled_network");
    install(&mut g, "tech_trader");
    let shield = install(&mut g, "net_shield");
    g.runner.hand.truncate(3);
    g.runner.credits = 0;
    g.damage(3, trace7_cards::behavior::Damage::Net).unwrap();
    let mut offered = Vec::new();
    for _ in 0..2 {
        let (source, _) = g.prevention.as_ref().unwrap().selection(&g).unwrap();
        offered.push(source.uid);
        if source.uid == shield {
            assert_eq!(g.runner.credits, 1);
        }
        g.apply(Answer(true)).unwrap();
    }
    assert_eq!(offered, [network, shield]);
    assert_eq!((g.runner.credits, g.runner.hand.len()), (0, 3));
    assert!(g.prevention.is_none());
}

#[test]
fn only_one_scored_copy_can_prevent_the_same_jack_out() {
    let mut g = table();
    for _ in 0..2 {
        let mut card = g.corp.hand.pop().unwrap();
        card.id = id("labyrinthine_servers").unwrap();
        card.power = 2;
        card.faceup = true;
        g.corp.scored.push(card);
    }
    g.apply(Action::Run("rd".into())).unwrap();
    g.run.as_mut().unwrap().phase = Window::JackOut;
    g.apply(Action::Encounter(crate::run::Choice::JackOut))
        .unwrap();
    if let Some(&first) = g.trigger_order().first() {
        g.apply(Select(first)).unwrap();
    }
    g.apply(Answer(true)).unwrap();
    assert!(g.run.as_ref().unwrap().run_effects().no_jack_out);
    assert_eq!(g.corp.scored.iter().map(|p| p.power).sum::<i16>(), 3);
    assert!(g.prompt.is_none());
}

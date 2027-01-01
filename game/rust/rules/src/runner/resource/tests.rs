use super::*;
use crate::{
    runner::Mode,
    test_support::{restore, table},
};

fn play_label(title: &str, cost: i16) -> serde_json::Value {
    serde_json::json!({"key":"@join","args":{"separator":" · ",
        "0":{"key":"Play {0}","args":{"0":{"key":"@card","args":{"0":title}}}},
        "1":{"key":"{0}₡","args":{"0":cost}}
    }})
}

#[test]
fn sabotage_hq_is_private_until_the_ordered_batch_finishes() {
    let mut g = table();
    let uid = g.runner.identity.uid;
    let hand = g.corp.hand.len();
    let deck = g.corp.deck.len();
    sabotage(&mut g, uid, 2).unwrap();
    assert_eq!(g.side, Corp);
    let selected = g.actions()[0].clone();
    g.apply(selected).unwrap();
    assert_eq!(g.corp.hand.len(), hand);
    let mut g = restore(&g);
    g.apply(Action::Runner(Pick::Resource(Choice::Decline)))
        .unwrap();
    assert_eq!(g.corp.hand.len(), hand - 1);
    assert_eq!(g.corp.deck.len(), deck - 1);
    assert_eq!(g.corp.discard.len(), 2);
    let view = crate::view::view(&g, Runner, &g.actions());
    assert!(
        view["corp"]["discard"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p.get("id").is_none())
    );
}

#[test]
fn sabotage_triggers_hq_losses_once_per_complete_batch() {
    for from_hand in 0..=2 {
        let mut g = table();
        g.corp.identity.id = crate::id("au_co_the_gold_standard_in_clones").unwrap();
        let uid = g.runner.identity.uid;
        g.begin_recording();
        sabotage(&mut g, uid, 2).unwrap();
        for _ in 0..from_hand {
            assert_eq!(g.corp.identity.power, 0);
            let pick = g.actions()[0].clone();
            g.apply(pick).unwrap();
        }
        if from_hand < 2 {
            let mut saved = restore(&g);
            saved.begin_recording();
            saved
                .apply(Action::Runner(Pick::Resource(Choice::Decline)))
                .unwrap();
            g = saved;
        }
        assert_eq!(g.corp.discard.len(), 2);
        assert_eq!(g.corp.identity.power, i16::from(from_hand > 0));
        let history = g.activity();
        let sabotage = history
            .events
            .iter()
            .find(|e| matches!(&e.fact, crate::Occurrence::Sabotage { hq, .. } if *hq == from_hand))
            .unwrap();
        let gains = history
            .events
            .iter()
            .filter_map(|e| match e.fact {
                crate::Occurrence::Counter {
                    card,
                    kind: crate::CounterKind::Power,
                    delta: 1,
                    ..
                } if card.uid == g.corp.identity.uid => Some(e.parent),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(gains, vec![Some(sabotage.id); usize::from(from_hand > 0)]);
    }
}

fn play(g: &mut Game, name: &str) -> Uid {
    let p = &mut g.runner.hand[0];
    p.id = crate::id(name).unwrap();
    let uid = p.uid;
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid:id,..}|Action::Play{uid:id,..} if *id==uid))
        .unwrap();
    g.apply(a).unwrap();
    uid
}

fn answer(g: &mut Game, choice: Choice) {
    g.apply(Action::Runner(Pick::Resource(choice))).unwrap();
}

#[test]
fn ghosttongue_discounts_events_only_and_rechecks_prices_against_the_live_rig() {
    let mut g = table();
    g.runner.credits = 6;
    let hardware = play(&mut g, "ghosttongue");
    assert_eq!((g.runner.core, g.runner.hand.len()), (1, 3));
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    let uid = g.runner.hand[0].uid;
    let gamble = Action::Play { uid, cost: 4 };
    assert!(g.actions().contains(&gamble));
    let row = crate::view::action(&g, &gamble);
    assert_eq!(row["creditCost"], 4);
    assert_eq!(row["labelMessage"], play_label("Sure Gamble", 4));
    assert!(row.get("costExplanation").is_none());
    assert_eq!(
        crate::runner::printed_cost(&g, crate::id("hyperbaric").unwrap()),
        3
    );
    let mut lost = restore(&g);
    lost.trash(hardware).unwrap();
    assert!(lost.apply(gamble.clone()).is_err());
    assert_eq!((lost.runner.credits, lost.runner.clicks), (4, 3));
    g.apply(gamble).unwrap();
    assert_eq!(g.runner.credits, 9);
}

#[test]
fn running_hot_pays_core_even_at_zero_credits_then_resumes_after_the_reaction() {
    let mut g = table();
    crate::test_support::install(&mut g, "ghosttongue");
    g.runner.hand.truncate(2);
    g.runner.hand[0].id = crate::id("running_hot").unwrap();
    g.runner.hand[1].id = crate::id("steelskin_scarring").unwrap();
    g.runner.credits = 0;
    g.runner.clicks = 1;
    let uid = g.runner.hand[0].uid;
    let action = Action::Play { uid, cost: 0 };
    assert!(g.actions().contains(&action));
    let offer = crate::view::action(&g, &action);
    assert_eq!(offer["labelMessage"], play_label("Running Hot", 0));
    assert_eq!(offer["creditCost"], 0);
    g.begin_recording();
    g.apply(action).unwrap();
    assert_eq!((g.runner.core, g.runner.clicks), (1, 0));
    assert_eq!(g.runner.resolving[0].uid, uid);
    assert_eq!(g.runner.discard[0].id.name(), "steelskin_scarring");
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Played { .. }))
    );
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Runner(Pick::Confirm(true))).unwrap();
    let mut plays = g
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, crate::Occurrence::Played { .. }));
    let play = plays.next().unwrap();
    assert!(matches!(
        play.fact, crate::Occurrence::Played { card, click_cost: 1, .. } if card.uid == uid
    ));
    assert!(matches!(play.origin.cause, crate::Cause::Play(card) if card.uid == uid));
    assert!(plays.next().is_none());
    assert_eq!((g.runner.hand.len(), g.runner.clicks), (2, 3));
    assert_eq!(g.runner.discard.last().unwrap().uid, uid);
    assert!(g.runner.resolving.is_empty());
}

#[test]
fn running_hot_cannot_use_itself_for_damage_or_gain_clicks_after_flatline() {
    let mut g = table();
    g.runner.hand.truncate(1);
    play(&mut g, "running_hot");
    assert_eq!(g.winner, Some(Corp));
    assert_eq!((g.runner.credits, g.runner.clicks), (11, 3));
    assert_eq!(g.runner.core, 0);
}

#[test]
fn flatline_does_not_randomly_discard_or_disclose_the_remaining_grip() {
    let mut g = table();
    let before = g.random_index;
    let hand = g.runner.hand.len();
    g.damage(hand + 1, trace7_cards::behavior::Damage::Net)
        .unwrap();
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.random_index, before);
    assert_eq!(g.runner.hand.len(), hand);
    assert!(g.runner.discard.is_empty());
}

#[test]
fn core_cost_interrupts_an_event_once_then_resumes_the_exact_run() {
    let mut g = table();
    crate::test_support::install(&mut g, "ghosttongue");
    g.runner.identity.id = crate::id("esa_afontov_eco_insurrectionist").unwrap();
    g.runner.hand[0].id = crate::id("finality").unwrap();
    let event = g.runner.hand[0].uid;
    let action = Action::Play {
        uid: event,
        cost: 1,
    };
    let offer = crate::view::action(&g, &action);
    assert_eq!(offer["labelMessage"], play_label("Finality", 1));
    assert!(offer.get("runTargets").is_none());
    g.apply(action).unwrap();
    assert_eq!(g.runner_state.this_turn.played_run, None);
    assert_eq!(g.runner.core, 1);
    assert!(g.run.is_none());
    assert_eq!(g.runner.hand.len(), 3);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), 4);
    assert_eq!(g.side, Corp);
    answer(&mut g, Choice::Decline);
    let run = g.run.as_ref().unwrap();
    assert_eq!(g.runner_state.this_turn.played_run, Some(g.serial));
    assert_eq!(run.source, Some(event));
    assert_eq!(run.server, "rd");
    assert_eq!(g.corp.discard.len(), 2);
    g.damage(1, trace7_cards::behavior::Damage::Core).unwrap();
    g.settle().unwrap();
    assert!(g.runner_pending.is_none());
    assert_eq!(g.runner.core, 2);
}

#[test]
fn a_filtered_draw_finishes_before_sabotage_even_with_no_hq_choice() {
    let mut g = table();
    g.runner.identity.id = crate::id("esa_afontov_eco_insurrectionist").unwrap();
    crate::test_support::install(&mut g, "the_class_act");
    g.corp.deck.append(&mut g.corp.hand);
    let deck = g.corp.deck.len();
    g.damage(1, trace7_cards::behavior::Damage::Core).unwrap();
    g.settle().unwrap();
    let hand = g.runner.hand.len();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.deck.len(), deck);
    assert!(g.corp.discard.is_empty());
    assert_eq!(g.runner.hand.len(), hand);
    let mut g = restore(&g);
    let bottom = g.runner.deck[0].uid;
    g.apply(Action::Select(bottom)).unwrap();
    assert_eq!(g.runner.hand.len(), hand + 1);
    assert_eq!(g.runner.deck.last().unwrap().uid, bottom);
    assert_eq!(g.corp.deck.len(), deck - 2);
    assert_eq!(g.corp.discard.len(), 2);
}

#[test]
fn core_damage_and_trash_reactions_share_one_restorable_order() {
    let mut g = table();
    let drive = crate::test_support::install(&mut g, "buffer_drive");
    let esa = g.runner.identity.uid;
    g.runner.identity.id = crate::id("esa_afontov_eco_insurrectionist").unwrap();
    g.runner.deck.extend(g.runner.hand.drain(2..));
    g.runner.hand[0].id = crate::id("finality").unwrap();
    g.runner.hand[1].id = crate::id("strike_fund").unwrap();
    let event = g.runner.hand[0].uid;
    let fund = g.runner.hand[1].uid;
    let credits = g.runner.credits;

    g.apply(Action::Play {
        uid: event,
        cost: 2,
    })
    .unwrap();
    let order = |uid| Action::Runner(Pick::Order(uid));
    assert_eq!(g.actions(), [order(fund), order(drive), order(esa)]);
    g.apply(order(fund)).unwrap();
    g.apply(Action::Runner(Pick::Confirm(true))).unwrap();
    assert_eq!(g.runner.credits, credits);
    let mut g = restore(&g);
    assert_eq!(g.actions(), [order(drive), order(esa)]);
    assert_eq!(crate::view::action(&g, &order(esa))["trigger"], "damage");

    g.apply(order(drive)).unwrap();
    answer(&mut g, Choice::Card(fund));
    assert_eq!(g.runner.deck.last().unwrap().uid, fund);
    assert!(g.run.is_none());
    g.apply(Action::Answer(true)).unwrap();
    answer(&mut g, Choice::Decline);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.corp.discard.len(), 2);
    assert_eq!(g.run.as_ref().unwrap().source, Some(event));
}

#[test]
fn damage_recovery_is_limited_to_the_first_batch_and_preserves_stack_order() {
    let mut g = table();
    crate::test_support::install(&mut g, "buffer_drive");
    let first = g.runner.deck[0].uid;
    g.damage(2, trace7_cards::behavior::Damage::Net).unwrap();
    g.settle().unwrap();
    let target = g.runner.discard[1].uid;
    assert_eq!(g.actions().len(), 3);
    let mut g = restore(&g);
    answer(&mut g, Choice::Card(target));
    assert_eq!(g.runner.deck[0].uid, first);
    assert_eq!(g.runner.deck.last().unwrap().uid, target);
    g.damage(1, trace7_cards::behavior::Damage::Net).unwrap();
    g.settle().unwrap();
    assert!(g.runner_pending.is_none());
}

#[test]
fn a_replacement_trash_reaction_resumes_before_ending_the_run() {
    use crate::{Occurrence, test_support::install};
    let mut g = table();
    let source = install(&mut g, "stargate");
    let observer = install(&mut g, "consume");
    g.begin_recording();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    for _ in 0..20 {
        if replacing(&g) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let chosen = g.corp.deck[1].uid;
    let mut g = restore(&g);
    g.begin_recording();
    answer(&mut g, Choice::Card(chosen));
    assert_eq!(g.prompt.unwrap().source, observer);
    assert!(
        g.run
            .as_ref()
            .is_some_and(|r| r.phase != run::Window::RunEnd)
    );
    assert_eq!(g.corp.discard.last().unwrap().uid, chosen);
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::RunEnded { .. }))
    );
    for take in [true, false] {
        let mut resumed = restore(&g);
        resumed.begin_recording();
        resumed.apply(Action::Answer(take)).unwrap();
        assert_eq!(resumed.piece(observer).unwrap().virus, i16::from(take));
        assert!(resumed.run.is_none());
        assert_eq!(resumed.corp.discard.len(), 1);
        assert!(resumed.this_turn.breached.is_empty());
        assert_eq!(
            resumed
                .activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, Occurrence::RunEnded { .. }))
                .count(),
            1
        );
    }
}

#[test]
fn sabotage_observers_resolve_before_the_replaced_run_ends() {
    use crate::{CounterKind, Occurrence};
    let mut g = table();
    g.corp.identity.id = crate::id("au_co_the_gold_standard_in_clones").unwrap();
    g.runner.hand[0].id = crate::id("chastushka").unwrap();
    let uid = g.runner.hand[0].uid;
    g.begin_recording();
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid: p, .. } if *p == uid))
        .unwrap();
    g.apply(play).unwrap();
    for _ in 0..20 {
        if replacing(&g) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let selected = g.corp.hand[0].uid;
    answer(&mut g, Choice::Card(selected));
    assert!(g.corp.discard.is_empty());
    let mut resumed = restore(&g);
    resumed.begin_recording();
    answer(&mut resumed, Choice::Decline);
    assert!(resumed.run.is_none());
    assert!(resumed.this_turn.breached.is_empty());
    assert_eq!(resumed.corp.discard.len(), 4);
    assert_eq!(resumed.corp.discard[0].uid, selected);
    let facts = resumed
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Sabotage { hq: 1, .. } => Some("sabotage"),
            Occurrence::Counter {
                card,
                kind: CounterKind::Power,
                delta: 1,
                ..
            } if card.uid == resumed.corp.identity.uid => Some("observer"),
            Occurrence::RunEnded { .. } => Some("end"),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(facts, ["sabotage", "observer", "end"]);
}

#[test]
fn reveal_instead_of_breach_trashes_exactly_the_selected_copy() {
    let mut g = table();
    g.corp.identity.id = crate::id("epiphany_analytica_nations_undivided").unwrap();
    let source = crate::test_support::install(&mut g, "stargate");
    let top = g
        .corp
        .deck
        .iter()
        .take(3)
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    for _ in 0..20 {
        if g.runner_pending.is_some() {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.actions().len(), 3);
    assert_eq!(g.revealed.len(), 3);
    let mut g = restore(&g);
    answer(&mut g, Choice::Card(top[1]));
    assert_eq!(g.corp.deck[0].uid, top[0]);
    assert_eq!(g.corp.deck[1].uid, top[2]);
    assert_eq!(g.corp.discard[0].uid, top[1]);
    assert!(g.this_turn.trashed_corp);
    assert_eq!(g.corp.identity.power, 1);
    assert!(g.this_turn.breached.is_empty());
}

#[test]
fn core_damage_modifies_breaker_strength_and_console_hand_limit() {
    let mut g = table();
    let source = play(&mut g, "begemot");
    let printed = g.piece(source).unwrap().id.card().strength.unwrap();
    assert_eq!(run::strength(&g, source), Some(printed + 1));
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    play(&mut g, "marrow");
    assert_eq!(g.runner.core, 2);
    assert_eq!(run::strength(&g, source), Some(printed + 2));
    assert_eq!(g.hand_limit(Runner), 6);
}

fn start_rewards(g: &mut Game) {
    play(g, "bahia_bands");
    g.apply(Action::Runner(Pick::Run("archives".into())))
        .unwrap();
    for _ in 0..12 {
        if matches!(&g.runner_pending, Some(Waiting::Modes(p)) if p.picked.is_empty()) {
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("successful run did not reach its first reward");
}

#[test]
fn unaffordable_install_consumes_only_the_reward_and_clears_its_discount() {
    let mut g = table();
    g.runner.hand[1].id = crate::id("hyperbaric").unwrap();
    g.runner.credits = 2;
    start_rewards(&mut g);
    assert_eq!(g.runner.credits, 0);
    let prompt = crate::view::view(&g, Runner, &g.actions());
    assert_eq!(prompt["effectChoices"]["limit"], 2);
    assert_eq!(
        prompt["effectChoices"]["rows"][1]["warningMessage"]["key"],
        "Nothing to install"
    );
    assert_eq!(
        prompt["effectChoices"]["rows"][2]["warningMessage"]["key"],
        "No tags"
    );
    assert!(
        crate::view::view(&g, Corp, &g.actions())
            .get("effectChoices")
            .is_none()
    );
    g.apply(Action::Runner(Pick::Mode(Mode::Install))).unwrap();
    g = restore(&g);
    let prompt = crate::view::view(&g, Runner, &g.actions());
    assert_eq!(prompt["effectChoices"]["rows"][1]["taken"], 1);
    assert!(
        prompt["effectChoices"]["rows"][1]
            .get("warningMessage")
            .is_none()
    );
    assert_eq!(prompt["actions"][1]["mode"], "remove-1-tag");
    assert_eq!(g.runner_state.install_discount(), 0);
    assert_eq!(
        g.actions(),
        [Mode::Draw, Mode::RemoveTags, Mode::TrashBudget]
            .map(|key| Action::Runner(Pick::Mode(key)))
    );
    g.apply(Action::Runner(Pick::Mode(Mode::TrashBudget)))
        .unwrap();
    assert!(g.run.is_none());
    assert!(g.rig.is_empty());
    assert_eq!(install::cost(&g, &g.runner.hand[0]), 3);
}

#[test]
fn a_single_reward_install_skips_only_a_free_pick_with_smart_timing() {
    for (name, free) in [("leech", true), ("hyperbaric", false)] {
        let mut manual = table();
        manual.runner.hand[1].id = crate::id(name).unwrap();
        let target = manual.runner.hand[1].uid;
        start_rewards(&mut manual);
        let credits = manual.runner.credits;
        let mut smart = restore(&manual);
        smart.manual_windows[Runner as usize] = false;

        let reward = Action::Runner(Pick::Mode(Mode::Install));
        manual.apply(reward.clone()).unwrap();
        let pick = Action::Runner(Pick::Resource(Choice::Card(target)));
        assert_eq!(manual.actions(), [pick.clone()]);
        smart.apply(reward).unwrap();
        if free {
            manual = restore(&manual);
            manual.apply(pick).unwrap();
            assert_eq!(smart.actions(), manual.actions());
            assert!(smart.rig.iter().any(|card| card.uid == target));
            assert_eq!(smart.runner_state.install_discount(), 0);
        } else {
            assert_eq!(smart.actions(), [pick]);
            assert!(!smart.rig.iter().any(|card| card.uid == target));
        }
        assert_eq!(smart.runner.credits, credits);
    }
}

#[test]
fn reward_install_finishes_before_the_next_mode_after_restore() {
    let mut g = table();
    g.runner.hand[1].id = crate::id("hyperbaric").unwrap();
    let target = g.runner.hand[1].uid;
    start_rewards(&mut g);
    let install = Action::Runner(Pick::Mode(Mode::Install));
    let draw = Action::Runner(Pick::Mode(Mode::Draw));
    g.apply(install.clone()).unwrap();
    g = restore(&g);
    assert!(g.apply(draw.clone()).is_err());
    answer(&mut g, Choice::Card(target));
    assert_eq!(g.piece(target).unwrap().power, 1);
    g = restore(&g);
    assert!(g.apply(install).is_err());
    let hand = g.runner.hand.len();
    g.apply(draw).unwrap();
    assert_eq!(g.runner.hand.len(), hand + 2);
    assert!(g.run.is_none());
}

#[test]
fn reward_install_filters_costs_and_resumes_a_manual_split_before_installing() {
    let mut g = table();
    g.manual_funding[Runner as usize] = true;
    g.runner.hand[1].id = crate::id("hyperbaric").unwrap();
    let target = g.runner.hand[1].uid;
    g.runner.hand[2].id = crate::id("endurance").unwrap();
    let expensive = g.runner.hand[2].uid;
    g.runner.credits = 3;
    g.bad_pub = 2;
    start_rewards(&mut g);
    g.apply(Action::Runner(Pick::Mode(Mode::TrashBudget)))
        .unwrap();
    let prompt = crate::view::view(&g, Runner, &g.actions());
    assert!(
        prompt["effectChoices"]["rows"][1]
            .get("warningMessage")
            .is_none()
    );
    // The trash credit reward does not increase installation funds.
    g.apply(Action::Runner(Pick::Mode(Mode::Install))).unwrap();
    assert_eq!(
        g.actions(),
        [Action::Runner(Pick::Resource(Choice::Card(target)))]
    );
    assert!(
        g.apply(Action::Runner(Pick::Resource(Choice::Card(expensive))))
            .is_err()
    );
    g = restore(&g);
    answer(&mut g, Choice::Card(target));
    assert_eq!(g.actions(), [Action::Funding(2), Action::Funding(1)]);
    assert_eq!(g.runner.credits, 1);
    assert!(g.runner.hand.iter().any(|p| p.uid == target));
    let mut from_pool = restore(&g);
    from_pool.apply(Action::Funding(1)).unwrap();
    assert_eq!(from_pool.runner.credits, 0);
    g.apply(Action::Funding(2)).unwrap();
    assert_eq!(g.runner.credits, 1);
    for end in [g, from_pool] {
        assert_eq!(end.runner_state.install_discount(), 0);
        assert_eq!(end.rig.len(), 1);
        assert_eq!(end.rig[0].uid, target);
        assert_eq!(end.rig[0].power, 1);
        assert!(end.run.is_none());
    }
}

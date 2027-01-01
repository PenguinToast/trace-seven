use super::*;
use crate::observation::PickPurpose;
use crate::{
    id,
    test_support::{install, restore, table},
};
use trace7_cards::orders::modes::ModeId;

mod current;
mod returns;

fn printed(g: &mut Game, name: &str) -> Action {
    let print = id(name).unwrap();
    let p = &mut g.player_mut(print.card().side).hand[0];
    p.id = print;
    Action::Play {
        uid: p.uid,
        cost: print.card().cost.unwrap_or_default(),
    }
}

#[test]
fn delayed_income_uses_all_successes_before_the_extra_turn_resets_them() {
    let mut g = table();
    let event = printed(&mut g, "three_steps_ahead");
    g.apply(event).unwrap();
    g.this_turn.successful = ["hq".into(), "rd".into(), "archives".into(), "hq".into()].into();
    let extra = printed(&mut g, "encore");
    g.phase = Phase::Action;
    g.apply(extra).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.removed.last().unwrap().id, id("encore").unwrap());
    let before = g.runner.credits;
    let serial = g.serial;
    g.phase = Phase::End;
    g.passed = true;
    g.side = Corp;
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.active, Runner);
    assert_eq!(g.serial, serial + 1);
    assert_eq!(g.runner.credits, before + 8);
    assert!(g.this_turn.successful.is_empty());
    assert_eq!(g.runner_state.extra_turns, 0);
    assert_eq!(g.runner.clicks, 4);
}

#[test]
fn extra_runner_turn_remembers_the_last_corp_score() {
    let mut g = table();
    g.active = Corp;
    g.this_turn.scored = true;
    g.begin_turn(Runner).unwrap();
    let peace = id("peace_in_our_time").unwrap();
    assert!(!g.can_play(peace));
    g.begin_turn(Runner).unwrap();
    assert!(!g.can_play(peace));
    g.begin_turn(Corp).unwrap();
    g.begin_turn(Runner).unwrap();
    assert!(g.can_play(peace));
}

#[test]
fn discounted_install_only_offers_physical_cards_from_the_current_trash_batch() {
    let mut g = table();
    let play = printed(&mut g, "the_price");
    let mut old = g.runner.deck.pop().unwrap();
    old.id = id("cleaver").unwrap();
    old.faceup = true;
    let prior = old.uid;
    g.runner.discard.push(old);
    g.runner.deck[0].id = id("cleaver").unwrap();
    let fresh = g.runner.deck[0].uid;
    let choice = |uid| Action::Runner(runner::Choice::Pick(uid));
    g.apply(play).unwrap();
    let mut saved = restore(&g);
    assert!(!saved.actions().contains(&choice(prior)));
    let credits = saved.runner.credits;
    saved.apply(choice(fresh)).unwrap();
    assert!(saved.rig.iter().any(|p| p.uid == fresh));
    assert_eq!(saved.runner.credits, credits);
    assert_eq!(saved.runner_state.install_discount(), 0);
    g.apply(Action::Runner(runner::Choice::Pass)).unwrap();
    assert_eq!(g.runner_state.install_discount(), 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == fresh));
}

#[test]
fn grip_payment_commits_only_after_all_cards_are_selected() {
    let mut g = table();
    let play = printed(&mut g, "moshing");
    g.apply(play).unwrap();
    let grip: Vec<_> = g.runner.hand.iter().map(|p| p.uid).collect();
    let before = g.runner.credits;
    assert!(g.apply_picks(grip[..2].to_vec()).is_err());
    assert_eq!(g.runner.hand.len(), grip.len());
    g.apply(Action::Select(grip[0])).unwrap();
    let mut saved = restore(&g);
    assert_eq!(saved.picks_remaining(), Some(2));
    assert!(saved.runner.discard.is_empty());
    saved.apply_picks(grip[1..3].to_vec()).unwrap();
    assert_eq!(saved.runner.credits, before + 3);
    assert_eq!(saved.runner.hand.len(), grip.len());
    assert_eq!(saved.runner.discard.len(), 4);
}

#[test]
fn hand_reveals_keep_the_physical_copies_in_hq_and_pay_once() {
    let mut g = table();
    operation(&mut g, "celebrity_gift");
    let cards: Vec<_> = g.corp.hand.iter().map(|p| p.uid).collect();
    let before = g.corp.credits;
    let mut saved = restore(&g);
    saved.apply_picks(cards[..2].to_vec()).unwrap();
    assert_eq!(saved.revealed.len(), 2);
    assert_eq!(saved.corp.credits, before + 4);
    assert_eq!(
        saved.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
        cards
    );
}

#[test]
fn smart_reviews_a_lone_trash_only_when_the_instruction_requires_it() {
    for (card, review) in [("best_defense", true), ("under_the_bus", false)] {
        for manual in [false, true] {
            let mut g = table();
            g.manual_windows = [manual; 2];
            g.accessed_turn = Some(g.serial - 1);
            g.runner.tags = 4;
            let target = install(&mut g, "film_critic");
            operation(&mut g, card);
            let pick = Action::Select(target);
            assert_eq!(g.actions().contains(&pick), manual || review, "{card}");
            if manual || review {
                g = restore(&g);
                g.apply(pick).unwrap();
            }
            assert!(g.runner.discard.iter().any(|p| p.uid == target));
        }
    }
}

#[test]
fn smart_timing_requires_confirmation_before_paying_a_single_trash_cost() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let target = install(&mut g, "telework_contract");
    let event = printed(&mut g, "isolation");
    let menu = g.apply_and_offer(event).unwrap();
    assert_eq!(menu, [Action::Select(target)]);
    assert!(g.rig.iter().any(|p| p.uid == target));
    let mut saved = restore(&g);
    let before = saved.runner.credits;
    saved.apply(Action::Select(target)).unwrap();
    assert!(saved.rig.is_empty());
    assert_eq!(saved.runner.credits, before + 7);
}

#[test]
fn heap_recycling_rejects_duplicate_titles_and_resumes_a_distinct_batch() {
    let mut g = table();
    let play = printed(&mut g, "harmony_ar_therapy");
    let mut ids = Vec::new();
    for name in ["sure_gamble", "sure_gamble", "diesel", "easy_mark"] {
        let mut p = g.runner.hand.pop().unwrap();
        p.id = id(name).unwrap();
        p.faceup = true;
        ids.push(p.uid);
        g.runner.discard.push(p);
    }
    g.apply(play).unwrap();
    assert_eq!(g.picks_remaining(), Some(3));
    let saved = serde_json::to_value(&g).unwrap();
    assert!(g.apply_picks(ids[..2].to_vec()).is_err());
    assert_eq!(serde_json::to_value(&g).unwrap(), saved);
    g.apply(Action::Select(ids[1])).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.picks_remaining(), Some(2));
    assert!(!g.actions().contains(&Action::Select(ids[0])));
    let before = g.runner.deck.len();
    g.apply_picks(vec![ids[2]]).unwrap();
    assert_eq!(g.runner.deck.len(), before + 2);
    assert_eq!(g.runner.discard.len(), 2);
    assert_eq!(g.runner.removed[0].id, id("harmony_ar_therapy").unwrap());
}

#[test]
fn set_aside_access_inside_a_replacement_is_independent_of_the_breach_counter() {
    let mut g = table();
    install(&mut g, "akamatsu_mem_chip");
    let play = printed(&mut g, "khusyuk");
    g.begin_recording();
    let first = g.corp.deck[0].uid;
    g.apply(play).unwrap();
    let price = Action::Runner(crate::runner::Choice::Amount(1));
    for _ in 0..16 {
        if g.actions().contains(&price) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(price).unwrap();
    let aside: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|entry| match &entry.fact {
            crate::Occurrence::SetAside {
                side: Corp,
                ids,
                batch: true,
            } => Some(ids.as_slice()),
            _ => None,
        })
        .collect();
    assert_eq!(aside, [&[id("hedge_fund").unwrap()][..]]);
    let mut g = restore(&g);
    let menu = g.apply_and_offer(Action::Select(first)).unwrap();
    assert!(g.run.is_some());
    for seat in [Corp, Runner] {
        assert_eq!(
            crate::view::view(&g, seat, &menu)["accessing"],
            serde_json::json!({"id":"hedge_fund","from":"rd","index":1})
        );
    }
}

#[test]
fn empty_resource_search_shuffles_and_continues_without_a_decline_only_prompt() {
    let mut g = table();
    let play = printed(&mut g, "meeting_of_minds");
    g.apply(play).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    let mut found = restore(&g);
    let random = g.random_index;
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.random_index > random);
    assert!(g.runner_pending.is_none());
    assert!(g.runner.resolving.is_empty());

    let target = found.runner.deck[0].uid;
    found.runner.deck[0].id = id("professional_contacts").unwrap();
    let menu = found.apply_and_offer(Action::Answer(true)).unwrap();
    let hand = found.runner.hand.len();
    let runner = crate::view::view(&found, Runner, &menu);
    assert_eq!(runner["actions"][0]["pickPurpose"], "recover");
    assert_eq!(runner["actions"][0]["pickVerbMessage"]["key"], "Reveal");
    assert!(runner.get("focus").is_none());
    let corp = crate::view::view(&found, Corp, &menu);
    assert!(!corp.to_string().contains("professional_contacts"));
    let mut found = restore(&found);
    found
        .apply(Action::Runner(crate::runner::Choice::Reveal(target)))
        .unwrap();
    assert_eq!(found.runner.hand.len(), hand + 1);
    let credits = found.runner.credits;
    found.apply(Action::Select(target)).unwrap();
    assert_eq!(found.runner.credits, credits + 1);
    assert!(found.runner.hand.iter().any(|p| p.uid == target));
}

#[test]
fn trashing_a_set_aside_card_pays_and_resolves_access_reactions_without_a_run() {
    let mut g = table();
    g.this_turn.successful = ["hq", "rd", "archives"].map(String::from).into();
    let program = install(&mut g, "audrey_v2");
    let play = printed(&mut g, "deep_dive");
    let deck_len = g.corp.deck.len();
    let target = g.corp.deck[0].uid;
    g.corp.deck[0].id = id("regolith_mining_license").unwrap();
    g.apply(play).unwrap();
    g.begin_recording();
    g.apply(Action::Select(target)).unwrap();
    assert!(g.activity().events.iter().any(|e| matches!(
        &e.fact,
        Occurrence::Accessed { card, direct: true, from, index: 1, total: None, public: true, origin: Some(crate::run::AccessOrigin::SetAside), .. }
        if card.uid == target && from == "rd"
    )));
    let mut g = restore(&g);
    assert!(g.run.is_none());
    let credits = g.runner.credits;
    g.begin_recording();
    g.apply(Action::Encounter(run::Choice::Trash(3))).unwrap();
    assert_eq!(g.runner.credits, credits - 3);
    assert_eq!(g.piece(program).unwrap().virus, 1);
    assert_eq!(
        g.runner_state.this_turn.central_access_trash,
        Some(g.serial)
    );
    assert_eq!(g.corp.discard[0].uid, target);
    let events = &g.activity().events;
    let moved = events
        .iter()
        .position(|e| {
            matches!(
                &e.fact, Occurrence::Trash { card, by: Some(Runner), from, .. }
                    if card.uid == target && from.zone() == "other" && from.origin(Corp) == Some("rd")
            )
        })
        .unwrap();
    let ended = events
        .iter()
        .position(|e| matches!(e.fact, Occurrence::AccessEnded))
        .unwrap();
    assert!(moved < ended);
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(target)));
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.runner_state.aside.is_none());
    assert_eq!(g.corp.deck.len(), deck_len - 1);
    assert_eq!(g.runner.credits, credits - 3);
    assert!(g.run.is_none() && g.this_turn.ran.is_empty());
}

#[test]
fn set_aside_access_restores_the_entire_choice_without_starting_a_run() {
    let mut g = table();
    g.this_turn.successful = ["hq", "rd", "archives"].map(String::from).into();
    let event = printed(&mut g, "deep_dive");
    let deck_len = g.corp.deck.len();
    let first = g.corp.deck[0].uid;
    let agenda = g.corp.deck[1].uid;
    g.corp.deck[1].id = id("offworld_office").unwrap();
    let menu = g.apply_and_offer(event).unwrap();
    let aside = crate::view::view(&g, Corp, &menu);
    assert!(aside["actions"].as_array().unwrap().is_empty());
    assert_eq!(aside["corp"]["other"][1]["otherZone"], "aside");
    assert_eq!(aside["corp"]["other"][1]["id"], "offworld_office");
    let menu = g.apply_and_offer(Action::Select(first)).unwrap();
    let face = crate::view::view(&g, Runner, &menu);
    assert_eq!(face["phase"], "access");
    assert_eq!(face["focus"]["otherZone"], "aside");
    assert_eq!(
        face["accessing"],
        serde_json::json!({"id":"hedge_fund","from":"rd","index":1})
    );
    assert!(face.get("run").is_none());
    g.apply(Action::Encounter(run::Choice::Leave)).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(first)));
    let mut declined = g.clone();
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.corp.deck.len(), deck_len);
    assert_eq!(declined.runner.clicks, 3);
    g.apply(Action::Select(agenda)).unwrap();
    assert_eq!(g.runner.clicks, 2);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Encounter(run::Choice::Steal)).unwrap();
    assert!(g.activity().events.iter().any(|e| matches!(
        &e.fact, Occurrence::Scored { card, side: Runner, from, .. }
            if card.uid == agenda && from.zone() == "other" && from.origin(Corp) == Some("rd")
    )));
    assert_eq!(g.corp.deck.len(), deck_len - 1);
    assert!(g.corp.resolving.is_empty());
    assert!(g.runner_state.aside.is_none());
    assert_eq!(g.runner.scored[0].uid, agenda);
    assert!(g.this_turn.ran.is_empty());
    assert_eq!(g.this_turn.successful.len(), 3);
}

#[test]
fn only_net_or_meat_damage_triggers_the_discarded_event() {
    use cards::behavior::Damage;
    for (damage, draw) in [(Damage::Net, 3), (Damage::Meat, 3), (Damage::Core, 0)] {
        let mut g = table();
        g.runner.hand.truncate(1);
        g.runner.hand[0].id = id("ive_had_worse").unwrap();
        g.suffer_damage(1, damage).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.hand.len(), draw);
    }
}

#[test]
fn printed_click_cost_and_priority_restriction_apply_before_payment() {
    let mut g = table();
    let income = printed(&mut g, "day_job");
    let mut short = g.clone();
    short.runner.clicks = 3;
    assert!(short.apply(income.clone()).is_err());
    assert_eq!(short.runner.credits, 12);
    g.apply(income).unwrap();
    assert_eq!((g.runner.clicks, g.runner.credits), (0, 20));

    let mut g = table();
    let run = printed(&mut g, "early_bird");
    // A click lost to an effect leaves the first action open.
    g.runner.clicks -= 1;
    assert!(g.actions().contains(&run));
    g.apply(Action::Credit).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert!(restore(&g).apply(run).is_err());
}

#[test]
fn failed_and_successful_runs_on_one_server_enable_both_last_turn_operations() {
    let mut g = table();
    g.this_turn.ran.push("hq".into());
    g.this_turn.successful.push("hq".into());
    run::start(&mut g, "hq", None, cards::Run::ANY).unwrap();
    run::finish(&mut g).unwrap();
    g.settle().unwrap();
    g.begin_turn(Corp).unwrap();
    let mut g = restore(&g);
    assert!(g.can_play(id("successful_demonstration").unwrap()));
    assert!(g.can_play(id("economic_warfare").unwrap()));
    assert!(g.can_play(id("neural_emp").unwrap()));
    g.begin_turn(Runner).unwrap();
    g.begin_turn(Corp).unwrap();
    assert!(!g.can_play(id("successful_demonstration").unwrap()));
    assert!(!g.can_play(id("neural_emp").unwrap()));
}

#[test]
fn shared_draw_waits_for_the_first_draw_filter_and_preflights_exhaustion() {
    let mut g = table();
    install(&mut g, "the_class_act");
    let event = printed(&mut g, "fisk_investment_seminar");
    g.apply(event).unwrap();
    assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeSharedDraw(3));
    let pick = Action::Select(g.runner.deck[0].uid);
    let mut short = restore(&g);
    short.corp.deck.truncate(2);
    short.apply(pick.clone()).unwrap();
    assert_eq!(short.reason.as_deref(), Some("exhaustion"));
    assert_eq!((short.corp.hand.len(), short.runner.hand.len()), (5, 4));
    g.apply(pick).unwrap();
    assert_eq!((g.corp.hand.len(), g.runner.hand.len()), (8, 7));
}

#[test]
fn all_grip_cards_move_before_a_trash_reaction_and_the_payout_waits() {
    let mut g = table();
    g.runner.hand[1].id = id("steelskin_scarring").unwrap();
    let event = printed(&mut g, "guinea_pig");
    g.apply(event).unwrap();
    assert!(g.runner.hand.is_empty());
    assert_eq!(g.runner.discard.len(), 4);
    let mut saved = restore(&g);
    let pool = saved.runner.credits;
    saved
        .apply(Action::Runner(runner::Choice::Confirm(true)))
        .unwrap();
    assert_eq!(saved.runner.credits, pool + 10);
    assert_eq!(saved.runner.hand.len(), 2);
    assert_eq!(saved.runner.discard.len(), 5);
}

#[test]
fn program_trash_pays_once_for_the_whole_selection_after_restore() {
    for (print, base) in [
        ("freelance_coding_contract", 0),
        ("reboot_freelance_coding_contract", 2),
    ] {
        let mut g = table();
        let play = printed(&mut g, print);
        for card in &mut g.runner.hand[1..=2] {
            card.id = id("cache").unwrap();
        }
        let targets = [g.runner.hand[1].uid, g.runner.hand[2].uid];
        g.apply(play).unwrap();
        let mut none = restore(&g);
        let before = none.runner.credits;
        none.apply(Action::Answer(false)).unwrap();
        assert_eq!(none.runner.credits, before + base);
        g.apply(Action::Select(targets[0])).unwrap();
        let mut branch = restore(&g);
        branch.begin_recording();
        branch.apply(Action::Select(targets[1])).unwrap();
        assert_eq!(branch.runner.credits, before + base + 4);
        let facts = &branch.activity().events;
        let trashed: Vec<_> = facts
            .iter()
            .filter_map(|e| match e.fact {
                crate::Occurrence::Trash {
                    card,
                    from: crate::Location::Hand,
                    by: Some(Runner),
                    ..
                } => Some(card.uid),
                _ => None,
            })
            .collect();
        assert_eq!(trashed, targets);
        let amounts: Vec<_> = facts
            .iter()
            .filter_map(|e| match &e.fact {
                crate::Occurrence::Credits(tx) => Some(tx.delta),
                _ => None,
            })
            .collect();
        assert_eq!(amounts, [base + 4]);
    }
}

#[test]
fn naming_offers_the_same_public_menu_with_an_empty_or_loaded_heap() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let play = printed(&mut g, "ark_lockdown");
    let mut empty = g.clone();
    empty.apply(play.clone()).unwrap();
    for card in ["sure_gamble", "legwork", "sure_gamble"] {
        let mut p = g.runner.deck.pop().unwrap();
        p.id = id(card).unwrap();
        p.faceup = true;
        g.runner.discard.push(p);
    }
    g.apply(play).unwrap();
    assert_eq!(empty.actions(), g.actions());
    let mut g = restore(&g);
    let named = id("sure_gamble").unwrap();
    g.begin_recording();
    g.apply(Action::Name(named)).unwrap();
    assert!(matches!(g.activity().events[0].fact,
        crate::Occurrence::NamedCard { side: Corp, print } if print == named));
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].id.name(), "legwork");
    assert_eq!(g.runner.removed.len(), 2);
}

fn operation(g: &mut Game, name: &str) {
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let op = printed(g, name);
    g.corp.credits = id(name).unwrap().card().cost.unwrap_or(0).max(10);
    g.apply(op).unwrap();
}

#[test]
fn deferred_click_losses_stack_and_resolve_once_after_the_start_window() {
    for refund in [false, true] {
        let mut g = table();
        g.side = Corp;
        g.active = Corp;
        g.corp.clicks = 3;
        g.corp.credits = 30;
        let policy = install(&mut g, "mca_austerity_policy");
        g.piece_mut(policy).unwrap().power = 2;
        if refund {
            install(&mut g, "adjusted_chronotype");
        }
        g.apply(Action::Ability {
            uid: policy,
            index: 0,
        })
        .unwrap();
        for _ in 0..2 {
            if g.phase == Phase::Action {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.phase, Phase::Action);
        let play = printed(&mut g, "load_testing");
        g.apply(play).unwrap();
        assert_eq!(g.runner.start_loss, 2);
        assert_eq!(g.piece(policy).unwrap().power, 3);

        g.begin_turn(Runner).unwrap();
        assert_eq!(g.runner.clicks, 4);
        g.apply(Action::Continue).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.runner.clicks, 4);
        g.begin_recording();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.runner.clicks, 2 + u8::from(refund));
        assert_eq!(g.runner.start_loss, 0);
        assert!(g.activity().events.iter().any(|entry| matches!(
            entry.fact,
            crate::Occurrence::Clicks {
                side: Runner,
                amount: -2,
                spent: false
            }
        )));
    }
}

#[test]
fn lethal_payment_identifies_the_card_without_announcing_a_play() {
    for name in ["finality", "running_hot"] {
        let mut g = table();
        g.runner.hand.truncate(1);
        let action = printed(&mut g, name);
        let source = Source::from(&g.runner.hand[0]);
        g.begin_recording();
        g.apply(action).unwrap();
        let events = &g.activity().events;
        assert!(
            !events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Played { .. }))
        );
        let damage = events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Damage { lethal: true, .. }))
            .unwrap();
        assert_eq!(damage.origin.cause, Cause::PrintOnly(source));
        let result = g.outcome.as_ref().unwrap();
        assert_eq!(result.receipt, Some(damage.id));
        assert_eq!(result.origin, Some(damage.origin));
    }
}

#[test]
fn a_failed_draw_belongs_to_the_operation_announced_after_its_payment() {
    let mut g = table();
    g.corp.deck.truncate(1);
    let top = Source::from(&g.corp.deck[0]);
    g.begin_recording();
    operation(&mut g, "hasty_relocation");
    let mut events = g.activity().events.iter();
    let cost = events
        .find(|e| {
            matches!(e.fact, Occurrence::Trash { card, from: Location::Deck, .. } if card == top)
        })
        .unwrap();
    let play = events
        .find(|e| matches!(e.fact, Occurrence::Played { .. }))
        .unwrap();
    let Cause::Play(source) = play.origin.cause else {
        panic!("missing operation cause")
    };
    assert_eq!(cost.origin.cause, Cause::PrintOnly(source));
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.outcome.as_ref().unwrap().origin, Some(play.origin));
}

#[test]
fn advancing_distinct_copies_preserves_the_authored_focus_during_the_whole_batch() {
    for (name, focused) in [("business_as_usual", false), ("shipment_from_kaguya", true)] {
        let mut g = table();
        let first = install(&mut g, "ice_wall");
        let second = install(&mut g, "ice_wall");
        operation(&mut g, name);
        if !focused {
            let choose = crate::view::view(&g, Corp, &g.actions());
            assert_eq!(choose["focus"]["id"], name);
            g.apply(Action::CorpChoice(crate::corp_extra::orders::Choice::Mode(
                ModeId::Advance,
            )))
            .unwrap();
        }
        for target in [second, first] {
            let menu = g.actions();
            let view = crate::view::view(&g, Corp, &menu);
            assert_eq!(view["focus"]["id"].as_str(), focused.then_some(name));
            assert_eq!(g.piece(second).unwrap().advancement, 0);
            if target == first {
                assert!(!menu.contains(&Action::Select(second)));
            }
            let mut saved = restore(&g);
            saved.apply(Action::Select(target)).unwrap();
            g = saved;
        }
        assert_eq!(g.piece(first).unwrap().advancement, 1);
        assert_eq!(g.piece(second).unwrap().advancement, 1);
    }
}

#[test]
fn a_second_mode_is_optional_after_the_first_group_and_keeps_the_other_benefit() {
    let mut g = table();
    g.runner.points = 3;
    let wall = install(&mut g, "ice_wall");
    let virus = install(&mut g, "fermenter");
    g.change_virus(virus, 2).unwrap();
    operation(&mut g, "business_as_usual");
    g.apply(Action::CorpChoice(crate::corp_extra::orders::Choice::Mode(
        ModeId::Advance,
    )))
    .unwrap();
    g.apply(Action::Select(wall)).unwrap();
    assert_eq!(g.piece(wall).unwrap().advancement, 1);
    let mut saved = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 2);
    saved.apply(Action::Answer(true)).unwrap();
    saved.apply(Action::Select(virus)).unwrap();
    assert_eq!(saved.piece(virus).unwrap().virus, 0);
}

#[test]
fn rezzing_denies_the_attack_while_declining_locks_out_all_ice_for_the_run() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    let action = printed(&mut g, "cyber_threat");
    g.apply(action).unwrap();
    g.apply(Action::Runner(runner::Choice::Assign(Some(
        "hq".to_owned(),
    ))))
    .unwrap();
    assert_eq!(g.side, Corp);
    let mut decline = restore(&g);
    let menu = decline.actions();
    assert_eq!(menu, [Action::Select(ice), Action::Answer(false)]);
    let observed = decline.observe(Corp, &menu).unwrap();
    assert_eq!(observed.offers[1].mode.as_deref(), Some("decline"));
    assert_eq!(observed.offers[1].answer, None);
    let row = &crate::view::view(&decline, Corp, &menu)["actions"][1];
    assert_eq!(row["mode"], "decline");
    assert_eq!(row["defaultDecline"], true);
    assert!(row.get("answer").is_none());
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.run.as_ref().unwrap().server, "hq");
    assert!(!decline.ice_rez_available(0));
    g.apply(Action::Select(ice)).unwrap();
    assert!(g.piece(ice).unwrap().rezzed);
    assert!(g.run.is_none());
}

#[test]
fn wagers_do_not_debit_the_pool_or_change_the_opponents_view_before_the_guess() {
    let mut g = table();
    let card = printed(&mut g, "push_your_luck");
    g.apply(card).unwrap();
    let before = g.runner.credits;
    g.begin_recording();
    let mut other = g.clone();
    g.apply(Action::Bid(1)).unwrap();
    other.apply(Action::Bid(4)).unwrap();
    assert_eq!(
        crate::view::view(&g, Corp, &g.actions()),
        crate::view::view(&other, Corp, &other.actions())
    );
    for state in [&g, &other] {
        assert!(
            !state
                .activity()
                .events
                .iter()
                .any(|entry| matches!(entry.fact, crate::Occurrence::Wager { .. }))
        );
    }
    let mut g = restore(&g);
    assert_eq!(g.runner.credits, before);
    let sealed = g.disclosure();
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(!g.reversible_since(sealed));
    assert!(matches!(
        g.activity().events[0].fact,
        crate::Occurrence::Wager {
            bid: 1,
            guess: crate::WagerGuess::Parity { odd: true }
        }
    ));
    other.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.credits, before - 1);
    assert_eq!(other.runner.credits, before + 4);
}

#[test]
fn wager_funding_waits_for_the_guess_and_settles_before_the_payout() {
    let mut g = table();
    let bank = install(&mut g, "net_mercur");
    g.piece_mut(bank).unwrap().credits = 1;
    let card = printed(&mut g, "push_your_luck");
    g.apply(card).unwrap();
    // Keep the Stealth credit when paying to play the event.
    g.apply(Action::Funding(0)).unwrap();
    let pool = g.runner.credits;
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(g.side, Corp);
    assert!(g.funding.is_none());
    assert_eq!(g.piece(bank).unwrap().credits, 1);
    assert_eq!(g.runner.credits, pool);

    for odd in [true, false] {
        let mut guessed = restore(&g);
        guessed.apply(Action::Answer(odd)).unwrap();
        assert_eq!(guessed.side, Runner);
        assert_eq!(guessed.runner.credits, pool);
        for used in [0, 1] {
            assert!(guessed.actions().contains(&Action::Funding(used)));
            let mut paid = restore(&guessed);
            paid.apply(Action::Funding(used)).unwrap();
            assert_eq!(paid.piece(bank).unwrap().credits, 1 - used);
            assert_eq!(
                paid.runner.credits,
                pool + used - 1 + if odd { 0 } else { 2 }
            );
            assert!(paid.funding.is_none());
        }
    }
}

#[test]
fn an_offered_run_can_be_refused_but_an_accepted_run_cannot_be_abandoned() {
    let mut g = table();
    let uid = g.corp.hand[0].uid;
    operation(&mut g, "an_offer_you_cant_refuse");
    g.apply(Action::Runner(crate::runner::Choice::Assign(Some(
        "hq".into(),
    ))))
    .unwrap();
    assert_eq!(g.side, Runner);
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.corp.points, 1);
    assert_eq!(decline.corp.scored[0].uid, uid);
    g.apply(Action::Answer(true)).unwrap();
    assert!(
        g.run
            .as_ref()
            .is_some_and(|r| r.run_effects().no_jack_out && r.server == "hq")
    );
    assert_eq!(g.corp.points, 0);
}

#[test]
fn only_the_first_copy_of_a_rewarded_operation_refunds_a_click() {
    let mut g = table();
    operation(&mut g, "subliminal_messaging");
    assert_eq!(g.corp.clicks, 3);
    let mut g = restore(&g);
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    let next = printed(&mut g, "subliminal_messaging");
    g.apply(next).unwrap();
    assert_eq!(g.corp.clicks, 2);
    assert_eq!(g.corp.credits, 12);
    assert_eq!(
        g.corp_start_sources()
            .filter(|p| p.id == id("subliminal_messaging").unwrap())
            .count(),
        2
    );
    g.last_runner.attempted = true;
    assert!(
        g.corp_start_sources()
            .all(|p| p.id != id("subliminal_messaging").unwrap())
    );
}

#[test]
fn declining_direct_access_scores_the_operation_instead_of_removing_it() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.last_runner.trashed_corp = true;
    let operation_uid = g.corp.hand[0].uid;
    operation(&mut g, "hangeki");
    g.apply(Action::Select(ice)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.runner.scored.iter().any(|p| p.uid == operation_uid));
    assert_eq!(g.runner.points, -1);
    assert!(!g.corp.removed.iter().any(|p| p.uid == operation_uid));
}

#[test]
fn off_run_trash_targets_keep_the_same_purpose_after_restore() {
    let mut g = table();
    let ice = install(&mut g, "colossus");
    g.piece_mut(ice).unwrap().rezzed = false;
    let programs = [install(&mut g, "cleaver"), install(&mut g, "buzzsaw")];
    install(&mut g, "daily_casts");
    g.runner.tags = 1;
    operation(&mut g, "unleash");
    g.apply(Action::Select(ice)).unwrap();
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Subroutine(1),
    ))
    .unwrap();
    let mut g = restore(&g);
    let legal = g.actions();
    assert_eq!(legal.len(), programs.len());
    let seat = g.observe(Corp, &legal).unwrap();
    for (a, offer) in legal.iter().zip(&seat.offers) {
        assert!(matches!(a, Action::Select(uid) if programs.contains(uid)));
        assert_eq!(offer.pick_purpose, Some(PickPurpose::Trash));
        assert_eq!(crate::view::action(&g, a)["pickPurpose"], "trash");
    }
    g.apply(Action::Select(programs[1])).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == programs[0]));
    assert_eq!(g.runner.discard.last().unwrap().uid, programs[1]);
}

#[test]
fn a_subroutine_fired_outside_a_run_cannot_end_the_action_phase() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.runner.tags = 1;
    operation(&mut g, "unleash");
    assert_eq!(g.runner.tags, 0);
    g.apply(Action::Select(ice)).unwrap();
    assert!(g.piece(ice).unwrap().rezzed);
    assert!(g.actions().contains(&Action::Answer(false)));
    let mut g = restore(&g);
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Subroutine(0),
    ))
    .unwrap();
    assert_eq!(g.active, Corp);
    assert!(g.run.is_none());
    assert!(g.corp.clicks > 0);
}

#[test]
fn optional_score_rechecks_locks_after_placing_all_counters() {
    for locked in [true, false] {
        let mut g = table();
        let agenda = install(&mut g, "hostile_takeover");
        g.piece_mut(agenda).unwrap().rezzed = false;
        if locked {
            g.block_scoring(agenda, None);
        }
        g.active = Corp;
        g.side = Corp;
        g.corp.clicks = 3;
        g.corp.credits = 17;
        let op = printed(&mut g, "big_deal");
        g.apply(op).unwrap();
        g.apply(Action::Select(agenda)).unwrap();
        assert_eq!(g.piece(agenda).unwrap().advancement, 4);
        assert_eq!(g.actions().contains(&Action::Answer(true)), !locked);
        if !locked {
            let mut next = restore(&g);
            next.apply(Action::Answer(true)).unwrap();
            assert_eq!(next.corp.scored[0].uid, agenda);
        }
    }
}

#[test]
fn paired_installs_defer_counters_and_lock_both_cards_until_the_end_of_the_turn() {
    let mut g = table();
    g.corp.hand[1].id = id("ice_wall").unwrap();
    g.corp.hand[2].id = id("hostile_takeover").unwrap();
    let a = g.corp.hand[1].uid;
    let b = g.corp.hand[2].uid;
    operation(&mut g, "mitosis");
    g.apply(Action::Select(a)).unwrap();
    assert_eq!(g.piece(a).unwrap().advancement, 0);
    let mut g = restore(&g);
    g.apply(Action::Select(b)).unwrap();
    for uid in [a, b] {
        assert_eq!(g.piece(uid).unwrap().advancement, 2);
        assert!(g.install_locked(uid));
    }
    g.begin_turn(Runner).unwrap();
    assert!(!g.install_locked(a) && !g.install_locked(b));
}

#[test]
fn discarding_to_cycle_draws_only_after_the_same_number_has_been_recycled() {
    let mut g = table();
    let archived = g.corp.deck.pop().unwrap();
    let other = archived.uid;
    g.corp.discard.push(archived);
    let a = g.corp.hand[1].uid;
    let b = g.corp.hand[2].uid;
    let original = g.corp.hand.len();
    operation(&mut g, "simulation_reset");
    g.apply(Action::Select(a)).unwrap();
    assert_eq!(g.corp.discard.len(), 1);
    let mut g = restore(&g);
    g.apply(Action::Select(b)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.hand.len(), original - 3);
    let mut g = restore(&g);
    assert!(g.apply_picks(vec![a]).is_err());
    g.apply_picks(vec![other, b]).unwrap();
    assert_eq!(g.corp.hand.len(), original - 1);
    assert_eq!(g.corp.discard.len(), 1);
    assert_eq!(g.corp.discard[0].uid, a);
}

#[test]
fn search_only_installs_the_found_copy_even_with_the_same_title_in_hand() {
    let mut g = table();
    let card = id("professional_contacts").unwrap();
    g.runner.hand[1].id = card;
    let held = g.runner.hand[1].uid;
    g.runner.deck[2].id = card;
    let target = g.runner.deck[2].uid;
    let event = printed(&mut g, "hostage");
    g.apply(event).unwrap();
    g.apply(Action::Runner(runner::Choice::Reveal(target)))
        .unwrap();
    let mut g = restore(&g);
    let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
    assert!(!g.actions().contains(&pick(held)));
    g.apply(pick(target)).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == target));
    assert!(g.runner.hand.iter().any(|p| p.uid == held));
}

#[test]
fn trash_cost_keeps_the_program_available_for_its_own_reinstall() {
    let mut g = table();
    let program = install(&mut g, "unity");
    g.runner.hand[1].id = id("corroder").unwrap();
    let event = printed(&mut g, "scavenge");
    g.apply(event).unwrap();
    if g.actions().contains(&Action::Select(program)) {
        g.apply(Action::Select(program)).unwrap();
    }
    let mut g = restore(&g);
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
    let before = g.runner.credits;
    g.apply(Action::Runner(runner::Choice::Pick(program)))
        .unwrap();
    assert_eq!(g.runner.credits, before);
    assert!(g.rig.iter().any(|p| p.uid == program));
}

#[test]
fn naming_excludes_the_played_print_and_reclaims_only_chosen_copies() {
    for (pool, room) in [(5, false), (5, true), (crate::CURRENT_CARD_POOL, false)] {
        let mut g = table();
        g.pool_version = pool;
        g.formats = ["standard".into(), "standard".into()];
        g.announced = room;
        let name = id("hedge_fund").unwrap();
        let reclaim = id("reclamation_order").unwrap();
        let first = g.corp.deck.pop().unwrap();
        let second = g.corp.deck.pop().unwrap();
        let chosen = second.uid;
        g.corp.discard.extend([first, second]);
        operation(&mut g, "reclamation_order");
        let mut g = restore(&g);
        let options = g.actions();
        assert!(!options.contains(&Action::Name(reclaim)));
        assert_eq!(
            options.contains(&Action::Name(id("bellona").unwrap())),
            !room
        );
        assert!(options.contains(&Action::Name(name)));
        g.apply(Action::Name(name)).unwrap();
        let mut g = restore(&g);
        g.apply_picks(vec![chosen]).unwrap();
        assert_eq!(g.revealed, [name]);
        assert!(g.corp.hand.iter().any(|p| p.uid == chosen));
        assert_eq!(g.corp.discard.iter().filter(|p| p.id == name).count(), 1);
    }
}

#[test]
fn selected_title_does_not_disclose_or_move_matching_copies_before_confirm() {
    let mut g = table();
    let print = id("pad_campaign").unwrap();
    for p in &mut g.corp.deck[..3] {
        p.id = print;
    }
    let first = g.corp.deck[2].uid;
    let next = g.corp.deck[0].uid;
    let other = g.corp.deck[3].uid;
    operation(&mut g, "localized_product_line");
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    assert!(g.revealed.is_empty());
    assert!(!g.actions().contains(&Action::Select(other)));
    assert!(!g.actions().contains(&Action::Select(first)));
    assert_eq!(g.picks_remaining(), Some(2));
    g.apply_picks(vec![next]).unwrap();
    assert_eq!(g.revealed, [print, print]);
    let added: Vec<_> = g
        .corp
        .hand
        .iter()
        .filter(|p| p.id == print)
        .map(|p| p.uid)
        .collect();
    assert_eq!(added, [first, next]);
}

#[test]
fn swapping_score_areas_keeps_counters_and_recalculates_both_owners() {
    let mut g = table();
    g.runner.tags = 1;
    let mut corp = g.corp.deck.pop().unwrap();
    corp.id = id("hostile_takeover").unwrap();
    let first = corp.uid;
    g.enter_score_area(corp, Corp, false).unwrap();
    let mut runner = g.corp.deck.pop().unwrap();
    runner.id = id("project_beale").unwrap();
    runner.agenda = 1;
    let second = runner.uid;
    g.enter_score_area(runner, Runner, false).unwrap();
    assert_eq!((g.corp.points, g.runner.points), (1, 2));
    let mut smart = g.clone();
    smart.manual_windows[Corp as usize] = false;
    smart.begin_recording();
    operation(&mut smart, "exchange_of_information");
    let forced = smart
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::ForcedChoice {
                side: Corp,
                prompt: crate::ForcedPrompt::SwapScored(prior),
                id,
            } => Some((prior, id)),
            _ => None,
        })
        .collect::<Vec<_>>();
    let ours = id("hostile_takeover").unwrap();
    let theirs = id("project_beale").unwrap();
    assert_eq!(forced, [(None, ours), (Some(ours), theirs)]);
    assert_eq!(smart.corp.scored[0].uid, second);
    assert_eq!(smart.runner.scored[0].uid, first);
    operation(&mut g, "exchange_of_information");
    assert_eq!(g.legal_actions(), [Action::Select(first)]);
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(second)).unwrap();
    let changes = g
        .activity()
        .events
        .iter()
        .filter_map(|entry| match entry.fact {
            Occurrence::ScoreLeft { reason, .. } => Some(reason),
            Occurrence::Scored { .. } => panic!("a swap is not a new score or steal"),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(changes, [crate::ScoreExit::Exchange; 2]);
    assert_eq!((g.corp.points, g.runner.points), (3, 1));
    assert_eq!(g.corp.scored[0].agenda, 1);
    assert_eq!(g.runner.scored[0].uid, first);
}

#[test]
fn forced_rez_keeps_the_declined_ice_private_and_skips_an_unaffordable_offer() {
    let mut g = table();
    let first = install(&mut g, "ice_wall");
    let second = install(&mut g, "palisade");
    for uid in [first, second] {
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    let play = printed(&mut g, "forged_activation_orders");
    g.apply(play).unwrap();
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    assert!(g.actions().contains(&Action::Answer(true)));
    let hidden = crate::view::view(&g, Runner, &[]);
    assert!(hidden.get("focus").is_none());
    assert!(!hidden.to_string().contains("ice_wall"));
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == first && !p.faceup));
    assert_eq!(g.server("hq").unwrap().ice[0].uid, second);
    g.corp.credits = 0;
    g.phase = Phase::Action;
    g.side = Runner;
    let play = printed(&mut g, "forged_activation_orders");
    g.apply(play).unwrap();
    g.apply(Action::Select(second)).unwrap();
    assert!(g.server("hq").unwrap().ice.is_empty());
}

#[test]
fn remote_advancement_excludes_only_the_chosen_copy_from_direct_access() {
    let mut g = table();
    let target = install(&mut g, "pad_campaign");
    g.piece_mut(target).unwrap().rezzed = false;
    let card = g.server_mut("hq").unwrap().root.pop().unwrap();
    g.servers.push(crate::Server {
        id: "remote1".into(),
        root: vec![card],
        ice: Vec::new(),
    });
    let other = install(&mut g, "pad_campaign");
    let play = printed(&mut g, "queens_gambit");
    g.apply(play).unwrap();
    assert_eq!(g.actions(), [Action::Select(target)]);
    g.apply(Action::Select(target)).unwrap();
    let mut g = restore(&g);
    let before = g.runner.credits;
    g.apply(Action::Runner(runner::Choice::Amount(2))).unwrap();
    assert_eq!(g.runner.credits, before + 4);
    assert_eq!(g.piece(target).unwrap().advancement, 2);
    g.this_turn
        .successful
        .extend(["hq", "rd", "archives"].map(str::to_owned));
    g.phase = Phase::Action;
    g.side = Runner;
    let play = printed(&mut g, "quest_completed");
    g.apply(play).unwrap();
    assert_eq!(g.actions(), [Action::Select(other)]);
    g.apply(Action::Select(other)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Encounter(run::Choice::Leave)).unwrap();
    assert!(g.run.is_none() && g.this_turn.breached.is_empty());
}

#[test]
fn a_chosen_server_gives_the_other_seat_only_its_own_ice() {
    let mut g = table();
    let hq = install(&mut g, "ice_wall");
    let other = install(&mut g, "palisade");
    let ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(ice);
    let play = printed(&mut g, "kraken");
    assert!(!g.actions().contains(&play));
    g.this_turn.stole = true;
    g.apply(play).unwrap();
    g.apply(Action::Runner(runner::Choice::Assign(Some(
        "hq".to_owned(),
    ))))
    .unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    assert_eq!(g.actions(), [Action::Select(hq)]);
    g.apply(Action::Select(hq)).unwrap();
    assert!(g.server("hq").unwrap().ice.is_empty());
    assert_eq!(g.server("rd").unwrap().ice[0].uid, other);
}

#[test]
fn damage_prevention_blocks_additional_damage_costs_but_not_unpreventable_effects() {
    use trace7_cards::behavior::Damage;
    let mut g = table();
    g.this_turn.successful.push("hq".to_owned());
    let play = printed(&mut g, "leverage");
    g.apply(play).unwrap();
    assert_eq!(g.side, Corp);
    g.apply(Action::Answer(false)).unwrap();
    let mut g = restore(&g);
    let hand = g.runner.hand.len();
    g.damage(1, Damage::Net).unwrap();
    assert_eq!(g.runner.hand.len(), hand);
    let cost = printed(&mut g, "running_hot");
    assert!(!g.can_play(id("running_hot").unwrap()));
    assert!(!g.actions().contains(&cost));
    g.unpreventable_damage(g.corp.identity.uid, 1, Damage::Net)
        .unwrap();
    assert_eq!(g.runner.hand.len(), hand - 1);
}

#[test]
fn derez_group_remains_uncommitted_until_selection_finishes() {
    let mut g = table();
    let first = install(&mut g, "ice_wall");
    let second = install(&mut g, "palisade");
    let source = g.runner.identity.uid;
    g.effects(
        Runner,
        source,
        &[Effect::RunnerPile(cards::selection::RunnerPile::DerezMany(
            3,
        ))],
    )
    .unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(first)).unwrap();
    assert!(g.piece(first).unwrap().rezzed);
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(first)));
    g.apply(Action::Select(second)).unwrap();
    for uid in [first, second] {
        let p = g.piece(uid).unwrap();
        assert!(!p.rezzed && p.runner_seen);
    }
}

#[test]
fn transfer_locks_destination_before_offering_only_other_advanced_cards() {
    use crate::corp_extra::orders::Choice::Amount;
    let mut g = table();
    let wall = install(&mut g, "ice_wall");
    let source = install(&mut g, "palisade");
    g.piece_mut(source).unwrap().advancement = 3;
    g.piece_mut(wall).unwrap().advancement = 1;
    operation(&mut g, "trick_of_light");
    assert!(!g.actions().contains(&Action::Answer(false)));
    g.apply(Action::Select(wall)).unwrap();
    assert!(!g.actions().contains(&Action::Select(wall)));
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.piece(wall).unwrap().advancement, 1);
    g.apply(Action::Select(source)).unwrap();
    let mut g = restore(&g);
    assert!(g.apply(Action::CorpChoice(Amount(3))).is_err());
    g.apply(Action::CorpChoice(Amount(2))).unwrap();
    assert_eq!(g.piece(source).unwrap().advancement, 1);
    assert_eq!(g.piece(wall).unwrap().advancement, 3);
}

#[test]
fn revealed_programs_fund_income_while_the_other_cards_go_to_the_grip() {
    let mut g = table();
    let prints = ["cleaver", "sure_gamble", "leech", "diesel"].map(|name| id(name).unwrap());
    for (p, print) in g.runner.deck.iter_mut().zip(prints) {
        p.id = print;
    }
    let hand = g.runner.hand.len();
    let credits = g.runner.credits;
    let play = printed(&mut g, "inject");
    g.apply(play).unwrap();
    assert_eq!(g.revealed, prints);
    assert_eq!(
        g.runner.credits,
        credits - id("inject").unwrap().card().cost.unwrap_or_default() + 2
    );
    assert_eq!(g.runner.hand.len(), hand + 1);
    let added = &g.runner.hand[hand - 1..];
    assert_eq!([added[0].id, added[1].id], [prints[1], prints[3]]);
    assert_eq!(
        g.runner
            .discard
            .iter()
            .filter(|p| p.id.card().kind == Kind::Program)
            .count(),
        2
    );
}

#[test]
fn voluntary_mill_only_offers_faceup_equipment_at_or_under_the_chosen_cost() {
    use crate::corp_extra::orders::Choice::Amount;
    let mut g = table();
    g.last_runner.attempted = true;
    let cheap = install(&mut g, "akamatsu_mem_chip");
    let expensive = install(&mut g, "cleaver");
    let facedown = install(&mut g, "leech");
    g.piece_mut(facedown).unwrap().faceup = false;
    let count = g.corp.deck.len();
    operation(&mut g, "power_shutdown");
    let cost = g.piece(cheap).unwrap().id.card().cost.unwrap();
    assert!(g.piece(expensive).unwrap().id.card().cost.unwrap() > cost);
    g.apply(Action::CorpChoice(Amount(cost))).unwrap();
    assert_eq!(g.side, Runner);
    assert_eq!(g.corp.deck.len(), count - cost as usize);
    assert_eq!(g.actions(), [Action::Select(cheap)]);
    let mut g = restore(&g);
    assert!(g.apply(Action::Select(facedown)).is_err());
    g.apply(Action::Select(cheap)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == cheap));
}

#[test]
fn paid_retaliation_binds_the_eligible_copy_and_keeps_the_runner_choice() {
    use cards::Condition;
    let mut g = table();
    let effect = definition(id("wake_up_call").unwrap()).unwrap();
    let beta = definition(id("hellion_beta_test").unwrap()).unwrap();
    assert_eq!(
        g.unmet_requirement(effect),
        Some(Condition::TrashedCorpLastTurn)
    );
    g.this_turn.trashed_corp = true;
    g.begin_turn(Corp).unwrap();
    assert_eq!(
        g.unmet_requirement(beta),
        Some(Condition::TrashedDuringAccessLastTurn)
    );
    g.runner_state.access_trash = Some(g.serial - 1);
    assert_eq!(g.unmet_requirement(beta), None);
    let mut g = table();
    g.last_runner.trashed_corp = true;
    assert_eq!(
        g.unmet_requirement(effect),
        Some(Condition::TargetAvailable)
    );
    let equipment = install(&mut g, "akamatsu_mem_chip");
    let program = install(&mut g, "cleaver");
    operation(&mut g, "wake_up_call");
    assert!(g.apply(Action::Select(program)).is_err());
    g.apply(Action::Select(equipment)).unwrap();
    assert_eq!(g.side, Runner);
    let mut accept = restore(&g);
    let before = g.runner.hand.len();
    accept.apply(Action::Answer(true)).unwrap();
    assert_eq!(accept.runner.hand.len(), before);
    assert!(accept.runner.discard.iter().any(|p| p.uid == equipment));
    assert_eq!(accept.corp.removed[0].id.name(), "wake_up_call");
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.hand.len(), before - 4);
    assert!(g.rig.iter().any(|p| p.uid == equipment));
}

#[test]
fn effective_tags_cap_free_rezzes_and_the_choice_cannot_be_declined() {
    let mut g = table();
    g.runner.tags = 2;
    let ids = ["ice_wall", "palisade", "enigma"].map(|name| {
        let uid = install(&mut g, name);
        g.piece_mut(uid).unwrap().rezzed = false;
        uid
    });
    operation(&mut g, "shoot_the_moon");
    let cost = g.corp.credits;
    assert_eq!(g.picks_remaining(), Some(2));
    assert!(!g.actions().contains(&Action::Answer(false)));
    g.apply(Action::Select(ids[0])).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Answer(false)));
    assert!(!g.piece(ids[0]).unwrap().rezzed);
    g.apply(Action::Select(ids[2])).unwrap();
    assert_eq!(g.corp.credits, cost);
    assert_eq!(
        ids.map(|uid| g.piece(uid).unwrap().rezzed),
        [true, false, true]
    );
}

#[test]
fn income_and_derez_are_deferred_until_the_last_ice_is_chosen() {
    let mut g = table();
    let first = install(&mut g, "ice_wall");
    let second = install(&mut g, "palisade");
    operation(&mut g, "realloc");
    let before = g.corp.credits;
    let expected = [first, second]
        .into_iter()
        .map(|uid| g.piece(uid).unwrap().id.card().cost.unwrap())
        .sum::<i16>();
    assert_eq!(g.picks_remaining(), Some(2));
    g.apply(Action::Select(second)).unwrap();
    assert_eq!(g.corp.credits, before);
    assert!(g.piece(second).unwrap().rezzed);
    let mut g = restore(&g);
    assert!(g.apply(Action::Select(second)).is_err());
    assert!(g.apply(Action::Answer(false)).is_err());
    g.apply(Action::Select(first)).unwrap();
    assert_eq!(g.corp.credits, before + expected);
    assert!(!g.piece(first).unwrap().rezzed && !g.piece(second).unwrap().rezzed);
}

#[test]
fn protected_copy_is_paid_once_and_unprotected_rig_cards_leave_as_a_group() {
    use crate::corp_extra::orders::Choice::Type;
    let mut g = table();
    let first = install(&mut g, "akamatsu_mem_chip");
    let second = install(&mut g, "akamatsu_mem_chip");
    let icebreaker = install(&mut g, "cleaver");
    let virus = install(&mut g, "leech");
    g.last_runner.stole = true;
    g.runner.credits = 5;
    operation(&mut g, "game_over");
    let mut programs = restore(&g);
    programs
        .apply(Action::CorpChoice(Type(Kind::Program)))
        .unwrap();
    assert_eq!(
        programs.actions(),
        [Action::Select(virus), Action::Answer(false)]
    );
    programs.apply(Action::Answer(false)).unwrap();
    assert!(programs.rig.iter().any(|p| p.uid == icebreaker));
    assert!(!programs.rig.iter().any(|p| p.uid == virus));
    assert_eq!(programs.bad_pub, 1);

    g.apply(Action::CorpChoice(Type(Kind::Hardware))).unwrap();
    assert_eq!(g.side, Runner);
    let mut save = restore(&g);
    assert!(save.apply(Action::Select(virus)).is_err());
    save.apply(Action::Select(first)).unwrap();
    assert_eq!(save.runner.credits, 2);
    assert!(save.rig.iter().any(|p| p.uid == first));
    assert!(!save.rig.iter().any(|p| p.uid == second));
    assert_eq!(save.bad_pub, 1);
    g.runner.credits = 6;
    g.apply(Action::Select(first)).unwrap();
    let mut restored = restore(&g);
    assert!(restored.apply(Action::Select(first)).is_err());
    restored.apply(Action::Select(second)).unwrap();
    assert_eq!(restored.runner.credits, 0);
    assert_eq!(restored.rig.len(), 4);
    assert_eq!(restored.bad_pub, 1);
}

#[test]
fn saved_type_declarations_follow_the_kind_across_menu_orders_and_reject_stale_values() {
    use crate::corp_extra::orders::Choice::{Amount, Type};
    let mut g = table();
    let resource = install(&mut g, "daily_casts");
    let hardware = install(&mut g, "akamatsu_mem_chip");
    g.last_runner.stole = true;
    g.last_runner.successful.ensure_total(1);
    g.runner.hand[0].id = id("daily_casts").unwrap();

    // Standard Procedure puts Resource second. Game Over instead has
    // Hardware there, and does not offer Agenda at all.
    let mut gain = restore(&g);
    operation(&mut gain, "standard_procedure");
    let option = Action::CorpChoice(Type(Kind::Resource));
    assert_eq!(gain.actions()[1], option);
    let saved = serde_json::to_vec(&option).unwrap();
    let before = gain.corp.credits;
    gain.apply(option.clone()).unwrap();
    assert_eq!(gain.corp.credits, before + 2);

    operation(&mut g, "game_over");
    let mut g = restore(&g);
    assert_eq!(g.actions()[1], Action::CorpChoice(Type(Kind::Hardware)));
    let menu = g.actions();
    let credits = g.runner.credits;
    for invalid in [Type(Kind::Agenda), Amount(1)] {
        assert!(g.apply(Action::CorpChoice(invalid)).is_err());
        assert_eq!(g.actions(), menu);
        assert_eq!(g.runner.credits, credits);
        assert_eq!(g.rig.len(), 2);
    }
    let answer = serde_json::from_slice(&saved).unwrap();
    let mut reordered = menu.clone();
    reordered.reverse();
    let observation = g.observe(Corp, &reordered).unwrap();
    for (action, offer) in reordered.iter().zip(&observation.offers) {
        let Action::CorpChoice(Type(kind)) = action else {
            panic!("expected a typed declaration")
        };
        assert_eq!(offer.mode.as_deref(), Some(kind.name()));
        assert_eq!(offer.amount, None);
    }
    assert_eq!(g.playback_mode(&answer).as_deref(), Some("resource"));
    let projected = crate::view::action(&g, &answer);
    assert_eq!(projected["mode"], "resource");
    assert_eq!(projected["terms"]["detail"]["key"], "{0} card");
    g.apply(answer).unwrap();
    assert_eq!(
        g.actions(),
        [Action::Select(resource), Action::Answer(false)]
    );
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == hardware));
    assert!(g.runner.discard.iter().any(|p| p.uid == resource));
}

#[test]
fn type_declarations_resolve_against_actual_grip_and_keep_copy_handles_hidden() {
    use crate::corp_extra::orders::Choice::{Amount, Type};
    let mut g = table();
    let wall = install(&mut g, "ice_wall");
    g.runner.hand[0].id = id("cleaver").unwrap();
    g.last_runner.successful.ensure_total(1);
    let n = g.runner.hand.len() - 1;
    let mut pay = restore(&g);
    operation(&mut pay, "focus_group");
    let before = pay.corp.credits;
    pay.apply(Action::CorpChoice(Type(Kind::Event))).unwrap();
    assert_eq!(pay.revealed.len(), n + 1);
    assert_eq!(pay.actions().len(), n + 1);
    pay.apply(Action::CorpChoice(Amount(2))).unwrap();
    assert_eq!(pay.corp.credits, before);
    pay.apply(Action::Select(wall)).unwrap();
    assert_eq!(pay.corp.credits, before - 2);
    assert_eq!(pay.piece(wall).unwrap().advancement, 2);

    let mut gain = restore(&g);
    operation(&mut gain, "standard_procedure");
    let before = gain.corp.credits;
    gain.apply(Action::CorpChoice(Type(Kind::Event))).unwrap();
    assert_eq!(gain.corp.credits, before + n as i16 * 2);

    let picked = g.runner.hand[1].uid;
    operation(&mut g, "touch_ups");
    g.apply(Action::Select(wall)).unwrap();
    g.apply(Action::CorpChoice(Type(Kind::Event))).unwrap();
    assert_eq!(g.piece(wall).unwrap().advancement, 2);
    let own = crate::view::view(&g, Corp, &g.actions());
    assert_eq!(own["actions"][0]["id"], "sure_gamble");
    assert!(own["actions"][0].get("card").is_none());
    assert!(g.apply(Action::Select(g.runner.hand[0].uid)).is_err());
    g.apply(Action::Select(picked)).unwrap();
    let mut g = restore(&g);
    assert!(g.apply(Action::Select(picked)).is_err());
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.hand.len(), n);
    assert!(g.runner.deck.iter().any(|p| p.uid == picked));
}

#[test]
fn a_granted_transaction_keeps_its_origin_through_the_income_draw_and_cleanup() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.identity.id = id("the_zwicky_group_invisible_hands").unwrap();
    g.corp.credits = 10;
    g.corp.clicks = 3;
    let grant = install(&mut g, "plutus");
    let mut archived = g.corp.deck.pop().unwrap();
    archived.id = id("petty_cash").unwrap();
    archived.faceup = true;
    let copy = archived.uid;
    g.corp.hand[0].id = archived.id;
    let held = g.corp.hand[0].uid;
    g.discard_card(archived);
    g.begin_recording();
    g.trigger(grant, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(copy)).unwrap();

    assert_eq!((g.corp.credits, g.corp.clicks), (12, 3));
    assert!(g.corp.resolving.iter().any(|p| p.uid == copy));
    let play = g
        .activity()
        .events
        .iter()
        .find(|e| {
            matches!(
                &e.fact,
                Occurrence::Played { card, from: Location::Discard, .. } if card.uid == copy
            )
        })
        .unwrap()
        .origin;
    let hand = g.corp.hand.len();
    for take in [true, false] {
        let mut next = restore(&g);
        next.begin_recording();
        next.apply(Action::Answer(take)).unwrap();
        assert_eq!(next.corp.clicks, 4);
        assert_eq!(next.corp.hand.len(), hand + usize::from(take));
        assert!(next.corp.hand.iter().any(|p| p.uid == held));
        assert_eq!(next.corp.removed[0].uid, copy);
        assert!(next.corp.discard.is_empty());
        let received = next
            .activity()
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e.fact,
                    Occurrence::Clicks {
                        side: Corp,
                        amount: 1,
                        spent: false
                    }
                )
            })
            .map(|e| e.origin)
            .collect::<Vec<_>>();
        assert_eq!(received, [play]);
    }
}

#[test]
fn a_granted_play_rewards_a_deck_copy_without_removing_it_or_rewarding_hq() {
    for from_hand in [true, false] {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.corp.clicks = 3;
        g.corp.credits = 10;
        let p = if from_hand {
            &mut g.corp.hand[0]
        } else {
            &mut g.corp.deck[0]
        };
        p.id = id("petty_cash").unwrap();
        let copy = p.uid;
        g.play_operation(copy).unwrap();
        g.settle().unwrap();
        assert_eq!(g.corp.credits, 12);
        assert_eq!(g.corp.clicks, if from_hand { 3 } else { 4 });
        assert_eq!(g.corp.discard[0].uid, copy);
        assert!(g.corp.removed.is_empty());
    }
}

#[test]
fn first_action_replay_refunds_its_click_and_removes_only_the_resolving_copy() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 10;
    let ordinary = printed(&mut g, "petty_cash");
    let mut card = g.corp.deck.pop().unwrap();
    card.id = id("petty_cash").unwrap();
    let uid = card.uid;
    g.discard_card(card);
    let archive = Action::Play { uid, cost: 3 };
    let row = crate::view::action(&g, &archive);
    assert_eq!(row["dynamic"], "discard-action");
    let mut played = restore(&g);
    played.apply(ordinary.clone()).unwrap();
    assert_eq!((played.corp.clicks, played.corp.credits), (2, 12));
    assert_eq!(played.corp.discard.len(), 2);
    g.apply(archive.clone()).unwrap();
    assert_eq!((g.corp.clicks, g.corp.credits), (3, 12));
    assert_eq!(g.corp.removed[0].uid, uid);
    assert!(g.corp.discard.is_empty());
    for mut game in [played, g] {
        game.apply(Action::Continue).unwrap();
        game.apply(Action::Continue).unwrap();
        assert!(!game.actions().contains(&archive));
        assert!(!game.actions().contains(&ordinary));
    }
}

#[test]
fn suspended_mode_resumes_only_after_install_and_keeps_the_prior_choice_spent() {
    let mut g = table();
    let mode = |index| Action::CorpChoice(crate::corp_extra::orders::Choice::Mode(index));
    g.corp.hand[1].id = id("offworld_office").unwrap();
    let agenda = g.corp.hand[1].uid;
    g.corp.hand[2].id = id("palisade").unwrap();
    let ice = g.corp.hand[2].uid;
    operation(&mut g, "red_level_clearance");
    g.apply(mode(ModeId::InstallNonAgenda)).unwrap();
    assert!(!g.actions().contains(&Action::Select(agenda)));
    g.apply(Action::Select(ice)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid: ice,
        server: Some("hq".into()),
        cost: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    assert_eq!(
        g.actions(),
        [
            mode(ModeId::GainCredits),
            mode(ModeId::DrawCards),
            mode(ModeId::GainClick)
        ]
    );
    let view = crate::view::view(&g, Corp, &g.actions());
    assert_eq!(view["effectChoices"]["rows"][3]["taken"], 1);
    assert!(
        crate::view::view(&g, Runner, &g.actions())
            .get("effectChoices")
            .is_none()
    );
    assert!(g.apply(mode(ModeId::InstallNonAgenda)).is_err());
    g.apply(mode(ModeId::GainClick)).unwrap();
    assert_eq!(g.corp.clicks, 3);
    assert!(g.corp.resolving.is_empty());
}

#[test]
fn repeated_install_keeps_the_original_hq_private_and_requotes_each_destination() {
    for spare in [false, true] {
        let mut g = table();
        g.corp.hand[1].id = id("palisade").unwrap();
        g.corp.hand[2].id = id("ice_wall").unwrap();
        if spare {
            g.corp.hand[3].id = id("enigma").unwrap();
        }
        let first = g.corp.hand[1].uid;
        let second = g.corp.hand[2].uid;
        let third = g.corp.hand[3].uid;
        operation(&mut g, "shipment_from_mirrormorph");
        g.apply(Action::Select(first)).unwrap();
        let mut saved = restore(&g);
        assert!(
            !crate::view::view(&saved, Runner, &saved.actions())
                .to_string()
                .contains("palisade")
        );
        let hq = |uid, cost| Action::Install {
            uid,
            server: Some("hq".into()),
            cost,
        };
        saved.apply(hq(first, 0)).unwrap();
        assert!(saved.apply(Action::Select(first)).is_err());
        saved.apply(Action::Select(second)).unwrap();
        assert!(saved.apply(hq(second, 0)).is_err());
        saved.apply(hq(second, 1)).unwrap();
        assert_eq!(saved.phase, Phase::Replace);
        let mut saved = restore(&saved);
        let before = saved.corp.credits;
        saved.apply(Action::Answer(false)).unwrap();
        assert_eq!(saved.corp.credits, before - 1);
        assert_eq!(saved.server("hq").unwrap().ice.len(), 2);
        if spare {
            assert_eq!(
                saved.actions(),
                [Action::Select(third), Action::Answer(false)]
            );
            saved.apply(Action::Answer(false)).unwrap();
            assert!(saved.corp.hand.iter().any(|p| p.uid == third));
        } else {
            // No legal third installation. A stale decline must not answer
            // anything in the following priority window.
            assert_eq!(saved.actions(), [Action::Continue]);
            assert!(saved.apply(Action::Answer(false)).is_err());
        }
        assert!(saved.prompt.is_none());
    }
}

#[test]
fn a_split_discount_is_spent_once_even_when_a_replacement_was_reviewed() {
    let mut g = table();
    install(&mut g, "palisade");
    let mut ice = g.corp.deck.pop().unwrap();
    ice.id = id("palisade").unwrap();
    let target = ice.uid;
    g.corp.discard.push(ice);
    g.manual_funding[Corp as usize] = true;
    operation(&mut g, "reanimation_protocol");
    g.apply(Action::Select(target)).unwrap();
    g.apply(Action::Install {
        uid: target,
        server: Some("hq".into()),
        cost: 0,
    })
    .unwrap();
    g.apply(Action::Answer(false)).unwrap();
    let mut split = restore(&g);
    let pay = |n| Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(n));
    let before = split.corp.credits;
    assert_eq!(split.actions().first(), Some(&pay(1)));
    assert!(split.apply(pay(11)).is_err());
    split.apply(pay(1)).unwrap();
    assert!(split.piece(target).unwrap().rezzed);
    assert_eq!(split.corp.credits, before);
    assert_eq!(split.bad_pub, 1);
    g.apply(pay(10)).unwrap();
    assert_eq!(
        g.corp.credits,
        before - id("palisade").unwrap().card().cost.unwrap()
    );
    assert_eq!(g.bad_pub, 1);
}

#[test]
fn advancement_for_a_tag_follows_the_card_through_installation() {
    let mut g = table();
    g.runner.tags = 1;
    g.corp.hand[1].id = id("palisade").unwrap();
    let target = g.corp.hand[1].uid;
    operation(&mut g, "greasing_the_palm");
    g.apply(Action::Select(target)).unwrap();
    g.apply(Action::Install {
        uid: target,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.runner.tags, 1);
    assert_eq!(declined.piece(target).unwrap().advancement, 0);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.piece(target).unwrap().advancement, 1);
}

#[test]
fn resource_trace_tracks_the_install_and_rotates_the_disclosed_handle() {
    let mut g = table();
    g.runner.hand[0].id = id("telework_contract").unwrap();
    let place = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install { .. }))
        .unwrap();
    g.apply(place).unwrap();
    let uid = g.rig[0].uid;
    let old_handle = g.handle(&g.rig[0]);
    g.begin_turn(Corp).unwrap();
    g.phase = Phase::Action;
    operation(&mut g, "hellion_alpha_test");
    g.apply(Action::Bid(0)).unwrap();
    let mut failed = restore(&g);
    failed.apply(Action::Bid(2)).unwrap();
    assert_eq!(failed.bad_pub, 1);
    assert_eq!(failed.rig[0].uid, uid);
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Select(uid)).unwrap();
    assert!(g.rig.is_empty());
    let top = &g.runner.deck[0];
    assert_eq!(top.uid, uid);
    assert!(!top.faceup);
    assert_ne!(g.handle(top), old_handle);
}

#[test]
fn operation_consequence_survives_an_empty_picker() {
    let mut g = table();
    g.accessed_turn = Some(g.serial - 1);
    operation(&mut g, "under_the_bus");
    assert_eq!(g.bad_pub, 1);
    assert!(g.prompt.is_none());
}

#[test]
fn a_facedown_program_does_not_remove_the_empty_target_warning() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.runner.tags = 1;
    let play = printed(&mut g, "retribution");
    let empty = crate::view::action(&g, &play);
    assert_eq!(empty["playWarningMessage"]["key"], "Nothing to trash");
    install(&mut g, "cleaver");
    g.rig[0].faceup = false;
    assert_eq!(crate::view::action(&g, &play), empty);
    g.apply(play).unwrap();
    assert!(g.prompt.is_none());
    assert_eq!(g.rig.len(), 1);
}

#[test]
fn terminal_trace_resumes_after_the_first_bid_and_a_tie_is_a_failure() {
    let mut g = table();
    g.last_runner.attempted = true;
    g.begin_recording();
    operation(&mut g, "hard_hitting_news");
    let play = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Played { .. }))
        .unwrap()
        .clone();
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(g.corp.credits, 6);
    assert_eq!(g.side, Runner);
    let mut tied = restore(&g);
    tied.begin_recording();
    tied.apply(Action::Bid(5)).unwrap();
    let losses = tied
        .activity()
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.fact,
                crate::Occurrence::Clicks {
                    side: Corp,
                    amount: -2,
                    spent: false
                }
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(losses.len(), 1);
    assert_eq!(losses[0].origin.invocation, play.origin.invocation);
    assert_eq!(losses[0].parent, Some(play.id));
    assert_eq!(
        losses[0].origin.cause,
        crate::Cause::PrintOnly(play.origin.cause.source().unwrap())
    );
    assert_eq!(tied.runner.tags, 0);
    assert_eq!(tied.corp.clicks, 0);
    assert_eq!(tied.runner.credits, 7);
    g.apply(Action::Bid(4)).unwrap();
    assert_eq!(g.runner.tags, 4);
    assert_eq!(g.corp.clicks, 0);
}

#[test]
fn winning_trace_margin_limits_eligible_hardware_even_after_recovery() {
    let mut g = table();
    let cheap = install(&mut g, "akamatsu_mem_chip");
    let costly = install(&mut g, "dzmz_optimizer");
    g.last_runner.successful.ensure_total(1);
    operation(&mut g, "power_grid_overload");
    g.apply(Action::Bid(2)).unwrap();
    g.apply(Action::Bid(3)).unwrap();
    assert_eq!(g.actions(), [Action::Select(cheap)]);
    let mut saved = restore(&g);
    assert!(saved.apply(Action::Select(costly)).is_err());
    saved.apply(Action::Select(cheap)).unwrap();
    assert_eq!(saved.runner.discard[0].uid, cheap);
    assert_eq!(saved.rig[0].uid, costly);
}

#[test]
fn trace_uses_the_win_margin_and_skips_empty_pools() {
    let mut g = table();
    g.last_runner.stole = true;
    operation(&mut g, "midseason_replacements");
    g.apply(Action::Bid(1)).unwrap();
    g.apply(Action::Bid(5)).unwrap();
    assert_eq!(g.runner.tags, 2);

    let mut g = table();
    g.runner.tags = 3;
    g.runner.credits = 0;
    operation(&mut g, "threat_level_alpha");
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.runner.tags, 6);
    assert_eq!(g.corp.clicks, 1);
}

#[test]
fn saved_heap_pair_keeps_the_first_virus_in_place_until_commit() {
    let mut g = table();
    let copies = ["leech", "botulus", "sure_gamble"].map(|name| {
        let mut piece = g.runner.deck.pop().unwrap();
        piece.id = id(name).unwrap();
        piece.faceup = true;
        let uid = piece.uid;
        g.runner.discard.push(piece);
        uid
    });
    let play = printed(&mut g, "deja_vu");
    g.apply(play).unwrap();
    g.apply(Action::Select(copies[0])).unwrap();
    assert_eq!(g.runner.discard.len(), 3);
    assert_eq!(
        g.actions(),
        [Action::Select(copies[1]), Action::Answer(false)]
    );
    let mut saved = restore(&g);
    assert!(saved.apply(Action::Select(copies[0])).is_err());
    assert!(saved.apply(Action::Select(copies[2])).is_err());
    saved.apply(Action::Select(copies[1])).unwrap();
    assert_eq!(
        saved
            .runner
            .hand
            .iter()
            .skip(4)
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        copies[..2]
    );
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.hand.last().unwrap().uid, copies[0]);
    assert_eq!(g.runner.discard[0].uid, copies[1]);
}

#[test]
fn shuffle_redraw_keeps_pending_cards_private_until_the_batch_finishes() {
    let mut g = table();
    operation(&mut g, "special_report");
    let first = g.corp.hand[0].uid;
    let second = g.corp.hand[1].uid;
    let original = g.corp.hand[0].handle;
    g.apply(Action::Select(first)).unwrap();
    assert_eq!(g.corp.hand[0].handle, original);
    let mut saved = restore(&g);
    assert!(saved.apply_picks(vec![first]).is_err());
    saved.apply_picks(vec![second]).unwrap();
    assert_eq!(saved.corp.hand.len(), 4);
    assert_eq!(saved.corp.deck.len(), 7);
    assert_ne!(saved.piece(first).unwrap().handle, original);
    assert!(saved.selected.is_empty());
    assert!(saved.corp.resolving.is_empty());
}

#[test]
fn returning_an_installed_host_and_child_never_trashes_the_selected_child() {
    let mut g = table();
    let host = install(&mut g, "akamatsu_mem_chip");
    let child = install(&mut g, "leech");
    g.piece_mut(child).unwrap().host = Some(host);
    g.runner.tags = 1;
    operation(&mut g, "self_growth_program");
    let mut g = restore(&g);
    g.apply_picks(vec![host, child]).unwrap();
    assert!(g.rig.is_empty());
    assert!(g.runner.discard.is_empty());
    assert_eq!(g.runner.hand.len(), 7);
    assert!(g.runner.hand.iter().all(|p| p.host.is_none()));
}

#[test]
fn shuffle_and_redraw_defers_removing_the_played_event_through_draw_choices() {
    let mut g = table();
    install(&mut g, "the_class_act");
    let mut discarded = g.runner.deck.pop().unwrap();
    discarded.faceup = true;
    g.runner.discard.push(discarded);
    let play = printed(&mut g, "levy_ar_lab_access");
    g.apply(play).unwrap();
    assert_eq!(g.runner.resolving.len(), 1);
    assert!(g.runner.hand.is_empty() && g.runner.discard.is_empty() && g.runner.removed.is_empty());
    let mut g = restore(&g);
    g.apply(Action::Select(g.runner.deck[0].uid)).unwrap();
    assert_eq!(g.runner.hand.len(), 5);
    assert!(g.runner.discard.is_empty());
    assert_eq!(g.runner.removed[0].id.name(), "levy_ar_lab_access");
}

#[test]
fn hosted_protection_can_be_declined_then_spent_once_across_a_restore() {
    let mut g = table();
    let host = install(&mut g, "telework_contract");
    install(&mut g, "telework_contract");
    let play = printed(&mut g, "on_the_lam");
    let event = g.runner.hand[0].uid;
    g.apply(play).unwrap();
    g.apply(Action::Select(host)).unwrap();
    assert_eq!(g.piece(event).unwrap().host, Some(host));
    assert!(!g.rig.iter().any(|p| p.uid == event));

    // A tag used as a cost must never open a prevention window.
    let mut cost = restore(&g);
    cost.phase = Phase::Action;
    let source = install(&mut cost, "eru_ayase_pessoa");
    cost.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert_eq!(cost.runner.tags, 1);
    assert_eq!(cost.run.as_ref().unwrap().server, "archives");

    g.tag(4).unwrap();
    g.settle().unwrap();
    let mut decline = restore(&g);
    let avoid = |n| Action::Runner(runner::Choice::Amount(n));
    assert!(!g.actions().contains(&avoid(4)));
    g.apply(avoid(2)).unwrap();
    assert_eq!(g.runner.tags, 2);
    assert!(g.runner.discard.iter().any(|p| p.uid == event));
    assert!(g.rig.iter().any(|p| p.uid == host));

    decline.apply(avoid(0)).unwrap();
    assert_eq!(decline.runner.tags, 4);
    let hand = decline.runner.hand.len();
    decline.damage(4, cards::behavior::Damage::Net).unwrap();
    let mut decline = restore(&decline);
    assert!(!decline.actions().contains(&Action::Prevent(4)));
    decline.apply(Action::Prevent(3)).unwrap();
    assert_eq!(decline.runner.hand.len(), hand - 1);
    assert!(decline.runner.discard.iter().any(|p| p.uid == event));
}

#[test]
fn the_first_stop_can_be_paid_or_prevented_only_once_even_after_reopening() {
    let mut g = table();
    install(&mut g, "pad_campaign");
    let ice = install(&mut g, "ice_wall");
    let play = printed(&mut g, "shred");
    g.apply(play).unwrap();
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    let hand = g.corp.hand.len();
    run::end_from_card(&mut g, ice).unwrap();
    g.settle().unwrap();
    assert_eq!(g.side, Corp);
    let mut decline = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.hand.len(), hand - 1);
    assert!(g.corp.discard.last().unwrap().faceup);
    assert!(g.run.is_none());

    decline.apply(Action::Answer(false)).unwrap();
    assert!(decline.run.is_some());
    run::end_from_card(&mut decline, ice).unwrap();
    decline.settle().unwrap();
    assert!(decline.run.is_none());
    assert_eq!(decline.corp.hand.len(), hand);
}

#[test]
fn empty_hq_can_accept_a_free_stop_but_cannot_pay_for_an_occupied_root() {
    for occupied in [false, true] {
        let mut g = table();
        if occupied {
            install(&mut g, "manegarm_skunkworks");
        }
        let ice = install(&mut g, "ice_wall");
        g.corp.hand.clear();
        let play = printed(&mut g, "shred");
        g.apply(play).unwrap();
        g.apply(Action::Runner(runner::Choice::Run("hq".into())))
            .unwrap();
        run::end_from_card(&mut g, ice).unwrap();
        g.settle().unwrap();
        if occupied {
            assert!(g.run.as_ref().is_some_and(|r| r.prevented_stop));
            assert!(g.prompt.is_none());
        } else {
            assert_eq!(g.side, Corp);
            assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
            let mut saved = restore(&g);
            saved.apply(Action::Answer(true)).unwrap();
            assert!(saved.run.is_none());
        }
    }
}

#[test]
fn a_stop_reveals_one_hq_batch_for_root_cards_including_hosted_ice() {
    use crate::{Location, Occurrence};

    let mut g = table();
    let center = install(&mut g, "awakening_center");
    install(&mut g, "manegarm_skunkworks");
    let mut hosted = g.corp.deck.pop().unwrap();
    hosted.id = id("ansel_1_0").unwrap();
    hosted.host = Some(center);
    g.server_mut("hq").unwrap().root.push(hosted);
    let ice = install(&mut g, "ice_wall");
    g.corp.hand.truncate(3);
    g.corp.hand[0].id = id("palisade").unwrap();
    let play = printed(&mut g, "shred");
    g.apply(play).unwrap();
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    run::end_from_card(&mut g, ice).unwrap();
    g.settle().unwrap();

    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.run.is_none());
    assert!(g.corp.hand.is_empty());
    let mut facts = g.activity().events.iter().filter_map(|e| match &e.fact {
        f @ (Occurrence::Reveal { .. } | Occurrence::Trash { .. }) => Some(f),
        _ => None,
    });
    let Some(Occurrence::Reveal {
        side: Corp,
        ids,
        from: Some(Location::Hand),
        by_source: false,
    }) = facts.next()
    else {
        panic!("expected a public HQ reveal before any trash")
    };
    assert_eq!(ids.len(), 3);
    for id in ids {
        assert!(matches!(facts.next(), Some(Occurrence::Trash {
            card, from: Location::Hand, by: Some(Corp), faceup: true, ..
        }) if card.print == *id));
    }
    assert!(facts.next().is_none());
}

#[test]
fn a_free_nonvirus_install_returns_only_the_same_program_on_run_end() {
    let mut g = table();
    g.runner.credits = 3;
    g.runner.deck[0].id = id("cleaver").unwrap();
    g.runner.deck[1].id = id("leech").unwrap();
    let program = g.runner.deck[0].uid;
    let virus = g.runner.deck[1].uid;
    let play = printed(&mut g, "beta_build");
    g.begin_recording();
    g.apply(play).unwrap();
    assert!(
        !g.actions()
            .contains(&Action::Runner(runner::Choice::Pick(virus)))
    );
    g.apply(Action::Runner(runner::Choice::Pick(program)))
        .unwrap();
    assert_eq!(g.runner.credits, 0);
    assert!(g.rig.iter().any(|p| p.uid == program));
    g.apply(Action::Runner(runner::Choice::Run("archives".into())))
        .unwrap();
    let original = crate::Source::from(g.piece(program).unwrap());
    let play_origin = g.run.as_ref().unwrap().initiating_play().unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    run::finish(&mut g).unwrap();
    g.settle().unwrap();
    assert!(g.activity().events.iter().any(|entry| {
        entry.origin == play_origin
            && matches!(
                entry.fact,
                crate::Occurrence::Returned { card, hand: None, public: true, .. }
                    if card == original
            )
    }));
    assert_ne!(g.runner.deck[0].handle, original.handle);
    assert!(g.rig.iter().all(|p| p.uid != program));
    assert_eq!(g.runner.deck[0].uid, program);
    assert!(g.runner.deck.iter().any(|p| p.uid == virus));
}

#[test]
fn smart_ice_swap_keeps_the_first_pick_and_resolves_only_the_forced_second() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let first = install(&mut g, "ice_wall");
    let visible = install(&mut g, "tithe");
    let last = install(&mut g, "palisade");
    for uid in [first, last] {
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    let play = printed(&mut g, "reshape");
    g.apply(play).unwrap();
    let picks = g.actions();
    assert_eq!(picks.len(), 2);
    assert!(!picks.contains(&Action::Select(visible)));
    g.apply(Action::Select(last)).unwrap();
    let ice = &g.server("hq").unwrap().ice;
    assert_eq!(
        ice.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [last, visible, first]
    );
    assert!(g.selected.is_empty());
}

#[test]
fn a_failed_run_still_charges_the_source_after_a_restore() {
    let mut g = table();
    let event = printed(&mut g, "stimhack");
    g.apply(event).unwrap();
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    assert_eq!(crate::pay::ordinary(&g), 21);
    let mut g = restore(&g);
    run::finish(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.core, 1);
    assert_eq!(g.runner.hand.len(), 3);
    assert_eq!(g.runner.discard.len(), 2);
    assert!(g.runner.resolving.is_empty());
    assert_eq!(crate::pay::ordinary(&g), 12);
}

#[test]
fn runner_can_remove_bad_publicity_or_allow_the_corp_to_shuffle_one_card() {
    let mut g = table();
    let card = install(&mut g, "akamatsu_mem_chip");
    let keep = install(&mut g, "leech");
    g.bad_pub = 1;
    operation(&mut g, "scapegoat");
    assert_eq!(g.side, Runner);
    let mut saved = restore(&g);
    saved.apply(Action::Answer(true)).unwrap();
    assert_eq!(saved.bad_pub, 0);
    assert_eq!(saved.rig.len(), 2);

    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.side, Corp);
    let mut g = restore(&g);
    g.apply(Action::Select(card)).unwrap();
    assert_eq!(g.bad_pub, 1);
    assert_eq!(g.rig[0].uid, keep);
    assert!(g.runner.deck.iter().any(|p| p.uid == card && !p.faceup));
}

#[test]
fn private_filter_keeps_its_choices_and_positions_until_the_order_is_complete() {
    let mut g = table();
    let top: Vec<_> = g.corp.deck.iter().take(5).map(|p| p.uid).collect();
    operation(&mut g, "cultivate");
    g.apply(Action::Select(top[1])).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(top[3])).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == top[1]));
    assert!(g.corp.hand.iter().any(|p| p.uid == top[3]));
    assert_eq!(g.picks_remaining(), Some(3));
    g.apply(Action::Select(top[4])).unwrap();
    let mut saved = restore(&g);
    assert_eq!(saved.corp.deck[0].uid, top[0]);
    saved.apply_picks(vec![top[2], top[0]]).unwrap();
    assert_eq!(
        saved.corp.deck[..3]
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [top[4], top[2], top[0]]
    );
    assert!(saved.selected.is_empty());
}

#[test]
fn top_operations_waive_the_additional_cost_only_and_never_extend_the_prefix() {
    for (name, count) in [
        ("accelerated_diagnostics", 3),
        ("reboot_accelerated_diagnostics", 2),
    ] {
        let mut g = table();
        for (card, print) in g.corp.deck.iter_mut().zip([
            "backroom_machinations",
            "scorched_earth",
            "hedge_fund",
            "hedge_fund",
        ]) {
            card.id = id(print).unwrap();
        }
        let ids: Vec<_> = g.corp.deck.iter().map(|p| p.uid).collect();
        // No removable tag. The first card can waive that cost, the
        // second card still needs the Runner to be tagged to play it.
        assert!(!g.can_play(id("backroom_machinations").unwrap()));
        operation(&mut g, name);
        assert!(g.actions().contains(&Action::Select(ids[0])));
        assert!(!g.actions().contains(&Action::Select(ids[1])));
        assert_eq!(g.actions().contains(&Action::Select(ids[2])), count == 3);
        let mut saved = restore(&g);
        let balance = g.corp.credits;
        saved.apply(Action::Select(ids[0])).unwrap();
        assert_eq!(saved.runner.tags, 0);
        assert!(saved.corp.scored.iter().any(|p| p.uid == ids[0]));
        assert_eq!(
            saved.corp.credits,
            balance - saved.operation_cost(id("backroom_machinations").unwrap())
        );
        assert!(!saved.actions().contains(&Action::Select(ids[count])));
        if count == 3 {
            saved.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(saved.corp.deck[0].uid, ids[count]);
        assert!(saved.corp.discard.iter().any(|p| p.uid == ids[1]));
    }
}

#[test]
fn hosted_ice_is_rezzed_but_has_no_position_to_replace() {
    let mut g = table();
    let center = install(&mut g, "awakening_center");
    let child = crate::test_support::hosted_ice(&mut g, center, "eli_1_0", true);
    let mut income = restore(&g);
    let cost = id("peak_efficiency").unwrap().card().cost.unwrap_or(0);
    operation(&mut income, "peak_efficiency");
    assert_eq!(income.corp.credits, 11 - cost);

    let source = g.corp.hand[0].uid;
    g.corp.hand[0].id = id("mutate").unwrap();
    let (payment, effect) = g.play_payment(source, child).unwrap();
    assert!(matches!(payment, Payment::TrashedHostedIce));
    assert!(matches!(
        effect,
        Effect::Corp(cards::CorpEffect::Orders(cards::Orders::InstallFirstIce(
            None
        )))
    ));
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    assert!(g.can_play(id("mutate").unwrap()));
    g.corp.deck[0].id = id("ice_wall").unwrap();
    let revealed = g.corp.deck[0].uid;
    let price = id("mutate").unwrap().card().cost.unwrap_or(0);
    operation(&mut g, "mutate");
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(child)]);
    g.apply(Action::Select(child)).unwrap();
    let g = restore(&g);
    assert!(g.corp.discard.iter().any(|p| p.uid == child));
    assert!(g.corp.deck.iter().any(|p| p.uid == revealed));
    assert!(g.server("hq").unwrap().ice.is_empty());
    assert!(g.piece(center).unwrap().rezzed);
    assert_eq!(g.corp.credits, 10 - price);
}

#[test]
fn replacing_the_last_ice_retains_its_remote_until_install_and_rez() {
    for print in ["mutate", "reboot_mutate"] {
        let mut g = table();
        assert!(!g.can_play(id(print).unwrap()));
        let uid = install(&mut g, "palisade");
        let outgoing = g.server_mut("hq").unwrap().ice.pop().unwrap();
        let mut site = crate::Server::new("remote1".into());
        site.ice.push(outgoing);
        g.servers.push(site);
        g.next_remote = 2;
        g.corp.deck[1].id = id("palisade").unwrap();
        let incoming = g.corp.deck[1].uid;
        operation(&mut g, print);
        let remaining = g.corp.credits;
        let mut g = restore(&g);
        g.apply(Action::Select(uid)).unwrap();
        let ice = &g.server("remote1").unwrap().ice[0];
        assert_eq!(ice.uid, incoming);
        assert!(ice.rezzed);
        assert!(g.corp.discard.iter().any(|p| p.uid == uid));
        assert_eq!(g.corp.credits, remaining);
    }
}

#[test]
fn paid_install_sequence_reserves_the_price_and_rechecks_rez_funds() {
    use crate::corp_extra::orders::Choice::Amount;
    let mut g = table();
    g.corp.hand[1].id = id("nico_campaign").unwrap();
    g.corp.hand[2].id = id("nico_campaign").unwrap();
    let selected = g.corp.hand[1].uid;
    operation(&mut g, "ad_blitz");
    let mut g = restore(&g);
    g.apply(Action::CorpChoice(Amount(7))).unwrap();
    assert_eq!(g.corp.credits, 3);
    assert_eq!(g.actions().len(), 2);
    g.apply(Action::Select(selected)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid: selected,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    assert!(g.piece(selected).unwrap().rezzed);
    assert_eq!(g.corp.credits, 1);
    // There were more requests, but the second advertisement became
    // unaffordable when the first was rezzed.
    assert!(!g.actions().contains(&Action::Select(g.corp.hand[0].uid)));
    assert!(g.prompt.is_none());
}

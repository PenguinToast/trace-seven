use super::*;
use crate::{
    id,
    test_support::{install, restore, table},
};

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
    assert_eq!(saved.runner_state.install_discount, 0);
    g.apply(Action::Runner(runner::Choice::Pass)).unwrap();
    assert_eq!(g.runner_state.install_discount, 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == fresh));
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
fn set_aside_access_restores_the_entire_choice_without_starting_a_run() {
    let mut g = table();
    g.successful = ["hq", "rd", "archives"].map(String::from).into();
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
    g.apply(Action::Encounter(run::Choice::Steal)).unwrap();
    assert_eq!(g.corp.deck.len(), deck_len - 1);
    assert!(g.corp.resolving.is_empty());
    assert!(g.runner_state.aside.is_none());
    assert_eq!(g.runner.scored[0].uid, agenda);
    assert!(g.ran.is_empty());
    assert_eq!(g.successful.len(), 3);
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
    g.ran.push("hq".into());
    g.successful.push("hq".into());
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
    g.apply(Action::Name(id("sure_gamble").unwrap())).unwrap();
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].id.name(), "legwork");
    assert_eq!(g.runner.removed.len(), 2);
}

fn operation(g: &mut Game, name: &str) {
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 10;
    let op = printed(g, name);
    g.apply(op).unwrap();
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
    g.apply(mode(3)).unwrap();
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
    assert_eq!(g.actions(), [mode(0), mode(1), mode(2)]);
    let view = crate::view::view(&g, Corp, &g.actions());
    assert_eq!(view["effectChoices"]["rows"][3]["taken"], 1);
    assert!(
        crate::view::view(&g, Runner, &g.actions())
            .get("effectChoices")
            .is_none()
    );
    assert!(g.apply(mode(3)).is_err());
    g.apply(mode(2)).unwrap();
    assert_eq!(g.corp.clicks, 3);
    assert!(g.corp.resolving.is_empty());
}

#[test]
fn repeated_install_keeps_the_original_hq_private_and_requotes_each_destination() {
    let mut g = table();
    g.corp.hand[1].id = id("palisade").unwrap();
    g.corp.hand[2].id = id("ice_wall").unwrap();
    let first = g.corp.hand[1].uid;
    let second = g.corp.hand[2].uid;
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
    // In manual mode the last optional pick is declined explicitly.
    assert_eq!(saved.actions(), vec![Action::Answer(false)]);
    saved.apply(Action::Answer(false)).unwrap();
    assert!(saved.prompt.is_none());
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
    assert_eq!(empty["playWarning"], "Nothing to trash");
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
    g.ran_last_turn = true;
    operation(&mut g, "hard_hitting_news");
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(g.corp.credits, 6);
    assert_eq!(g.side, Runner);
    let mut tied = restore(&g);
    tied.apply(Action::Bid(5)).unwrap();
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
    g.successful_last_turn = true;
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
    g.stolen_last_turn = true;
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

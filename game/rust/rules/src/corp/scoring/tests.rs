use crate::{
    Action, Game, Phase,
    Side::{self, Corp, Runner},
    Uid, id,
    test_support::{install, restore, table},
    view::view,
};

fn steal(g: &mut Game, archives: bool) -> Uid {
    let mut p = g.corp.deck.pop().unwrap();
    p.id = id("project_vacheron").unwrap();
    let uid = p.uid;
    if archives {
        g.corp.discard.push(p);
    } else {
        g.corp.deck.insert(0, p);
    }
    g.steal(uid).unwrap();
    g.settle().unwrap();
    uid
}

fn start(g: &mut Game, side: Side) {
    g.begin_turn(side).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
}

#[test]
fn archives_and_corp_scores_are_immediate_but_rd_waits_four_runner_turns() {
    let mut g = table();
    g.runner.points = g.goal - 3;
    let mut archives = g.clone();
    steal(&mut archives, true);
    assert_eq!(archives.winner, Some(Runner));
    assert_eq!(archives.runner.scored[0].agenda, 0);

    let mut scored = g.clone();
    let id = install(&mut scored, "project_vacheron");
    scored.piece_mut(id).unwrap().advancement = 5;
    scored.active = Corp;
    scored.side = Corp;
    scored.phase = Phase::Response;
    scored.apply(Action::Score(id)).unwrap();
    assert_eq!(scored.corp.points, 3);
    assert_eq!(scored.corp.scored[0].agenda, 0);

    let uid = steal(&mut g, false);
    assert!(g.this_turn.stole);
    for viewer in [Corp, Runner] {
        let board = view(&g, viewer, &[]);
        assert_eq!(board["runner"]["scored"][0]["scoreEffect"], true);
        assert_eq!(board["runner"]["scored"][0]["counters"]["agenda"], 4);
    }
    for n in (1..=4).rev() {
        start(&mut g, Corp);
        assert_eq!(g.piece(uid).unwrap().agenda, n);
        assert_eq!(g.runner.points, g.goal - 3);
        assert!(g.winner.is_none());
        start(&mut g, Runner);
        assert_eq!(g.piece(uid).unwrap().agenda, n - 1);
    }
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.runner.points, g.goal);
}

#[test]
fn old_pool_restores_keep_agenda_counters_but_only_the_corp_earns_the_bonus() {
    for pool in [1, 4, crate::CURRENT_CARD_POOL] {
        for print in [
            "project_beale",
            "market_research",
            "domestic_sleepers",
            "megaprix_qualifier",
        ] {
            let mut g = table();
            g.pool_version = pool;
            let mut p = g.corp.deck.pop().unwrap();
            p.id = id(print).unwrap();
            let (uid, base) = (p.uid, p.id.card().points.unwrap());
            p.agenda = 1;
            g.enter_score_area(p, Corp, false).unwrap();
            assert_eq!(g.corp.points, base + 1);
            let (p, _) = g
                .leave_score_area(Corp, uid, crate::ScoreExit::Move)
                .unwrap();
            g.enter_score_area(p, Runner, false).unwrap();
            let mut g = restore(&g);
            assert_eq!((g.corp.points, g.runner.points), (0, base));
            assert_eq!(g.piece(uid).unwrap().agenda, 1);
            for seat in [Corp, Runner] {
                assert_eq!(
                    view(&g, seat, &[])["runner"]["scored"][0]["scoreEffect"],
                    false
                );
            }
            let (p, _) = g
                .leave_score_area(Runner, uid, crate::ScoreExit::Move)
                .unwrap();
            g.enter_score_area(p, Corp, false).unwrap();
            assert_eq!((g.corp.points, g.runner.points), (base + 1, 0));
        }
    }
}

#[test]
fn moving_between_scores_preserves_the_counters_and_reapplies_the_entry_effect() {
    let mut g = table();
    let uid = steal(&mut g, false);
    let (card, _) = g
        .leave_score_area(Runner, uid, crate::ScoreExit::Move)
        .unwrap();
    g.enter_score_area(card, Corp, false).unwrap();
    start(&mut g, Runner);
    assert_eq!(g.corp.points, 3);
    assert_eq!(g.piece(uid).unwrap().agenda, 4);
    g.begin_recording();
    let (card, _) = g
        .leave_score_area(Corp, uid, crate::ScoreExit::Move)
        .unwrap();
    g.enter_score_area(card, Runner, false).unwrap();
    assert_eq!(g.runner.points, 0);
    assert_eq!(g.piece(uid).unwrap().agenda, 8);
    // The old owner loses three points, the new one receives zero until
    // the countdown ends. Only the extra four counters are newly placed.
    let card = crate::Source::from(g.piece(uid).unwrap());
    let events = g
        .activity()
        .events
        .iter()
        .map(|event| &event.fact)
        .collect::<Vec<_>>();
    assert_eq!(
        events,
        [
            &crate::Occurrence::ScoreLeft {
                reason: crate::ScoreExit::Move,
                card,
                side: Corp,
                points: -3
            },
            &crate::Occurrence::AddedToScore {
                card,
                side: Runner,
                from: None,
                points: 0
            },
            &crate::Occurrence::Counter {
                card,
                kind: crate::CounterKind::Agenda,
                delta: 4,
                purpose: Some(crate::CounterPurpose::Load),
                remaining: 8
            },
        ]
    );
}

#[test]
fn an_expiring_countdown_changes_points_once_without_another_theft() {
    let mut g = table();
    let uid = steal(&mut g, false);
    let card = crate::Source::from(g.piece(uid).unwrap());
    g.begin_recording();
    g.change_agenda_counters(uid, Runner, -3).unwrap();
    assert!(g.change_agenda_counters(uid, Runner, -2).is_err());
    g.change_agenda_counters(uid, Runner, -1).unwrap();
    assert_eq!(g.runner.points, 3);
    g.forfeit(uid).unwrap();
    assert_eq!(g.runner.points, 0);
    let events = g
        .activity()
        .events
        .iter()
        .map(|event| &event.fact)
        .collect::<Vec<_>>();
    assert_eq!(
        events,
        [
            &crate::Occurrence::Counter {
                card,
                kind: crate::CounterKind::Agenda,
                delta: -3,
                purpose: None,
                remaining: 1
            },
            &crate::Occurrence::Counter {
                card,
                kind: crate::CounterKind::Agenda,
                delta: -1,
                purpose: None,
                remaining: 0
            },
            &crate::Occurrence::ScoreLeft {
                reason: crate::ScoreExit::Forfeit,
                card,
                side: Runner,
                points: -3
            },
        ]
    );
}

#[test]
fn final_counter_needs_corp_order_after_runner_income_and_can_end_the_queue() {
    let mut g = table();
    g.manual_windows = [false; 2];
    g.runner.points = g.goal - 3;
    let a = steal(&mut g, false);
    let b = steal(&mut g, false);
    // Both non-winning countdowns can be resolved automatically.
    start(&mut g, Runner);
    assert_eq!(g.piece(a).unwrap().agenda, 3);
    assert_eq!(g.piece(b).unwrap().agenda, 3);
    g.piece_mut(a).unwrap().agenda = 1;
    install(&mut g, "data_folding");
    let credits = g.runner.credits;
    start(&mut g, Runner);
    assert_eq!(g.runner.credits, credits + 1);
    assert_eq!(g.side, Corp);
    assert_eq!(g.trigger_order(), &[a, b]);
    let mut other = restore(&g);
    other.apply(Action::Select(b)).unwrap();
    assert_eq!(other.piece(b).unwrap().agenda, 2);
    assert_eq!(other.winner, Some(Runner));
    g.apply(Action::Select(a)).unwrap();
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.piece(b).unwrap().agenda, 3);
}

fn board() -> Game {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Response;
    g.corp.clicks = 3;
    g.goal = 7;
    g
}

fn score(g: &mut Game, name: &str, advancement: i16) -> Uid {
    let uid = install(g, name);
    let p = g.piece_mut(uid).unwrap();
    p.rezzed = false;
    p.advancement = advancement;
    g.apply(Action::Score(uid)).unwrap();
    uid
}

fn stolen(g: &mut Game, name: &str) -> Uid {
    let p = g.corp.deck.last_mut().unwrap();
    p.id = id(name).unwrap();
    let uid = p.uid;
    g.steal(uid).unwrap();
    g.settle().unwrap();
    uid
}

#[test]
fn scoring_captures_distinct_loads_and_placements_on_the_same_copy() {
    for (name, advance, amount, initial) in [
        ("project_wotan", 5, 3, true),
        ("project_atlas", 5, 2, true),
        ("project_vitruvius", 5, 2, true),
        ("project_beale", 5, 1, true),
        ("braintrust", 5, 1, true),
        ("reboot_braintrust", 5, 2, true),
        ("house_of_knives", 5, 3, false),
        ("elective_upgrade", 5, 2, false),
        ("embedded_reporting", 5, 4, false),
        ("project_yagi_uda", 5, 2, false),
    ] {
        let mut g = board();
        // A second eligible source prompts for order. Selecting the
        // agenda must preserve the receipt from the scoring instruction.
        g.corp.identity.id = id("haas_bioroid_precision_design").unwrap();
        g.corp.discard.push(g.corp.hand.pop().unwrap());
        g.begin_recording();
        let uid = score(&mut g, name, advance);
        assert!(g.trigger_order().contains(&uid));
        g.apply(Action::Select(uid)).unwrap();
        let entries = &g.activity().events;
        let scoring = entries
            .iter()
            .find(|e| matches!(e.fact, crate::Occurrence::Scored { card, .. } if card.uid == uid))
            .unwrap();
        let counter = entries
            .iter()
            .find(|e| {
                matches!(e.fact, crate::Occurrence::Counter {
            card, kind: crate::CounterKind::Agenda, delta, remaining, ..
        } if card.uid == uid && delta == amount && remaining == amount)
            })
            .unwrap();
        assert_eq!(counter.parent, Some(scoring.id), "{name}");
        assert_eq!(counter.initializes_balance_on(scoring), initial, "{name}");
    }
}

#[test]
fn fixed_dividends_resolve_before_optional_archive_recovery_in_smart_timing() {
    for excess in [0, 2] {
        let mut g = board();
        g.corp.identity.id = id("haas_bioroid_precision_design").unwrap();
        let archive = g.corp.hand.pop().unwrap();
        let target = archive.uid;
        g.corp.discard.push(archive);
        g.manual_windows = [false; 2];
        let uid = score(&mut g, "project_ingatan", 3 + excess);
        assert_eq!(g.piece(uid).unwrap().agenda, excess);
        assert!(g.actions().contains(&Action::Select(target)));
        assert!(g.actions().contains(&Action::Answer(false)));
        let mut g = restore(&g);
        g.apply(Action::Select(target)).unwrap();
        assert!(g.corp.hand.iter().any(|p| p.uid == target));
        assert!(g.corp.scored.iter().any(|p| p.uid == uid));
    }
    // An agenda's own printed points win before any score trigger resolves.
    let mut g = board();
    g.corp.points = 6;
    let uid = score(&mut g, "project_ingatan", 5);
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.piece(uid).unwrap().agenda, 0);
    assert_eq!(
        g.piece(uid).unwrap().counter(crate::CounterKind::Agenda),
        None
    );
}

#[test]
fn an_overadvanced_agenda_can_win_on_a_restored_score_ability() {
    let mut g = board();
    g.corp.points = 3;
    g.corp.identity.id = id("haas_bioroid_precision_design").unwrap();
    g.corp.discard.push(g.corp.hand.pop().unwrap());
    let beale = score(&mut g, "project_beale", 8);
    assert_eq!(g.corp.points, 5);
    assert_eq!(g.piece(beale).unwrap().agenda, 0);
    assert!(g.winner.is_none());
    let mut g = restore(&g);
    g.apply(Action::Select(beale)).unwrap();
    assert_eq!(g.piece(beale).unwrap().agenda, 2);
    assert_eq!(g.corp.points, 7);
    assert_eq!(g.winner, Some(Corp));
    assert!(g.actions().is_empty());
}

#[test]
fn score_modifiers_apply_to_the_correct_owner_and_copies() {
    let mut g = board();
    let food = stolen(&mut g, "global_food_initiative");
    assert_eq!(g.runner.points, 2);
    assert_eq!(g.piece(food).unwrap().score_points(Corp), Some(3));
    stolen(&mut g, "merger");
    assert_eq!(g.runner.points, 5);

    let mut g = board();
    stolen(&mut g, "megaprix_qualifier");
    let second = score(&mut g, "megaprix_qualifier", 3);
    assert_eq!(g.piece(second).unwrap().agenda, 1);
    assert_eq!((g.corp.points, g.runner.points), (2, 1));
    let first = score(&mut g, "sting", 4);
    assert_eq!(g.runner.discard.len(), 1);
    stolen(&mut g, "sting");
    assert_eq!(g.runner.discard.len(), 3);
    assert_eq!(g.piece(first).unwrap().agenda, 0);
}

#[test]
fn public_advancement_requirements_track_the_board() {
    let mut g = board();
    let capture = install(&mut g, "regulatory_capture");
    let contract = install(&mut g, "napd_contract");
    let blood = install(&mut g, "blood_in_the_water");
    let required = |g: &Game, uid| g.requirement(g.piece(uid).unwrap());
    g.bad_pub = 5;
    assert_eq!(required(&g, capture), 2);
    assert_eq!(required(&g, contract), 9);
    assert_eq!(required(&g, blood), 5);
    g.runner.discard.push(g.runner.hand.pop().unwrap());
    assert_eq!(required(&g, blood), 4);
    let medical = install(&mut g, "medical_breakthrough");
    assert_eq!(required(&g, medical), 4);
    stolen(&mut g, "medical_breakthrough");
    score(&mut g, "medical_breakthrough", 3);
    assert_eq!(required(&g, medical), 2);
}

#[test]
fn click_and_counter_costs_require_both_and_reset_once_per_turn() {
    let mut g = board();
    let uid = score(&mut g, "elective_upgrade", 5);
    let ability = Action::Ability { uid, index: 0 };
    g.combine().unwrap();
    g.apply(ability.clone()).unwrap();
    assert_eq!(g.corp.clicks, 4);
    assert_eq!(g.piece(uid).unwrap().agenda, 1);
    g.combine().unwrap();
    assert!(!g.actions().contains(&ability));
    start(&mut g, Corp);
    g.combine().unwrap();
    g.apply(ability.clone()).unwrap();
    assert_eq!(g.piece(uid).unwrap().agenda, 0);
    let reopened = restore(&g);
    for seat in [Corp, Runner] {
        let board = view(&reopened, seat, &[]);
        assert_eq!(board["corp"]["scored"][0]["counters"]["agenda"], 0);
    }
    start(&mut g, Corp);
    g.combine().unwrap();
    assert!(!g.actions().contains(&ability));
}

#[test]
fn bad_publicity_choices_recheck_limits_and_apply_before_credit_rewards() {
    use crate::corp_extra::orders::Choice;
    let amount = |n| Action::CorpChoice(Choice::Amount(n));
    let mut g = board();
    let credits = g.corp.credits;
    score(&mut g, "profiteering", 4);
    let mut g = restore(&g);
    assert!(g.apply(amount(4)).is_err());
    g.apply(amount(3)).unwrap();
    assert_eq!((g.bad_pub, g.corp.credits), (3, credits + 15));
    score(&mut g, "veterans_program", 4);
    assert!(g.apply(amount(3)).is_err());
    g.apply(amount(2)).unwrap();
    assert_eq!(g.bad_pub, 1);
    score(&mut g, "illicit_sales", 5);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!((g.bad_pub, g.corp.credits), (2, credits + 21));
}

#[test]
fn stolen_agenda_recovery_charges_the_corp_and_removes_the_runners_points() {
    let mut g = board();
    let uid = stolen(&mut g, "oracle_thinktank");
    let recover = Action::Ability { uid, index: 0 };
    assert_eq!(g.runner.tags, 1);
    assert!(g.runner.points > 0);
    g.combine().unwrap();
    let mut no_tag = g.clone();
    no_tag.runner.tags = 0;
    assert!(no_tag.apply(recover.clone()).is_err());
    assert_eq!(no_tag.corp.clicks, 3);
    let mut g = restore(&g);
    g.apply(recover).unwrap();
    assert_eq!((g.runner.points, g.runner.tags, g.corp.clicks), (0, 0, 2));
    assert!(g.runner.scored.is_empty());
    assert!(
        g.corp
            .deck
            .iter()
            .any(|p| p.id == id("oracle_thinktank").unwrap())
    );

    let mut g = board();
    g.runner.tags = 1;
    let uid = score(&mut g, "oracle_thinktank", 5);
    g.combine().unwrap();
    assert!(!g.actions().contains(&Action::Ability { uid, index: 0 }));

    for side in [Corp, Runner] {
        let mut g = board();
        let uid = match side {
            Corp => score(&mut g, "15_minutes", 3),
            Runner => stolen(&mut g, "15_minutes"),
        };
        assert_eq!(g.player(side).points, 1);
        g.combine().unwrap();
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.player(side).points, 0);
        assert_eq!(g.corp.clicks, 2);
    }
}

#[test]
fn restored_counter_search_reveals_only_the_atlas_selection() {
    for (name, public) in [("project_atlas", true), ("project_vitruvius", false)] {
        let mut g = board();
        let uid = score(&mut g, name, 4);
        let search = Action::Ability { uid, index: 0 };
        let target = if public {
            g.corp.deck[0].uid
        } else {
            assert!(g.actions().contains(&search));
            let mut smart = g.clone();
            smart.manual_windows[Corp as usize] = false;
            assert_eq!(smart.actions(), g.actions());
            assert!(!crate::priority::smart_ability(
                &smart,
                uid,
                0,
                crate::priority::PaidWindow::Response
            ));
            let card = g.corp.deck.pop().unwrap();
            let uid = card.uid;
            g.corp.discard.push(card);
            uid
        };
        let hand = g.corp.hand.len();
        let selected = g.piece(target).unwrap().id;
        g.apply(search.clone()).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.piece(uid).unwrap().agenda, 0);
        assert!(!g.actions().contains(&Action::Answer(false)));
        g.apply(Action::Select(target)).unwrap();
        assert_eq!(g.corp.hand.len(), hand + 1);
        assert_eq!(g.revealed.contains(&selected), public);
        assert!(!g.actions().contains(&search));
    }
}

#[test]
fn extra_clicks_forbid_advancing_only_for_the_rest_of_this_turn() {
    let mut g = board();
    let uid = score(&mut g, "efficiency_committee", 4);
    let target = install(&mut g, "hostile_takeover");
    let advance = Action::Advance(target);
    g.combine().unwrap();
    assert!(g.actions().contains(&advance));
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    g.combine().unwrap();
    assert_eq!(g.corp.clicks, 4);
    assert!(!g.actions().contains(&advance));
    start(&mut g, Corp);
    g.combine().unwrap();
    assert!(g.actions().contains(&advance));
}

#[test]
fn stealing_for_a_click_is_optional_and_checks_the_whole_cost_before_payment() {
    use crate::run::Choice::{Leave, Steal};
    for (agenda, fee) in [("ikawah_project", 2), ("melies_city_luxury_line", 0)] {
        let mut g = table();
        g.corp.deck[0].id = id(agenda).unwrap();
        g.runner.clicks = 2;
        g.runner.credits = 2;
        g.apply(Action::Run("rd".into())).unwrap();
        for _ in 0..20 {
            if g.phase_name() == "access" {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(
            g.actions(),
            [Action::Encounter(Steal), Action::Encounter(Leave)]
        );
        let mut short = restore(&g);
        short.runner.clicks = 0;
        assert_eq!(short.actions(), [Action::Encounter(Leave)]);
        assert!(short.apply(Action::Encounter(Steal)).is_err());
        assert_eq!(short.runner.credits, 2);
        let runner = view(&short, Runner, &short.actions());
        assert!(
            runner["pickHintMessage"]
                .to_string()
                .contains("spend 1 click")
        );
        assert!(view(&short, Corp, &[])["pickHintMessage"].is_null());
        if fee > 0 {
            let mut short = g.clone();
            short.runner.credits = 1;
            assert!(short.apply(Action::Encounter(Steal)).is_err());
            assert_eq!(short.runner.clicks, 1);
        }
        g.apply(Action::Encounter(Steal)).unwrap();
        assert_eq!(
            (g.runner.clicks, g.runner.credits, g.runner.points),
            (0, 2 - fee, 3)
        );
    }
}

#[test]
fn turntable_preserves_hosted_counters_but_not_a_pending_steal_counter() {
    let mut g = table();
    install(&mut g, "turntable");
    let mut atlas = g.corp.deck.pop().unwrap();
    atlas.id = id("project_atlas").unwrap();
    atlas.agenda = 2;
    let target = atlas.uid;
    g.enter_score_area(atlas, Corp, false).unwrap();

    let next = stolen(&mut g, "next_big_thing");
    assert_eq!(g.piece(next).unwrap().agenda, 0);
    assert_eq!(g.side, Runner);
    let mut swap = restore(&g);
    swap.apply(Action::Select(target)).unwrap();
    // The old trigger cannot place its counter on a new object in the
    // other score area. The counters already on Atlas move with it.
    let scored = |g: &Game, side| {
        let [card] = g.player(side).scored.as_slice() else {
            panic!("expected one agenda in each score area")
        };
        (card.uid, card.agenda)
    };
    assert_eq!(scored(&swap, Corp), (next, 0));
    assert_eq!(scored(&swap, Runner), (target, 2));

    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(scored(&decline, Corp), (target, 2));
    assert_eq!(scored(&decline, Runner), (next, 1));
}

#[test]
fn recycle_after_draw_spends_a_counter_even_from_the_runner_score() {
    let mut g = board();
    let uid = stolen(&mut g, "next_big_thing");
    let original = g.corp.hand.len();
    g.combine().unwrap();
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.piece(uid).unwrap().agenda, 0);
    assert_eq!(g.corp.hand.len(), original + 4);
    assert_eq!(g.picks_remaining(), Some(original + 4));
    let draw = g.corp.hand.last().unwrap().uid;
    let first = g.corp.hand[0].uid;
    let mut batch = restore(&g);
    batch.apply_picks(vec![draw, first]).unwrap();
    g.apply(Action::Select(draw)).unwrap();
    assert_eq!(g.corp.hand.len(), original + 4);
    let mut g = restore(&g);
    g.apply(Action::Select(first)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.hand.len(), original + 2);
    let order = |g: &Game| g.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    assert_eq!(order(&g), order(&batch));
    assert_eq!(g.runner.points, 3);
}

#[test]
fn agenda_counter_granted_by_another_card_can_win_immediately() {
    let mut g = board();
    let target = score(&mut g, "domestic_sleepers", 2);
    g.corp.points = 5;
    score(&mut g, "genetic_resequencing", 3);
    assert_eq!(g.corp.points, 6);
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.corp.points, 7);
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn equal_penalties_keep_their_own_forfeit_rules_across_exchange_and_restore() {
    let mut g = table();
    let protected = install(&mut g, "word_on_the_street");
    g.resolve_card(Runner, protected, crate::Event::BeforeScore, None)
        .unwrap();
    let mut penalty = g.create_copy(id("shi_kyu").unwrap()).unwrap();
    penalty.score_value = Some(-1);
    let ordinary = penalty.uid;
    g.add_to_score_area(penalty, Runner, false).unwrap();
    for seat in [Corp, Runner] {
        let board = view(&g, seat, &[]);
        assert_eq!(board["corp"]["scored"][0]["scoreEffect"], true);
        assert!(board["runner"]["scored"][0]["scoreEffect"].is_null());
    }
    let before = g.observe(g.side, &[]).unwrap();
    assert_eq!(before.corp.forfeit_cost_capacity(), 0);
    assert_eq!(before.runner.forfeitable_agendas().count(), 1);
    g.swap_scores(protected, ordinary).unwrap();
    let mut g = restore(&g);
    assert_eq!((g.corp.points, g.runner.points), (-1, -1));
    let after = g.observe(g.side, &[]).unwrap();
    assert_eq!(after.corp.forfeit_cost_capacity(), 1);
    assert_eq!(after.runner.forfeitable_agendas().count(), 0);
    assert!(g.forfeit(protected).is_err());
    g.forfeit(ordinary).unwrap();
    assert_eq!((g.corp.points, g.runner.points), (0, -1));
    assert_eq!(g.runner.scored[0].uid, protected);
}

#[test]
fn forfeits_remove_the_entire_group_before_paying_out() {
    let mut g = board();
    let bounty = score(&mut g, "posted_bounty", 3);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!((g.runner.tags, g.bad_pub), (1, 1));
    assert_eq!(g.corp.points, 0);
    assert!(g.corp.removed.iter().any(|p| p.uid == bounty));

    let a = score(&mut g, "greenmail", 5);
    let b = score(&mut g, "greenmail", 5);
    g.begin_recording();
    assert!(g.forfeit_group(&[a, a]).is_err());
    assert!(g.activity().events.is_empty());
    assert_eq!(g.corp.scored.len(), 2);
    let credits = g.corp.credits;
    g.forfeit_group(&[a, b]).unwrap();
    assert!(g.corp.scored.is_empty());
    assert_eq!(g.corp.points, 0);
    g.settle().unwrap();
    assert_eq!(g.trigger_order(), [a, b]);
    assert_eq!(g.corp.credits, credits);
    let mut g = restore(&g);
    g.apply(Action::Select(b)).unwrap();
    assert_eq!(g.corp.credits, credits + 8);
}

#[test]
fn an_exchange_preserves_agenda_banks_and_a_forfeit_retires_only_the_departing_balance() {
    use crate::{CounterKind, CounterPurpose, Occurrence, ScoreExit};
    let mut g = board();
    let ssl = stolen(&mut g, "ssl_endorsement");
    let team = score(&mut g, "corporate_sales_team", 4);
    g.begin_recording();
    g.swap_scores(team, ssl).unwrap();
    assert_eq!(g.piece(ssl).unwrap().credits, 9);
    assert_eq!(g.piece(team).unwrap().credits, 10);
    assert!(!g.activity().events.iter().any(|e| matches!(
        e.fact,
        Occurrence::Counter {
            kind: CounterKind::Credits,
            ..
        }
    )));
    let mut g = restore(&g);
    g.begin_recording();
    g.forfeit(ssl).unwrap();
    let events = &g.activity().events;
    let departure = events
        .iter()
        .find(|e| {
            matches!(e.fact,
                Occurrence::ScoreLeft { reason: ScoreExit::Forfeit, card, .. } if card.uid == ssl
            )
        })
        .unwrap();
    let retired = events.iter().find_map(|e| match e.fact {
        Occurrence::Counter {
            kind: CounterKind::Credits,
            purpose: Some(CounterPurpose::RetiredBalance),
            card,
            delta,
            remaining,
        } => Some((e.parent, card.uid, delta, remaining)),
        _ => None,
    });
    assert_eq!(retired, Some((Some(departure.id), ssl, -9, 0)));
    assert_eq!(g.piece(team).unwrap().credits, 10);
}

#[test]
fn stolen_endorsement_and_sales_team_are_both_corp_income() {
    let mut g = board();
    let ssl = stolen(&mut g, "ssl_endorsement");
    let team = score(&mut g, "corporate_sales_team", 4);
    let credits = g.corp.credits;
    start(&mut g, Runner);
    assert_eq!(g.corp.credits, credits + 1);
    assert_eq!(g.piece(ssl).unwrap().credits, 9);
    start(&mut g, Corp);
    assert!(g.trigger_order().contains(&team));
    assert!(g.trigger_order().contains(&ssl));
    g.apply(Action::Select(ssl)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.credits, credits + 5);
    assert_eq!(g.piece(team).unwrap().credits, 8);
    assert_eq!(g.piece(ssl).unwrap().credits, 6);
}

#[test]
fn action_end_and_turn_end_are_distinct_one_time_windows() {
    let mut g = board();
    let witch = score(&mut g, "witch_hunt", 5);
    score(&mut g, "breaking_news", 2);
    assert_eq!((g.runner.tags, g.bad_pub), (2, 1));
    let mut g = restore(&g);
    g.phase = Phase::Action;
    g.corp.clicks = 0;
    g.apply(Action::EndTurn).unwrap();
    assert_eq!(g.runner.tags, 3);
    assert_eq!(g.piece(witch).unwrap().scored_turn, None);
    assert_eq!(g.phase, Phase::End);
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.active, Runner);
    start(&mut g, Corp);
    g.phase = Phase::End;
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.runner.tags, 1);
}

#[test]
fn scored_damage_modifiers_distinguish_a_batch_from_a_single_point() {
    use trace7_cards::behavior::Damage;
    let mut g = board();
    score(&mut g, "the_cleaners", 5);
    score(&mut g, "sentinel_defense_program", 4);
    let grip = g.runner.hand.len();
    g.damage(1, Damage::Meat).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), grip - 2);
    g.damage(2, Damage::Core).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), grip - 5);
}

#[test]
fn a_purge_before_scoring_consumes_the_bonus_for_that_entire_turn() {
    let mut g = board();
    g.purge().unwrap();
    let credits = g.corp.credits;
    score(&mut g, "cyberdex_sandbox", 4);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.credits, credits);
    start(&mut g, Runner);
    g.purge().unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.credits, credits + 4);
    let mut g = restore(&g);
    g.purge().unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.credits, credits + 4);
}

#[test]
fn smart_offers_emergency_money_for_a_publicly_boosted_operation() {
    use crate::priority::{Decision, Mode, policy};
    let mut g = board();
    g.formats = ["unlimited".into(), "unlimited".into()];
    score(&mut g, "the_cleaners", 5);
    let uid = install(&mut g, "no_free_lunch");
    g.corp.credits = 5;
    g.runner.points = 4;
    g.runner.credits = 5;
    g.last_runner.successful.ensure_total(1);
    g.side = Runner;
    g.phase = Phase::Response;
    let stop = |g: &Game| {
        let menu = g.actions();
        assert!(menu.contains(&Action::Ability { uid, index: 0 }));
        policy(g, &menu, Mode::Smart, true) == Decision::Stop
    };
    assert!(!stop(&g));
    g.runner.hand.truncate(4);
    assert!(stop(&g));
    g.corp.hand[0].id = id("measured_response").unwrap();
    assert!(stop(&restore(&g)));
    g.runner.credits = 8;
    assert!(!stop(&g));
}

#[test]
fn smart_keeps_a_lethal_counter_before_the_runner_can_jack_out() {
    use crate::priority::{Decision, Mode, policy};
    let mut g = board();
    let uid = score(&mut g, "house_of_knives", 3);
    install(&mut g, "ice_wall");
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.window(), Some("initiation"));
    let stop = |g: &Game| policy(g, &g.actions(), Mode::Smart, true) == Decision::Stop;
    assert!(!g.runner.hand.is_empty());
    assert!(!stop(&g));
    g.runner.hand[0].id = id("dirty_laundry").unwrap();
    g.runner.deck.reverse();
    assert!(!stop(&g));
    g.runner.hand.clear();
    assert!(stop(&g));
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn smart_counts_independent_live_damage_abilities_before_a_jack_out() {
    use crate::priority::{Decision, Mode, Opening, Pause, pause, policy};
    let mut g = board();
    let first = score(&mut g, "house_of_knives", 3);
    let second = score(&mut g, "house_of_knives", 3);
    install(&mut g, "ice_wall");
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.window(), Some("initiation"));
    let stop = |g: &Game| policy(g, &g.actions(), Mode::Smart, true) == Decision::Stop;
    let knife = |uid| Action::Ability { uid, index: 0 };
    g.runner.hand.truncate(2);
    assert!(!stop(&g));
    g.runner.hand.truncate(1);
    let menu = g.actions();
    assert!(stop(&g));
    assert!(
        matches!(pause(&g, &menu, Opening::Policy(Mode::Smart)), Some(Pause::Ability(i))
        if menu[i] == knife(first) || menu[i] == knife(second))
    );
    g.runner.hand[0].id = id("dirty_laundry").unwrap();
    g.runner.deck.reverse();
    assert!(stop(&g));
    g.piece_mut(second).unwrap().agenda = 0;
    assert!(!stop(&g));
    let mut menu = g.actions();
    menu.push(knife(first));
    assert_ne!(policy(&g, &menu, Mode::Smart, true), Decision::Stop);
    g.piece_mut(second).unwrap().agenda = 1;
    g.apply(knife(first)).unwrap();
    let mut restored = restore(&g);
    assert!(!restored.actions().contains(&knife(first)));
    assert!(stop(&restored));
    restored.apply(knife(second)).unwrap();
    assert_eq!(restored.winner, Some(Corp));
}

#[test]
fn smart_counts_live_damage_before_ice_would_end_the_run() {
    use crate::priority::{Decision, Mode, policy};
    let mut g = board();
    let uid = score(&mut g, "house_of_knives", 3);
    install(&mut g, "wall_of_thorns");
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..12 {
        if g.window() == Some("encounter-ice") && g.side == Corp {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.window(), Some("encounter-ice"));
    assert_eq!(g.side, Corp);
    let stop = |g: &Game| policy(g, &g.actions(), Mode::Smart, true) == Decision::Stop;
    g.runner.hand.truncate(3);
    assert!(!stop(&g));
    g.runner.hand.truncate(2);
    assert!(stop(&g));
    g.runner.hand[0].id = id("dirty_laundry").unwrap();
    g.runner.deck.reverse();
    assert!(stop(&restore(&g)));
    for i in [0, 1] {
        let mut broken = g.clone();
        broken.run.as_mut().unwrap().subs[i].broken = true;
        assert!(!stop(&broken));
    }
    let mut ignored = g.clone();
    ignored.run.as_mut().unwrap().spec.stop_first_subroutine = true;
    assert!(!stop(&ignored));
    g.piece_mut(uid).unwrap().agenda = 0;
    assert!(!stop(&g));
}

#[test]
fn house_of_knives_is_once_per_copy_per_run_after_restore() {
    let mut g = board();
    let uid = score(&mut g, "house_of_knives", 3);
    let second = score(&mut g, "house_of_knives", 3);
    let knife = |uid| Action::Ability { uid, index: 0 };
    assert!(!g.actions().contains(&knife(uid)));
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Continue).unwrap();
    let grip = g.runner.hand.len();
    g.apply(knife(uid)).unwrap();
    let restored = restore(&g);
    assert_eq!(restored.runner.hand.len(), grip - 1);
    assert_eq!(restored.piece(uid).unwrap().agenda, 2);
    assert!(!restored.requirement_met(
        restored.piece(uid).unwrap(),
        trace7_cards::ability::Requirement::OncePerRun
    ));
    assert!(restored.requirement_met(
        restored.piece(second).unwrap(),
        trace7_cards::ability::Requirement::OncePerRun
    ));
}

#[test]
fn obokata_waits_for_the_full_cost_before_any_points() {
    use crate::run::{Choice, Window};
    let mut g = table();
    g.corp.deck[0].id = id("obokata_protocol").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..24 {
        if g.run.as_ref().is_some_and(|r| r.phase == Window::Access) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let steal = Action::Encounter(Choice::Steal);
    assert!(g.actions().contains(&steal));
    let mut short = restore(&g);
    short.runner.hand.truncate(3);
    assert!(!short.actions().contains(&steal));
    assert!(short.apply(steal.clone()).is_err());
    assert_eq!(short.runner.hand.len(), 3);
    assert_eq!(short.runner.points, 0);
    g.runner.hand.truncate(4);
    g.apply(steal).unwrap();
    assert!(g.runner.hand.is_empty());
    assert_eq!(g.runner.discard.len(), 4);
    assert_eq!(g.runner.points, 3);
    assert!(g.winner.is_none());
}

#[test]
fn strengthening_counts_only_rezzed_ice_but_keeps_working_for_later_rezzes() {
    let mut g = board();
    let first = install(&mut g, "palisade");
    let late = install(&mut g, "palisade");
    g.piece_mut(late).unwrap().rezzed = false;
    let before = crate::run::strength(&g, first).unwrap();
    let credits = g.corp.credits;
    score(&mut g, "superior_cyberwalls", 4);
    assert_eq!(g.corp.credits, credits + 1);
    g.piece_mut(late).unwrap().rezzed = true;
    assert_eq!(crate::run::strength(&g, first), Some(before + 1));
    assert_eq!(crate::run::strength(&g, late), Some(before + 1));
    let physical = id("professional_contacts").unwrap();
    let virtual_card = id("data_folding").unwrap();
    let old = crate::runner::printed_cost(&g, physical);
    let virtual_price = crate::runner::printed_cost(&g, virtual_card);
    score(&mut g, "water_monopoly", 5);
    assert_eq!(crate::runner::printed_cost(&g, physical), old + 1);
    assert_eq!(crate::runner::printed_cost(&g, virtual_card), virtual_price);
}

#[test]
fn an_empty_search_is_legal_but_a_missing_cost_or_required_target_is_not() {
    for (print, playable) in [
        ("lotus_haze", true),
        ("project_atlas", true),
        ("project_vitruvius", true),
        ("astroscript_pilot_program", true),
        ("remastered_edition", true),
        ("the_basalt_spire", false),
        ("firmware_updates", false),
    ] {
        let mut g = board();
        let uid = score(&mut g, print, 5);
        g.corp.deck.clear();
        let ability = Action::Ability { uid, index: 0 };
        let menu = g.actions();
        let counters = g.piece(uid).unwrap().agenda;
        assert!(counters > 0, "{print}");
        assert_eq!(menu.contains(&ability), playable, "{print}");
        for manual in [true, false] {
            let mut copy = g.clone();
            copy.manual_windows[Corp as usize] = manual;
            assert_eq!(copy.actions(), menu, "{print}");
            if playable {
                assert!(!copy.automation().useful_offer(&ability), "{print}");
                assert!(
                    !crate::priority::smart_ability(
                        &copy,
                        uid,
                        0,
                        crate::priority::PaidWindow::Response
                    ),
                    "{print}"
                );
            }
            assert_eq!(copy.apply(ability.clone()).is_ok(), playable, "{print}");
            assert_eq!(
                copy.piece(uid).unwrap().agenda,
                counters - i16::from(playable),
                "{print}"
            );
        }
    }
}

#[test]
fn hush_removes_only_its_hosts_printed_permission_to_advance() {
    let mut g = board();
    let astro = score(&mut g, "astroscript_pilot_program", 3);
    let [host, other] = ["akhet"; 2].map(|print| install(&mut g, print));
    let hush = install(&mut g, "hush");
    g.piece_mut(hush).unwrap().host = Some(host);
    g.piece_mut(host).unwrap().advancement = 2;

    let mut paid = restore(&g);
    paid.apply(Action::Ability {
        uid: astro,
        index: 0,
    })
    .unwrap();
    assert_eq!(paid.actions(), [Action::Select(other)]);
    paid.apply(Action::Select(other)).unwrap();
    assert_eq!(paid.piece(other).unwrap().advancement, 1);
    assert_eq!(paid.piece(host).unwrap().advancement, 2);

    g.phase = Phase::Action;
    g.side = Corp;
    for manual in [true, false] {
        let mut turn = restore(&g);
        turn.manual_windows = [manual; 2];
        let before = (turn.corp.clicks, turn.corp.credits);
        let actions = turn.legal_actions();
        assert!(actions.contains(&Action::Advance(other)));
        assert!(!actions.contains(&Action::Advance(host)));
        assert!(turn.apply(Action::Advance(host)).is_err());
        assert_eq!((turn.corp.clicks, turn.corp.credits), before);
        turn.trash(hush).unwrap();
        turn.settle().unwrap();
        assert!(turn.legal_actions().contains(&Action::Advance(host)));
        turn.apply(Action::Advance(host)).unwrap();
        assert_eq!(turn.piece(host).unwrap().advancement, 3);
    }
}

#[test]
fn advancement_abilities_share_the_target_check_and_preserve_reboot_restrictions() {
    for (print, target_count) in [
        ("astroscript_pilot_program", 2),
        ("reboot_astroscript_pilot_program", 1),
        ("remastered_edition", 3),
    ] {
        let mut g = board();
        let uid = score(&mut g, print, 4);
        let fresh = install(&mut g, "hostile_takeover");
        g.piece_mut(fresh).unwrap().installed = g.serial;
        let prior = install(&mut g, "hostile_takeover");
        let rig = install(&mut g, "data_folding");
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.actions().len(), target_count, "{print}");
        assert_eq!(
            g.actions().contains(&Action::Select(fresh)),
            target_count > 1
        );
        assert_eq!(g.actions().contains(&Action::Select(rig)), target_count > 2);
        g.apply(Action::Select(prior)).unwrap();
        assert_eq!(g.piece(prior).unwrap().advancement, 1);
        assert_eq!(g.piece(uid).unwrap().agenda, 0);
    }
}

#[test]
fn paper_trail_resolves_only_after_a_successful_trace() {
    let mut g = board();
    let protected = install(&mut g, "data_folding");
    let target = install(&mut g, "professional_contacts");
    score(&mut g, "paper_trail", 4);
    g.apply(Action::Bid(0)).unwrap();
    let mut stopped = restore(&g);
    stopped.apply(Action::Bid(6)).unwrap();
    assert_eq!(stopped.rig.len(), 2);
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.rig.len(), 1);
    assert_eq!(g.rig[0].uid, protected);
    assert!(g.runner.discard.iter().any(|p| p.uid == target));
}

#[test]
fn voluntary_jack_out_and_normal_run_end_have_different_consequences() {
    let mut g = board();
    score(&mut g, "ancestral_imager", 3);
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    let defense = install(&mut g, "palisade");
    g.piece_mut(defense).unwrap().rezzed = false;
    g.apply(Action::Run("hq".into())).unwrap();
    let leave = Action::Encounter(crate::run::Choice::JackOut);
    for _ in 0..32 {
        if g.actions().contains(&leave) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let mut stopped = restore(&g);
    let grip = g.runner.hand.len();
    crate::run::finish(&mut stopped).unwrap();
    stopped.settle().unwrap();
    assert_eq!(stopped.runner.hand.len(), grip);
    g.apply(leave).unwrap();
    assert_eq!(g.runner.hand.len(), grip - 1);
}

#[test]
fn the_corp_must_pay_for_azef_before_a_winning_score() {
    let mut g = board();
    g.goal = 2;
    let agenda = install(&mut g, "azef_protocol");
    let p = g.piece_mut(agenda).unwrap();
    p.rezzed = false;
    p.advancement = 3;
    assert!(!g.actions().contains(&Action::Score(agenda)));
    let cost = install(&mut g, "palisade");
    g.apply(Action::Score(agenda)).unwrap();
    assert_eq!(g.corp.points, 0);
    assert_eq!(g.actions(), vec![Action::Select(cost)]);
    let mut g = restore(&g);
    let grip = g.runner.hand.len();
    g.apply(Action::Select(cost)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == cost));
    assert_eq!(g.corp.points, 2);
    assert!(g.winner.is_some());
    assert_eq!(g.runner.hand.len(), grip);
}

#[test]
fn before_score_resolves_once_before_the_cost_and_the_winning_check() {
    for goal in [1, 2] {
        let mut g = board();
        g.goal = goal;
        let resource = install(&mut g, "word_on_the_street");
        let cost = install(&mut g, "palisade");
        let agenda = install(&mut g, "azef_protocol");
        let serial = g.serial;
        let p = g.piece_mut(agenda).unwrap();
        p.installed = serial;
        p.rezzed = false;
        p.advancement = 3;
        g.begin_recording();
        g.apply(Action::Score(agenda)).unwrap();
        assert_eq!(g.actions(), vec![Action::Select(cost)]);
        assert_eq!(g.corp.points, -1);
        assert_eq!(g.score_owner(resource), Some(Corp));
        assert!(!g.piece(resource).unwrap().forfeitable());
        assert!(g.activity().events.iter().any(|e| {
            matches!(e.fact, crate::Occurrence::AddedToScore { card, side: Corp, points: -1, .. }
                if card.uid == resource)
                && matches!(e.origin.cause, crate::Cause::Card(source) if source.uid == resource)
        }));
        let mut g = restore(&g);
        let grip = g.runner.hand.len();
        g.apply(Action::Select(cost)).unwrap();
        assert_eq!(g.corp.points, 1);
        assert_eq!(g.winner.is_some(), goal == 1);
        assert_eq!(g.runner.hand.len(), if goal == 1 { grip } else { grip - 2 });
        assert!(g.corp.discard.iter().any(|p| p.uid == cost));
    }
}

#[test]
fn an_installed_program_is_spent_before_a_winning_steal() {
    use crate::run::{Choice, Window};
    let mut g = table();
    g.corp.deck[0].id = id("sds_drone_deployment").unwrap();
    g.goal = 3;
    let resource = install(&mut g, "data_folding");
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..24 {
        if g.run.as_ref().is_some_and(|r| r.phase == Window::Access) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let steal = Action::Encounter(Choice::Steal);
    assert!(!g.actions().contains(&steal));
    let program = install(&mut g, "cleaver");
    assert!(g.actions().contains(&Action::Encounter(Choice::Leave)));
    g.apply(steal).unwrap();
    assert_eq!(g.actions(), vec![Action::Select(program)]);
    assert_eq!(g.side, Runner);
    assert!(!g.actions().contains(&Action::Select(resource)));
    assert_eq!(g.runner.points, 0);
    let mut g = restore(&g);
    g.apply(Action::Select(program)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
    assert_eq!(g.runner.points, 3);
    assert!(g.winner.is_some());
}

#[test]
fn adding_an_agenda_does_not_fire_its_scoring_ability() {
    let mut g = board();
    g.corp.hand[0].id = id("breaking_news").unwrap();
    g.corp.hand[1].id = id("bellona").unwrap();
    let (allowed, expensive) = (g.corp.hand[0].uid, g.corp.hand[1].uid);
    score(&mut g, "kingmaking", 4);
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(0),
    ))
    .unwrap();
    assert!(!g.actions().contains(&Action::Select(expensive)));
    let mut g = restore(&g);
    g.apply(Action::Select(allowed)).unwrap();
    assert_eq!(g.corp.points, 3);
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn archives_eligibility_tracks_the_entire_turn_even_if_the_added_card_left() {
    let mut g = board();
    let mut card = g.corp.deck.pop().unwrap();
    let chosen = card.uid;
    card.id = id("offworld_office").unwrap();
    card.faceup = false;
    g.corp.discard.push(card);
    let mut blocked = g.clone();
    let hq = blocked.corp.hand[0].uid;
    blocked.trash(hq).unwrap();
    let card = blocked.corp.discard.pop().unwrap();
    blocked.corp.hand.push(card);
    let mut blocked = restore(&blocked);
    score(&mut blocked, "regenesis", 3);
    assert!(!blocked.actions().contains(&Action::Select(chosen)));
    score(&mut g, "regenesis", 3);
    let credits = g.corp.credits;
    g.apply(Action::Select(chosen)).unwrap();
    assert_eq!(g.corp.points, 3);
    assert_eq!(g.corp.credits, credits);
}

#[test]
fn power_can_go_to_either_side_but_only_on_a_powered_card() {
    let mut g = board();
    let powered = install(&mut g, "cleaver");
    let empty = install(&mut g, "data_folding");
    g.piece_mut(powered).unwrap().power = 1;
    score(&mut g, "reboot_helium_3_deposit", 4);
    assert!(!g.actions().contains(&Action::Select(empty)));
    g.apply(Action::Select(powered)).unwrap();
    let mut g = restore(&g);
    let amount = |n| Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(n));
    assert!(!g.actions().contains(&amount(5)));
    g.apply(amount(4)).unwrap();
    assert_eq!(g.piece(powered).unwrap().power, 5);
}

#[test]
fn a_forfeited_agenda_removes_exactly_two_clicks_or_none() {
    for (before, after) in [(1, 1), (2, 0), (4, 2)] {
        let mut g = board();
        let uid = score(&mut g, "false_lead", 3);
        g.runner.clicks = before;
        g.active = Runner;
        g.side = Corp;
        let mut g = restore(&g);
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.corp.points, 0);
        assert!(g.corp.removed.iter().any(|p| p.uid == uid));
        assert_eq!(g.runner.clicks, after);
    }
}

#[test]
fn runner_chooses_the_whole_trash_batch_before_corp_takes_publicity() {
    for (print, advances) in [("project_ares", 6), ("reboot_project_ares", 4)] {
        let mut g = board();
        let first = install(&mut g, "cleaver");
        let second = install(&mut g, "data_folding");
        install(&mut g, "professional_contacts");
        score(&mut g, print, advances);
        assert_eq!(g.side, Runner);
        assert!(g.apply_picks(vec![first]).is_err());
        g.apply(Action::Select(first)).unwrap();
        assert_eq!(g.rig.len(), 3);
        assert_eq!(g.bad_pub, 0);
        let mut g = restore(&g);
        assert!(!g.actions().contains(&Action::Select(first)));
        g.apply(Action::Select(second)).unwrap();
        assert_eq!(g.rig.len(), 1);
        assert_eq!(g.bad_pub, 1);
    }
}

#[test]
fn filtered_searches_allow_declining_only_in_rd_and_place_the_physical_copy() {
    use crate::corp_extra::orders::Choice;
    use trace7_cards::Origin;
    let mut g = board();
    g.corp.hand[0].id = id("offworld_office").unwrap();
    let wanted = g.corp.hand[0].uid;
    score(&mut g, "let_them_dream", 4);
    let choose = |origin| Action::CorpChoice(Choice::SearchPile(Some(origin)));
    let mut empty = restore(&g);
    empty.begin_recording();
    empty.apply(choose(Origin::Deck)).unwrap();
    assert!(empty.prompt.is_none());
    assert_eq!(
        empty
            .activity()
            .events
            .iter()
            .filter(|e| { matches!(e.fact, crate::Occurrence::Shuffled { side: Corp, .. }) })
            .count(),
        1
    );

    // Failing a filtered search is a choice only if a match exists.
    let mut deck = restore(&g);
    let card = &mut deck.corp.deck[0];
    card.id = id("offworld_office").unwrap();
    let agenda = card.uid;
    deck.apply(choose(Origin::Deck)).unwrap();
    assert_eq!(
        deck.actions(),
        [Action::Select(agenda), Action::Answer(false)]
    );
    let mut deck = restore(&deck);
    deck.apply(Action::Answer(false)).unwrap();
    assert!(deck.corp.deck.iter().any(|p| p.uid == agenda));
    g.apply(choose(Origin::Hand)).unwrap();
    assert!(!g.actions().contains(&Action::Answer(false)));
    g.apply(Action::Select(wanted)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::CorpChoice(Choice::HandOrBottom(true)))
        .unwrap();
    assert_eq!(g.corp.deck.last().unwrap().uid, wanted);
}

#[test]
fn trashing_a_rezzed_card_locks_in_the_printed_ceiling_for_the_runner_target() {
    let mut g = board();
    let ice = install(&mut g, "palisade");
    let cheap = install(&mut g, "fermenter");
    let exact = install(&mut g, "cleaver");
    let costly = install(&mut g, "endurance");
    score(&mut g, "kimberlite_field", 4);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert!(
        declined
            .server("hq")
            .unwrap()
            .ice
            .iter()
            .any(|p| p.uid == ice)
    );
    g.apply(Action::Select(ice)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(cheap), Action::Select(exact)]);
    g.apply(Action::Select(exact)).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == costly));
    assert!(g.runner.discard.iter().any(|p| p.uid == exact));
    assert!(g.corp.discard.iter().any(|p| p.uid == ice));
}

#[test]
fn turn_start_hq_and_archives_options_have_different_disclosures_and_rewards() {
    let mut g = board();
    let source = install(&mut g, "cohort_guidance_program");
    let target = install(&mut g, "cleaver");
    let mut archive = g.corp.deck.pop().unwrap();
    archive.faceup = false;
    let hidden = archive.uid;
    g.corp.discard.push(archive);
    let hand = g.corp.hand[0].uid;
    let initial = (g.corp.credits, g.corp.hand.len());
    g.trigger(source, crate::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut flip = restore(&g);
    flip.apply(Action::Select(hidden)).unwrap();
    assert!(flip.piece(hidden).unwrap().faceup);
    let mut flip = restore(&flip);
    flip.apply(Action::Select(target)).unwrap();
    assert_eq!(flip.piece(target).unwrap().advancement, 1);
    assert_eq!((flip.corp.credits, flip.corp.hand.len()), initial);

    g.apply(Action::Select(hand)).unwrap();
    assert!(g.corp.discard.iter().all(|p| !p.faceup));
    assert_eq!(g.corp.discard.len(), 2);
    assert_eq!(
        (g.corp.credits, g.corp.hand.len()),
        (initial.0 + 2, initial.1)
    );
}

#[test]
fn each_forfeit_keeps_its_reward_and_instruction_through_a_target_prompt() {
    for first in [0, 1] {
        let mut g = board();
        g.corp.identity.id = id("jemison_astronautics_sacrifice_audacity_success").unwrap();
        let target = install(&mut g, "ice_wall");
        let agendas = [
            score(&mut g, "15_minutes", 3),
            score(&mut g, "project_atlas", 3),
        ];
        g.begin_recording();
        g.forfeit_group(&agendas).unwrap();
        g.settle().unwrap();
        let exits = agendas.map(|uid| {
            g.activity().events.iter().find(|e| {
                matches!(e.fact, crate::Occurrence::ScoreLeft { card, .. } if card.uid == uid)
            }).unwrap().id
        });
        let mut g = restore(&g);
        g.begin_recording();
        let actions = g.actions();
        assert_eq!(actions.len(), 2);
        let instruction = |uid| {
            actions
                .iter()
                .find(|a| g.ordered_trigger_subject(a).is_some_and(|p| p.uid == uid))
                .unwrap()
                .clone()
        };
        let selected = instruction(agendas[first]);
        let later = instruction(agendas[1 - first]);
        assert_ne!(selected, later);
        g.apply(selected).unwrap();
        let mut total = 0;
        let mut invocation = None;
        for index in [first, 1 - first] {
            g = restore(&g);
            g.begin_recording();
            assert!(!g.actions().contains(&later));
            g.apply(Action::Select(target)).unwrap();
            total += 2 + index as i16;
            assert_eq!(g.piece(target).unwrap().advancement, total);
            let placement = g
                .activity()
                .events
                .iter()
                .find(|e| {
                    matches!(e.fact, crate::Occurrence::Counter {
                    card, kind: crate::CounterKind::Advancement, ..
                } if card.uid == target)
                })
                .unwrap();
            assert_eq!(placement.parent, Some(exits[index]));
            assert_eq!(
                placement.origin.cause.source().unwrap().uid,
                g.corp.identity.uid
            );
            assert_ne!(invocation, Some(placement.origin.invocation));
            invocation = Some(placement.origin.invocation);
        }
        assert!(g.prompt.is_none());
    }
}

#[test]
fn forfeit_advances_by_the_original_points_and_ignores_runner_forfeits() {
    let mut g = board();
    g.corp.identity.id = id("jemison_astronautics_sacrifice_audacity_success").unwrap();
    let target = install(&mut g, "ice_wall");
    let agenda = score(&mut g, "global_food_initiative", 5);
    let stolen = stolen(&mut g, "global_food_initiative");
    g.forfeit(stolen).unwrap();
    g.settle().unwrap();
    assert!(g.prompt.is_none());
    g.forfeit(agenda).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.points, 0);
    let mut g = restore(&g);
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.piece(target).unwrap().advancement, 4);
}

#[test]
fn a_faceup_agenda_advances_itself_below_the_basic_action_threshold() {
    let mut g = board();
    let uid = install(&mut g, "reboot_project_camb");
    let p = g.piece_mut(uid).unwrap();
    p.faceup = true;
    p.rezzed = false;
    p.advancement = 1;
    g.bad_pub = 2;
    assert!(!g.can_advance_now(g.piece(uid).unwrap()));
    for (advancements, remaining) in [(2, 2), (3, 1)] {
        g.trigger_rezzed_roots(crate::Event::TurnEnded).unwrap();
        g.settle().unwrap();
        assert_eq!(g.piece(uid).unwrap().advancement, advancements);
        assert_eq!(g.bad_pub, remaining);
    }
    g.corp.points = 5;
    assert!(g.can_advance_now(g.piece(uid).unwrap()));
}

#[test]
fn shared_turn_start_draw_pays_only_for_the_first_actual_draw() {
    let mut g = board();
    let mut card = g.corp.deck.pop().unwrap();
    card.id = id("reboot_zero_waste_agrefineries").unwrap();
    g.enter_score_area(card, Corp, false).unwrap();
    let credits = g.corp.credits;
    start(&mut g, Corp);
    let mut g = restore(&g);
    let grip = g.runner.hand.len();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), grip + 1);
    assert_eq!(g.corp.credits, credits + 1);
    g.draw(Runner, 2).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.credits, credits + 1);
}

#[test]
fn the_identity_face_changes_only_the_corresponding_basic_action_prices() {
    let mut g = table();
    g.corp.identity.id = id("sync_everything_everywhere").unwrap();
    for seat in [Runner, Corp] {
        assert_eq!(view(&g, seat, &[])["runner"]["tagPrice"], 3);
    }
    g.runner.tags = 1;
    g.runner.credits = 2;
    assert!(!g.actions().contains(&Action::RemoveTag));
    let mut corp = g.clone();
    g.runner.credits = 3;
    g.apply(Action::RemoveTag).unwrap();
    assert_eq!(g.runner.credits, 0);

    corp.active = Corp;
    corp.side = Corp;
    corp.corp.clicks = 3;
    corp.corp.credits = 0;
    let resource = install(&mut corp, "daily_casts");
    assert!(!corp.actions().contains(&Action::trash(resource)));
    corp.apply(Action::Ability {
        uid: corp.corp.identity.uid,
        index: 0,
    })
    .unwrap();
    let corp = restore(&corp);
    assert!(view(&corp, Runner, &[])["runner"].get("tagPrice").is_none());
    assert_eq!(
        (corp.remove_tag_price(), corp.trash_resource_price()),
        (2, 0)
    );
}

#[test]
fn a_two_point_discount_does_not_waive_the_turn_of_installation_restriction() {
    let mut g = board();
    g.corp.identity.id = id("reboot_gandiva_therapeutics_tailored_security").unwrap();
    let uid = install(&mut g, "offworld_office");
    let turn = g.serial;
    let p = g.piece_mut(uid).unwrap();
    p.rezzed = false;
    p.installed = turn;
    p.advancement = 3;
    assert_eq!(g.requirement(g.piece(uid).unwrap()), 3);
    assert!(!g.actions().contains(&Action::Score(uid)));
    g.piece_mut(uid).unwrap().installed -= 1;
    assert!(g.actions().contains(&Action::Score(uid)));
}

#[test]
fn reeducation_moves_in_pick_order_and_only_retrains_a_large_enough_grip() {
    let mut g = board();
    g.corp.hand[0].id = id("hedge_fund").unwrap();
    g.corp.hand[1].id = id("offworld_office").unwrap();
    let first = g.corp.hand[1].uid;
    let second = g.corp.hand[0].uid;
    let hq = g.corp.hand.len();
    let grip = g.runner.hand.len();
    score(&mut g, "reeducation", 5);
    g.apply(Action::Select(first)).unwrap();
    let mut short = restore(&g);
    short.runner.hand.truncate(1);
    for game in [&mut g, &mut short] {
        game.apply(Action::Select(second)).unwrap();
        game.apply(Action::Answer(false)).unwrap();
        assert_eq!(game.corp.hand.len(), hq);
        let deck = &game.corp.deck;
        assert_eq!(deck[deck.len() - 2].id, id("offworld_office").unwrap());
        assert_eq!(deck[deck.len() - 1].id, id("hedge_fund").unwrap());
    }
    assert_eq!(g.runner.hand.len(), grip - 2);
    assert_eq!(short.runner.hand.len(), 1);
}

#[test]
fn standoff_response_switches_owners_and_stops_on_a_decline() {
    let mut g = board();
    let rig = install(&mut g, "corroder");
    let corp = install(&mut g, "palisade");
    let money = g.corp.credits;
    let hq = g.corp.hand.len();
    score(&mut g, "standoff", 4);
    assert!(g.actions().contains(&Action::Select(rig)));
    assert!(!g.actions().contains(&Action::Select(corp)));
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(
        (decline.corp.credits, decline.corp.hand.len()),
        (money + 5, hq + 1)
    );
    g.apply(Action::Select(rig)).unwrap();
    assert!(g.actions().contains(&Action::Select(corp)));
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.credits, money);
    assert_eq!(g.runner.discard.last().unwrap().uid, rig);
}

#[test]
fn a_start_of_turn_score_waives_advancement_and_rechecks_the_score_lock() {
    let mut g = table();
    let uid = install(&mut g, "reboot_gish_gallop");
    g.piece_mut(uid).unwrap().rezzed = false;
    start(&mut g, Corp);
    assert_eq!(g.prompt.unwrap().source, uid);
    let mut locked = restore(&g);
    locked.block_scoring(uid, None);
    locked.apply(Action::Answer(true)).unwrap();
    assert!(locked.corp.scored.is_empty());
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.scored.last().unwrap().uid, uid);
}

#[test]
fn a_different_advanced_copy_lowers_the_score_requirement_until_the_counter_moves() {
    let mut g = board();
    let uid = install(&mut g, "reboot_adaptive_netbranes");
    let ice = install(&mut g, "palisade");
    let base = g.piece(uid).unwrap().id.card().advancement.unwrap();
    g.piece_mut(uid).unwrap().advancement = 4;
    assert_eq!(g.requirement(g.piece(uid).unwrap()), base);
    g.piece_mut(ice).unwrap().advancement = 4;
    assert_eq!(g.requirement(g.piece(uid).unwrap()), base - 1);
    g.spend_advancement(ice, 1).unwrap();
    assert_eq!(g.requirement(g.piece(uid).unwrap()), base);
}

#[test]
fn forfeiting_after_a_steal_returns_only_the_stolen_copy_to_hq() {
    let mut g = board();
    let source = score(&mut g, "divested_trust", 5);
    let before = g.corp.credits;
    stolen(&mut g, "offworld_office");
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.runner.points, 2);
    assert_eq!(decline.score_owner(source), Some(Corp));

    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.score_owner(source), None);
    assert_eq!((g.corp.points, g.runner.points), (0, 0));
    assert_eq!(g.corp.credits, before + 5);
    assert_eq!(
        g.corp.hand.last().unwrap().id,
        id("offworld_office").unwrap()
    );
}

#[test]
fn divested_trust_binds_the_stolen_copy_through_a_forfeit_reaction() {
    use crate::{Effect, Occurrence, ScoreExit, cards::behavior::Payment};

    let mut g = board();
    g.corp.identity.id = id("jemison_astronautics_sacrifice_audacity_success").unwrap();
    let target = install(&mut g, "ice_wall");
    let earlier = stolen(&mut g, "offworld_office");
    let trust = score(&mut g, "divested_trust", 5);
    let counters = g.corp.points + 1;
    let before = g.corp.credits;
    g.begin_recording();
    let agenda = stolen(&mut g, "offworld_office");
    let mut g = restore(&g);
    let yes = Action::Answer(true);
    let branch = g.answer_branch(&yes).unwrap();
    assert!(matches!(branch.payment, Payment::ForfeitSelf));
    assert_eq!(
        branch.instructions().unwrap(),
        [
            Effect::ReturnFromScore {
                side: Runner,
                uid: agenda
            },
            Effect::Gain(5),
        ]
    );
    g.begin_recording();
    g.apply(yes.clone()).unwrap();
    assert_eq!(g.actions(), vec![Action::Select(target)]);
    assert_eq!(g.score_owner(trust), None);
    assert_eq!(g.score_owner(agenda), Some(Runner));
    assert_eq!(g.corp.credits, before);
    let cost = g
        .activity()
        .events
        .iter()
        .find(|e| {
            matches!(e.fact, Occurrence::ScoreLeft {
            card, reason: ScoreExit::Forfeit, ..
        } if card.uid == trust)
        })
        .unwrap();
    let mut resumed = restore(&g);
    resumed.begin_recording();
    assert!(resumed.apply(yes).is_err());
    resumed.apply(Action::Select(target)).unwrap();
    assert_eq!(resumed.piece(target).unwrap().advancement, counters);
    assert_eq!(resumed.score_owner(earlier), Some(Runner));
    assert_eq!(resumed.corp.hand.last().unwrap().uid, agenda);
    assert_eq!(resumed.corp.credits, before + 5);
    assert_eq!(
        resumed
            .corp
            .removed
            .iter()
            .filter(|p| p.uid == trust)
            .count(),
        1
    );
    let returned = resumed
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Returned { card, .. } if card.uid == agenda))
        .unwrap();
    assert_eq!(returned.origin.invocation, cost.origin.invocation);
}

#[test]
fn remote_advance_install_restriction_expires_on_the_next_corp_turn() {
    let mut g = board();
    g.phase = Phase::Action;
    g.corp.identity.id = id("saraswati_mnemonics_endless_exploration").unwrap();
    let source = g.corp.identity.uid;
    let target = g.corp.hand.first_mut().unwrap();
    target.id = id("offworld_office").unwrap();
    let uid = target.uid;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Select(uid)).unwrap();
    let choice = g.actions().into_iter().next().unwrap();
    g.apply(choice).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.piece(uid).unwrap().advancement, 1);
    g.piece_mut(uid).unwrap().advancement = 5;
    assert!(!g.may_score_installed(g.piece(uid).unwrap()));
    g.begin_turn(Runner).unwrap();
    assert!(!g.may_score_installed(g.piece(uid).unwrap()));
    g.begin_turn(Corp).unwrap();
    assert!(!g.may_score_installed(g.piece(uid).unwrap()));
    let mut g = restore(&g);
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert!(g.may_score_installed(g.piece(uid).unwrap()));
}

#[test]
fn temporary_rez_pays_the_counter_and_remembers_the_copy_until_turn_end() {
    let mut g = board();
    let ice = install(&mut g, "eli_1_0");
    g.piece_mut(ice).unwrap().rezzed = false;
    let source = score(&mut g, "sensor_net_activation", 5);
    let credits = g.corp.credits;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Select(ice)).unwrap();
    assert!(g.piece(ice).unwrap().rezzed);
    assert_eq!(g.corp.credits, credits);
    assert!(!g.actions().contains(&Action::Ability {
        uid: source,
        index: 0
    }));
    let mut g = restore(&g);
    g.queue_corp_end();
    g.settle().unwrap();
    assert!(!g.piece(ice).unwrap().rezzed);
}

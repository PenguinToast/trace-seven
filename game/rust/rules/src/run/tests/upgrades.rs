use super::*;
use crate::view::view;

fn run_hq(g: &mut Game) {
    g.apply(Action::Run("hq".into())).unwrap();
}

#[test]
fn trash_reactions_precede_the_reapproach_and_runner_exit_offer() {
    let mut g = table();
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ice = install(&mut g, "ice_wall");
    let grid = install(&mut g, "code_replicator");
    g.begin_recording();
    run_hq(&mut g);
    g.run.as_mut().unwrap().ice = Some(ice);
    g.trigger_on(grid, Event::PassedHere, Some(ice)).unwrap();
    g.settle().unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == grid));
    assert_eq!(g.side, Corp);
    assert_eq!(g.prompt.as_ref().unwrap().source, g.corp.identity.uid);
    assert!(active(&g).unwrap().redirecting.is_none());

    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.side, Runner);
    assert_eq!(g.prompt.as_ref().unwrap().source, grid);
    assert!(active(&g).unwrap().redirecting.is_some());
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.active_run().is_none());
}

#[test]
fn trash_reactions_precede_the_boost_and_cannot_retarget_a_new_installation() {
    use crate::corp_extra::orders::Choice::Amount;
    let mut g = table();
    g.active = Corp;
    g.corp.clicks = 3;
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ice = install(&mut g, "ice_wall");
    let source = install(&mut g, "corporate_troubleshooter");
    let credits = g.corp.credits;
    g.after_action().unwrap();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    if g.actions().contains(&Action::Select(ice)) {
        g.apply(Action::Select(ice)).unwrap();
    }
    g.apply(Action::CorpChoice(Amount(2))).unwrap();
    assert_eq!(g.corp.credits, credits - 2);
    assert!(g.corp.discard.iter().any(|p| p.uid == source));
    assert_eq!(g.prompt.as_ref().unwrap().source, g.corp.identity.uid);
    assert_eq!(strength(&g, ice), Some(1));

    for replaced in [false, true] {
        let mut g = restore(&g);
        if replaced {
            let mut copy = g.server_mut("hq").unwrap().ice.pop().unwrap();
            g.rotate(&mut copy);
            g.server_mut("hq").unwrap().ice.push(copy);
        }
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(strength(&g, ice), Some(if replaced { 1 } else { 3 }));
        assert_eq!(g.corp.credits, credits - 2);
    }
}

#[test]
fn the_trace_winner_controls_access_to_hq_and_every_other_root_card() {
    let mut g = table();
    let ash = install(&mut g, "ash_2x3zb9cy");
    install(&mut g, "red_herrings");
    run_hq(&mut g);
    for _ in 0..10 {
        if g.actions().contains(&Action::Bid(0)) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.side, Corp);
    g.apply(Action::Bid(0)).unwrap();
    let mut tie = restore(&g);
    tie.apply(Action::Bid(4)).unwrap();
    assert!(tie.actions().contains(&Encounter(Choice::Central)));

    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().access, Some(ash));
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn trashing_upgrades_does_not_remove_combined_costs_or_charge_for_the_next_run() {
    let mut g = table();
    for p in &mut g.corp.hand {
        p.id = id("offworld_office").unwrap();
    }
    let taxes = ["red_herrings", "strongbox", "ben_musashi"];
    let upgrades = taxes.map(|name| install(&mut g, name));
    g.runner.credits = 40;
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    for uid in upgrades {
        g.apply(Encounter(Choice::Root(uid))).unwrap();
        let trash = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Trash(_))))
            .unwrap();
        g.apply(trash).unwrap();
    }

    let mut g = restore(&g);
    let server = view(&g, Runner, &g.actions());
    let hq = server["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hq")
        .unwrap();
    assert_eq!(hq["persistentUpgrades"], serde_json::json!(taxes));
    let mut poor = restore(&g);
    poor.runner.credits = 4;
    assert_eq!(poor.actions(), [Encounter(Choice::Leave)]);
    let before = (g.runner.credits, g.runner.hand.len(), g.runner.clicks);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.credits, before.0 - 5);
    assert_eq!(g.runner.hand.len(), before.1 - 2);
    assert_eq!(g.runner.clicks, before.2 - 1);
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    run_hq(&mut g);
    pass(&mut g, Window::Access);
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
}

#[test]
fn an_access_purge_is_optional_and_leaves_the_runner_trash_decision_intact() {
    let mut g = table();
    let virus = install(&mut g, "fermenter");
    g.piece_mut(virus).unwrap().virus = 3;
    g.corp.deck[0].id = id("cyberdex_virus_suite").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.side, Corp);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.piece(virus).unwrap().virus, 3);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 0);
    assert!(
        g.actions()
            .iter()
            .any(|a| matches!(a, Encounter(Choice::Trash(_))))
    );
}

#[test]
fn only_installed_copies_in_the_same_server_receive_price_and_score_modifiers() {
    let mut g = table();
    let [discount, agenda] = roots::remote(
        &mut g,
        "remote1",
        &[("sansan_city_grid", true), ("offworld_office", false)],
    )[..] else {
        unreachable!()
    };
    let price = install(&mut g, "oaktown_grid");
    let target = install(&mut g, "cyberdex_virus_suite");
    let mut other = g.corp.hand[0].clone();
    other.id = g.piece(agenda).unwrap().id;
    assert_eq!(
        g.requirement(g.piece(agenda).unwrap()),
        g.requirement(&other) - 1
    );
    g.trash(discount).unwrap();
    assert_eq!(
        g.requirement(g.piece(agenda).unwrap()),
        g.requirement(&other)
    );
    other.id = g.piece(target).unwrap().id;
    assert_eq!(
        g.trash_cost(g.piece(target).unwrap()).unwrap(),
        g.trash_cost(&other).unwrap() + 3
    );
    g.trash(price).unwrap();
    assert_eq!(g.trash_cost(g.piece(target).unwrap()), g.trash_cost(&other));
}

#[test]
fn an_ice_ability_used_before_approach_returns_to_the_correct_paid_window() {
    let mut g = table();
    let uid = install(&mut g, "m_i_c");
    let activate = Action::Ability { uid, index: 0 };
    let mut other = restore(&g);
    other.apply(Action::Run("rd".into())).unwrap();
    other.apply(Continue).unwrap();
    assert!(!other.actions().contains(&activate));

    run_hq(&mut g);
    g.apply(Continue).unwrap();
    assert_eq!(g.side, Corp);
    let before = g.runner.clicks;
    let origin = active(&g).unwrap().phase;
    g.apply(activate.clone()).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Runner);
    assert_eq!(active(&g).unwrap().displayed_phase(), origin);
    assert!(!g.server("hq").unwrap().ice.iter().any(|p| p.uid == uid));
    g.apply(Encounter(Choice::Spend(1))).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.runner.clicks, before - 1);
    assert!(!g.actions().contains(&activate));
    pass(&mut g, Window::ApproachServer);
}

#[test]
fn the_advanced_ice_toll_counts_distinct_cards_protecting_only_the_attacked_server() {
    let mut g = table();
    let grid = install(&mut g, "cayambe_grid");
    let a = install(&mut g, "palisade");
    let b = install(&mut g, "palisade");
    let other = roots::remote(&mut g, "remote1", &[("palisade", false)])[0];
    for (uid, n) in [(a, 3), (b, 0), (other, 1)] {
        let p = g.piece_mut(uid).unwrap();
        p.rezzed = false;
        p.advancement = n;
    }
    g.trigger(grid, crate::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    assert!(!g.actions().contains(&Action::Select(other)));
    g.apply(Action::Select(b)).unwrap();
    assert_eq!(g.piece(b).unwrap().advancement, 1);
    run_hq(&mut g);
    pass(&mut g, Window::ApproachCost);
    let mut g = restore(&g);
    let price = g.runner.credits;
    g.apply(Encounter(Choice::Pay(4))).unwrap();
    assert_eq!(g.runner.credits, price - 4);
}

#[test]
fn operation_costs_consume_tags_and_count_only_occupied_defended_remotes() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 10;
    let mut tagged = g.clone();
    tagged.corp.hand[0].id = id("backroom_machinations").unwrap();
    let uid = tagged.corp.hand[0].uid;
    let play = Action::Play { uid, cost: 2 };
    assert!(!tagged.actions().contains(&play));
    tagged.runner.tags = 1;
    tagged.apply(play).unwrap();
    assert_eq!(tagged.runner.tags, 0);
    assert_eq!(tagged.corp.points, 1);
    assert_eq!(tagged.corp.scored[0].uid, uid);

    g.corp.hand[0].id = id("flood_the_market").unwrap();
    let target = roots::remote(
        &mut g,
        "remote1",
        &[("offworld_office", false), ("palisade", false)],
    )[0];
    roots::remote(&mut g, "remote2", &[("palisade", true)]);
    roots::remote(&mut g, "remote3", &[("offworld_office", false)]);
    install(&mut g, "palisade");
    g.apply(Action::Play {
        uid: g.corp.hand[0].uid,
        cost: 3,
    })
    .unwrap();
    assert_eq!(g.corp.clicks, 1);
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.piece(target).unwrap().advancement, 1);
}

#[test]
fn a_public_agenda_earns_only_the_first_advance_bonus_and_spends_for_another_server() {
    let mut g = table();
    let target = roots::remote(&mut g, "remote1", &[("sacrifice_zone_expansion", false)])[0];
    g.piece_mut(target).unwrap().faceup = true;
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    let initial = g.corp.credits;
    for _ in 0..2 {
        g.apply(Action::Advance(target)).unwrap();
        while g.phase == Phase::Response {
            g.apply(Continue).unwrap();
        }
    }
    assert_eq!(g.corp.credits, initial + 3 - 2);
    g.begin_turn(Runner).unwrap();
    while matches!(g.phase, Phase::Start | Phase::Response) {
        g.apply(Continue).unwrap();
    }
    run_hq(&mut g);
    for _ in 0..12 {
        if g.actions().contains(&Action::Answer(true)) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.side, Corp);
    let mut g = restore(&g);
    let hand = g.runner.hand.len();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), hand - 1);
    assert_eq!(g.piece(target).unwrap().advancement, 1);
}

#[test]
fn run_initiation_charges_precede_bad_publicity_and_repeat_after_paying_for_the_event() {
    use crate::runner::Choice as Pick;
    let mut g = table();
    g.bad_pub = 3;
    let cold = install(&mut g, "cold_site_server");
    g.piece_mut(cold).unwrap().power = 2;
    g.runner.clicks = 2;
    let run = Action::Run("hq".into());
    assert!(!g.actions().contains(&run));
    g.runner.clicks = 3;
    g.runner.credits = 1;
    assert!(!g.actions().contains(&run));
    assert!(g.actions().contains(&Action::Run("rd".into())));
    let event = g.runner.hand[0].uid;
    let mut denied = restore(&g);
    start(&mut denied, "hq", Some(event), trace7_cards::Run::ANY).unwrap();
    assert_eq!(denied.actions(), [Action::Runner(Pick::Pass)]);
    denied.apply(Action::Runner(Pick::Pass)).unwrap();
    assert!(denied.run.is_none());
    assert_eq!(denied.runner.credits, 1);

    g.runner.credits = 2;
    let terms = crate::view::action(&g, &run);
    assert_eq!(terms["clickCost"], 3);
    assert_eq!(terms["creditCost"], 2);
    let mut chosen = restore(&g);
    start(&mut chosen, "hq", Some(event), trace7_cards::Run::ANY).unwrap();
    let mut accepted = restore(&chosen);
    chosen.apply(Action::Runner(Pick::Confirm(false))).unwrap();
    assert!(chosen.run.is_none());
    assert_eq!(chosen.runner.clicks, 3);
    accepted.apply(Action::Runner(Pick::Confirm(true))).unwrap();
    assert_eq!(accepted.runner.credits, 0);
    assert_eq!(accepted.runner.clicks, 1);
    assert_eq!(active(&accepted).unwrap().credits, 3);
    g.apply(run).unwrap();
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.runner.credits, 0);
    assert_eq!(active(&g).unwrap().credits, 3);
}

#[test]
fn successful_centrals_remove_one_counter_from_each_active_toll_in_any_root() {
    let mut g = table();
    let service = roots::remote(&mut g, "remote1", &[("reduced_service", true)])[0];
    let credits = g.corp.credits;
    g.trigger(service, crate::Event::Rezzed).unwrap();
    g.settle().unwrap();
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(2),
    ))
    .unwrap();
    assert_eq!(g.corp.credits, credits - 2);
    let fee = |g: &Game| fees::quote(g, g.server("remote1").unwrap()).credits;
    assert_eq!(fee(&g), 4);
    let mut g = restore(&g);
    run_hq(&mut g);
    pass(&mut g, Window::Access);
    assert_eq!(fee(&g), 2);
}

#[test]
fn moving_a_grid_offers_only_the_first_advancement_and_transfers_the_strength_bonus() {
    use crate::corp_extra::orders::Choice as Move;
    let mut g = table();
    let grid = install(&mut g, "isaac_liberdade");
    let old = install(&mut g, "palisade");
    g.piece_mut(old).unwrap().advancement = 1;
    let [fresh, advanced] =
        roots::remote(&mut g, "remote1", &[("palisade", true), ("palisade", true)])[..]
    else {
        unreachable!()
    };
    g.piece_mut(advanced).unwrap().advancement = 1;
    let old_strength = strength(&g, old).unwrap();
    let new_strength = strength(&g, fresh).unwrap();
    g.trigger(grid, crate::Event::TurnEnded).unwrap();
    g.settle().unwrap();
    g.apply(Action::CorpChoice(Move::MoveTo("remote1".into())))
        .unwrap();
    assert_eq!(strength(&g, old), Some(old_strength - 2));
    assert_eq!(strength(&g, advanced), Some(new_strength + 2));
    assert_eq!(g.actions(), [Action::Select(fresh), Action::Answer(false)]);
    let mut g = restore(&g);
    g.apply(Action::Select(fresh)).unwrap();
    assert_eq!(strength(&g, fresh), Some(new_strength + 2));
}

#[test]
fn access_payments_return_to_the_proper_seat_and_prevention_consumes_all_remaining_clicks() {
    let mut g = table();
    let uid = roots::remote(&mut g, "remote1", &[("mr_hendrik", false)])[0];
    let pool = g.corp.credits;
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.side, Corp);
    assert_eq!(active(&g).unwrap().access, Some(uid));
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.side, Runner);
    assert_eq!(g.corp.credits, pool - 2);
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.runner.core, 1);
    assert!(decline.runner.clicks > 0);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.core, 0);
    assert_eq!(g.runner.clicks, 0);
}

#[test]
fn a_rezzed_purge_upgrade_damages_even_when_the_optional_purge_is_declined() {
    let mut g = table();
    let virus = install(&mut g, "fermenter");
    g.piece_mut(virus).unwrap().virus = 2;
    roots::remote(&mut g, "remote1", &[("mavirus", true)]);
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    let hand = g.runner.hand.len();
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.piece(virus).unwrap().virus, 2);
    assert_eq!(decline.runner.hand.len(), hand - 1);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 0);
    assert_eq!(g.runner.hand.len(), hand - 1);
}

#[test]
fn random_grip_cost_is_paid_once_per_access_before_tools_and_kept_for_the_later_steal() {
    let mut g = table();
    for p in &mut g.corp.hand {
        p.id = id("offworld_office").unwrap();
    }
    let daniela = install(&mut g, "daniela_jorge_inacio");
    let tool = install(&mut g, "carnivore");
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(daniela))).unwrap();
    let ability = Encounter(Choice::TrashWithGrip {
        uid: tool,
        count: 2,
    });
    let mut short = g.clone();
    short.runner.hand.truncate(1);
    assert_eq!(short.actions(), [Encounter(Choice::Leave)]);
    assert!(crate::view::trash_shortfall(&short, id("daniela_jorge_inacio").unwrap()).is_some());
    assert!(view(&short, Corp, &[])["pickHintMessage"].is_null());
    let mut choose = restore(&g);
    let before = choose.runner.deck.len();
    choose.apply(ability).unwrap();
    assert_eq!(choose.runner.hand.len(), 3);
    assert_eq!(choose.runner.deck.len(), before + 2);
    for _ in 0..2 {
        let uid = choose
            .runner
            .hand
            .iter()
            .map(|p| p.uid)
            .find(|uid| choose.actions().contains(&Action::Select(*uid)))
            .unwrap();
        choose.apply(Action::Select(uid)).unwrap();
    }
    assert_eq!(choose.runner.hand.len(), 1);
    assert!(!choose.actions().contains(&Encounter(Choice::Steal)));
    assert!(
        choose
            .steal_shortfall(id("offworld_office").unwrap())
            .is_some()
    );

    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    assert_eq!(g.runner.hand.len(), 3);
    let mut resumed = restore(&g);
    for game in [&mut g, &mut resumed] {
        game.apply(Encounter(Choice::Steal)).unwrap();
        assert_eq!(game.runner.hand.len(), 1);
        assert_eq!(game.runner.deck.len(), before + 4);
    }
    assert_eq!(
        g.runner.deck.iter().map(|p| p.uid).collect::<Vec<_>>(),
        resumed
            .runner
            .deck
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    );
}

#[test]
fn suppressed_success_still_breaches_and_only_the_limiting_upgrade_is_exempt() {
    let mut g = table();
    let flagship = install(&mut g, "flagship");
    let other = install(&mut g, "hokusai_grid");
    let before = g.runner.hand.len();
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    assert!(g.successful.is_empty());
    assert_eq!(g.runner.hand.len(), before);
    assert!(g.actions().contains(&Encounter(Choice::Central)));
    let mut first = restore(&g);
    first.apply(Encounter(Choice::Root(other))).unwrap();
    first.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(active(&first).unwrap().access, Some(flagship));
    first.apply(Encounter(Choice::Leave)).unwrap();
    assert!(first.run.is_none());

    g.apply(Encounter(Choice::Root(flagship))).unwrap();
    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Encounter(Choice::Central)));
    g.apply(Encounter(Choice::Root(other))).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn selecting_another_root_for_advancement_pays_the_cost_and_preserves_server_scope() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    let roots = roots::remote(
        &mut g,
        "remote1",
        &[
            ("calibration_testing", true),
            ("vladisibirsk_city_grid", true),
            ("offworld_office", false),
        ],
    );
    let _ = roots::remote(&mut g, "remote2", &[("offworld_office", false)]);
    let agenda = roots[2];
    let grid = roots[1];
    let source = roots[0];
    g.phase = Phase::Response;
    let pay = Action::Ability {
        uid: grid,
        index: 0,
    };
    g.piece_mut(grid).unwrap().advancement = 1;
    assert!(!g.actions().contains(&pay));
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.actions(), [Action::Select(grid), Action::Select(agenda)]);
    let mut g = restore(&g);
    g.apply(Action::Select(grid)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == source));
    assert_eq!(g.piece(grid).unwrap().advancement, 2);
    g.apply(pay.clone()).unwrap();
    if g.actions() == [Action::Select(agenda)] {
        g.apply(Action::Select(agenda)).unwrap();
    }
    assert_eq!(g.piece(grid).unwrap().advancement, 0);
    assert_eq!(g.piece(agenda).unwrap().advancement, 2);
    g.piece_mut(grid).unwrap().advancement = 2;
    assert!(!g.actions().contains(&pay));
}

#[test]
fn a_local_transfer_commits_both_sides_only_after_the_saved_target_choice() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Response;
    g.corp.clicks = 3;
    g.corp.credits = 5;
    let roots = roots::remote(
        &mut g,
        "remote1",
        &[
            ("vladisibirsk_city_grid", true),
            ("sacrifice_zone_expansion", false),
            ("bio_vault", false),
        ],
    );
    let (grid, agenda, other) = (roots[0], roots[1], roots[2]);
    g.piece_mut(grid).unwrap().advancement = 4;
    let transfer = Action::Ability {
        uid: grid,
        index: 0,
    };
    g.begin_recording();
    g.apply(transfer.clone()).unwrap();
    assert_eq!(g.actions(), [Action::Select(agenda), Action::Select(other)]);
    assert_eq!(g.piece(grid).unwrap().advancement, 4);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(agenda)).unwrap();
    assert_eq!(g.piece(agenda).unwrap().advancement, 2);
    assert_eq!(g.piece(grid).unwrap().advancement, 2);
    assert_eq!(g.piece(other).unwrap().advancement, 0);
    assert_eq!(g.corp.credits, 5);
    assert!(!g.actions().contains(&transfer));
    let movement: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|entry| match entry.fact {
            crate::Occurrence::AdvancementMoved {
                from, to, amount, ..
            } => Some((from.uid, to.uid, amount)),
            crate::Occurrence::Counter {
                kind: crate::CounterKind::Advancement,
                ..
            } => panic!("the transfer was also charged as a separate placement"),
            _ => None,
        })
        .collect();
    assert_eq!(movement, [(grid, agenda, 2)]);
}

#[test]
fn a_grid_charges_for_initiation_before_click_loss_observers_become_active() {
    let mut g = table();
    install(&mut g, "ruhr_valley");
    install(&mut g, "heinlein_grid");
    g.runner.clicks = 1;
    assert!(!g.actions().contains(&Action::Run("hq".into())));
    g.runner.clicks = 4;
    let credits = g.runner.credits;
    run_hq(&mut g);
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(g.runner.credits, credits);
    let mut g = restore(&g);
    g.spend(Runner, 1).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(active(&g).unwrap().click_lost, 1);
}

#[test]
fn mandatory_trash_depends_on_the_installed_copy_and_available_payments() {
    let mut g = table();
    let tour = install(&mut g, "mumbad_virtual_tour");
    g.piece_mut(tour).unwrap().rezzed = false;
    g.runner.credits = 10;
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(tour))).unwrap();
    let mut poor = restore(&g);
    poor.runner.credits = 0;
    assert_eq!(poor.actions(), [Encounter(Choice::Leave)]);
    assert!(matches!(&g.actions()[..], [Encounter(Choice::Trash(_))]));
    let mut g = table();
    g.corp.deck[0].id = id("mumbad_virtual_tour").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert!(g.actions().contains(&Encounter(Choice::Leave)));
}

#[test]
fn copied_agenda_requirement_remains_after_the_grid_was_trashed() {
    let mut g = table();
    let target = id("offworld_office").unwrap();
    for p in &mut g.corp.hand {
        p.id = target;
    }
    let grid = install(&mut g, "old_hollywood_grid");
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(grid))).unwrap();
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(action).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
    let mut copy = g.corp.deck.pop().unwrap();
    copy.id = target;
    copy.faceup = true;
    g.runner.scored.push(copy);
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
}

#[test]
fn psi_on_a_central_agenda_resumes_at_the_original_access() {
    let mut g = table();
    g.corp.deck[0].id = id("the_future_perfect").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.side, Corp);
    g.apply(Action::Bid(0)).unwrap();
    let mut matched = restore(&g);
    matched.apply(Action::Bid(0)).unwrap();
    assert_eq!(matched.actions(), [Encounter(Choice::Steal)]);
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
}

#[test]
fn only_real_advancement_on_a_root_earns_the_first_payment() {
    let mut g = table();
    let grid = install(&mut g, "neotokyo_grid");
    let ice = install(&mut g, "ice_wall");
    install(&mut g, "satellite_grid");
    let before = g.corp.credits;
    g.place_advancement(ice, 1).unwrap();
    let card = g.piece(ice).unwrap();
    assert_eq!(card.advancement, 1);
    assert_eq!(g.advancement(card), 2);
    assert_eq!(before, g.corp.credits);
    g.place_advancement(grid, 2).unwrap();
    let mut g = restore(&g);
    g.place_advancement(grid, 1).unwrap();
    assert_eq!(before + 1, g.corp.credits);
}

#[test]
fn an_unprotected_server_still_opens_the_pass_all_ice_bid_before_movement() {
    let mut g = table();
    install(&mut g, "caprice_nisei");
    run_hq(&mut g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.side, Corp);
    g.apply(Action::Bid(1)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert!(g.actions().contains(&Continue));
}

#[test]
fn installed_agenda_is_remembered_before_a_runner_access_reaction_interrupts() {
    let mut g = table();
    let critic = install(&mut g, "film_critic");
    let agenda = roots::remote(&mut g, "remote1", &[("offworld_office", false)])[0];
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.archives_tool_prompt(), Some((critic, agenda)));
    assert!(g.piece(agenda).unwrap().runner_seen);

    let mut resumed = restore(&g);
    assert_eq!(resumed.archives_tool_prompt(), Some((critic, agenda)));
    assert!(resumed.piece(agenda).unwrap().runner_seen);
    resumed.apply(Action::Answer(false)).unwrap();
    assert_eq!(resumed.accessed_card(), Some(agenda));
    assert!(resumed.piece(agenda).unwrap().runner_seen);
}

#[test]
fn a_remote_access_fee_is_paid_before_visibility_and_declining_consumes_the_slot() {
    let mut g = table();
    g.corp.identity.id = id("gagarin_deep_space_expanding_the_horizon").unwrap();
    let card = roots::remote(&mut g, "remote1", &[("offworld_office", false)])[0];
    let credits = g.runner.credits;
    let has_receipt = |g: &Game| {
        g.activity().events.iter().any(|e| {
            matches!(&e.fact, crate::Occurrence::Accessed { card: p, from, public: true, .. }
            if p.uid == card && from == "remote1")
        })
    };
    g.begin_recording();
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(
        &mut g,
        Window::RootFee {
            uid: card,
            price: 1,
        },
    );
    assert!(g.accessed_card().is_none());
    assert!(!g.piece(card).unwrap().runner_seen);
    assert!(!has_receipt(&g));
    let mut decline = restore(&g);
    decline.begin_recording();
    decline.apply(Action::Answer(false)).unwrap();
    assert!(!has_receipt(&decline));
    assert!(decline.run.is_none());
    assert_eq!(decline.runner.credits, credits);
    assert!(!decline.piece(card).unwrap().runner_seen);

    let mut paid = restore(&g);
    paid.begin_recording();
    paid.apply(Action::Answer(true)).unwrap();
    assert!(has_receipt(&paid));
    assert_eq!(paid.accessed_card(), Some(card));
    assert!(paid.piece(card).unwrap().runner_seen);
    assert_eq!(paid.runner.credits, credits - 1);
}

#[test]
fn outermost_encounter_tags_cannot_be_removed_or_spent() {
    let mut g = table();
    g.corp.identity.id = id("acme_consulting_the_truth_you_need").unwrap();
    install(&mut g, "palisade");
    run_hq(&mut g);
    pass(&mut g, Window::EncounterIce);
    let mut g = restore(&g);
    assert_eq!((g.effective_tags(), g.runner.tags), (1, 0));
    g.remove_tags_by(Runner, 1).unwrap();
    assert_eq!(g.effective_tags(), 1);
    // A newly installed outer card immediately turns off the effect.
    install(&mut g, "palisade");
    assert_eq!(g.effective_tags(), 0);
}

#[test]
fn derezzing_ice_elsewhere_weakens_breakers_only_for_this_run() {
    let mut g = table();
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("stegodon_mk_iv").unwrap();
    let uid = agenda.uid;
    g.corp.scored.push(agenda);
    let breaker = install(&mut g, "corroder");
    let base = strength(&g, breaker).unwrap();
    let ice = install(&mut g, "palisade");
    let credits = g.corp.credits;
    g.apply(Action::Run("rd".into())).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Action::Select(ice)));
    g.apply(Action::Select(ice)).unwrap();
    assert_eq!(g.corp.credits, credits + 1);
    assert_eq!(g.piece(uid).unwrap().used, Some(g.serial));
    assert!(!g.piece(ice).unwrap().rezzed);
    assert_eq!(strength(&g, breaker).unwrap(), base - 2);
    finish(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(strength(&g, breaker).unwrap(), base);
}

use super::*;
use crate::test_support::board::roots::site;

#[test]
fn priority_permits_a_lost_click_but_no_prior_action_or_pre_action_spend() {
    for print in [
        "in_the_groove",
        "by_any_means",
        "careful_planning",
        "cyber_threat",
        "early_bird",
        "fisk_investment_seminar",
        "making_an_entrance",
        "mars_for_martians",
        "paper_tripping",
        "peace_in_our_time",
        "power_to_the_people",
        "social_engineering",
        "three_steps_ahead",
    ] {
        let mut b = runner();
        let event = hand(&mut b, print);
        b.game.lose_clicks(Runner, 1).unwrap();
        assert!(offered(&b, event), "{print}");
        let mut acted = b.reopen();
        acted.kind("credit");
        ready(&mut acted, Runner);
        assert!(!offered(&acted, event), "{print}");

        b.game.phase = Phase::Response;
        b.game.spend(Runner, 1).unwrap();
        b.game.phase = Phase::Action;
        assert!(!offered(&b, event), "{print}");
        assert!(
            b.game
                .apply(Action::Play {
                    uid: event,
                    cost: cost(print)
                })
                .is_err()
        );
        assert!(has(&b.game.runner.hand, event));
        assert_eq!(b.game.runner.credits, 30);
    }
}

#[test]
fn repeated_central_runs_do_not_replace_the_missing_third_server() {
    for print in [
        "chain_reaction",
        "deep_dive",
        "apocalypse",
        "encore",
        "exploit",
        "notoriety",
        "quest_completed",
    ] {
        let mut b = runner();
        let event = hand(&mut b, print);
        // The reference makes these runs outside of basic actions.
        b.game.runner.clicks += 4;
        for server in ["rd", "hq", "rd"] {
            run(&mut b, server);
        }
        assert_eq!(b.game.this_turn.successful.servers(), ["rd", "hq", "rd"]);
        assert!(!offered(&b, event), "{print}");
        run(&mut b, "archives");
        assert!(offered(&b, event), "{print}");
    }
}

#[test]
fn success_restrictions_distinguish_any_server_centrals_and_hq() {
    for print in [
        "mining_accident",
        "white_hat",
        "credit_kiting",
        "leverage",
        "emergency_shutdown",
        "en_passant",
    ] {
        let mut b = opening();
        let pad = live(&mut b, "pad_campaign", "new");
        let target = site(&b, pad);
        start(&mut b, Runner);
        let event = hand(&mut b, print);
        assert!(!offered(&b, event), "{print}");
        run(&mut b, &target);
        assert_eq!(offered(&b, event), print == "en_passant", "{print}");
        run(&mut b, "rd");
        assert_eq!(
            offered(&b, event),
            !matches!(print, "leverage" | "emergency_shutdown"),
            "{print}"
        );
        run(&mut b, "hq");
        assert!(offered(&b, event), "{print}");
    }
}

#[test]
fn kraken_and_reprise_require_a_steal_not_just_a_success() {
    for print in ["kraken", "reprise"] {
        let mut b = runner();
        let event = hand(&mut b, print);
        run(&mut b, "rd");
        assert!(!offered(&b, event), "{print}");
        let atlas = top(&mut b, "project_atlas");
        run(&mut b, "rd");
        assert!(has(&b.game.runner.scored, atlas));
        assert!(offered(&b, event), "{print}");
    }
}

#[test]
fn runner_currents_persist_until_replaced_then_expire_on_the_corp_score() {
    for print in [
        "another_day_another_paycheck",
        "corporate_grant",
        "corporate_scandal",
        "employee_strike",
        "freedom_through_equality",
        "government_investigations",
        "hacktivist_meeting",
        "interdiction",
        "itinerant_protesters",
        "net_celebrity",
        "rumor_mill",
        "scrubbed",
        "system_outage",
        "system_seizure",
        "traffic_jam",
        "unscheduled_maintenance",
    ] {
        let mut b = opening();
        let atlas = agenda(&mut b, "project_atlas", "new");
        start(&mut b, Runner);
        let first = hand(&mut b, print);
        let next = hand(&mut b, print);
        play(&mut b, first);
        ready(&mut b, Runner);
        assert_eq!(
            b.game.current(Runner).map(|p| p.uid),
            Some(first),
            "{print}"
        );
        play(&mut b, next);
        ready(&mut b, Runner);
        assert!(has(&b.game.runner.discard, first));
        assert_eq!(b.game.current(Runner).map(|p| p.uid), Some(next), "{print}");
        end_runner(&mut b);
        until(&mut b, |b| b.game.actions().contains(&Action::Score(atlas)));
        exact(&mut b, Action::Score(atlas));
        assert_eq!(b.game.corp.points, 2, "{print}");
        assert!(has(&b.game.runner.discard, next));
        assert!(b.game.current(Runner).is_none());
    }
}

#[test]
fn comet_and_planned_assault_both_exclude_priority_events() {
    for comet in [false, true] {
        let mut b = opening();
        b.game.runner.deck.clear();
        if comet {
            install(&mut b, "comet", "");
        }
        start(&mut b, Runner);
        let put = if comet { hand } else { top };
        let bird = put(&mut b, "early_bird");
        let legal = put(&mut b, "legwork");
        let source = hand(
            &mut b,
            if comet {
                "sure_gamble"
            } else {
                "planned_assault"
            },
        );
        play(&mut b, source);
        let key = b.game.uid(legal);
        let blocked = b.game.uid(bird);
        until(&mut b, |b| {
            let menu = b.offers();
            assert!(menu.iter().all(|a| a["card"] != blocked));
            menu.iter().any(|a| a["card"] == key)
        });
        choose(&mut b, legal);
        ready(&mut b, Runner);
        assert!(has(&b.game.runner.discard, legal));
        assert!(has(
            if comet {
                &b.game.runner.hand
            } else {
                &b.game.runner.deck
            },
            bird
        ));
    }
}

// Trigger the actual granted-play instruction, leaving the clicks for
// the additional cost. No action-click debit or discount is simulated.
fn grant(b: &mut Board, source: Uid) {
    use trace7_cards::{Effect, selection::RunnerPile};
    b.game.begin_recording();
    b.game
        .effects(
            Runner,
            source,
            &[Effect::RunnerPile(RunnerPile::ExtraEvent)],
        )
        .unwrap();
    b.game.resolve_forced().unwrap();
    b.present();
}

#[test]
fn granted_double_and_quad_events_still_charge_their_additional_clicks() {
    for print in [
        "lie_low",
        "maintenance_access",
        "scrounge",
        "brute_force_hack",
        "diversion_of_funds",
        "drive_by",
        "emergent_creativity",
        "eureka",
        "executive_wiretaps",
        "frame_job",
        "game_day",
        "hostage",
        "insight",
        "lawyer_up",
        "lucky_find",
        "planned_assault",
        "power_nap",
        "queens_gambit",
        "running_interference",
        "singularity",
        "syn_attack",
        "day_job",
    ] {
        let mut b = runner();
        let source = b.game.runner.identity.uid;
        let card = hand(&mut b, print);
        let extra = if print == "day_job" { 3 } else { 1 };
        b.game.runner.clicks = extra - 1;
        let mut short = b.reopen();
        grant(&mut short, source);
        assert!(
            !short.game.actions().contains(&Action::Select(card)),
            "{print}"
        );
        assert!(has(&short.game.runner.hand, card));
        assert_eq!(short.game.runner.credits, 30);
        b.game.runner.clicks = extra;
        assert!(!offered(&b, card), "{print}");
        grant(&mut b, source);
        exact(&mut b, Action::Select(card));
        // The grant pays extra clicks before the X decision. Keep the event
        // in its original pile through that choice, as in a direct play.
        if crate::definition(id(print).unwrap()).is_some_and(|d| d.variable_play_cost()) {
            assert!(has(&b.game.runner.hand, card), "{print}");
            assert_eq!(b.game.runner.clicks, 0, "{print}");
            assert_eq!(b.game.runner.credits, 30, "{print}");
            let price = Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(1));
            exact(&mut b, price);
            assert_eq!(b.game.runner.credits, 29, "{print}");
        }
        assert!(!has(&b.game.runner.hand, card), "{print}");
        assert_eq!(b.game.runner.clicks, 0, "{print}");
        if print == "day_job" {
            assert_eq!(b.game.runner.credits, 30 - cost(print) + 10);
        }
    }
}

#[test]
fn matching_install_costs_leave_the_decoy_and_discount_only_the_selected_replacement() {
    for (print, wrong, target) in [
        ("isolation", "corroder", "daily_casts"),
        ("sell_out", "corroder", "daily_casts"),
        ("spec_work", "daily_casts", "corroder"),
        ("scavenge", "daily_casts", "corroder"),
        ("the_price_of_freedom", "daily_casts", "kati_jones"),
        ("trade_in", "corroder", "akamatsu_mem_chip"),
        ("rejig", "daily_casts", "corroder"),
    ] {
        let mut b = runner();
        let event = hand(&mut b, print);
        let decoy = install(&mut b, wrong, "");
        ready(&mut b, Runner);
        assert!(!offered(&b, event), "{print}");
        assert!(
            b.game
                .apply(Action::Play {
                    uid: event,
                    cost: cost(print)
                })
                .is_err()
        );
        assert!(has(&b.game.runner.hand, event));
        let actual = install(&mut b, target, "");
        ready(&mut b, Runner);
        let next = hand(&mut b, "yog_0");
        assert!(offered(&b, event), "{print}");
        play(&mut b, event);
        b.finish_script(
            print,
            &[],
            &[Card(next), Card(actual), Mode("decline"), Branch(false)],
        );
        assert!(installed(&b, decoy), "{print}");
        assert!(
            has(
                if print == "rejig" {
                    &b.game.runner.hand
                } else {
                    &b.game.runner.discard
                },
                actual
            ),
            "{print}"
        );
        if matches!(print, "rejig" | "scavenge") {
            assert!(installed(&b, next));
            assert_eq!(
                b.game.runner.credits,
                30 - cost(print) - cost("yog_0") + cost(target)
            );
        }
    }
}

#[test]
fn price_of_freedom_collects_a_connection_before_registering_the_event() {
    let mut b = runner();
    let target = install(&mut b, "kati_jones", "");
    install(&mut b, "aesops_pawnshop", "");
    let card = hand(&mut b, "the_price_of_freedom");
    ready(&mut b, Runner);
    play(&mut b, card);
    assert!(!b.game.runner_state.this_turn.event_played);
    assert!(b.game.advancement_blocked.is_none());
    choose(&mut b, target);
    ready(&mut b, Runner);
    assert!(has(&b.game.runner.discard, target));
    assert!(has(&b.game.runner.removed, card));
    assert_eq!(b.game.advancement_blocked, Some(b.game.serial + 1));
}

#[test]
fn redirected_success_pays_only_the_effects_allowed_at_the_destination() {
    for (print, from, to) in [
        ("watch_the_world_burn", "new", "rd"),
        ("because_i_can", "new", "rd"),
        ("hot_pursuit", "hq", "rd"),
        ("data_breach", "rd", "hq"),
        ("mobius", "rd", "hq"),
    ] {
        let mut b = opening();
        let corp = identity(&mut b, "aginfusion_new_miracles_for_a_new_world");
        let wall = install(&mut b, "ice_wall", from);
        let mut target = if to == "rd" {
            top(&mut b, "global_food_initiative")
        } else {
            hand(&mut b, "global_food_initiative")
        };
        let burn = print == "watch_the_world_burn";
        if burn {
            target = top(&mut b, "hedge_fund");
        }
        start(&mut b, Runner);
        let card = hand(&mut b, print);
        play(&mut b, card);
        b.finish_script(
            print,
            &[Card(corp), Site(to)],
            &[Branch(true), Access("leave")],
        );
        assert!(has(&b.game.corp.discard, wall));
        if burn {
            // This terminal event ends the turn, clearing per-turn flags.
            // The successful central access must still precede the Corp draw.
            assert_eq!(b.accesses, [to]);
            assert!(b.game.activity().events.iter().any(|e| matches!(
                e.fact,
                crate::Occurrence::RunEnded {
                    successful: true,
                    ..
                }
            )));
            assert_eq!(b.game.active, Corp);
        } else {
            assert_eq!(b.game.this_turn.successful.servers(), [to], "{print}");
            assert_eq!(b.game.this_turn.ran.len(), 1, "{print}");
        }
        assert_eq!(b.game.runner.tags, 0, "{print}");
        assert_eq!(b.game.runner.credits, 30 - cost(print), "{print}");
        assert!(
            has(
                if burn {
                    &b.game.corp.hand
                } else {
                    &b.game.runner.scored
                },
                target
            ),
            "{print}"
        );
    }
}

#[test]
fn watch_the_world_burn_keeps_removing_matching_copies_after_rebirth() {
    let mut b = opening();
    let first = live(&mut b, "pad_campaign", "new");
    start(&mut b, Runner);
    let burn = hand(&mut b, "watch_the_world_burn");
    event(&mut b, burn, &[]);
    assert!(has(&b.game.corp.removed, first));
    assert_eq!(b.game.runner.clicks, 0);
    assert_eq!(b.game.active, Corp);
    ready(&mut b, Runner);
    let rebirth = hand(&mut b, "rebirth");
    play(&mut b, rebirth);
    let gabriel = id("gabriel_santiago_consummate_professional").unwrap();
    exact(&mut b, Action::Name(gabriel));
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.identity.id, gabriel);
    let second = top(&mut b, "pad_campaign");
    run(&mut b, "rd");
    assert!(has(&b.game.corp.removed, second));
}

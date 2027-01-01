use super::*;
use trace7_cards::Target;

fn play(g: &mut Game, name: &str) {
    g.runner.hand[0].id = id(name).unwrap();
    let uid = g.runner.hand[0].uid;
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid:u,..}|Action::Install{uid:u,..} if *u==uid))
        .unwrap();
    g.apply(a).unwrap();
}

fn next_action(g: &mut Game) {
    for _ in 0..8 {
        if g.phase == Phase::Action {
            return;
        }
        g.apply(Continue).unwrap();
    }
    panic!("Expected next action");
}

#[test]
fn window_of_opportunity_cannot_rez_the_same_copy_reinstalled_by_scatter_field() {
    let mut g = table();
    g.corp.credits = 20;
    let old = install(&mut g, "ice_wall");
    install(&mut g, "mitra_aman");
    g.corp.hand[0].id = id("scatter_field").unwrap();
    let field = g.corp.hand[0].uid;
    play(&mut g, "window_of_opportunity");
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    g.apply(Action::Select(old)).unwrap();
    assert!(!g.piece(old).unwrap().rezzed);
    assert_eq!(active(&g).unwrap().restore_ice, Some(old));
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    g.apply(Action::Select(field)).unwrap();
    assert!(g.corp.hand.iter().any(|p| p.uid == old));
    for mut branch in [restore(&g), g] {
        assert_eq!(active(&branch).unwrap().ice, Some(field));
        assert_eq!(active(&branch).unwrap().restore_ice, None);
        branch.apply(Continue).unwrap();
        let rez = branch
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == field))
            .unwrap();
        branch.apply(rez).unwrap();
        pass(&mut branch, Window::Install);
        branch.apply(Action::Select(old)).unwrap();
        branch
            .apply(Action::Install {
                uid: old,
                server: Some("rd".into()),
                cost: 0,
            })
            .unwrap();
        assert_eq!(branch.server("rd").unwrap().ice[0].uid, old);
        assert!(!branch.piece(old).unwrap().rezzed);
        // No free rez of the new installation when the last row ends the run.
        assert!(branch.run.is_none());
        assert!(branch.prompt.is_none());
    }
}

#[test]
fn bribery_cannot_tax_a_new_installation_or_the_next_unrezzed_ice() {
    let mut g = table();
    g.corp.credits = 20;
    let inner = install(&mut g, "ice_wall");
    let outer = install(&mut g, "palisade");
    for uid in [inner, outer] {
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    let pool = g.runner.credits;
    play(&mut g, "bribery");
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(3),
    ))
    .unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    pass(&mut g, Window::ApproachIce);
    let surcharge = |g: &Game, uid| {
        let p = g.piece(uid).unwrap();
        g.discounted_rez_cost(p, 0).unwrap() - p.id.card().cost.unwrap()
    };
    assert_eq!(surcharge(&g, outer), 3);
    g.return_to_hand(outer).unwrap();
    g.settle().unwrap();
    g.install_corp(outer, "rd".into(), 0).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(surcharge(&g, outer), 0);
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(inner));
    assert_eq!(surcharge(&g, inner), 0);
    assert_eq!(g.runner.credits, pool - 3);
}

#[test]
fn bravado_counts_the_pass_but_en_passant_requires_the_passed_installation() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    play(&mut g, "bravado");
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    pass(&mut g, Window::Movement);
    let balance = g.runner.credits;
    g.return_to_hand(ice).unwrap();
    assert!(active(&g).unwrap().has_passed_ice(ice));
    g.install_corp(ice, "rd".into(), 0).unwrap();
    g.settle().unwrap();
    assert!(!active(&g).unwrap().has_passed_ice(ice));
    for repass in [false, true] {
        let mut branch = restore(&g);
        if repass {
            reroute::redirect_outside(&mut branch, "rd").unwrap();
            branch.settle().unwrap();
        }
        pass(&mut branch, Window::Access);
        branch.apply(Encounter(Choice::Leave)).unwrap();
        assert!(branch.run.is_none());
        assert_eq!(branch.runner.credits, balance + if repass { 8 } else { 7 });
        assert_eq!(
            branch.runner_state.this_turn.last_passed.contains(&ice),
            repass
        );
        next_action(&mut branch);
        play(&mut branch, "en_passant");
        assert_eq!(branch.actions().contains(&Action::Select(ice)), repass);
        if repass {
            branch.apply(Action::Select(ice)).unwrap();
        }
        assert_eq!(branch.corp.discard.iter().any(|p| p.uid == ice), repass);
    }
}

#[test]
fn follow_up_run_success_checks_the_actual_destination_on_both_runs() {
    for event in ["mobius", "data_breach"] {
        let mut g = table();
        play(&mut g, event);
        let before = g.runner.credits;
        let mut redirected = restore(&g);
        reroute::redirect_inside(&mut redirected, "hq").unwrap();
        pass(&mut redirected, Window::Access);
        redirected.apply(Encounter(Choice::Leave)).unwrap();
        assert!(redirected.run.is_none() && redirected.prompt.is_none());
        assert_eq!(redirected.this_turn.successful.servers(), ["hq"]);
        assert_eq!(redirected.runner.credits, before);

        pass(&mut g, Window::Access);
        g.apply(Encounter(Choice::Leave)).unwrap();
        let mut declined = restore(&g);
        declined.apply(Action::Answer(false)).unwrap();
        assert_eq!(declined.this_turn.ran.servers(), ["rd"]);
        assert!(declined.run.is_none());

        let mut second = restore(&g);
        second.apply(Action::Answer(true)).unwrap();
        for redirect in [true, false] {
            let mut second = restore(&second);
            if redirect {
                reroute::redirect_inside(&mut second, "hq").unwrap();
            }
            pass(&mut second, Window::Access);
            let bonus = if event == "mobius" && !redirect { 4 } else { 0 };
            assert_eq!(second.runner.credits, before + bonus);
            second.apply(Encounter(Choice::Leave)).unwrap();
            assert!(second.run.is_none() && second.prompt.is_none());
            assert_eq!(second.this_turn.ran.servers(), ["rd", "rd"]);
            assert_eq!(second.runner.credits, before + bonus);
        }
    }
}

#[test]
fn follow_up_run_requotes_an_unaffordable_toll_or_vanished_site_before_consent() {
    let mut g = table();
    let toll = install(&mut g, "cold_site_server");
    let mut root = g.server_mut("hq").unwrap().root.pop().unwrap();
    root.power = 1;
    g.servers.push(crate::Server {
        id: "remote1".into(),
        root: vec![root],
        ice: vec![],
    });
    play(&mut g, "trick_shot");
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.actions().contains(&Action::Answer(true)));
    for vanished in [true, false] {
        let mut next = restore(&g);
        if vanished {
            next.servers.retain(|s| s.id != "remote1");
        } else {
            next.piece_mut(toll).unwrap().power = 4;
        }
        let mut next = restore(&next);
        assert_eq!(next.actions(), [Action::Answer(false)]);
        assert!(next.apply(Action::Answer(true)).is_err());
        next.apply(Action::Answer(false)).unwrap();
        assert_eq!(next.this_turn.ran.servers(), ["rd"]);
        assert!(next.run.is_none());
    }
}

#[test]
fn trash_after_selecting_the_last_row_preserves_the_open_encounter_window() {
    let mut g = table();
    let ice = install(&mut g, "enigma");
    let breaker = install(&mut g, "black_orchestra");
    let wheel = install(&mut g, "the_turning_wheel");
    g.piece_mut(wheel).unwrap().power = 2;
    play(&mut g, "spooned");
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    pass(&mut g, Window::EncounterIce);
    let boost = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Pump { uid, .. }) if *uid == breaker))
        .unwrap();
    g.apply(boost).unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == ice));
    assert_eq!(g.phase_name(), "encounter-ice");
    assert_eq!(active(&g).unwrap().phase, Window::Displaced);
    let mut g = restore(&g);
    g.apply(Action::Ability {
        uid: wheel,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.piece(wheel).unwrap().power, 0);
    let mut g = restore(&g);
    g.apply(Action::Runner(crate::runner::Choice::Assign(Some(
        "rd".into(),
    ))))
    .unwrap();
    assert_eq!(active(&g).unwrap().run_effects().central_access, [0, 1]);
    assert_eq!(g.piece(wheel).unwrap().power, 0);
    pass(&mut g, Window::Movement);
}

#[test]
fn redirect_enters_hq_inside_existing_ice_and_uses_the_destination_toll() {
    let mut g = table();
    install(&mut g, "tithe");
    let toll = install(&mut g, "manegarm_skunkworks");
    play(&mut g, "maintenance_access");
    assert_eq!(active(&g).unwrap().server, "archives");
    pass(&mut g, Window::ApproachCost);
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().focus, Some(toll));
    assert_eq!(active(&g).unwrap().server, "hq");
    assert_eq!(passed_count(&g), 0);
    g.apply(Encounter(Choice::Pay(5))).unwrap();
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
    assert_eq!(active(&g).unwrap().breach.total, 2); // HQ plus the rezzed root
}

#[test]
fn redirected_access_uses_stealth_and_bonus_is_consumed_only_on_acceptance() {
    let mut g = table();
    g.runner.identity.id = id("mercury_chrome_libertador").unwrap();
    let baker = install(&mut g, "baker");
    let battery = install(&mut g, "penumbral_toolkit");
    g.piece_mut(battery).unwrap().credits = 4;
    g.apply(Action::Ability {
        uid: baker,
        index: 0,
    })
    .unwrap();
    pass(&mut g, Window::Redirect);
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Redirect(Target::Rd))).unwrap();
    assert_eq!(g.piece(battery).unwrap().credits, 3);
    assert_eq!(g.prompt.as_ref().unwrap().source, g.runner.identity.uid);
    assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
    let runner = g.observe(Runner, &g.actions()).unwrap();
    for offer in runner.offers {
        assert_eq!(
            offer.interaction,
            Some(crate::observation::Interaction::AccessCount)
        );
        assert_eq!(offer.amount, offer.answer.map(i64::from));
    }
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_ne!(decline.runner.identity.used, Some(g.serial));
    assert_eq!(remaining(&decline), 0);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(active(&g).unwrap().breach.total, 2);
    assert_eq!(g.runner.identity.used, Some(g.serial));
    assert!(!access_visible(&g, Corp));
}

#[test]
fn paid_routes_wait_for_the_observer_on_the_original_server() {
    use crate::runner::{Choice::Mode, Mode::Draw};
    for switching in [false, true] {
        for smart in [false, true] {
            for record in [false, true] {
                let mut g = table();
                let source = install(&mut g, if switching { "baker" } else { "mu_safecracker" });
                let battery = install(&mut g, "penumbral_toolkit");
                install(&mut g, "net_mercur");
                g.piece_mut(battery).unwrap().credits = 3;
                if record {
                    g.begin_recording();
                }
                let (window, original, action, decline) = if switching {
                    g.apply(Action::Ability {
                        uid: source,
                        index: 0,
                    })
                    .unwrap();
                    (
                        Window::Redirect,
                        "archives",
                        Encounter(Choice::Redirect(Target::Rd)),
                        Encounter(Choice::Redirect(Target::Archives)),
                    )
                } else {
                    g.apply(Action::Run("hq".into())).unwrap();
                    (
                        Window::AccessCost,
                        "hq",
                        Action::Answer(true),
                        Action::Answer(false),
                    )
                };
                pass(&mut g, window);
                configure(&mut g, [!smart; 2]);
                let mut declined = restore(&g);
                declined.apply(decline).unwrap();
                assert_eq!(declined.piece(battery).unwrap().credits, 3);
                assert_eq!(declined.this_turn.successful.servers(), [original]);
                let grip = g.runner.hand.len();
                let pool = g.runner.credits;
                g.apply(action).unwrap();
                assert!(g.actions().contains(&Action::Runner(Mode(Draw))));
                let run = active(&g).unwrap();
                assert_eq!((run.server.as_str(), run.phase), (original, window));
                assert_eq!(run.run_effects().central_access, [0, 0]);
                assert_eq!(g.piece(battery).unwrap().credits, 2);
                // An old continuation can neither redirect nor add access
                // to a later run on the identical server.
                let mut expired = restore(&g);
                let paid = expired
                    .queue
                    .iter()
                    .find_map(|task| match task {
                        crate::effects::Task::Breach(paid) => Some(*paid),
                        _ => None,
                    })
                    .unwrap();
                let later = expired.open_attack().unwrap();
                current(&mut expired).unwrap().owner = later;
                paid.resume(&mut expired).unwrap();
                let run = active(&expired).unwrap();
                assert_eq!((run.server.as_str(), run.phase), (original, window));
                assert_eq!(run.run_effects().central_access, [0, 0]);
                for mut after in [g.clone(), restore(&g)] {
                    after.apply(Action::Runner(Mode(Draw))).unwrap();
                    assert_eq!(after.runner.hand.len(), grip + 1);
                    assert_eq!(after.runner.credits, pool);
                    assert_eq!(after.piece(battery).unwrap().credits, 2);
                    assert_eq!(
                        after.this_turn.successful.servers(),
                        [if switching { "rd" } else { "hq" }]
                    );
                    assert_eq!(
                        active(&after).unwrap().breach.total,
                        if switching { 1 } else { 2 }
                    );
                }
            }
        }
    }
}

#[test]
fn the_entire_initiation_price_precedes_observers_and_the_run() {
    use crate::runner::Choice as Pick;
    for event in [false, true] {
        let mut g = table();
        g.bad_pub = 3;
        let cold = install(&mut g, "cold_site_server");
        g.piece_mut(cold).unwrap().power = 1;
        install(&mut g, "dadiana_chacon");
        install(&mut g, "titanium_ribs");
        if event {
            g.runner.credits = 3;
            play(&mut g, "dirty_laundry");
            g.apply(Action::Runner(Pick::Run("hq".into()))).unwrap();
            let mut refused = restore(&g);
            refused.apply(Action::Runner(Pick::Confirm(false))).unwrap();
            assert_eq!((refused.runner.credits, refused.runner.clicks), (1, 3));
            assert!(refused.run.is_none() && refused.this_turn.ran.is_empty());
            g.apply(Action::Runner(Pick::Confirm(true))).unwrap();
        } else {
            g.runner.credits = 1;
            g.apply(Action::Run("hq".into())).unwrap();
        }
        assert!(g.run.is_none() && g.this_turn.ran.is_empty());
        assert_eq!((g.runner.credits, g.runner.clicks), (0, 2));
        assert!(g.has_run_continuation());
        let grip = g.runner.hand.len();
        let losses: Vec<_> = g.runner.hand.iter().take(3).map(|p| p.uid).collect();
        for mut after in [g.clone(), restore(&g)] {
            // Even a changed position at the end of payment belongs to
            // the chosen site. No toll or bad-publicity credit is reused.
            install(&mut after, "ice_wall");
            for &card in &losses {
                after.apply(Action::Select(card)).unwrap();
            }
            assert_eq!(after.this_turn.ran.servers(), ["hq"]);
            let run = active(&after).unwrap();
            assert_eq!((run.position, run.credits), (1, 3));
            assert_eq!(after.runner.hand.len(), grip - 3);
            assert_eq!((after.runner.credits, after.runner.clicks), (0, 2));
            assert!(!after.has_run_continuation());
        }
    }
}

#[test]
fn approach_observers_finish_before_the_next_toll_or_the_end_run_interrupt() {
    let mut g = table();
    g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
    let grid = install(&mut g, "shackleton_grid");
    let runner = install(&mut g, "manegarm_skunkworks");
    let corp = install(&mut g, "anoetic_void");
    let shield = install(&mut g, "lucky_charm");
    g.this_turn.successful.push("hq".into());
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachOrder);
    g.runner.credits = 0;
    current(&mut g).unwrap().credits = 5;
    let picks = [runner, corp].map(|uid| Encounter(Choice::Order(uid)));
    g.apply_order(&picks, TriggerPlan::Order).unwrap();
    g.apply(Encounter(Choice::Pay(5))).unwrap();
    assert_eq!(g.prompt.unwrap().source, grid);
    let run = active(&g).unwrap();
    assert_eq!(run.credits, 0);
    assert!(run.pending.iter().any(|t| t.uid == corp));
    assert!(g.has_run_continuation());

    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(active(&g).unwrap().focus, Some(corp));
    assert!(!g.requires_schedule_reader());
    let credits = g.corp.credits;
    let hq = g.corp.hand.len();
    let first = g.corp.hand[0].uid;
    let second = g.corp.hand[1].uid;
    g.apply(Action::Answer(true)).unwrap();
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.corp.identity.power, 0);
    g.apply(Action::Select(second)).unwrap();
    assert_eq!(g.prompt.unwrap().source, shield);
    assert_eq!(g.corp.identity.power, 1);
    assert_eq!((g.corp.credits, g.corp.hand.len()), (credits - 2, hq - 2));
    for prevent in [true, false] {
        let mut after = restore(&g);
        after.apply(Action::Answer(prevent)).unwrap();
        assert_eq!(after.run.is_some(), prevent);
        assert_eq!(
            after.runner.removed.iter().any(|p| p.uid == shield),
            prevent
        );
        assert_eq!(after.corp.identity.power, 1);
        assert_eq!(
            (after.corp.credits, after.corp.hand.len()),
            (credits - 2, hq - 2)
        );
        assert!(!after.has_run_continuation());
    }
}

#[test]
fn rigged_results_keeps_its_selected_installation_through_the_run_toll() {
    use crate::runner::Choice::{Amount, Confirm};
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    install(&mut g, "ruhr_valley");
    play(&mut g, "rigged_results");
    let credits = g.runner.credits;
    g.apply(Action::Runner(Amount(1))).unwrap();
    g.apply(Action::Runner(Amount(0))).unwrap();
    g.apply(Action::Select(ice)).unwrap();
    assert!(g.run.is_none());
    let clicks = g.runner.clicks;
    let mut refused = restore(&g);
    refused.apply(Action::Runner(Confirm(false))).unwrap();
    assert!(refused.run.is_none());
    assert_eq!(
        (refused.runner.credits, refused.runner.clicks),
        (credits - 1, clicks)
    );
    assert!(g.has_run_continuation());
    assert!(!refused.has_run_continuation());

    for reinstall in [false, true] {
        let mut paid = restore(&g);
        if reinstall {
            let mut copy = paid.take(ice).unwrap();
            paid.rotate(&mut copy);
            paid.server_mut("hq").unwrap().ice.push(copy);
        }
        paid.apply(Action::Runner(Confirm(true))).unwrap();
        assert_eq!(
            (paid.runner.credits, paid.runner.clicks),
            (credits - 1, clicks - 1)
        );
        let mut after = restore(&paid);
        assert!(!after.has_run_continuation());
        if reinstall {
            pass(&mut after, Window::EncounterIce);
            assert!(active(&after).unwrap().bypassed.is_none());
        } else {
            pass(&mut after, Window::Movement);
            assert_eq!(active(&after).unwrap().bypassed, Some(ice));
        }
        assert_eq!(active(&after).unwrap().bypass_once, None);
    }
}

#[test]
fn smart_breach_only_requests_order_when_both_access_bonuses_are_available() {
    for (hosting, credits) in [(false, 1), (true, 0), (true, 1)] {
        let mut g = table();
        g.manual_windows = [false; 2];
        g.runner.identity.id = id("mercury_chrome_libertador").unwrap();
        let identity = g.runner.identity.uid;
        let program = install(&mut g, "cupellation");
        if hosting {
            let mut child = g.corp.deck.pop().unwrap();
            child.host = Some(program);
            g.hosted.push(child);
        }
        g.runner.credits = credits;
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Breach);
        let mut g = restore(&g);
        if hosting && credits > 0 {
            let order = |uid| Action::Runner(crate::runner::Choice::Order(uid));
            assert_eq!(g.actions(), [order(identity), order(program)]);
            continue;
        }
        assert_eq!(g.prompt.unwrap().source, identity);
        assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(active(&g).unwrap().breach.total, 2);
        assert_eq!(g.runner.credits, credits);
        assert!(g.rig.iter().any(|p| p.uid == program));
    }
}

#[test]
fn breach_payment_waits_for_the_hosts_trash_observer_before_granting_access() {
    use crate::{Occurrence, PaymentReason};
    let mut g = table();
    g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
    install(&mut g, "the_class_act");
    // Reaver observes trashing an installed card. Cupellation has no
    // [trash] trigger cost, so Geist must not grant a second draw.
    install(&mut g, "reaver");
    let grip = g.runner.hand.len();
    let host = install(&mut g, "cupellation");
    let bank = install(&mut g, "penumbral_toolkit");
    g.piece_mut(bank).unwrap().credits = 2;
    g.runner.credits = 0;
    let mut child = g.corp.deck.pop().unwrap();
    let hosted = child.uid;
    child.host = Some(host);
    g.hosted.push(child);
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Breach);
    assert_eq!(g.prompt.unwrap().source, host);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
    let heap = |g: &Game| g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>();
    assert_eq!(heap(&g), [host]);
    assert_eq!(g.piece(bank).unwrap().credits, 1);
    assert_eq!(g.corp.discard.last().unwrap().uid, hosted);
    let events = &g.activity().events;
    let paid = events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Credits(t) if matches!(t.purpose, Some(PaymentReason::ExtraAccess { .. }))))
        .unwrap()
        .id;
    assert!(
        !events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::ExtraAccess(_)))
    );
    let mut resumed = restore(&g);
    resumed.begin_recording();
    resumed
        .apply(Action::Select(resumed.runner.deck[0].uid))
        .unwrap();
    let grants = resumed
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, Occurrence::ExtraAccess(2)))
        .collect::<Vec<_>>();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].parent, Some(paid));
    assert_eq!(grants[0].origin.cause.source().unwrap().uid, host);
    assert_eq!(active(&resumed).unwrap().breach.total, 3);
    assert_eq!(heap(&resumed), [host]);
    assert_eq!(resumed.piece(bank).unwrap().credits, 1);
    assert_eq!(resumed.runner.hand.len(), grip + 1);
    assert_eq!(resumed.runner.credits, 0);
}

#[test]
fn a_breach_continuation_never_targets_a_later_run_on_the_same_server() {
    for recording in [false, true] {
        let mut g = table();
        if recording {
            g.begin_recording();
        }
        g.apply(Action::Run("hq".into())).unwrap();
        g.queue
            .push(crate::effects::Task::finish_breach(&g).unwrap());
        g.queue
            .push(breach::BreachStep::Settle.task(&g, None).unwrap());
        g.queue
            .push(breach::BreachStep::ExtraAccess(2).task(&g, None).unwrap());
        g.queue
            .push(crate::effects::Task::begin_breach(&g).unwrap());
        let mut g = restore(&g);
        // Simulate an interruption replacing the old run before the
        // saved continuations can execute.
        g.run = None;
        if recording {
            g.begin_recording();
        }
        start(&mut g, "hq", None, trace7_cards::Run::ANY).unwrap();
        current(&mut g).unwrap().phase = Window::Success;
        let before = (active(&g).unwrap().phase, remaining(&g));
        for _ in 0..4 {
            let Some(crate::effects::Task::Breach(step)) = g.queue.pop() else {
                panic!("missing saved breach instruction");
            };
            step.resume(&mut g).unwrap();
        }
        assert_eq!((active(&g).unwrap().phase, remaining(&g)), before);
    }
}

#[test]
fn an_optional_identity_access_shares_the_breach_window_with_a_paid_bonus() {
    let mut g = table();
    g.runner.identity.id = id("mercury_chrome_libertador").unwrap();
    let identity = g.runner.identity.uid;
    let program = install(&mut g, "cupellation");
    let mut child = g.corp.deck.pop().unwrap();
    child.host = Some(program);
    g.hosted.push(child);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Breach);
    let order = |id| Action::Runner(crate::runner::Choice::Order(id));
    assert_eq!(g.actions(), [order(identity), order(program)]);
    let credits = g.runner.credits;
    for (first, second) in [(identity, program), (program, identity)] {
        let mut fork = restore(&g);
        fork.apply(order(first)).unwrap();
        for source in [first, second] {
            assert_eq!(fork.prompt.unwrap().source, source);
            fork = restore(&fork);
            fork.apply(Action::Answer(true)).unwrap();
        }
        assert_eq!(fork.runner.identity.used, Some(g.serial));
        assert_eq!(fork.runner.credits, credits - 1);
        assert!(fork.runner.discard.iter().any(|p| p.uid == program));
        assert_eq!(active(&fork).unwrap().breach.total, 4);
    }
}

#[test]
fn a_shard_breach_keeps_the_attack_and_restores_the_attacked_server() {
    let mut g = table();
    let shard = install(&mut g, "hades_shard");
    let mut root = g.corp.deck.pop().unwrap();
    root.id = id("prisec").unwrap();
    g.server_mut("archives").unwrap().root.push(root);
    g.corp.discard = g.corp.deck.drain(..2).collect();
    let first = g.corp.discard[0].uid;
    let second = g.corp.discard[1].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::ApproachServer);
    g.apply(Action::Ability {
        uid: shard,
        index: 0,
    })
    .unwrap();

    let mut g = restore(&g);
    let pick = |uid| Encounter(Choice::Archives(uid));
    assert_eq!(g.actions(), [pick(first), pick(second)]);
    assert_eq!(g.active_run().unwrap().server, "rd");
    let observation = g.observe(Runner, &g.actions()).unwrap();
    assert_eq!(observation.run.unwrap().server, "rd");
    for side in [Corp, Runner] {
        let view = crate::view::view(&g, side, &[]);
        assert_eq!(view["run"]["server"], "rd");
        assert_eq!(view["run"]["phase"], "breach");
        assert_eq!(view["run"]["traversal"]["reached"], false);
    }
    g.apply(pick(first)).unwrap();
    assert_eq!(g.access_position(first).0, "archives");
    g.apply(Encounter(Choice::Leave)).unwrap();
    if g.accessed_card().is_none() {
        g.apply(pick(second)).unwrap();
    }
    assert_eq!(g.accessed_card(), Some(second));
    g.apply(Encounter(Choice::Leave)).unwrap();
    let run = active(&g).unwrap();
    assert_eq!(run.attacked_server(), Some("rd"));
    assert_eq!(run.phase, Window::ApproachServer);
    assert!(g.runner.discard.iter().any(|p| p.uid == shard));
}

fn marked_bravado(source: &str) -> (Game, Uid, Uid) {
    let mut g = table();
    let installed = install(&mut g, source);
    g.runner_state.this_turn.mark = Some("rd".into());
    install(&mut g, "tithe");
    let mut ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
    ice.rezzed = false;
    g.server_mut("rd").unwrap().ice.push(ice);
    let event = g.runner.hand[0].uid;
    play(&mut g, "bravado");
    g.apply(Action::Runner(crate::runner::Choice::Run("rd".into())))
        .unwrap();
    pass(&mut g, Window::Access);
    (g, installed, event)
}

#[test]
fn smart_combines_fixed_run_end_income_but_manual_can_order_either_payout_first() {
    for (card, gain, power) in [("info_bounty", 2, 0), ("the_turning_wheel", 0, 1)] {
        let (mut g, reward, event) = marked_bravado(card);
        let mut smart = restore(&g);
        smart.manual_windows[Runner as usize] = false;
        let credits = g.runner.credits;
        smart.apply(Encounter(Choice::Leave)).unwrap();
        assert!(smart.run.is_none());
        assert_eq!(smart.runner.credits, credits + gain + 7);

        assert_eq!(smart.piece(reward).unwrap().power, power);
        g.apply(Encounter(Choice::Leave)).unwrap();
        let order = |id| Encounter(Choice::Order(id));
        assert_eq!(g.actions(), [order(reward), order(event)]);
        assert_eq!(g.runner.credits, credits);
        for first in [reward, event] {
            let mut manual = restore(&g);
            manual.apply(order(first)).unwrap();
            assert!(manual.run.is_none());
            assert_eq!(manual.piece(reward).unwrap().power, power);
            assert_eq!(manual.runner.credits, smart.runner.credits);
            assert_eq!(manual.legal_actions(), smart.legal_actions());
        }
    }
}

#[test]
fn a_suspended_run_end_payout_cannot_be_replayed_by_copying_its_occurrence() {
    let (mut g, hardware, event) = marked_bravado("virtuoso");
    let before = g.runner.credits;
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.apply(Encounter(Choice::Order(hardware))).unwrap();
    let mut invalid = restore(&g);
    let parent = current(&mut invalid)
        .unwrap()
        .suspended
        .as_deref_mut()
        .unwrap();
    let [payout] = parent.pending.as_slice() else {
        panic!("only the run payment should be waiting");
    };
    assert_eq!(payout.uid, event);
    let duplicate = *payout;
    parent.pending.push(duplicate);
    assert_eq!(
        invalid.bind("production-rules", ["starter"; 2]),
        Err("Invalid trigger identity")
    );

    // Older singletons can lack a binding. The original caller still
    // receives exactly one payout when the borrowed access ends.
    for unbound in [false, true] {
        let mut branch = restore(&g);
        if unbound {
            let parent = current(&mut branch)
                .unwrap()
                .suspended
                .as_deref_mut()
                .unwrap();
            parent.pending[0].binding = Default::default();
        }
        let mut resumed = restore(&branch);
        assert_eq!(resumed.runner.credits, before);
        resumed.apply(Encounter(Choice::Leave)).unwrap();
        assert!(resumed.run.is_none());
        assert_eq!(resumed.runner.credits, before + 7);
    }
}

#[test]
fn a_marked_follow_up_breach_and_run_event_income_share_the_end_window() {
    let (mut g, hardware, event) = marked_bravado("virtuoso");
    let credits = g.runner.credits;
    let mut smart = restore(&g);
    smart.manual_windows[Runner as usize] = false;
    smart.apply(Encounter(Choice::Leave)).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    let order = |id| Encounter(Choice::Order(id));
    assert_eq!(g.actions(), [order(hardware), order(event)]);
    assert_eq!(smart.actions(), g.actions());
    for first in [hardware, event] {
        let mut fork = restore(&g);
        fork.apply(order(first)).unwrap();
        assert_eq!(active(&fork).unwrap().breach_server(), "hq");
        assert!(active(&fork).unwrap().is_interruption());
        assert_eq!(
            fork.runner.credits,
            credits + if first == event { 7 } else { 0 }
        );
        let mut resumed = restore(&fork);
        resumed.apply(Encounter(Choice::Leave)).unwrap();
        assert!(resumed.run.is_none());
        assert_eq!(resumed.runner.credits, credits + 7);
    }
}

#[test]
fn losing_the_untriggered_mark_ability_grants_no_follow_up_breach() {
    let mut game = table();
    let console = install(&mut game, "virtuoso");
    game.runner_state.this_turn.mark = Some("rd".into());
    play(&mut game, "clean_getaway");
    game.apply(Action::Runner(crate::runner::Choice::Run("rd".into())))
        .unwrap();
    pass(&mut game, Window::Success);
    assert!(game.actions().contains(&Encounter(Choice::Order(console))));
    let credits = game.runner.credits;
    for smart in [false, true] {
        for remove in [true, false] {
            let mut g = restore(&game);
            g.manual_windows[Runner as usize] = !smart;
            assert!(active(&g).unwrap().schedule.is_none());
            if remove {
                // Return from a child in which the source left. Simulate a
                // lost opportunity without eager cancellation by movement.
                let at = g.rig.iter().position(|p| p.uid == console).unwrap();
                g.runner.hand.push(g.rig.remove(at));
            } else {
                g.runner_state.muted.push((console, g.serial));
            }
            g.settle().unwrap();
            assert_eq!(g.runner.credits, credits + 6);
            assert_eq!(active(&g).unwrap().breach_server(), "rd");
            let mut resumed = restore(&g);
            resumed.apply(Encounter(Choice::Leave)).unwrap();
            assert!(resumed.run.is_none());
            assert_eq!(resumed.runner.credits, credits + 6);
        }
    }
}

#[test]
fn the_earned_hq_breach_survives_source_loss_before_or_after_collecting_the_order() {
    let order = |id| Encounter(Choice::Order(id));
    for collected in [false, true] {
        let (mut game, hardware, event) = marked_bravado("virtuoso");
        let credits = game.runner.credits;
        let mut older = game.clone();
        let r = current(&mut older).unwrap();
        // Before the split, an earned bonus was stored with once-per-run uses.
        assert_eq!(r.run_effects().successful_end, [hardware]);
        r.run_effects_mut().activated = std::mem::take(&mut r.run_effects_mut().successful_end);
        let mut migrated = restore(&older);
        if collected {
            game.apply(Encounter(Choice::Leave)).unwrap();
            migrated.apply(Encounter(Choice::Leave)).unwrap();
        }
        for mut g in [restore(&game), game, migrated] {
            let old = g.piece(hardware).unwrap().installation_id();
            g.return_to_hand(hardware).unwrap();
            let mut piece = g.take(hardware).unwrap();
            piece.faceup = true;
            g.rig.push(piece);
            assert_ne!(g.piece(hardware).unwrap().installation_id(), old);
            g.runner_state.muted.push((hardware, g.serial));
            if !collected {
                g.apply(Encounter(Choice::Leave)).unwrap();
            }
            assert!(g.actions().contains(&order(hardware)));
            let mut end = restore(&g);
            end.apply(order(event)).unwrap();
            assert_eq!(end.runner.credits, credits + 7);
            assert_eq!(active(&end).unwrap().breach_server(), "hq");
            assert!(active(&end).unwrap().is_interruption());
            let mut resumed = restore(&end);
            resumed.apply(Encounter(Choice::Leave)).unwrap();
            assert!(resumed.run.is_none());
            assert_eq!(resumed.runner.credits, credits + 7);
        }
    }
}

#[test]
fn a_follow_up_run_cannot_steal_or_drop_the_first_runs_earned_hq_breach() {
    let mut g = table();
    let console = install(&mut g, "virtuoso");
    g.runner_state.this_turn.mark = Some("rd".into());
    let event = g.runner.hand[0].uid;
    play(&mut g, "data_breach");
    pass(&mut g, Window::Access);
    let first = active(&g).unwrap().owner;
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.apply(Encounter(Choice::Order(event))).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    pass(&mut g, Window::Access);
    assert_ne!(active(&g).unwrap().owner, first);
    assert_eq!(active(&g).unwrap().breach_server(), "rd");
    g.return_to_hand(console).unwrap();
    for mut branch in [restore(&g), g] {
        branch.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(active(&branch).unwrap().breach_server(), "hq");
        assert!(active(&branch).unwrap().is_interruption());
        let mut end = restore(&branch);
        end.apply(Encounter(Choice::Leave)).unwrap();
        assert!(end.run.is_none());
        assert_eq!(end.this_turn.ran.servers(), ["rd", "rd"]);
    }
}

#[test]
fn smart_resolves_fixed_trash_rewards_before_access_rewards_and_keeps_optional_ones() {
    let mut g = table();
    g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
    let income = install(&mut g, "demolisher");
    let badge = install(&mut g, "solidarity_badge");
    let target = roots::remote(&mut g, "remote1", &[("nico_campaign", false)])[0];
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    let price = g.trash_cost(g.piece(target).unwrap()).unwrap();
    let trash = Encounter(Choice::Trash(price));
    let credits = g.runner.credits - price;
    let hand = g.runner.hand.len();
    let mut smart = restore(&g);
    smart.manual_windows[Runner as usize] = false;
    let mut optional = smart.clone();
    let virus = install(&mut optional, "consume");

    let order = |uid| Action::Runner(crate::runner::Choice::Order(uid));
    g.apply(trash.clone()).unwrap();
    assert_eq!(g.actions(), [order(income), order(badge)]);
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.piece(badge).unwrap().power, 0);
    let mut manual = restore(&g);
    manual.apply(order(badge)).unwrap();
    smart.apply(trash.clone()).unwrap();
    for resolved in [manual, smart] {
        assert!(resolved.run.is_none());
        assert_eq!(resolved.runner.credits, credits + 2);
        assert_eq!(resolved.piece(badge).unwrap().power, 1);
        assert_eq!(resolved.runner.hand.len(), hand + 1);
    }

    optional.apply(trash).unwrap();
    assert!(optional.actions().contains(&order(virus)));
    assert!(optional.actions().contains(&order(badge)));
    optional.apply(order(virus)).unwrap();
    assert!(optional.actions().contains(&Action::Answer(false)));
    optional.apply(Action::Answer(false)).unwrap();
    assert_eq!(optional.piece(virus).unwrap().virus, 0);
    assert_eq!(optional.piece(badge).unwrap().power, 1);
    assert_eq!(optional.runner.credits, credits + 2);
}

#[test]
fn replacement_protects_the_agenda_and_cannot_access_the_attacked_root() {
    let mut g = table();
    let excluded = install(&mut g, "crisium_grid");
    g.piece_mut(excluded).unwrap().rezzed = false;
    let other = roots::remote(&mut g, "remote1", &[("offworld_office", false)])[0];
    let second = roots::remote(&mut g, "remote2", &[("nico_campaign", false)])[0];
    play(&mut g, "pinhole_threading");
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    pass(&mut g, Window::OtherRoot);
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(excluded)));
    assert!(g.actions().contains(&Action::Select(second)));
    assert!(!g.piece(other).unwrap().runner_seen);
    g.apply(Action::Select(other)).unwrap();
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
    let menu = crate::view::view(&g, Runner, &g.actions());
    let hint = &menu["pickHintMessage"];
    assert_eq!(
        hint["key"],
        "{0} prevents stealing or trashing this agenda on this access."
    );
    assert_eq!(
        hint["args"]["0"],
        crate::view::printed_title(id("pinhole_threading").unwrap())
    );
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
    assert!(g.this_turn.breached.is_empty());
    assert_eq!(g.runner.points, 0);
    assert!(g.piece(other).unwrap().runner_seen);
    assert!(!g.piece(second).unwrap().runner_seen);
    assert!(!g.piece(excluded).unwrap().runner_seen);
}

#[test]
fn only_smart_selects_a_lone_off_site_target_and_both_modes_stop_at_the_trash_cost() {
    use crate::{ForcedPrompt, Occurrence};

    let mut g = table();
    let target = install(&mut g, "the_holo_man");
    play(&mut g, "pinhole_threading");
    g.apply(Action::Runner(crate::runner::Choice::Run(
        "archives".into(),
    )))
    .unwrap();
    pass(&mut g, Window::ApproachServer);
    let mut smart = restore(&g);
    smart.manual_windows[Runner as usize] = false;
    let before = g.runner.credits;
    let reminder = Occurrence::ForcedChoice {
        side: Runner,
        id: id("the_holo_man").unwrap(),
        prompt: ForcedPrompt::OtherRoot,
    };
    let reminders = |g: &Game| {
        g.activity()
            .events
            .iter()
            .filter(|e| e.fact == reminder)
            .count()
    };
    g.begin_recording();
    pass(&mut g, Window::OtherRoot);
    assert_eq!(g.actions(), [Action::Select(target)]);
    assert_eq!(g.accessed_card(), None);
    assert_eq!(reminders(&g), 0);
    let mut manual = restore(&g);
    manual.apply(Action::Select(target)).unwrap();
    smart.begin_recording();
    pass(&mut smart, Window::Access);
    assert_eq!(reminders(&smart), 1);
    assert_eq!(manual.actions(), smart.actions());
    for mut game in [manual, smart] {
        assert_eq!(game.accessed_card(), Some(target));
        assert_eq!(game.runner.credits, before);
        assert!(game.actions().contains(&Encounter(Choice::Leave)));
        assert!(game.actions().contains(&Encounter(Choice::Trash(2))));
        game.apply(Encounter(Choice::Trash(2))).unwrap();
        assert_eq!(game.runner.credits, before - 2);
        assert!(game.corp.discard.iter().any(|p| p.uid == target));
    }
}

#[test]
fn a_run_source_and_a_marked_income_offer_compete_before_the_single_target_shortcut() {
    let mut g = table();
    let income = install(&mut g, "security_testing");
    g.runner_state
        .turn_effects
        .chosen_breach
        .push((income, "archives".into(), g.serial));
    let target = install(&mut g, "the_holo_man");
    let event = g.runner.hand[0].uid;
    play(&mut g, "pinhole_threading");
    g.apply(Action::Runner(crate::runner::Choice::Run(
        "archives".into(),
    )))
    .unwrap();
    pass(&mut g, Window::ApproachServer);
    let bank = g.runner.credits;
    for smart in [false, true] {
        let mut branch = restore(&g);
        branch.manual_windows[Runner as usize] = !smart;
        for _ in 0..8 {
            if branch.prompt.is_some() {
                break;
            }
            branch.apply(Continue).unwrap();
        }
        assert_eq!(
            branch.actions(),
            [Action::Select(event), Action::Select(income)]
        );
        let mut payout = restore(&branch);
        payout.apply(Action::Select(income)).unwrap();
        assert_eq!(payout.runner.credits, bank + 2);
        assert!(payout.run.is_none());
        assert!(payout.this_turn.breached.is_empty());

        let mut access = restore(&branch);
        access.apply(Action::Select(event)).unwrap();
        if !smart {
            assert_eq!(access.actions(), [Action::Select(target)]);
            access = restore(&access);
            access.apply(Action::Select(target)).unwrap();
        }
        assert_eq!(access.accessed_card(), Some(target));
        assert!(active(&access).unwrap().breach.choices.is_empty());
        access.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(access.runner.credits, bank);
        assert!(access.run.is_none());
        assert!(access.this_turn.breached.is_empty());
    }
}

#[test]
fn suppressing_success_keeps_the_original_breach_for_every_run_source_route() {
    for (print, site) in [
        ("pinhole_threading", "hq"),
        ("chastushka", "hq"),
        ("beatriz_friere_gonzalez", "hq"),
        ("stargate", "rd"),
    ] {
        let mut g = table();
        let grid = install(&mut g, "crisium_grid");
        if site == "rd" {
            let p = g.take(grid).unwrap();
            g.server_mut(site).unwrap().root.push(p);
        }
        let mut other = g.corp.deck.pop().unwrap();
        other.id = id("the_holo_man").unwrap();
        g.server_mut("archives").unwrap().root.push(other);
        if id(print).unwrap().card().kind == crate::Kind::Event {
            play(&mut g, print);
            let destination = Action::Runner(crate::runner::Choice::Run(site.into()));
            if g.actions().contains(&destination) {
                g.apply(destination).unwrap();
            }
        } else {
            let uid = install(&mut g, print);
            g.apply(Action::Ability { uid, index: 0 }).unwrap();
        }
        pass(&mut g, Window::ApproachServer);
        let mut g = restore(&g);
        g.begin_recording();
        pass(&mut g, Window::SelectAccess);
        assert!(g.this_turn.successful.is_empty(), "{print}");
        assert_eq!(active(&g).unwrap().breach_server(), site, "{print}");
        assert!(
            g.actions().contains(&Encounter(Choice::Root(grid))),
            "{print}"
        );
        assert!(g.actions().contains(&Encounter(Choice::Central)), "{print}");
        assert!(
            !g.activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, crate::Occurrence::BreachReplaced { .. })),
            "{print}"
        );
    }
}

#[test]
fn a_direct_access_waits_for_the_trash_reaction_before_rewarding_the_runner() {
    use crate::Occurrence;

    let mut g = table();
    g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
    let matrix = install(&mut g, "overseer_matrix");
    play(&mut g, "pinhole_threading");
    g.apply(Action::Runner(crate::runner::Choice::Run(
        "archives".into(),
    )))
    .unwrap();
    pass(&mut g, Window::OtherRoot);
    g.apply(Action::Select(matrix)).unwrap();
    let credits = g.runner.credits;
    let cards = g.runner.hand.len();
    g.begin_recording();
    g.apply(Encounter(Choice::Trash(2))).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(
        (g.runner.credits, g.runner.hand.len()),
        (credits - 2, cards)
    );
    let movement = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Trash { card, .. } if card.uid == matrix))
        .unwrap()
        .id;
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::AccessEnded))
    );

    let mut g = restore(&g);
    for seat in [Corp, Runner] {
        let copy = viewed_access(&g, seat).unwrap();
        assert_eq!(copy.uid, matrix);
        assert_eq!(g.access_position(copy.uid), ("hq", 1, None));
    }
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert_eq!(
        (g.runner.credits, g.runner.hand.len()),
        (credits - 1, cards + 1)
    );
    let facts = &g.activity().events;
    let gain = facts
        .iter()
        .position(|e| matches!(&e.fact, Occurrence::Credits(t) if t.delta == 1 && t.side == Runner))
        .unwrap();
    assert_eq!(facts[gain].parent, Some(movement));
    let mut ends = facts
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e.fact, Occurrence::AccessEnded));
    assert!(ends.next().unwrap().0 > gain);
    assert!(ends.next().is_none());
    assert!(viewed_access(&g, Corp).is_none());
    assert!(viewed_access(&g, Runner).is_none());
}

#[test]
fn bypass_spends_only_stealth_and_avoids_unbroken_damage() {
    let mut g = table();
    install(&mut g, "tithe");
    let killer = install(&mut g, "afterimage");
    play(&mut g, "penumbral_toolkit");
    next_action(&mut g);
    let battery = g.rig.last().unwrap().uid;
    let credits = g.runner.credits;
    let cards = g.runner.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.activity().events.iter().any(|e| matches!(e.fact,
        crate::Occurrence::Bypassed { ice, public: true, .. } if ice.print.name() == "tithe")));
    assert_eq!(g.piece(killer).unwrap().used, Some(g.serial));
    assert_eq!(g.piece(battery).unwrap().credits, 2);
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.runner.hand.len(), cards);
    assert_eq!(passed_count(&g), 1);
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn an_extra_access_sacrifice_is_paid_before_either_bank_reaction() {
    let mut g = table();
    install(&mut g, "shackleton_grid");
    let host = install(&mut g, "cupellation");
    let bank = install(&mut g, "penumbral_toolkit");
    g.piece_mut(bank).unwrap().credits = 1;
    g.runner.credits = 0;
    let mut child = g.corp.deck.pop().unwrap();
    let hosted = child.uid;
    child.host = Some(host);
    g.hosted.push(child);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Breach);
    assert_eq!(g.prompt.unwrap().source, host);
    for record in [true, false] {
        let mut paid = restore(&g);
        if record {
            paid.begin_recording();
        }
        paid.apply(Action::Answer(true)).unwrap();
        assert_eq!(paid.side, Corp);
        assert_eq!(
            paid.actions(),
            [Action::Answer(true), Action::Answer(false)]
        );
        let heap = |g: &Game| g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>();
        // Trashing the host is part of the cost. Trashing the empty
        // bank is the Runner's first reaction, before the Corp's choice.
        assert_eq!(heap(&paid), [host, bank]);
        assert_eq!(paid.corp.discard.last().unwrap().uid, hosted);
        assert_eq!(
            active(&paid).unwrap().breach.total,
            active(&g).unwrap().breach.total
        );
        assert!(
            !paid
                .activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, crate::Occurrence::ExtraAccess(_)))
        );
        for damage in [false, true] {
            for mut next in [paid.clone(), restore(&paid)] {
                if record {
                    next.begin_recording();
                }
                next.apply(Action::Answer(damage)).unwrap();
                assert_eq!(next.runner.hand.len(), if damage { 1 } else { 5 });
                // One HQ card, the two extra accesses, and Shackleton in the root.
                assert_eq!(active(&next).unwrap().breach.total, 4);
                assert_eq!(
                    next.activity()
                        .events
                        .iter()
                        .filter(|e| matches!(e.fact, crate::Occurrence::ExtraAccess(2)))
                        .count(),
                    usize::from(record)
                );
                assert_eq!(&heap(&next)[..2], [host, bank]);
                assert_eq!(next.runner.credits, 0);
            }
        }
    }
}

#[test]
fn an_older_split_breach_sacrifice_resumes_only_its_unpaid_part() {
    let mut g = table();
    let host = install(&mut g, "cupellation");
    g.apply(Action::Run("hq".into())).unwrap();
    let run = current(&mut g).unwrap();
    run.phase = Window::Breach;
    run.breach.total = 1;
    run.breach.remaining = 1;
    let card = crate::Source::from(g.piece(host).unwrap());
    let task = breach::BreachStep::ExtraAccess(2)
        .task(&g, Some(card))
        .unwrap();
    g.queue.push(task);
    let mut g = restore(&g);
    let balance = g.runner.credits;
    let mut moved = g.clone();
    let copy = moved.take(host).unwrap();
    moved.rig.push(copy);
    let mut moved = restore(&moved);
    moved.settle().unwrap();
    assert_eq!(active(&moved).unwrap().breach.total, 1);
    assert_eq!(moved.runner.credits, balance);
    assert!(moved.rig.iter().any(|p| p.uid == host));
    g.settle().unwrap();
    assert_eq!(active(&g).unwrap().breach.total, 3);
    assert_eq!(g.runner.credits, balance);
    assert!(g.runner.discard.iter().any(|p| p.uid == host));
}

#[test]
fn a_trash_to_bypass_waits_for_the_destination_before_bypassing_once() {
    for print in ["laser_pointer", "backstitching", "fransofia_ward"] {
        for manual in [false, true] {
            let mut g = table();
            g.manual_windows = [manual; 2];
            g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
            g.corp.credits = 15;
            g.runner_state.this_turn.mark = Some("hq".into());
            let ice = install(&mut g, "tithe");
            let source = install(&mut g, print);
            g.apply(Action::Run("hq".into())).unwrap();
            pass(&mut g, Window::Bypass);
            let credits = g.runner.credits;
            let mut decline = restore(&g);
            decline.apply(Action::Answer(false)).unwrap();
            assert!(decline.rig.iter().any(|p| p.uid == source));
            assert_eq!(active(&decline).unwrap().bypassed, None);
            assert_eq!(passed_count(&decline), 0);
            for record in [false, true] {
                let mut paid = restore(&g);
                if record {
                    paid.begin_recording();
                }
                paid.apply(Action::Answer(true)).unwrap();
                assert_eq!(paid.side, Corp);
                assert!(paid.actions().contains(&Action::Select(source)), "{print}");
                assert!(paid.actions().contains(&Action::Answer(false)));
                assert_eq!(passed_count(&paid), 0);
                assert_eq!(active(&paid).unwrap().bypassed, None, "{print}");
                assert_eq!(active(&paid).unwrap().phase, Window::Bypass);
                for remove in [true, false] {
                    for mut next in [paid.clone(), restore(&paid)] {
                        if record {
                            next.begin_recording();
                        }
                        next.apply(if remove {
                            Action::Select(source)
                        } else {
                            Action::Answer(false)
                        })
                        .unwrap();
                        assert_eq!(next.runner.removed.iter().any(|p| p.uid == source), remove);
                        assert_eq!(next.runner.discard.iter().any(|p| p.uid == source), !remove);
                        assert!(!next.rig.iter().any(|p| p.uid == source));
                        assert_eq!(passed_count(&next), 1);
                        assert_eq!(active(&next).unwrap().bypassed, Some(ice));
                        assert_eq!(active(&next).unwrap().phase, Window::Movement);
                        assert_eq!(next.runner.credits, credits);
                        let bypasses = next
                            .activity()
                            .events
                            .iter()
                            .filter(|e| {
                                matches!(e.fact, crate::Occurrence::Bypassed { payment: None, .. })
                            })
                            .count();
                        assert_eq!(bypasses, usize::from(record));
                    }
                }
            }
        }
    }
}

#[test]
fn a_nested_trash_is_unpreventable_and_does_not_use_a_trash_ability() {
    for print in ["laser_pointer", "backstitching", "fransofia_ward"] {
        let mut g = table();
        g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
        g.corp.credits = 15;
        g.runner_state.this_turn.mark = Some("hq".into());
        let ice = install(&mut g, "tithe");
        let source = install(&mut g, print);
        install(&mut g, "tech_trader");
        let protection = install(&mut g, "fall_guy");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Bypass);
        let before = (g.runner.hand.len(), g.runner.credits);
        g.apply(Action::Answer(true)).unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == source), "{print}");
        assert!(g.rig.iter().any(|p| p.uid == protection));
        assert_eq!((g.runner.hand.len(), g.runner.credits), before);
        assert_eq!(active(&g).unwrap().bypassed, Some(ice));
        assert_eq!(passed_count(&g), 1);
    }
}

#[test]
fn bypass_matches_the_encounter_once_and_checks_the_threshold_at_resolution() {
    let mut g = table();
    g.manual_windows = [true; 2];
    g.corp.credits = 14;
    let ice = install(&mut g, "tithe");
    let pointer = install(&mut g, "laser_pointer");
    let ward = install(&mut g, "fransofia_ward");
    let cur = install(&mut g, "curupira");
    g.piece_mut(cur).unwrap().power = 3;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    let order = |uid| Encounter(Choice::Order(uid));
    assert!(g.actions().contains(&order(ward)));
    assert!(g.actions().contains(&order(pointer)));
    assert!(!g.actions().contains(&order(cur)));

    for balance in [14, 15] {
        let mut branch = restore(&g);
        // An intervening instruction can affect the balance. Adding
        // barrier after the encounter cannot create another occurrence.
        branch.corp.credits = balance;
        branch
            .runner_state
            .turn_effects
            .painted
            .push((ice, trace7_cards::Class::Barrier));
        resume_bypasses(&mut branch, ice, &[cur]).unwrap();
        assert!(!branch.actions().contains(&order(cur)));
        branch.apply(order(ward)).unwrap();
        if balance == 15 {
            assert_eq!(active(&branch).unwrap().focus, Some(ward));
            branch.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(active(&branch).unwrap().focus, Some(pointer));
        assert!(branch.rig.iter().any(|p| p.uid == ward));
        assert_eq!(branch.piece(cur).unwrap().power, 3);
    }
}

#[test]
fn a_pre_clock_bypass_waits_for_the_suspended_encounter_to_return() {
    let mut g = table();
    g.runner.identity.id = id("rielle_kit_peddler_transhuman").unwrap();
    let inner = install(&mut g, "bandwidth");
    let outer = install(&mut g, "tithe");
    let pointer = install(&mut g, "laser_pointer");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);

    // Interrupt between Kit's instruction and the remaining bypass.
    let kit = Encounter(Choice::Order(g.runner.identity.uid));
    assert!(g.actions().contains(&kit));
    apply(&mut g, kit).unwrap();
    forced::encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    let mut old = serde_json::to_value(&g).unwrap();
    old.as_object_mut().unwrap().remove("run_clock").unwrap();
    old["run"].as_object_mut().unwrap().remove("owner").unwrap();
    let bypass = old["queue"]["pending"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find_map(|p| p["task"].get_mut("ResumeBypasses"))
        .unwrap();
    bypass.as_object_mut().unwrap().remove("encounter").unwrap();
    let imported = restore(&serde_json::from_value(old).unwrap());
    for mut game in [g, restore(&imported)] {
        assert_eq!(active(&game).unwrap().ice, Some(inner));
        game.apply(Continue).unwrap();
        game.apply(Continue).unwrap();
        let run = active(&game).unwrap();
        assert_eq!(game.runner.tags, 1);
        assert_eq!((run.ice, run.focus), (Some(outer), Some(pointer)));
        game.apply(Action::Answer(true)).unwrap();
        assert_eq!(passed_count(&game), 1);
        assert_eq!(active(&game).unwrap().bypassed, Some(outer));
    }
}

#[test]
fn derez_during_payment_keeps_the_charge_and_ends_without_a_bypass() {
    let mut g = table();
    let ice = install(&mut g, "tithe");
    install(&mut g, "shackleton_grid");
    install(&mut g, "afterimage");
    let bank = install(&mut g, "penumbral_toolkit");
    g.piece_mut(bank).unwrap().credits = 4;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.side, Corp);
    g.piece_mut(ice).unwrap().rezzed = false;
    let mut next = restore(&g);
    next.begin_recording();
    next.apply(Action::Answer(false)).unwrap();
    assert_eq!(active(&next).unwrap().bypassed, None);
    assert_eq!(active(&next).unwrap().phase, Window::Movement);
    assert_eq!(next.piece(bank).unwrap().credits, 2);
    assert!(
        !next
            .activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Bypassed { .. }))
    );
}

#[test]
fn a_paid_bypass_belongs_to_the_window_even_when_the_same_server_and_ice_return() {
    for record in [false, true] {
        let mut g = table();
        let ice = install(&mut g, "tithe");
        install(&mut g, "shackleton_grid");
        install(&mut g, "afterimage");
        let bank = install(&mut g, "penumbral_toolkit");
        g.piece_mut(bank).unwrap().credits = 4;
        if record {
            g.begin_recording();
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Bypass);
        g.apply(Action::Answer(true)).unwrap();
        let mut paused = restore(&g);
        let owner = active(&paused).unwrap().encounter_owner();
        // Isolate ownership. A later visit has exactly the same encounter
        // number and physical target, and could accept the same answer.
        for attack in [true, false] {
            let mut stale = restore(&paused);
            let later = if attack {
                stale.open_attack()
            } else {
                stale.open_interruption()
            }
            .unwrap();
            // While the original run is still the caller, a completed
            // child also expires any outstanding shortcut across windows.
            assert_eq!(RunOwner::current(&stale), Some(owner.owner));
            assert_eq!(RunOwner::last_opened(&stale), Some(later));
            assert_ne!(later, owner.owner);
            stale.run.as_mut().unwrap().owner = later;
            let mut stale = restore(&stale);
            assert!(!owner.is_current(&stale));
            stale.apply(Action::Answer(false)).unwrap();
            assert_eq!(active(&stale).unwrap().bypassed, None);
            assert_eq!(stale.piece(bank).unwrap().credits, 2);
        }
        // Erasing the optional attribution and changing a counter of
        // historical visits have no effect on an existing run reference.
        paused.run.as_mut().unwrap().started = None;
        paused.this_turn.ran.push("archives".into());
        let mut live = restore(&paused);
        live.apply(Action::Answer(false)).unwrap();
        assert_eq!(active(&live).unwrap().bypassed, Some(ice));
        assert_eq!(live.piece(bank).unwrap().credits, 2);
    }
}

#[test]
fn a_bypass_waits_for_shackleton_even_without_a_journal() {
    for manual in [true, false] {
        for cards in [5, 3] {
            let mut g = table();
            g.manual_windows = [manual; 2];
            while g.runner.hand.len() > cards {
                let card = g.runner.hand.pop().unwrap();
                g.runner.deck.push(card);
            }
            let ice = install(&mut g, "tithe");
            install(&mut g, "shackleton_grid");
            let source = install(&mut g, "afterimage");
            let bank = install(&mut g, "penumbral_toolkit");
            g.piece_mut(bank).unwrap().credits = 4;
            g.apply(Action::Run("hq".into())).unwrap();
            pass(&mut g, Window::Bypass);
            for record in [false, true] {
                let mut paid = restore(&g);
                if record {
                    paid.begin_recording();
                }
                paid.apply(Action::Answer(true)).unwrap();
                assert_eq!(paid.side, Corp);
                assert_eq!(
                    paid.actions(),
                    [Action::Answer(true), Action::Answer(false)]
                );
                assert_eq!(paid.piece(source).unwrap().used, Some(paid.serial));
                assert_eq!(paid.runner.credits, 12);
                assert_eq!(paid.piece(bank).unwrap().credits, 2);
                assert_eq!(passed_count(&paid), 0);
                assert_eq!(active(&paid).unwrap().phase, Window::Bypass);
                assert_eq!(active(&paid).unwrap().bypassed, None);
                for damage in [true, false] {
                    for mut next in [paid.clone(), restore(&paid)] {
                        if record {
                            next.begin_recording();
                        }
                        next.apply(Action::Answer(damage)).unwrap();
                        let lethal = damage && cards < 4;
                        assert_eq!(next.reason.as_deref(), lethal.then_some("flatline"));
                        assert_eq!(passed_count(&next), usize::from(!lethal));
                        assert_eq!(active(&next).unwrap().bypassed, (!lethal).then_some(ice));
                        assert_eq!(next.piece(bank).unwrap().credits, 2);
                        assert_eq!(next.runner.credits, 12);
                        if !lethal {
                            assert_eq!(
                                next.runner.hand.len(),
                                if damage { cards - 4 } else { cards }
                            );
                            assert_eq!(active(&next).unwrap().phase, Window::Movement);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn bypass_preserves_the_hardware_payment_in_either_rig_order() {
    for reversed in [false, true] {
        let mut g = table();
        install(&mut g, "tithe");
        let ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
        g.server_mut("rd").unwrap().ice.push(ice);
        install(&mut g, "afterimage");
        install(&mut g, "mu_safecracker");
        let mut banks = [("mantle", 1), ("mantle", 1), ("trickster_taka", 2)];
        if reversed {
            banks.reverse();
        }
        for (name, credits) in banks {
            let uid = install(&mut g, name);
            g.piece_mut(uid).unwrap().credits = credits;
        }
        let credits = |g: &Game, name: &str| {
            g.rig
                .iter()
                .filter(|p| p.id.name() == name)
                .map(|p| p.credits)
                .collect::<Vec<_>>()
        };
        let pool = g.runner.credits;
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::Bypass);
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(credits(&g, "trickster_taka"), [0]);
        assert_eq!(credits(&g, "mantle"), [1, 1]);
        pass(&mut g, Window::AccessCost);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(active(&g).unwrap().breach.total, 2);
        assert_eq!(credits(&g, "mantle"), [0, 0]);
        assert_eq!(g.runner.credits, pool);
    }
}

#[test]
fn bypass_asks_only_when_the_runner_must_choose_between_different_future_uses() {
    for n in [1, 2] {
        let mut g = table();
        install(&mut g, "tithe");
        install(&mut g, "afterimage");
        let cloak = install(&mut g, "cloak");
        let taka = install(&mut g, "trickster_taka");
        let mantle = install(&mut g, "mantle");
        for (uid, credits) in [(cloak, 1), (taka, n), (mantle, 1)] {
            g.piece_mut(uid).unwrap().credits = credits;
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Bypass);
        g.apply(Action::Answer(true)).unwrap();
        if n == 2 {
            // Cloak can fund a breaker outside a run. Taka can fund a
            // non-breaker during a run. Neither covers all the other's uses.
            assert_eq!(g.funding.as_ref().unwrap().suggested(&g), [1, 1, 0]);
            assert_eq!(g.piece(cloak).unwrap().credits, 1);
            assert_eq!(g.piece(taka).unwrap().credits, 2);
            g.apply(Action::Funding(0)).unwrap();
            g = restore(&g);
            g.apply(Action::Funding(2)).unwrap();
        }
        // With one credit on each, both come before Mantle automatically.
        assert!(g.funding.is_none());
        assert_eq!(g.piece(taka).unwrap().credits, 0);
        assert_eq!(g.piece(cloak).unwrap().credits, n - 1);
        assert_eq!(g.piece(mantle).unwrap().credits, 1);
        assert_eq!(active(&g).unwrap().phase, Window::Movement);
    }
}

#[test]
fn an_unfunded_access_ability_remains_in_the_success_window() {
    let mut g = table();
    let tool = install(&mut g, "mu_safecracker");
    let console = install(&mut g, "pennyshaver");
    let mut smart = restore(&g);
    configure(&mut smart, [false; 2]);
    for game in [&mut g, &mut smart] {
        game.apply(Action::Run("rd".into())).unwrap();
    }
    pass(&mut g, Window::Success);
    let order = |id| Encounter(Choice::Order(id));
    assert_eq!(g.legal_actions(), [order(tool), order(console)]);
    let row = crate::view::action(&g, &order(tool));
    assert_eq!(row["trigger"], "success");
    assert_eq!(
        row["triggerMessage"]["key"],
        "Can’t use this ability right now."
    );
    for first in [tool, console] {
        let mut branch = restore(&g);
        branch.apply(order(first)).unwrap();
        pass(&mut branch, Window::Access);
        assert_eq!(active(&branch).unwrap().breach.total, 1);
        assert_eq!(branch.piece(console).unwrap().credits, 1);
    }
    pass(&mut smart, Window::Access);
    assert_eq!(active(&smart).unwrap().breach.total, 1);
    assert_eq!(smart.piece(console).unwrap().credits, 1);
}

#[test]
fn a_recurring_credit_can_buy_the_hq_access_but_no_pool_can_buy_an_rd_access() {
    let mut g = table();
    install(&mut g, "mu_safecracker");
    play(&mut g, "mantle");
    next_action(&mut g);
    let battery = g.rig.last().unwrap().uid;
    let mut rd = restore(&g);
    rd.apply(Action::Run("rd".into())).unwrap();
    pass(&mut rd, Window::Access);
    assert_eq!(active(&rd).unwrap().breach.total, 1);
    let credits = g.runner.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::AccessCost);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(battery).unwrap().credits, 0);
    assert_eq!(g.runner.credits, credits);
    assert_eq!(active(&g).unwrap().breach.total, 2);
}

#[test]
fn single_access_explains_a_run_lock_only_to_the_runner_even_on_another_root() {
    use crate::view::{printed_title, trash_shortfall, view};

    for print in ["manegarm_skunkworks", "offworld_office"] {
        let mut g = table();
        let ice = install(&mut g, "ansel_1_0");
        let target = roots::remote(&mut g, "remote1", &[(print, false)])[0];
        play(&mut g, "pinhole_threading");
        g.apply(Action::Runner(crate::runner::Choice::Run(
            "archives".into(),
        )))
        .unwrap();
        pass(&mut g, Window::OtherRoot);
        if print == "manegarm_skunkworks" {
            let mut open = restore(&g);
            open.runner.credits = 6;
            open.apply(Action::Select(target)).unwrap();
            assert!(open.actions().contains(&Encounter(Choice::Trash(3))));
            assert!(view(&open, Runner, &open.actions())["pickHintMessage"].is_null());
        }
        lock_access(&mut g, ice).unwrap();
        g.runner.credits = 0;
        g.apply(Action::Select(target)).unwrap();
        let g = restore(&g);
        assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
        assert!(trash_shortfall(&g, id(print).unwrap()).is_none());
        let menu = view(&g, Runner, &g.actions());
        let hint = &menu["pickHintMessage"];
        assert_eq!(hint["key"], "{0} prevents stealing and trashing this run.");
        assert_eq!(hint["args"]["0"], printed_title(id("ansel_1_0").unwrap()));
        assert!(view(&g, Corp, &[])["pickHintMessage"].is_null());
    }
}

#[test]
fn suppressing_an_archives_success_never_earns_the_two_followup_breaches() {
    for trash in [false, true] {
        let mut g = table();
        let grid = install(&mut g, "crisium_grid");
        let p = g.take(grid).unwrap();
        g.server_mut("archives").unwrap().root.push(p);
        play(&mut g, "divide_and_conquer");
        pass(&mut g, Window::Access);
        assert_eq!(g.accessed_card(), Some(grid));
        let mut g = restore(&g);
        let action = if trash {
            g.actions()
                .into_iter()
                .find(|a| matches!(a, Encounter(Choice::Trash(_))))
                .unwrap()
        } else {
            Encounter(Choice::Leave)
        };
        g.apply(action).unwrap();
        // A trashed upgrade can now be in the Archives pile. Finish
        // that breach and any run-end work before checking the result.
        for _ in 0..8 {
            if g.run.is_none() {
                break;
            }
            assert_eq!(active(&g).unwrap().breach_server(), "archives");
            let menu = g.actions();
            let next = if menu.contains(&Encounter(Choice::Leave)) {
                assert_eq!(g.accessed_card(), Some(grid));
                Encounter(Choice::Leave)
            } else {
                Continue
            };
            assert!(menu.contains(&next), "trash={trash} {menu:?}");
            g.apply(next).unwrap();
        }
        assert!(g.this_turn.successful.is_empty());
        assert_eq!(g.this_turn.breached, ["archives"]);
        assert!(g.run.is_none());
    }
}

#[test]
fn a_paid_hq_increase_cannot_follow_a_replacement_into_rd() {
    for paid in [false, true] {
        for rd in [false, true] {
            let mut g = table();
            let beatriz = install(&mut g, "beatriz_friere_gonzalez");
            install(&mut g, "mu_safecracker");
            play(&mut g, "mantle");
            next_action(&mut g);
            let battery = g.rig.last().unwrap().uid;
            g.apply(Action::Ability {
                uid: beatriz,
                index: 0,
            })
            .unwrap();
            let site = if rd { "rd" } else { "hq" };
            current(&mut g).unwrap().grant_each_breach(site, 1).unwrap();
            pass(&mut g, Window::AccessCost);
            let mut g = restore(&g);
            g.apply(Action::Answer(paid)).unwrap();
            assert_eq!(g.piece(battery).unwrap().credits, i16::from(!paid));
            pass(&mut g, Window::Access);
            let mut g = restore(&g);
            let width = if rd { 3 } else { 2 };
            for i in 0..width {
                let uid = g.corp.deck[i].uid;
                assert_eq!(g.accessed_card(), Some(uid));
                assert_eq!(g.access_position(uid), ("rd", i + 1, Some(width)));
                g.apply(Encounter(Choice::Leave)).unwrap();
            }
            assert_eq!(g.this_turn.breached, ["rd"]);
            assert!(g.run.is_none());
        }
    }
}

#[test]
fn a_suppression_bought_inside_an_early_breach_belongs_to_the_attack() {
    for buy in [false, true] {
        let mut g = table();
        let mut agenda = g.corp.deck.pop().unwrap();
        let uid = agenda.uid;
        agenda.id = id("transport_monopoly").unwrap();
        agenda.agenda = 1;
        agenda.faceup = true;
        g.corp.scored.push(agenda);
        let ice = install(&mut g, "ice_wall");
        play(&mut g, "the_makers_eye");
        let parent = RunOwner::current(&g);
        additional_breach(&mut g, "rd").unwrap();
        g.settle().unwrap();
        pass(&mut g, Window::Access);
        let card = g.accessed_card().unwrap();
        forced::encounter_ice(&mut g, ice).unwrap();
        g.settle().unwrap();
        pass(&mut g, Window::EncounterIce);
        if g.side == Runner {
            g.apply(Continue).unwrap();
        }
        let pay = Action::Ability { uid, index: 0 };
        assert!(g.actions().contains(&pay), "{:?}", g.actions());
        if buy {
            g.apply(pay).unwrap();
        }
        let mut g = restore(&g);
        assert_eq!(g.corp.scored[0].agenda, i16::from(!buy));
        g.trash_encountered_ice().unwrap();
        g.settle().unwrap();
        pass(&mut g, Window::Access);
        assert_eq!(g.accessed_card(), Some(card));
        g.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(RunOwner::current(&g), parent);
        let mut g = restore(&g);
        pass(&mut g, Window::Access);
        assert_eq!(g.this_turn.successful.is_empty(), buy);
        let total = if buy { 1 } else { 3 };
        assert_eq!(
            g.access_position(g.accessed_card().unwrap()),
            ("rd", 1, Some(total))
        );
    }
}

#[test]
fn a_delayed_breach_and_an_attacked_breach_reward_can_be_ordered_either_way() {
    let mut g = table();
    let flint = install(&mut g, "raymond_flint");
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("clone_retirement").unwrap();
    g.corp.discard.push(agenda);
    g.corp.hand.truncate(1);
    let divide = g.runner.hand[0].uid;
    play(&mut g, "divide_and_conquer");
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Steal)).unwrap();
    let order = |uid| Action::Runner(crate::runner::Choice::Order(uid));
    assert_eq!(g.this_turn.breached, ["archives"]);
    let menu = g.actions();
    assert_eq!(menu.len(), 2, "{menu:?}");
    assert!(
        menu.contains(&order(flint)) && menu.contains(&order(divide)),
        "{menu:?}"
    );
    for (first, expected) in [
        (flint, ["archives", "hq", "hq", "rd"]),
        (divide, ["archives", "hq", "rd", "hq"]),
    ] {
        let mut branch = restore(&g);
        branch.apply(order(first)).unwrap();
        for _ in 0..3 {
            pass(&mut branch, Window::Access);
            branch = restore(&branch);
            branch.apply(Encounter(Choice::Leave)).unwrap();
        }
        assert_eq!(branch.this_turn.breached, expected);
        assert!(branch.run.is_none());
        assert_eq!(branch.bad_pub, 1);
        assert_eq!(branch.runner.points, 1);
    }
}

use super::*;
use trace7_cards::Subroutine;

fn bidding_encounter(print: &str) -> Game {
    let mut g = table();
    install(&mut g, print);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert_eq!(g.side, Corp);
    assert!(g.actions().contains(&Action::Bid(0)));
    g
}

#[test]
fn sealed_bids_resume_the_fired_subroutine_after_restoring_both_prompts() {
    let mut g = table();
    let ice = install(&mut g, "snowflake");
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let fire = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Fired { .. }))
        .unwrap()
        .origin;
    assert!(matches!(fire.cause, crate::Cause::Subroutine(card) if card.uid == ice));
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Bid(2)).unwrap();
    assert!(
        g.activity().events.is_empty(),
        "the first bid must remain sealed"
    );
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Bid(1)).unwrap();
    let paid = g
        .activity()
        .events
        .iter()
        .filter_map(|entry| {
            matches!(entry.fact, crate::Occurrence::Credits(t) if t.is_payment())
                .then_some(entry.origin)
        })
        .collect::<Vec<_>>();
    assert_eq!(paid, [fire, fire]);
    let disclosed = g
        .activity()
        .events
        .iter()
        .filter_map(|entry| match entry.fact {
            crate::Occurrence::Psi(p) => Some((entry.origin, p.source.uid, p.corp, p.runner)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(disclosed, [(fire, ice, 2, 1)]);
}

#[test]
fn the_sealed_psi_bid_neither_spends_nor_changes_the_other_seats_menu() {
    let mut a = bidding_encounter("snowflake");
    let mut b = restore(&a);
    let credits = (a.corp.credits, a.runner.credits);
    a.apply(Action::Bid(2)).unwrap();
    b.apply(Action::Bid(1)).unwrap();
    let mut a = restore(&a);
    assert_eq!(a.side, Runner);
    assert_eq!((a.corp.credits, a.runner.credits), credits);
    assert_eq!(
        crate::view::view(&a, Runner, &a.actions()),
        crate::view::view(&b, Runner, &b.actions())
    );
    a.apply(Action::Bid(1)).unwrap();
    b.apply(Action::Bid(1)).unwrap();
    assert_eq!(
        (a.corp.credits, a.runner.credits),
        (credits.0 - 2, credits.1 - 1)
    );
    assert_ne!(
        a.run.as_ref().map(|r| r.phase),
        b.run.as_ref().map(|r| r.phase)
    );
}

/// tests/server/frozenPositions.test.ts:91 (psi). The second commitment
/// authorizes the Corp debit, not the Runner's still-private allocation.
#[test]
fn psi_funding_collects_the_corp_bid_once_before_the_private_split() {
    use crate::{Occurrence, PaymentReason};
    let mut g = bidding_encounter("snowflake");
    g.run.as_mut().unwrap().credits = 1;
    g.manual_funding[Runner as usize] = true;
    let balances = (g.corp.credits, g.runner.credits);
    g.begin_recording();
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(g.corp.credits, balances.0);
    assert!(g.activity().events.is_empty());
    g.apply(Action::Bid(2)).unwrap();
    assert_eq!(
        (g.corp.credits, g.runner.credits),
        (balances.0 - 1, balances.1)
    );
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Credits(tx)
        if tx.side==Corp && tx.delta == -1 && tx.purpose==Some(PaymentReason::Psi)))
            .count(),
        1
    );
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Psi(_)))
    );
    assert!(crate::view::view(&g, Corp, &[])["funding"].is_null());
    assert!(crate::view::view(&g, Runner, &g.actions())["funding"].is_object());
    let corp_debit = g
        .activity()
        .events
        .iter()
        .find(|e| {
            matches!(
                e.fact, Occurrence::Credits(tx) if tx.side == Corp
            )
        })
        .unwrap()
        .id;
    for amount in [0, 1] {
        let mut fork = restore(&g);
        fork.begin_recording();
        assert!(fork.apply(Action::Funding(2)).is_err());
        fork.apply(Action::Funding(amount)).unwrap();
        assert_eq!(
            (fork.corp.credits, fork.runner.credits),
            (balances.0 - 1, balances.1 - 2 + amount)
        );
        assert!(
            !fork
                .activity()
                .events
                .iter()
                .any(|e| matches!(e.fact,Occurrence::Credits(tx) if tx.side==Corp))
        );
        let log = fork.activity();
        let mut reveals = log.events.iter().filter(|e| {
            matches!(e.fact, Occurrence::Psi(result)
            if result.corp == 1 && result.runner == 2)
        });
        let reveal = reveals.next().unwrap().id;
        assert!(reveals.next().is_none());
        let charged = std::iter::once(corp_debit).chain(log.events.iter().filter_map(|e| {
            matches!(e.fact, Occurrence::Credits(tx) if tx.side == Runner && tx.purpose == Some(PaymentReason::Psi))
                .then_some(e.id)
        })).collect::<Vec<_>>();
        let linked = log
            .modifiers
            .iter()
            .filter_map(|m| match *m {
                crate::ModifierChange::Settlement { debit, result } if result == reveal => {
                    Some(debit)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(charged.len(), 2 + amount as usize);
        assert_eq!(linked, charged);
    }
}

#[test]
fn trace_threshold_is_independent_of_beating_link() {
    for (runner_bid, suffered) in [(0, 2), (5, 1)] {
        let mut g = bidding_encounter("gemini");
        let before = g.runner.hand.len();
        g.apply(Action::Bid(3)).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Bid(runner_bid)).unwrap();
        assert_eq!(g.runner.hand.len() + suffered, before);
    }
}

#[test]
fn a_restored_heap_pick_keeps_its_removal_and_skips_a_locked_heap() {
    for (ice, announce) in [("ansel_2_0", true), ("hailstorm", false)] {
        let mut g = table();
        install(&mut g, ice);
        let target = g.runner.hand.pop().unwrap();
        let uid = target.uid;
        g.runner.discard.push(target);
        let mut blocked = restore(&g);
        install(&mut blocked, "blacklist");
        for game in [&mut g, &mut blocked] {
            game.begin_recording();
            game.apply(Action::Run("hq".into())).unwrap();
            pass(game, Window::EncounterIce);
        }
        while !g.actions().contains(&Action::Select(uid)) {
            g.apply(Continue).unwrap();
        }
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Select(uid)).unwrap();
        assert!(g.runner.removed.iter().any(|p| p.uid == uid));
        assert!(g.activity().events.iter().any(|e| matches!(
            e.fact, crate::Occurrence::Removed {
                card, from: crate::Location::Discard, public: true, reason
            } if card.uid == uid && (reason == crate::cards::Removal::RemoveTarget) == announce && e.parent.is_some()
        )));
        while blocked.run.is_some() {
            assert!(!blocked.actions().contains(&Action::Select(uid)));
            blocked.apply(Continue).unwrap();
        }
        assert!(blocked.runner.discard.iter().any(|p| p.uid == uid));
    }
}

#[test]
fn immune_ice_cannot_fund_a_replacement_but_a_free_install_can_cover_it() {
    let mut g = table();
    let protected = install(&mut g, "architect");
    g.corp.credits = 0;
    g.corp.deck[0].id = id("palisade").unwrap();
    let incoming = g.corp.deck[0].uid;
    g.corp.hand[0].id = id("tithe").unwrap();
    let mut paid = Vec::new();
    g.install_options(&g.corp.hand[0], &mut paid);
    assert!(!paid.iter().any(|a| matches!(
        a, Action::Install { server: Some(s), .. } if s == "hq"
    )));
    g.trash_installed(Some(Corp), protected).unwrap();
    assert_eq!(g.server("hq").unwrap().ice.len(), 1);

    g.apply(Action::Run("hq".into())).unwrap();
    while g.actions().contains(&Continue) {
        g.apply(Continue).unwrap();
    }
    g.apply(Action::Select(incoming)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid: incoming,
        server: Some("hq".into()),
        cost: 0,
    })
    .unwrap();
    assert_eq!(g.server("hq").unwrap().ice.len(), 2);
    assert_eq!(g.corp.credits, 0);
    assert!(g.actions().contains(&Action::Select(g.corp.hand[0].uid)));
}

#[test]
fn copied_rows_fire_in_pairs_and_only_the_originals_count_as_printed() {
    let mut g = table();
    let target = install(&mut g, "tithe");
    install(&mut g, "tl_dr");
    let before = (g.runner.hand.len(), g.corp.credits);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    pass(&mut g, Window::EncounterIce);
    let run = active(&g).unwrap();
    assert_eq!(run.ice, Some(target));
    assert_eq!(
        run.subs.iter().map(|row| row.granted).collect::<Vec<_>>(),
        [false, true, false, true]
    );
    let mut g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.hand.len(), before.0 - 2);
    assert_eq!(g.corp.credits, before.1 + 2);
    assert_eq!(live_subroutines(&g, g.piece(target).unwrap()).count(), 2);
}

#[test]
fn a_removed_grant_cannot_move_a_recorded_break_to_the_next_printed_row() {
    let mut g = table();
    let ice = install(&mut g, "eli_1_0");
    let grant = install(&mut g, "warden_fatuma");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let first = active(&g).unwrap().row_id(1).unwrap();
    g.apply_break(Encounter(Choice::ClickBreak(1)), &g.uid(ice), vec![1])
        .unwrap();
    assert!(active(&g).unwrap().subs[1].broken);

    // The snapshot still has the historical prefix. Simulate loading it
    // against an edition in which the same card no longer grants a row.
    let mut g = restore(&g);
    g.piece_mut(grant).unwrap().rezzed = false;
    for seat in [Corp, Runner] {
        let board = crate::view::view(&g, seat, &[]);
        let rows = board["servers"][0]["ice"][0]["subs"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["rowId"], g.row_handle(first));
        assert_eq!(rows[0]["broken"], true);
        assert_eq!(rows[1]["broken"], false);
    }
    assert_eq!(active(&g).unwrap().subs.len(), 3);
    encounter::refresh_rows(&mut g).unwrap();
    assert_eq!(active(&g).unwrap().row_id(0), Some(first));
    assert!(active(&g).unwrap().subs[0].broken);
}

#[test]
fn forced_next_encounter_closes_click_and_program_breaks_together() {
    let mut g = table();
    let next = install(&mut g, "eli_1_0");
    install(&mut g, "inazuma");
    let program = install(&mut g, "corroder");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    assert!(active(&g).unwrap().jack_locked());
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().ice, Some(next));
    assert!(!active(&g).unwrap().jack_locked());
    assert_eq!(g.break_limits(program).total, 0);
    assert!(!g.actions().contains(&Encounter(Choice::ClickBreak(1))));
}

#[test]
fn a_tag_can_bypass_before_the_paid_window_and_prevent_all_rows() {
    let mut g = table();
    let ice = install(&mut g, "authenticator");
    let credits = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut accept = restore(&g);
    accept.begin_recording();
    accept.apply(Action::Answer(true)).unwrap();
    assert_eq!(active(&accept).unwrap().bypassed, Some(ice));
    assert!(!accept.activity().events.iter().any(|entry| matches!(
        entry.fact,
        crate::Occurrence::Fired { .. } | crate::Occurrence::Broken { .. }
    )));
    assert_eq!(active(&accept).unwrap().phase, Window::Movement);
    assert_eq!(accept.runner.tags, 1);
    assert_eq!(accept.corp.credits, credits);
    g.apply(Action::Answer(false)).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.corp.credits, credits + 2);
    assert!(g.run.is_none());
}

#[test]
fn break_reactions_count_each_row_even_when_another_program_broke_it() {
    let mut g = table();
    install(&mut g, "chiyashi");
    let program = install(&mut g, "corroder");
    install(&mut g, "eater");
    g.runner.credits = 30;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let before = g.runner.deck.len();
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::FullBreak { uid, .. }) if *uid == program))
        .unwrap();
    g.apply(action).unwrap();
    assert_eq!(g.runner.deck.len(), before.saturating_sub(6));
}

#[test]
fn returning_grip_copies_stages_a_private_order_across_recovery() {
    let mut g = table();
    install(&mut g, "data_loop");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let hand = [
        crate::Source::from(&g.runner.hand[2]),
        crate::Source::from(&g.runner.hand[0]),
    ];
    let order = hand.map(|card| card.uid);
    g.begin_recording();
    assert_eq!(g.picks_remaining(), Some(2));
    let mut batch = g.clone();
    batch.apply_picks(order.to_vec()).unwrap();
    g.apply(Action::Select(order[0])).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.picks_remaining(), Some(1));
    assert!(!g.actions().contains(&Action::Select(order[0])));
    assert!(crate::view::view(&g, Corp, &[])["pickGroup"].is_null());
    g.begin_recording();
    g.apply(Action::Select(order[1])).unwrap();
    for state in [&batch, &g] {
        assert_eq!([state.runner.deck[0].uid, state.runner.deck[1].uid], order);
        let transfers = state
            .activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                crate::Occurrence::HandToDeck(card) => Some(card),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(transfers, [hand[1], hand[0]]);
        assert_ne!(state.runner.deck[0].handle, hand[0].handle);
        assert_eq!(state.picks_remaining(), None);
    }
}

#[test]
fn credit_lock_covers_run_credits_and_ends_on_jack_out() {
    let mut g = table();
    g.bad_pub = 1;
    let pool = g.runner.credits;
    install(&mut g, "rsvp");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(crate::pay::ordinary(&g), pool + 1);
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    assert_eq!(crate::pay::ordinary(&g), 0);
    assert!(crate::pay::debit(&mut g, 1).is_err());
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(crate::pay::ordinary(&g), pool);
}

#[test]
fn temporary_negative_grip_limit_flatlines_only_at_discard() {
    let mut g = table();
    g.runner.core = 4;
    install(&mut g, "gyri_labyrinth");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    let mut g = restore(&g);
    assert_eq!(crate::runner::grip_limit(&g), -1);
    assert!(g.winner.is_none());
    g.discard_step().unwrap();
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn discounted_rez_keeps_the_price_private_and_rechecks_the_credit_alternative() {
    let mut g = table();
    let ice = install(&mut g, "biawak");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.corp.credits = 4;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    g.apply(Continue).unwrap();
    let rez = Action::Rez { uid: ice, cost: 14 };
    assert!(!g.actions().contains(&rez));
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("offworld_office").unwrap();
    agenda.faceup = true;
    let chosen = agenda.uid;
    g.corp.scored.push(agenda);
    g.corp.points = 2;
    let mut wealthy = g.clone();
    wealthy.corp.credits = 14;
    wealthy.apply(rez.clone()).unwrap();
    wealthy.apply(Action::Answer(false)).unwrap();
    assert_eq!((wealthy.corp.points, wealthy.corp.credits), (2, 0));
    assert!(wealthy.piece(ice).unwrap().rezzed);

    g.apply(rez).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(chosen)]);
    assert!(g.apply(Action::Answer(false)).is_err());
    assert!(!g.piece(ice).unwrap().rezzed);
    assert!(
        !crate::view::view(&g, Runner, &[])
            .to_string()
            .contains("biawak")
    );
    g.apply(Action::Select(chosen)).unwrap();
    assert_eq!((g.corp.points, g.corp.credits), (0, 0));
    assert!(g.piece(ice).unwrap().rezzed);
    assert_eq!(g.corp.removed[0].uid, chosen);
}

#[test]
fn mandatory_rez_cost_is_not_waived_by_a_zero_credit_quote() {
    let mut g = table();
    let source = install(&mut g, "bloop");
    g.piece_mut(source).unwrap().rezzed = false;
    let target = install(&mut g, "pulse");
    g.begin_rez(source, 0).unwrap();
    assert_eq!(g.actions(), [Action::Select(target)]);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(target)).unwrap();
    let flips = g
        .activity()
        .events
        .iter()
        .filter_map(|event| match event.fact {
            crate::Occurrence::Derezzed { card, by: Corp, .. } => Some((card.uid, None)),
            crate::Occurrence::Rezzed { card, paid } => Some((card.uid, Some(paid))),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(flips, [(target, None), (source, Some(0))]);
    let ice = g.piece(target).unwrap();
    assert!(!ice.rezzed && ice.runner_seen);
    assert!(g.piece(source).unwrap().rezzed);
}

#[test]
fn run_grants_do_not_modify_the_granting_card_or_later_runs() {
    let mut g = table();
    let inner = install(&mut g, "red_tape");
    let outer = install(&mut g, "sensei");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    assert_eq!(live_subroutines(&g, g.piece(outer).unwrap()).count(), 1);
    assert_eq!(live_subroutines(&g, g.piece(inner).unwrap()).count(), 1);
    let mut g = restore(&g);
    pass(&mut g, Window::EncounterIce);
    let run = active(&g).unwrap();
    assert_eq!(run.ice, Some(inner));
    assert_eq!(run.subs.len(), 2);
    assert!(!run.subs[0].granted && run.subs[1].granted);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(g.run.is_none());
    assert_eq!(live_subroutines(&g, g.piece(inner).unwrap()).count(), 1);
}

#[test]
fn passed_ice_shows_the_broken_grant_until_moving_inward_without_reopening_it() {
    let mut g = table();
    let inner = install(&mut g, "thimblerig");
    let outer = install(&mut g, "sensei");
    let decoder = install(&mut g, "unity");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    let run = active(&g).unwrap();
    assert_eq!(run.ice, Some(inner));
    let grant = g.row_handle(run.row_id(1).unwrap());
    let break_both = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::FullBreak { uid, .. }) if *uid == decoder))
        .unwrap();
    g.apply(break_both).unwrap();
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    assert!(g.actions().contains(&Action::Select(outer)));
    let seen = g.observe(Corp, &g.actions()).unwrap();
    let rows = seen.run.unwrap().ice.unwrap().subs;
    assert_eq!(rows.len(), 2);
    assert!(rows[1].granted && rows.iter().all(|s| s.broken));
    for seat in [Runner, Corp] {
        let v = crate::view::view(&g, seat, &[]);
        let row = &v["servers"][0]["ice"][0]["subs"][1];
        assert_eq!(row["rowId"], grant);
        assert_eq!(row["broken"], true);
    }
    let ice = g.piece(inner).unwrap();
    assert_eq!(live_subroutines(&g, ice).count(), 1);
    g.apply(Action::Answer(false)).unwrap();
    pass(&mut g, Window::JackOut);
    assert_eq!(
        displayed_subroutines(&g, g.piece(inner).unwrap()).count(),
        2
    );
    g.apply(Continue).unwrap();
    let ice = g.piece(inner).unwrap();
    assert_eq!(displayed_subroutines(&g, ice).count(), 1);
    assert_eq!(displayed_subroutines(&g, ice).next().unwrap().0, None);
}

#[test]
fn installed_trash_respects_chooser_and_a_shared_encounter_limit() {
    let mut g = table();
    install(&mut g, "sorocaban_blade");
    let resource = install(&mut g, "daily_casts");
    let hardware = install(&mut g, "pennyshaver");
    let program = install(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectTrash);
    assert_eq!(g.side, Corp);
    assert_eq!(g.actions(), [Action::Select(resource)]);
    let mut g = restore(&g);
    g.apply(Action::Select(resource)).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert!(g.rig.iter().any(|p| p.uid == hardware));
    assert!(g.rig.iter().any(|p| p.uid == program));

    let mut g = table();
    install(&mut g, "lab_dog");
    let hardware = install(&mut g, "pennyshaver");
    install(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectTrash);
    assert_eq!(g.side, Runner);
    assert_eq!(g.actions(), [Action::Select(hardware)]);
    g.apply(Action::Select(hardware)).unwrap();
    assert_eq!(g.corp.discard.last().unwrap().id, id("lab_dog").unwrap());
}

#[test]
fn conditional_rows_see_tags_given_by_the_previous_row() {
    let mut g = table();
    install(&mut g, "hydra");
    let grip = g.runner.hand.len();
    let before = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..12 {
        if g.run.is_none() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert!(g.run.is_none());
    assert_eq!(g.runner.hand.len(), grip);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.corp.credits, before + 5);
}

#[test]
fn threat_prevents_spending_only_while_firing_even_with_bad_publicity() {
    let mut g = table();
    install(&mut g, "attini");
    g.bad_pub = 3;
    g.corp.points = 3;
    let grip = g.runner.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(available(&g), 15);
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.hand.len(), grip - 3);
    assert_eq!(available(&g), 15);
}

#[test]
fn a_firing_uses_the_spending_restriction_of_its_own_ice() {
    for (source, encountered, points, paid) in [
        ("attini", "mycoweb", 3, 0),
        ("attini", "mycoweb", 2, 2),
        ("pup", "attini", 3, 1),
    ] {
        let mut g = table();
        let firing = install(&mut g, source);
        let outer = install(&mut g, encountered);
        g.corp.points = points;
        let forecast =
            crate::observation::row::printed_rows(crate::id(source).unwrap(), Some(g.stats()));
        assert_eq!(
            forecast[0].effect.pay_instead,
            (paid > 0).then_some(i64::from(paid))
        );
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let grip = g.runner.hand.len();
        let pool = g.runner.credits;
        fire_external(&mut g, firing, 0).unwrap();
        g.settle().unwrap();
        if paid > 0 {
            assert_eq!(active(&g).unwrap().phase, Window::IceToll);
            g = restore(&g);
            g.apply(Encounter(Choice::Pay(paid))).unwrap();
        }
        assert_eq!(g.runner.hand.len(), grip - usize::from(paid == 0));
        assert_eq!(g.runner.credits, pool - paid);
        assert_eq!(active(&g).unwrap().ice, Some(outer));
        assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
        assert_eq!(available(&g), g.runner.credits);
    }
}

#[test]
fn a_saved_trace_can_finish_without_charging_to_keep_an_ended_run_alive() {
    for clicks in [1, 3] {
        let mut g = table();
        g.runner.clicks = clicks;
        install(&mut g, "troll");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let corp_pool = g.corp.credits;
        let runner_pool = g.runner.credits;
        g.apply(Action::Bid(1)).unwrap();
        // Older checkpoints could still be awaiting the Runner's bid
        // after a successful jack-out had already ended the run.
        finish_jack(&mut g).unwrap();
        assert_eq!(active(&g).unwrap().phase, Window::RunEnd);
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Bid(1)).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.runner.clicks, clicks - 1);
        assert_eq!(g.corp.credits, corp_pool - 1);
        assert_eq!(g.runner.credits, runner_pool - 1);
        assert!(
            !g.activity()
                .events
                .iter()
                .any(|event| matches!(event.fact, crate::Occurrence::RunEnded { .. }))
        );
    }
}

#[test]
fn jacking_out_expires_pending_encounter_reactions_before_costs_or_penalties() {
    for (clicks, hosts, shields) in [(2, 0, 0), (1, 0, 0), (2, 1, 1), (2, 2, 2)] {
        let mut g = table();
        g.runner.identity.id = id("nero_severn_information_broker").unwrap();
        g.runner.clicks = clicks;
        g.corp.points = 4;
        let ice = install(&mut g, "jaguarundi");
        for _ in 0..shields {
            let shield = install(&mut g, "airbladex_jsrf_ed");
            g.piece_mut(shield).unwrap().power = 1;
        }
        for _ in 0..hosts {
            let mut operation = g.corp.hand.pop().unwrap();
            operation.id = id("eavesdrop").unwrap();
            g.attach_condition(operation, ice).unwrap();
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert!(g.run.is_none(), "{hosts} hosts: {:?}", g.actions());
        assert!(g.rig.iter().all(|shield| shield.power == 1));
        assert_eq!(g.runner.clicks, clicks - 1);
        assert_eq!(g.runner.tags, 0);
    }
}

#[test]
fn waiting_single_and_ordered_reactions_cannot_follow_the_same_ice_to_a_later_encounter() {
    // Isolate the boundary after a Runner reaction has opened but before
    // the queued prevention, ice text and hosted operations can start.
    for copies in 0..=2 {
        let mut g = table();
        g.runner.identity.id = id("nero_severn_information_broker").unwrap();
        g.corp.points = 4;
        let ice = install(&mut g, "jaguarundi");
        for _ in 0..copies {
            let shield = install(&mut g, "airbladex_jsrf_ed");
            g.piece_mut(shield).unwrap().power = 1;
            let mut operation = g.corp.hand.pop().unwrap();
            operation.id = id("eavesdrop").unwrap();
            g.attach_condition(operation, ice).unwrap();
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        assert_eq!(g.prompt.unwrap().source, g.runner.identity.uid);
        let mut g = restore(&g);
        let run = current(&mut g).unwrap();
        run.run_effects_mut().encounters += 1;
        run.encounter_index = run.run_effects().encounters;
        let mut g = restore(&g);
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(active(&g).unwrap().ice, Some(ice));
        assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
        assert!(g.prompt.is_none() && g.runner_pending.is_none(), "{copies}");
        assert!(g.rig.iter().all(|p| p.power == 1));
        assert_eq!((g.runner.clicks, g.runner.tags), (3, 0));
    }
}

#[test]
fn a_legacy_encounter_order_keeps_its_signed_menu_and_can_still_cancel_the_ice() {
    let mut g = table();
    install(&mut g, "tollbooth");
    let first = install(&mut g, "airbladex_jsrf_ed");
    let second = install(&mut g, "airbladex_jsrf_ed");
    for shield in [first, second] {
        g.piece_mut(shield).unwrap().power = 2;
    }
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let signed = |game: &Game| {
        game.actions()
            .iter()
            .map(|action| {
                serde_json::to_vec(&(game.decision_scope(), game.offer_terms(action))).unwrap()
            })
            .collect::<Vec<_>>()
    };
    let mut old = serde_json::to_value(&g).unwrap();
    for t in old["runner_pending"]["Order"]["remaining"]
        .as_array_mut()
        .unwrap()
    {
        assert!(t.as_object_mut().unwrap().remove("encounter").is_some());
    }
    for t in old["queue"]["pending"].as_array_mut().unwrap() {
        t.as_object_mut().unwrap().remove("encounter");
    }
    let legacy = restore(&serde_json::from_value(old).unwrap());
    assert_eq!(legacy.actions(), g.actions());
    assert_eq!(signed(&legacy), signed(&g));
    for mut game in [legacy, restore(&g)] {
        game.apply(Action::Runner(crate::runner::Choice::Order(second)))
            .unwrap();
        let mut game = restore(&game);
        game.apply(Action::Answer(true)).unwrap();
        assert_eq!(game.piece(first).unwrap().power, 2);
        assert_eq!(game.piece(second).unwrap().power, 1);
        assert_eq!(game.runner.credits, 12);
        assert!(game.prompt.is_none());
    }
}

#[test]
fn nested_encounters_with_the_same_ice_resume_the_outer_entry_exactly_once() {
    let mut g = table();
    let ice = install(&mut g, "tollbooth");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(g.runner.credits, 9);
    // Force another encounter before the previous entry resolves. The
    // caller remains live but must wait until its own priority returns.
    forced::encounter_ice(&mut g, ice).unwrap();
    let parent = active(&g).unwrap().encounter_owner();
    forced::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    assert!(!parent.is_current(&g));
    assert_eq!(g.runner.credits, 6);
    let mut g = restore(&g);
    forced::resume(&mut g).unwrap();
    g.settle().unwrap();
    assert!(parent.is_current(&g));
    assert_eq!(g.runner.credits, 3);
    let mut g = restore(&g);
    forced::resume(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, 3);
}

#[test]
fn an_external_stop_cannot_resume_when_the_same_ice_is_encountered_again() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    forced::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    let parent = active(&g).unwrap().encounter_owner();
    let original = g.actions();
    // Outside a run, the separately fired end instruction exits only
    // the inner encounter. Its firing cannot retain a second return.
    forced::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    fire_external(&mut g, ice, 0).unwrap();
    g.settle().unwrap();
    assert!(parent.is_current(&g));
    assert_eq!(g.actions(), original);

    let mut g = restore(&g);
    forced::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    assert!(!parent.is_current(&g));
    let mut g = restore(&g);
    // The next ordinary row at this depth must fire, returning to the
    // parent once, then returning to the original off-run action.
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(parent.is_current(&g));
    assert_eq!(g.actions(), original);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(g.run.is_none());
    assert_eq!((g.phase, g.side), (Phase::Action, Runner));
}

#[test]
fn a_nested_toll_on_the_same_ice_restores_the_callers_choice_and_priority() {
    for record in [false, true] {
        for manual in [false, true] {
            let mut g = table();
            let ice = install(&mut g, "data_ward");
            configure(&mut g, [manual; 2]);
            if record {
                g.begin_recording();
            }
            g.apply(Action::Run("hq".into())).unwrap();
            pass(&mut g, Window::ApproachIce);
            if g.side == Runner {
                g.apply(Continue).unwrap();
            }
            assert_eq!(g.side, Corp);
            let clicks = g.runner.clicks;
            let pool = g.runner.credits;
            // Park an ability's click toll in Corp priority, then exercise
            // the ice's own three-credit entry toll inside the same run.
            encounter::offer_clicks(&mut g, ice, 1, trace7_cards::ice::Penalty::EndRun).unwrap();
            let parent = active(&g).unwrap().entry_question().unwrap();
            let offer = g.actions();
            forced::encounter_ice(&mut g, ice).unwrap();
            g.settle().unwrap();
            let inner = active(&g).unwrap().entry_question().unwrap();
            assert_ne!(parent, inner);
            assert!(g.has_run_continuation());
            assert_eq!((parent.1, parent.2), (inner.1, inner.2));
            let child = active(&g).unwrap().encounter_owner();
            for mut g in [g.clone(), restore(&g)] {
                g.apply(Encounter(Choice::Pay(3))).unwrap();
                assert!(child.is_current(&g));
                assert_eq!((g.runner.clicks, g.runner.credits), (clicks, pool - 3));
                let mut g = restore(&g);
                forced::resume(&mut g).unwrap();
                assert!(!g.has_run_continuation());
                assert_eq!(g.actions(), offer);
                let mut g = restore(&g);
                g.apply(Encounter(Choice::Spend(1))).unwrap();
                let r = active(&g).unwrap();
                assert_eq!((r.phase, g.side), (Window::ApproachIce, Corp));
                assert_eq!((g.runner.clicks, g.runner.credits), (clicks - 1, pool - 3));
                assert!(r.caller_boundary().is_none());
            }
        }
    }
}

#[test]
fn a_pre_frame_save_parks_the_outer_toll_before_a_child_asks_its_own() {
    use trace7_cards::ice::Penalty;
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    if g.side == Runner {
        g.apply(Continue).unwrap();
    }
    let clicks = g.runner.clicks;
    encounter::offer_clicks(&mut g, ice, 1, Penalty::EndRun).unwrap();
    forced::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();

    // Previous readers kept the return in the Run's shared slot.
    let mut old = serde_json::to_value(&g).unwrap();
    // A present answer cannot be parked against a different instruction
    // or a caller that does not exist. The older absent slot is legal.
    for (key, value) in [
        ("phase", serde_json::to_value(Window::Break).unwrap()),
        ("depth", serde_json::json!(g.boundary().depth() + 1)),
    ] {
        let mut invalid = old.clone();
        invalid["run"]["forced"][0][key] = value;
        let mut invalid: Game = serde_json::from_value(invalid).unwrap();
        assert_eq!(
            invalid.bind("production-rules", ["starter"; 2]),
            Err("Invalid suspended decision")
        );
    }
    old["run"]["forced"][0]
        .as_object_mut()
        .unwrap()
        .remove("answer");
    old["run"]["toll_resume"] = serde_json::to_value((Window::ApproachIce, Corp)).unwrap();
    let mut old = restore(&serde_json::from_value(old).unwrap());
    assert!(old.has_run_continuation());
    assert_eq!(old.actions(), g.actions());
    encounter::offer_clicks(&mut old, ice, 2, Penalty::EndRun).unwrap();
    old.apply(Encounter(Choice::Spend(2))).unwrap();
    let mut old = restore(&old);
    forced::resume(&mut old).unwrap();
    old.apply(Encounter(Choice::Spend(1))).unwrap();
    assert_eq!(
        (active(&old).unwrap().phase, old.side),
        (Window::ApproachIce, Corp)
    );
    assert_eq!(old.runner.clicks, clicks - 3);
}

#[test]
fn a_trace_that_bypasses_ice_or_ends_the_run_expires_its_entry_cost() {
    for bid in [0, 4] {
        let mut g = table();
        install(&mut g, "security_nexus");
        install(&mut g, "tollbooth");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        g.apply(Action::Answer(true)).unwrap();
        g.apply(Action::Bid(0)).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Bid(bid)).unwrap();
        assert_eq!(g.runner.credits, 12 - bid);
        if bid == 0 {
            assert_eq!(g.runner.tags, 1);
            assert!(g.run.is_none());
        } else {
            assert_eq!(g.runner.tags, 0);
            assert!(active(&g).unwrap().bypassed.is_some());
        }
    }
}

#[test]
fn declining_or_preventing_a_jack_out_keeps_the_encounter_cost() {
    for prevent in [false, true] {
        let mut g = table();
        g.runner.identity.id = id("nero_severn_information_broker").unwrap();
        g.corp.points = 4;
        install(&mut g, "jaguarundi");
        if prevent {
            let mut agenda = g.corp.hand.pop().unwrap();
            agenda.id = id("labyrinthine_servers").unwrap();
            agenda.faceup = true;
            agenda.power = 1;
            g.corp.scored.push(agenda);
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        g.apply(Action::Answer(prevent)).unwrap();
        if prevent {
            assert_eq!(g.side, Corp);
            g = restore(&g);
            g.apply(Action::Answer(true)).unwrap();
            assert_eq!(g.corp.scored[0].power, 0);
        }
        assert_eq!(active(&g).unwrap().phase, Window::EncounterToll);
        let mut g = restore(&g);
        g.apply(Encounter(Choice::Spend(1))).unwrap();
        assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
        assert_eq!(g.runner.clicks, 2);
        assert_eq!(g.runner.tags, 0);
    }
}

#[test]
fn click_tolls_resume_at_priority_on_entry_and_next_row_after_firing() {
    let mut g = table();
    install(&mut g, "jaguarundi");
    g.corp.points = 4;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterToll);
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Spend(1))).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.runner.clicks, 2);
    let mut g = table();
    install(&mut g, "pulse");
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::IceToll);
    assert_eq!(g.runner.credits, 11);
    let fired = g
        .activity()
        .events
        .iter()
        .rfind(|e| matches!(e.fact, crate::Occurrence::Fired { .. }))
        .unwrap()
        .id;
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Encounter(Choice::Spend(1))).unwrap();
    let paid: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.fact,
                crate::Occurrence::Clicks {
                    side: Runner,
                    amount: -1,
                    spent: true
                }
            )
        })
        .collect();
    assert_eq!(paid.len(), 1);
    assert!(matches!(paid[0].origin.cause, crate::Cause::Subroutine(_)));
    assert_eq!(paid[0].parent, Some(fired));
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert_eq!(g.runner.clicks, 2);
}

#[test]
fn repeat_demand_rechecks_payment_after_the_selected_target_leaves_play() {
    let mut g = table();
    let source = install(&mut g, "fairchild_1_0");
    let target = install(&mut g, "magnum_opus");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::PayOrTrash);
    assert_eq!(
        g.actions(),
        [Encounter(Choice::Pay(1)), Encounter(Choice::TrashOwn)]
    );
    g.apply(Encounter(Choice::TrashOwn)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(target)]);
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(active(&g).unwrap().ice, Some(source));
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert!(g.rig.is_empty());
    assert_eq!(g.runner.credits, 11);
}

#[test]
fn losing_jack_out_survives_the_source_leaving_play() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    install(&mut g, "whirlpool");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    assert!(active(&g).unwrap().run_effects().no_jack_out);
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(inner));
}

fn awakening_center(g: &mut Game, rezzed: bool) -> Uid {
    let center = install(g, "awakening_center");
    crate::test_support::hosted_ice(g, center, "eli_1_0", rezzed)
}

#[test]
fn a_hosted_bioroid_can_supply_a_copied_row_but_never_a_route_position() {
    use trace7_cards::ice::CopyScope;
    use trace7_cards::selection::RunInstruction::ChooseBypass;

    let mut g = table();
    let hosted = awakening_center(&mut g, true);
    let outer = install(&mut g, "wormhole");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::CopyIce(CopyScope::Other));
    assert_eq!(g.actions(), [Action::Select(hosted)]);
    assert_eq!(instructions::protectors(&g).collect::<Vec<_>>(), [outer]);
    let mut bypass = Vec::new();
    instructions::options(&g, ChooseBypass, &mut bypass);
    assert_eq!(bypass, [Action::Select(outer)]);

    g.apply(Action::Select(hosted)).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().ice, Some(outer));
    assert_eq!(active(&g).unwrap().focus, Some(hosted));
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    assert!(g.run.is_none());
    assert!(g.piece(hosted).unwrap().host.is_some());
}

#[test]
fn derezzing_a_hosted_bioroid_removes_its_types_from_mother_goddess() {
    use crate::corp_extra::orders::Choice::Amount;

    let mut g = table();
    let hosted = awakening_center(&mut g, true);
    let mirror = install(&mut g, "mother_goddess");
    assert!(g.ice_has_type(g.piece(mirror).unwrap(), "bioroid"));
    let event = g.runner.hand[0].uid;
    g.runner.hand[0].id = id("brute_force_hack").unwrap();
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid, .. } if *uid == event))
        .unwrap();
    g.apply(play).unwrap();
    g.apply(Action::CorpChoice(Amount(3))).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(hosted)]);
    g.apply(Action::Select(hosted)).unwrap();
    assert_eq!((g.runner.clicks, g.runner.credits), (2, 9));
    assert!(!g.piece(hosted).unwrap().rezzed);
    assert!(!g.ice_has_type(g.piece(mirror).unwrap(), "bioroid"));
}

#[test]
fn immolation_script_can_decline_or_trash_a_matching_hosted_copy() {
    let mut g = table();
    let hosted = awakening_center(&mut g, true);
    let event = g.runner.hand[0].uid;
    g.runner.hand[0].id = id("immolation_script").unwrap();
    for print in ["eli_1_0", "offworld_office"] {
        let mut p = g.corp.deck.pop().unwrap();
        p.id = id(print).unwrap();
        p.faceup = true;
        g.corp.discard.push(p);
    }
    let target = g.corp.discard[0].uid;
    g.apply(Action::Play {
        uid: event,
        cost: 0,
    })
    .unwrap();
    let pick = Encounter(Choice::Archives(target));
    for _ in 0..15 {
        if g.actions().contains(&pick) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    g.apply(pick).unwrap();
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert!(declined.piece(hosted).unwrap().host.is_some());
    g.apply(Action::Select(hosted)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == hosted));
}

#[test]
fn reverb_prices_the_unrezzed_hosted_copy_without_adding_another_layer() {
    let mut g = table();
    awakening_center(&mut g, false);
    let uid = install(&mut g, "reverb");
    g.piece_mut(uid).unwrap().rezzed = false;
    g.corp.credits = 3;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().position, 1);
    g.apply(Continue).unwrap();
    g.apply(Action::Rez { uid, cost: 3 }).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert!(g.piece(uid).unwrap().rezzed);
}

#[test]
fn run_strength_grants_snapshot_even_unrezzed_ice_but_skip_later_installs() {
    let mut g = table();
    let hosted = awakening_center(&mut g, false);
    let inner = install(&mut g, "ice_wall");
    g.piece_mut(inner).unwrap().rezzed = false;
    install(&mut g, "red_tape");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    g.piece_mut(inner).unwrap().rezzed = true;
    g.piece_mut(hosted).unwrap().rezzed = true;
    let later = install(&mut g, "ice_wall");
    assert_eq!(strength(&g, hosted), Some(7));
    assert_eq!(strength(&g, inner), Some(4));
    assert_eq!(strength(&g, later), Some(1));
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(strength(&g, inner), Some(1));
    assert_eq!(strength(&g, hosted), Some(4));
}

#[test]
fn repeated_tolls_resume_at_the_next_row_and_only_offer_affordable_payments() {
    use trace7_cards::ice::Penalty;

    let mut g = table();
    install(&mut g, "pup");
    g.runner.credits = 1;
    let grip = g.runner.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::IceToll);
    let pay = Encounter(Choice::Pay(1));
    let suffer = Encounter(Choice::Resolve(Penalty::NetDamage(1)));
    assert_eq!(g.actions(), [pay.clone(), suffer.clone()]);
    let mut paid = restore(&g);
    paid.apply(pay.clone()).unwrap();
    assert_eq!(active(&paid).unwrap().phase, Window::Movement);
    assert_eq!(paid.runner.credits, 0);
    assert_eq!(paid.runner.hand.len(), grip - 1);
    g.apply(suffer).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::IceToll);
    assert!(active(&g).unwrap().subs.iter().all(|s| s.fired));
    let mut resumed = restore(&g);
    resumed.apply(pay).unwrap();
    assert_eq!(active(&resumed).unwrap().phase, Window::Movement);
    assert_eq!(resumed.runner.credits, 0);
    assert_eq!(resumed.runner.hand.len(), grip - 1);
}

#[test]
fn encounter_grants_keep_their_initial_grip_count_as_damage_is_dealt() {
    let mut g = table();
    let uid = install(&mut g, "komainu");
    let count = g.runner.hand.len();
    assert!(count > 1);
    assert_eq!(live_subroutines(&g, g.piece(uid).unwrap()).count(), 0);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(live_subroutines(&g, g.piece(uid).unwrap()).count(), count);
    let mut g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.discard.len(), count);
    assert!(g.runner.hand.is_empty() && g.winner.is_none());
}

#[test]
fn rez_quotes_count_only_other_qualifying_ice_and_spend_the_quoted_cost() {
    let mut g = table();
    install(&mut g, "enigma");
    let other = install(&mut g, "ice_wall");
    let uid = install(&mut g, "reverb");
    g.piece_mut(uid).unwrap().rezzed = false;
    g.piece_mut(other).unwrap().rezzed = false;
    g.corp.credits = 3;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    g.apply(Continue).unwrap();
    let rez = Action::Rez { uid, cost: 3 };
    assert_eq!(g.side, Corp);
    assert!(g.actions().contains(&rez));
    g.apply(rez).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert!(g.piece(uid).unwrap().rezzed);
}

#[test]
fn an_entry_decision_finishes_before_a_hosted_trace_can_spend_the_same_credits() {
    use trace7_cards::ice::Penalty;
    for (print, window, choice, credits, tags) in [
        ("data_ward", Window::EncounterToll, Choice::Pay(3), 3, 0),
        (
            "data_ward",
            Window::EncounterToll,
            Choice::Resolve(Penalty::Tag),
            6,
            1,
        ),
        ("funhouse", Window::Enter, Choice::TakeTags(1), 6, 1),
    ] {
        let mut g = table();
        let ice = install(&mut g, print);
        let mut operation = g.corp.hand.pop().unwrap();
        operation.id = id("eavesdrop").unwrap();
        g.attach_condition(operation, ice).unwrap();
        g.runner.credits = 6;
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, window);
        let mut g = restore(&g);
        assert_eq!(g.side, Runner);
        g.apply(Encounter(choice)).unwrap();
        assert_eq!((g.runner.credits, g.runner.tags), (credits, tags));
        assert_eq!(g.side, Corp);
        g.apply(Action::Bid(0)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.side, Runner);
        assert!(g.actions().contains(&Action::Bid(credits)));
        assert!(!g.actions().contains(&Action::Bid(credits + 1)));
        g.apply(Action::Bid(3)).unwrap();
        assert_eq!((g.runner.credits, g.runner.tags), (credits - 3, tags));
        assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
        assert!(g.actions().contains(&Continue));
    }
}

#[test]
fn older_saves_finish_a_nested_trace_before_rechecking_the_pending_entry_cost() {
    use trace7_cards::ice::Penalty;
    let mut g = table();
    let ice = install(&mut g, "data_ward");
    g.runner.credits = 6;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterToll);
    // Older games could already be bidding over the unanswered toll.
    let mut operation = g.corp.hand.pop().unwrap();
    operation.id = id("eavesdrop").unwrap();
    g.attach_condition(operation, ice).unwrap();
    g.trigger_conditions(ice, Event::HostEncountered).unwrap();
    g.settle().unwrap();
    g.apply(Action::Bid(2)).unwrap();
    for (bid, tags) in [(3, 1), (5, 0)] {
        let mut g = restore(&g);
        g.apply(Action::Bid(bid)).unwrap();
        let mut g = restore(&g);
        assert_eq!((g.runner.credits, g.runner.tags), (6 - bid, tags));
        let pay = Encounter(Choice::Pay(3));
        let decline = Encounter(Choice::Resolve(Penalty::Tag));
        if bid == 3 {
            assert_eq!(g.actions(), [pay.clone(), decline]);
            g.apply(pay).unwrap();
            assert_eq!(g.runner.credits, 0);
        } else {
            assert_eq!(g.actions(), [decline.clone()]);
            assert!(g.apply(pay).is_err());
            g.apply(decline).unwrap();
            assert_eq!(g.runner.credits, 1);
        }
        assert_eq!(g.runner.tags, 1);
        assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
    }
}

#[test]
fn resumed_entry_costs_check_clicks_and_distinguish_paying_from_accepting_tags() {
    use trace7_cards::ice::Penalty;
    let mut g = table();
    g.corp.points = 4;
    install(&mut g, "jaguarundi");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterToll);
    assert!(g.actions().contains(&Encounter(Choice::Spend(1))));
    g.runner.clicks = 0;
    let mut g = restore(&g);
    let tag = Encounter(Choice::Resolve(Penalty::Tag));
    assert_eq!(g.actions(), [tag.clone()]);
    g.apply(tag).unwrap();
    assert_eq!(g.runner.tags, 1);

    for print in ["funhouse", "data_raven"] {
        let mut g = table();
        install(&mut g, print);
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Enter);
        g.runner.identity.id = id("jesminder_sareen_girl_behind_the_curtain").unwrap();
        let mut g = restore(&g);
        assert!(g.cannot_pay_tag());
        if print == "funhouse" {
            assert_eq!(g.actions(), [Encounter(Choice::EndRun)]);
        } else {
            g.apply(Encounter(Choice::AcceptTag(1))).unwrap();
            assert_eq!(g.runner.tags, 0);
            assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
        }
    }
}

#[test]
fn entry_tolls_restore_priority_before_firing_and_only_ask_when_affordable() {
    let mut g = table();
    install(&mut g, "data_ward");
    g.runner.credits = 3;
    let mut broke = g.clone();
    broke.runner.credits = 2;
    for game in [&mut g, &mut broke] {
        game.apply(Action::Run("hq".into())).unwrap();
    }
    pass(&mut g, Window::EncounterToll);
    let mut paid = restore(&g);
    paid.apply(Encounter(Choice::Pay(3))).unwrap();
    assert_eq!(active(&paid).unwrap().phase, Window::EncounterIce);
    assert_eq!(paid.runner.credits, 0);
    assert_eq!(paid.runner.tags, 0);
    pass(&mut paid, Window::Movement);
    pass(&mut broke, Window::EncounterIce);
    assert_eq!(broke.runner.tags, 1);
    assert_eq!(broke.runner.credits, 2);
}

#[test]
fn resolving_a_repeated_card_owned_row_keeps_the_correct_ordinal_after_recovery() {
    let mut g = table();
    install(&mut g, "errand_boy");
    let credits = g.corp.credits;
    let hand = g.corp.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Fire);
    for answer in [true, false, true] {
        assert_eq!(g.side, Corp);
        assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
        g = restore(&g);
        g.apply(Action::Answer(answer)).unwrap();
    }
    assert_eq!(g.corp.credits, credits + 2);
    assert_eq!(g.corp.hand.len(), hand + 1);
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn consecutive_install_rows_only_offer_cards_with_a_legal_destination() {
    let mut g = table();
    install(&mut g, "architect");
    g.runner.hand[0].id = id("unscheduled_maintenance").unwrap();
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid, .. } if *uid == g.runner.hand[0].uid))
        .unwrap();
    g.apply(play).unwrap();
    while g.actions().contains(&Continue) {
        g.apply(Continue).unwrap();
    }
    g.corp.deck[0].id = id("ice_wall").unwrap();
    let first = g.corp.deck[0].uid;
    g.corp.hand[0].id = id("tollbooth").unwrap();
    let blocked = g.corp.hand[0].uid;
    let mut asset = g.corp.hand.pop().unwrap();
    asset.id = id("pad_campaign").unwrap();
    let allowed = asset.uid;
    g.corp.discard.push(asset);
    g.apply(Action::Run("hq".into())).unwrap();
    while g.actions().contains(&Continue) {
        g.apply(Continue).unwrap();
    }
    g.apply(Action::Select(first)).unwrap();
    g.apply(Action::Install {
        uid: first,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Install);
    let mut decline = restore(&g);
    assert!(!decline.actions().contains(&Action::Select(blocked)));
    assert_eq!(
        decline.actions(),
        [Action::Select(allowed), Encounter(Choice::Decline)]
    );
    decline.apply(Encounter(Choice::Decline)).unwrap();
    assert_eq!(active(&decline).unwrap().phase, Window::Movement);
    assert!(decline.corp.discard.iter().any(|p| p.uid == allowed));
    g.apply(Action::Select(allowed)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid: allowed,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert_eq!(g.server("remote2").unwrap().root[0].uid, allowed);
}

#[test]
fn mandatory_archives_install_skips_an_empty_selection_and_recovers_old_prompts() {
    let mut g = table();
    install(&mut g, "crick");
    let mut card = g.corp.hand.pop().unwrap();
    card.id = id("ice_wall").unwrap();
    let uid = card.uid;
    g.corp.discard.push(card);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut blocked = restore(&g);
    current(&mut blocked).unwrap().run_effects_mut().no_install = true;
    pass(&mut blocked, Window::Movement);
    assert!(blocked.corp.discard.iter().any(|p| p.uid == uid));

    pass(&mut g, Window::Install);
    assert_eq!(g.actions(), [Action::Select(uid)]);
    // An earlier build could stop here even while installation was prohibited.
    current(&mut g).unwrap().run_effects_mut().no_install = true;
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Encounter(Choice::Decline)]);
    g.apply(Encounter(Choice::Decline)).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert!(g.corp.discard.iter().any(|p| p.uid == uid));
}

#[test]
fn free_install_from_archives_preserves_the_discount_until_server_selection() {
    let mut g = table();
    install(&mut g, "drafter");
    let mut target = g.corp.hand.pop().unwrap();
    target.id = id("ice_wall").unwrap();
    let uid = target.uid;
    g.corp.discard.push(target);
    g.corp.credits = 0;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Fire);
    g.apply(Action::Answer(false)).unwrap();
    g.manual_windows = [false; 2];
    g.apply(Action::Select(uid)).unwrap();
    let g = restore(&g);
    assert!(g.actions().contains(&Action::Install {
        uid,
        server: Some("hq".into()),
        cost: 0,
    }));
}

#[test]
fn a_free_encounter_install_only_skips_an_uncontested_destination() {
    // engine/installPlan.ts installDestination. The optional choice of a
    // card is separate from the forced destination of an asset.
    let mut g = table();
    install(&mut g, "drafter");
    let mut asset = g.corp.hand.pop().unwrap();
    asset.id = id("pad_campaign").unwrap();
    let uid = asset.uid;
    g.corp.discard.push(asset);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Fire);
    g.manual_windows = [false; 2];
    g.apply(Action::Select(uid)).unwrap();
    assert!(g.actions().contains(&Encounter(Choice::Decline)));
    let mut manual = restore(&g);
    manual.manual_windows = [true; 2];
    for state in [&mut g, &mut manual] {
        state.apply(Action::Select(uid)).unwrap();
    }
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert_eq!(g.side, Runner);
    assert_eq!(active(&manual).unwrap().phase, Window::InstallAt);
    let destination = Action::Install {
        uid,
        server: Some("new".into()),
        cost: 0,
    };
    assert_eq!(manual.actions(), [destination.clone()]);
    manual.apply(destination).unwrap();
    for state in [&g, &manual] {
        assert_eq!(state.server("remote1").unwrap().root[0].uid, uid);
        assert_eq!(active(state).unwrap().phase, Window::Movement);
        assert_eq!(state.side, Runner);
    }
    assert_eq!(g.corp.credits, manual.corp.credits);
}

#[test]
fn rez_observers_count_themselves_and_only_matching_subsequent_rezzes() {
    let mut g = table();
    let first = install(&mut g, "echo");
    let second = install(&mut g, "echo");
    let unrelated = install(&mut g, "ice_wall");
    for uid in [first, second, unrelated] {
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    for uid in [first, unrelated, second] {
        g.rez(uid, 0).unwrap();
        g.settle().unwrap();
        if uid == second {
            assert_eq!(g.trigger_order(), [first, second]);
            g = restore(&g);
            g.apply(Action::Select(second)).unwrap();
        } else {
            assert!(g.trigger_order().is_empty());
        }
    }
    for (uid, expected) in [(first, 2), (second, 1)] {
        let p = g.piece(uid).unwrap();
        assert_eq!(live_subroutines(&g, p).count(), expected);
    }
}

#[test]
fn trashing_the_stack_is_one_batch_before_the_ice_leaves_play() {
    let mut g = table();
    let uid = install(&mut g, "aimor");
    g.runner.deck.truncate(2);
    let top: Vec<_> = g.runner.deck.iter().map(|p| p.uid).collect();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    assert!(g.runner.deck.is_empty());
    assert_eq!(g.runner_state.this_turn.first_trash, Some((g.serial, top)));
    assert!(g.runner.discard.iter().all(|p| p.faceup));
    assert_eq!(g.corp.discard.last().unwrap().uid, uid);
    assert_eq!(active(&g).unwrap().passed, 0);
}

#[test]
fn ice_waits_for_the_trashed_cards_reaction_before_ending_the_run() {
    let mut g = table();
    install(&mut g, "diviner");
    g.runner.hand.truncate(1);
    g.runner.hand[0].id = id("strike_fund").unwrap();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(g.runner.hand.is_empty());
    assert_eq!(active(&g).unwrap().phase, Window::Fire);
    let credits = g.runner.credits;
    for accept in [false, true] {
        let mut fork = restore(&g);
        fork.apply(Action::Runner(crate::runner::Choice::Confirm(accept)))
            .unwrap();
        assert_eq!(fork.runner.credits, credits + 2 * i16::from(accept));
        assert!(fork.run.is_none());
    }
}

#[test]
fn damage_follow_up_uses_only_the_first_card_lost_to_that_hit() {
    let mut g = table();
    let uid = install(&mut g, "diviner");
    let Subroutine::Damage(hit) = live_subroutines(&g, g.piece(uid).unwrap())
        .next()
        .unwrap()
        .instruction
    else {
        panic!("Expected a damage subroutine")
    };
    let mut report = trace7_cards::behavior::DamageReport::default();
    assert!(!hit.ends_run(&report));
    report
        .trashed
        .extend([id("jailbreak").unwrap(), id("sure_gamble").unwrap()]);
    assert!(!hit.ends_run(&report));
    report.trashed.reverse();
    assert!(hit.ends_run(&report));
}

#[test]
fn optional_install_uses_its_printed_zones_after_recovery() {
    for (ice, archives, prompt) in [
        ("scatter_field", false, "Install a card"),
        ("ansel_1_0", true, "Install from HQ or Archives?"),
    ] {
        let mut g = table();
        install(&mut g, ice);
        let mut card = g.corp.hand.pop().unwrap();
        card.id = id("nico_campaign").unwrap();
        let discard = card.uid;
        g.corp.discard.push(card);
        g.corp.hand[0].id = id("tithe").unwrap();
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Install);
        let g = restore(&g);
        let menu = g.actions();
        assert_eq!(g.side, Corp);
        assert!(menu.contains(&Action::Select(g.corp.hand[0].uid)));
        assert_eq!(menu.contains(&Action::Select(discard)), archives);
        assert!(menu.contains(&Encounter(Choice::Decline)));
        assert_eq!(
            crate::view::view(&g, Corp, &menu)["promptMessage"]["key"],
            prompt
        );
        assert!(
            crate::view::view(&g, Runner, &menu)["actions"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn ichi_skips_facedown_programs_but_an_unrestricted_trash_can_select_their_slot() {
    for ice in ["ichi_1_0", "tyr"] {
        let mut g = table();
        install(&mut g, ice);
        let hidden = install(&mut g, "cleaver");
        g.piece_mut(hidden).unwrap().faceup = false;
        let visible = install(&mut g, "mimic");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::SelectTrash);
        let mut g = restore(&g);
        let menu = g.actions();
        let seen = g.observe(Corp, &menu).unwrap();
        if ice == "ichi_1_0" {
            assert_eq!(menu, [Action::Select(visible)]);
            assert_eq!(seen.offers[0].id, Some(id("mimic").unwrap()));
            assert!(g.apply(Action::Select(hidden)).is_err());
            g.apply(Action::Select(visible)).unwrap();
            // The second trash subroutine has no target. Move straight to the trace.
            assert!(g.actions().contains(&Action::Bid(0)));
            assert!(g.rig.iter().any(|p| p.uid == hidden && !p.faceup));
        } else {
            assert_eq!(menu, [Action::Select(hidden), Action::Select(visible)]);
            assert_eq!(seen.offers[0].id, None);
            assert_eq!(seen.offers[0].card, Some(g.uid(hidden)));
            g.apply(Action::Select(hidden)).unwrap();
            assert!(g.runner.discard.iter().any(|p| p.uid == hidden));
        }
    }
}

#[test]
fn installed_trash_filters_programs_and_preserves_the_pending_payout() {
    for (ice, programs_only, gain) in [("bumi_1_0", true, 0), ("tyr", false, 3)] {
        let mut g = table();
        install(&mut g, ice);
        let program = install(&mut g, "cleaver");
        let hardware = install(&mut g, "pennyshaver");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::SelectTrash);
        let mut g = restore(&g);
        let menu = g.actions();
        assert!(menu.contains(&Action::Select(program)));
        assert_eq!(menu.contains(&Action::Select(hardware)), !programs_only);
        let before = g.corp.credits;
        g.apply(Action::Select(if programs_only {
            program
        } else {
            hardware
        }))
        .unwrap();
        assert_eq!(g.corp.credits, before + gain);
    }
}

#[test]
fn ice_alternatives_bind_the_cost_and_fallback_across_restore() {
    let mut g = table();
    let ice = install(&mut g, "kamali_1_0");
    let target = install(&mut g, "daily_casts");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let hand = g.runner.hand.len();
    fire_external(&mut g, ice, 0).unwrap();
    g.settle().unwrap();
    let decline = Encounter(Choice::Decline);
    assert_eq!(g.actions(), [Action::Select(target), decline.clone()]);
    let mut paid = restore(&g);
    paid.apply(Action::Select(target)).unwrap();
    assert!(paid.runner.discard.iter().any(|p| p.uid == target));
    assert_eq!((paid.runner.hand.len(), paid.runner.core), (hand, 0));

    let mut refused = restore(&g);
    refused.apply(decline.clone()).unwrap();
    assert!(refused.rig.iter().any(|p| p.uid == target));
    assert_eq!(
        (refused.runner.hand.len(), refused.runner.core),
        (hand - 1, 1)
    );

    let terms = serde_json::to_vec(&g.offer_terms(&decline)).unwrap();
    let mut changed = restore(&g);
    let rule = current(&mut changed).unwrap().trash.as_mut().unwrap();
    if let trace7_cards::ice::TrashChoice::WithTargets { otherwise, .. } = &mut rule.alternative {
        *otherwise = trace7_cards::ice::OnDecline::Damage(trace7_cards::behavior::Damage::Core, 2);
    }
    assert_ne!(
        terms,
        serde_json::to_vec(&changed.offer_terms(&decline)).unwrap()
    );
}

#[test]
fn ice_alternatives_skip_a_lost_target_after_the_first_mode() {
    let mut g = table();
    let ice = install(&mut g, "bloodletter");
    let target = install(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    fire_external(&mut g, ice, 0).unwrap();
    g.settle().unwrap();
    assert_eq!(
        g.actions(),
        [Encounter(Choice::TrashProgram), Encounter(Choice::Mill(2))]
    );
    let deck = g.runner.deck.len();
    let mut mill = restore(&g);
    mill.apply(Encounter(Choice::Mill(2))).unwrap();
    assert_eq!(mill.runner.deck.len(), deck - 2);
    assert!(mill.rig.iter().any(|p| p.uid == target));

    // The selected mode can no longer trash a program. Do not substitute
    // a different mode, or open a mandatory picker with no legal answer.
    g.trash_by(Runner, target).unwrap();
    let mut g = restore(&g);
    g.apply(Encounter(Choice::TrashProgram)).unwrap();
    assert_eq!(g.runner.deck.len(), deck);
    assert!(
        g.run
            .as_ref()
            .is_none_or(|r| r.phase != Window::SelectTrash)
    );
    assert!(!g.actions().is_empty());
}

#[test]
fn hush_keeps_printed_callbacks_without_restoring_non_subroutine_triggers() {
    for (print, blank) in [
        ("mausolus", true),
        ("congratulations", true),
        ("congratulations", false),
    ] {
        let mut g = table();
        let ice = install(&mut g, print);
        if blank {
            let hush = install(&mut g, "hush");
            g.piece_mut(hush).unwrap().host = Some(ice);
        }
        g.runner.hand.truncate(1);
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let mut g = restore(&g);
        let pool = (g.corp.credits, g.runner.credits);
        g.begin_recording();
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        assert_eq!(active(&g).unwrap().phase, Window::Movement);
        if print == "mausolus" {
            assert_eq!(g.corp.credits, pool.0 + 1);
            assert!(g.runner.hand.is_empty());
            assert_eq!(g.runner.tags, 1);
            let events = &g.activity().events;
            let fired = events
                .iter()
                .find(|e| matches!(e.fact, crate::Occurrence::Fired { index: 2, .. }))
                .unwrap();
            let tag = events
                .iter()
                .find(|e| matches!(e.fact, crate::Occurrence::Tags { delta: 1, .. }))
                .unwrap();
            assert_eq!(tag.parent, Some(fired.id));
            assert_eq!(tag.origin, fired.origin);
        } else {
            // Its printed row pays both players. Only the separate ability
            // for passing the ice is suppressed.
            assert_eq!(g.corp.credits, pool.0 + if blank { 2 } else { 3 });
            assert_eq!(g.runner.credits, pool.1 + 1);
        }
    }
}

#[test]
fn hush_preserves_the_printed_advance_subroutine_but_removes_its_host_as_a_target() {
    for (blank, other_target) in [(false, false), (true, false), (true, true)] {
        let mut g = table();
        let other = install(
            &mut g,
            if other_target {
                "ice_wall"
            } else {
                "kessleroid"
            },
        );
        let ice = install(&mut g, "syailendra");
        if blank {
            let hush = install(&mut g, "hush");
            g.piece_mut(hush).unwrap().host = Some(ice);
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        assert_eq!(active(&g).unwrap().ice, Some(ice));
        current(&mut g).unwrap().subs[1].broken = true;
        let mut g = restore(&g);
        let grip = g.runner.hand.len();
        let credits = g.runner.credits;
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        if !blank || other_target {
            let target = if blank { other } else { ice };
            assert_eq!(g.side, Corp);
            assert_eq!(g.actions(), [Action::Select(target), Action::Answer(false)]);
            g = restore(&g);
            g.apply(Action::Select(target)).unwrap();
            assert_eq!(g.piece(target).unwrap().advancement, 1);
        }
        assert_eq!(g.piece(ice).unwrap().advancement, if blank { 0 } else { 1 });
        assert_eq!(g.runner.credits, credits);
        assert_eq!(g.runner.hand.len(), grip - 1);
        assert_eq!(active(&g).unwrap().phase, Window::Movement);
    }
}

#[test]
fn external_end_the_run_cannot_trigger_run_stop_prevention_on_its_own() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let shield = install(&mut g, "lucky_charm");
    g.this_turn.successful.push("hq".into());
    fire_external(&mut g, ice, 0).unwrap();
    g.settle().unwrap();
    assert!(g.run.is_none());
    assert!(g.prompt.is_none());
    assert!(g.runner_pending.is_none());
    assert!(g.rig.iter().any(|p| p.uid == shield));
}

#[test]
fn run_only_prevention_checks_the_run_not_the_external_firing_frame() {
    for running in [false, true] {
        let mut g = table();
        g.runner.tags = 3;
        let shield = install(&mut g, "airbladex_jsrf_ed");
        g.piece_mut(shield).unwrap().power = 3;
        let ice = install(&mut g, "doomscroll");
        if running {
            g.apply(Action::Run("hq".into())).unwrap();
            pass(&mut g, Window::EncounterIce);
        }
        let grip = g.runner.hand.len();
        fire_external(&mut g, ice, 2).unwrap();
        g.settle().unwrap();
        assert_eq!(g.prevention.is_some(), running);
        assert_eq!(g.runner.hand.len(), grip - if running { 0 } else { 2 });
        assert_eq!(g.piece(shield).unwrap().power, 3);
    }
}

#[test]
fn ice_alternatives_require_the_full_stack_amount_before_offering_a_choice() {
    for amount in 1_u8..=3 {
        let index = u16::from(amount - 1);
        let mut g = table();
        let ice = install(&mut g, "mlinzi");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let hand = g.runner.hand.len();
        let mut short = restore(&g);
        short.runner.deck.truncate(usize::from(amount));
        fire_external(&mut short, ice, index).unwrap();
        short.settle().unwrap();
        assert_eq!(short.runner.hand.len(), hand - usize::from(amount));
        assert_eq!(short.runner.deck.len(), usize::from(amount));

        fire_external(&mut g, ice, index).unwrap();
        g.settle().unwrap();
        assert_eq!(
            g.actions(),
            [
                Encounter(Choice::Mill(amount + 1)),
                Encounter(Choice::TakeDamage(amount)),
            ]
        );
        let mut g = restore(&g);
        g.apply(Encounter(Choice::TakeDamage(amount))).unwrap();
        assert_eq!(g.runner.hand.len(), hand - usize::from(amount));
    }
}

#[test]
fn subroutine_sequence_pays_once_after_protection_with_the_original_cause() {
    use crate::runner::Choice::{Pass, Pick};
    let mut g = table();
    let ice = install(&mut g, "tyr");
    let shield = install(&mut g, "sacrificial_construct");
    let target = install(&mut g, "cleaver");
    let before = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.begin_recording();
    fire_external(&mut g, ice, 1).unwrap();
    g.settle().unwrap();
    let firing = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Fired { copied: true, .. }))
        .unwrap();
    assert_eq!(g.corp.credits, before);
    let mut pick = restore(&g);
    pick.apply(Action::Select(target)).unwrap();
    assert_eq!(pick.corp.credits, before);
    for protect in [true, false] {
        let mut next = restore(&pick);
        next.begin_recording();
        next.apply(Action::Runner(if protect { Pick(target) } else { Pass }))
            .unwrap();
        assert_eq!(next.rig.iter().any(|p| p.uid == target), protect);
        assert_eq!(next.rig.iter().any(|p| p.uid == shield), !protect);
        assert_eq!(next.corp.credits, before + 3);
        let credits = next
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, crate::Occurrence::Credits(t) if t.side == Corp))
            .map(|e| (e.origin, e.parent))
            .collect::<Vec<_>>();
        assert_eq!(credits, [(firing.origin, Some(firing.id))]);
    }
}

#[test]
fn subroutine_sequence_skips_an_empty_pick_but_still_resolves_its_tail() {
    let mut g = table();
    install(&mut g, "tithonium");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn subroutine_sequence_never_trashes_the_firing_source_twice() {
    let mut g = table();
    let ice = install(&mut g, "lab_dog");
    let target = install(&mut g, "pennyshaver");
    let row = live_subroutines(&g, g.piece(ice).unwrap()).next().unwrap();
    // The source was trashed as part of the effect that fires the row.
    g.trash_by(Corp, ice).unwrap();
    fire_captured(&mut g, ice, 0, row).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(target)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == target));
    assert!(g.corp.discard.iter().any(|p| p.uid == ice));
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Trash { card, .. } if card.uid == ice))
    );
}

#[test]
fn mandatory_encounter_payment_resumes_without_replaying_the_encounter() {
    let mut g = table();
    install(&mut g, "tollbooth");
    g.runner.credits = 3;
    g.bad_pub = 2;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(
        g.actions(),
        [Action::Funding(2), Action::Funding(1), Action::Funding(0)]
    );
    assert_eq!(g.runner.credits, 3);
    for run_spent in [0, 2] {
        let mut paid = restore(&g);
        paid.apply(Action::Funding(run_spent)).unwrap();
        assert_eq!(paid.runner.credits, run_spent);
        assert_eq!(active(&paid).unwrap().credits, 2 - run_spent);
        assert_eq!(active(&paid).unwrap().phase, Window::EncounterIce);
        assert!(paid.funding.is_none());
        assert!(paid.actions().contains(&Continue));
    }
}

#[test]
fn unaffordable_encounter_ends_before_breaking_without_partial_payment() {
    let mut g = table();
    install(&mut g, "tollbooth");
    install(&mut g, "unity");
    g.runner.credits = 2;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    while g.run.is_some() {
        assert!(g.actions().contains(&Continue));
        assert_ne!(active(&g).unwrap().phase, Window::EncounterIce);
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.runner.credits, 2);
}

#[test]
fn a_runner_grip_reveal_does_not_consume_the_corps_first_reveal() {
    use crate::corp_extra::orders::Choice as CorpChoice;
    for ice in ["engram_flush", "peeping_tom"] {
        let mut g = table();
        g.corp.identity.id = id("hyoubu_institute_absolute_clarity").unwrap();
        install(&mut g, ice);
        let credits = g.corp.credits;
        g.apply(Action::Run("hq".into())).unwrap();
        let choose = Action::CorpChoice(CorpChoice::Type(Kind::Hardware));
        while !g.actions().contains(&choose) {
            g.apply(Continue).unwrap();
        }
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(choose).unwrap();
        pass(&mut g, Window::Movement);
        let reveals: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                crate::Occurrence::Reveal { side, .. } => Some(side),
                _ => None,
            })
            .collect();
        assert_eq!(
            reveals,
            vec![Runner; if ice == "engram_flush" { 2 } else { 1 }]
        );
        assert_eq!(g.corp.credits, credits);
        g.reveal_grip_by_corp();
        assert_eq!(g.corp.credits, credits + 1);
    }
}

#[test]
fn chosen_type_adds_a_separate_nonrecursive_damage_packet_per_hit() {
    use crate::corp_extra::orders::Choice as CorpChoice;
    for (kind, n) in [(Kind::Event, 6), (Kind::Hardware, 3)] {
        let mut g = table();
        install(&mut g, "saisentan");
        while g.runner.hand.len() < 7 {
            g.runner.hand.push(g.runner.deck.pop().unwrap());
        }
        g.apply(Action::Run("hq".into())).unwrap();
        let choose = Action::CorpChoice(CorpChoice::Type(kind));
        while !g.actions().contains(&choose) {
            g.apply(Continue).unwrap();
        }
        g.apply(choose).unwrap();
        let mut g = restore(&g);
        assert_eq!(
            crate::view::view(&g, Side::Runner, &[])["choices"][0]["valueMessage"]["key"],
            kind.name()
        );
        pass(&mut g, Window::Movement);
        assert!(crate::view::view(&g, Side::Runner, &[])["choices"].is_null());
        assert_eq!(g.runner.hand.len(), 7 - n);
    }
}

#[test]
fn advanced_ice_selects_both_victims_before_committing_either_trash() {
    let mut g = table();
    let source = install(&mut g, "colossus");
    let program = install(&mut g, "magnum_opus");
    let resource = install(&mut g, "daily_casts");
    g.piece_mut(source).unwrap().advancement = 3;
    g.apply(Action::Run("hq".into())).unwrap();
    while !g.actions().contains(&Action::Select(program)) {
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.runner.tags, 2);
    g.apply(Action::Select(program)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.rig.len(), 2);
    assert_eq!(g.actions(), [Action::Select(resource)]);
    g.apply(Action::Select(resource)).unwrap();
    assert!(g.rig.is_empty());
}

#[test]
fn expend_search_moves_each_revealed_copy_and_shuffles_even_after_a_skip() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
    g.corp.hand[0].id = id("tocsin").unwrap();
    let uid = g.corp.hand[0].uid;
    g.corp.deck[0].id = id("palisade").unwrap();
    let barrier = g.corp.deck[0].uid;
    g.corp.deck[1].id = id("tithe").unwrap();
    let sentry = g.corp.deck[1].uid;
    let before = g.random_index;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    // Both the revealed HQ cost and its reactions finish before the search.
    assert!(g.corp.discard.iter().any(|p| p.uid == uid && p.faceup));
    assert_eq!(g.corp.identity.power, 1);
    assert_eq!(
        g.actions(),
        [Action::Select(barrier), Action::Answer(false)]
    );
    g.apply(Action::Select(barrier)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.random_index, before);
    assert!(g.corp.hand.iter().any(|p| p.uid == barrier));
    assert_eq!(g.actions(), [Action::Select(sentry), Action::Answer(false)]);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.random_index > before);
    assert!(g.corp.deck.iter().any(|p| p.uid == sentry));
    assert_eq!(g.corp.identity.power, 1);
}

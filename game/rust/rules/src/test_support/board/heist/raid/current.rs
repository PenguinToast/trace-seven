//! Historical scripts are replayed from recorded states. New decisions on
//! their routes use the present board, gear, score thresholds and clocks.
use super::super::super::{identity::copy, roots::install};
use super::super::systems::{controlled, end_turn, finale};
use super::*;
use trace7_heist::{SIGNATURES, System, setup::Central};

fn gear(h: &Attempt) -> [crate::PrintId; 2] {
    let list = h.loadout.equipment(&h.route);
    [
        list[0],
        list.iter()
            .copied()
            .find(|&p| h.loadout.gear_for(&h.route, [list[0], p]).is_ok())
            .unwrap(),
    ]
}

#[test]
fn every_signature_keeps_the_scouted_list_and_public_pins_until_headquarters() {
    for (i, signature) in SIGNATURES.into_iter().enumerate() {
        let security = (i % 3 + 1) as u8;
        let mut h = first(i as u64 + 1, signature, security);
        let initial = deal(&h, "one heist");
        let mut total = 0;
        loop {
            let d = deal(&h, "one heist");
            assert_eq!(d.corp.cards, initial.corp.cards);
            assert_eq!(d.corp.identity, initial.corp.identity);
            assert_eq!(d.runner.cards.values().sum::<u8>(), 30);
            for p in std::iter::once(&h.loadout.signature).chain(&h.loadout.loot) {
                let count = if p.name() == "jeitinho" { 3 } else { 2 };
                assert_eq!(d.runner.cards[p], count);
            }
            let step = h.route.stage;
            let hand = [
                h.loadout.signature,
                h.loadout.preset(h.route.job).unwrap()[0],
            ];
            assert_eq!(d.setup.runner.hand, hand);
            if let Some(&newest) = h.loadout.loot.last() {
                // The player can now retain the signature or name the most
                // recent pickup as lead. The support pin stays in both hands.
                let mut changed = h.clone();
                changed.loadout.lead = Some(newest);
                let changed_deal = deal(&changed, "one heist");
                assert_eq!(changed_deal.runner.cards, d.runner.cards);
                let alternate = board("one heist", changed, changed_deal);
                assert_eq!(alternate.game.runner.hand[0].id, newest);
                assert_eq!(alternate.game.runner.hand[1].id, hand[1]);
            }
            let intel = d.setup.heist_intel.clone();
            let mut b = board("one heist", h.clone(), d);
            assert_eq!(raid(&b)["intel"], json!([]));
            assert_eq!(
                b.game.runner.hand[..2]
                    .iter()
                    .map(|p| p.id)
                    .collect::<Vec<_>>(),
                hand
            );
            if h.route.job == Job::Hq {
                assert_eq!(b.game.goal_for(Runner), 7);
                let paid = h
                    .route
                    .sites
                    .iter()
                    .filter(|s| s.result == Some(Off))
                    .count() as i16;
                assert_eq!(
                    b.game.runner.credits,
                    7 + 3 * paid + 3 * i16::from(h.route.local_lift())
                );
                for lane in [Central::Hq, Central::Rd] {
                    let guard = b
                        .game
                        .server(lane.name())
                        .unwrap()
                        .ice
                        .first()
                        .map(|p| p.id);
                    assert_eq!(h.scouts[&lane], guard);
                }
                let defended = b
                    .game
                    .servers
                    .iter()
                    .filter(|s| !s.ice.is_empty() && s.id != "remote1")
                    .map(|s| s.id.as_str())
                    .collect::<Vec<_>>();
                assert_eq!(defended.len(), usize::from(security - 1));
                assert!(
                    defended
                        .iter()
                        .all(|s| ["hq", "rd", "archives"].contains(s))
                );
                break;
            }
            b.kind("keep");
            b.until_action();
            assert_eq!(
                (b.game.active, b.game.turn, b.game.runner.clicks),
                (Runner, 1, 4)
            );
            assert!(b.game.rig.is_empty());
            let central = if step == 1 { Central::Rd } else { Central::Hq };
            // This opening fixture carries only a guard report. An actual
            // breach would separately add a response marker and might move
            // an additional outer guard, exercised in the response tests.
            let guard = &intel.as_ref().unwrap().guards;
            h.scouts.insert(
                central,
                match central {
                    Central::Rd => guard.rd,
                    Central::Hq => guard.hq,
                },
            );
            if step == 1 {
                assert_eq!(h.scouts.keys().copied().collect::<Vec<_>>(), [Central::Rd]);
            }
            h = next(h, Off, None);
            total += 1;
            assert!(total <= 3);
        }
    }
}

#[test]
fn older_central_reports_still_identify_the_guards_but_the_finale_has_a_real_scoring_remote() {
    let mut h = at(2, STARTER, 3, Job::Lab, None);
    let initial = deal(&h, "old game");
    h.report(
        initial.setup.heist_intel.as_ref().unwrap(),
        &[Central::Hq, Central::Rd],
    );
    assert!(h.dossier.plan.is_some() && h.dossier.ice.is_some());
    h = hq(h);
    let last = deal(&h, "old game");
    for lane in [Central::Hq, Central::Rd] {
        let actual = last
            .setup
            .servers
            .iter()
            .find(|s| s.id == lane.name())
            .unwrap()
            .ice
            .first()
            .copied();
        assert_eq!(actual, h.scouts[&lane]);
    }
    assert!(
        last.setup
            .servers
            .iter()
            .any(|s| s.id == "remote1" && s.root.is_some())
    );
}

#[test]
fn previously_chosen_equipment_must_still_be_legal_for_the_same_scouted_deck() {
    let h = at(4, "swift", 2, Job::Warehouse, None);
    let initial = deal(&h, "legacy clinic");
    let mut end = hq(h);
    end.loadout.kit_count = Some(1);
    let pair = gear(&end);
    end.loadout.gear = Some(pair);
    let last = deal(&end, "legacy clinic");
    assert_eq!(last.corp.cards, initial.corp.cards);
    assert!(last.corp.cards.values().all(|&n| n <= 3));
    assert_eq!(last.setup.rig, pair);
    assert!(end.loadout.gear_for(&end.route, pair).is_ok());
    assert!(
        end.loadout
            .gear_for(&end.route, [pair[0], id("cacophony").unwrap()])
            .is_err()
    );
}

#[test]
fn a_third_debrief_opens_current_trials_even_on_a_resumed_route() {
    for (n, trial) in [(2, false), (5, true)] {
        let mut h = first(n, STARTER, 1);
        h.offer_trial("no trial");
        let p = h.route.current().unwrap().trial;
        assert_eq!(p.is_some(), trial);
        h.offer_trial("reopened");
        assert_eq!(h.route.current().unwrap().trial, p);
    }
}

#[test]
fn a_central_sweep_is_private_and_the_last_click_can_complete_three_assassination_agendas() {
    let mut h = hq(first(2, STARTER, 2));
    h.loadout.loot = vec![id("jeitinho").unwrap()];
    let mut b = controlled(h);
    for _ in 0..2 {
        let mut p = copy(&mut b, "jeitinho");
        p.faceup = true;
        b.game.runner.scored.push(p);
    }
    hand(&mut b, "jeitinho");
    hand(&mut b, "deep_dive");
    end_turn(&mut b);
    for server in ["archives", "rd"] {
        breach(&mut b, server);
    }
    assert_eq!(raid(&b)["centralRuns"], json!(["rd", "archives"]));
    assert!(frame(&b, Corp)["heist"].get("centralRuns").is_none());
    breach(&mut b, "hq");
    b.card("jeitinho");
    end_turn(&mut b);
    assert_eq!(b.game.reason.as_deref(), Some("jeitinho"));
    assert_eq!(b.game.runner.points, 0);
}

#[test]
fn an_installed_jeitinho_scores_at_turn_end_after_a_deep_dive_steal() {
    let mut b = controlled(hq(first(2, "jeitinho", 2)));
    install(&mut b, "jeitinho", "");
    hand(&mut b, "deep_dive");
    end_turn(&mut b);
    for server in ["hq", "rd", "archives"] {
        breach(&mut b, server);
    }
    top(&mut b, "send_a_message");
    top(&mut b, "hedge_fund");
    b.card("deep_dive");
    b.card("send_a_message");
    finish(&mut b);
    end_turn(&mut b);
    assert!(
        b.game
            .runner
            .scored
            .iter()
            .any(|p| p.id.name() == "jeitinho")
    );
    assert!(b.game.runner.points > 0);
    assert_eq!(raid(&b)["centralRuns"], json!([]));
}

#[test]
fn ice_discounts_require_a_live_finale_upgrade_and_apply_to_both_installs() {
    for (mut b, reduction) in [
        (controlled(first(1, STARTER, 3)), 0),
        (finale(&[], &[]), 0),
        (finale(&[], &[System::Capacitor]), 1),
    ] {
        let a = install(&mut b, "palisade", "hq");
        let c = install(&mut b, "palisade", "rd");
        b.game.corp.credits = 10;
        for uid in [a, c] {
            let cost = b.game.ice_rez_cost(piece(&b, uid)).unwrap();
            assert_eq!(cost, 3 - reduction);
            b.game.rez(uid, cost).unwrap();
            b.game.settle().unwrap();
        }
        assert_eq!(b.game.corp.credits, 4 + 2 * reduction);
        end_turn(&mut b);
        assert_eq!(b.game.ice_rez_cost(piece(&b, a)), Some(3 - reduction));
    }
}

#[test]
fn the_success_check_repeats_each_turn_under_control_of_the_finale_upgrade() {
    let mut b = finale(&[], &[System::Slipstream]);
    for succeeded in [false, true, false] {
        end_turn(&mut b);
        let before = b.game.corp.credits;
        if succeeded {
            breach(&mut b, "archives");
        }
        end_turn(&mut b);
        assert_eq!(b.game.corp.credits, before + if succeeded { 0 } else { 2 });
    }
}

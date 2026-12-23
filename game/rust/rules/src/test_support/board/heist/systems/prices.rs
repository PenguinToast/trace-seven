use super::super::super::roots::{choose_action, has};
use super::*;
use crate::Action;
use trace7_cards::behavior::Damage;
use trace7_heist::Ice::{self, Barrier, CodeGate, Sentry};

#[test]
fn each_scatter_field_shows_only_its_local_modifier_and_the_grid_after_restore() {
    let two = next(first(5, "swift", 1), Off, None);
    let target = two
        .route
        .next()
        .into_iter()
        .find(|s| s.grid == Some(Barrier))
        .unwrap()
        .job;
    let three = next(two, Off, Some(target));
    let mut b = controlled(next(three, Off, None));
    let rd = live(&mut b, "scatter_field", "rd");
    let hq = live(&mut b, "scatter_field", "hq");
    install(&mut b, "rime", "hq");
    let b = b.reopen();
    let view = frame(&b, Runner);
    for (uid, lane, delta) in [(rd, "rd", 4), (hq, "hq", 0)] {
        let mut modifiers = vec![];
        let total = run::with_sources(&b.game, piece(&b, uid), |source, amount| {
            modifiers.push((
                match source {
                    run::StrengthSource::Server(_, server) => server.to_string(),
                    run::StrengthSource::Finale(kind) => kind.to_string(),
                    _ => panic!("unexpected strength source"),
                },
                amount,
            ))
        });
        assert_eq!(total, Some(delta + 3));
        assert_eq!(
            modifiers,
            [(lane.to_string(), delta), ("Code gates".into(), 3)]
        );
        let ice = server(&view, lane)["ice"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "scatter_field")
            .unwrap();
        let amounts: Vec<_> = ice["strengthSources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["amount"].as_i64().unwrap())
            .collect();
        assert_eq!(amounts, [i64::from(delta), 3]);
    }
    let hidden = server(&view, "hq")["ice"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p.get("id").is_none())
        .unwrap();
    assert!(hidden.get("strengthSources").is_none());
}

#[test]
fn a_lost_job_still_diverts_the_grid_only_after_the_last_raid() {
    assert!(
        first(1, "swift", 1)
            .route
            .sites
            .iter()
            .all(|s| s.grid.is_none())
    );
    let two = next(first(2, "swift", 1), Off, None);
    assert!(two.route.grid_shift().is_none());
    let names = |ice: Ice| match ice {
        Barrier => "palisade",
        CodeGate => "whitespace",
        Sentry => "ballista",
    };
    let ends = two.route.next();
    assert_eq!(ends.len(), 2);
    assert_ne!(ends[0].grid, ends[1].grid);
    for i in 0..2 {
        let cut = ends[i].grid.unwrap();
        let boosted = ends[1 - i].grid.unwrap();
        let three = next(two.clone(), Off, Some(ends[i].job));
        assert_eq!(three.route.grid_shift(), Some((cut, boosted)));
        let mut prep = controlled(three.clone());
        let uid = install(&mut prep, names(cut), "hq");
        assert_eq!(
            run::strength(&prep.game, uid),
            piece(&prep, uid).id.card().strength
        );
        for result in [Lost, Off] {
            let end = next(three.clone(), result, None);
            assert_eq!(end.route.grid_shift(), Some((cut, boosted)));
            let voltage = i16::from(end.route.control()[0].contains(&Voltage));
            let mut b = controlled(end);
            for class in [Barrier, CodeGate, Sentry] {
                let uid = install(&mut b, names(class), "hq");
                let change = if class == cut {
                    -3
                } else if class == boosted {
                    3
                } else {
                    0
                };
                let printed = piece(&b, uid).id.card().strength.unwrap();
                assert_eq!(
                    run::strength(&b.game, uid),
                    Some(printed + change + voltage)
                );
            }
        }
    }
}

#[test]
fn haven_uses_final_grip_size_and_crosslink_checks_the_actual_archives_breach() {
    let mut b = ready(&[Haven], &[]);
    assert_eq!(b.game.hand_limit(Runner), 7);
    assert_eq!(b.game.hand_limit(Corp), 5);
    let before = b.game.runner.credits;
    let mut usual = ready(&[], &[]);
    end_turn(&mut usual);
    end_turn(&mut b);
    let income = usual.game.runner.credits - before;
    assert_eq!(b.game.runner.credits, before + income + 2);
    end_turn(&mut b);
    b.game.damage(1, Damage::Net).unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.runner.hand.len(), 4);
    end_turn(&mut b);
    assert_eq!(b.game.runner.credits, before + income * 2 + 2);
    let mut other = ready(&[], &[Haven, Crosslink]);
    let due = |b: &Board| systems(b)["endCredits"].clone();
    assert_eq!(due(&other), json!({"haven":0,"crosslink":2}));
    other.game.damage(3, Damage::Net).unwrap();
    other.game.settle().unwrap();
    assert_eq!(due(&other), json!({"haven":2,"crosslink":2}));
    accesses(&mut other, Archives);
    assert_eq!(due(&other), json!({"haven":2,"crosslink":0}));
    let before = other.game.corp.credits;
    end_turn(&mut other);
    assert_eq!(other.game.corp.credits, before + 2);
}

fn trash(b: &mut Board, lane: &str) {
    start_run(b, lane);
    resolve(b, |_, a| a["access"] == "trash")
}

#[test]
fn reserve_cell_checks_low_pool_then_expires_and_reduces_only_ice_rez_costs() {
    let mut b = finale(&[Capacitor], &[]);
    let target = install(&mut b, "nico_campaign", "new");
    let lane = site(&b, target);
    end_turn(&mut b);
    b.game.runner.credits = 3;
    make_run(&mut b, "rd", false);
    assert_eq!(used(&b), json!([]));
    b.game.runner.credits = 2;
    trash(&mut b, &lane);
    assert!(has(&b.game.corp.discard, target));
    assert_eq!(b.game.runner.credits, 2);
    assert_eq!(used(&b), json!(["capacitor"]));
    start_run(&mut b, "rd");
    assert_eq!(b.game.run.as_ref().unwrap().credits, 0);
    resolve(&mut b, |_, _| false);
    let mut other = finale(&[], &[Capacitor]);
    let start = other.game.corp.credits;
    for (name, lane, cumulative) in [("palisade", "hq", 2), ("nico_campaign", "new", 4)] {
        let uid = install(&mut other, name, lane);
        let cost = other
            .game
            .discounted_rez_cost(piece(&other, uid), 0)
            .unwrap();
        assert_eq!(cost, 2);
        other.game.rez(uid, cost).unwrap();
        other.game.settle().unwrap();
        assert_eq!(other.game.corp.credits, start - cumulative);
    }
}

#[test]
fn reserve_cell_checks_after_the_event_cost_before_tailwind_pays() {
    for remaining in [2, 3] {
        let mut b = ready(&[Slipstream, Capacitor], &[]);
        b.game.runner.credits = remaining + 1;
        let uid = hand(&mut b, "tread_lightly");
        choose_action(&mut b, Action::Play { uid, cost: 1 });
        let mut saw = false;
        resolve(&mut b, |b, _| {
            if let Some(run) = &b.game.run {
                saw = true;
                assert_eq!(b.game.runner.credits, remaining + 4);
                assert_eq!(run.credits, if remaining == 2 { 3 } else { 0 });
            }
            false
        });
        assert!(saw);
        assert_eq!(b.game.runner.credits, remaining + 4);
        let systems = used(&b);
        let systems = systems.as_array().unwrap();
        assert_eq!(systems.contains(&json!("capacitor")), remaining == 2);
        assert!(systems.contains(&json!("slipstream")));
    }
}

fn trash_top(b: &mut Board, name: &str) {
    let uid = top(b, name);
    b.game.begin_recording();
    run::breach_server(&mut b.game, Rd, false).unwrap();
    resolve(b, |_, a| a["access"] == "trash");
    assert!(has(&b.game.corp.discard, uid));
}

#[test]
fn express_pays_on_the_second_distinct_breach_in_time_to_trash_the_accessed_card() {
    let mut b = ready(&[Express], &[]);
    b.game.runner.credits = 2;
    accesses(&mut b, Hq);
    accesses(&mut b, Hq);
    assert_eq!(b.game.runner.credits, 2);
    trash_top(&mut b, "regolith_mining_license");
    assert_eq!(b.game.runner.credits, 1);
    accesses(&mut b, Archives);
    assert_eq!(b.game.runner.credits, 1);
}

#[test]
fn missed_breaches_pay_independently_even_when_a_successful_run_changes_server() {
    let mut b = ready(&[], &[Switchboard, Index]);
    let beatriz = on_rig(&mut b, "beatriz_friere_gonzalez");
    let payment = |b: &mut Board, amount: i16| {
        let due = systems(b)["endCredits"].clone();
        assert_eq!(
            due["index"].as_i64().unwrap() + due["switchboard"].as_i64().unwrap(),
            i64::from(amount)
        );
        let credits = b.game.corp.credits;
        end_turn(b);
        assert_eq!(b.game.corp.credits, credits + amount);
        end_turn(b);
    };
    payment(&mut b, 2);
    ability(&mut b, beatriz, 0);
    resolve(&mut b, |_, _| false);
    payment(&mut b, 1);
    accesses(&mut b, Rd);
    accesses(&mut b, Hq);
    payment(&mut b, 0);
}

#[test]
fn perimeter_rewards_only_the_first_protected_remote_run_and_expires() {
    let mut b = finale(&[Perimeter, Salvage], &[]);
    let first = install(&mut b, "regolith_mining_license", "new");
    let second = install(&mut b, "regolith_mining_license", "new");
    let open = install(&mut b, "regolith_mining_license", "new");
    let a = site(&b, first);
    let c = site(&b, second);
    let clear = site(&b, open);
    install(&mut b, "palisade", &a);
    for _ in 0..3 {
        install(&mut b, "palisade", &c);
    }
    end_turn(&mut b);
    b.game.runner.credits = 0;
    make_run(&mut b, "hq", false);
    make_run(&mut b, &clear, false);
    assert_eq!(used(&b), json!([]));
    assert!(b.game.installed().any(|p| p.uid == open));
    trash(&mut b, &a);
    assert!(has(&b.game.corp.discard, first));
    assert_eq!(b.game.runner.credits, 0);
    trash(&mut b, &c);
    assert!(b.game.installed().any(|p| p.uid == second));
    end_turn(&mut b);
    end_turn(&mut b);
    trash(&mut b, &c);
    assert!(has(&b.game.corp.discard, second));
}

#[test]
fn scrap_yard_and_demolisher_stack_but_trash_costs_cannot_be_negative() {
    let mut b = ready(&[Salvage], &[]);
    on_rig(&mut b, "demolisher");
    b.game.runner.credits = 0;
    for name in ["regolith_mining_license", "nico_campaign"] {
        trash_top(&mut b, name);
        assert_eq!(b.game.runner.credits, 1);
    }
}

#[test]
fn voltage_and_perimeter_stack_in_remote_strength_sources_and_runner_voltage_only_boosts_breakers()
{
    let mut b = finale(&[], &[Voltage, Perimeter]);
    let central = install(&mut b, "palisade", "hq");
    assert_eq!(run::strength(&b.game, central), Some(3));
    let remote = install(&mut b, "palisade", "new");
    let mut amounts = vec![];
    let total = run::with_sources(&b.game, piece(&b, remote), |source, n| {
        let key = match source {
            run::StrengthSource::Printed => "palisade",
            run::StrengthSource::Card(p) => p.name(),
            _ => panic!("unexpected strength contributor"),
        };
        amounts.push((key, n));
    });
    assert_eq!(total, Some(7));
    assert_eq!(
        amounts,
        [
            ("palisade", 2),
            ("heist_upgrade_voltage", 1),
            ("heist_upgrade_perimeter", 2)
        ]
    );
    let cleaver = on_rig(&mut b, "cleaver");
    assert_eq!(run::strength(&b.game, cleaver), Some(3));
    let mut r = finale(&[Voltage], &[]);
    let ice = install(&mut r, "palisade", "new");
    assert_eq!(run::strength(&r.game, ice), Some(4));
    let breaker = on_rig(&mut r, "cleaver");
    assert_eq!(run::strength(&r.game, breaker), Some(5));
}

#[test]
fn express_reduces_only_server_one_and_offworld_office_still_awards_credits() {
    let mut b = finale(&[], &[Express]);
    let one = install(&mut b, "offworld_office", "new");
    let two = install(&mut b, "offworld_office", "new");
    edit(&mut b, one).advancement = 2;
    edit(&mut b, two).advancement = 2;
    let scoreable = |b: &Board, uid| b.game.actions().contains(&Action::Score(uid));
    assert!(!scoreable(&b, one));
    let pass_window = |b: &mut Board| {
        for _ in 0..6 {
            if b.game.actions().contains(&Action::Credit)
                || b.game.actions().contains(&Action::Score(one))
            {
                return;
            }
            b.kind("continue");
        }
        panic!("stalled after Corp action: {:?}", b.offers());
    };
    pass_window(&mut b);
    b.kind("credit");
    pass_window(&mut b);
    choose_action(&mut b, Action::Advance(two));
    pass_window(&mut b);
    assert!(!scoreable(&b, two));
    choose_action(&mut b, Action::Advance(one));
    pass_window(&mut b);
    assert!(scoreable(&b, one));
    let before = b.game.corp.credits;
    choose_action(&mut b, Action::Score(one));
    assert_eq!(b.game.corp.points, 2);
    assert_eq!(b.game.corp.credits, before + 7);
}

#[test]
fn scrap_yard_counts_occupied_remotes_once_each_and_skips_ice_only_servers() {
    let mut b = finale(&[], &[Salvage]);
    let nico = install(&mut b, "nico_campaign", "new");
    let lane = site(&b, nico);
    install(&mut b, "manegarm_skunkworks", &lane);
    install(&mut b, "palisade", "new");
    install(&mut b, "nico_campaign", "new");
    end_turn(&mut b);
    let before = b.game.corp.credits;
    end_turn(&mut b);
    assert_eq!(b.game.corp.credits, before + 2);
}

#[test]
fn backup_draws_once_for_a_batch_then_recharges_for_a_steal_on_the_next_turn() {
    let mut b = finale(&[Backup], &[]);
    let asset = install(&mut b, "nico_campaign", "new");
    let lane = site(&b, asset);
    let upgrade = install(&mut b, "manegarm_skunkworks", &lane);
    end_turn(&mut b);
    let fire = on_rig(&mut b, "light_the_fire");
    let initial = b.game.runner.deck.len();
    let card = hand(&mut b, "palisade");
    b.game.trash_unpreventable(Corp, card).unwrap();
    resolve(&mut b, |_, _| false);
    assert_eq!(b.game.runner.deck.len(), initial);
    ability(&mut b, fire, 0);
    resolve(&mut b, |_, a| a["server"] == lane);
    assert!(has(&b.game.corp.discard, asset));
    assert!(has(&b.game.corp.discard, upgrade));
    assert_eq!(b.game.runner.deck.len(), initial - 2);
    top(&mut b, "offworld_office");
    accesses(&mut b, Rd);
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(b.game.runner.deck.len(), initial - 2);
    end_turn(&mut b);
    end_turn(&mut b);
    top(&mut b, "offworld_office");
    accesses(&mut b, Rd);
    assert_eq!(b.game.runner.points, 4);
    assert_eq!(b.game.runner.deck.len(), initial - 4);
}

#[test]
fn pantograph_can_install_a_card_drawn_from_backup_on_the_same_steal() {
    let mut b = ready(&[Backup], &[]);
    on_rig(&mut b, "pantograph");
    let casts = top(&mut b, "daily_casts");
    top(&mut b, "offworld_office");
    b.game.begin_recording();
    run::breach_server(&mut b.game, Rd, false).unwrap();
    resolve(&mut b, |_, a| {
        a["id"] == "daily_casts" || a["access"] == "steal"
    });
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(piece(&b, casts).id, id("daily_casts").unwrap());
    assert!(b.game.installed().any(|p| p.uid == casts));
    assert_eq!(used(&b), json!(["backup"]));
}

#[test]
fn corp_backup_ignores_runner_trashes_hits_once_per_turn_and_can_be_prevented() {
    let mut b = ready(&[], &[Backup]);
    let grip = b.game.runner.hand.len();
    let card = hand(&mut b, "palisade");
    b.game.trash_unpreventable(Runner, card).unwrap();
    resolve(&mut b, |_, _| false);
    assert_eq!(b.game.runner.hand.len(), grip);
    for _ in 0..2 {
        top(&mut b, "offworld_office");
        accesses(&mut b, Rd);
        assert_eq!(b.game.runner.hand.len(), grip - 1);
    }
    assert_eq!(b.game.runner.discard.len(), 1);
    assert_eq!(used(&b), json!(["backup"]));
    end_turn(&mut b);
    end_turn(&mut b);
    let shield = on_rig(&mut b, "airbladex_jsrf_ed");
    top(&mut b, "offworld_office");
    start_run(&mut b, "rd");
    resolve(&mut b, |_, a| {
        a["access"] == "steal" || (a["pickPurpose"] == "preventDamage" && a["mode"] == 1)
    });
    assert_eq!(piece(&b, shield).power, 2);
    assert_eq!(b.game.runner.hand.len(), grip - 1);
}

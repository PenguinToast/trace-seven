//! Regression cases reduced from interleaved play, payment and run effects.
use super::{liberation::remote, vantage::top, *};
use crate::{Occurrence, pay, prevention::After};
use trace7_cards::behavior::Damage;

fn corp(g: &mut Game) {
    g.side = Corp;
    g.active = Corp;
    g.phase = Phase::Action;
    g.combined = true;
}
fn install(g: &mut Game, uid: Uid, server: Option<&str>) {
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid:p,server:s,..} if *p==uid && s.as_deref()==server))
        .unwrap_or_else(|| panic!("not installable {uid}: {:?}", g.actions()));
    g.apply(a).unwrap();
}

#[test]
fn hackerspace_funds_both_distinct_uniques_then_loses_its_hand_bonus_when_one_leaves() {
    let mut g = table();
    let host = rig(&mut g, "hackerspace");
    let a = add(&mut g, "mystic_maemi");
    let b = add(&mut g, "avgustina_ivanovskaya");
    g.runner.credits = 0;
    for id in [a, b] {
        install(&mut g, id, None);
        drive(&mut g, done, |g, m| {
            target(g, m, host).or_else(|| prefer(m, Answer(true)))
        });
        assert_eq!(piece(&g, id).host, Some(host));
    }
    assert_eq!(g.hand_limit(Runner), 7);
    assert_eq!(g.hand_limit(Corp), 5);
    g.return_to_hand(b).unwrap();
    settle(&mut g);
    assert_eq!(g.hand_limit(Runner), 5);
    g.trash_by(Corp, host).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, a));
    assert!(has(&g.runner.hand, b));
}
#[test]
fn turbine_modifies_cleaver_but_never_mayfly_and_removes_exactly_its_own_bonus() {
    let mut g = table();
    let ids = [rig(&mut g, "cleaver"), rig(&mut g, "mayfly")];
    let strength = |g: &Game| ids.map(|p| run::strength(g, p).unwrap());
    let before = strength(&g);
    let t = rig(&mut g, "k2cp_turbine");
    assert_eq!(strength(&g), [before[0] + 2, before[1]]);
    g.trash_by(Corp, t).unwrap();
    settle(&mut g);
    assert_eq!(strength(&g), before);
}
#[test]
fn score_offers_track_core_damage_capped_bad_publicity_and_installation_turn() {
    let mut g = table();
    corp(&mut g);
    let can = |g: &Game, p| g.actions().contains(&Action::Score(p));
    let p = put(&mut g, "ontological_dependence", "new");
    g.piece_mut(p).unwrap().advancement = 3;
    assert!(!can(&g, p));
    add(&mut g, "sure_gamble");
    g.offer_damage(None, 1, Damage::Core, After::Continue)
        .unwrap();
    settle(&mut g);
    assert!(can(&g, p));
    let c = put(&mut g, "regulatory_capture", "new");
    g.bad_pub = 5;
    g.piece_mut(c).unwrap().advancement = 1;
    assert!(!can(&g, c));
    g.piece_mut(c).unwrap().advancement = 2;
    assert!(can(&g, c));
    let a = put(&mut g, "vulnerability_audit", "new");
    g.piece_mut(a).unwrap().advancement = 4;
    assert!(!can(&g, a));
    g.serial += 2;
    assert!(can(&g, a));
}
#[test]
fn charm_cannot_trash_kessleroid_while_zero_credit_corp_replacement_still_can() {
    let mut g = table();
    let ice = rez(&mut g, "kessleroid", "hq");
    discard(&mut g, "kessleroid");
    cast(&mut g, "charm_offensive");
    play(&mut g, |g, m| {
        assert!(target(g, m, ice).is_none());
        None
    });
    assert!(has(&g.server("hq").unwrap().ice, ice));
    g.corp.credits = 0;
    corp(&mut g);
    let next = add(&mut g, "ballista");
    g.begin_recording();
    install(&mut g, next, Some("hq"));
    play(&mut g, |g, m| target(g, m, ice));
    assert!(has(&g.corp.discard, ice));
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact,Occurrence::Trash{by:Some(Corp),card,..} if card.uid==ice))
    );
    assert!(has(&g.server("hq").unwrap().ice, next));
    assert_eq!(g.corp.credits, 0);
}
#[test]
fn running_hot_orders_hosted_credit_and_core_damage_reactions_before_becoming_active() {
    let mut g = table();
    let bank = rig(&mut g, "mystic_maemi");
    let twinning = rig(&mut g, "the_twinning");
    let damage = add(&mut g, "steelskin_scarring");
    g.piece_mut(bank).unwrap().credits = 1;
    let event = cast(&mut g, "running_hot");
    let mut ordered = false;
    drive(&mut g, done, |g, m| {
        let pick = |uid| {
            m.iter().find(|a|matches!(a,Action::Runner(choice) if g.ordered_runner_trigger(choice).is_some_and(|t|t.source==uid))).cloned()
        };
        if let Some(a) = pick(damage)
            && pick(twinning).is_some()
        {
            assert_eq!(g.runner.core, 1);
            assert!(has(&g.runner.discard, damage));
            assert!(has(&g.runner.resolving, event));
            assert!(!runner::active(g).any(|p| p.uid == event));
            assert_eq!(m.len(), 2);
            ordered = true;
            return Some(a);
        }
        target(g, m, bank).or_else(|| prefer(m, Answer(true)))
    });
    assert!(ordered);
    assert_eq!(piece(&g, twinning).power, 1);
    assert_eq!(g.runner.hand.len(), 2);
    assert!(has(&g.runner.discard, event));
}
#[test]
fn nuvem_waits_until_the_operation_is_in_archives_to_finish_its_effect() {
    let mut g = table();
    corp(&mut g);
    g.corp.identity.id = id("nuvem_sa_law_of_the_land").unwrap();
    let card = g.corp.deck[0].uid;
    let op = cast(&mut g, "hedge_fund");
    play(&mut g, |g, m| {
        assert!(has(&g.corp.discard, op));
        prefer(m, Answer(true))
    });
    assert!(has(&g.corp.discard, op));
    assert!(has(&g.corp.discard, card));
    assert_eq!(g.corp.credits, 36);
}
#[test]
fn arissana_rejects_off_run_activations_and_trashes_only_the_initial_install_even_if_blanked() {
    for reinstall in [true, false] {
        let mut g = table();
        g.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
        let me = g.runner.identity.uid;
        let q = add(&mut g, "cleaver");
        let mut outside = g.clone();
        run::additional_breach(&mut outside, "rd").unwrap();
        assert!(outside.run.as_ref().unwrap().is_interruption());
        assert!(ability(&outside, me).is_none());
        approach(&mut g, "rd");
        drive(&mut g, |g| ability(g, me).is_some(), |_, _| None);
        activate(&mut g, me);
        play(&mut g, |g, m| target(g, m, q));
        assert!(has(&g.rig, q));
        if reinstall {
            g.trash_by(Runner, q).unwrap();
            settle(&mut g);
            runner::install_heap_program(&mut g, q).unwrap();
            settle(&mut g);
        }
        g.runner_state.muted.push((me, g.serial));
        pass(&mut g);
        assert_eq!(has(&g.rig, q), reinstall);
        assert_eq!(has(&g.runner.discard, q), !reinstall);
    }
}
#[test]
fn hush_suppresses_attinis_threat_gate_only_while_still_hosted() {
    let mut g = table();
    let ice = rez(&mut g, "attini", "hq");
    let hush = rig(&mut g, "hush");
    g.corp.points = 3;
    add(&mut g, "sure_gamble");
    encounter(&mut g, ice);
    fire(&mut g, ice, 0);
    play(&mut g, |_, m| prefer(m, Encounter(Choice::Pay(2))));
    assert_eq!(g.runner.credits, 28);
    assert_eq!(g.runner.hand.len(), 1);
    g.trash_by(Runner, hush).unwrap();
    settle(&mut g);
    g.corp.points = 3;
    fire(&mut g, ice, 1);
    settle(&mut g);
    assert!(g.runner.hand.is_empty());
    assert_eq!(pay::ordinary(&g), 28);
}

#[test]
fn second_lethe_encounter_keeps_the_bypass_tag_and_cannot_reuse_afterimage() {
    let mut g = table();
    rez(&mut g, "lethe", "hq");
    let image = rig(&mut g, "afterimage");
    let kit = rig(&mut g, "penumbral_toolkit");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| prefer(m, Answer(true)));
    assert_eq!(g.runner.tags, 1);
    assert_eq!(piece(&g, kit).credits, 2);
    assert_eq!(g.runner.credits, 30);
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        assert!(!at(g, Window::Bypass));
        target(g, m, image).filter(|a| matches!(a, Action::Select(_)))
    });
    assert_eq!(g.runner.tags, 1);
    assert!(has(&g.runner.hand, image) || has(&g.runner.hand, kit));
}
#[test]
fn corsairs_stealth_reduction_enables_cleaver_and_expires_when_the_encounter_ends() {
    let mut g = table();
    let ice = rez(&mut g, "palisade", "hq");
    let corsair = rig(&mut g, "corsair");
    let cleaver = rig(&mut g, "cleaver");
    let mantle = rig(&mut g, "mantle");
    encounter(&mut g, ice);
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Encounter(Choice::Pump{uid,..}) if *uid==corsair))
        .unwrap_or_else(|| panic!("{:?}", g.actions()));
    g.apply(pump).unwrap();
    settle(&mut g);
    assert_eq!(run::strength(&g, ice), Some(-1));
    let a = breaking(&g.actions(), cleaver).unwrap();
    g.apply(a).unwrap();
    settle(&mut g);
    assert_eq!(g.run.as_ref().unwrap().subs[0].by, Some(cleaver));
    assert_eq!(piece(&g, mantle).credits, 0);
    pass(&mut g);
    assert_eq!(run::strength(&g, ice), Some(2));
}
#[test]
fn odores_third_virtual_resource_unlocks_the_zero_credit_break() {
    let mut g = table();
    let ice = rez(&mut g, "tithe", "hq");
    let p = rig(&mut g, "odore");
    rig(&mut g, "amelia_earhart");
    rig(&mut g, "trickster_taka");
    encounter(&mut g, ice);
    run::boost(&mut g, p, 3);
    let free = Encounter(Choice::Alternate { uid: p, cost: 0 });
    assert!(!g.actions().contains(&free));
    rig(&mut g, "fencer_fueno");
    g.runner.credits = 0;
    assert!(g.actions().contains(&free), "{:?}", g.actions());
    g.apply(free).unwrap();
    settle(&mut g);
    assert_eq!(
        g.run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .filter(|r| r.broken)
            .count(),
        1
    );
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn amelia_counts_multiaccess_on_hq_and_rd_only_then_drains_the_corp() {
    let mut g = table();
    let p = rig(&mut g, "amelia_earhart");
    for (server, expected) in [("rd", 1), ("archives", 1), ("hq", 2), ("rd", 3)] {
        approach(&mut g, server);
        let run = g.run.as_mut().unwrap();
        run.run_effects_mut().actual_accesses = 3;
        run.successful = true;
        run::finish(&mut g).unwrap();
        settle(&mut g);
        assert_eq!(piece(&g, p).power, expected, "{server}");
    }
    g.trigger(p, Event::TurnStarted).unwrap();
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.corp.credits, 20);
}

#[test]
fn jeitinho_needs_all_three_centrals_and_the_third_zero_point_assassination_wins() {
    let mut g = table();
    for n in 1..=3 {
        let p = rig(&mut g, "jeitinho");
        g.this_turn.successful.clear();
        g.this_turn.successful.push("hq".into());
        g.this_turn.successful.push("rd".into());
        runner::turn_end(&mut g).unwrap();
        play(&mut g, |_, m| prefer(m, Answer(true)));
        assert!(has(&g.rig, p));
        g.this_turn.successful.push("archives".into());
        runner::turn_end(&mut g).unwrap();
        play(&mut g, |_, m| prefer(m, Answer(true)));
        assert_eq!(g.runner.scored.len(), n);
        assert_eq!(g.runner.points, 0);
        assert_eq!(g.winner, (n == 3).then_some(Runner));
        g.serial += 2;
    }
    assert_eq!(g.reason.as_deref(), Some("jeitinho"));
}

#[test]
fn zwicky_distinguishes_a_nested_grid_gain_from_a_later_agenda_gain() {
    let mut g = table();
    corp(&mut g);
    g.corp.identity.id = id("the_zwicky_group_invisible_hands").unwrap();
    let office = put(&mut g, "offworld_office", "new");
    let award = put(&mut g, "architect_deployment_test", "new");
    let grid = rez(&mut g, "tranquility_home_grid", "new");
    let site = remote(&g, grid);
    let asset = top(&mut g, "nico_campaign");
    g.piece_mut(award).unwrap().advancement = 5;
    g.piece_mut(office).unwrap().advancement = 4;
    g.this_turn.installed_roots.clear();
    g.apply(Action::Score(award)).unwrap();
    play(&mut g, |g, m| {
        m.iter()
            .find(|a| matches!(a,Action::Install{uid,server:Some(s),..} if *uid==asset&&*s==site))
            .cloned()
            .or_else(|| target(g, m, asset))
            .or_else(|| prefer(m, Answer(true)))
    });
    assert!(piece(&g, asset).rezzed);
    assert_eq!(g.corp.credits, 32);
    assert!(g.corp.hand.is_empty());
    while g.phase == Phase::Response && !g.actions().contains(&Action::Score(office)) {
        g.apply(Continue).unwrap();
    }
    g.apply(Action::Score(office)).unwrap();
    settle(&mut g);
    assert_eq!(g.corp.hand.len(), 1);
}

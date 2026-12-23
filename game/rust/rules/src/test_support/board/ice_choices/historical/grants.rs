use super::*;

// historicalIce:395
#[test]
fn blackat_breaks_three_rows_only_for_a_stealth_credit() {
    for stealth in [false, true] {
        let (mut g, ice) = setup("hive", 0);
        let cat = put(&mut g, "blackat", "");
        if stealth {
            put(&mut g, "mantle", "");
        }
        g.runner.credits = i16::from(!stealth);
        run::boost(&mut g, cat, 10);
        g.apply(Action::Encounter(Choice::Interface(cat))).unwrap();
        play(&mut g, |_, a| pick_sub(a, 0));
        let rows = &g.run.as_ref().unwrap().subs;
        assert_eq!(
            rows.iter().filter(|s| s.broken).count(),
            if stealth { 3 } else { 1 },
            "{ice}"
        );
        assert_eq!(g.runner.credits, 0);
    }
}

// historicalIce:413
#[test]
fn grail_copies_two_printed_instructions_in_choice_order_for_one_run() {
    use trace7_cards::Subroutine;
    for print in ["galahad", "merlin", "lancelot"] {
        let mut g = table();
        let ice = rez(&mut g, print, "rd");
        let merlin = add(&mut g, "merlin");
        let lancelot = add(&mut g, "lancelot");
        approach(&mut g, "rd");
        drive(
            &mut g,
            |g| g.phase == Phase::Run && g.run.as_ref().unwrap().phase == Window::EncounterIce,
            |_, a| pick(a, merlin).or_else(|| pick(a, lancelot)),
        );
        let rows = run::live_subroutines(&g, piece(&g, ice))
            .map(|r| r.instruction)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 3);
        assert!(matches!(rows[1],Subroutine::Damage(hit) if hit.amount==2));
        assert!(matches!(rows[2], Subroutine::Trash(_)));
        assert!(has(&g.corp.hand, merlin) && has(&g.corp.hand, lancelot));
        run::finish(&mut g).unwrap();
        g.settle().unwrap();
        drive(&mut g, |g| g.run.is_none(), |_, _| None);
        assert_eq!(run::live_subroutines(&g, piece(&g, ice)).count(), 1);
    }
}

// historicalIce:430
#[test]
fn architect_resists_trash_and_installs_a_chosen_preview_copy() {
    let (mut g, ice) = setup("architect", 0);
    g.trash_by(Runner, ice).unwrap();
    assert!(has(&g.server("hq").unwrap().ice, ice));
    let wall = zone(&mut g, "ice_wall", "deck");
    row(&mut g, ice, 0, |_, a| {
        pick(a, wall)
            .or_else(|| server(a, "hq"))
            .or_else(|| decline(a))
    });
    assert!(has(&g.server("hq").unwrap().ice, wall));
    assert!(!piece(&g, wall).rezzed);
}

// historicalIce:441
#[test]
fn wendigo_blocks_one_program_and_markus_trashes_another() {
    let (mut g, wendigo) = setup("wendigo", 0);
    let markus = rez(&mut g, "markus_1_0", "rd");
    let [a, b] = ["corroder", "crypsis"].map(|p| put(&mut g, p, ""));
    row(&mut g, wendigo, 0, |_, menu| pick(menu, a));
    assert!(g.program_restriction(piece(&g, a)).is_some());
    row(&mut g, markus, 0, |_, menu| pick(menu, b));
    assert!(has(&g.runner.discard, b) && has(&g.rig, a));
}

// historicalIce:471
#[test]
fn wormhole_uses_the_builder_advanced_searchlight_trace() {
    let mut g = table();
    let [builder, light, worm] =
        ["builder", "searchlight", "wormhole"].map(|p| rez(&mut g, p, "rd"));
    row(&mut g, builder, 0, |_, a| pick(a, light));
    assert_eq!(piece(&g, light).advancement, 1);
    row(&mut g, worm, 0, |_, a| pick(a, light));
    assert_eq!(g.runner.tags, 1);
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
    ability(&mut g, builder);
    play(&mut g, |_, a| server(a, "hq"));
    assert_eq!(ice_row(&g, "hq"), [builder]);
}

// historicalIce:484
#[test]
fn next_gold_counts_the_rezzed_archives_install_from_crick() {
    let mut g = table();
    let crick = rez(&mut g, "crick", "archives");
    let silver = zone(&mut g, "next_silver", "discard");
    zone(&mut g, "ice_wall", "discard");
    row(&mut g, crick, 0, |_, a| {
        pick(a, silver)
            .or_else(|| server(a, "hq"))
            .or_else(|| decline(a))
    });
    assert!(has(&g.server("hq").unwrap().ice, silver));
    g.rez(silver, 0).unwrap();
    play(&mut g, |_, _| None);
    let gold = rez(&mut g, "next_gold", "rd");
    let [a, b, c] = ["corroder", "mimic", "yog_0"].map(|p| put(&mut g, p, ""));
    row(&mut g, gold, 1, |_, menu| {
        pick(menu, c).or_else(|| pick(menu, b))
    });
    assert!(has(&g.runner.discard, c) && has(&g.runner.discard, b));
    assert!(has(&g.rig, a));
}

// historicalIce:499
#[test]
fn turing_spends_three_clicks_and_monitor_advances_it_on_a_mismatch() {
    let (mut g, turing) = setup("turing", 0);
    let monitor = rez(&mut g, "clairvoyant_monitor", "hq");
    g.runner.clicks = 3;
    first(&mut g, turing, 0);
    assert_eq!(g.runner.clicks, 0);
    assert!(!ended(&g));
    row(&mut g, monitor, 0, |g, a| {
        bids(g, a, 0, 1).or_else(|| pick(a, turing))
    });
    assert_eq!(piece(&g, turing).advancement, 1);
    assert!(ended(&g));
}

// historicalIce:514
#[test]
fn lab_dog_and_trap_self_trash_after_their_targets() {
    let mut g = table();
    grip(&mut g, 5);
    let dog = rez(&mut g, "lab_dog", "rd");
    let trap = put(&mut g, "its_a_trap", "rd");
    g.expose(trap).unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(g.runner.hand.len(), 3);
    g.rez(trap, 0).unwrap();
    play(&mut g, |_, _| None);
    let [hardware, program, other] = ["desperado", "mimic", "mantle"].map(|p| put(&mut g, p, ""));
    for (ice, target) in [(dog, hardware), (trap, program)] {
        row(&mut g, ice, 0, |_, a| pick(a, target));
        assert!(has(&g.corp.discard, ice));
        assert!(has(&g.runner.discard, target));
    }
    assert!(has(&g.rig, other));
}

// historicalIce:530
#[test]
fn enforcer_consumes_the_selected_agenda_copy_and_only_hits_a_console() {
    let mut g = table();
    let ice = put(&mut g, "enforcer_1_0", "rd");
    let [console, hardware] = ["desperado", "mantle"].map(|p| put(&mut g, p, ""));
    let first = score(&mut g, "offworld_office");
    let other = score(&mut g, "offworld_office");
    let cost = g.discounted_rez_cost(piece(&g, ice), 0).unwrap();
    g.begin_rez(ice, cost).unwrap();
    play(&mut g, |_, a| pick(a, first));
    assert_eq!(ids(&g.corp.scored), [other]);
    row(&mut g, ice, 2, |_, a| {
        assert!(pick(a, hardware).is_none());
        pick(a, console)
    });
    assert!(has(&g.runner.discard, console));
    assert!(has(&g.rig, hardware));
}

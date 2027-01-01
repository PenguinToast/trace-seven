use super::*;

#[test]
fn apex_turns_inactive_resources_into_free_installs_and_apocalypse_blanks_heartbeat() {
    let mut g = game("apex_invasive_predator");
    let writer = add(&mut g, "technical_writer");
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..} if *uid==writer))
    );
    started(&mut g);
    play(&mut g, |g, m| target(g, m, writer).or_else(|| yes(m)));
    assert!(has(&g.rig, writer));
    assert!(!piece(&g, writer).faceup);
    let h = rig(&mut g, "heartbeat");
    let a = put(&mut g, "pad_campaign", "new");
    let b = rez(&mut g, "ice_wall", "hq");
    assert_eq!(runner::max_memory(&g), 5);
    g.this_turn.successful = ["hq".into(), "rd".into(), "archives".into()].into();
    cast(&mut g, "apocalypse");
    pass(&mut g);
    for p in [a, b] {
        assert!(has(&g.corp.discard, p));
    }
    assert!(!piece(&g, a).faceup);
    assert!(piece(&g, b).faceup);
    assert!(!piece(&g, h).faceup);
    assert_eq!(runner::max_memory(&g), 4);
}

#[test]
fn prey_trashes_harbinger_and_wasteland_observes_only_the_first_trash() {
    let mut g = setup();
    for print in ["wasteland", "q_coherence_chip", "sacrificial_construct"] {
        rig(&mut g, print);
    }
    let h = rig(&mut g, "harbinger");
    let wall = rez(&mut g, "ice_wall", "rd");
    let breaker = rig(&mut g, "corroder");
    cast(&mut g, "prey");
    drive(&mut g, done, |g, m| {
        central(m, "rd")
            .or_else(|| fully(m, breaker))
            .or_else(|| target(g, m, h).filter(|a| !matches!(a, Action::Ability { .. })))
            .or_else(|| yes(m))
    });
    assert!(has(&g.corp.discard, wall));
    assert!(has(&g.rig, h));
    assert!(!piece(&g, h).faceup);
    assert_eq!(g.runner_state.this_turn.trashed_own, Some(g.serial));
    let before = g.runner.credits;
    g.trash(h).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, h));
    assert_eq!(g.runner.credits, before);
}

#[test]
fn hunting_grounds_cancels_the_toll_and_can_be_traded_for_three_facedown_cards() {
    let mut g = setup();
    let p = rig(&mut g, "hunting_grounds");
    rez(&mut g, "tollbooth", "rd");
    approach(&mut g, "rd");
    drive(&mut g, |g| at(g, Window::EncounterIce), |_, m| yes(m));
    assert_eq!(g.runner.credits, 30);
    pass(&mut g);
    activate(&mut g, p);
    settle(&mut g);
    assert_eq!(g.rig.len(), 3);
    assert!(g.rig.iter().all(|p| !p.faceup));
    assert_eq!(g.runner.credits, 30);
}

#[test]
fn adam_omits_one_directive_and_independent_thinking_doubles_the_draw() {
    let mut g = game("adam_compulsive_hacker");
    g.trigger(g.runner.identity.uid, Event::OpeningStack)
        .unwrap();
    play(&mut g, |_, m| named(m, "find_the_truth"));
    g.prepare_starting_cards().unwrap();
    assert_eq!(g.rig.len(), 3);
    assert_eq!(g.hand_limit(Runner), 3);
    let doc = rig(&mut g, "dr_lovegood");
    let abr = g
        .rig
        .iter()
        .find(|p| p.id.name() == "always_be_running")
        .unwrap()
        .uid;
    started(&mut g);
    play(&mut g, |g, m| target(g, m, abr).or_else(|| yes(m)));
    ready(&mut g);
    assert!(g.actions().contains(&Action::Credit));
    for first in [true, false] {
        let pad = top(&mut g, "pad_campaign");
        approach(&mut g, "rd");
        drive(&mut g, done, |_, m| skip(m));
        assert_eq!(has(&g.corp.discard, pad), first);
        assert_eq!(has(&g.corp.deck, pad), !first);
    }
    runner::turn_end(&mut g).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 1);
    cast(&mut g, "independent_thinking");
    play(&mut g, |g, m| {
        targets(g, m, &[abr, doc]).or_else(|| skip(m))
    });
    assert_eq!(g.runner.hand.len(), 5);
}

#[test]
fn suppressing_safety_first_leaves_brain_chips_score_bonus_in_both_limits() {
    let mut g = setup();
    rig(&mut g, "dr_lovegood");
    let safe = rig(&mut g, "safety_first");
    rig(&mut g, "brain_chip");
    let agenda = g.create_copy(id("project_atlas").unwrap()).unwrap();
    g.add_to_score_area(agenda, Runner, false).unwrap();
    started(&mut g);
    play(&mut g, |g, m| target(g, m, safe).or_else(|| yes(m)));
    assert_eq!(g.hand_limit(Runner), 7);
    assert_eq!(runner::max_memory(&g), 6);
}

#[test]
fn sunnys_clearance_costs_a_click_and_one_security_chip_boosts_both_breakers() {
    let mut g = game("sunny_lebeau_security_specialist");
    rig(&mut g, "globalsec_security_clearance");
    started(&mut g);
    play(&mut g, |_, m| yes(m));
    assert_eq!(g.runner.clicks, 3);
    let chip = rig(&mut g, "security_chip");
    let pair = ["gs_shrike_m2", "gs_sherman_m3"].map(|p| rig(&mut g, p));
    approach(&mut g, "hq");
    drive(&mut g, |g| ability(g, chip).is_some(), |_, _| None);
    let before = pair.map(|p| run::strength(&g, p).unwrap());
    activate(&mut g, chip);
    play(&mut g, |g, m| targets(g, m, &pair));
    assert_eq!(
        pair.map(|p| run::strength(&g, p).unwrap()),
        before.map(|n| n + 2)
    );
}

#[test]
fn jak_opens_a_start_run_and_find_the_truth_observes_success() {
    let mut g = setup();
    rig(&mut g, "find_the_truth");
    rig(&mut g, "jak_sinclair");
    started(&mut g);
    drive(&mut g, done, |_, m| yes(m).or_else(|| central(m, "rd")));
    assert!(!g.this_turn.successful.is_empty());
    g.draw(Runner, 1).unwrap();
    settle(&mut g);
}

#[test]
fn security_nexus_lost_trace_tags_the_runner_and_ends_the_run() {
    let mut g = setup();
    rig(&mut g, "security_nexus");
    rez(&mut g, "ice_wall", "rd");
    approach(&mut g, "rd");
    drive(&mut g, done, |_, m| {
        yes(m).or_else(|| prefer(m, Action::Bid(0)))
    });
    assert_eq!(g.runner.tags, 1);
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn technical_writer_counts_installations_and_windfall_awards_the_printed_price() {
    let mut g = setup();
    let t = rig(&mut g, "technical_writer");
    rig(&mut g, "multithreader");
    rig(&mut g, "security_chip");
    assert_eq!(piece(&g, t).credits, 2);
    activate(&mut g, t);
    settle(&mut g);
    g.runner.deck.truncate(1);
    let p = top(&mut g, "security_nexus");
    let cash = g.runner.credits;
    cast(&mut g, "windfall");
    settle(&mut g);
    assert_eq!(
        g.runner.credits,
        cash + piece(&g, p).id.card().cost.unwrap()
    );
}

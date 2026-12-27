use super::*;

// historicalIce:153
#[test]
fn bullfrog_relocates_outside_an_existing_defender() {
    let mut g = table();
    let wall = rez(&mut g, "ice_wall", "hq");
    let frog = rez(&mut g, "bullfrog", "rd");
    encounter(&mut g, frog);
    row(&mut g, frog, 0, |g, a| {
        bids(g, a, 0, 1).or_else(|| server(a, "hq"))
    });
    assert_eq!(ice_row(&g, "hq"), [wall, frog]);
    assert_eq!(g.run.as_ref().unwrap().server, "hq");
    assert_eq!(g.run.as_ref().unwrap().position, 2);
}

// historicalIce:165
#[test]
fn physical_program_targets_distinguish_ai_runner_choice_and_stack_return() {
    let mut g = table();
    let [ai, wyrm, corroder] = ["crypsis", "wyrm", "corroder"].map(|p| put(&mut g, p, ""));
    let [sword, bugs, owl] = ["swordsman", "burke_bugs", "owl"].map(|p| rez(&mut g, p, "rd"));
    encounter(&mut g, sword);
    row(&mut g, sword, 0, |g, a| {
        assert_eq!(g.side, Corp);
        assert!(pick(a, corroder).is_none());
        pick(a, wyrm)
    });
    assert!(has(&g.runner.discard, wyrm));
    row(&mut g, bugs, 0, |g, a| {
        bids(g, a, 2, 0).or_else(|| {
            assert_eq!(g.side, Runner);
            pick(a, ai)
        })
    });
    assert!(has(&g.runner.discard, ai));
    put(&mut g, "crypsis", "");
    row(&mut g, owl, 0, |_, a| pick(a, corroder));
    assert_eq!(g.runner.deck[0].uid, corroder);
}

// historicalIce:183
#[test]
fn cell_portal_derezzes_before_either_continuation() {
    for leave in [false, true] {
        let mut g = table();
        let ice = rez(&mut g, "cell_portal", "rd");
        rez(&mut g, "ice_wall", "rd");
        encounter(&mut g, ice);
        row(&mut g, ice, 0, |_, _| Some(Action::Answer(leave)));
        assert!(!piece(&g, ice).rezzed);
        assert_eq!(ended(&g), leave);
        if !leave {
            assert_eq!(g.run.as_ref().unwrap().position, 2);
        }
    }
}

// historicalIce:197
#[test]
fn knight_follows_its_host_and_only_a_breaking_crypsis_spends_a_counter() {
    let mut g = table();
    let first = rez(&mut g, "enigma", "rd");
    let second = rez(&mut g, "enigma", "hq");
    let cypher = put(&mut g, "cyber_cypher", "");
    assert!(g.locked_server(piece(&g, cypher)).is_some());
    let knight = put(&mut g, "knight", "");
    let crypsis = put(&mut g, "crypsis", "");
    g.piece_mut(crypsis).unwrap().virus = 1;
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    ability(&mut g, knight);
    pick_one(&mut g, first);
    assert_eq!(piece(&g, knight).host, Some(first));
    for (ice, breaking) in [(second, false), (first, true)] {
        let mut branch = g.clone();
        encounter(&mut branch, ice);
        assert_eq!(full(&branch, knight).is_some(), breaking);
        if breaking {
            branch.apply(full(&branch, crypsis).unwrap()).unwrap();
        } else {
            for s in &mut branch.run.as_mut().unwrap().subs {
                s.broken = true
            }
        }
        enter(&mut branch, Window::Movement);
        assert_eq!(piece(&branch, crypsis).virus, i16::from(!breaking));
        assert!(has(&branch.rig, crypsis));
    }
}

// historicalIce:233
#[test]
fn howler_and_minelayer_preserve_inner_and_outer_install_positions() {
    let mut g = table();
    let howler = rez(&mut g, "howler", "rd");
    let layer = rez(&mut g, "minelayer", "rd");
    let viktor = zone(&mut g, "viktor_1_0", "discard");
    let wall = add(&mut g, "ice_wall");
    encounter(&mut g, howler);
    for (ice, target) in [(howler, viktor), (layer, wall)] {
        g.run.as_mut().unwrap().ice = Some(ice);
        row(&mut g, ice, 0, |_, a| {
            pick(a, target).or_else(|| decline(a))
        });
    }
    assert!(piece(&g, viktor).rezzed);
    assert!(!piece(&g, wall).rezzed);
    assert_eq!(ice_row(&g, "rd"), [viktor, howler, layer, wall]);
    run::finish(&mut g).unwrap();
    play(&mut g, |_, _| None);
    assert!(has(&g.corp.discard, howler));
    assert!(!piece(&g, viktor).rezzed);
}

// historicalIce:250
#[test]
fn paying_each_ice_toll_preserves_the_run_and_program() {
    let mut g = table();
    let program = put(&mut g, "corroder", "");
    let defenders = ["pup", "pop_up_window", "swarm"].map(|p| rez(&mut g, p, "rd"));
    g.place_advancement(defenders[2], 1).unwrap();
    g.runner.credits = 10;
    encounter(&mut g, defenders[0]);
    for ice in defenders {
        g.run.as_mut().unwrap().ice = Some(ice);
        let count = run::live_subroutines(&g, piece(&g, ice)).count();
        for i in 0..count {
            first(&mut g, ice, i);
        }
    }
    assert_eq!(g.runner.credits, 4);
    assert!(!ended(&g));
    assert!(has(&g.rig, program));
}

// historicalIce:266
#[test]
fn wotan_charges_clicks_credits_a_specific_program_and_core_damage() {
    let (mut g, ice) = setup("wotan", 5);
    let program = put(&mut g, "corroder", "");
    g.runner.clicks = 3;
    g.runner.credits = 10;
    for i in 0..4 {
        row(&mut g, ice, i, |_, a| {
            pick(a, program).or_else(|| {
                a.iter()
                    .find(|a| matches!(a, Action::Encounter(Choice::CoreDamage(_))))
                    .cloned()
            })
        });
    }
    assert!(!ended(&g));
    assert_eq!(g.runner.clicks, 1);
    assert_eq!(g.runner.credits, 7);
    assert!(has(&g.runner.discard, program));
    assert_eq!(g.runner.hand.len(), 4);
}

// historicalIce:297
#[test]
fn tsurugi_is_paid_by_the_corp_and_deus_prevents_the_next_hit() {
    let (mut g, ice) = setup("tsurugi", 5);
    let deus = put(&mut g, "deus_x", "");
    let before = g.corp.credits;
    first(&mut g, ice, 0);
    assert_eq!(g.corp.credits, before - 1);
    assert!(!ended(&g));
    row(&mut g, ice, 1, |_, a| {
        a.iter()
            .find(|a| matches!(a,Action::Prevent(n) if *n>0))
            .cloned()
    });
    assert!(has(&g.runner.discard, deus));
    assert_eq!(g.runner.hand.len(), 5);
}

// historicalIce:313
#[test]
fn wyrm_needs_matching_strength_and_himitsu_can_return_to_hq() {
    let (mut g, ice) = setup("himitsu_bako", 0);
    let wyrm = put(&mut g, "wyrm", "");
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..} if *uid==wyrm))
    );
    run::boost(&mut g, wyrm, 2);
    ability(&mut g, wyrm);
    assert_eq!(strength(&g, ice), Some(1));
    if g.side == Runner {
        g.apply(Action::Continue).unwrap();
    }
    ability(&mut g, ice);
    assert!(has(&g.corp.hand, ice));
}

// historicalIce:328
#[test]
fn compound_rows_apply_damage_and_the_remaining_consequence() {
    for (print, i, damage) in [
        ("data_mine", 0, 1),
        ("ichi_1_0", 2, 1),
        ("ichi_2_0", 2, 1),
        ("heimdall_2_0", 1, 1),
        ("shinobi", 2, 3),
        ("flare", 0, 2),
    ] {
        let (mut g, ice) = setup(print, 5);
        first(&mut g, ice, i);
        assert_eq!(g.runner.hand.len(), 5 - damage, "{print}");
        match print {
            "data_mine" => assert!(has(&g.corp.discard, ice)),
            "ichi_1_0" | "ichi_2_0" => assert_eq!(g.runner.tags, 1),
            _ => assert!(ended(&g), "{print}"),
        }
    }
}

// historicalIce:347
#[test]
fn howler_resumes_after_the_install_choice_and_derezzes_eli_on_run_end() {
    let mut g = table();
    let howler = rez(&mut g, "howler", "rd");
    let eli = zone(&mut g, "eli_1_0", "discard");
    approach(&mut g, "rd");
    drive(&mut g, |g| pick(&g.actions(), eli).is_some(), |_, _| None);
    pick_one(&mut g, eli);
    let mut g = restore(&g);
    let decline = decline(&g.actions()).unwrap();
    g.apply(decline).unwrap();
    assert_eq!(ice_row(&g, "rd"), [eli, howler]);
    assert!(piece(&g, eli).rezzed);
    drive(&mut g, |g| g.run.is_none(), |_, _| None);
    assert_eq!(ice_row(&g, "rd"), [eli]);
    assert!(!piece(&g, eli).rezzed);
}

// historicalIce:370
#[test]
fn gemini_deals_the_bonus_even_for_a_tied_trace() {
    ruling!(
        [11, 1112],
        "Gemini deals its bonus damage even when the Runner matches the trace"
    );
    let (mut g, ice) = setup("gemini", 5);
    row(&mut g, ice, 0, |g, a| bids(g, a, 3, 5));
    assert_eq!(g.runner.hand.len(), 4);
    row(&mut g, ice, 0, |g, a| bids(g, a, 3, 0));
    assert_eq!(g.runner.hand.len(), 2);
}

// historicalIce:383
#[test]
fn mother_goddess_follows_an_advanced_source_until_it_leaves_play() {
    let mut g = table();
    let ice = rez(&mut g, "mother_goddess", "rd");
    let lycan = rez(&mut g, "lycan", "rd");
    assert!(g.ice_has_type(piece(&g, ice), "sentry"));
    g.place_advancement(lycan, 1).unwrap();
    assert!(!g.ice_has_type(piece(&g, ice), "sentry"));
    assert!(g.ice_has_type(piece(&g, ice), "code gate"));
    g.trash_by(Corp, lycan).unwrap();
    assert!(!g.ice_has_type(piece(&g, ice), "code gate"));
}

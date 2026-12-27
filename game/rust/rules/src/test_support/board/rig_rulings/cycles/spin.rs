use super::*;

fn reina() -> Game {
    let mut g = game("reina_roja_freedom_fighter");
    g.corp.credits = 30;
    g
}

fn fee(g: &Game, p: Uid) -> i16 {
    g.discounted_rez_cost(piece(g, p), 0).unwrap()
}

#[test]
fn caissa_respect_rank_and_file_limits_and_deep_red_supplies_three_mu() {
    ruling!(
        [1122, 1126],
        "Rook and Bishop obey lines of movement, stacking with Reina. Deep Red gives a free initial move"
    );
    let mut g = reina();
    let inside = put(&mut g, "ice_wall", "rd");
    let outside = put(&mut g, "ice_wall", "rd");
    let other = put(&mut g, "ice_wall", "new");
    rig(&mut g, "deep_red");
    let rook = add(&mut g, "rook");
    let bishop = add(&mut g, "bishop");
    install_on(&mut g, rook, outside);
    assert_eq!(piece(&g, rook).host, Some(outside));
    assert_eq!(fee(&g, inside), 4);
    assert_eq!(g.runner.clicks, 4);
    activate(&mut g, rook);
    play(&mut g, |g, m| {
        assert!(target(g, m, other).is_none());
        target(g, m, inside)
    });
    install_on(&mut g, bishop, other);
    activate(&mut g, bishop);
    play(&mut g, |g, m| target(g, m, outside));
    g.rez(outside, 0).unwrap();
    settle(&mut g);
    assert_eq!(run::strength(&g, outside), Some(-1));
    assert_eq!(fee(&g, inside), 3);
    assert_eq!(runner::memory(&g), 0);
    rig(&mut g, "bishop");
    rig(&mut g, "bishop");
    assert_eq!(runner::memory(&g), 1);
}

#[test]
fn pawn_moves_inward_then_promotes_a_rook_from_heap_for_free() {
    let mut g = reina();
    let a = put(&mut g, "ice_wall", "rd");
    let b = put(&mut g, "ice_wall", "rd");
    let pawn = rig(&mut g, "pawn");
    let next = discard(&mut g, "rook");
    activate(&mut g, pawn);
    play(&mut g, |g, m| target(g, m, b));
    approach(&mut g, "hq");
    pass(&mut g);
    assert_eq!(piece(&g, pawn).host, Some(a));
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| target(g, m, next));
    assert!(has(&g.runner.discard, pawn));
    assert!(has(&g.rig, next));
    assert_eq!(g.runner.credits, 30);
}

fn hosted_eli(g: &mut Game, host: Uid) -> Uid {
    let uid = add(g, "eli_1_0");
    let dest = g
        .install_destinations(piece(g, uid))
        .find(|(site, _)| g.install_host(site).is_some_and(|(p, _)| p.uid == host))
        .unwrap()
        .0;
    g.install_corp(uid, dest.into_owned(), 0).unwrap();
    settle(g);
    assert_eq!(piece(g, uid).host, Some(host));
    uid
}

fn swap_onto_center(print: &str) -> (Game, Uid, Uid) {
    let mut g = game("tao_salonga_telepresence_magician");
    let center = rez(&mut g, "awakening_center", "rd");
    let hosted = hosted_eli(&mut g, center);
    let ice = rez(&mut g, "viktor_1_0", "hq");
    let program = rig(&mut g, print);
    activate(&mut g, program);
    play(&mut g, |g, m| target(g, m, ice));
    let agenda = put(&mut g, "hostile_takeover", "new");
    score(&mut g, agenda);
    play(&mut g, |g, m| {
        targets(g, m, &[hosted, ice]).or_else(|| yes(m))
    });
    assert_eq!(piece(&g, program).host, Some(ice));
    assert_eq!(piece(&g, ice).host, Some(center));
    back_to_runner(&mut g);
    (g, center, program)
}

#[test]
fn pawn_promotes_from_ice_that_is_now_hosted_on_awakening_center() {
    let (mut g, _, pawn) = swap_onto_center("pawn");
    let knight = discard(&mut g, "knight");
    approach(&mut g, "archives");
    drive(&mut g, done, |g, m| target(g, m, knight));
    assert!(has(&g.runner.discard, pawn));
    assert!(has(&g.rig, knight));
}

#[test]
fn rook_on_hosted_ice_cannot_move_but_taxes_defending_ice_only() {
    let (mut g, center, rook) = swap_onto_center("rook");
    let wall = put(&mut g, "ice_wall", "rd");
    let eli = hosted_eli(&mut g, center);
    ready(&mut g);
    assert!(ability(&g, rook).is_none());
    assert_eq!(fee(&g, wall), 3);
    assert_eq!(fee(&g, eli), piece(&g, eli).id.card().cost.unwrap());
}

#[test]
fn bishop_on_hosted_ice_can_move_to_either_central_or_remote() {
    let (mut g, _, bishop) = swap_onto_center("bishop");
    let central = put(&mut g, "ice_wall", "rd");
    let remote = put(&mut g, "ice_wall", "new");
    activate(&mut g, bishop);
    assert!(target(&g, &g.actions(), central).is_some());
    play(&mut g, |g, m| target(g, m, remote));
    assert_eq!(piece(&g, bishop).host, Some(remote));
}

#[test]
fn gorman_drip_only_counts_basic_credit_and_draw_actions() {
    let mut g = reina();
    let drip = rig(&mut g, "gorman_drip_v1");
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.draw(Corp, 1).unwrap();
    settle(&mut g);
    cast(&mut g, "hedge_fund");
    settle(&mut g);
    for a in [Action::Credit, Action::Draw] {
        ready(&mut g);
        g.apply(a).unwrap();
        settle(&mut g);
    }
    assert_eq!(piece(&g, drip).virus, 2);
    back_to_runner(&mut g);
    activate(&mut g, drip);
    settle(&mut g);
    assert!(has(&g.runner.discard, drip));
    assert_eq!(g.runner.credits, 32);
}

#[test]
fn savoir_faire_hosts_once_llds_strength_expires_and_stealth_is_subtype_limited() {
    let mut g = reina();
    rig(&mut g, "cybersolutions_mem_chip");
    assert_eq!(runner::max_memory(&g), 6);
    let s = rig(&mut g, "savoir_faire");
    let host = rig(&mut g, "scheherazade");
    for p in [
        "llds_processor",
        "lockpick",
        "dyson_fractal_generator",
        "silencer",
    ] {
        rig(&mut g, p);
    }
    let breaker = add(&mut g, "corroder");
    activate(&mut g, s);
    play(&mut g, |g, m| targets(g, m, &[breaker, host]));
    assert_eq!(piece(&g, breaker).host, Some(host));
    assert_eq!(g.runner.credits, 27);
    assert_eq!(run::strength(&g, breaker), Some(3));
    ready(&mut g);
    assert!(ability(&g, s).is_none());
    g.begin_turn(Runner).unwrap();
    settle(&mut g);
    assert_eq!(run::strength(&g, breaker), Some(2));
    for p in [breaker, add(&mut g, "gordian_blade"), add(&mut g, "mimic")] {
        assert_eq!(pay::stealth(&g, p), 1);
    }
}

#[test]
fn starlight_waives_the_extra_double_click_and_prepaid_only_funds_one_event() {
    let mut g = reina();
    let voice = rig(&mut g, "prepaid_voicepad");
    let crusade = rig(&mut g, "starlight_crusade_funding");
    started(&mut g);
    settle(&mut g);
    assert_eq!(g.runner.clicks, 3);
    // Give back the normal play click since the reference resolves the event as an effect.
    g.runner.clicks += 1;
    cast(&mut g, "lucky_find");
    settle(&mut g);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.runner.credits, 37);
    assert_eq!(piece(&g, voice).credits, 0);
    g.trash(crusade).unwrap();
    settle(&mut g);
    g.runner.clicks += 1;
    cast(&mut g, "power_nap");
    settle(&mut g);
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(g.runner.credits, 40);
}

#[test]
fn hostage_and_eureka_install_capstone_draws_only_for_duplicates_and_blackguard_checks_alternate_costs()
 {
    let mut g = reina();
    g.runner.clicks = 7;
    let john = top(&mut g, "john_masanori");
    cast(&mut g, "hostage");
    play(&mut g, |g, m| target(g, m, john).or_else(|| yes(m)));
    assert!(has(&g.rig, john));
    let console = top(&mut g, "blackguard");
    let before = g.runner.credits;
    let e = cast(&mut g, "eureka");
    play(&mut g, |g, m| target(g, m, console).or_else(|| yes(m)));
    assert!(has(&g.rig, console));
    assert_eq!(
        g.runner.credits,
        before - piece(&g, e).id.card().cost.unwrap() - 1
    );
    let cap = rig(&mut g, "capstone");
    let a = add(&mut g, "john_masanori");
    let b = add(&mut g, "easy_mark");
    activate(&mut g, cap);
    play(&mut g, |g, m| targets(g, m, &[a, b]));
    assert_eq!(g.runner.hand.len(), 1);
    assert!(has(&g.runner.discard, b));
    let wall = put(&mut g, "ice_wall", "rd");
    let extra = put(&mut g, "archer", "rd");
    g.runner.clicks += 1;
    cast(&mut g, "satellite_uplink");
    play(&mut g, |g, m| {
        targets(g, m, &[wall, extra]).or_else(|| skip(m))
    });
    assert!(piece(&g, wall).rezzed);
    assert!(!piece(&g, extra).rezzed);
}

#[test]
fn john_and_grifter_observe_first_failures_successes_and_turn_end() {
    let mut g = reina();
    rig(&mut g, "john_masanori");
    let grifter = rig(&mut g, "grifter");
    rez(&mut g, "ice_wall", "rd");
    cast(&mut g, "recon");
    drive(&mut g, done, |_, m| central(m, "rd").or_else(|| yes(m)));
    approach(&mut g, "rd");
    pass(&mut g);
    assert_eq!(g.runner.tags, 1);
    for _ in 0..2 {
        approach(&mut g, "hq");
        pass(&mut g);
    }
    assert_eq!(g.runner.hand.len(), 1);
    let before = g.runner.credits;
    runner::turn_end(&mut g).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, before + 1);
    g.successful.clear();
    runner::turn_end(&mut g).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, grifter));
}

#[test]
fn false_echo_can_force_rez_and_copycat_redirects_inside_job_to_the_other_copy() {
    let mut g = reina();
    let wall = put(&mut g, "ice_wall", "hq");
    let echo = rig(&mut g, "false_echo");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| yes(m));
    assert!(piece(&g, wall).rezzed);
    assert!(has(&g.runner.discard, echo));
    let other = rez(&mut g, "ice_wall", "rd");
    let cat = rig(&mut g, "copycat");
    cast(&mut g, "inside_job");
    drive(&mut g, done, |g, m| {
        central(m, "hq")
            .or_else(|| target(g, m, other))
            .or_else(|| yes(m))
    });
    assert!(g.successful.servers().iter().any(|s| s == "rd"));
    assert!(has(&g.runner.discard, cat));
}

#[test]
fn paintbrush_expires_after_blackmail_and_running_interference_quotes_the_ice() {
    let mut g = reina();
    let wall = rez(&mut g, "ice_wall", "hq");
    let brush = rig(&mut g, "paintbrush");
    activate(&mut g, brush);
    play(&mut g, |g, m| {
        target(g, m, wall)
            .or_else(|| prefer(m, Action::Runner(runner::Choice::Subtype("sentry".into()))))
    });
    assert!(g.ice_has_type(piece(&g, wall), "sentry"));
    let other = put(&mut g, "ice_wall", "rd");
    let b = add(&mut g, "blackmail");
    ready(&mut g);
    assert!(legal_play(&g, b).is_none());
    g.bad_pub = 1;
    use_event(&mut g, b);
    drive(&mut g, done, |g, m| {
        if g.run.is_some() {
            assert!(g.discounted_rez_cost(piece(g, other), 0).is_none())
        }
        central(m, "rd")
    });
    assert_eq!(fee(&g, other), 1);
    assert!(!g.ice_has_type(piece(&g, wall), "sentry"));
    let mut checked = false;
    cast(&mut g, "running_interference");
    drive(&mut g, done, |g, m| {
        if g.run.is_some() {
            checked = true;
            assert_eq!(fee(g, other), 2);
        }
        central(m, "rd")
    });
    assert!(checked);
}

#[test]
fn queens_gambit_blocks_access_then_singularity_trashes_only_the_chosen_remote() {
    let mut g = reina();
    let t = put(&mut g, "hostile_takeover", "new");
    let site = g.servers.last().unwrap().id.clone();
    cast(&mut g, "queens_gambit");
    play(&mut g, |g, m| {
        target(g, m, t)
            .or_else(|| amount(g, m, 3))
            .or_else(|| m.last().cloned())
    });
    assert_eq!(piece(&g, t).advancement, 3);
    approach(&mut g, &site);
    pass(&mut g);
    assert!(g.installed().any(|p| p.uid == t));
    let spare = put(&mut g, "pad_campaign", "new");
    cast(&mut g, "singularity");
    drive(&mut g, done, |_, m| central(m, &site));
    assert!(g.installed().any(|p| p.uid == spare));
    assert!(has(&g.corp.discard, t));
}

#[test]
fn three_different_breach_replacements_still_fund_hemorrhage_and_quest_completed() {
    let mut g = reina();
    let hq = add(&mut g, "hedge_fund");
    let schedule = rig(&mut g, "expert_schedule_analyzer");
    let keyhole = rig(&mut g, "keyhole");
    let reconstruct = rig(&mut g, "record_reconstructor");
    let virus = rig(&mut g, "hemorrhage");
    let quest = add(&mut g, "quest_completed");
    assert!(legal_play(&g, quest).is_none());
    g.runner.clicks = 7;
    cast(&mut g, "executive_wiretaps");
    settle(&mut g);
    activate(&mut g, schedule);
    drive(&mut g, done, |_, m| yes(m));
    let top = g.corp.deck[0].uid;
    activate(&mut g, keyhole);
    drive(&mut g, done, |g, m| target(g, m, top));
    assert!(has(&g.corp.discard, top));
    let card = discard(&mut g, "hedge_fund");
    g.piece_mut(card).unwrap().faceup = true;
    approach(&mut g, "archives");
    drive(&mut g, done, |g, m| {
        targets(g, m, &[card, reconstruct]).or_else(|| yes(m))
    });
    assert_eq!(g.corp.deck[0].uid, card);
    assert_eq!(piece(&g, virus).virus, 3);
    for server in ["hq", "rd", "archives"] {
        assert!(!g.breached.iter().any(|s| s == server));
    }
    activate(&mut g, virus);
    play(&mut g, |g, m| target(g, m, hq));
    assert!(has(&g.corp.discard, hq));
    let agenda = put(&mut g, "hostile_takeover", "new");
    use_event(&mut g, quest);
    play(&mut g, |g, m| target(g, m, agenda).or_else(|| yes(m)));
    assert!(has(&g.runner.scored, agenda));
}

#[test]
fn frame_job_forfeits_one_agenda_and_flint_accesses_only_the_new_hq_agenda() {
    let mut g = reina();
    let agenda = stolen(&mut g, "hostile_takeover");
    let flint = rig(&mut g, "raymond_flint");
    let root = put(&mut g, "ash_2x3zb9cy", "hq");
    let score = add(&mut g, "hostile_takeover");
    cast(&mut g, "frame_job");
    drive(&mut g, done, |g, m| {
        assert!(
            !m.iter()
                .any(|a| !matches!(a, Action::Rez { .. })
                    && view::action(g, a)["card"] == g.uid(root)),
            "unexpected {m:?}"
        );
        target(g, m, agenda).or_else(|| yes(m))
    });
    assert_eq!(g.bad_pub, 1);
    assert_eq!(
        g.runner.scored.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [score]
    );
    activate(&mut g, flint);
    play(&mut g, |g, m| target(g, m, root));
    assert!(has(&g.runner.discard, flint));
}

#[test]
fn red_dress_and_activist_observe_turn_timing_and_fall_guy_replaces_a_resource_trash() {
    let mut g = reina();
    for print in ["motivation", "woman_in_the_red_dress", "activist_support"] {
        rig(&mut g, print);
    }
    let work = rig(&mut g, "hard_at_work");
    started(&mut g);
    play(&mut g, |_, m| yes(m));
    assert_eq!(g.bad_pub, 1);
    assert_eq!(g.corp.hand.len(), 1);
    assert_eq!(g.runner.credits, 32);
    assert_eq!(g.runner.clicks, 3);
    g.active = Corp;
    g.side = Corp;
    runner::notify(&mut g, Event::OpponentTurnStarted).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.tags, 1);
    let protector = rig(&mut g, "fall_guy");
    runner::protect::Batch::selected(Corp, vec![work])
        .offer(&mut g)
        .unwrap();
    play(&mut g, |g, m| {
        targets(g, m, &[work, protector]).or_else(|| yes(m))
    });
    assert!(has(&g.runner.discard, protector));
    assert!(has(&g.rig, work));
    back_to_runner(&mut g);
    let other = rig(&mut g, "fall_guy");
    activate(&mut g, other);
    settle(&mut g);
    assert_eq!(g.runner.credits, 34);
}

#[test]
fn leverage_stops_scorched_earth_and_tallie_still_sees_the_illicit_operation() {
    let mut g = reina();
    let tallie = rig(&mut g, "tallie_perrault");
    let leverage = add(&mut g, "leverage");
    assert!(legal_play(&g, leverage).is_none());
    approach(&mut g, "hq");
    pass(&mut g);
    use_event(&mut g, leverage);
    play(&mut g, |_, m| skip(m));
    g.runner.tags = 1;
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    cast(&mut g, "scorched_earth");
    play(&mut g, |_, m| yes(m));
    assert!(g.winner.is_none());
    assert_eq!(g.runner.tags, 2);
    assert_eq!(g.bad_pub, 1);
    back_to_runner(&mut g);
    activate(&mut g, tallie);
    settle(&mut g);
    cast(&mut g, "lawyer_up");
    play(&mut g, |_, m| m.last().cloned());
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.runner.hand.len(), 4);
}

#[test]
fn promotion_restores_the_spent_pawn_and_checks_both_sources_for_a_free_install() {
    for locked in [false, true] {
        let (mut g, _, pawn) = swap_onto_center("pawn");
        let knight = discard(&mut g, "knight");
        let bishop = add(&mut g, "bishop");
        let other = add(&mut g, "corroder");
        if locked {
            rez(&mut g, "blacklist", "new");
        }
        g.runner.credits = 0;
        approach(&mut g, "archives");
        drive(
            &mut g,
            |g| {
                matches!(
                    g.runner_pending,
                    Some(runner::Pending::InstallOtherProgram { .. })
                )
            },
            |_, _| None,
        );
        let mut g = crate::test_support::board::ice_rows::restore(&g);
        assert!(has(&g.runner.discard, pawn));
        let selectable = |uid| {
            g.actions()
                .contains(&Action::Runner(runner::Choice::Pick(uid)))
        };
        assert_eq!(selectable(knight), !locked);
        assert!(selectable(bishop));
        assert!(!selectable(pawn));
        assert!(!selectable(other));
        let selected = if locked { bishop } else { knight };
        drive(&mut g, done, |g, m| target(g, m, selected));
        assert!(has(&g.rig, selected));
        assert_eq!(g.runner.credits, 0);
        assert!(!g.runner_state.free_install());
        assert_eq!(g.runner.discard.iter().filter(|p| p.uid == pawn).count(), 1);
    }
}

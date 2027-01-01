use super::*;
use run::Choice as Run;

fn optional_run_decision(b: &mut Board) {
    through(b, |b| chooser(b).is_some() && b.game.phase != Phase::Action);
    decline(b);
}

pub(super) fn break_with(b: &mut Board, source: Uid, row: usize) {
    let choice = |b: &Board| {
        b.game
            .actions()
            .iter()
            .position(|a| matches!(a,Action::Encounter(Run::Break{uid,..})|Action::Ability{uid,..} if *uid==source))
    };
    through(b, |b| choice(b).is_some());
    let i = choice(b).unwrap();
    if b.offers()[i]["breakQuote"]["ice"].is_string() {
        b.choose_index(i, Some(&[row]));
    } else {
        b.choose_index(i, None);
        if b.offers().iter().any(|a| a["subIndex"] == row) {
            b.choose(|a| a["subIndex"] == row);
        }
    }
}

// auditRigChoices:160
#[test]
fn declining_run_and_access_reactions_performs_the_ordinary_breach() {
    for (name, site) in [
        ("minds_eye", "rd"),
        ("psych_mike", "rd"),
        ("mirror", "rd"),
        ("knobkierie", "rd"),
        ("doppelganger", "rd"),
        ("whistleblower", "rd"),
        ("paragon", "rd"),
        ("find_the_truth", "hq"),
        ("polyhistor", "hq"),
        ("rotary", "rd"),
        ("detente", "hq"),
        ("crypt", "archives"),
        ("maglectric_rapid_748_mod", "hq"),
        ("pretty_mary_da_silva", "rd"),
        ("mu_safecracker", "rd"),
        ("knickknack_obrian", "rd"),
        ("methuselah", "rd"),
        ("masterwork_v37", "rd"),
        ("top_hat", "rd"),
        ("record_reconstructor", "archives"),
        ("archives_interface", "archives"),
        ("maya", "rd"),
        ("hijacked_router", "archives"),
    ] {
        let mut b = table();
        let source = rig(&mut b, name);
        let hardware = hand(&mut b, "akamatsu_mem_chip");
        let next = top(&mut b, "sure_gamble");
        let hq = hand(&mut b, "hedge_fund");
        let archive = discard(&mut b, "hostile_takeover");
        let beyond = top(&mut b, "project_atlas");
        if name == "pretty_mary_da_silva" {
            rig(&mut b, "r_d_interface");
            top(&mut b, "hedge_fund");
        }
        let first = top(&mut b, "hedge_fund");
        let ice = live(&mut b, "ice_wall", "archives");
        if site == "archives" {
            b.game.trash_by(Corp, ice).unwrap();
            settle(&mut b);
        }
        let scrubber = rig(&mut b, "scrubber");
        edit(&mut b, scrubber).credits = 0;
        let virus = rig(&mut b, "imp");
        if name == "mu_safecracker" {
            rig(&mut b, "ghost_runner");
        }
        let before = counters(&b, source);
        b.run(site);
        through(&mut b, |b| {
            chooser(b).is_some() && b.game.phase != Phase::Action
        });
        let origin = b
            .game
            .queue
            .origin()
            .and_then(|o| o.cause.source())
            .map(|card| card.uid);
        let prompt = b.game.prompt.as_ref().map(|p| p.source);
        let frame = crate::view::view(&b.game, Runner, &b.game.actions());
        assert!(
            origin == Some(source)
                || prompt == Some(source)
                || frame["focus"]["id"] == name
                || b.offers().iter().any(|a| a["accessSource"] == name),
            "{name}: {origin:?}, {prompt:?}, {:?}, {:?}",
            b.game.runner_pending,
            b.game.actions()
        );
        decline(&mut b);
        finish(&mut b);
        assert_eq!(b.game.this_turn.ran.servers(), [site], "{name}");
        assert_eq!(b.game.this_turn.successful.servers(), [site]);
        assert_eq!(
            (b.game.runner.credits, b.game.runner.tags),
            (30, 0),
            "{name}"
        );
        assert_eq!(b.game.corp.deck[0].uid, first);
        assert!(has(&b.game.corp.deck, beyond));
        assert_eq!(b.game.runner.deck[0].uid, next);
        assert!(has(&b.game.runner.hand, hardware) && has(&b.game.corp.hand, hq));
        assert!(installed(&b, source) && installed(&b, scrubber));
        assert_eq!(piece(&b, scrubber).credits, 0);
        assert_eq!(piece(&b, virus).virus, 2);
        assert_eq!(counters(&b, source), before, "{name}");
        if site == "archives" {
            assert!(has(&b.game.runner.scored, archive));
        } else {
            assert!(piece(&b, ice).rezzed);
        }
        if name == "find_the_truth" {
            assert!(b.game.looks[1].is_empty());
        }
    }
}

// auditRigChoices:205
#[test]
fn the_three_shards_can_stay_in_the_grip_while_the_corresponding_agenda_is_stolen() {
    for (name, site) in [
        ("eden_shard", "rd"),
        ("hades_shard", "archives"),
        ("utopia_shard", "hq"),
    ] {
        let mut b = table();
        let shard = hand(&mut b, name);
        let agenda = match site {
            "rd" => top(&mut b, "hostile_takeover"),
            "hq" => hand(&mut b, "hostile_takeover"),
            _ => discard(&mut b, "hostile_takeover"),
        };
        b.run(site);
        optional_run_decision(&mut b);
        finish(&mut b);
        assert!(has(&b.game.runner.hand, shard));
        assert!(has(&b.game.runner.scored, agenda));
    }
}

// auditRigChoices:313
#[test]
fn refusing_encounter_reactions_keeps_the_unbroken_end_the_run_and_toll() {
    for name in [
        "security_nexus",
        "backstitching",
        "fransofia_ward",
        "devil_charm",
        "sifr",
        "hunting_grounds",
    ] {
        let mut b = table();
        let p = rig(&mut b, name);
        let toll = name == "hunting_grounds";
        let ice = live(&mut b, if toll { "tollbooth" } else { "ice_wall" }, "rd");
        b.game.runner_state.this_turn.mark = Some("rd".into());
        finish(&mut b);
        b.run("rd");
        optional_run_decision(&mut b);
        finish(&mut b);
        assert_eq!(b.game.runner.credits, if toll { 27 } else { 30 }, "{name}");
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.hand_limit(Runner), 5);
        assert!(b.game.this_turn.successful.is_empty());
        assert!(installed(&b, p));
        assert!(piece(&b, ice).rezzed);
        assert!(!has(&b.game.runner.removed, p));
    }
}

// auditRigChoices:331
#[test]
fn charlatan_can_face_the_rezzed_barrier_instead_of_paying() {
    let mut b = table();
    let p = rig(&mut b, "charlatan");
    live(&mut b, "ice_wall", "hq");
    finish(&mut b);
    ability(&mut b, p);
    route(&mut b, "hq");
    optional_run_decision(&mut b);
    finish(&mut b);
    assert_eq!((b.game.runner.credits, b.game.runner.clicks), (30, 2));
    assert!(b.game.this_turn.successful.is_empty());
}

// auditRigChoices:341
#[test]
fn gpi_can_expose_or_decline_without_trashing_the_tap() {
    for expose in [true, false] {
        let mut b = table();
        let p = rig(&mut b, "gpi_net_tap");
        let wall = install(&mut b, "ice_wall", "rd");
        finish(&mut b);
        b.run("rd");
        through(&mut b, |b| chooser(b).is_some());
        if expose {
            yes(&mut b);
        } else {
            decline(&mut b);
        }
        finish(&mut b);
        assert_eq!(piece(&b, wall).runner_seen, expose);
        assert!(installed(&b, p));
        assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
    }
}

// auditRigChoices:351
#[test]
fn slipstream_can_decline_the_transfer_or_jack_out_after_switching_centrals() {
    for (change, jack) in [(false, false), (true, false), (true, true)] {
        let mut b = table();
        let p = rig(&mut b, "slipstream");
        let wall = live(&mut b, "ice_wall", "rd");
        let other = live(&mut b, "ice_wall", "hq");
        let breaker = rig(&mut b, "corroder");
        finish(&mut b);
        b.run("rd");
        break_with(&mut b, breaker, 0);
        through(&mut b, |b| offered(b, other).is_some());
        assert_eq!(b.game.run.as_ref().unwrap().server, "rd");
        assert!(piece(&b, wall).rezzed);
        if change {
            take(&mut b, other);
            assert_eq!(b.game.run.as_ref().unwrap().server, "hq");
            exact(&mut b, Action::Answer(jack));
            if !jack {
                break_with(&mut b, breaker, 0);
            }
        } else {
            decline(&mut b);
        }
        finish(&mut b);
        assert_eq!(installed(&b, p), !change);
        assert_eq!(has(&b.game.runner.discard, p), change);
        if jack {
            assert!(b.game.this_turn.successful.is_empty());
        } else {
            assert_eq!(
                b.game.this_turn.successful.servers(),
                [if change { "hq" } else { "rd" }]
            );
        }
    }
}

// auditRigChoices:365
#[test]
fn alarm_clock_can_run_without_spending_the_bypass_clicks() {
    let mut b = table();
    rig(&mut b, "alarm_clock");
    live(&mut b, "ice_wall", "hq");
    start(&mut b);
    yes(&mut b);
    optional_run_decision(&mut b);
    finish(&mut b);
    assert_eq!(b.game.this_turn.ran.servers(), ["hq"]);
    assert_eq!(b.game.runner.clicks, 4);
    assert!(b.game.this_turn.successful.is_empty());
}

// auditRigChoices:388
#[test]
fn taking_zero_from_bank_job_replaces_the_breach_but_declining_still_steals() {
    for breach in [true, false] {
        let mut b = table();
        let p = rig(&mut b, "bank_job");
        let prize = install(&mut b, "project_atlas", "new");
        finish(&mut b);
        b.run("remote1");
        through(&mut b, |b| {
            b.game.actions().contains(&Action::Runner(Pick::Amount(0)))
        });
        if breach {
            exact(&mut b, Action::Answer(false));
        } else {
            amount(&mut b, 0);
        }
        finish(&mut b);
        assert_eq!(piece(&b, p).credits, 8);
        assert_eq!(has(&b.game.runner.scored, prize), breach);
    }
}

// auditRigAlternatives:187
#[test]
fn a_threat_three_bypass_can_leave_jeitinho_in_the_heap() {
    let mut b = table();
    let p = discard(&mut b, "jeitinho");
    b.game.runner.points = 3;
    let ice = live(&mut b, "ice_wall", "rd");
    run::start(&mut b.game, "rd", None, trace7_cards::Run::ANY).unwrap();
    b.game.run.as_mut().unwrap().ice = Some(ice);
    runner::bypassed(&mut b.game).unwrap();
    settle(&mut b);
    decline(&mut b);
    assert_eq!(b.game.runner.clicks, 4);
    assert!(has(&b.game.runner.discard, p));
}

// auditRigAlternatives:264
#[test]
fn choosing_no_cards_with_bookmark_or_capstone_still_pays_a_click() {
    for name in ["bookmark", "capstone"] {
        let mut b = table();
        let p = rig(&mut b, name);
        let held = hand(&mut b, name);
        ability(&mut b, p);
        decline(&mut b);
        finish(&mut b);
        assert_eq!(b.game.runner.clicks, 3);
        assert_eq!(b.game.runner.hand.len(), 1);
        assert!(has(&b.game.runner.hand, held));
        assert!(
            !b.game
                .rig
                .iter()
                .chain(&b.game.hosted)
                .any(|q| q.host == Some(p))
        );
    }
}

fn chip_boost(other: &str, select: Option<usize>, pool: u8) {
    let mut b = table();
    let chip = rig(&mut b, "security_chip");
    b.game.pool_version = pool;
    let pair = [rig(&mut b, "gs_shrike_m2"), rig(&mut b, other)];
    live(&mut b, "ice_wall", "hq");
    b.hold(Runner, "encounter-ice");
    finish(&mut b);
    b.run("hq");
    through(&mut b, |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::EncounterIce)
            && b.game.side == Runner
    });
    let before = pair.map(|u| strength(&b, u));
    ability(&mut b, chip);
    let mut b = b.reopen();
    if let Some(i) = select {
        take(&mut b, pair[i]);
        if chooser(&b).is_some() {
            decline(&mut b);
        }
    } else {
        assert!(chooser(&b).is_some());
        decline(&mut b);
    }
    for (i, uid) in pair.into_iter().enumerate() {
        if Some(i) == select {
            assert!(strength(&b, uid) > before[i]);
        } else {
            assert_eq!(strength(&b, uid), before[i]);
        }
    }
    assert!(has(&b.game.runner.discard, chip));
}

// auditRigAlternatives:275
#[test]
fn security_chip_can_boost_just_one_of_two_cloud_breakers() {
    chip_boost("gs_sherman_m3", Some(0), crate::CURRENT_CARD_POOL);
}

// auditRigTargets:128
#[test]
fn security_chip_can_boost_the_non_cloud_breaker_alone() {
    chip_boost("corroder", Some(1), crate::CURRENT_CARD_POOL);
}

// auditRigAlternatives:407
#[test]
fn security_chip_can_boost_no_breakers_and_still_trashes_in_a_resumed_older_pool() {
    for pool in [crate::CURRENT_CARD_POOL, 5] {
        chip_boost("corroder", None, pool);
    }
}

// auditRigAlternatives:286
#[test]
fn declining_e3_leaves_rototurrets_second_subroutine_live() {
    let mut b = table();
    rig(&mut b, "e3_feedback_implants");
    let mimic = rig(&mut b, "mimic");
    live(&mut b, "rototurret", "hq");
    finish(&mut b);
    b.run("hq");
    break_with(&mut b, mimic, 0);
    optional_run_decision(&mut b);
    finish(&mut b);
    assert!(installed(&b, mimic));
    assert!(b.game.this_turn.successful.is_empty());
    assert_eq!(b.game.runner.credits, 29);
}

fn boomerang(two: bool) {
    let mut b = table();
    if two {
        live(&mut b, "ice_wall", "hq");
    }
    let wall = live(&mut b, "ice_wall", "rd");
    let p = hand(&mut b, "boomerang");
    begin_install(&mut b, p);
    if offered(&b, wall).is_some() {
        take(&mut b, wall);
    }
    finish(&mut b);
    let order = |b: &Board| {
        b.game
            .runner
            .deck
            .iter()
            .map(|p| (p.uid, p.handle))
            .collect::<Vec<_>>()
    };
    let before = order(&b);
    if two {
        b.run("hq");
        through(&mut b, |b| {
            b.game.run.is_none()
                || b.game
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == run::Window::EncounterIce)
        });
        assert!(!b.offers().iter().any(|a| a["card"] == b.game.uid(p)));
        finish(&mut b);
        assert!(installed(&b, p));
        assert!(b.game.this_turn.successful.is_empty());
    }
    b.run("rd");
    through(&mut b, |b| {
        b.offers().iter().any(|a| a["card"] == b.game.uid(p))
    });
    let handle = b.game.uid(p);
    b.choose(|a| a["card"] == handle);
    optional_run_decision(&mut b);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, p));
    assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
    assert_eq!(order(&b), before);
}

// auditRigAlternatives:304
#[test]
fn boomerang_can_stay_in_the_heap_after_a_successful_break() {
    boomerang(false);
}

// auditRigTargets:284
#[test]
fn boomerang_distinguishes_identical_walls_on_different_servers() {
    boomerang(true);
}

// auditRigAlternatives:318
#[test]
fn skipping_patron_or_security_testing_preserves_the_normal_breach() {
    for name in ["patron", "security_testing"] {
        let mut b = table();
        rig(&mut b, name);
        let agenda = hand(&mut b, "hostile_takeover");
        start(&mut b);
        assign(&mut b, None);
        finish(&mut b);
        b.run("hq");
        finish(&mut b);
        assert!(has(&b.game.runner.scored, agenda));
        assert_eq!(b.game.runner.credits, 30);
        assert!(b.game.runner.hand.is_empty());
    }
}

// auditRigAlternatives:331
#[test]
fn hannah_can_choose_a_second_remote_then_decline_its_run_tax() {
    let mut b = table();
    let p = rig(&mut b, "hannah_wheels_pilintra");
    let agenda = install(&mut b, "hostile_takeover", "new");
    let tax = live(&mut b, "cold_site_server", "new");
    edit(&mut b, tax).power = 1;
    finish(&mut b);
    ability(&mut b, p);
    route(&mut b, "remote2");
    decline(&mut b);
    finish(&mut b);
    assert!(b.game.this_turn.ran.is_empty());
    assert!(installed(&b, agenda));
    assert_eq!(
        (
            b.game.runner.tags,
            b.game.runner.clicks,
            b.game.runner.credits
        ),
        (0, 4, 30)
    );
}

// auditRigAlternatives:347
#[test]
fn poison_vial_can_stop_after_one_extra_break_leaving_the_last_row_live() {
    let mut b = table();
    let p = rig(&mut b, "poison_vial");
    let endurance = rig(&mut b, "endurance");
    edit(&mut b, endurance).power = 2;
    live(&mut b, "pharos", "rd");
    b.hold(Runner, "encounter-ice");
    finish(&mut b);
    b.run("rd");
    through(&mut b, |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::EncounterIce)
            && b.game.side == Runner
    });
    break_with(&mut b, endurance, 0);
    assert!(b.game.run.as_ref().unwrap().subs[0].broken);
    break_with(&mut b, p, 1);
    let rows = &b.game.run.as_ref().unwrap().subs;
    assert_eq!(piece(&b, p).power, 2);
    assert_eq!(rows.iter().filter(|r| r.broken).count(), 2);
    assert!(!rows[2].broken);
}

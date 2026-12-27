use super::*;

#[test]
fn iain_collects_with_negative_runner_points_and_zero_corp_points() {
    ruling!([9], "Negative points qualify Iain even at zero Corp points");
    let mut b = board(Runner);
    roots::archived(&mut b, "shi_kyu");
    b.run("archives");
    resolve(&mut b, |_, a| {
        a.iter()
            .position(|r| r["mode"] == 1 || r["amountOffer"]["value"] == 1)
    });
    assert_eq!(b.game.runner.points, -1);
    assert_eq!(b.game.corp.points, 0);
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 32);
}

#[test]
fn trashing_crisium_during_breach_does_not_retroactively_enable_shutdown() {
    ruling!(
        [17, 575, 576],
        "Trashing Crisium during a normal breach does not enable Emergency Shutdown"
    );
    let mut b = board(Runner);
    live(&mut b, "ice_wall", "rd");
    let grid = live(&mut b, "crisium_grid", "hq");
    let agenda = hand(&mut b, "hostile_takeover");
    attack(&mut b, "hq");
    resolve(&mut b, |b, a| {
        a.iter()
            .position(|r| r["access"] == "trash" || r["access"] == "steal")
            .or_else(|| card(b, a, grid))
    });
    assert!(has(&b.game.corp.discard, grid));
    assert!(has(&b.game.runner.scored, agenda));
    let event = hand(&mut b, "emergency_shutdown");
    assert!(!playable(&b, event));
}

#[test]
fn crisium_suppresses_jailbreak_bonus_but_not_the_regular_breach() {
    ruling!([495], "Crisium stops the Jailbreak access bonus");
    let mut b = board(Runner);
    let grid = live(&mut b, "crisium_grid", "rd");
    let prize = top(&mut b, "hostile_takeover");
    top(&mut b, "hedge_fund");
    play(&mut b, "jailbreak");
    resolve(&mut b, |b, a| {
        a.iter()
            .position(|r| r["server"] == "rd" || r["mode"] == "rd" || r["access"] == "steal")
            .or_else(|| card(b, a, grid))
    });
    assert!(b.game.successful.is_empty());
    assert!(has(&b.game.corp.deck, prize));
    assert!(b.accesses.iter().any(|s| s == "rd"));
}

#[test]
fn sneakdoor_checks_crisium_before_and_after_redirection() {
    ruling!(
        [578, 579],
        "Sneakdoor checks Crisium both before redirection and at the destination"
    );
    for site in ["hq", "archives"] {
        let mut b = board(Runner);
        let hq = hand(&mut b, "hostile_takeover");
        let archives = roots::archived(&mut b, "project_atlas");
        let grid = live(&mut b, "crisium_grid", site);
        let uid = install(&mut b, "sneakdoor_beta", "");
        finish(&mut b);
        roots::activate(&mut b, uid);
        resolve(&mut b, |b, a| {
            a.iter()
                .position(|r| r["access"] == "steal")
                .or_else(|| card(b, a, grid))
        });
        assert!(b.game.successful.is_empty());
        assert_eq!(
            ids(&b.game.runner.scored),
            [if site == "hq" { hq } else { archives }]
        );
    }
}

#[test]
fn dzmz_increases_the_memory_base_set_by_ekomind() {
    ruling!([20], "DZMZ adds memory to the value set by Ekomind");
    let mut b = board(Runner);
    install(&mut b, "ekomind", "");
    install(&mut b, "dzmz_optimizer", "");
    grip(&mut b, 5);
    assert_eq!(runner::max_memory(&b.game), 6);
}

#[test]
fn glenn_requires_a_click_to_host_and_forfeiting_drops_the_cargo() {
    ruling!(
        [22],
        "Glenn Station hosts only for a click and drops its cargo on forfeit"
    );
    let mut b = board(Corp);
    let cargo = hand(&mut b, "hedge_fund");
    let station = score(&mut b, "glenn_station");
    finish(&mut b);
    assert!(has(&b.game.corp.hand, cargo));
    let clicks = b.game.corp.clicks;
    roots::activate(&mut b, station);
    resolve(&mut b, |b, a| card(b, a, cargo));
    assert_eq!(b.game.corp.clicks, clicks - 1);
    assert_eq!(piece(&b, cargo).host, Some(station));
    b.game.forfeit(station).unwrap();
    assert!(has(&b.game.corp.discard, cargo));
}

#[test]
fn twins_reencounters_archer_before_jack_out_and_consumes_the_copy() {
    ruling!(
        [26],
        "The Twins force Archer before any opportunity to jack out"
    );
    let mut b = board(Runner);
    live(&mut b, "the_twins", "rd");
    scored(&mut b, Corp, "hostile_takeover");
    let ice = live(&mut b, "archer", "rd");
    let copy = hand(&mut b, "archer");
    start_run(&mut b, "rd");
    let r = b.game.run.as_mut().unwrap();
    r.phase = run::Window::Movement;
    r.ice = Some(ice);
    r.position = 1;
    b.game.pass_ice_reactions(ice).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| {
        assert!(a.iter().all(|r| r["kind"] != "jack-out"));
        card(b, a, copy)
    });
    assert!(has(&b.game.corp.discard, copy));
    assert!(b.game.run.is_none());
    assert!(b.game.successful.is_empty());
}

#[test]
fn edward_kim_consumes_his_first_operation_in_archives() {
    ruling!([27], "Edward Kim uses his first operation in Archives");
    let mut b = board(Runner);
    identity(&mut b, "edward_kim_humanitys_hammer");
    roots::archived(&mut b, "hedge_fund");
    b.run("archives");
    resolve(&mut b, |_, _| None);
    let next = hand(&mut b, "hedge_fund");
    b.run("hq");
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.corp.hand, next));
}

#[test]
fn exchanged_agenda_keeps_counters_and_hosted_cards_without_activating() {
    ruling!(
        [32],
        "Turntable leaves counters and hosted cards on an inactive exchanged agenda"
    );
    let mut b = board(Runner);
    install(&mut b, "turntable", "");
    let spire = scored(&mut b, Corp, "the_basalt_spire");
    edit(&mut b, spire).agenda = 2;
    let cargo = hand(&mut b, "hedge_fund");
    b.game.host_hidden(spire, cargo).unwrap();
    hand(&mut b, "hostile_takeover");
    attack(&mut b, "hq");
    resolve(&mut b, |b, a| {
        card(b, a, spire).or_else(|| {
            a.iter()
                .position(|r| r["answer"] == true || r["access"] == "steal")
        })
    });
    assert!(has(&b.game.runner.scored, spire));
    assert_eq!(piece(&b, cargo).host, Some(spire));
    assert_eq!(piece(&b, spire).agenda, 2);
    assert!(!runner::active(&b.game).any(|p| p.uid == spire));
}

#[test]
fn slums_removes_instead_of_trashing_and_maw_still_trashes_hq() {
    ruling!(
        [36],
        "Salsette Slums removes the access, leaving Maw eligible"
    );
    let mut b = board(Runner);
    install(&mut b, "salsette_slums", "");
    install(&mut b, "maw", "");
    let hq = hand(&mut b, "hedge_fund");
    let pad = live(&mut b, "pad_campaign", "new");
    attack(&mut b, "remote1");
    resolve(&mut b, |_, a| {
        a.iter().position(|r| r["accessSource"] == "salsette_slums")
    });
    assert!(has(&b.game.corp.removed, pad));
    assert!(has(&b.game.corp.discard, hq));
}

#[test]
fn bifrost_and_news_cycle_each_repeat_next_wave_damage() {
    ruling!([38], "Both Bifrost and 24/7 repeat NEXT Wave damage");
    let mut b = board(Corp);
    let wave = scored(&mut b, Corp, "next_wave_2");
    live(&mut b, "next_bronze", "rd");
    grip(&mut b, 3);
    finish(&mut b);
    let array = score(&mut b, "bifrost_array");
    resolve(&mut b, |b, a| {
        card(b, a, wave).or_else(|| a.iter().position(|r| r["answer"] == true))
    });
    assert_eq!(b.game.runner.core, 1);
    play(&mut b, "24_7_news_cycle");
    resolve(&mut b, |b, a| {
        card(b, a, array)
            .or_else(|| card(b, a, wave))
            .or_else(|| a.iter().position(|r| r["answer"] == true))
    });
    assert_eq!(b.game.runner.core, 2);
}

#[test]
fn preventing_the_expose_still_allows_gpi_to_jack_out() {
    ruling!([56], "Preventing the expose still allows the GPI jack out");
    let mut b = board(Runner);
    let tap = install(&mut b, "gpi_net_tap", "");
    let ice = install(&mut b, "ice_wall", "rd");
    let loyalty = live(&mut b, "zaibatsu_loyalty", "new");
    attack(&mut b, "rd");
    resolve(&mut b, |b, a| {
        if b.game.side == Corp && b.game.prompt.is_some_and(|q| q.source == loyalty) {
            return b.game.actions().iter().position(|x| {
                matches!(
                    x,
                    Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(0))
                )
            });
        }
        a.iter().position(|r| r["answer"] == true)
    });
    assert!(has(&b.game.corp.discard, loyalty));
    assert!(!piece(&b, ice).runner_seen);
    assert!(has(&b.game.runner.discard, tap));
    assert!(b.game.successful.is_empty());
}

#[test]
fn mirror_restores_only_spent_credits_within_the_current_capacity() {
    ruling!(
        [58, 978],
        "Mirror respects both actual spending and the current capacity of Pheromones"
    );
    let mut b = board(Runner);
    let whizzard = identity(&mut b, "whizzard_master_gamer");
    let temple = live(&mut b, "mumba_temple", "new");
    let pheromones = install(&mut b, "pheromones", "");
    let mirror = install(&mut b, "mirror", "");
    start_run(&mut b, "hq");
    edit(&mut b, pheromones).virus = 1;
    edit(&mut b, pheromones).credits = 1;
    b.game.runner.credits = 0;
    crate::pay::ability_pay(&mut b.game, pheromones, 1).unwrap();
    assert_eq!(piece(&b, pheromones).credits, 0);
    b.game.run.as_mut().unwrap().server = "rd".into();
    edit(&mut b, whizzard).credits = 2;
    edit(&mut b, temple).credits = 1;
    for (capacity, target, credits, eligible) in [
        (0, temple, 2, false),
        (2, pheromones, 1, true),
        (2, whizzard, 3, false),
    ] {
        edit(&mut b, pheromones).virus = capacity;
        b.game.trigger(mirror, crate::Event::SuccessfulRd).unwrap();
        b.game.settle().unwrap();
        let legal = b.game.actions();
        let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
        assert_eq!(legal.contains(&pick(pheromones)), eligible);
        explicit(&mut b, pick(target));
        assert_eq!(piece(&b, target).credits, credits);
    }
}

#[test]
fn georgia_may_only_relocate_to_an_existing_server() {
    ruling!([62], "Georgia moves only to existing servers");
    let mut b = opening();
    b.game.active = Corp;
    b.game.side = Corp;
    b.game.phase = Phase::Action;
    b.game.corp.clicks = 4;
    b.game.runner.clicks = 4;
    b.game.turn = 1;
    let root = live(&mut b, "georgia_emelyov", "hq");
    roots::activate(&mut b, root);
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["server"] == "new" || a["mode"] == "new")
    );
    b.choose(|r| r["server"] == "rd" || r["mode"] == "rd");
    assert_eq!(site(&b, root), "rd");
}

#[test]
fn obelus_counts_repeated_hq_and_other_server_accesses_during_one_run() {
    ruling!(
        [89],
        "Obelus counts repeated accesses and accesses outside the attacked server"
    );
    let mut b = board(Runner);
    hand(&mut b, "hedge_fund");
    discard(&mut b, "hedge_fund");
    install(&mut b, "obelus", "");
    start_run(&mut b, "hq");
    // One HQ access now, then Archives. The normal breach takes the same
    // sole HQ copy again. Each direct access has its own candidate set.
    for server in ["hq", "archives"] {
        if server == "hq" {
            run::access_random_hq(&mut b.game).unwrap();
        } else {
            run::additional_breach(&mut b.game, server).unwrap();
        }
        b.game.settle().unwrap();
        for _ in 0..8 {
            if b.game.run.as_ref().unwrap().phase == run::Window::Initiation {
                break;
            }
            let menu = b.game.actions();
            let i = pass(&b.offers())
                .or_else(|| (menu.len() == 1).then_some(0))
                .unwrap();
            explicit(&mut b, menu[i].clone());
        }
        assert_eq!(b.game.run.as_ref().unwrap().phase, run::Window::Initiation);
    }
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.hand.len(), 3);
}

#[test]
fn kusanagi_may_spend_on_unrezzed_ice_without_granting_a_row() {
    ruling!(
        [96],
        "Kusanagi can spend on unrezzed ice even without a rezzed alternative"
    );
    let mut b = board(Runner);
    let project = scored(&mut b, Corp, "project_kusanagi");
    edit(&mut b, project).agenda = 1;
    let target = install(&mut b, "ice_wall", "hq");
    b.hold(Corp, "initiation");
    attack(&mut b, "rd");
    roots::during(&mut b, |a| {
        a["id"] == "project_kusanagi" && a["kind"] == "ability"
    });
    if b.game.actions().contains(&Action::Select(target)) {
        exact(&mut b, Action::Select(target));
    }
    assert_eq!(piece(&b, project).agenda, 0);
    assert_eq!(run::live_subroutines(&b.game, piece(&b, target)).count(), 1);
    assert!(!piece(&b, target).rezzed);
}

#[test]
fn the_gauntlet_counts_derezzed_broken_ice_still_protecting_hq() {
    ruling!(
        [103],
        "Gauntlet counts derezzed broken ice still protecting HQ"
    );
    let mut b = board(Runner);
    let wall = live(&mut b, "ice_wall", "hq");
    install(&mut b, "the_gauntlet", "");
    start_run(&mut b, "hq");
    b.game.run.as_mut().unwrap().broken_ice.push(wall);
    edit(&mut b, wall).rezzed = false;
    for bonus in [1, 0] {
        let before = run::remaining(&b.game);
        runner::notify(&mut b.game, crate::Event::HqAccessCount).unwrap();
        b.game.settle().unwrap();
        assert_eq!(run::remaining(&b.game), before + bonus);
        if bonus > 0 {
            b.game.trash(wall).unwrap();
            b.game.settle().unwrap();
        }
    }
}

#[test]
fn sifr_preserves_negative_and_immutable_strength_and_cannot_undercut_wraparound() {
    ruling!(
        [114],
        "Şifr never raises strength or lowers Lotus Field. Losing Wraparound’s bonus leaves zero"
    );
    for print in ["lotus_field", "architect", "wraparound"] {
        let mut b = board(Runner);
        let source = install(&mut b, "sifr", "");
        let ice = live(&mut b, print, "rd");
        start_run(&mut b, "rd");
        let r = b.game.run.as_mut().unwrap();
        r.ice = Some(ice);
        r.phase = run::Window::EncounterIce;
        if print == "architect" {
            r.ice_strength.push((ice, -4));
        }
        let before = run::strength(&b.game, ice);
        runner::notify(&mut b.game, crate::Event::EncounteredIce).unwrap();
        b.game.settle().unwrap();
        if print == "wraparound" {
            boolean(&mut b, true);
            assert_eq!(run::strength(&b.game, ice), Some(0));
            super::super::identity::install(&mut b, "paperclip", "");
            assert_eq!(run::strength(&b.game, ice), Some(0));
        } else {
            assert!(!b.game.prompt.is_some_and(|q| q.source == source));
            assert_eq!(run::strength(&b.game, ice), before);
            assert_eq!(runner::hand_size(&b.game), 5);
        }
    }
}

#[test]
fn sandburg_reapplies_after_sifr_sets_bulwark_strength() {
    ruling!(
        [971],
        "Sandburg modifies Bulwark after Şifr sets its strength"
    );
    let mut b = board(Runner);
    install(&mut b, "faust", "");
    install(&mut b, "sifr", "");
    live(&mut b, "sandburg", "new");
    let ice = live(&mut b, "bulwark", "rd");
    b.game.corp.credits = 14;
    start_run(&mut b, "rd");
    let r = b.game.run.as_mut().unwrap();
    r.ice = Some(ice);
    r.phase = run::Window::EncounterIce;
    runner::notify(&mut b.game, crate::Event::EncounteredIce).unwrap();
    b.game.settle().unwrap();
    boolean(&mut b, true);
    assert_eq!(run::strength(&b.game, ice), Some(2));
    b.game.trigger(ice, crate::Event::Encountered).unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.corp.credits, 16);
    assert_eq!(run::strength(&b.game, ice), Some(3));
}

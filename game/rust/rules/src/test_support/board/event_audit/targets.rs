//! Physical targets, conditional runs and hidden menu identities.
use super::super::roots::site;
use super::*;

#[test]
fn drive_by_selects_only_hidden_remote_roots_and_spares_exposed_agendas() {
    for idx in 0..3 {
        let mut b = runner();
        let prints = ["project_atlas", "pad_campaign", "crisium_grid"];
        let roots = prints.map(|p| install(&mut b, p, "new"));
        let target = roots[idx];
        let central = install(&mut b, "crisium_grid", "rd");
        let remote = site(&b, target);
        let wall = install(&mut b, "ice_wall", &remote);
        ready(&mut b, Runner);
        launch(&mut b, "drive_by");
        let rows = b.offers();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|a| a.get("id").is_none()
            && a["card"] != b.game.uid(central)
            && a["card"] != b.game.uid(wall)));
        choose(&mut b, target);
        assert!(reveals(&b).contains(&id(prints[idx]).unwrap()));
        for uid in roots {
            let trashed = uid == target && idx != 0;
            assert_eq!(has(&b.game.corp.discard, uid), trashed);
            assert_eq!(installed(&b, uid), !trashed);
        }
    }
}

#[test]
fn preventing_exposure_prevents_the_drive_by_trash() {
    let mut b = opening();
    let source = live(&mut b, "zaibatsu_loyalty", "new");
    let trap = install(&mut b, "project_junebug", "new");
    start(&mut b, Runner);
    launch(&mut b, "drive_by");
    if b.game.actions().contains(&Action::Select(trap)) {
        choose(&mut b, trap);
    }
    exact(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(0)),
    );
    assert!(has(&b.game.corp.discard, source));
    assert!(installed(&b, trap));
    assert!(!piece(&b, trap).runner_seen);
    assert!(!reveals(&b).contains(&piece(&b, trap).id));
}

#[test]
fn pinhole_keeps_remote_agendas_safe_from_imp_for_this_access_only() {
    for protect in [false, true] {
        let mut b = opening();
        let imp = install(&mut b, "imp", "");
        let agenda = install(&mut b, "project_atlas", "new");
        let asset = install(&mut b, "pad_campaign", "new");
        let ignored = install(&mut b, "crisium_grid", "hq");
        let target = if protect { agenda } else { asset };
        start(&mut b, Runner);
        launch(&mut b, "pinhole_threading");
        answer(&mut b, Site("hq"));
        until(&mut b, |b| {
            b.game.side == Runner && b.game.actions().contains(&Action::Select(target))
        });
        assert!(
            b.offers()
                .iter()
                .all(|a| a.get("id").is_none() && a["card"] != b.game.uid(ignored)),
            "{:?}",
            b.offers()
        );
        choose(&mut b, target);
        if protect {
            assert!(b.offers().iter().all(|a| a["accessSource"] != "imp"));
        } else {
            answer(&mut b, AccessSource("imp"));
        }
        ready(&mut b, Runner);
        assert!(installed(&b, agenda));
        assert_eq!(installed(&b, asset), protect);
        assert_eq!(has(&b.game.corp.discard, asset), !protect);
        assert_eq!(piece(&b, imp).virus, if protect { 2 } else { 1 });
        assert_eq!(b.game.runner.points, 0);
        if protect {
            run(&mut b, "remote1");
            assert!(has(&b.game.runner.scored, agenda));
        }
    }
}

#[test]
fn bravado_pays_for_the_selected_ice_and_requires_a_run_for_base_income() {
    for site in [None, Some("hq"), Some("rd")] {
        let mut b = opening();
        let target = top(&mut b, "project_atlas");
        if site.is_some() {
            live(&mut b, "ice_wall", "hq");
            install(&mut b, "ice_wall", "rd");
            install(&mut b, "ice_wall", "rd");
        }
        start(&mut b, Runner);
        let event = launch(&mut b, "bravado");
        if let Some(server) = site {
            assert!(
                !b.offers()
                    .iter()
                    .any(|a| a["server"] == "archives" || a["mode"] == "archives")
            );
            answer(&mut b, Site(server));
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.this_turn.ran.len(), usize::from(site.is_some()));
        let reward = match site {
            Some("rd") => 8,
            Some(_) => 6,
            None => 0,
        };
        assert_eq!(b.game.runner.credits, 30 - cost("bravado") + reward);
        assert!(has(&b.game.runner.discard, event));
        assert_eq!(has(&b.game.runner.scored, target), site == Some("rd"));
        assert_eq!(has(&b.game.corp.deck, target), site != Some("rd"));
    }
}

#[test]
fn khusyuk_never_presents_the_seventh_card_regardless_of_rig_size() {
    let mut b = opening();
    for _ in 0..3 {
        install(&mut b, "daily_casts", "");
        install(&mut b, "dyson_mem_chip", "");
    }
    install(&mut b, "cleaver", "");
    let seventh = top(&mut b, "project_atlas");
    let sixth = top(&mut b, "hostile_takeover");
    for _ in 0..5 {
        top(&mut b, "hedge_fund");
    }
    start(&mut b, Runner);
    launch(&mut b, "khusyuk");
    until(&mut b, |b| {
        b.offers()
            .iter()
            .enumerate()
            .any(|(i, a)| Number(3).offered(b, a, i))
    });
    answer(&mut b, Number(3));
    assert_eq!(b.offers().len(), 6);
    assert!(b.offers().iter().all(|a| a["card"] != b.game.uid(seventh)));
    choose(&mut b, sixth);
    ready(&mut b, Runner);
    assert!(has(&b.game.runner.scored, sixth));
    assert!(has(&b.game.corp.deck, seventh));
    assert_eq!(b.game.runner.points, 1);
}

#[test]
fn central_trashes_spend_the_event_allowance_only_on_the_chosen_server() {
    for server in ["hq", "rd"] {
        for print in ["aircheck", "demolition_run"] {
            let mut b = runner();
            let air = print == "aircheck";
            let card = if air { "pad_campaign" } else { "hedge_fund" };
            let hq = hand(&mut b, card);
            let rd = top(&mut b, card);
            if air {
                let agenda = install(&mut b, "project_atlas", "new");
                ready(&mut b, Runner);
                resolve(
                    &mut b,
                    print,
                    &[Site(server), Access("trash"), Answer(true)],
                );
                assert_eq!(b.game.runner.credits, 30 - cost(print));
                assert!(has(&b.game.runner.scored, agenda));
                assert_eq!(b.game.this_turn.ran.len(), 2);
            } else {
                b.game.runner.credits = cost(print);
                resolve(&mut b, print, &[Site(server), AccessSource(print)]);
                assert_eq!(b.game.runner.credits, 0);
            }
            assert_eq!(has(&b.game.corp.hand, hq), server == "rd");
            assert_eq!(has(&b.game.corp.discard, hq), server == "hq");
            assert_eq!(has(&b.game.corp.deck, rd), server == "hq");
            assert_eq!(has(&b.game.corp.discard, rd), server == "rd");
        }
    }
}

#[test]
fn jailbreak_draws_once_and_steals_both_agendas_from_only_the_selected_central() {
    for server in ["hq", "rd"] {
        let mut b = runner();
        let hq = [(); 2].map(|_| hand(&mut b, "hostile_takeover"));
        let rd = [(); 2].map(|_| top(&mut b, "project_atlas"));
        let draw = b.game.runner.deck[0].uid;
        resolve(&mut b, "jailbreak", &[Site(server)]);
        assert_eq!(hand_ids(&b.game.runner.hand), [draw]);
        assert!(hq.iter().all(|&p| has(
            if server == "hq" {
                &b.game.runner.scored
            } else {
                &b.game.corp.hand
            },
            p
        )));
        assert!(rd.iter().all(|&p| has(
            if server == "rd" {
                &b.game.runner.scored
            } else {
                &b.game.corp.deck
            },
            p
        )));
        assert_eq!(b.game.runner.points, if server == "hq" { 2 } else { 4 });
    }
}

#[test]
fn take_a_dive_counts_only_subroutines_resolved_on_the_selected_server() {
    for site in ["hq", "rd"] {
        let mut b = opening();
        live(&mut b, "pop_up_window", "rd");
        start(&mut b, Runner);
        let source = launch(&mut b, "take_a_dive");
        b.finish_script(
            "take_a_dive",
            &[Site(site)],
            &[Mode("pay"), Access("leave")],
        );
        assert_eq!(b.game.this_turn.successful.servers(), [site]);
        assert_eq!(b.game.bad_pub, u8::from(site == "rd"));
        assert!(removed(&b, source));
    }
}

#[test]
fn because_i_can_shuffles_the_entire_attacked_root_only() {
    for extra in [false, true] {
        let mut b = opening();
        let untouched = extra.then(|| install(&mut b, "pad_campaign", "new"));
        let atlas = install(&mut b, "project_atlas", "new");
        let remote = site(&b, atlas);
        let grid = install(&mut b, "crisium_grid", &remote);
        start(&mut b, Runner);
        let mut picks = Vec::new();
        if extra {
            picks.push(Site(&remote));
        }
        picks.push(Answer(true));
        resolve(&mut b, "because_i_can", &picks);
        assert!(has(&b.game.corp.deck, atlas) && has(&b.game.corp.deck, grid));
        if let Some(other) = untouched {
            assert!(installed(&b, other));
        }
        assert_eq!(b.game.runner.points, 0);
    }
}

#[test]
fn blackmail_denies_rez_and_high_stakes_job_rewards_the_selected_rd_run() {
    for print in ["blackmail", "high_stakes_job"] {
        let mut b = opening();
        let leave = hand(&mut b, "project_atlas");
        let target = top(&mut b, "hostile_takeover");
        let wall = install(&mut b, "ice_wall", "rd");
        install(&mut b, "ice_wall", "hq");
        if print == "blackmail" {
            b.game.bad_pub = 1;
        }
        start(&mut b, Runner);
        launch(&mut b, print);
        answer(&mut b, Site("rd"));
        until(&mut b, |b| {
            if print == "blackmail" && b.game.run.is_some() {
                assert!(b.offers().iter().all(|a| a["kind"] != "rez"));
            }
            b.game.phase == Phase::Action
        });
        assert!(has(&b.game.runner.scored, target));
        assert!(has(&b.game.corp.hand, leave));
        assert!(!piece(&b, wall).rezzed);
        assert_eq!(
            b.game.runner.credits,
            30 - cost(print) + if print == "blackmail" { 0 } else { 12 }
        );
    }
}

#[test]
fn running_interference_doubles_the_approached_walls_rez_price() {
    let mut b = opening();
    let wall = install(&mut b, "ice_wall", "rd");
    let leave = install(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    resolve(&mut b, "running_interference", &[Site("rd"), Kind("rez")]);
    assert!(piece(&b, wall).rezzed);
    assert!(!piece(&b, leave).rezzed);
    assert_eq!(b.game.corp.credits, 28);
}

#[test]
fn kompromat_derezzes_only_the_target_protecting_rd() {
    let mut b = opening();
    let target = live(&mut b, "pop_up_window", "rd");
    let leave = live(&mut b, "pop_up_window", "hq");
    start(&mut b, Runner);
    let source = resolve(
        &mut b,
        "kompromat",
        &[Site("rd"), Mode("pay"), Card(target)],
    );
    assert!(removed(&b, source));
    assert!(!piece(&b, target).rezzed);
    assert!(piece(&b, leave).rezzed);
    assert_eq!(b.game.bad_pub, 0);
}

#[test]
fn spot_the_prey_reveals_a_remote_while_running_hq() {
    let mut b = opening();
    let trap = install(&mut b, "pad_campaign", "new");
    let agenda = hand(&mut b, "project_atlas");
    start(&mut b, Runner);
    launch(&mut b, "spot_the_prey");
    if b.game.actions().contains(&Action::Select(trap)) {
        choose(&mut b, trap);
    }
    assert!(reveals(&b).contains(&piece(&b, trap).id));
    b.finish_script("spot_the_prey", &[Site("hq")], &[]);
    assert!(has(&b.game.runner.scored, agenda));
    assert!(installed(&b, trap));
}

#[test]
fn front_company_requires_a_central_before_bravados_only_iced_remote() {
    let mut b = opening();
    live(&mut b, "front_company", "new");
    let goal = install(&mut b, "project_atlas", "new");
    install(&mut b, "ice_wall", "remote2");
    start(&mut b, Runner);
    launch(&mut b, "bravado");
    b.finish_script("bravado", &[], &[Mode("skip")]);
    assert!(b.game.this_turn.ran.is_empty());
    assert!(installed(&b, goal));
    assert_eq!(b.game.runner.credits, 30 - cost("bravado"));
    run(&mut b, "hq");
    launch(&mut b, "bravado");
    b.finish_script("bravado", &[], &[Site("remote2")]);
    assert_eq!(b.game.this_turn.ran.len(), 2);
    assert!(has(&b.game.runner.scored, goal));
    assert_eq!(b.game.runner.credits, 30 - 2 * cost("bravado") + 7);
}

#[test]
fn chain_reaction_removes_selected_ice_root_and_runner_program() {
    let mut b = runner();
    b.game.runner.clicks += 3;
    for site in ["rd", "hq", "archives"] {
        run(&mut b, site);
    }
    let wall = install(&mut b, "ice_wall", "rd");
    let asset = install(&mut b, "pad_campaign", "new");
    let spare = install(&mut b, "crisium_grid", "hq");
    let breaker = install(&mut b, "corroder", "");
    let resource = install(&mut b, "daily_casts", "");
    ready(&mut b, Runner);
    resolve(
        &mut b,
        "chain_reaction",
        &[Card(wall), Card(asset), Card(breaker)],
    );
    assert!(has(&b.game.corp.discard, wall) && has(&b.game.corp.discard, asset));
    for hidden in [wall, asset] {
        assert!(!piece(&b, hidden).faceup);
    }
    assert!(installed(&b, spare));
    assert!(has(&b.game.runner.discard, breaker));
    assert!(installed(&b, resource));
}

#[test]
fn credit_kiting_selects_the_resource_without_installing_the_affordable_program() {
    let mut b = runner();
    run(&mut b, "archives");
    let casts = hand(&mut b, "daily_casts");
    let breaker = hand(&mut b, "corroder");
    resolve(&mut b, "credit_kiting", &[Card(casts)]);
    assert!(installed(&b, casts));
    assert!(has(&b.game.runner.hand, breaker));
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.credits, 30 - cost("credit_kiting"));
}

#[test]
fn moshing_replaces_three_selected_cards_preserving_the_fourth_and_draw_order() {
    let mut b = runner();
    let costs = ["corroder", "mimic", "daily_casts"].map(|print| hand(&mut b, print));
    let saved = hand(&mut b, "sure_gamble");
    let mut expected = vec![saved];
    expected.extend(hand_ids(&b.game.runner.deck[..3]));
    resolve(&mut b, "moshing", &costs.map(Card));
    assert_eq!(hand_ids(&b.game.runner.hand), expected);
    assert!(costs.iter().all(|&uid| has(&b.game.runner.discard, uid)));
    assert_eq!(b.game.runner.credits, 33 - cost("moshing"));
}

#[test]
fn glut_cipher_turns_only_the_five_returned_cards_facedown_in_archives() {
    let mut b = runner();
    let cards = [
        "ice_wall",
        "hedge_fund",
        "pad_campaign",
        "crisium_grid",
        "hostile_takeover",
    ]
    .map(|print| discard(&mut b, print));
    let kept = discard(&mut b, "project_atlas");
    resolve(&mut b, "glut_cipher", &cards.map(Card));
    assert_eq!(b.game.runner.points, 0);
    assert!(b.game.corp.hand.is_empty());
    assert!(has(&b.game.corp.discard, kept) && piece(&b, kept).faceup);
    assert!(
        cards
            .iter()
            .all(|&uid| has(&b.game.corp.discard, uid) && !piece(&b, uid).faceup)
    );
}

#[test]
fn labor_rights_can_choose_an_old_heap_copy_and_two_newly_trashed_cards() {
    let mut b = runner();
    let old = discard(&mut b, "corroder");
    let first = top(&mut b, "daily_casts");
    let other = top(&mut b, "sure_gamble");
    let last = top(&mut b, "mimic");
    let card = resolve(
        &mut b,
        "labor_rights",
        &[Card(old), Card(first), Card(last)],
    );
    assert!(removed(&b, card));
    assert_eq!(hand_ids(&b.game.runner.discard), [other]);
    assert_eq!(b.game.runner.hand.len(), 1);
    assert!(
        [old, first, last]
            .iter()
            .all(|&uid| has(&b.game.runner.deck, uid) || has(&b.game.runner.hand, uid))
    );
}

#[test]
fn careful_planning_targets_remote_slots_but_not_ice_on_an_upgrade() {
    let mut b = opening();
    let center = live(&mut b, "awakening_center", "new");
    let host = format!("host/{}", b.game.uid(center));
    let child = install(&mut b, "eli_1_0", &host);
    let remote = site(&b, center);
    let asset = install(&mut b, "pad_campaign", &remote);
    let wall = install(&mut b, "ice_wall", &remote);
    let central = install(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    launch(&mut b, "careful_planning");
    let choices = b.game.actions();
    for uid in [asset, wall, center] {
        assert!(choices.contains(&Action::Select(uid)));
    }
    for uid in [child, central] {
        assert!(!choices.contains(&Action::Select(uid)));
    }
    choose(&mut b, wall);
    assert!(b.game.discounted_rez_cost(piece(&b, wall), 0).is_none());
    assert!(b.game.discounted_rez_cost(piece(&b, central), 0).is_some());
}

#[test]
fn reshape_exchanges_only_the_selected_unrezzed_ice() {
    let mut b = opening();
    let center = live(&mut b, "awakening_center", "rd");
    let host = format!("host/{}", b.game.uid(center));
    let child = install(&mut b, "eli_1_0", &host);
    let a = install(&mut b, "ice_wall", "hq");
    let keep = install(&mut b, "pop_up_window", "rd");
    let c = install(&mut b, "wall_of_static", "archives");
    start(&mut b, Runner);
    launch(&mut b, "reshape");
    assert!(!b.game.actions().contains(&Action::Select(child)));
    let mut grouped = b.reopen();
    assert!(grouped.game.apply_picks(vec![a, child]).is_err());
    grouped.game.apply_picks(vec![a, c]).unwrap();
    choose(&mut b, a);
    assert!(!b.game.actions().contains(&Action::Select(child)));
    choose(&mut b, c);
    for game in [&b, &grouped] {
        assert_eq!(piece(game, child).host, Some(center));
        assert_eq!(
            [a, keep, c].map(|uid| site(game, uid)),
            ["archives", "rd", "hq"]
        );
        assert!([a, keep, c].iter().all(|&uid| !piece(game, uid).rezzed));
    }
}

#[test]
fn reshape_with_no_legal_pair_never_opens_a_partial_choice() {
    let mut b = opening();
    let center = live(&mut b, "awakening_center", "rd");
    let host = format!("host/{}", b.game.uid(center));
    let child = install(&mut b, "eli_1_0", &host);
    let wall = install(&mut b, "ice_wall", "hq");
    live(&mut b, "eli_1_0", "archives");
    start(&mut b, Runner);
    resolve(&mut b, "reshape", &[]);
    assert!(b.game.prompt.is_none());
    assert_eq!(piece(&b, child).host, Some(center));
    assert_eq!(site(&b, wall), "hq");
}

#[test]
fn reopening_an_unfinishable_reshape_retracts_only_the_staged_pick() {
    let mut b = opening();
    let center = live(&mut b, "awakening_center", "rd");
    let host = format!("host/{}", b.game.uid(center));
    let child = install(&mut b, "eli_1_0", &host);
    let a = install(&mut b, "ice_wall", "hq");
    let c = install(&mut b, "wall_of_static", "archives");
    start(&mut b, Runner);
    let source = launch(&mut b, "reshape");
    let balance = (b.game.runner.credits, b.game.runner.clicks);
    for other_pair in [true, false] {
        // Older writers offered the hosted copy as a first pick, even
        // if there was only one other unrezzed ice on the entire board.
        let mut old = b.game.clone();
        old.selected.push(child);
        old.piece_mut(c).unwrap().rezzed = !other_pair;
        let mut game: crate::Game =
            serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
        game.bind(&b.seed, old.formats.each_ref().map(String::as_str))
            .unwrap();
        assert!(game.selected.is_empty());
        assert_eq!(game.piece(child).unwrap().host, Some(center));
        assert!(has(&game.server("hq").unwrap().ice, a));
        assert!(has(&game.server("archives").unwrap().ice, c));
        if other_pair {
            assert_eq!(game.actions(), b.game.actions());
            game.apply_picks(vec![a, c]).unwrap();
            assert!(has(&game.server("hq").unwrap().ice, c));
        }
        assert!(game.prompt.is_none());
        assert_eq!((game.runner.credits, game.runner.clicks), balance);
        assert_eq!(hand_ids(&game.runner.discard), [source]);
        crate::test_support::restore(&game);
    }
}

#[test]
fn syn_attack_can_discard_the_chosen_pair_or_draw_despite_a_full_choice() {
    for draw in [false, true] {
        let mut b = runner();
        if draw {
            hand(&mut b, "hedge_fund");
            hand(&mut b, "hedge_fund");
            resolve(&mut b, "syn_attack", &[Answer(true)]);
            assert_eq!(b.game.corp.hand.len(), 6);
            assert!(b.game.corp.discard.is_empty());
        } else {
            let a = hand(&mut b, "ice_wall");
            let kept = hand(&mut b, "project_atlas");
            let c = hand(&mut b, "hedge_fund");
            launch(&mut b, "syn_attack");
            assert_eq!(b.game.side, Corp);
            b.finish_script("syn_attack", &[Answer(false), Card(a), Card(c)], &[]);
            assert_eq!(hand_ids(&b.game.corp.hand), [kept]);
            assert!(
                [a, c]
                    .iter()
                    .all(|&uid| has(&b.game.corp.discard, uid) && !piece(&b, uid).faceup)
            );
        }
    }
}

#[test]
fn eye_for_an_eye_exchanges_the_selected_grip_card_for_an_hq_operation() {
    let mut b = runner();
    let cost = hand(&mut b, "daily_casts");
    let saved = hand(&mut b, "corroder");
    let op = hand(&mut b, "hedge_fund");
    resolve(
        &mut b,
        "eye_for_an_eye",
        &[AccessSource("eye_for_an_eye"), Card(cost)],
    );
    assert_eq!(b.game.runner.tags, 1);
    assert!(has(&b.game.corp.discard, op));
    assert!(has(&b.game.runner.discard, cost));
    assert!(has(&b.game.runner.hand, saved));
}

use super::*;

fn pick(b: &Board, action: Action) -> Option<usize> {
    b.game.actions().iter().position(|a| *a == action)
}

fn rd(a: &[Value]) -> Option<usize> {
    a.iter()
        .position(|r| r["server"] == "rd" || r["mode"] == "rd")
}

#[test]
fn manta_locks_the_click_before_laundry_pays_and_keeps_it_after_trash() {
    ruling!(manta_grid);
    let mut b = board(Runner);
    let grid = live(&mut b, "manta_grid", "rd");
    b.game.runner.credits = 7;
    act(&mut b, Runner);
    play(&mut b, "dirty_laundry");
    resolve(&mut b, |_, a| rd(a));
    assert_eq!(b.game.runner.credits, 10);
    b.game.trash(grid).unwrap();
    assert_eq!(b.game.next_clicks, 1);
}

#[test]
fn stinson_removes_the_resolved_terminal_instead_of_discarding_it() {
    ruling!(stinson_terminal_removal);
    let mut b = board(Corp);
    let stinson = live(&mut b, "bryan_stinson", "new");
    b.game.runner.credits = 5;
    b.game.corp.credits = 0;
    let terminal = discard(&mut b, "violet_level_clearance");
    act(&mut b, Corp);
    ability(&mut b, stinson, 0);
    resolve(&mut b, |b, a| card(b, a, terminal));
    assert_eq!(b.game.corp.credits, 8);
    assert_eq!(b.game.corp.hand.len(), 4);
    assert_eq!(b.game.corp.clicks, 0);
    assert!(has(&b.game.corp.removed, terminal));
}

#[test]
fn virtual_tour_only_mandates_installed_trash_including_hosted_credits() {
    ruling!(virtual_tour_installed);
    let mut b = board(Runner);
    for server in ["hq", "rd"] {
        let uid = if server == "hq" {
            hand(&mut b, "mumbad_virtual_tour")
        } else {
            top(&mut b, "mumbad_virtual_tour")
        };
        b.run(server);
        let mut saw_leave = false;
        resolve(&mut b, |b, a| {
            if b.game.accessed_card() == Some(uid) {
                assert_eq!(b.game.side, Runner);
                assert_ne!(frame(b, Runner)["promptMessage"]["key"], "Influence");
                saw_leave |= a.iter().any(|r| r["access"] == "leave");
            }
            None
        });
        assert!(saw_leave);
        assert!(has(
            if server == "hq" {
                &b.game.corp.hand
            } else {
                &b.game.corp.deck
            },
            uid
        ));
    }
    let tour = install(&mut b, "mumbad_virtual_tour", "new");
    let destination = site(&b, tour);
    let ghost = install(&mut b, "ghost_runner", "");
    b.game.runner.credits = 2;
    let before = piece(&b, ghost).credits;
    attack(&mut b, &destination);
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.corp.discard, tour));
    assert!(piece(&b, ghost).credits + 3 <= before);
}

fn pass_ice(b: &mut Board, ice: Uid) {
    start_run(b, "rd");
    let r = b.game.run.as_mut().unwrap();
    r.ice = Some(ice);
    r.phase = run::Window::Movement;
    r.position = 1;
    b.game
        .pass_ice_reactions(crate::run::at_pass::Passage::Unencountered(ice))
        .unwrap();
    b.game.settle().unwrap();
}

#[test]
fn mumbad_swap_and_twins_reencounter_keep_the_position_in_both_orders() {
    ruling!(mumbad_city_grid);
    for grid_first in [false, true] {
        let mut b = board(Runner);
        let grid = live(&mut b, "mumbad_city_grid", "rd");
        let twins = live(&mut b, "the_twins", "rd");
        let popup = live(&mut b, "pop_up_window", "rd");
        let wall = live(&mut b, "ice_wall", "rd");
        let copy = hand(&mut b, "pop_up_window");
        let old = b.game.corp.credits;
        pass_ice(&mut b, popup);
        for _ in 0..40 {
            if has(&b.game.corp.discard, copy)
                && b.game.server("rd").unwrap().ice[0].uid == wall
                && b.game.corp.credits == old + 1
                && b.game.run.as_ref().unwrap().phase == run::Window::Movement
            {
                break;
            }
            let rows = b.offers();
            let i = card(&b, &rows, if grid_first { grid } else { twins })
                .or_else(|| card(&b, &rows, wall))
                .or_else(|| card(&b, &rows, copy))
                .or_else(|| pick(&b, Action::Answer(true)))
                .or_else(|| pick(&b, Action::Encounter(run::Choice::Pay(1))))
                .or_else(|| pass(&rows))
                .or_else(|| (rows.len() == 1).then_some(0))
                .unwrap_or_else(|| panic!("{:?}", b.game.actions()));
            let action = b.game.actions()[i].clone();
            explicit(&mut b, action);
        }
        assert_eq!(b.game.run.as_ref().unwrap().position, 1);
        assert_eq!(b.game.server("rd").unwrap().ice[0].uid, wall);
        assert!(has(&b.game.corp.discard, copy));
        assert_eq!(b.game.corp.credits, old + 1);
    }
}

#[test]
fn false_echo_returns_passed_ice_before_mumbad_can_choose() {
    let mut b = board(Runner);
    let grid = live(&mut b, "mumbad_city_grid", "rd");
    install(&mut b, "ice_wall", "rd");
    let passed = install(&mut b, "enigma", "rd");
    let echo = install(&mut b, "false_echo", "");
    b.game.corp.credits = 0;
    attack(&mut b, "rd");
    resolve(&mut b, |b, _| {
        assert!(!b.game.prompt.is_some_and(|p| p.source == grid));
        pick(b, Action::Answer(true))
    });
    assert!(has(&b.game.corp.hand, passed));
    assert!(has(&b.game.runner.discard, echo));
}

#[test]
fn disposable_hq_bottoms_the_two_copies_in_the_corps_chosen_order() {
    ruling!(disposable_hq);
    let mut b = board(Runner);
    let wall = hand(&mut b, "ice_wall");
    let enigma = hand(&mut b, "enigma");
    discard(&mut b, "disposable_hq");
    b.run("archives");
    resolve(&mut b, |b, a| {
        card(b, a, wall).or_else(|| card(b, a, enigma))
    });
    let deck = &b.game.corp.deck;
    assert_eq!(ids(&deck[deck.len() - 2..]), [wall, enigma]);
}

fn encounter(b: &mut Board, ice: Uid) {
    start_run(b, "rd");
    run::encounter_ice(&mut b.game, ice).unwrap();
    b.game.settle().unwrap();
    assert_eq!(
        b.game.run.as_ref().unwrap().phase,
        run::Window::EncounterIce
    );
}

#[test]
fn navi_block_keeps_bioroid_click_breaks_and_conditional_implant_breaks() {
    ruling!(navi_mumbai_city_grid);
    let mut b = board(Runner);
    live(&mut b, "navi_mumbai_city_grid", "rd");
    let eli = live(&mut b, "eli_1_0", "rd");
    let implant = install(&mut b, "e3_feedback_implants", "");
    encounter(&mut b, eli);
    assert!(!b.game.paid_source_disabled(piece(&b, eli)));
    assert!(b.game.paid_source_disabled(piece(&b, implant)));
    explicit(&mut b, Action::Encounter(run::Choice::ClickBreak(1)));
    explicit(&mut b, Action::Encounter(run::Choice::Sub(0)));
    for _ in 0..8 {
        if b.game.run.as_ref().unwrap().subs.iter().all(|s| s.broken) {
            break;
        }
        let answer = b
            .game
            .actions()
            .into_iter()
            .find(|a| *a == Action::Answer(true))
            .unwrap_or_else(|| b.game.actions()[0].clone());
        explicit(&mut b, answer);
    }
    let subs = &b.game.run.as_ref().unwrap().subs;
    assert_eq!(subs.len(), 2);
    assert!(subs.iter().all(|s| s.broken));
}

#[test]
fn second_clearance_can_still_jack_out_after_core_damage_without_a_masanori_tag() {
    ruling!(clearance_core_damage);
    let mut b = board(Runner);
    let copies = [
        live(&mut b, "black_level_clearance", "rd"),
        live(&mut b, "black_level_clearance", "rd"),
    ];
    grip(&mut b, 1);
    install(&mut b, "john_masanori", "");
    attack(&mut b, "rd");
    resolve(&mut b, |b, a| {
        pick(b, Action::Answer(b.game.runner.core == 0)).or_else(|| card(b, a, copies[0]))
    });
    assert_eq!(b.game.runner.core, 1);
    assert_eq!(b.game.runner.tags, 0);
    assert_eq!(b.game.corp.credits, 35);
    assert!(copies.iter().any(|&uid| installed(&b, uid)));
}

#[test]
fn ben_musashis_additional_damage_cost_does_not_offer_deus_x() {
    ruling!(ben_musashi);
    let mut b = board(Runner);
    live(&mut b, "ben_musashi", "rd");
    let deus = install(&mut b, "deus_x", "");
    let prize = top(&mut b, "hostile_takeover");
    grip(&mut b, 2);
    attack(&mut b, "rd");
    resolve(&mut b, |b, a| {
        assert!(card(b, a, deus).is_none());
        pick(b, Action::Encounter(run::Choice::Steal))
    });
    assert!(has(&b.game.runner.scored, prize));
    assert_eq!(b.game.runner.hand.len(), 0);
}

#[test]
fn phillips_collects_twice_for_a_single_activation_breaking_two_subroutines() {
    ruling!(henry_phillips);
    let mut b = board(Runner);
    live(&mut b, "henry_phillips", "rd");
    let eli = live(&mut b, "eli_1_0", "rd");
    let device = install(&mut b, "berserker", "");
    b.game.runner.tags = 1;
    encounter(&mut b, eli);
    run::select(&mut b.game, device, trace7_cards::ice::BreakLimit::Fixed(2)).unwrap();
    for i in 0..2 {
        explicit(&mut b, Action::Encounter(run::Choice::Sub(i)));
    }
    assert_eq!(b.game.corp.credits, 34);
}

#[test]
fn warroid_counts_distinct_trash_batches_but_ignores_removal() {
    ruling!(warroid_tracker);
    for mode in ["selfFirst", "last", "together", "keyhole", "slums"] {
        let mut b = board(Runner);
        let asset = live(&mut b, "adonis_campaign", "new");
        let destination = site(&b, asset);
        let tracker = live(
            &mut b,
            "warroid_tracker",
            if mode == "keyhole" {
                "rd"
            } else {
                &destination
            },
        );
        let copies = std::array::from_fn::<_, 5, _>(|_| install(&mut b, "daily_casts", ""));
        let respond = |b: &mut Board| {
            resolve(b, |b, a| {
                copies
                    .iter()
                    .find_map(|&uid| card(b, a, uid))
                    .or_else(|| card(b, a, tracker))
            })
        };
        if mode == "keyhole" {
            let keyhole = install(&mut b, "keyhole", "");
            let top = b.game.corp.deck[0].uid;
            act(&mut b, Runner);
            roots::activate(&mut b, keyhole);
            resolve(&mut b, |b, a| {
                b.game.actions().iter().position(|x|matches!(x,Action::Select(u) if *u==top || b.game.corp.deck.iter().any(|p|p.uid==*u))).or_else(|| copies.iter().find_map(|&u| card(b, a, u)))
            });
        } else if mode == "slums" {
            install(&mut b, "salsette_slums", "");
            attack(&mut b, &destination);
            resolve(&mut b, |b, a| {
                a.iter()
                    .position(|r| r["accessSource"] == "salsette_slums")
                    .or_else(|| card(b, a, asset))
            });
            assert!(has(&b.game.corp.removed, asset));
        } else {
            let groups = match mode {
                "together" => vec![vec![asset, tracker]],
                "last" => vec![vec![asset], vec![tracker]],
                _ => vec![vec![tracker], vec![asset]],
            };
            for group in groups {
                b.game.trash_corp_group(Runner, group, true).unwrap();
                settle(&mut b);
                respond(&mut b);
            }
        }
        assert_eq!(
            b.game.runner.discard.len(),
            match mode {
                "slums" => 0,
                "last" => 4,
                _ => 2,
            },
            "{mode}"
        );
    }
}

#[test]
fn helheim_bolsters_a_later_install_after_paying_on_a_bare_server() {
    ruling!(helheim_servers);
    let mut b = board(Runner);
    let grid = live(&mut b, "helheim_servers", "hq");
    let cost = hand(&mut b, "hedge_fund");
    let ice = hand(&mut b, "ice_wall");
    b.hold(Corp, "initiation");
    attack(&mut b, "hq");
    let key = b.game.uid(grid);
    roots::during(&mut b, |a| a["kind"] == "ability" && a["card"] == key);
    select(&mut b, cost);
    assert!(has(&b.game.corp.discard, cost));
    assert!(has(&b.game.corp.hand, ice));
    b.game.install_corp(ice, "hq".into(), 0).unwrap();
    b.game.rez(ice, 0).unwrap();
    assert_eq!(run::strength(&b.game, ice), Some(3));
}

#[test]
fn fractal_and_cyberdelia_resolve_only_when_troll_reaches_the_paid_window() {
    ruling!(fractal_threat_matrix);
    for clicks in [0, 2] {
        let mut b = board(Runner);
        live(&mut b, "fractal_threat_matrix", "rd");
        install(&mut b, "cyberdelia", "");
        live(&mut b, "troll", "rd");
        let deck = b.game.runner.deck.len();
        start_run(&mut b, "rd");
        b.game.runner.clicks = clicks;
        resolve(&mut b, |b, _| {
            pick(b, Action::Answer(true))
                .or_else(|| pick(b, Action::Encounter(run::Choice::Spend(1))))
        });
        assert_eq!(
            b.game.runner.deck.len(),
            deck - if clicks > 0 { 2 } else { 0 }
        );
        assert_eq!(b.game.runner.credits, if clicks > 0 { 31 } else { 30 });
    }
}

#[test]
fn calibration_only_targets_installed_cards_and_excludes_hq() {
    ruling!(calibration_testing);
    let mut b = board(Corp);
    let held = hand(&mut b, "hostile_takeover");
    let target = install(&mut b, "project_atlas", "new");
    let destination = site(&b, target);
    let grid = live(&mut b, "calibration_testing", &destination);
    let copy = hand(&mut b, "calibration_testing");
    assert!(
        !b.game
            .install_destinations(piece(&b, copy))
            .any(|(s, _)| s == "hq")
    );
    act(&mut b, Corp);
    ability(&mut b, grid, 0);
    resolve(&mut b, |b, a| {
        assert!(card(b, a, held).is_none());
        card(b, a, target)
    });
    assert_eq!(piece(&b, target).advancement, 1);
}

#[test]
fn jinja_installs_a_single_draw_batch_in_the_nominated_order_before_burial() {
    ruling!(jinja_ordered_installs);
    for show in [false, true] {
        let mut b = board(Corp);
        let grid = live(&mut b, "jinja_city_grid", "rd");
        if show {
            live(&mut b, "daily_business_show", "new");
        }
        let first = top(&mut b, "enigma");
        let second = top(&mut b, "ice_wall");
        act(&mut b, Corp);
        if show {
            b.game.draw(Corp, 1).unwrap();
            settle(&mut b);
        } else {
            play(&mut b, "anonymous_tip");
        }
        resolve(&mut b, |b, a| {
            if b.game.phase == Phase::Replace {
                return pick(b, Action::Answer(false));
            }
            b.game
                .actions()
                .iter()
                .position(|x| b.game.ordered_draw_subject(x) == Some(id("enigma").unwrap()))
                .or_else(|| card(b, a, first))
                .or_else(|| card(b, a, grid))
                .or_else(|| pick(b, Action::Answer(true)))
                .or_else(|| card(b, a, second))
        });
        assert_eq!(ids(&b.game.server("rd").unwrap().ice), [first, second]);
    }
}

#[test]
fn hopper_draws_before_position_is_set_so_jinja_installs_outermost() {
    ruling!(jinja_hopper);
    let mut b = board(Runner);
    let hopper = scored(&mut b, Corp, "advanced_concept_hopper");
    let grid = live(&mut b, "jinja_city_grid", "rd");
    install(&mut b, "ice_wall", "rd");
    let drawn = top(&mut b, "enigma");
    act(&mut b, Runner);
    b.hold(Corp, "approach-ice");
    b.run("rd");
    let mut saw = false;
    resolve(&mut b, |b, a| {
        if !saw && let Some(ice) = b.game.run.as_ref().and_then(|r| r.ice) {
            assert_eq!(ice, drawn);
            saw = true;
        }
        if b.game.prompt.is_some_and(|p| p.source == hopper) {
            return a.iter().position(|r| r["mode"] == "draw").or(Some(0));
        }
        if b.game.prompt.is_some_and(|p| p.source == grid) {
            return pick(b, Action::Answer(true)).or_else(|| card(b, a, drawn));
        }
        None
    });
    assert!(saw);
}

#[test]
fn code_replicator_allows_jacking_out_on_the_outermost_ice() {
    ruling!(code_replicator);
    let mut b = board(Runner);
    let ice = live(&mut b, "ice_wall", "rd");
    let grid = live(&mut b, "code_replicator", "rd");
    pass_ice(&mut b, ice);
    resolve(&mut b, |b, _| {
        pick(b, Action::Answer(true)).or_else(|| pick(b, Action::Encounter(run::Choice::JackOut)))
    });
    assert!(b.game.run.is_none());
    assert!(has(&b.game.corp.discard, grid));
    assert!(b.game.this_turn.successful.is_empty());
}

#[test]
fn tempus_requires_preventable_core_damage_only_below_two_clicks() {
    ruling!(tempus);
    for clicks in [0, 1, 2] {
        let mut b = board(Runner);
        hand(&mut b, "tempus");
        let filter = install(&mut b, "feedback_filter", "");
        grip(&mut b, 1);
        start_run(&mut b, "hq");
        b.game.runner.clicks = clicks;
        resolve(&mut b, |b, a| {
            card(b, a, filter)
                .or_else(|| pick(b, Action::Answer(true)))
                .or_else(|| pick(b, Action::Prevent(1)))
        });
        assert_eq!(b.game.runner.clicks, clicks % 2);
        assert_eq!(b.game.runner.core, 0);
        assert_eq!(installed(&b, filter), clicks == 2);
        assert_eq!(has(&b.game.runner.discard, filter), clicks < 2);
    }
}

#[test]
fn mwanza_batches_all_six_accesses_into_one_nasx_payout() {
    ruling!(mwanza_city_grid);
    let mut b = board(Runner);
    let grid = live(&mut b, "mwanza_city_grid", "rd");
    let ad = live(&mut b, "product_placement", "rd");
    let reserve = live(&mut b, "nasx", "new");
    act(&mut b, Runner);
    b.run("rd");
    let mut gains = 0;
    resolve(&mut b, |b, a| {
        if b.game.prompt.is_some_and(|p| p.source == reserve) {
            gains += 1;
            return Some(0);
        }
        a.iter()
            .position(|r| r["access"] == "trash")
            .or_else(|| card(b, a, grid))
            .or_else(|| card(b, a, ad))
    });
    assert!(has(&b.game.corp.discard, grid) && has(&b.game.corp.discard, ad));
    assert_eq!(b.accesses.len(), 6);
    assert_eq!(b.game.corp.credits, 44);
    assert_eq!(gains, 2);
}

#[test]
fn giordano_ends_the_successful_run_before_breaching() {
    ruling!(giordano_memorial_field);
    let mut b = board(Runner);
    live(&mut b, "giordano_memorial_field", "rd");
    scored(&mut b, Runner, "hostile_takeover");
    let prize = top(&mut b, "project_atlas");
    b.game.runner.credits = 0;
    attack(&mut b, "rd");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
    assert!(has(&b.game.corp.deck, prize));
    assert!(b.accesses.is_empty());
}

fn host_ice(b: &mut Board, center: Uid) -> Uid {
    let destination = format!("host/{}", b.game.uid(center));
    install(b, "eli_1_0", &destination)
}

#[test]
fn daruma_preserves_host_and_counters_in_play_and_clears_them_on_return_to_hq() {
    ruling!(daruma_hosted_cards);
    for from_hand in [false, true] {
        let mut b = board(Runner);
        let daruma = live(&mut b, "daruma", if from_hand { "rd" } else { "new" });
        let destination = site(&b, daruma);
        let center = live(&mut b, "awakening_center", &destination);
        edit(&mut b, center).power = 2;
        let cargo = host_ice(&mut b, center);
        let next = if from_hand {
            hand(&mut b, "red_herrings")
        } else {
            install(&mut b, "red_herrings", "hq")
        };
        attack(&mut b, &destination);
        resolve(&mut b, |b, a| {
            card(b, a, center)
                .or_else(|| card(b, a, next))
                .or_else(|| pick(b, Action::Answer(true)))
        });
        assert_eq!(has(&b.game.corp.hand, center), from_hand);
        assert_eq!(piece(&b, center).power, if from_hand { 0 } else { 2 });
        assert_eq!(has(&b.game.corp.discard, cargo), from_hand);
        if !from_hand {
            assert!(installed(&b, cargo));
            assert_eq!(piece(&b, cargo).host, Some(center));
            assert_eq!(site(&b, center), "hq");
            for board in [&b, &b.reopen()] {
                let g = &board.game;
                assert_eq!(g.installed_site(cargo).unwrap().id, "hq");
                assert!(
                    g.server("hq")
                        .unwrap()
                        .installations()
                        .any(|p| p.uid == cargo)
                );
                assert!(
                    !g.server(&destination)
                        .unwrap()
                        .installations()
                        .any(|p| p.uid == cargo)
                );
                for side in [Runner, Corp] {
                    let view = crate::view::view(g, side, &[]);
                    let hq = view["servers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|s| s["id"] == "hq")
                        .unwrap();
                    let child = &hq["root"][0]["hosted"][0];
                    assert_eq!(child["hostedState"], "installed");
                    assert_eq!(child.get("id").is_some(), side == Corp);
                }
            }
        }
        assert_eq!(site(&b, next), destination);
    }
}

#[test]
fn daruma_preserves_one_asset_or_agenda_and_one_region_per_server() {
    ruling!(daruma_conflicts);
    let mut b = board(Runner);
    let daruma = live(&mut b, "daruma", "new");
    let destination = site(&b, daruma);
    let old = live(&mut b, "red_herrings", &destination);
    live(&mut b, "sansan_city_grid", &destination);
    live(&mut b, "pad_campaign", &destination);
    let forbidden =
        ["crisium_grid", "hostile_takeover", "adonis_campaign"].map(|name| hand(&mut b, name));
    let next = hand(&mut b, "awakening_center");
    attack(&mut b, &destination);
    resolve(&mut b, |b, a| {
        assert!(forbidden.iter().all(|&u| card(b, a, u).is_none()));
        card(b, a, old)
            .or_else(|| card(b, a, next))
            .or_else(|| pick(b, Action::Answer(true)))
    });
    assert_eq!(site(&b, next), destination);
}

#[test]
fn cyberdex_cannot_interrupt_the_fermenter_payout() {
    ruling!(cyberdex_virus_suite);
    let mut b = board(Runner);
    let suite = live(&mut b, "cyberdex_virus_suite", "new");
    let fermenter = install(&mut b, "fermenter", "");
    edit(&mut b, fermenter).virus = 3;
    act(&mut b, Runner);
    roots::activate(&mut b, fermenter);
    assert_eq!(b.game.runner.credits, 36);
    roots::activate(&mut b, suite);
    assert_eq!(b.game.runner.credits, 36);
}

#[test]
fn tenma_offers_only_pairs_that_fit_both_locations() {
    for hosted_first in [true, false] {
        let mut b = board(Corp);
        let tenma = live(&mut b, "tenma_line", "new");
        let center = live(&mut b, "awakening_center", "rd");
        let hosted = host_ice(&mut b, center);
        let outside = install(&mut b, "viktor_1_0", "hq");
        act(&mut b, Corp);
        let swap = Action::Ability {
            uid: tenma,
            index: 0,
        };
        // The Corp can verify a facedown bioroid. The Runner cannot.
        assert!(b.game.actions().contains(&swap));
        assert!(
            !b.game
                .ice_swap_choices(Runner, Some(hosted))
                .any(|p| p == outside)
        );
        edit(&mut b, outside).rezzed = true;
        edit(&mut b, outside).id = id("ice_wall").unwrap();
        assert!(!b.game.actions().contains(&swap));
        edit(&mut b, outside).id = id("viktor_1_0").unwrap();
        edit(&mut b, outside).rezzed = hosted_first;
        assert!(b.game.actions().contains(&swap));
        // With a second compatible destination the second pick must
        // remain a decision. A sole mandatory partner resolves immediately.
        let alternate = hosted_first.then(|| live(&mut b, "eli_1_0", "archives"));
        act(&mut b, Corp);
        let before = b.game.corp.clicks;
        ability(&mut b, tenma, 0);
        let [first, second] = if hosted_first {
            [hosted, outside]
        } else {
            [outside, hosted]
        };
        assert!(b.game.actions().contains(&Action::Select(first)));
        assert!(b.game.actions().contains(&Action::Select(second)));
        explicit(&mut b, Action::Select(first));
        if let Some(alternate) = alternate {
            assert!(b.game.actions().contains(&Action::Select(second)));
            assert!(b.game.actions().contains(&Action::Select(alternate)));
            explicit(&mut b, Action::Select(second));
        }
        let b = b.reopen();
        assert_eq!(b.game.corp.clicks, before - 1);
        assert_eq!(b.game.server("hq").unwrap().ice[0].uid, hosted);
        assert_eq!(piece(&b, hosted).host, None);
        assert_eq!(piece(&b, outside).host, Some(center));
    }
}

#[test]
fn tao_can_only_swap_a_visible_bioroid_onto_awakening_center() {
    ruling!(awakening_center_visible_swap);
    let mut b = board(Corp);
    identity(&mut b, "tao_salonga_telepresence_magician");
    let center = live(&mut b, "awakening_center", "rd");
    let outside = live(&mut b, "viktor_1_0", "hq");
    let hidden = install(&mut b, "eli_1_0", "archives");
    live(&mut b, "ice_wall", "hq");
    let host = host_ice(&mut b, center);
    edit(&mut b, hidden).runner_seen = true;
    act(&mut b, Corp);
    score(&mut b, "hostile_takeover");
    resolve(&mut b, |b, a| {
        if let Some(i) = card(b, a, host) {
            return Some(i);
        }
        if let Some(i) = card(b, a, outside) {
            assert_eq!(a.iter().filter(|r| r.get("card").is_some()).count(), 1);
            return Some(i);
        }
        pick(b, Action::Answer(true))
    });
    assert_eq!(piece(&b, outside).host, Some(center));
    assert!(piece(&b, outside).rezzed);
    act(&mut b, Runner);
    b.run("rd");
    resolve(&mut b, |b, a| {
        // The Center cannot force an encounter with an already rezzed
        // bioroid. The Runner can still access it during the breach.
        if let Some(index) = card(b, a, outside) {
            assert_eq!(a[index]["pickPurpose"], "access");
            return Some(index);
        }
        if let Some(r) = b.game.run.as_ref() {
            assert_ne!(r.ice, Some(outside));
        }
        None
    });
}

#[test]
fn center_only_forces_its_own_rez_and_tyr_cannot_protect_hosted_ice() {
    ruling!(awakening_center_oversight);
    let mut b = board(Corp);
    let center = live(&mut b, "awakening_center", "rd");
    let tyr = live(&mut b, "tyrs_hand", "rd");
    let [oversight, own, other] = std::array::from_fn(|_| host_ice(&mut b, center));
    act(&mut b, Corp);
    play(&mut b, "oversight_ai");
    resolve(&mut b, |b, a| card(b, a, oversight));
    assert!(piece(&b, oversight).rezzed);
    act(&mut b, Runner);
    b.hold(Runner, "encounter-ice");
    b.run("rd");
    roots::question(&mut b, center);
    assert!(card(&b, &b.offers(), oversight).is_none());
    select(&mut b, own);
    roots::through(&mut b, |b| {
        b.game.side == Runner && b.game.window() == Some("encounter-ice")
    });
    assert!(piece(&b, own).rezzed);
    assert!(!piece(&b, other).rezzed);
    let encounter = b.game.run.as_ref().unwrap();
    assert!(encounter.forced_encounter());
    assert_eq!(encounter.ice, Some(own));
    explicit(&mut b, Action::Encounter(run::Choice::ClickBreak(1)));
    explicit(&mut b, Action::Encounter(run::Choice::Sub(0)));
    assert!(!b.game.prompt.is_some_and(|p| p.source == tyr));
    assert!(b.game.run.as_ref().unwrap().subs[0].broken);
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.corp.discard, own));
    assert!(installed(&b, oversight));
    assert!(installed(&b, other));
}

#[test]
fn self_destruct_counts_ice_but_excludes_its_own_cost() {
    ruling!(self_destruct);
    let mut b = board(Runner);
    let grid = live(&mut b, "self_destruct", "new");
    let destination = site(&b, grid);
    let wall = install(&mut b, "ice_wall", &destination);
    let center = live(&mut b, "awakening_center", &destination);
    let child = host_ice(&mut b, center);
    grip(&mut b, 1);
    b.hold(Corp, "initiation");
    attack(&mut b, &destination);
    let handle = b.game.uid(grid);
    roots::during(&mut b, |a| a["kind"] == "ability" && a["card"] == handle);
    let mut base = None;
    resolve(&mut b, |b, _| {
        if let Some(crate::Effect::Trace(q)) = b.game.prompt.map(|p| p.effect) {
            base = Some(q.base);
        }
        None
    });
    assert!(has(&b.game.corp.discard, wall));
    assert!(has(&b.game.corp.discard, child));
    // The Center and its hosted ice are both in the root. The wall
    // protects the server. The source already left to pay the cost.
    assert!(has(&b.game.corp.discard, center));
    assert_eq!(base, Some(3));
}

#[test]
fn active_player_gets_the_first_net_damage_interrupt_and_tori_cannot_repeat() {
    ruling!(tori_hanzo);
    for side in [Runner, Corp] {
        let mut b = board(side);
        let tori = live(&mut b, "tori_hanzo", "rd");
        let shield = install(&mut b, "net_shield", "");
        grip(&mut b, 4);
        start_run(&mut b, "rd");
        b.game.active = side;
        for n in 0..2 {
            b.game.damage_from(tori, 1, DamageType::Net).unwrap();
            b.game.settle().unwrap();
            for _ in 0..10 {
                let menu = b.game.actions();
                if menu.contains(&Action::Continue) {
                    break;
                }
                assert!(!(n > 0 && b.game.prompt.is_some_and(|p| p.source == tori)));
                let answer = pick(&b, Action::Answer(true))
                    .or_else(|| card(&b, &b.offers(), shield))
                    .or_else(|| pick(&b, Action::Prevent(1)))
                    .unwrap();
                explicit(&mut b, menu[answer].clone());
            }
            assert_eq!(b.game.runner.core, u8::from(side == Corp));
            if n == 0 {
                assert_eq!(b.game.runner.hand.len(), if side == Corp { 3 } else { 4 });
            }
        }
    }
}

#[test]
fn sansan_makes_ingatan_third_advancement_excess() {
    ruling!(sansan_city_grid);
    let mut b = board(Corp);
    let grid = live(&mut b, "sansan_city_grid", "new");
    let destination = site(&b, grid);
    let agenda = install(&mut b, "project_ingatan", &destination);
    let needed = b.game.requirement(piece(&b, agenda));
    assert_eq!(needed, 2);
    edit(&mut b, agenda).advancement = needed + 1;
    act(&mut b, Corp);
    exact(&mut b, Action::Score(agenda));
    resolve(&mut b, |_, _| None);
    assert_eq!(piece(&b, agenda).agenda, 1);
}

#[test]
fn caprice_checks_at_pass_even_without_ice_but_not_after_approach() {
    ruling!(caprice_nisei);
    for window in ["initiation", "approach-ice", "approach-server"] {
        let mut b = board(Runner);
        let caprice = install(&mut b, "caprice_nisei", "rd");
        if window != "initiation" {
            install(&mut b, "ice_wall", "rd");
        }
        let handle = b.game.uid(caprice);
        b.hold(Corp, window);
        attack(&mut b, "rd");
        let mut bids = 0;
        resolve(&mut b, |b, a| {
            if b.game
                .prompt
                .is_some_and(|p| matches!(p.effect, crate::Effect::Psi(_)))
            {
                bids += 1;
                return pick(b, Action::Bid(i16::from(b.game.side == Corp)));
            }
            if b.game.window() == Some(window) && b.game.side == Corp {
                return a
                    .iter()
                    .position(|r| r["kind"] == "rez" && r["card"] == handle);
            }
            None
        });
        assert!(piece(&b, caprice).rezzed, "{window}");
        assert_eq!(
            bids,
            if window == "approach-server" { 0 } else { 2 },
            "{window}"
        );
    }
}

#[test]
fn red_herrings_keeps_unpaid_rd_agendas_private_on_both_decline_and_inability() {
    ruling!(red_herrings);
    for credits in [0, 10] {
        let mut b = board(Runner);
        live(&mut b, "red_herrings", "rd");
        let agenda = top(&mut b, "hostile_takeover");
        b.game.runner.credits = credits;
        attack(&mut b, "rd");
        let mut seen = false;
        let observe = |b: &Board| {
            b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::Accessed{card,public:false,..} if card.uid==agenda))
        };
        resolve(&mut b, |b, _| {
            seen |= observe(b);
            pick(b, Action::Encounter(run::Choice::Leave))
        });
        assert!(seen || observe(&b));
        assert!(has(&b.game.corp.deck, agenda));
    }
}

#[test]
fn midori_swaps_after_snitch_and_amazon_rezzes_unless_the_runner_jacks_out() {
    ruling!(midori);
    for jack in [false, true] {
        let mut b = board(Runner);
        let midori = live(&mut b, "midori", "rd");
        for _ in 0..3 {
            install(&mut b, "ice_wall", "rd");
        }
        let amazon = live(&mut b, "amazon_industrial_zone", "rd");
        let snitch = install(&mut b, "snitch", "");
        let fresh = hand(&mut b, "enigma");
        attack(&mut b, "rd");
        let mut prompts = 0;
        resolve(&mut b, |b, a| {
            let source = b.game.prompt.map(|p| p.source);
            if source == Some(snitch) {
                prompts += 1;
                return pick(b, Action::Answer(prompts == 1 || jack));
            }
            if source == Some(midori) {
                return card(b, a, fresh);
            }
            if source == Some(amazon) {
                return pick(b, Action::Answer(true));
            }
            None
        });
        assert_eq!(prompts, 2);
        assert_eq!(has(&b.game.corp.hand, fresh), jack);
        assert_eq!(installed(&b, fresh), !jack);
        assert_eq!(b.game.corp.credits, 30);
        if !jack {
            assert!(piece(&b, fresh).rezzed);
        }
    }
}

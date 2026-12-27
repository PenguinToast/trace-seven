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
    ruling!(
        [112],
        "Manta checks credits before Laundry resolves and survives removal"
    );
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
    ruling!([119], "Stinson removes a resolved terminal before discard");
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
    ruling!(
        [135, 1090],
        "Virtual Tour only forces trash while installed, including with Ghost Runner credits"
    );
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
    b.game.pass_ice_reactions(ice).unwrap();
    b.game.settle().unwrap();
}

#[test]
fn mumbad_swap_and_twins_reencounter_keep_the_position_in_both_orders() {
    ruling!(
        [148],
        "Swapping passed ice keeps the position. The Twins can still encounter that ice from its new position"
    );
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
    ruling!(
        [155],
        "Disposable HQ in Archives lets the Corp choose bottom order"
    );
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
    ruling!(
        [195],
        "Navi Mumbai leaves bioroid click breaks and E3 conditional breaks available"
    );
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
    ruling!(
        [218],
        "Core damage leaves the other clearance pending. Jacking out after success gives no Masanori tag"
    );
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
    ruling!(
        [230],
        "Ben’s additional damage cost cannot be prevented by Deus X"
    );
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
    ruling!(
        [232],
        "Phillips pays per subroutine even when two break together"
    );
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
    ruling!(
        [240],
        "Warroid counts separate trash batches including its own, but not removal from game"
    );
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
    ruling!(
        [254],
        "Helheim can pay on a bare server and applies to later ice"
    );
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
    ruling!(
        [268, 272],
        "Troll triggers Fractal and Cyberdelia only if the encounter reaches its paid window"
    );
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
    ruling!(
        [275],
        "Calibration offers only installed targets and cannot be installed on HQ"
    );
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
    ruling!(
        [282, 974],
        "A single batch yields ordered Jinja installs that Daily Business Show can no longer bury"
    );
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
    ruling!(
        [282],
        "Hopper draws before the run position is set so Jinja installs outermost"
    );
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
    ruling!(
        [291],
        "Replicator explicitly allows jacking out even at the outermost ice"
    );
    let mut b = board(Runner);
    let ice = live(&mut b, "ice_wall", "rd");
    let grid = live(&mut b, "code_replicator", "rd");
    pass_ice(&mut b, ice);
    resolve(&mut b, |b, _| {
        pick(b, Action::Answer(true)).or_else(|| pick(b, Action::Encounter(run::Choice::JackOut)))
    });
    assert!(b.game.run.is_none());
    assert!(has(&b.game.corp.discard, grid));
    assert!(b.game.successful.is_empty());
}

#[test]
fn tempus_requires_preventable_core_damage_only_below_two_clicks() {
    ruling!(
        [300],
        "Tempus forces core damage below two clicks and permits prevention"
    );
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
    ruling!(
        [315],
        "Mwanza counts four R&D accesses and both trashed roots in a single NASX payout"
    );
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
    ruling!([345], "Giordano ends a successful run before breach");
    let mut b = board(Runner);
    live(&mut b, "giordano_memorial_field", "rd");
    scored(&mut b, Runner, "hostile_takeover");
    let prize = top(&mut b, "project_atlas");
    b.game.runner.credits = 0;
    attack(&mut b, "rd");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.successful.servers(), ["rd"]);
    assert!(has(&b.game.corp.deck, prize));
    assert!(b.accesses.is_empty());
}

fn host_ice(b: &mut Board, center: Uid) -> Uid {
    let destination = format!("host/{}", b.game.uid(center));
    install(b, "eli_1_0", &destination)
}

#[test]
fn daruma_preserves_host_and_counters_in_play_and_clears_them_on_return_to_hq() {
    ruling!(
        [350, 829],
        "Daruma preserves hosted cards and counters in play and trashes them on returning to HQ"
    );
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
        }
        assert_eq!(site(&b, next), destination);
    }
}

#[test]
fn daruma_preserves_one_asset_or_agenda_and_one_region_per_server() {
    ruling!([350], "Daruma cannot add a second asset, agenda or region");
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
    ruling!([462], "Cyberdex gets no priority inside Fermenter’s payout");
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
fn tao_can_only_swap_a_visible_bioroid_onto_awakening_center() {
    ruling!(
        [481, 1272],
        "Tāo swaps only a visible bioroid onto Awakening Center. Rezzed hosts cannot be chosen"
    );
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
        assert!(card(b, a, outside).is_none());
        if let Some(r) = b.game.run.as_ref() {
            assert!(r.deferred.is_empty());
        }
        None
    });
}

#[test]
fn center_only_forces_its_own_rez_and_tyr_cannot_protect_hosted_ice() {
    ruling!(
        [1272],
        "Oversight can rez hosted ice, but Center can only force its own rez. Tyr cannot protect hosted ice"
    );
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
    assert!(encounter.deferred.is_empty());
    explicit(&mut b, Action::Encounter(run::Choice::ClickBreak(1)));
    explicit(&mut b, Action::Encounter(run::Choice::Sub(0)));
    assert!(!b.game.prompt.is_some_and(|p| p.source == tyr));
    assert!(b.game.run.as_ref().unwrap().subs[0].broken);
}

#[test]
fn self_destruct_counts_ice_but_excludes_its_own_cost() {
    ruling!([1110], "Self-destruct counts the ice but not its own cost");
    let mut b = board(Runner);
    let grid = live(&mut b, "self_destruct", "new");
    let destination = site(&b, grid);
    let wall = install(&mut b, "ice_wall", &destination);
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
    assert_eq!(base, Some(1));
}

#[test]
fn active_player_gets_the_first_net_damage_interrupt_and_tori_cannot_repeat() {
    ruling!(
        [1120],
        "First net hit respects active player interrupt priority. Later hits cannot trigger Tori"
    );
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
    ruling!([1244], "SanSan makes a third advancement on Ingatan excess");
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
    ruling!(
        [1258],
        "Caprice checks at the pass, including after initiation with no ice"
    );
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
    ruling!(
        [1392],
        "Declining or failing Red Herrings does not reveal the R&D agenda to the Corp"
    );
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
    ruling!(
        [1405],
        "Midori swaps the outermost ice for free after Snitch and Amazon can rez it, unless Snitch ends the run"
    );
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

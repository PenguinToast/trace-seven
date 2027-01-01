//! Server-root run windows, interrupts and optional reactions from rootsRuns.test.ts.
use super::*;
use crate::{
    corp_extra::orders::Choice as Order,
    run::{self, Choice},
};

fn psi(b: &mut Board) {
    through(b, |b| b.game.actions().contains(&Action::Bid(1)));
    choose_action(b, Action::Bid(1));
    choose_action(b, Action::Bid(0));
}

fn fire(b: &mut Board, root: Uid, prompt: Uid, index: u16) {
    // Nanisivik and Marcus pick a physical ice first. The question addresses
    // that copy's rows, while the original upgrade owns the invocation.
    question(b, prompt);
    assert_eq!(
        b.game
            .queue
            .origin()
            .and_then(|o| o.cause.source())
            .map(|s| s.uid),
        Some(root)
    );
    choose_action(b, Action::CorpChoice(Order::Subroutine(index)));
}

#[test]
fn tolls_offer_payment_consequences_or_leaving_the_server() {
    for (print, cost) in [
        ("giordano_memorial_field", 2),
        ("k_p_lynn", 0),
        ("manegarm_skunkworks", 5),
        ("cayambe_grid", 2),
        ("black_level_clearance", 0),
        ("reboot_rasmin_bridger", 1),
    ] {
        for branch in ["pass", "end", "click"] {
            if branch == "click" && print != "manegarm_skunkworks" {
                continue;
            }
            let pass = branch == "pass";
            let mut b = table();
            let root = live(&mut b, print, "new");
            if print == "giordano_memorial_field" {
                let agenda = copy(&mut b, "hostile_takeover");
                b.game.add_to_score_area(agenda, Runner, false).unwrap();
            }
            let server = site(&b, root);
            let wall = install(&mut b, "ice_wall", &server);
            edit(&mut b, wall).advancement = 1;
            attack(&mut b, root);
            match print {
                "manegarm_skunkworks" | "cayambe_grid" | "reboot_rasmin_bridger" => {
                    let choice = if pass {
                        Choice::Pay(cost)
                    } else if branch == "click" {
                        Choice::Spend(2)
                    } else if print == "reboot_rasmin_bridger" {
                        Choice::Resolve(trace7_cards::ice::Penalty::EndRun)
                    } else {
                        Choice::EndRun
                    };
                    let decision = Action::Encounter(choice);
                    through(&mut b, |b| b.game.actions().contains(&decision));
                    assert_eq!(
                        run::early(&b.game).or_else(|| b.game.run.as_ref()?.focus),
                        Some(root),
                        "{print}"
                    );
                    choose_action(&mut b, decision);
                }
                _ => answer(&mut b, root, pass),
            }
            if branch != "end" {
                // The UI derives its access line from the public event. Check
                // both its physical source and title before leaving the card.
                through(&mut b, |b| {
                    b.game.activity().events.iter().any(|e| {
                        matches!(
                            &e.fact,
                            crate::Occurrence::Accessed { card, from, public: true, .. }
                                if card.uid == root && card.print.name() == print && from == &server
                        )
                    })
                });
            }
            finish(&mut b);
            let r = &b.game.runner;
            assert_eq!(r.credits, if pass { 5 - cost } else { 5 }, "{print}");
            assert_eq!(r.tags, u16::from(print == "k_p_lynn" && pass));
            assert_eq!(r.core, u8::from(print == "black_level_clearance" && pass));
            assert_eq!(r.clicks, if branch == "click" { 1 } else { 3 });
            assert_eq!(
                b.accesses.contains(&server),
                branch != "end",
                "{print} {branch}"
            );
            if print == "black_level_clearance" && !pass {
                assert!(has(&b.game.corp.discard, root));
                assert_eq!((b.game.corp.credits, b.game.corp.hand.len()), (10, 6));
            }
        }
    }
}

#[test]
fn anoetic_void_charges_once_and_trashes_exactly_the_two_chosen_cards() {
    for fire in [true, false] {
        let mut b = table();
        let root = live(&mut b, "anoetic_void", "new");
        let cost = [b.game.corp.hand[0].uid, b.game.corp.hand[1].uid];
        attack(&mut b, root);
        answer(&mut b, root, fire);
        let balance = if fire { 3 } else { 5 };
        assert_eq!(b.game.corp.credits, balance);
        if fire {
            for uid in cost {
                select(&mut b, root, uid);
            }
        }
        finish(&mut b);
        assert_eq!(b.game.corp.credits, balance);
        for uid in cost {
            assert_eq!(has(&b.game.corp.discard, uid), fire);
        }
        assert_eq!(b.game.this_turn.successful.is_empty(), fire);
    }
}

#[test]
fn repeated_or_swapped_encounters_preserve_the_original_ice_and_its_copy() {
    for print in [
        "ganked",
        "the_twins",
        "code_replicator",
        "letheia_nisei",
        "midori",
        "mitra_aman",
    ] {
        let retreat = matches!(print, "code_replicator" | "letheia_nisei" | "midori");
        let results: &[_] = if retreat {
            &["skip", "use", "jack"]
        } else if print == "mitra_aman" {
            &["skip", "use", "credits"]
        } else {
            &["skip", "use"]
        };
        for &result in results {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let server = site(&b, root);
            let ice = live(&mut b, "tithe", &server);
            let copy = hand(&mut b, "tithe");
            attack(&mut b, root);
            if print == "letheia_nisei" {
                psi(&mut b);
            }
            if matches!(print, "mitra_aman" | "letheia_nisei" | "code_replicator") {
                answer(&mut b, root, result != "skip");
            }
            if matches!(print, "ganked" | "the_twins" | "midori")
                || print == "mitra_aman" && result != "skip"
            {
                if matches!(result, "skip" | "credits") {
                    decline(&mut b, root);
                } else {
                    select(&mut b, root, if print == "ganked" { ice } else { copy });
                }
            }
            if retreat && result != "skip" {
                answer(&mut b, root, result == "jack");
            }
            finish(&mut b);
            if print == "midori" {
                assert_eq!(b.game.this_turn.successful.is_empty(), result == "jack");
            }
            let swap = matches!(print, "midori" | "mitra_aman") && matches!(result, "use" | "jack");
            assert_eq!(has(&b.game.corp.hand, ice), swap, "{print} {result}");
            assert_eq!(installed(&b, ice), !swap);
            let grip = if swap {
                5
            } else if result == "use" {
                3
            } else {
                4
            };
            assert_eq!(b.game.runner.hand.len(), grip, "{print} {result}");
            assert_eq!(
                has(&b.game.corp.discard, copy),
                result == "use" && print == "the_twins"
            );
            assert_eq!(
                has(&b.game.corp.discard, root),
                !matches!(print, "midori" | "the_twins") && result != "skip"
            );
        }
    }
}

#[test]
fn printed_subroutine_choices_apply_only_the_selected_instruction() {
    for print in ["nanisivik_grid", "zato_city_grid"] {
        let zato = print == "zato_city_grid";
        for sub in [None, Some(0), Some(1)] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let site = site(&b, root);
            let ice = if zato {
                live(&mut b, "tithe", &site)
            } else {
                archived(&mut b, "tithe")
            };
            if !zato {
                edit(&mut b, ice).faceup = false;
            }
            attack(&mut b, root);
            if !zato {
                if sub.is_some() {
                    select(&mut b, root, ice);
                } else {
                    decline(&mut b, root);
                }
            }
            if zato || sub.is_some() {
                fire(
                    &mut b,
                    root,
                    if zato { root } else { ice },
                    sub.unwrap_or(0),
                );
            }
            if zato {
                answer(&mut b, root, sub.is_some());
            }
            finish(&mut b);
            let both = zato && sub.is_none();
            assert_eq!(b.game.corp.credits, 5 + i16::from(sub == Some(1) || both));
            assert_eq!(
                b.game.runner.hand.len(),
                5 - usize::from(sub == Some(0) || both)
            );
            if zato {
                assert_eq!(has(&b.game.corp.discard, ice), sub.is_some());
            } else {
                assert_eq!(piece(&b, ice).faceup, sub.is_some());
            }
        }
    }
}

#[test]
fn daruma_exchanges_the_named_cards_and_allows_a_jack_out() {
    for result in ["skip", "continue", "jack"] {
        let mut b = table();
        let root = live(&mut b, "daruma", "new");
        let server = site(&b, root);
        let old = install(&mut b, "pad_campaign", &server);
        let replacement = hand(&mut b, "hostile_takeover");
        install(&mut b, "defense_construct", &server);
        attack(&mut b, root);
        let swap = result != "skip";
        answer(&mut b, root, swap);
        if swap {
            select(&mut b, root, old);
            select(&mut b, root, replacement);
            answer(&mut b, root, result == "jack");
        }
        assert_eq!(installed(&b, old), !swap);
        assert_eq!(has(&b.game.corp.hand, old), swap);
        assert_eq!(installed(&b, replacement), swap);
        assert_eq!(has(&b.game.corp.hand, replacement), !swap);
        assert_eq!(b.game.run.is_some(), result != "jack");
        if !swap {
            through(&mut b, |b| {
                b.game.run.as_ref().is_some_and(|r| r.successful)
            });
            assert!(b.game.run.as_ref().unwrap().successful);
        }
    }
}

#[test]
fn nihongai_skips_looks_or_swaps_the_exact_rd_and_hq_cards() {
    for result in ["skip", "look", "swap"] {
        let mut b = table();
        let root = live(&mut b, "nihongai_grid", "new");
        let rd = b.game.corp.deck[2].uid;
        let hq = b.game.corp.hand[0].uid;
        attack(&mut b, root);
        answer(&mut b, root, result != "skip");
        if result == "look" {
            decline(&mut b, root);
        }
        if result == "swap" {
            select(&mut b, root, rd);
            select(&mut b, root, hq);
        }
        finish(&mut b);
        assert_eq!(
            b.game.corp.deck[2].uid,
            if result == "swap" { hq } else { rd }
        );
        assert!(has(
            &b.game.corp.hand,
            if result == "swap" { rd } else { hq }
        ));
    }
}

#[test]
fn sisters_can_hide_an_unrezzed_agenda_before_breach() {
    for hide in [true, false] {
        let mut b = table();
        let root = live(&mut b, "reboot_the_sisters", "new");
        let server = site(&b, root);
        let card = install(&mut b, "project_atlas", &server);
        attack(&mut b, root);
        if hide {
            select(&mut b, root, card);
        } else {
            decline(&mut b, root);
        }
        assert_eq!(b.game.corp.deck[0].uid == card, hide);
        assert_eq!(has(&b.game.corp.deck, card), hide);
        assert_eq!(installed(&b, card), !hide);
    }
}

#[test]
fn rezzing_ice_can_transfer_advancement_or_derez_the_selected_remote_ice() {
    for print in ["anson_rose", "brasilia_government_grid"] {
        for yes in [true, false] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            edit(&mut b, root).advancement = 2;
            let far = live(&mut b, "tithe", "hq");
            // The fixture rezzes Tithe before the run. Leave both counters
            // on Anson for the actual approach.
            if print == "anson_rose" {
                amount(&mut b, root, 0);
            }
            let server = site(&b, root);
            let ice = install(&mut b, "ice_wall", &server);
            attack(&mut b, root);
            let handle = b.game.uid(ice);
            during(&mut b, |a| a["kind"] == "rez" && a["card"] == handle);
            let anson = print == "anson_rose";
            if anson {
                amount(&mut b, root, 2 * i16::from(yes));
            } else if yes {
                select(&mut b, root, far);
            } else {
                decline(&mut b, root);
            }
            assert_eq!(
                run::strength(&b.game, ice),
                Some(if !yes {
                    1
                } else if anson {
                    3
                } else {
                    4
                })
            );
            assert_eq!(piece(&b, far).rezzed, !yes || anson);
        }
    }
}

#[test]
fn declining_awakening_center_leaves_the_bioroid_hosted_and_unrezzed() {
    let mut b = table();
    let root = live(&mut b, "awakening_center", "new");
    let host = format!("host/{}", b.game.uid(root));
    let ice = install(&mut b, "viktor_1_0", &host);
    attack(&mut b, root);
    decline(&mut b, root);
    let pick = |uid| Action::Encounter(crate::run::Choice::Root(uid));
    through(&mut b, |b| b.game.actions().contains(&pick(root)));
    assert_eq!(b.game.side, Runner);
    assert!(b.game.actions().contains(&pick(ice)));
    choose_action(&mut b, pick(ice));
    finish(&mut b);
    let server = site(&b, root);
    assert_eq!(b.accesses, [server.clone(), server]);
    assert_eq!(piece(&b, ice).host, Some(root));
    assert!(!piece(&b, ice).rezzed);
    assert!(!b.game.this_turn.successful.is_empty());
}

#[test]
fn mumbad_swaps_the_just_passed_ice_with_the_selected_inner_copy() {
    for swap in [true, false] {
        let mut b = table();
        let root = live(&mut b, "mumbad_city_grid", "new");
        let server = site(&b, root);
        let inner = live(&mut b, "tithe", &server);
        let outer = live(&mut b, "tithe", &server);
        attack(&mut b, root);
        if swap {
            select(&mut b, root, inner);
        } else {
            decline(&mut b, root);
        }
        assert_eq!(
            b.game.server(&server).unwrap().ice[0].uid,
            if swap { outer } else { inner }
        );
    }
}

#[test]
fn declining_end_turn_benefits_preserves_hq_and_the_new_location() {
    for print in ["mercia_b4ll4rd", "isaac_liberdade"] {
        let mut b = table();
        let root = live(&mut b, print, "hq");
        let ice = install(&mut b, "ice_wall", "rd");
        let c = &mut b.game.corp;
        while c.hand.len() > 3 {
            c.discard.push(c.hand.remove(0));
        }
        let spare = hand(&mut b, "ice_wall");
        start(&mut b);
        for _ in 0..3 {
            b.kind("credit");
        }
        b.kind("end-turn");
        let moves = print == "isaac_liberdade";
        if moves {
            b.choose(|a| a["server"] == "rd" || a["mode"] == "rd");
        }
        decline(&mut b, root);
        through(&mut b, |b| b.game.active == Runner);
        assert_eq!(b.game.active, Runner);
        assert_eq!(b.game.corp.hand.len(), 5);
        assert!(has(&b.game.corp.hand, spare));
        assert_eq!(site(&b, root), if moves { "rd" } else { "hq" });
        assert_eq!(piece(&b, ice).advancement, 0);
    }
}

#[test]
fn port_anson_grid_trashes_the_selected_program_before_jack_out() {
    let mut b = table();
    let root = live(&mut b, "port_anson_grid", "new");
    let keep = install(&mut b, "cleaver", "");
    let lost = install(&mut b, "cleaver", "");
    attack(&mut b, root);
    during(&mut b, |a| a["kind"] == "jack-out");
    select(&mut b, root, lost);
    finish(&mut b);
    assert!(installed(&b, keep));
    assert!(has(&b.game.runner.discard, lost));
}

#[test]
fn paid_run_abilities_use_the_selected_copy_at_the_approach_stop() {
    for print in [
        "keegan_lane",
        "defense_construct",
        "helheim_servers",
        "perfect_recall",
    ] {
        for card in ["pad_campaign", "project_atlas"] {
            if card == "project_atlas" && print != "perfect_recall" {
                continue;
            }
            let mut b = table();
            let root = live(&mut b, print, "archives");
            let pick = hand(&mut b, card);
            let old = archived(&mut b, "ice_wall");
            let spare = archived(&mut b, "palisade");
            for uid in [old, spare] {
                edit(&mut b, uid).faceup = false;
            }
            edit(&mut b, root).advancement = 1;
            let ice = live(&mut b, "tithe", "archives");
            live(&mut b, "tithe", "archives");
            let rig = install(&mut b, "cleaver", "");
            install(&mut b, "leech", "");
            b.game.runner.tags = 1;
            b.hold(Corp, "approach-ice");
            attack(&mut b, root);
            let handle = b.game.uid(root);
            during(&mut b, |a| a["kind"] == "ability" && a["card"] == handle);
            let strength = run::strength(&b.game, ice).unwrap();
            let selected = match print {
                "keegan_lane" => rig,
                "defense_construct" => old,
                _ => pick,
            };
            select(&mut b, root, selected);
            match print {
                "keegan_lane" => {
                    assert!(has(&b.game.runner.discard, rig));
                    assert!(has(&b.game.corp.discard, root));
                    assert_eq!(b.game.runner.tags, 0);
                }
                "defense_construct" => assert!(has(&b.game.corp.hand, old)),
                "perfect_recall" => assert!(
                    b.game
                        .run
                        .as_ref()
                        .unwrap()
                        .run_effects()
                        .protected_prints
                        .contains(&(id(card).unwrap(), crate::Source::from(piece(&b, root))))
                ),
                _ => {
                    assert!(has(&b.game.corp.discard, pick));
                    assert_eq!(run::strength(&b.game, ice), Some(strength + 2));
                }
            }
        }
    }
}

#[test]
fn tyrs_hand_can_stay_unrezzed_allow_or_protect_either_paid_row() {
    for result in ["skip", "allow", "block", "first"] {
        let mut b = table();
        let root = install(&mut b, "tyrs_hand", "new");
        let server = site(&b, root);
        live(&mut b, "viktor_1_0", &server);
        attack(&mut b, root);
        let action = Action::Encounter(Choice::ClickBreak(1));
        through(&mut b, |b| b.game.actions().contains(&action));
        choose_action(&mut b, action);
        let index = usize::from(result != "first");
        let block = matches!(result, "first" | "block");
        b.choose(|a| a["subIndex"] == index);
        answer(&mut b, root, result != "skip");
        assert_eq!(piece(&b, root).rezzed, result != "skip");
        if block {
            question(&mut b, root);
            b.choose(|a| a["protectSub"] == index);
        } else if result == "allow" {
            answer(&mut b, root, false);
        }
        assert_eq!(b.game.runner.clicks, 2);
        assert_eq!(b.game.run.as_ref().unwrap().subs[index].broken, !block);
        assert_eq!(has(&b.game.corp.discard, root), block);
    }
}

#[test]
fn will_o_the_wisp_bottoms_only_the_chosen_used_breaker() {
    for spend in [true, false] {
        let mut b = with_corp_card("will_o_the_wisp");
        let root = live(&mut b, "will_o_the_wisp", "new");
        let pair = ["corroder", "cleaver"].map(|print| install(&mut b, print, ""));
        let server = site(&b, root);
        for _ in 0..2 {
            live(&mut b, "ice_wall", &server);
        }
        attack(&mut b, root);
        for uid in pair {
            let handle = b.game.uid(uid);
            during(&mut b, |a| {
                a["breakQuote"].is_object() && a["card"] == handle
            });
        }
        answer(&mut b, root, spend);
        assert_eq!(has(&b.game.corp.discard, root), spend);
        if spend {
            select(&mut b, root, pair[0]);
        }
        finish(&mut b);
        assert_eq!(b.game.runner.deck.last().unwrap().uid == pair[0], spend);
        assert!(installed(&b, pair[1]));
        assert_eq!(has(&b.game.corp.discard, root), spend);
    }
}

#[test]
fn marcus_batty_uses_the_selected_ice_instruction_after_trashing_the_source() {
    for index in [0, 1] {
        let mut b = table();
        let root = live(&mut b, "marcus_batty", "archives");
        let ice = live(&mut b, "tithe", "archives");
        live(&mut b, "ice_wall", "archives");
        b.hold(Corp, "approach-ice");
        attack(&mut b, root);
        let handle = b.game.uid(root);
        during(&mut b, |a| a["kind"] == "ability" && a["card"] == handle);
        psi(&mut b);
        select(&mut b, root, ice);
        let credits = b.game.corp.credits;
        fire(&mut b, root, ice, index);
        assert!(has(&b.game.corp.discard, root));
        assert!(installed(&b, ice));
        assert_eq!(
            (b.game.runner.hand.len(), b.game.corp.credits),
            (4 + usize::from(index), credits + index as i16)
        );
    }
}

#[test]
fn an_empty_asset_search_shuffles_and_returns_to_corp_approach_priority() {
    let mut b = table();
    let camp = live(&mut b, "executive_boot_camp", "new");
    let rashida = install(&mut b, "rashida_jaheem", "new");
    live(&mut b, "ice_wall", "hq");
    b.hold(Corp, "approach-ice");
    runner(&mut b);
    b.run("hq");
    through(&mut b, |b| {
        b.game.side == Corp && b.game.window() == Some("approach-ice")
    });
    for p in &mut b.game.corp.deck {
        p.id = id("hedge_fund").unwrap();
    }
    let before = b.game.corp.credits;
    explicit(
        &mut b,
        Action::Ability {
            uid: camp,
            index: 0,
        },
    );
    assert_eq!(b.game.corp.credits, before - 1);
    assert!(has(&b.game.corp.discard, camp));
    let events = &b.game.activity().events;
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e.fact, crate::Occurrence::Shuffled { side: Corp, .. }))
            .count(),
        1
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Reveal { .. }))
    );
    assert_eq!((b.game.side, b.game.window()), (Corp, Some("approach-ice")));
    explicit(
        &mut b,
        Action::Rez {
            uid: rashida,
            cost: 0,
        },
    );
    assert!(piece(&b, rashida).rezzed);
}

#[test]
fn an_external_redirect_finishes_the_paid_window_before_the_new_approach() {
    for window in ["approach-ice", "encounter-ice"] {
        let mut b = table();
        let root = live(&mut b, "marcus_batty", "rd");
        let inner = live(&mut b, "susanoo_no_mikoto", "rd");
        let outer = live(&mut b, "eli_1_0", "rd");
        let destination = live(&mut b, "ice_wall", "archives");
        b.hold(Corp, window);
        attack(&mut b, root);
        through(&mut b, |b| {
            b.game.side == Corp && b.game.window() == Some(window)
        });
        assert_eq!(b.game.run.as_ref().unwrap().ice, Some(outer));
        activate(&mut b, root);
        psi(&mut b);
        select(&mut b, root, inner);
        explicit(&mut b, Action::CorpChoice(Order::Subroutine(0)));
        for side in [Corp, Runner] {
            assert_eq!((b.game.side, b.game.window()), (side, Some(window)));
            let menu = b.game.actions();
            let seen = b.game.observe(side, &menu).unwrap().run.unwrap();
            assert_eq!((seen.server.as_str(), seen.phase), ("archives", "movement"));
            assert!(
                !menu
                    .iter()
                    .any(|a| matches!(a, Action::Encounter(Choice::ClickBreak(_))))
            );
            explicit(&mut b, Action::Continue);
        }
        assert_eq!(b.game.window(), Some("approach-ice"));
        assert_eq!(b.game.run.as_ref().unwrap().ice, Some(destination));
    }
}

#[test]
fn an_external_trace_preserves_the_run_window_and_the_actual_approached_ice() {
    for window in ["initiation", "approach-ice"] {
        let mut b = table();
        let root = live(&mut b, "marcus_batty", "archives");
        let inner = live(&mut b, "news_hound", "archives");
        let outer = live(&mut b, "ice_wall", "archives");
        b.hold(Corp, window);
        attack(&mut b, root);
        let handle = b.game.uid(root);
        through(&mut b, |b| {
            b.game.side == Corp && b.game.window() == Some(window)
        });
        b.choose(|a| a["kind"] == "ability" && a["card"] == handle);
        psi(&mut b);
        select(&mut b, root, inner);
        fire(&mut b, root, inner, 0);
        for side in [Corp, Runner] {
            let mut resumed = b.reopen();
            let g = &resumed.game;
            assert_eq!(g.side, side);
            let menu = g.actions();
            let seen = g.observe(side, &menu).unwrap().run.unwrap();
            assert_eq!(seen.phase, window);
            assert_eq!(seen.position, 2);
            let approached = (window == "approach-ice").then(|| g.uid(outer));
            assert_eq!(seen.ice.map(|ice| ice.uid), approached);
            for viewer in [Corp, Runner] {
                let view = crate::view::view(g, viewer, &menu);
                assert_eq!(view["run"]["phase"], window);
                assert_eq!(view["run"]["ice"].as_str(), approached.as_deref());
            }
            choose_action(&mut resumed, Action::Bid(0));
            b = resumed;
        }
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(b.game.window(), Some(window));
    }
}

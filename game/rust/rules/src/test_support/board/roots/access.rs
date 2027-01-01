use super::*;

mod hosted;

#[test]
fn springing_an_ambush_pays_its_price_and_declining_leaves_it_installed() {
    for (print, cost, tags, damage, core) in [
        ("behold", 4, 2, 0, 0),
        ("byte", 4, 1, 3, 0),
        ("snare", 4, 1, 3, 0),
        ("prisec", 2, 1, 1, 0),
        ("ghost_branch", 0, 2, 0, 0),
        ("project_junebug", 1, 0, 4, 0),
        ("cerebral_overwriter", 3, 0, 2, 2),
        ("edge_of_world", 3, 0, 1, 1),
        ("angelique_garza_correa", 2, 0, 2, 0),
    ] {
        for fire in [true, false] {
            let mut b = table();
            let root = if print == "angelique_garza_correa" {
                live(&mut b, print, "new")
            } else {
                install(&mut b, print, "new")
            };
            if matches!(
                print,
                "ghost_branch" | "project_junebug" | "cerebral_overwriter"
            ) {
                edit(&mut b, root).advancement = 2;
            }
            if print == "edge_of_world" {
                let server = site(&b, root);
                install(&mut b, "palisade", &server);
            }
            attack(&mut b, root);
            let before = b.game.corp.credits;
            answer(&mut b, root, fire);
            finish(&mut b);
            assert_eq!(
                b.game.corp.credits,
                before - if fire { cost } else { 0 },
                "{print}"
            );
            let r = &b.game.runner;
            assert_eq!(
                (r.tags, r.core, r.hand.len()),
                if fire {
                    (tags, core, 5 - damage)
                } else {
                    (0, 0, 5)
                },
                "{print}"
            );
            assert!(installed(&b, root), "{print}");
        }
    }
}

#[test]
fn rig_ambushes_pay_once_and_move_only_the_selected_copy() {
    for (print, target, cost) in [
        ("aggressive_secretary", "cleaver", 2),
        ("shattered_remains", "cyberfeeder", 1),
        ("neurostasis", "cleaver", 3),
    ] {
        for fire in [true, false] {
            let mut b = table();
            let root = install(&mut b, print, "new");
            let keep = install(&mut b, target, "");
            let selected = install(&mut b, target, "");
            edit(&mut b, root).advancement = 1;
            attack(&mut b, root);
            answer(&mut b, root, fire);
            let balance = 5 - if fire { cost } else { 0 };
            assert_eq!(b.game.corp.credits, balance, "{print}");
            if fire {
                select(&mut b, root, selected);
            }
            finish(&mut b);
            assert!(installed(&b, keep));
            assert!(if !fire {
                installed(&b, selected)
            } else if print == "neurostasis" {
                has(&b.game.runner.deck, selected)
            } else {
                has(&b.game.runner.discard, selected)
            });
            assert_eq!(b.game.corp.credits, balance, "{print}");
        }
    }
}

#[test]
fn rezzed_purge_is_optional_while_damage_is_independent() {
    for print in ["mavirus", "cyberdex_virus_suite"] {
        for purge in [true, false] {
            let mut b = table();
            let virus = install(&mut b, "leech", "");
            let root = live(&mut b, print, "new");
            edit(&mut b, virus).virus = 2;
            attack(&mut b, root);
            answer(&mut b, root, purge);
            finish(&mut b);
            assert_eq!(piece(&b, virus).virus, if purge { 0 } else { 2 });
            assert_eq!(
                b.game.runner.hand.len(),
                if print == "mavirus" { 4 } else { 5 }
            );
        }
    }
}

#[test]
fn negative_agendas_allow_the_runner_to_take_a_penalty_instead() {
    for print in ["shi_kyu", "news_team", "nightmare_archive"] {
        for score in [true, false] {
            let mut b = table();
            let root = install(&mut b, print, "new");
            attack(&mut b, root);
            if print == "shi_kyu" {
                amount(&mut b, root, if score { 0 } else { 2 });
            }
            answer(
                &mut b,
                root,
                if print == "nightmare_archive" {
                    score
                } else {
                    !score
                },
            );
            finish(&mut b);
            let r = &b.game.runner;
            assert_eq!(r.points, -i16::from(score), "{print}");
            assert_eq!(has(&r.scored, root), score);
            assert_eq!(r.tags, if !score && print == "news_team" { 2 } else { 0 });
            assert_eq!(
                r.core,
                if !score && print == "nightmare_archive" {
                    1
                } else {
                    0
                }
            );
            if print == "shi_kyu" {
                assert_eq!(
                    (r.hand.len(), b.game.corp.credits),
                    if score { (5, 5) } else { (3, 3) }
                );
            }
        }
    }
}

#[test]
fn spending_clicks_prevents_core_damage_and_only_accepted_abilities_cost_credits() {
    for (print, choices) in [
        ("tempus", &["damage", "clicks"][..]),
        ("mr_hendrik", &["damage", "clicks", "skip"][..]),
    ] {
        for &result in choices {
            let mut b = table();
            let root = install(&mut b, print, "new");
            attack(&mut b, root);
            let balance = if print == "mr_hendrik" && result != "skip" {
                3
            } else {
                5
            };
            if print == "mr_hendrik" {
                answer(&mut b, root, result != "skip");
                assert_eq!(b.game.corp.credits, balance);
            }
            if result != "skip" {
                answer(&mut b, root, result == "clicks");
            }
            through(&mut b, |b| b.game.run.is_none());
            assert_eq!(b.game.runner.core, u8::from(result == "damage"));
            assert_eq!(
                b.game.runner.clicks,
                if result == "clicks" {
                    u8::from(print == "tempus")
                } else {
                    3
                }
            );
            assert_eq!(b.game.corp.credits, balance);
        }
    }
}

#[test]
fn successful_intake_trace_returns_the_chosen_program_or_virtual_resource() {
    for index in 0..2 {
        let mut b = table();
        let root = install(&mut b, "intake", "new");
        let cards = [
            install(&mut b, "cleaver", ""),
            install(&mut b, "cookbook", ""),
        ];
        attack(&mut b, root);
        select(&mut b, root, cards[index]);
        finish(&mut b);
        assert!(has(&b.game.runner.hand, cards[index]));
        assert!(installed(&b, cards[1 - index]));
    }
}

#[test]
fn optional_access_targets_pay_out_only_on_acceptance() {
    for print in [
        "plan_b",
        "space_camp",
        "increased_drop_rates",
        "disposable_hq",
    ] {
        for yes in [true, false] {
            let mut b = table();
            let root = install(&mut b, print, "new");
            let agenda = hand(&mut b, "project_atlas");
            let wall = install(&mut b, "ice_wall", "hq");
            if print == "plan_b" {
                edit(&mut b, root).advancement = 3;
            }
            b.game.bad_pub = 1;
            attack(&mut b, root);
            if print == "increased_drop_rates" {
                answer(&mut b, root, yes);
            } else if !yes {
                decline(&mut b, root);
            } else {
                select(
                    &mut b,
                    root,
                    if print == "space_camp" { wall } else { agenda },
                );
            }
            if print == "disposable_hq" && b.game.prompt.as_ref().is_some_and(|p| p.source == root)
            {
                decline(&mut b, root);
            }
            finish(&mut b);
            assert_eq!(
                b.game.corp.points,
                if print == "plan_b" && yes { 2 } else { 0 }
            );
            assert_eq!(
                piece(&b, wall).advancement,
                i16::from(print == "space_camp" && yes)
            );
            if print == "disposable_hq" {
                assert_eq!(b.game.corp.hand.len(), 6 - usize::from(yes));
            }
            assert_eq!(
                b.game.corp.deck.last().unwrap().uid == agenda,
                print == "disposable_hq" && yes
            );
            if print == "increased_drop_rates" {
                assert_eq!(
                    (b.game.runner.tags, b.game.bad_pub),
                    (u16::from(yes), u8::from(yes))
                );
            }
        }
    }
}

#[test]
fn sakai_preserves_advancements_and_the_runner_can_access_the_replacement() {
    for result in ["skip", "swap", "access"] {
        let mut b = table();
        let root = install(&mut b, "toshiyuki_sakai", "new");
        let trap = hand(&mut b, "project_junebug");
        edit(&mut b, root).advancement = 2;
        attack(&mut b, root);
        let (on_board, in_hq) = if result == "skip" {
            decline(&mut b, root);
            (root, trap)
        } else {
            select(&mut b, root, trap);
            (trap, root)
        };
        assert!(installed(&b, on_board));
        assert!(has(&b.game.corp.hand, in_hq));
        if result != "skip" {
            // A new root at this server gets a Runner inclusion decision
            // before its access text could ask the Corp to spring the trap.
            assert_eq!(b.game.side, Runner);
            assert!(b.game.run.as_ref().unwrap().breach.access.is_none());
            assert!(!b.offers().iter().any(|a| a["id"] == "project_junebug"));
            b.choose(|a| a["answer"] == (result == "access"));
        }
        if result == "access" {
            answer(&mut b, trap, true);
        }
        finish(&mut b);
        assert_eq!(piece(&b, on_board).advancement, 2);
        assert!(has(&b.game.corp.hand, in_hq));
        assert_eq!(
            b.game.runner.hand.len(),
            if result == "access" { 1 } else { 5 }
        );
    }
}

#[test]
fn otoroshi_direct_access_also_offers_the_advanced_replacement() {
    for access in [false, true] {
        let mut b = table();
        let root = install(&mut b, "toshiyuki_sakai", "new");
        let ice = live(&mut b, "otoroshi", "rd");
        let trap = hand(&mut b, "urtica_cipher");
        attack(&mut b, ice);
        select(&mut b, ice, root);
        if b.offers()
            .iter()
            .any(|a| a["mode"] == 2 || a["amountOffer"]["value"] == 2)
        {
            // The amount is anchored to the advanced card, while the
            // suspended instruction still belongs to the firing ice.
            assert!(matches!(
                b.game.prompt.as_ref().map(|p| p.effect),
                Some(crate::Effect::Corp(trace7_cards::CorpEffect::Orders(
                    trace7_cards::Orders::SetAdvance { ice: source, .. }
                ))) if source == ice
            ));
            amount(&mut b, root, 2);
        }
        assert_eq!(piece(&b, root).advancement, 2);
        question(&mut b, ice);
        b.choose(|a| a["mode"] == "access");
        assert_eq!(b.game.runner.credits, 5);
        select(&mut b, root, trap);
        answer(&mut b, root, access);
        assert_eq!(piece(&b, trap).advancement, 2);
        assert_eq!(b.game.runner.hand.len(), if access { 1 } else { 5 });
        assert!(has(&b.game.corp.hand, root));
    }
}

#[test]
fn shackleton_resolves_bad_publicity_before_steal() {
    for fire in [true, false] {
        let mut b = table();
        let root = live(&mut b, "shackleton_grid", "rd");
        let agenda = top(&mut b, "bellona");
        b.game.bad_pub = 1;
        attack(&mut b, root);
        during(&mut b, |a| {
            a["pickPurpose"] == "access" && a["card"].is_null()
        });
        b.choose(|a| a["access"] == "steal");
        b.choose(|a| a["mode"] == 1);
        answer(&mut b, root, fire);
        finish(&mut b);
        assert_eq!(b.game.runner.hand.len(), if fire { 1 } else { 5 });
        assert_eq!(b.game.runner.credits, 1);
        assert!(has(&b.game.runner.scored, agenda));
    }
}

#[test]
fn inclusion_precedes_install_reactions_and_hides_the_new_face_even_on_resume() {
    let mut previous = None;
    for print in ["snare", "project_junebug"] {
        let mut b = table();
        let moon = live(&mut b, "estelle_moon", "new");
        let sakai = install(&mut b, "toshiyuki_sakai", "new");
        edit(&mut b, sakai).advancement = 2;
        let replacement = hand(&mut b, print);
        let server = site(&b, sakai);
        attack(&mut b, sakai);
        let power = piece(&b, moon).power;
        select(&mut b, sakai, replacement);

        let installation = b
            .game
            .activity()
            .events
            .iter()
            .find(|e| {
                matches!(e.fact,
                    crate::Occurrence::Installed { card, .. } if card.uid == replacement
                )
            })
            .unwrap()
            .id;
        assert_eq!(piece(&b, moon).power, power);
        assert_eq!(b.game.side, Runner);
        assert_eq!(b.accesses, std::slice::from_ref(&server));
        let b = b.reopen();
        assert!(
            b.game
                .pending_receipts()
                .any(|r| r == crate::Receipt::Event(installation))
        );
        let menu = b.game.actions();
        let frame = crate::view::view(&b.game, Runner, &menu);
        let observation = b.game.observe(Runner, &menu).unwrap();
        assert!(frame["focus"].is_null());
        assert_eq!(
            frame["promptMessage"]["args"]["0"]["key"],
            "the newly installed root card"
        );
        assert!(observation.focus.is_none());
        if let Some((other, expected)) = previous {
            assert_eq!(frame, other);
            assert!(observation == expected);
        }
        previous = Some((frame, observation));

        for include in [false, true] {
            let mut branch = b.reopen();
            branch.choose(|a| a["answer"] == include);
            assert_eq!(piece(&branch, moon).power, power + 1);
            assert!(branch.game.activity().events.iter().any(|e| {
                e.parent == Some(installation)
                    && matches!(
                        e.fact,
                        crate::Occurrence::Counter { card, delta: 1, .. } if card.uid == moon
                    )
            }));
            if include {
                assert_eq!(branch.game.side, Corp);
                answer(&mut branch, replacement, false);
            }
            finish(&mut branch);
            assert_eq!(branch.accesses.len(), 1 + usize::from(include));
            if !include {
                branch.run(&server);
                answer(&mut branch, replacement, false);
                finish(&mut branch);
                assert_eq!(branch.accesses.len(), 2);
            }
        }
    }
}

#[test]
fn reinstalling_the_same_card_gets_a_new_inclusion_and_at_most_one_more_access() {
    let mut b = table();
    let first = install(&mut b, "toshiyuki_sakai", "new");
    let second = hand(&mut b, "toshiyuki_sakai");
    edit(&mut b, first).advancement = 2;
    let original = b.game.uid(first);
    attack(&mut b, first);
    select(&mut b, first, second);
    answer(&mut b, second, true);
    select(&mut b, second, first);
    assert_ne!(b.game.uid(first), original);
    for include in [true, false] {
        let mut branch = b.reopen();
        answer(&mut branch, first, include);
        if include {
            decline(&mut branch, first);
        }
        finish(&mut branch);
        assert_eq!(branch.accesses.len(), 2 + usize::from(include));
        assert_eq!(piece(&branch, first).advancement, 2);
        assert!(has(&branch.game.corp.hand, second));
    }
}

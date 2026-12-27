//! tests/engine/auditIceOptional.test.ts
use super::*;

#[test]
fn optional_draws_preserve_the_remaining_effects_when_skipped() {
    for (print, rows) in [
        ("eli_2_0", &[0][..]),
        ("flywheel", &[0, 1]),
        ("nerine_2_0", &[0, 1]),
        ("piranhas", &[0]),
        ("sleipnir", &[0]),
        ("tapestry", &[1]),
        ("unsmiling_tsarevna", &[2]),
    ] {
        let (mut g, ice) = setup(print, 0);
        let top = g.corp.deck[0].uid;
        let before = g.corp.credits;
        for &i in rows {
            add(&mut g, "sure_gamble");
            row(&mut g, ice, i, |_, a| {
                Some(decline(a).unwrap_or_else(|| panic!("{print} {a:?}")))
            });
            assert_eq!(g.corp.deck[0].uid, top);
        }
        assert_eq!(
            g.corp.credits,
            before + if print == "flywheel" { 2 } else { 0 }
        );
        assert_eq!(g.runner.core, if print == "nerine_2_0" { 2 } else { 0 });
    }
}

#[test]
fn anansi_draws_are_independent_and_only_the_runner_pays() {
    for corp in [true, false] {
        for runner in [true, false] {
            let (mut g, ice) = setup("anansi", 0);
            let a = g.corp.deck[0].uid;
            let b = g.runner.deck[0].uid;
            row(&mut g, ice, 1, |g, _| {
                Some(Action::Answer(if g.side == Runner { runner } else { corp }))
            });
            assert_eq!(has(&g.corp.hand, a), corp);
            assert_eq!(has(&g.corp.deck, a), !corp);
            assert_eq!(has(&g.runner.hand, b), runner);
            assert_eq!(has(&g.runner.deck, b), !runner);
            assert_eq!(g.runner.credits, if runner { 28 } else { 30 });
        }
    }
}

#[test]
fn vampyronassa_draws_exactly_the_selected_prefix() {
    for n in 0..=2 {
        let (mut g, ice) = setup("vampyronassa", 0);
        let top = ids(&g.corp.deck[..3]);
        row(&mut g, ice, 3, |_, _| {
            Some(Action::CorpChoice(Order::Amount(n as i16)))
        });
        assert_eq!(g.corp.deck[0].uid, top[n]);
        assert_eq!(g.corp.hand.len(), n);
        assert!(top[..n].iter().all(|id| has(&g.corp.hand, *id)));
    }
}

#[test]
fn choose_source_and_destination_or_skip_the_entire_ice_install() {
    for (print, i, zones, cost, side) in [
        ("ansel_1_0", 1, &["hand", "discard"][..], 1, "outside"),
        ("ansel_2_0", 2, &["hand", "discard"], 1, "outside"),
        ("architect", 0, &["deck"], 0, "outside"),
        ("architect", 1, &["hand", "discard"], 1, "outside"),
        ("bloom", 0, &["hand"], 0, "elsewhere"),
        ("bloom", 1, &["hand"], 0, "inside"),
        ("bran_1_0", 0, &["hand", "discard"], 0, "inside"),
        ("drafter", 1, &["hand", "discard"], 0, "outside"),
        ("howler", 0, &["hand", "discard"], 0, "inside"),
        ("minelayer", 0, &["hand"], 0, "outside"),
        ("mycoweb", 0, &["discard"], 0, "outside"),
        ("next_opal", 0, &["hand"], 1, "outside"),
        ("scatter_field", 0, &["hand"], 1, "outside"),
    ] {
        for source in std::iter::once("decline").chain(zones.iter().copied()) {
            let (mut g, ice) = setup(print, 0);
            put(&mut g, "ice_wall", "rd");
            let mut choices = zones
                .iter()
                .map(|z| zone(&mut g, "eli_1_0", z))
                .collect::<Vec<_>>();
            let selected = zones.iter().position(|z| *z == source).map(|i| choices[i]);
            let before = g.corp.credits;
            let mut offered = false;
            row(&mut g, ice, i, |_, a| {
                if !offered {
                    offered = true;
                    let mut seen = targets(a);
                    seen.sort_unstable();
                    let mut expected = choices.clone();
                    expected.sort_unstable();
                    assert_eq!(seen, expected, "{print} {i} {a:?}");
                    return Some(
                        match selected {
                            Some(uid) => pick(a, uid),
                            None => decline(a),
                        }
                        .unwrap_or_else(|| panic!("{print} {a:?}")),
                    );
                }
                if side == "elsewhere" {
                    assert!(server(a, "hq").is_none());
                }
                server(a, if side == "elsewhere" { "rd" } else { "hq" })
            });
            assert!(offered, "{print} row {i}");
            assert_eq!(
                g.corp.credits,
                before - if selected.is_some() { cost } else { 0 },
                "{print} {i}"
            );
            for (uid, origin) in choices.drain(..).zip(zones) {
                if Some(uid) == selected {
                    let dest = if side == "elsewhere" { "rd" } else { "hq" };
                    let site = &g.server(dest).unwrap().ice;
                    assert!(has(site, uid), "{print} row {i} {dest}");
                    assert_eq!(g.piece(uid).unwrap().rezzed, print == "howler");
                    if side != "elsewhere" {
                        assert_eq!(site[usize::from(side != "inside")].uid, uid);
                    }
                } else {
                    let cards = match *origin {
                        "hand" => &g.corp.hand,
                        "deck" => &g.corp.deck,
                        _ => &g.corp.discard,
                    };
                    assert!(has(cards, uid), "{print} {i} {origin}");
                }
            }
        }
    }
}

#[test]
fn a_card_can_move_or_stay_in_each_printed_zone() {
    for (print, i, source, dest) in [
        ("drafter", 0, "discard", "hand"),
        ("empiricist", 0, "hand", "deck"),
        ("sleipnir", 1, "hand", "deck"),
        ("sleipnir", 1, "discard", "deck"),
        ("tapestry", 2, "hand", "deck"),
    ] {
        for take in [true, false] {
            let (mut g, ice) = setup(print, 0);
            let uid = zone(&mut g, "project_atlas", source);
            let top = g.corp.deck[0].uid;
            row(
                &mut g,
                ice,
                i,
                |_, a| if take { pick(a, uid) } else { decline(a) },
            );
            let cards = match if take { dest } else { source } {
                "hand" => &g.corp.hand,
                "deck" => &g.corp.deck,
                _ => &g.corp.discard,
            };
            assert!(has(cards, uid), "{print} {i} {take}");
            if print == "empiricist" {
                assert!(has(&g.corp.hand, top));
            }
            if take && dest == "deck" && print != "sleipnir" {
                assert_eq!(g.corp.deck[0].uid, uid);
            }
        }
    }
}

#[test]
fn lethe_returns_the_chosen_card_to_either_end_or_keeps_it_in_archives() {
    for bottom in [Some(true), Some(false), None] {
        let (mut g, ice) = setup("lethe", 0);
        let uid = zone(&mut g, "ice_wall", "discard");
        row(&mut g, ice, 0, |_, a| match bottom {
            Some(b) => pick(a, uid).or(Some(Action::CorpChoice(Order::Bottom(b)))),
            None => decline(a),
        });
        match bottom {
            Some(true) => assert_eq!(g.corp.deck.last().unwrap().uid, uid),
            Some(false) => assert_eq!(g.corp.deck[0].uid, uid),
            None => assert!(has(&g.corp.discard, uid)),
        }
    }
}

#[test]
fn both_fairchild_tolls_accept_a_trash_in_place_of_credits() {
    for cost in 1..=3 {
        let (mut g, ice) = setup(&format!("fairchild_{cost}_0"), 0);
        for i in [0, 1] {
            let card = put(&mut g, "corroder", "");
            row(&mut g, ice, i, |_, a| {
                pick(a, card).or(Some(Action::Encounter(Choice::TrashOwn)))
            });
            assert!(has(&g.runner.discard, card));
            assert_eq!(g.runner.credits, 30);
            first(&mut g, ice, i);
            assert_eq!(g.runner.credits, 30 - cost);
            g.runner.credits = 30;
        }
    }
}

#[test]
fn boto_can_keep_hq_intact_on_both_tolls() {
    let (mut g, ice) = setup("boto", 0);
    let pay = add(&mut g, "hedge_fund");
    for i in [1, 2] {
        row(&mut g, ice, i, |_, a| decline(a));
    }
    assert!(has(&g.corp.hand, pay));
    assert!(!ended(&g));
}

#[test]
fn tributary_independently_offers_draw_and_install_outside_this_server() {
    for draw in [true, false] {
        for install in [true, false] {
            let (mut g, ice) = setup("tributary", 0);
            let target = add(&mut g, "ice_wall");
            let top = g.corp.deck[0].uid;
            put(&mut g, "ice_wall", "rd");
            let before = g.corp.credits;
            row(&mut g, ice, 0, |_, a| {
                if a.contains(&Action::Answer(true)) {
                    return Some(Action::Answer(draw));
                }
                if let Some(target) = pick(a, target) {
                    return if install { Some(target) } else { decline(a) };
                }
                if decline(a).is_some() {
                    return decline(a);
                }
                assert!(server(a, "hq").is_none());
                server(a, "rd")
            });
            assert_eq!(has(&g.server("rd").unwrap().ice, target), install);
            assert_eq!(has(&g.corp.hand, target), !install);
            assert_eq!(has(&g.corp.hand, top), draw);
            assert_eq!(has(&g.corp.deck, top), !draw);
            assert_eq!(g.corp.credits, before);
        }
    }
}

#[test]
fn reordering_a_single_card_preserves_its_privacy() {
    for print in ["yagura", "ezam"] {
        for bottom in [true, false] {
            let (mut g, ice) = setup(print, 0);
            let top = zone(&mut g, "project_atlas", "deck");
            let before = g.observe(Runner, &[]).unwrap();
            let mut expected = ids(&g.corp.deck);
            if bottom {
                expected.rotate_left(1);
            }
            g.begin_recording();
            row(&mut g, ice, 0, |_, a| {
                let answer = Action::CorpChoice(Order::Bottom(bottom));
                Some(if a.contains(&answer) {
                    answer
                } else {
                    Action::Answer(bottom)
                })
            });
            assert_eq!(ids(&g.corp.deck), expected);
            let after = g.observe(Runner, &[]).unwrap();
            assert_eq!(
                after.corp_shuffles,
                before.corp_shuffles + u64::from(bottom)
            );
            assert_eq!(after.hq_changes, before.hq_changes);
            assert!(!g.revealed.contains(&g.piece(top).unwrap().id));
            assert!(g.looks[Runner as usize].is_empty());
            let runner = crate::view::view(&g, Runner, &g.actions());
            assert!(!runner.to_string().contains("project_atlas"));
        }
    }
}

#[test]
fn damage_costs_must_be_paid_in_full_or_end_the_run() {
    for (print, i, cost, core) in [
        ("formicary", 0, 2, false),
        ("semak_samun", 0, 3, false),
        ("wotan", 3, 1, true),
        ("fairchild", 3, 1, true),
    ] {
        for choice in ["pay", "end", "short"] {
            let size = cost - usize::from(choice == "short");
            let (mut g, ice) = setup(print, size);
            row(&mut g, ice, i, |g, a| {
                assert_ne!(choice, "short", "{print}");
                assert_eq!(g.side, Runner);
                a.iter()
                    .find(|o| {
                        matches!(o, Action::Encounter(Choice::EndRun) | Action::Answer(false))
                            == (choice == "end")
                    })
                    .cloned()
            });
            assert_eq!(ended(&g), choice != "pay", "{print} {choice}");
            assert_eq!(g.runner.hand.len(), if choice == "pay" { 0 } else { size });
            assert_eq!(g.runner.core, u8::from(core && choice == "pay"));
        }
    }
}

#[test]
fn bloodletter_only_accepts_a_full_mill_instead_of_a_program() {
    for mill in [true, false] {
        let (mut g, ice) = setup("bloodletter", 0);
        let program = put(&mut g, "corroder", "");
        let top = ids(&g.runner.deck[..2]);
        row(&mut g, ice, 0, |g, a| {
            assert_eq!(g.side, Runner);
            if mill {
                a.iter()
                    .find(|a| matches!(a, Action::Encounter(Choice::Mill(_))))
                    .cloned()
            } else {
                pick(a, program)
            }
        });
        assert_eq!(has(&g.rig, program), mill);
        assert_eq!(has(&g.runner.discard, program), !mill);
        for uid in top {
            assert_eq!(has(&g.runner.discard, uid), mill);
            assert_eq!(has(&g.runner.deck, uid), !mill);
        }
        if mill {
            g.runner.deck.truncate(1);
            first(&mut g, ice, 0);
            assert!(has(&g.runner.discard, program));
            assert_eq!(g.runner.deck.len(), 1);
        }
    }
}

#[test]
fn ballista_and_biawak_allow_the_corp_to_trash_or_stop_the_run() {
    ruling!([545], "Corp decides which side of Ballista fires");
    for (print, i, target) in [
        ("ballista", 0, "corroder"),
        ("ballista", 0, "cleaver"),
        ("biawak", 0, "corroder"),
        ("biawak", 1, "kati_jones"),
        ("biawak", 1, "daily_casts"),
    ] {
        for end in [false, true] {
            let (mut g, ice) = setup(print, 0);
            let card = put(&mut g, target, "");
            row(&mut g, ice, i, |g, a| {
                assert_eq!(g.side, Corp);
                if end {
                    Some(Action::Encounter(Choice::EndRun))
                } else {
                    pick(a, card).or(Some(Action::Encounter(Choice::TrashProgram)))
                }
            });
            assert_eq!(ended(&g), end);
            assert_eq!(has(&g.rig, card), end);
            assert_eq!(has(&g.runner.discard, card), !end);
        }
    }
}

#[test]
fn kamali_and_mlinzi_allow_taking_damage_with_viable_alternatives() {
    for print in ["kamali_1_0", "mlinzi"] {
        let (mut g, ice) = setup(print, 6);
        let rig = ["kati_jones", "desperado", "corroder"].map(|id| put(&mut g, id, ""));
        for i in 0..3 {
            let before = g.runner.hand.len();
            row(&mut g, ice, i, |_, a| {
                a.iter()
                    .find(|o| {
                        matches!(
                            o,
                            Action::Encounter(
                                Choice::TakeDamage(_) | Choice::CoreDamage(_) | Choice::Decline
                            )
                        )
                    })
                    .cloned()
            });
            assert_eq!(
                g.runner.hand.len(),
                before - if print == "mlinzi" { i + 1 } else { 1 }
            );
            assert_eq!(g.runner.deck.len(), 8);
            assert_eq!(
                g.runner.core,
                if print == "mlinzi" { 0 } else { i as u8 + 1 }
            );
            assert!(rig.iter().all(|uid| has(&g.rig, *uid)));
        }
    }
}

#[test]
fn loki_can_shuffle_the_entire_grip_instead_of_ending_the_run() {
    for shuffle in [true, false] {
        let (mut g, ice) = setup("loki", 0);
        let grip = ["desperado", "corroder"].map(|id| add(&mut g, id));
        row(
            &mut g,
            ice,
            0,
            |_, a| if shuffle { None } else { decline(a) },
        );
        assert_eq!(ended(&g), !shuffle);
        for uid in grip {
            assert_eq!(has(&g.runner.hand, uid), !shuffle);
            assert_eq!(has(&g.runner.deck, uid), shuffle);
        }
        assert_eq!(g.runner.deck.len(), if shuffle { 10 } else { 8 });
    }
}

#[test]
fn swarm_can_refuse_then_pay_the_next_affordable_toll() {
    let (mut g, ice) = setup("swarm", 0);
    g.piece_mut(ice).unwrap().advancement = 2;
    let tool = put(&mut g, "corroder", "");
    let other = put(&mut g, "gordian_blade", "");
    row(&mut g, ice, 0, |g, a| {
        if g.side == Runner {
            Some(a[1].clone())
        } else {
            pick(a, tool)
        }
    });
    assert!(has(&g.runner.discard, tool));
    assert_eq!(g.runner.credits, 30);
    first(&mut g, ice, 1);
    assert!(has(&g.rig, other));
    assert_eq!(g.runner.credits, 27);
}

#[test]
fn tsurugi_and_shiro_pay_to_avoid_their_distinct_consequences() {
    for print in ["tsurugi", "shiro"] {
        for pay in [true, false] {
            let (mut g, ice) = setup(print, 0);
            let agenda = zone(&mut g, "project_atlas", "deck");
            let before = g.corp.credits;
            row(&mut g, ice, usize::from(print == "shiro"), |g, a| {
                if g.side == Runner {
                    return None;
                }
                a.iter()
                    .find(|o| {
                        matches!(o, Action::Answer(true) | Action::Encounter(Choice::Pay(_))) == pay
                    })
                    .cloned()
            });
            assert_eq!(g.corp.credits, before - i16::from(pay));
            assert_eq!(has(&g.runner.scored, agenda), print == "shiro" && !pay);
            assert_eq!(ended(&g), print == "tsurugi" && !pay);
        }
    }
}

#[test]
fn declining_kitsune_skips_both_self_trash_and_hq_access() {
    let (mut g, ice) = setup("kitsune", 0);
    let card = add(&mut g, "project_atlas");
    row(&mut g, ice, 0, |_, a| decline(a));
    assert!(has(&g.corp.hand, card));
    assert!(has(&g.server("hq").unwrap().ice, ice));
    assert_eq!(g.runner.points, 0);
}

#[test]
fn sadaka_shuffles_draws_then_can_decline_the_payment_and_leave_play() {
    let (mut g, ice) = setup("sadaka", 0);
    let original = ids(&g.corp.deck);
    let resource = put(&mut g, "kati_jones", "");
    let mut answers = [false, true].into_iter();
    row(&mut g, ice, 0, |_, _| answers.next().map(Action::Answer));
    assert_eq!(g.corp.hand.len(), 1);
    assert_ne!([ids(&g.corp.hand), ids(&g.corp.deck)].concat(), original);
    row(&mut g, ice, 1, |_, a| {
        if pick(a, resource).is_some() {
            None
        } else {
            decline(a)
        }
    });
    assert!(has(&g.rig, resource));
    assert_eq!(g.corp.hand.len(), 1);
    assert!(has(&g.corp.discard, ice));
}

#[test]
fn gatekeeper_mixes_zones_and_never_returns_a_nonagenda_draw() {
    for n in 0..=3 {
        let (mut g, ice) = setup("gatekeeper", 0);
        let cards = [
            add(&mut g, "project_atlas"),
            zone(&mut g, "project_atlas", "discard"),
            add(&mut g, "offworld_office"),
        ];
        let drawn = ids(&g.corp.deck[..n]);
        let shuffled = &cards[..3 - n];
        row(&mut g, ice, 0, |_, a| {
            if a.contains(&Action::CorpChoice(Order::Amount(0))) {
                return Some(a[n].clone());
            }
            assert!(drawn.iter().all(|uid| pick(a, *uid).is_none()));
            shuffled
                .iter()
                .find_map(|uid| pick(a, *uid))
                .or_else(|| decline(a))
        });
        assert!(drawn.iter().all(|uid| has(&g.corp.hand, *uid)));
        for card in cards {
            assert_eq!(has(&g.corp.deck, card), shuffled.contains(&card));
        }
        assert_eq!(g.corp.deck.len(), 8 - n + shuffled.len());
    }
}

#[test]
fn next_sapphire_counts_active_next_and_can_take_less_in_every_mode() {
    for n in 0..=2 {
        let (mut g, ice) = setup("next_sapphire", 0);
        rez(&mut g, "next_bronze", "rd");
        put(&mut g, "next_bronze", "archives");
        let archived = [0; 3].map(|_| zone(&mut g, "project_atlas", "discard"));
        let picked = &archived[..n];
        let keep = add(&mut g, "hedge_fund");
        row(&mut g, ice, 0, |_, a| {
            assert_eq!(a.len(), 3);
            Some(a[n].clone())
        });
        assert_eq!(g.corp.hand.len(), n + 1);
        for i in [1, 2] {
            row(&mut g, ice, i, |_, a| {
                picked
                    .iter()
                    .find_map(|uid| pick(a, *uid))
                    .or_else(|| decline(a))
            });
            for uid in archived {
                let cards = if !picked.contains(&uid) {
                    &g.corp.discard
                } else if i == 1 {
                    &g.corp.hand
                } else {
                    &g.corp.deck
                };
                assert!(has(cards, uid));
            }
            assert!(has(&g.corp.hand, keep));
        }
        assert_eq!(g.corp.deck.len(), 8);
    }
}

#[test]
fn hortum_shuffles_and_ends_the_run_even_with_fewer_than_two_picks() {
    for n in 0..=2 {
        let (mut g, ice) = setup("hortum", 0);
        g.piece_mut(ice).unwrap().advancement = 3;
        let original = ids(&g.corp.deck);
        let take = &original[..n];
        row(&mut g, ice, 1, |_, a| {
            take.iter()
                .find_map(|uid| pick(a, *uid))
                .or_else(|| decline(a))
        });
        assert!(ended(&g));
        assert!(take.iter().all(|uid| has(&g.corp.hand, *uid)));
        assert_eq!(g.corp.deck.len(), 8 - n);
        assert_ne!(ids(&g.corp.deck), original[n..]);
    }
}

#[test]
fn mycoweb_can_decline_then_pay_a_discounted_rez() {
    let (mut g, ice) = setup("mycoweb", 0);
    let target = put(&mut g, "eli_1_0", "rd");
    let before = g.corp.credits;
    row(&mut g, ice, 1, |_, a| decline(a));
    assert_eq!(g.corp.credits, before);
    assert!(!g.piece(target).unwrap().rezzed);
    first(&mut g, ice, 1);
    assert!(g.piece(target).unwrap().rezzed);
    assert_eq!(g.corp.credits, before - 1);
}

#[test]
fn lionsmane_allows_two_net_damage_instead_of_jacking_out() {
    for leave in [true, false] {
        let (mut g, ice) = setup("lionsmane", 2);
        row(&mut g, ice, 2, |_, a| if leave { None } else { decline(a) });
        assert_eq!(g.runner.hand.len(), if leave { 2 } else { 0 });
        assert_eq!(ended(&g), leave);
    }
}

#[test]
fn valentao_only_ends_the_run_when_the_corp_has_more_credits() {
    for diff in [-1, 0, 1] {
        let (mut g, ice) = setup("valentao", 0);
        g.corp.credits = g.runner.credits + diff;
        first(&mut g, ice, 2);
        assert_eq!(ended(&g), diff > 0);
    }
}

#[test]
fn colossus_counts_the_third_advancement_for_both_rows() {
    for n in [2, 3] {
        let (mut g, ice) = setup("colossus", 0);
        let program = put(&mut g, "corroder", "");
        let resource = put(&mut g, "daily_casts", "");
        g.piece_mut(ice).unwrap().advancement = n;
        first(&mut g, ice, 0);
        assert_eq!(g.runner.tags, n as u16 - 1);
        first(&mut g, ice, 1);
        assert!(has(&g.runner.discard, program));
        assert_eq!(has(&g.runner.discard, resource), n == 3);
        assert_eq!(has(&g.rig, resource), n == 2);
    }
}

#[test]
fn karuna_deals_damage_before_offering_the_jack_out() {
    for leave in [true, false] {
        let (mut g, ice) = setup("karuna", 4);
        row(&mut g, ice, 0, |g, _| {
            assert_eq!(g.runner.hand.len(), 2);
            Some(Action::Answer(leave))
        });
        assert_eq!(ended(&g), leave);
        if !leave {
            first(&mut g, ice, 1);
        }
        assert_eq!(g.runner.hand.len(), if leave { 2 } else { 0 });
    }
}

#[test]
fn sand_storm_redirects_without_removing_existing_ice() {
    for dest in ["rd", "archives"] {
        let (mut g, ice) = setup("sand_storm", 0);
        let other = put(&mut g, "ice_wall", dest);
        row(&mut g, ice, 0, |_, a| server(a, dest));
        assert_eq!(g.run.as_ref().unwrap().server, dest);
        assert_eq!(ids(&g.server(dest).unwrap().ice), [other]);
        assert!(has(&g.corp.discard, ice));
        assert!(!ended(&g));
    }
}

#[test]
fn bloom_installs_for_free_outside_existing_ice_or_on_a_new_remote() {
    for dest in ["archives", "new"] {
        let (mut g, ice) = setup("bloom", 0);
        let card = add(&mut g, "ice_wall");
        let other = put(&mut g, "eli_1_0", "archives");
        let before = g.corp.credits;
        row(&mut g, ice, 0, |_, a| {
            pick(a, card).or_else(|| server(a, dest))
        });
        assert_eq!(g.corp.credits, before);
        let site = g.servers.iter().find(|s| has(&s.ice, card)).unwrap();
        assert_ne!(site.id, "hq");
        if dest == "archives" {
            assert_eq!(site.id, dest);
            assert_eq!(ids(&site.ice), [other, card]);
        } else {
            assert!(site.id.starts_with("remote"));
            assert_eq!(ids(&site.ice), [card]);
        }
    }
}

#[test]
fn end_run_quotes_include_the_printed_alternative_and_correct_targets() {
    for print in ["fairchild", "wotan", "meridian"] {
        for end in [true, false] {
            let (mut g, ice) = setup(print, 0);
            let program = put(&mut g, "corroder", "");
            let resource = put(&mut g, "kati_jones", "");
            let before = g.corp.credits;
            row(
                &mut g,
                ice,
                if print == "meridian" { 0 } else { 2 },
                |g, a| {
                    assert_eq!(g.side, Runner);
                    if print != "meridian" {
                        assert_eq!(targets(a).contains(&resource), print == "fairchild");
                    }
                    let stop = if print == "meridian" {
                        Action::Answer(false)
                    } else {
                        Action::Encounter(Choice::EndRun)
                    };
                    assert!(a.contains(&stop), "{print} {a:?}");
                    if print == "meridian" {
                        let label = &crate::view::action(g, &stop)["labelMessage"];
                        let gain = &label["args"]["0"];
                        assert_eq!(gain["key"], "Corp gains {credits}");
                        assert_eq!(gain["args"]["credits"]["args"]["n"], 4);
                        assert_eq!(label["args"]["1"]["key"], "End the run");
                    }
                    if end {
                        Some(stop)
                    } else if print == "meridian" {
                        Some(Action::Answer(true))
                    } else {
                        pick(a, program)
                    }
                },
            );
            assert_eq!(ended(&g), end);
            assert_eq!(
                g.corp.credits,
                before + if print == "meridian" && end { 4 } else { 0 }
            );
            assert_eq!(g.runner.credits, 30);
            if print == "meridian" {
                assert_eq!(has(&g.runner.scored, ice), !end);
                assert_eq!(g.runner.points, if end { 0 } else { -1 });
            } else {
                assert_eq!(has(&g.rig, program), end);
                assert_eq!(has(&g.runner.discard, program), !end);
            }
        }
    }
}

#[test]
fn herald_prices_zero_to_two_counters_and_allows_skipping_the_target() {
    for n in -1i16..=2 {
        let (mut g, ice) = setup("herald", 0);
        let target = put(&mut g, "ice_wall", "rd");
        let before = g.corp.credits;
        row(&mut g, ice, 1, |g, a| {
            let frame = crate::view::view(g, Corp, a);
            let msg = &frame["promptMessage"];
            assert_eq!(msg["key"], "Place {0} advancement counters");
            assert_eq!(msg["args"]["0"], "0–2");
            if let Some(target) = pick(a, target) {
                return if n < 0 { decline(a) } else { Some(target) };
            }
            assert_eq!(a.len(), 3);
            Some(Action::CorpChoice(Order::Amount(n.max(0))))
        });
        assert_eq!(g.piece(target).unwrap().advancement, n.max(0));
        assert_eq!(g.corp.credits, before - n.max(0));
    }
}

#[test]
fn otoroshi_can_skip_the_remote_or_select_it_and_place_zero_to_three_counters() {
    for n in -1i16..=3 {
        let (mut g, ice) = setup("otoroshi", 0);
        let target = put(&mut g, "project_atlas", "new");
        let central = put(&mut g, "crisium_grid", "hq");
        row(&mut g, ice, 0, |g, a| {
            if g.side == Runner {
                return Some(Action::Answer(true));
            }
            if let Some(target) = pick(a, target) {
                assert!(!targets(a).contains(&central));
                return if n < 0 { decline(a) } else { Some(target) };
            }
            Some(Action::CorpChoice(Order::Amount(n.max(0))))
        });
        assert_eq!(g.runner.credits, if n < 0 { 30 } else { 27 });
        assert!(g.installed().any(|p| p.uid == target));
        assert_eq!(g.piece(target).unwrap().advancement, n.max(0));
    }
}

#[test]
fn every_psi_comparison_spends_both_bids_and_only_tests_equality() {
    for print in [
        "aiki",
        "bullfrog",
        "chetana",
        "clairvoyant_monitor",
        "mamba",
        "mganga",
        "mind_game",
        "snowflake",
        "upayoga",
    ] {
        for (corp, runner) in [(2, 0), (0, 2), (1, 1)] {
            let (mut g, ice) = setup(print, 3);
            let tool = put(&mut g, "corroder", "");
            let before = g.corp.credits;
            let different = corp != runner;
            let dest = if corp > runner { "archives" } else { "rd" };
            row(
                &mut g,
                ice,
                usize::from(matches!(print, "mamba" | "chetana")),
                |g, a| {
                    bids(g, a, corp, runner).or_else(|| match print {
                        "mind_game" if g.side == Runner => decline(a),
                        "clairvoyant_monitor" => pick(a, tool),
                        _ => server(a, dest),
                    })
                },
            );
            assert_eq!(g.corp.credits, before - corp, "{print}");
            assert_eq!(
                g.runner.credits,
                30 - runner
                    - if different && print == "upayoga" {
                        2
                    } else {
                        0
                    },
                "{print}"
            );
            assert_eq!(
                ended(&g),
                different && matches!(print, "snowflake" | "clairvoyant_monitor"),
                "{print}"
            );
            let site = if different && matches!(print, "mind_game" | "bullfrog") {
                dest
            } else {
                "hq"
            };
            if let Some(r) = &g.run {
                assert_eq!(r.server, site, "{print}");
            }
            match print {
                "mind_game" => assert_eq!(
                    g.run.as_ref().unwrap().stack_exit.len(),
                    usize::from(different)
                ),
                "bullfrog" => {
                    assert_eq!(has(&g.server("hq").unwrap().ice, ice), !different);
                    assert_eq!(g.server(site).unwrap().ice.last().unwrap().uid, ice);
                }
                "aiki" => assert_eq!(g.runner.hand.len(), if different { 5 } else { 3 }),
                "chetana" => assert_eq!(g.runner.hand.len(), if different { 0 } else { 3 }),
                "mamba" => assert_eq!(g.piece(ice).unwrap().power as usize, usize::from(different)),
                "clairvoyant_monitor" => {
                    assert_eq!(g.piece(tool).unwrap().advancement, i16::from(different))
                }
                "mganga" => {
                    assert_eq!(g.runner.hand.len(), if different { 1 } else { 2 });
                    assert!(has(&g.corp.discard, ice));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn hammer_only_allows_trashing_hardware_or_a_resource() {
    for hardware in [true, false] {
        let (mut g, ice) = setup("hammer", 0);
        let [tool, hw, job] = ["corroder", "desperado", "kati_jones"].map(|id| put(&mut g, id, ""));
        row(&mut g, ice, 1, |g, a| {
            assert_eq!(g.side, Corp);
            assert!(pick(a, tool).is_none());
            pick(a, if hardware { hw } else { job })
        });
        assert_eq!(has(&g.runner.discard, hw), hardware);
        assert_eq!(has(&g.rig, hw), !hardware);
        assert_eq!(has(&g.runner.discard, job), !hardware);
        assert_eq!(has(&g.rig, job), hardware);
        assert!(has(&g.rig, tool));
    }
}

#[test]
fn loot_box_pays_the_printed_price_and_shuffles_the_other_copies() {
    for (index, price) in [(0, 0), (1, 5), (2, 2)] {
        let (mut g, ice) = setup("loot_box", 0);
        let choices = ["diesel", "sure_gamble", "corroder"].map(|id| zone(&mut g, id, "deck"));
        let before = g.corp.credits;
        let rest = ids(&g.runner.deck[3..]);
        row(&mut g, ice, 1, |g, a| {
            assert_eq!(g.side, Corp);
            pick(a, choices[index])
        });
        assert_eq!(g.corp.credits, before + price);
        assert!(has(&g.corp.discard, ice));
        for (i, uid) in choices.into_iter().enumerate() {
            assert_eq!(has(&g.runner.hand, uid), i == index);
            assert_eq!(has(&g.runner.deck, uid), i != index);
        }
        assert_ne!(
            ids(&g.runner.deck)
                .into_iter()
                .filter(|id| rest.contains(id))
                .collect::<Vec<_>>(),
            rest
        );
    }
}

#[test]
fn mycoweb_fires_either_row_of_another_ice_without_an_encounter() {
    for print in ["tithe", "whitespace", "anvil"] {
        for i in [0, 1] {
            let (mut g, ice) = setup("mycoweb", 0);
            let source = rez(&mut g, print, "rd");
            let tool = put(&mut g, "corroder", "");
            let grip = add(&mut g, "sure_gamble");
            g.runner.credits = 6;
            let before = g.corp.credits;
            row(&mut g, ice, if print == "tithe" { 2 } else { 3 }, |_, a| {
                pick(a, source).or_else(|| pick_sub(a, i))
            });
            assert_eq!(
                g.corp.credits,
                before + i16::from(matches!((print, i), ("tithe", 1) | ("anvil", 0)))
            );
            assert_eq!(
                g.runner.credits,
                match (print, i) {
                    ("whitespace", 0) => 3,
                    ("anvil", 0) => 5,
                    _ => 6,
                }
            );
            assert_eq!(has(&g.runner.discard, grip), print == "tithe" && i == 0);
            assert_eq!(has(&g.runner.hand, grip), print != "tithe" || i != 0);
            assert_eq!(has(&g.runner.discard, tool), print == "anvil" && i == 1);
            assert_eq!(has(&g.rig, tool), print != "anvil" || i != 1);
            assert_eq!(ended(&g), print == "whitespace" && i == 1);
        }
    }
}

#[test]
fn mycoweb_resolves_each_of_the_four_rows_on_a_second_copy() {
    for i in 0..4 {
        let (mut g, ice) = setup("mycoweb", 0);
        let copy = rez(&mut g, "mycoweb", "rd");
        let sentry = rez(&mut g, "tithe", "archives");
        let gate = rez(&mut g, "whitespace", "rd");
        let dark = put(&mut g, "eli_1_0", "hq");
        let archived = zone(&mut g, "ice_wall", "discard");
        let grip = add(&mut g, "sure_gamble");
        let before = g.corp.credits;
        let mut chosen = false;
        row(&mut g, ice, 3, |_, a| {
            if let Some(sub) = pick_sub(a, if chosen { 0 } else { i }) {
                chosen = true;
                return Some(sub);
            }
            if chosen {
                pick(a, sentry).or_else(|| pick(a, gate))
            } else {
                pick(a, copy)
            }
        });
        assert!(chosen);
        assert_eq!(g.installed().any(|p| p.uid == archived), i == 0);
        assert_eq!(has(&g.corp.discard, archived), i != 0);
        assert_eq!(g.piece(dark).unwrap().rezzed, i == 1);
        assert_eq!(g.corp.credits, before - i16::from(i == 1));
        assert_eq!(has(&g.runner.discard, grip), i == 2);
        assert_eq!(has(&g.runner.hand, grip), i != 2);
        assert_eq!(g.runner.credits, if i == 3 { 27 } else { 30 });
        assert!(!ended(&g));
    }
}

#[test]
fn metamorph_swaps_only_the_chosen_pair_preserving_counters() {
    for root in [false, true] {
        let (mut g, ice) = setup("metamorph", 0);
        let sites = ["hq", "rd", "archives"];
        let walls = sites.map(|site| put(&mut g, "ice_wall", site));
        let upgrades = sites.map(|site| put(&mut g, "crisium_grid", site));
        let (chosen, stay) = if root {
            (upgrades, walls)
        } else {
            (walls, upgrades)
        };
        g.piece_mut(chosen[1]).unwrap().advancement = 2;
        let mut selection = 1;
        row(&mut g, ice, 0, |_, a| {
            let choice = pick(a, chosen[selection]);
            if choice.is_some() {
                selection = 2;
            }
            choice
        });
        let at = |uid, site| {
            let s = g.server(site).unwrap();
            has(&s.root, uid) || has(&s.ice, uid)
        };
        for (uid, site) in chosen.into_iter().zip(["hq", "archives", "rd"]) {
            assert!(at(uid, site));
        }
        for (uid, site) in stay.into_iter().zip(sites) {
            assert!(at(uid, site));
        }
        assert!(at(ice, "hq"));
        assert_eq!(g.piece(chosen[1]).unwrap().advancement, 2);
    }
}

#[test]
fn below_five_only_the_selected_program_or_hardware_is_trashed() {
    for (print, one, two) in [
        ("sagittarius", "corroder", "mimic"),
        ("taurus", "cyberfeeder", "docklands_pass"),
    ] {
        let (mut g, ice) = setup(print, 0);
        let a = put(&mut g, one, "");
        let b = put(&mut g, two, "");
        row(&mut g, ice, 0, |g, actions| {
            bids(g, actions, 0, 0).or_else(|| pick(actions, b))
        });
        assert!(has(&g.runner.discard, b) && has(&g.rig, a));
    }
}

fn copied_line(g: &Game, ice: Uid, index: usize) -> &run::cascade::Line {
    let cascade = g.cascades().find(|c| c.ice.uid == ice).unwrap();
    assert_eq!(cascade.rows.len(), 1);
    let line = &cascade.rows[0];
    assert!(
        matches!(line.instruction,trace7_cards::ice::Template::Printed(print, n) if print==g.piece(ice).unwrap().id && usize::from(n)==index)
    );
    line
}

#[test]
fn wormhole_retains_the_chosen_identical_row_through_a_trace_or_end_run_interrupt() {
    use run::cascade::{Change, Status};
    for print in ["eli_1_0", "searchlight"] {
        for index in [0, 1] {
            let (mut g, ice) = setup("wormhole", 0);
            let target = rez(&mut g, print, "rd");
            let charm = put(&mut g, "lucky_charm", "");
            g.piece_mut(target).unwrap().advancement = 2;
            g.successful.push("hq".into());
            g.begin_recording();
            let mut checked = false;
            row(&mut g, ice, 0, |g, a| {
                if let Some(choice) = pick(a, target).or_else(|| pick_sub(a, index)) {
                    return Some(choice);
                }
                if a.contains(&Action::Bid(0)) || a.contains(&Action::Answer(false)) {
                    let restored = super::super::ice_rows::restore(g);
                    assert_eq!(copied_line(g, target, index).status, Status::Resolving);
                    assert_eq!(
                        copied_line(&restored, target, index).status,
                        Status::Resolving
                    );
                    checked = true;
                    return bids(g, a, 0, 0).or_else(|| decline(a));
                }
                None
            });
            assert!(checked);
            assert_eq!(g.runner.tags, u16::from(print == "searchlight"));
            assert_eq!(ended(&g), print == "eli_1_0");
            assert!(has(&g.rig, charm));
            let line = copied_line(&g, target, index);
            assert_eq!(line.status, Status::Fired);
            assert!(line.effects.iter().any(|e| matches!(
                (print, e),
                ("eli_1_0", Change::EndRun) | ("searchlight", Change::Tags { .. })
            )));
        }
    }
}

#[test]
fn wormhole_retains_each_distinct_printed_row_and_uses_the_selected_source_server() {
    for print in ["viktor_1_0", "upayoga", "bloom"] {
        for i in [0, 1] {
            let (mut g, ice) = setup("wormhole", 1);
            let source = rez(&mut g, print, "rd");
            let alternate = rez(&mut g, "snowflake", "archives");
            let target = add(&mut g, "ice_wall");
            let mut copied = false;
            g.begin_recording();
            row(&mut g, ice, 0, |g, a| {
                if let Some(bid) = bids(g, a, 1, 0) {
                    return Some(bid);
                }
                if let Some(choice) = pick(a, if copied { alternate } else { source }) {
                    return Some(choice);
                }
                if let Some(sub) = pick_sub(a, if copied { 0 } else { i }) {
                    copied = true;
                    return Some(sub);
                }
                pick(a, target).or_else(|| server(a, "hq"))
            });
            assert_eq!(
                copied_line(&g, source, i).status,
                run::cascade::Status::Fired
            );
            assert_eq!(ended(&g), i == 1 && print != "bloom");
            assert_eq!(g.runner.core, u8::from(print == "viktor_1_0" && i == 0));
            assert_eq!(
                g.runner.credits,
                if print == "upayoga" && i == 0 { 28 } else { 30 }
            );
            if print == "bloom" {
                let site = g.server(if i == 0 { "hq" } else { "rd" }).unwrap();
                assert!(has(&site.ice, target));
                if i == 1 {
                    assert_eq!(ids(&site.ice), [target, source]);
                }
            }
        }
    }
}

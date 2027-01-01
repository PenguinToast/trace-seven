//! Optional effects, failed searches, and the choices that remain afterwards.
use super::*;

#[test]
fn declining_the_access_replacement_allows_a_normal_steal() {
    for (print, site, decline) in [
        ("account_siphon", "hq", Branch(false)),
        ("diversion_of_funds", "hq", Branch(false)),
        ("wanton_destruction", "hq", Branch(false)),
        ("vamp", "hq", Branch(false)),
        ("rip_deal", "hq", Answer(false)),
        ("retrieval_run", "archives", Mode("decline")),
        ("indexing", "rd", Answer(false)),
        ("code_siphon", "rd", Answer(false)),
        ("because_i_can", "new", Answer(false)),
    ] {
        let mut b = opening();
        let heap = discard(&mut b, "corroder");
        let agenda = match site {
            "new" => install(&mut b, "project_atlas", "new"),
            "archives" => discard(&mut b, "project_atlas"),
            "hq" => hand(&mut b, "project_atlas"),
            "rd" => top(&mut b, "project_atlas"),
            _ => unreachable!(),
        };
        start(&mut b, Runner);
        let event = resolve(&mut b, print, &[decline]);
        assert!(has(&b.game.runner.scored, agenda), "{print}");
        assert_eq!(b.game.runner.points, 2);
        assert!(has(&b.game.runner.discard, heap));
        assert_eq!(b.game.corp.credits, 30);
        assert_eq!(b.game.runner.tags, 0);
        if print == "rip_deal" {
            assert!(removed(&b, event));
        }
    }
}

#[test]
fn blueberry_diesel_can_bury_the_second_card_before_drawing() {
    for bury in [true, false] {
        let mut b = runner();
        let [a, z, c] = b
            .game
            .runner
            .deck
            .first_chunk::<3>()
            .unwrap()
            .each_ref()
            .map(|p| p.uid);
        resolve(
            &mut b,
            "blueberry_diesel",
            &[if bury { Card(z) } else { Mode("decline") }],
        );
        assert_eq!(hand_ids(&b.game.runner.hand), [a, if bury { c } else { z }]);
        if bury {
            assert_eq!(b.game.runner.deck.last().unwrap().uid, z);
        }
    }
}

#[test]
fn chrysopoeian_skimming_shows_a_private_look_only_if_no_agenda_was_revealed() {
    for show in [true, false] {
        let mut b = runner();
        let agenda = hand(&mut b, "project_atlas");
        resolve(
            &mut b,
            "chrysopoeian_skimming",
            &[if show { Card(agenda) } else { Mode("decline") }],
        );
        assert!(has(&b.game.corp.hand, agenda));
        assert_eq!(b.game.runner.clicks, 3 + u8::from(show));
        assert_eq!(b.game.runner.hand.len(), usize::from(show));
        let looked = b.game.activity().events.iter().find_map(|e| match &e.fact {
            crate::Occurrence::Look {
                side: Runner,
                deck: Corp,
                ids,
                ..
            } => Some(ids.len()),
            _ => None,
        });
        assert_eq!(looked, (!show).then_some(3));
        assert_eq!(
            reveals(&b),
            if show {
                vec![id("project_atlas").unwrap()]
            } else {
                vec![]
            }
        );
    }
}

#[test]
fn declining_a_followup_keeps_the_guaranteed_reward_and_leaves_the_remote_untouched() {
    for print in [
        "data_breach",
        "mobius",
        "trick_shot",
        "aircheck",
        "carpe_diem",
        "direct_access",
    ] {
        let mut b = opening();
        let remote = install(&mut b, "project_atlas", "new");
        let hq = matches!(print, "aircheck" | "direct_access");
        let atlas = if hq {
            hand(&mut b, "project_atlas")
        } else {
            top(&mut b, "project_atlas")
        };
        start(&mut b, Runner);
        let card = launch(&mut b, print);
        if hq {
            answer(&mut b, Site("hq"));
        }
        b.finish_script(print, &[Answer(false)], &[]);
        let run = print != "carpe_diem";
        assert_eq!(b.game.this_turn.successful.len(), usize::from(run));
        assert!(has(
            if run {
                &b.game.runner.scored
            } else {
                &b.game.corp.deck
            },
            atlas
        ));
        assert!(installed(&b, remote));
        assert!(has(&b.game.runner.discard, card));
        assert_eq!(
            b.game.runner.credits,
            30 - cost(print) + if run { 0 } else { 4 }
        );
    }
}

#[test]
fn ending_a_failed_run_without_a_second_attempt_preserves_the_remaining_clicks() {
    for print in ["always_have_a_backup_plan", "s_dobrado"] {
        let mut b = runner();
        let target = hand(&mut b, "hostile_takeover");
        if print == "s_dobrado" {
            for _ in 0..2 {
                top(&mut b, "project_atlas");
                run(&mut b, "rd");
            }
            live(&mut b, "ice_wall", "hq");
        }
        live(&mut b, "ice_wall", "hq");
        ready(&mut b, Runner);
        let clicks = b.game.runner.clicks;
        resolve(&mut b, print, &[Site("hq"), Answer(false)]);
        assert!(
            !b.game
                .this_turn
                .successful
                .servers()
                .iter()
                .any(|s| s == "hq")
        );
        assert_eq!(b.game.runner.clicks, clicks - 1);
        assert!(has(&b.game.corp.hand, target));
    }
}

#[test]
fn reprise_runs_the_rd_just_opened_by_returning_its_ice() {
    let mut b = runner();
    top(&mut b, "project_atlas");
    run(&mut b, "rd");
    let wall = live(&mut b, "ice_wall", "rd");
    let agenda = top(&mut b, "project_atlas");
    ready(&mut b, Runner);
    launch(&mut b, "reprise");
    b.finish_script("reprise", &[], &[Card(wall), Answer(true), Site("rd")]);
    assert!(has(&b.game.corp.hand, wall));
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.runner.points, 4);
}

#[test]
fn reboot_replaces_archives_access_even_when_nothing_is_installed() {
    let mut b = runner();
    let agenda = discard(&mut b, "project_atlas");
    let heap = discard(&mut b, "sure_gamble");
    let card = launch(&mut b, "reboot");
    until(&mut b, |b| {
        matches!(
            b.game.prompt.map(|p| p.effect),
            Some(crate::Effect::RunInstruction(
                trace7_cards::selection::RunInstruction::InstallFacedown(_)
            ))
        )
    });
    let observed = b.game.observe(Runner, &b.game.actions()).unwrap();
    assert!(
        observed
            .offers
            .iter()
            .any(|o| o.mode.as_deref() == Some("decline") && o.answer.is_none())
    );
    b.finish_script("reboot", &[Mode("decline")], &[]);
    assert!(removed(&b, card));
    assert!(has(&b.game.runner.discard, heap));
    assert!(has(&b.game.corp.discard, agenda));
    assert_eq!(b.game.runner.points, 0);
}

#[test]
fn runner_may_decline_each_trash_reward_from_either_grip_or_stack() {
    for print in ["steelskin_scarring", "strike_fund"] {
        for deck in [false, true] {
            let mut b = runner();
            let card = if deck {
                top(&mut b, print)
            } else {
                hand(&mut b, print)
            };
            let mut copy = b.game.take(card).unwrap();
            copy.faceup = true;
            let n = b.game.runner.discard.len();
            b.game.runner.discard.push(copy);
            b.game
                .heap_batch(
                    n,
                    if deck {
                        crate::Location::Deck
                    } else {
                        crate::Location::Hand
                    },
                    Corp,
                )
                .unwrap();
            b.game.resolve_forced().unwrap();
            b.present();
            b.finish_script(print, &[Answer(false)], &[]);
            assert!(has(&b.game.runner.discard, card));
            assert!(b.game.runner.hand.is_empty());
            assert_eq!(b.game.runner.credits, 30);
        }
    }
}

#[test]
fn voluntary_tag_removal_leaves_the_unselected_tags_and_resolves_the_draw() {
    for print in ["lie_low", "lawyer_up"] {
        for n in 0..=2 {
            let mut b = runner();
            b.game.runner.tags = 3;
            launch(&mut b, print);
            if print == "lie_low" {
                answer(&mut b, Mode("remove-tags"));
            }
            answer(&mut b, Number(n));
            assert_eq!(b.game.runner.tags, 3 - n as u16);
            assert_eq!(
                b.game.runner.hand.len(),
                if print == "lie_low" { 0 } else { 3 }
            );
        }
    }
}

#[test]
fn mutual_favor_and_hostage_can_keep_a_found_copy_in_grip() {
    for (print, target, keep) in [
        ("mutual_favor", "corroder", Answer(false)),
        ("hostage", "kati_jones", Mode("decline")),
    ] {
        let mut b = runner();
        let t = top(&mut b, target);
        run(&mut b, "archives");
        resolve(&mut b, print, &[Card(t), keep]);
        assert!(has(&b.game.runner.hand, t));
        assert_eq!(b.game.runner.credits, 30 - cost(print));
    }
}

#[test]
fn declining_the_charge_on_hyperbaric_still_grants_the_install_discount() {
    let mut b = runner();
    let program = hand(&mut b, "hyperbaric");
    launch(&mut b, "rigging_up");
    b.finish_script("rigging_up", &[], &[Card(program), Answer(false)]);
    assert!(installed(&b, program));
    assert_eq!(piece(&b, program).power, 1);
    assert_eq!(
        b.game.runner.credits,
        30 - cost("rigging_up") - (cost("hyperbaric") - 3).max(0)
    );
}

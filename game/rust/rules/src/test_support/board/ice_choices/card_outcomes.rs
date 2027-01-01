//! Printed order and full clause outcomes from tests/engine/iceCardOutcomes.test.ts.
use super::triggers::complete;
use super::*;
use crate::{Kind, Phase, runner, view};
use serde_json::{Value, json};

fn displayed_rows(g: &Game) -> Vec<Value> {
    let mut board = view::view(g, Corp, &[]);
    let Value::Array(rows) = board["servers"][0]["ice"][0]["subs"].take() else {
        panic!("missing subroutine list")
    };
    rows
}

#[test]
fn printed_ice_lines_keep_their_printed_order_before_and_after_rez() {
    for id in trace7_catalog::prints().filter(|id| id.card().kind == Kind::Ice) {
        let printed: Vec<_> = id
            .card()
            .text
            .lines()
            .filter_map(|line| line.strip_prefix("[subroutine]").map(str::trim_start))
            .filter(|text| !text.is_empty())
            .collect();
        let mut g = table();
        let uid = put(&mut g, id.name(), "hq");
        for active in [false, true] {
            g.piece_mut(uid).unwrap().rezzed = active;
            let rows = displayed_rows(&g);
            let actual: Vec<_> = rows
                .iter()
                .filter(|r| r["granted"] != true)
                .map(|r| r["labelMessage"]["key"].as_str().unwrap())
                .collect();
            assert_eq!(actual, printed, "{} rezzed={active}", id.name());
        }
    }
}

#[test]
fn ablative_barrier_opens_the_archives_install_only_at_threat_three() {
    for points in [2, 3] {
        let mut g = table();
        let barrier = put(&mut g, "ablative_barrier", "hq");
        let wall = zone(&mut g, "palisade", "discard");
        g.runner.points = points;
        encounter(&mut g, barrier);
        g.rez(barrier, 0).unwrap();
        play(&mut g, |_, a| pick(a, wall).or_else(|| server(a, "rd")));
        assert_eq!(has(&g.server("rd").unwrap().ice, wall), points == 3);
        assert_eq!(has(&g.corp.discard, wall), points != 3);
    }
}

#[test]
fn bumi_trashes_the_hosted_trojan_on_rez_without_firing() {
    let mut g = table();
    let ice = put(&mut g, "bumi_1_0", "hq");
    let trojan = put(&mut g, "botulus", "");
    let other = put(&mut g, "cleaver", "");
    assert_eq!(g.piece(trojan).unwrap().host, Some(ice));
    encounter(&mut g, ice);
    g.rez(ice, 0).unwrap();
    play(&mut g, |_, a| pick(a, trojan));
    assert!(has(&g.runner.discard, trojan));
    assert!(has(&g.rig, other));
    assert!(g.run.as_ref().unwrap().subs.iter().all(|r| !r.fired));
}

#[test]
fn a_blanked_black_file_releases_the_point_win_at_the_same_decision() {
    use super::super::ice_rows::{approach, drive, restore};
    for manual in [false, true] {
        for points in [6, 7] {
            let mut g = table();
            let ice = put(&mut g, "klevetnik", "hq");
            let file = put(&mut g, "the_black_file", "");
            g.goal = 7;
            g.corp.points = points;
            g.manual_windows = [manual; 2];
            approach(&mut g, "hq");
            drive(
                &mut g,
                |g| g.actions().contains(&Action::Select(file)),
                |_, actions| {
                    actions
                        .iter()
                        .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == ice))
                        .cloned()
                },
            );
            let pass = decline(&g.actions()).unwrap();
            assert_eq!(g.side, Corp);
            for mut branch in [g.clone(), restore(&g)] {
                for record in [false, true] {
                    if record {
                        branch.begin_recording();
                    }
                    for blank in [false, true] {
                        let mut game = branch.clone();
                        let credits = game.runner.credits;
                        let command = if blank {
                            Action::Select(file)
                        } else {
                            pass.clone()
                        };
                        game.apply(command).unwrap();
                        assert_eq!(game.runner.credits, credits + if blank { 2 } else { 0 });
                        assert_eq!(game.suppressed(file), blank);
                        let won = blank && points == 7;
                        assert_eq!(game.winner, won.then_some(Corp));
                        assert_eq!(game.actions().is_empty(), won);
                        for seat in [Corp, Runner] {
                            let board = view::view(&game, seat, &[]);
                            assert_eq!(board["winner"], json!(won.then_some("corp")));
                            assert_eq!(board["corp"]["points"], points);
                            if !won && game.side == seat {
                                let projected = game
                                    .observe(seat, &game.actions())
                                    .unwrap()
                                    .corp
                                    .point_goal();
                                assert_eq!(projected.target, 7);
                                assert_eq!(projected.wins(7), blank);
                            } else {
                                assert!(game.observe(seat, &[]).is_err());
                            }
                        }
                        if won {
                            let outcome = game.outcome.as_ref().unwrap();
                            assert_eq!(outcome.detail, crate::Finish::Other);
                            assert_eq!((outcome.origin, outcome.receipt), (None, None));
                            let mut done = restore(&game);
                            done.settle().unwrap();
                            assert_eq!(done.runner.credits, credits + 2);
                            assert_eq!(done.reason.as_deref(), Some("points"));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn klevetnik_suppression_follows_the_installation_through_the_next_corp_turn() {
    let mut g = table();
    let ice = put(&mut g, "klevetnik", "hq");
    let card = put(&mut g, "daily_casts", "");
    encounter(&mut g, ice);
    g.rez(ice, 0).unwrap();
    play(&mut g, |_, a| pick(a, card));
    assert_eq!(g.runner.credits, 32);
    let source = crate::Source::from(g.piece(ice).unwrap());
    assert_eq!(g.temporary_suppression(card), Some((source, g.serial + 1)));
    let status = |g: &Game, seat| {
        let face = view::view(g, seat, &[]);
        let target = face["rig"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["uid"] == g.uid(card))
            .unwrap();
        target["suppressed"].clone()
    };
    g.trash(ice).unwrap();
    play(&mut g, |_, _| None);
    let mut g = super::super::ice_rows::restore(&g);
    let receipt_source = |g: &Game| {
        view::stats::sample(g)
            .into_iter()
            .find(|s| s.card.uid == card)
            .unwrap()
            .suppressed_by
    };
    assert_eq!(receipt_source(&g), Some(source));
    for seat in [Corp, Runner] {
        assert_eq!(
            status(&g, seat),
            json!({"source":"klevetnik","until":"nextCorpTurn"})
        );
    }
    g.serial += 1;
    g.active = Corp;
    for seat in [Corp, Runner] {
        assert_eq!(
            status(&g, seat),
            json!({"source":"klevetnik","until":"corpTurn"})
        );
    }
    let mut expired = g.clone();
    expired.serial += 1;
    assert!(!expired.suppressed(card));
    assert_eq!(receipt_source(&expired), None);
    assert_eq!(status(&expired, Runner), Value::Null);
    g.return_to_hand(card).unwrap();
    runner::install_free(&mut g, card).unwrap();
    play(&mut g, |_, _| None);
    assert!(!g.suppressed(card));
    assert_eq!(receipt_source(&g), None);
    assert_eq!(status(&g, Runner), Value::Null);
}

#[test]
fn a_blanked_draw_filter_neither_interrupts_nor_exposes_the_next_card() {
    let mut g = table();
    let ice = put(&mut g, "klevetnik", "hq");
    let source = put(&mut g, "the_class_act", "");
    encounter(&mut g, ice);
    g.rez(ice, 0).unwrap();
    play(&mut g, |_, a| pick(a, source));
    let mut g = super::super::ice_rows::restore(&g);
    assert!(g.suppressed(source));
    let top = g.runner.deck[0].uid;
    let next = g.runner.deck[1].uid;
    g.begin_recording();
    g.draw(Runner, 1).unwrap();
    assert!(g.prompt.is_none());
    assert!(has(&g.runner.hand, top));
    assert_eq!(g.runner.deck[0].uid, next);
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Look { .. }))
    );
    // Once the next Corp turn ends, the first draw is private and filtered again.
    g.serial += 2;
    g.begin_recording();
    g.draw(Runner, 1).unwrap();
    assert!(matches!(
        g.prompt.as_ref().map(|p| p.effect),
        Some(crate::Effect::BottomBeforeDraw(1))
    ));
    assert!(g.actions().contains(&Action::Select(next)));
    assert!(view::view(&g, Corp, &[]).get("pickHintMessage").is_none());
}

#[test]
fn ansel_and_trebuchet_trash_hardware_but_only_trebuchet_adds_bad_publicity() {
    for name in ["ansel_1_0", "trebuchet"] {
        let mut g = table();
        let hardware = put(&mut g, "pennyshaver", "");
        let ice = rez(&mut g, name, "hq");
        assert_eq!(g.bad_pub, if name == "trebuchet" { 1 } else { 0 });
        encounter(&mut g, ice);
        first(&mut g, ice, 0);
        assert!(has(&g.runner.discard, hardware), "{name}");
    }
}

#[test]
fn ansel_selects_a_facedown_card_without_naming_it_before_trash() {
    let (mut g, ice) = setup("ansel_1_0", 0);
    let hidden = put(&mut g, "unity", "");
    let other = put(&mut g, "daily_casts", "");
    g.piece_mut(hidden).unwrap().faceup = false;
    let mut offered = false;
    row(&mut g, ice, 0, |g, a| {
        assert_eq!(g.side, Corp);
        let choice = pick(a, hidden).expect("offered facedown card");
        let display = view::action(g, &choice);
        assert_eq!(display["card"], g.uid(hidden));
        assert!(display.get("id").is_none(), "{display}");
        assert!(
            !display["labelMessage"]
                .to_string()
                .to_lowercase()
                .contains("unity")
        );
        offered = true;
        Some(choice)
    });
    assert!(offered);
    assert!(g.runner.discard.iter().any(|p| p.uid == hidden && p.faceup));
    assert!(has(&g.rig, other));
}

#[test]
fn ansel_charges_for_an_outer_install_while_mycoweb_waives_the_fee() {
    for (name, index, cost) in [("ansel_2_0", 2, 1), ("mycoweb", 0, 0)] {
        let (mut g, ice) = setup(name, 0);
        let inner = put(&mut g, "tithe", "rd");
        let wall = zone(&mut g, "palisade", "discard");
        row(&mut g, ice, index, |_, a| {
            pick(a, wall)
                .or_else(|| server(a, "rd"))
                .or_else(|| decline(a))
        });
        assert_eq!(ids(&g.server("rd").unwrap().ice), [inner, wall]);
        assert_eq!(g.corp.credits, 30 - cost);
    }
}

#[test]
fn biawak_can_trash_a_program_or_end_an_empty_run() {
    for installed in [true, false] {
        let (mut g, ice) = setup("biawak", 0);
        let target = installed.then(|| put(&mut g, "cleaver", ""));
        row(&mut g, ice, 0, |_, a| match target {
            Some(uid) => pick(a, uid).or(Some(Action::Encounter(Choice::TrashProgram))),
            None => Some(Action::Encounter(Choice::EndRun)),
        });
        assert_eq!(ended(&g), !installed);
        if let Some(uid) = target {
            assert!(has(&g.runner.discard, uid));
        }
    }
}

#[test]
fn doomscroll_counts_its_own_tag_towards_conditional_damage() {
    for tags in [0, 1] {
        let mut g = table();
        g.runner.tags = tags;
        for _ in 0..3 {
            add(&mut g, "sure_gamble");
        }
        rez(&mut g, "doomscroll", "hq");
        complete(&mut g, "hq", |_, _| None);
        assert_eq!(g.runner.tags, tags + 1);
        assert_eq!(g.runner.hand.len(), if tags == 0 { 2 } else { 0 });
        assert!(g.winner.is_none());
    }
}

#[test]
fn funhouse_only_avoids_the_tag_when_all_four_credits_are_paid() {
    for credits in [3, 4] {
        let (mut g, ice) = setup("funhouse", 0);
        g.runner.credits = credits;
        row(&mut g, ice, 0, |_, _| {
            Some(Action::Encounter(Choice::Pay(4)))
        });
        assert_eq!(g.runner.credits, if credits == 4 { 0 } else { 3 });
        assert_eq!(g.runner.tags, u16::from(credits < 4));
    }
}

#[test]
fn gold_farmer_charges_for_each_unbroken_row() {
    for credits in [5, 6] {
        let mut g = table();
        g.runner.credits = credits;
        rez(&mut g, "gold_farmer", "hq");
        complete(&mut g, "hq", |_, a| {
            a.iter()
                .find(|a| matches!(a, Action::Encounter(Choice::Pay(3))))
                .cloned()
        });
        assert_eq!(!g.this_turn.successful.is_empty(), credits == 6);
        assert_eq!(g.runner.credits, if credits == 6 { 0 } else { 2 });
    }
}

#[test]
fn all_three_lycian_subtypes_drain_trash_then_pay_and_end_the_run() {
    let mut g = table();
    let program = put(&mut g, "leech", "");
    let ice = put(&mut g, "lycian_multi_munition", "hq");
    g.rez(ice, 0).unwrap();
    play(&mut g, |_, _| Some(Action::CorpChoice(Order::GainTypes(7))));
    complete(&mut g, "hq", |_, _| None);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.runner.credits, 29);
    assert!(has(&g.runner.discard, program));
    assert_eq!(g.corp.credits, 31);
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn threat_four_enables_n_pot_and_starlit_knight_snapshots_the_entering_tag_count() {
    for points in [3, 4] {
        let (mut g, ice) = setup("n_pot", 0);
        g.corp.points = points;
        first(&mut g, ice, 2);
        assert_eq!(ended(&g), points == 4);
        for tags in [0, 1] {
            let mut h = table();
            for print in ["send_a_message", "greenmail"]
                .into_iter()
                .take(if points == 4 { 2 } else { 1 })
            {
                let uid = add(&mut h, print);
                let mut p = h.take(uid).unwrap();
                p.faceup = true;
                h.corp.points += p.id.card().points.unwrap();
                h.corp.scored.push(p);
            }
            assert_eq!(h.corp.points, points);
            h.runner.tags = tags;
            rez(&mut h, "starlit_knight", "hq");
            let extra = points == 4 && tags > 0;
            let mut seen = false;
            complete(&mut h, "hq", |g, _| {
                if g.phase == Phase::Run && g.run.as_ref().unwrap().phase == Window::EncounterIce {
                    seen = true;
                    let rows = displayed_rows(g);
                    let labels: Vec<_> = rows
                        .iter()
                        .map(|r| r["labelMessage"]["key"].as_str().unwrap())
                        .collect();
                    assert_eq!(
                        &labels[..2],
                        ["Give the Runner 1 tag.", "Give the Runner 1 tag."]
                    );
                    assert_eq!(
                        &labels[2..],
                        if extra { &["End the run."][..] } else { &[] }
                    );
                }
                None
            });
            assert!(seen);
            assert_eq!(h.runner.tags, tags + 2);
            assert_eq!(!h.this_turn.successful.is_empty(), !extra);
        }
    }
}

#[test]
fn piranhas_compares_hand_sizes_after_draw_and_damage_and_allows_ties() {
    for size in [1, 2] {
        let mut g = table();
        for _ in 0..size {
            add(&mut g, "sure_gamble");
        }
        rez(&mut g, "piranhas", "hq");
        complete(&mut g, "hq", |_, a| {
            a.contains(&Action::Answer(true))
                .then_some(Action::Answer(true))
        });
        assert_eq!(g.corp.hand.len(), 1);
        assert_eq!(g.runner.hand.len(), size - 1);
        assert_eq!(!g.this_turn.successful.is_empty(), size == 2);
    }
}

#[test]
fn sorocaban_blade_can_trash_hardware_then_a_program_in_separate_encounters() {
    let mut g = table();
    let hardware = put(&mut g, "docklands_pass", "");
    let program = put(&mut g, "leech", "");
    rez(&mut g, "sorocaban_blade", "hq");
    complete(&mut g, "hq", |_, _| None);
    assert!(has(&g.runner.discard, hardware));
    assert!(has(&g.rig, program));
    complete(&mut g, "hq", |_, _| None);
    assert!(has(&g.runner.discard, program));
}

#[test]
fn wave_counts_itself_and_remote_rezzed_harmonics_but_not_unrezzed_copies() {
    let mut g = table();
    let ice = rez(&mut g, "wave", "hq");
    rez(&mut g, "echo", "rd");
    put(&mut g, "echo", "archives");
    encounter(&mut g, ice);
    first(&mut g, ice, 0);
    assert_eq!(g.corp.credits, 32);
}

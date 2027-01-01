//! Switching the physical card in an occupied run position.
use super::*;
use crate::{run::Window, view};

fn start_at(b: &mut Board, window: &'static str) {
    act(b, Runner);
    b.hold(Corp, window);
    b.run("rd");
    through(b, |b| {
        b.game.window() == Some(window) && b.game.side == Corp
    });
}

fn exchange(b: &mut Board, source: Uid, old: Uid, new: Uid) {
    // Exercise both saved selectors, even when only one slot is legal.
    let manual = std::mem::replace(&mut b.game.manual_windows[Corp as usize], true);
    explicit(
        b,
        Action::Ability {
            uid: source,
            index: 0,
        },
    );
    explicit(b, Action::Select(old));
    explicit(b, Action::Select(new));
    b.game.manual_windows[Corp as usize] = manual;
}

fn passed_by_rule(b: &Board, card: Uid) {
    assert!(has(&b.game.runner.discard, card));
    assert!(
        b.game.activity().events.iter().any(
            |e| matches!(e.fact,Occurrence::Trash{card:source,by:None,..} if source.uid==card)
        )
    );
}

#[test]
fn replacing_inner_ice_trashes_the_trojan_without_moving_the_runner() {
    let mut b = table();
    hold_agendas(&mut b, "project_yagi_uda", 1, 1);
    let source = b.game.corp.scored[0].uid;
    let inner = live(&mut b, "tithe", "rd");
    let trojan = hosted(&mut b, "pichacao", inner);
    assert_eq!(piece(&b, trojan).host, Some(inner));
    let outer = live(&mut b, "palisade", "rd");
    let incoming = hand(&mut b, "whitespace");
    start_at(&mut b, "approach-ice");
    exchange(&mut b, source, inner, incoming);
    passed_by_rule(&b, trojan);
    explicit(&mut b, Action::Answer(false));
    let run = b.game.run.as_ref().unwrap();
    assert_eq!((run.ice, run.position), (Some(outer), 2));
    let ice = &b.game.server("rd").unwrap().ice;
    assert_eq!([ice[0].uid, ice[1].uid], [incoming, outer]);
}

#[test]
fn a_facedown_replacement_cannot_inherit_the_encounter_by_returning_to_its_slot() {
    for window in ["encounter-ice", "movement"] {
        for same in [false, true] {
            let mut b = table();
            hold_agendas(&mut b, "project_yagi_uda", 1, 2);
            let source = b.game.corp.scored[0].uid;
            let old = live(&mut b, "palisade", "rd");
            let first = hand(&mut b, "tithe");
            let other = hand(&mut b, "whitespace");
            start_at(&mut b, "encounter-ice");
            let run = b.game.run.as_mut().unwrap();
            run.subs[0].fired = true;
            if window == "movement" {
                run.phase = Window::Movement;
            }
            let original = b.game.uid(old);
            assert_eq!(view::view(&b.game, Runner, &[])["run"]["ice"], original);
            exchange(&mut b, source, old, first);
            explicit(&mut b, Action::Answer(false));
            let second = if same { old } else { other };
            exchange(&mut b, source, first, second);
            explicit(&mut b, Action::Answer(false));
            let run = b.game.run.as_ref().unwrap();
            assert_eq!(run.position, 1);
            assert_eq!(
                run.replacement_ice,
                Some(crate::Source::from(piece(&b, second)))
            );
            assert_eq!(
                run.ice_ahead(&b.game),
                usize::from(window == "encounter-ice")
            );
            assert_eq!(b.game.server("rd").unwrap().ice[0].uid, second);
            for seat in [Corp, Runner] {
                let v = view::view(&b.game, seat, &[]);
                assert!(
                    v["run"].get("ice").is_none(),
                    "{window} {same} {seat:?} {:?}",
                    v["run"]
                );
                let face = &v["servers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|s| s["id"] == "rd")
                    .unwrap()["ice"][0];
                assert_eq!(face["uid"], b.game.uid(second));
                assert_ne!(face["uid"], original);
                if seat == Runner {
                    assert!(face.get("id").is_none());
                } else {
                    assert!(face.get("iceTypes").is_none());
                    let subs = face["subs"].as_array().unwrap();
                    assert!(
                        !subs.is_empty()
                            && subs
                                .iter()
                                .all(|s| s["fired"] != true && s["broken"] != true)
                    );
                }
            }
        }
    }
}

#[test]
fn a_root_swap_counts_as_an_install_for_tranquility_home_grid() {
    let mut b = table();
    hold_agendas(&mut b, "project_yagi_uda", 1, 1);
    let source = b.game.corp.scored[0].uid;
    let grid = install(&mut b, "tranquility_home_grid", "new");
    let remote = site(&b, grid);
    let nico = live(&mut b, "nico_campaign", &remote);
    b.game.rez(grid, 0).unwrap();
    b.game.settle().unwrap();
    let replacement = hand(&mut b, "greenmail");
    b.game.this_turn.installed_roots.clear();
    act(&mut b, Runner);
    b.hold(Corp, "initiation");
    b.run(&remote);
    through(&mut b, |b| b.game.side == Corp);
    let before = b.game.corp.credits;
    exchange(&mut b, source, nico, replacement);
    pick(&mut b, "gain");
    identity::boolean(&mut b, false);
    assert_eq!(b.game.corp.credits, before + 2);
    assert_eq!(site(&b, replacement), remote);
    assert!(has(&b.game.corp.hand, nico));
}

#[test]
fn a_displaced_encounter_still_passes_the_incoming_ice_for_into_the_depths() {
    let mut b = table();
    hold_agendas(&mut b, "project_yagi_uda", 1, 1);
    let source = b.game.corp.scored[0].uid;
    let old = live(&mut b, "palisade", "rd");
    let replacement = hand(&mut b, "tithe");
    top(&mut b, "hedge_fund");
    let event = hand(&mut b, "into_the_depths");
    act(&mut b, Runner);
    b.game.runner.credits = 1;
    b.hold(Corp, "encounter-ice");
    identity::choose(&mut b, event);
    pick(&mut b, "rd");
    through(&mut b, |b| {
        b.game.window() == Some("encounter-ice") && b.game.side == Corp
    });
    exchange(&mut b, source, old, replacement);
    b.hold(Corp, "movement");
    choose_action(&mut b, Action::Answer(false));
    through(&mut b, |b| b.game.window() == Some("movement"));
    let run = b.game.run.as_ref().unwrap();
    assert!(run.subs.is_empty());
    assert_eq!((run.ice, run.passed), (Some(replacement), 1));
    assert_eq!(b.game.runner_state.this_turn.encounter_count, 1);
    assert!(has(&b.game.corp.hand, old));
    let v = view::view(&b.game, Corp, &[]);
    let face = &v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "rd")
        .unwrap()["ice"][0];
    assert_eq!(face["id"], "tithe");
    let labels: Vec<_> = piece(&b, replacement)
        .id
        .card()
        .text
        .lines()
        .filter_map(|line| line.strip_prefix("[subroutine]").map(str::trim_start))
        .collect();
    let displayed: Vec<_> = face["subs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|sub| sub["labelMessage"]["key"].as_str().unwrap())
        .collect();
    assert!(!labels.is_empty());
    assert_eq!(displayed, labels);
    during(&mut b, |a| a["mode"] == "gain-4-credits");
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 4);
    assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
}

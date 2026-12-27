use super::*;
use crate::corp_extra::orders::Choice as Order;

// Borealis:425
#[test]
fn raindrops_counts_six_resolved_rows_including_a_mutual_copy_chain() {
    ruling!(
        [733, 734],
        "Raindrops counts nested subroutine calls, including a mutual chain (Ravana fixture)"
    );
    let mut b = fixture(Runner);
    let outer = live(&mut b, "ravana_1_0", "hq");
    let donor = live(&mut b, "ravana_1_0", "rd");
    let stop = live(&mut b, "eli_1_0", "archives");
    deck(&mut b, "sure_gamble", 8);
    launch(&mut b, "raindrops_cut_stone");
    let mut chain = [donor, outer, donor, outer, stop].into_iter();
    for _ in 0..56 {
        if done(&b) {
            break;
        }
        if b.game.actions().contains(&Action::Select(stop)) {
            exact(
                &mut b,
                Action::Select(chain.next().expect("more than six calls")),
            );
        } else if b
            .game
            .actions()
            .contains(&Action::Encounter(AccessChoice::Sub(0)))
        {
            exact(&mut b, Action::Encounter(AccessChoice::Sub(0)));
        } else {
            step(&mut b, &[Site("hq")]);
        }
    }
    assert!(done(&b) && chain.next().is_none());
    assert_eq!((b.game.runner.hand.len(), b.game.runner.credits), (6, 22));
}

// Borealis:563
#[test]
fn firing_archived_ice_keeps_the_server_without_creating_an_encounter_or_a_pass() {
    ruling!(
        [801, 802, 803, 804, 805, 806],
        "Nanisivik uses inactive ice in Archives without a pass or position (Knowledge Seeker, Tributary and X fixtures)"
    );
    // The two synthetic riders use actual printed rows. Inazuma changes
    // jack-out permission, while Wave counts only active Harmonic ice.
    for print in [
        "knowledge_seeker",
        "tributary",
        "bran_1_0",
        "drafter",
        "inazuma",
        "wave",
    ] {
        let mut b = fixture(Runner);
        let ice = archived(&mut b, print);
        edit(&mut b, ice).faceup = false;
        let candidate = hand(&mut b, "palisade");
        let grid = live(&mut b, "nanisivik_grid", "rd");
        top(&mut b, "hedge_fund");
        complete(&mut b, &[]);
        b.run("rd");
        let row = Action::CorpChoice(Order::Subroutine(u16::from(print == "inazuma")));
        let mut fired = false;
        let mut prevented = false;
        for _ in 0..48 {
            if done(&b) {
                break;
            }
            if let Some(r) = b.game.run.as_ref() {
                assert_eq!(r.server, "rd");
                assert_eq!(r.passed, 0);
                prevented |= r.jack_locked();
            }
            if b.game.actions().contains(&row) {
                fired = true;
                exact(&mut b, row.clone());
                continue;
            }
            if print == "tributary" {
                assert!(choose_preferred(&b, &[Site("archives")]).is_none());
            }
            step(
                &mut b,
                &[
                    Card(ice),
                    Card(candidate),
                    Site("hq"),
                    Card(grid),
                    Branch(false),
                ],
            );
        }
        assert!(fired && done(&b), "{print}");
        assert_eq!(b.game.runner_state.encounter_count, 0);
        match print {
            "knowledge_seeker" => assert_eq!(piece(&b, ice).virus, 0),
            "tributary" => assert_eq!(site(&b, candidate), "hq"),
            "bran_1_0" => assert!(has(&b.game.corp.hand, candidate)),
            "drafter" => assert!(has(&b.game.corp.hand, ice)),
            "inazuma" => assert!(prevented),
            "wave" => assert_eq!(b.game.corp.credits, 20),
            _ => unreachable!(),
        }
    }
}

// Borealis:638
#[test]
fn firing_a_trashed_row_recomputes_live_modifiers_and_never_reapproaches_new_outer_ice() {
    ruling!(
        [820, 821, 822, 823],
        "ZATO removes the original object before evaluating live modifiers or installing new outer ice (Meridian, X, Ob fixtures)"
    );
    for print in ["meridian", "wave"] {
        let mut b = fixture(Runner);
        let grid = live(&mut b, "zato_city_grid", "new");
        let remote = site(&b, grid);
        let ice = live(&mut b, print, &remote);
        complete(&mut b, &[]);
        let added = hand(&mut b, "palisade");
        b.run(&remote);
        for _ in 0..40 {
            if done(&b) {
                break;
            }
            if b.game.prompt.is_some_and(|p| p.source == ice) {
                exact(&mut b, Action::Answer(false));
            } else {
                step(&mut b, &[Want::Sub(0), Card(grid), Branch(true)]);
            }
            if has(&b.game.corp.discard, ice) && !installed(&b, added) {
                b.game.install_corp(added, remote.clone(), 0).unwrap();
                b.game.rez(added, 0).unwrap();
                settle(&mut b);
            }
        }
        assert!(done(&b));
        assert_eq!(b.game.runner_state.encounter_count, 1);
        assert!(piece(&b, added).rezzed);
        assert_eq!(
            b.game.corp.credits,
            if print == "meridian" { 24 } else { 20 }
        );
        assert_eq!(successful(&b, &remote), print != "meridian");
        assert!(has(&b.game.corp.discard, ice));
    }
}

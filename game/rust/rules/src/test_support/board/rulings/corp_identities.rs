//! Identity timing rulings. Use real cards to reproduce synthetic prevention,
//! terminal and host restrictions from the reference suite.
use super::super::identity::{deal, turn};
use super::{corp_agendas::setup, corp_assets::accept, *};
use crate::corp_extra::orders::Choice;

#[test]
fn restoring_humanity_and_lat_compare_the_hands_after_each_discard() {
    ruling!(
        [374, 512, 513],
        "Jinteki and Lat check hand and Archives after the discard step"
    );
    let mut b = table();
    identity(&mut b, "jinteki_restoring_humanity");
    identity(&mut b, "lat_ethical_freelancer");
    roots::start(&mut b);
    for _ in 0..3 {
        exact(&mut b, Action::Credit);
    }
    exact(&mut b, Action::EndTurn);
    assert_eq!(b.game.corp.credits, 8);
    b.choose_index(0, None);
    assert_eq!(b.game.corp.credits, 9);
    assert!(!b.game.corp.discard[0].faceup);
    turn(&mut b, Runner);
    exact(&mut b, Action::Draw);
    for _ in 0..3 {
        exact(&mut b, Action::Credit);
    }
    exact(&mut b, Action::EndTurn);
    b.choose_index(0, None);
    assert_eq!(b.game.runner.hand.len(), 5);
    let yes = accept(&b).unwrap_or(0);
    b.choose_index(yes, None);
    assert_eq!(b.game.runner.hand.len(), 6);
    assert_eq!(b.game.active, Corp);
}

#[test]
fn mirrormorph_cannot_rez_before_the_bonus_or_refund_a_terminal_action() {
    ruling!(
        [382, 825],
        "MirrorMorph bonus has no intervening rez and terminal plays end the action phase (fixture)"
    );
    for terminal in [false, true] {
        let mut b = deal("rules", "mirrormorph_endless_iteration", "starter");
        let calvin = hand(&mut b, "calvin_b4l3y");
        let ipo = hand(&mut b, "ipo");
        roots::start(&mut b);
        if terminal {
            b.game.corp.credits = 8;
        }
        exact(&mut b, Action::Credit);
        exact(&mut b, Action::Draw);
        choose(&mut b, if terminal { ipo } else { calvin });
        let action = Action::CorpChoice(Choice::Different);
        if terminal {
            assert!(!b.game.actions().contains(&action));
            let credits = b.game.corp.credits;
            exact(&mut b, Action::CorpChoice(Choice::Gain(1)));
            assert_eq!(b.game.corp.clicks, 0);
            assert_eq!(b.game.corp.credits, credits + 1);
        } else {
            exact(&mut b, action);
            assert_eq!(b.game.corp.clicks, 1);
            let menu = b.game.actions();
            assert!(!menu.contains(&Action::Advance(calvin)));
            assert!(!menu.iter().any(|a| matches!(a, Action::Rez { .. })));
        }
    }
}

#[test]
fn hoshiko_flips_only_after_a_real_access() {
    ruling!(
        [400],
        "fresh Hoshiko starts front and running empty Archives does not flip her (fixture)"
    );
    let mut b = table();
    identity(&mut b, "hoshiko_shiro_untold_protagonist");
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    turn(&mut b, Runner);
    assert_eq!(b.game.runner.identity.face, 0);
    b.run("archives");
    turn(&mut b, Corp);
    assert_eq!(b.game.runner.identity.face, 0);
    turn(&mut b, Runner);
    top(&mut b, "hedge_fund");
    b.run("rd");
    resolve(&mut b, |_, _| None);
    turn(&mut b, Corp);
    assert_eq!(b.game.runner.identity.face, 1);
}

#[test]
fn restoring_earth_station_purges_the_entire_other_remote() {
    ruling!(
        [444],
        "restoring Earth Station game-trashes every other remote including ice (fixture)"
    );
    let mut b = setup(Runner);
    identity(&mut b, "earth_station_sea_headquarters");
    let kept = install(&mut b, "nico_campaign", "new");
    play(&mut b, "employee_strike");
    finish(&mut b);
    let other = live(&mut b, "nanoetching_matrix", "new");
    let server = site(&b, other);
    let ice = live(&mut b, "tithe", &server);
    b.game.begin_recording();
    let scored = hand(&mut b, "offworld_office");
    b.game.award(scored, Corp).unwrap();
    settle(&mut b);
    let key = site(&b, kept);
    exact(&mut b, Action::CorpChoice(Choice::KeepRemote(key)));
    assert!(installed(&b, kept));
    assert!(b.game.server(&server).is_none());
    for target in [other, ice] {
        assert!(has(&b.game.corp.discard, target));
        assert!(b.game.activity().events.iter().any(
            |e| matches!(&e.fact,crate::Occurrence::Trash{card,by:None,..} if card.uid==target)
        ));
    }
}

#[test]
fn zahya_counts_both_accesses_to_one_copy_before_a_failed_run() {
    ruling!(
        [465, 466],
        "Zahya counts repeated accesses to the same card on an unsuccessful run"
    );
    let mut b = setup(Runner);
    identity(&mut b, "zahya_sadeghi_versatile_smuggler");
    let target = install(&mut b, "pad_campaign", "new");
    live(&mut b, "vanilla", "hq");
    for _ in 0..2 {
        live(&mut b, "otoroshi", "hq");
    }
    start_run(&mut b, "hq");
    resolve(&mut b, |b, a| {
        card(b, a, target).or_else(|| {
            b.game.actions().iter().position(|x| {
                matches!(
                    x,
                    Action::CorpChoice(Choice::Amount(0))
                        | Action::Runner(runner::Choice::Confirm(true))
                )
            })
        })
    });
    assert!(b.game.successful.is_empty());
    assert!(installed(&b, target));
    assert_eq!(b.accesses.len(), 2);
    assert_eq!(b.game.runner.credits, 7);
}

fn offer_swap(b: &mut Board, a: Uid, c: Uid) {
    b.game.begin_recording();
    runner::notify(&mut b.game, crate::Event::Scored).unwrap();
    settle(b);
    for uid in [a, c] {
        let pick = Action::Runner(runner::Choice::Pick(uid));
        if !b.game.actions().contains(&pick) {
            // A sole second target can already have been committed.
            assert_eq!(uid, c);
            break;
        }
        exact(b, pick);
    }
}

#[test]
fn tao_moves_the_runner_and_identifies_the_two_physical_ice() {
    ruling!([479], "Tāo moves the Runner with the encountered ice");
    let mut b = setup(Runner);
    identity(&mut b, "tao_salonga_telepresence_magician");
    let ice = live(&mut b, "tithe", "rd");
    let next = install(&mut b, "palisade", "hq");
    start_run(&mut b, "rd");
    b.hold(Runner, "encounter-ice");
    settle(&mut b);
    assert_eq!(
        b.game.run.as_ref().unwrap().phase,
        run::Window::EncounterIce
    );
    offer_swap(&mut b, ice, next);
    let r = b.game.run.as_ref().unwrap();
    assert_eq!((r.server.as_str(), r.ice, r.position), ("hq", Some(ice), 1));
    assert!(b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::IceSwap{side:Runner,from} if from[0].card.uid==ice&&from[1].card.uid==next)));
}

#[test]
fn only_a_proven_rezzed_bioroid_can_replace_taos_hosted_ice() {
    ruling!(
        [480],
        "Tāo must prove ice is a legal bioroid for the new host (Awakening Center fixture)"
    );
    let mut b = setup(Corp);
    identity(&mut b, "tao_salonga_telepresence_magician");
    let host = live(&mut b, "awakening_center", "new");
    let valid = live(&mut b, "ansel_1_0", "hq");
    install(&mut b, "ansel_1_0", "rd");
    live(&mut b, "tithe", "archives");
    let inside = hand(&mut b, "ansel_1_0");
    let key = format!("host/{}", b.game.uid(host));
    b.game.install_corp(inside, key, 0).unwrap();
    settle(&mut b);
    finish(&mut b);
    assert_eq!(piece(&b, inside).host, Some(host));
    score(&mut b, "offworld_office");
    let mut second = false;
    resolve(&mut b, |b, a| {
        if second {
            let picks = a
                .iter()
                .filter_map(|x| x["card"].as_str())
                .collect::<Vec<_>>();
            assert_eq!(picks, [b.game.uid(valid)]);
            second = false;
            return card(b, a, valid);
        }
        if let Some(i) = card(b, a, inside) {
            second = true;
            return Some(i);
        }
        accept(b)
    });
    assert_eq!(piece(&b, valid).host, Some(host));
    assert!(piece(&b, valid).rezzed);
    assert_eq!(site(&b, inside), "hq");
}

#[test]
fn reality_plus_waits_for_the_first_tag_actually_taken() {
    ruling!(
        [528, 554, 555],
        "Reality Plus waits for a tag actually taken, including Public Trail (fixture)"
    );
    let mut b = setup(Corp);
    identity(&mut b, "nbn_reality_plus");
    b.game.runner_state.tag_shield = Some((b.game.serial, 1));
    b.game.tag(1).unwrap();
    settle(&mut b);
    assert_eq!((b.game.corp.credits, b.game.runner.tags), (5, 0));
    b.game.successful_last_turn = true;
    b.game.runner.credits = 0;
    let trail = play(&mut b, "public_trail");
    resolve(&mut b, |b, a| {
        a.iter()
            .position(|v| v["mode"] == "gain")
            .or_else(|| accept(b))
    });
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(
        b.game.corp.credits,
        7 - piece(&b, trail).id.card().cost.unwrap()
    );
}

#[test]
fn built_to_last_can_reward_a_second_advance_from_zero_on_the_same_copy() {
    ruling!(
        [540, 542],
        "Built to Last rewards each advance from zero, never consecutive advances (fixture)"
    );
    let mut b = setup(Corp);
    identity(&mut b, "weyland_consortium_built_to_last");
    let target = install(&mut b, "offworld_office", "new");
    for n in [1, 2, 1, 2, 3] {
        edit(&mut b, target).advancement = n - 1;
        b.game.complete_advance(target).unwrap();
        settle(&mut b);
    }
    assert_eq!(b.game.corp.credits, 9);
}

#[test]
fn sabotage_keeps_the_batch_private_and_handles_empty_zones() {
    ruling!(
        [595, 599, 600, 601, 602],
        "sabotage commits HQ choices without deck previews and exhausts both sources if necessary"
    );
    for (hq, rd) in [(1, 1), (0, 1), (1, 3), (3, 1)] {
        let mut b = setup(Runner);
        install(&mut b, "demolisher", "");
        b.game.corp.hand.truncate(hq);
        b.game.corp.deck.truncate(rd);
        let id = b.game.runner.identity.uid;
        runner::resource::resolve_effect(&mut b.game, id, trace7_cards::Response::Sabotage(2))
            .unwrap();
        settle(&mut b);
        resolve(&mut b, |b, a| {
            assert!(b.game.corp.discard.is_empty());
            assert!(
                a.iter().filter_map(|x| x["card"].as_str()).all(|u| b
                    .game
                    .corp
                    .hand
                    .iter()
                    .any(|p| b.game.uid(p.uid) == u))
            );
            if rd == 1 {
                b.game
                    .actions()
                    .iter()
                    .position(|x| {
                        matches!(
                            x,
                            Action::Runner(runner::Choice::Resource(
                                runner::resource::Choice::Decline
                            ))
                        )
                    })
                    .or(Some(0))
            } else {
                Some(0)
            }
        });
        assert_eq!(b.game.corp.discard.len(), (hq + rd).min(2));
        assert!(b.game.corp.discard.iter().all(|p| !p.faceup));
        assert_eq!(b.game.runner.credits, 5);
    }
}

#[test]
fn the_mark_survives_suppression_but_cannot_be_gained_midturn_or_carried_over() {
    ruling!(
        [626, 627, 628, 629],
        "mark lasts exactly the turn independent of which cards remain"
    );
    let mut b = table();
    let print = "nyusha_sable_sintashta_symphonic_prodigy";
    identity(&mut b, print);
    roots::start(&mut b);
    turn(&mut b, Runner);
    let mark = b.game.runner_state.mark.clone().unwrap();
    identity(&mut b, "lat_ethical_freelancer");
    assert_eq!(b.game.runner_state.mark.as_ref(), Some(&mark));
    identity(&mut b, print);
    assert_eq!(b.game.runner_state.mark.as_ref(), Some(&mark));
    turn(&mut b, Corp);
    assert!(b.game.runner_state.mark.is_none());
    assert_eq!(b.game.runner.clicks, 0);
    let mut b = table();
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    turn(&mut b, Runner);
    identity(&mut b, print);
    assert!(b.game.runner_state.mark.is_none());
}

#[test]
fn pravdivost_advances_the_accessed_trap_after_the_last_paid_window() {
    ruling!(
        [693, 694, 695],
        "Pravdivost can improve the approached trap after all paid and jack-out windows"
    );
    let mut b = setup(Runner);
    let target = install(&mut b, "chekist_scion", "new");
    identity(&mut b, "pravdivost_consulting_political_solutions");
    let server = site(&b, target);
    start_run(&mut b, &server);
    resolve(&mut b, |b, a| {
        if b.game.run.is_some() && !b.game.successful.is_empty() {
            assert!(
                !a.iter()
                    .any(|v| matches!(v["kind"].as_str(), Some("jack-out" | "ability" | "rez")))
            );
            return card(b, a, target).or_else(|| accept(b));
        }
        None
    });
    assert_eq!(b.game.runner.tags, 2);
}

#[test]
fn prevented_core_damage_costs_neither_credits_nor_clicks() {
    ruling!(
        [783],
        "preventing Thule damage costs neither credits nor clicks (fixture)"
    );
    let mut b = setup(Runner);
    let thule = identity(&mut b, "thule_subsea_safety_below");
    let device = install(&mut b, "ramujan_reliant_550_bmi", "");
    let prize = top(&mut b, "greenmail");
    b.game.runner.clicks = 1;
    start_run(&mut b, "rd");
    resolve(&mut b, |b, a| {
        if b.game.prompt.is_some_and(|p| p.source == thule) {
            return pass(a);
        }
        b.game
            .actions()
            .iter()
            .position(|x| matches!(x, Action::Prevent(1)))
            .or_else(|| {
                a.iter()
                    .position(|r| r["access"] == "steal" || r["card"] == b.game.uid(device))
            })
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.runner.scored, prize));
    assert!(has(&b.game.runner.discard, device));
    assert_eq!(
        (
            b.game.runner.clicks,
            b.game.runner.credits,
            b.game.runner.core
        ),
        (1, 5, 0)
    );
}

#[test]
fn the_whole_cost_is_paid_before_the_grid_empties_the_pool() {
    for server in ["rd", "hq"] {
        let mut b = setup(Runner);
        identity(&mut b, "thule_subsea_safety_below");
        live(&mut b, "heinlein_grid", server);
        let prize = top(&mut b, "greenmail");
        b.game.runner.clicks = 1;
        start_run(&mut b, "rd");
        resolve(&mut b, |b, a| {
            a.iter()
                .position(|v| v["access"] == "steal")
                .or_else(|| accept(b))
        });
        assert!(has(&b.game.runner.scored, prize));
        assert_eq!((b.game.runner.core, b.game.runner.clicks), (0, 0));
        assert_eq!(b.game.runner.credits, if server == "rd" { 0 } else { 3 });
    }
}

#[test]
fn sabotage_adds_new_facedown_archives_candidates_to_the_current_breach() {
    ruling!(
        [784],
        "sabotage during Archives adds facedown candidates to the ongoing breach"
    );
    let mut b = setup(Runner);
    identity(&mut b, "thule_subsea_safety_below");
    identity(&mut b, "esa_afontov_eco_insurrectionist");
    let hedge = hand(&mut b, "hedge_fund");
    let wall = hand(&mut b, "palisade");
    let prize = roots::archived(&mut b, "offworld_office");
    b.game.runner.clicks = 0;
    start_run(&mut b, "archives");
    resolve(&mut b, |b, a| {
        card(b, a, hedge)
            .or_else(|| card(b, a, wall))
            .or_else(|| a.iter().position(|x| x["access"] == "steal"))
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.runner.scored, prize));
    assert_eq!(b.accesses.len(), 3);
    for uid in [hedge, wall] {
        assert!(has(&b.game.corp.discard, uid) && !piece(&b, uid).faceup);
    }
}

#[test]
fn placing_advancement_before_scoring_preserves_issuaqs_reward() {
    ruling!([792], "placed counters do not invalidate Issuaq");
    let mut b = setup(Corp);
    let source = identity(&mut b, "issuaq_adaptics_sustaining_diversity");
    let prize = agenda(&mut b, "offworld_office", "new");
    edit(&mut b, prize).advancement -= 2;
    b.game.serial += 1;
    play(&mut b, "seamless_launch");
    resolve(&mut b, |b, a| card(b, a, prize));
    exact(&mut b, Action::Score(prize));
    resolve(&mut b, |b, a| card(b, a, prize).or_else(|| accept(b)));
    assert_eq!(piece(&b, source).power, 1);
}

#[test]
fn arissana_uses_runner_priority_before_the_corp_passes() {
    ruling!(
        [830, 831],
        "Arissana must act before the Corp passes and cannot host on non-installed ice (fixture)"
    );
    let mut b = setup(Runner);
    identity(&mut b, "arissana_rocha_nahu_street_artist");
    let program = hand(&mut b, "botulus");
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..} if *uid==program))
    );
    install(&mut b, "palisade", "rd");
    let mut priority = Vec::new();
    start_run(&mut b, "rd");
    for _ in 0..30 {
        let Some(r) = b.game.run.as_ref() else { break };
        if r.phase == run::Window::ApproachIce {
            priority.push(b.game.side);
        }
        if r.phase == run::Window::Movement {
            assert_eq!(r.passed, 1);
        }
        let next = b
            .game
            .actions()
            .into_iter()
            .find(|x| matches!(x, Action::Encounter(run::Choice::JackOut)))
            .unwrap_or(Action::Continue);
        b.game.apply(next).unwrap();
    }
    assert_eq!(priority, [Runner, Corp]);
}

#[test]
fn reality_plus_drawing_the_accessed_trap_ends_access_before_the_trash_offer() {
    ruling!(
        [556],
        "an accessed trap drawn by Reality Plus cannot be trashed (Snare fixture)"
    );
    let mut b = setup(Runner);
    let trap = top(&mut b, "behold");
    identity(&mut b, "nbn_reality_plus");
    start_run(&mut b, "rd");
    resolve(&mut b, |b, a| {
        assert!(!a.iter().any(|v| v["access"] == "trash"));
        a.iter()
            .position(|v| v["mode"] == "draw")
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.corp.hand, trap));
}

mod search;

mod information;
mod priority;
mod windows;

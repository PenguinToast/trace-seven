use super::*;

fn reopen_world(g: &Game) -> Game {
    let mut reopened: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    reopened
        .bind("puzzle/world", g.formats.each_ref().map(String::as_str))
        .unwrap();
    assert_eq!(reopened.actions(), g.actions());
    reopened
}

fn finish_actions(g: &mut Game) {
    for _ in 0..g.player(g.active).clicks {
        play(g, "credit", None, None);
    }
    play(g, "end-turn", None, None);
}

fn next_runner_turn(g: &mut Game) {
    finish_actions(g);
    for _ in 0..24 {
        if g.side == Runner && g.phase == Phase::Action {
            return;
        }
        pass(g);
    }
    panic!("Runner never received priority");
}

#[test]
fn prior_knowledge_survives_changing_the_acting_seat_without_identifying_unseen_copies() {
    for known in [None, Some(0), Some(1)] {
        let (mut g, lists) = position(
            Corp,
            json!([]),
            json!([{"id":"hq","ice":[{"id":"eli_1_0","rezzed":false},{"id":"eli_1_0","rezzed":false}]}]),
            json!([]),
        );
        if let Some(i) = known {
            g.server_mut("hq").unwrap().ice[i].runner_seen = true;
        }
        let mut g = reopen_world(&g);
        let (v, worlds, branch) = sample(&mut g, &lists);
        // Neither the acting Corp's wire nor its offers carry this bit.
        let mut changed = g.clone();
        let ice = &mut changed.server_mut("hq").unwrap().ice[0];
        assert!(!ice.rezzed && !ice.faceup);
        ice.runner_seen = !ice.runner_seen;
        let changed = observe(&changed);
        assert_eq!(
            serde_json::to_value(&v).unwrap(),
            serde_json::to_value(&changed).unwrap()
        );
        assert!(!changed.same_deal(&branch.view, &branch.addresses));
        for mut next in std::iter::once(g).chain(worlds.iter().map(|w| w.branch(&v).unwrap().game))
        {
            next_runner_turn(&mut next);
            let view = observe(&next);
            let ice = &view.servers.iter().find(|s| s.id == "hq").unwrap().ice;
            assert_eq!(ice.len(), 2);
            for (i, card) in ice.iter().enumerate() {
                assert!(card.id.is_none());
                assert_eq!(
                    card.seen_id,
                    (known == Some(i)).then(|| id("eli_1_0").unwrap())
                );
            }
        }
    }
}

#[test]
fn a_spent_ice_mark_cannot_target_the_next_copy_after_a_deal() {
    use trace7_rules::run::Window;
    for mark in [None, Some(0), Some(1)] {
        let (mut g, lists) = position(
            Runner,
            json!([]),
            json!([{"id":"hq","ice":[{"id":"palisade","rezzed":true}]},
                {"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]),
            json!(["boomerang"]),
        );
        let target = mark.map(|i: usize| g.server(["hq", "rd"][i]).unwrap().ice[0].uid);
        g.runner_state.marked_ice.push((g.rig[0].uid, target));
        let mut g = reopen_world(&g);
        let (v, worlds, branch) = sample(&mut g, &lists);
        if mark.is_none() {
            let mut open = g.clone();
            open.runner_state.marked_ice.clear();
            let open = observe(&open);
            assert_eq!(open.offers, v.offers);
            assert!(!open.same_deal(&branch.view, &branch.addresses));
        }
        for game in std::iter::once(g).chain(worlds.iter().map(|w| w.branch(&v).unwrap().game)) {
            for (i, server) in ["hq", "rd"].into_iter().enumerate() {
                let mut next = game.clone();
                play(&mut next, "run", None, Some(server));
                let mut offered = false;
                for _ in 0..16 {
                    let run = next.run.as_ref().expect("still running");
                    if run.phase == Window::EncounterIce && next.side == Runner {
                        offered = observe(&next)
                            .offers
                            .iter()
                            .any(|o| o.id == Some(id("boomerang").unwrap()));
                        break;
                    }
                    if matches!(run.phase, Window::Movement | Window::JackOut) {
                        break;
                    }
                    pass(&mut next);
                }
                assert_eq!(offered, mark == Some(i), "{server} {mark:?}");
            }
        }
    }
}

#[test]
fn grant_chronology_survives_a_deal_while_its_target_is_derezzed() {
    use trace7_rules::{cards::ice::Subroutine, run::live_subroutines};
    for warden_last in [false, true] {
        let (mut g, lists) = position(
            Corp,
            json!(["wetwork_refit"]),
            json!([{"id":"hq","ice":[{"id":"eli_1_0","rezzed":true}]},
                   {"id":"remote1","root":[{"id":"warden_fatuma","rezzed":!warden_last}]}]),
            json!([]),
        );
        g.corp.credits = 20;
        play(&mut g, "play", Some("wetwork_refit"), None);
        let eli = g.server("hq").unwrap().ice[0].uid;
        if g.actions().contains(&Action::Select(eli)) {
            g.apply(Action::Select(eli)).unwrap();
        }
        if warden_last {
            play(&mut g, "rez", Some("warden_fatuma"), None);
        }
        let check = |game: &Game| {
            let ice = &game.server("hq").unwrap().ice[0];
            assert!(ice.rezzed);
            let mut rows = live_subroutines(game, ice);
            let first = rows.next().unwrap().instruction;
            let second = rows.next().unwrap().instruction;
            let (warden, condition) = if warden_last {
                (first, second)
            } else {
                (second, first)
            };
            assert!(matches!(warden, Subroutine::Resolve(_)));
            assert!(matches!(condition, Subroutine::Damage(_)));
        };
        check(&g);
        // The visible order no longer distinguishes the two histories.
        let ice = g.piece_mut(eli).unwrap();
        ice.rezzed = false;
        ice.faceup = false;
        ice.runner_seen = true;
        let mut g = reopen_world(&g);
        let (v, worlds, _) = sample(&mut g, &lists);
        for mut next in std::iter::once(g).chain(worlds.iter().map(|w| w.branch(&v).unwrap().game))
        {
            next_runner_turn(&mut next);
            play(&mut next, "run", None, Some("hq"));
            play(&mut next, "rez", Some("eli_1_0"), None);
            check(&next);
        }
    }
}

#[test]
fn flame_out_trashes_its_program_only_for_a_spend_this_turn() {
    for paid in [false, true] {
        let (mut g, lists) = position(
            Runner,
            json!([]),
            json!([{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]),
            json!([{"id":"flame_out","counters":{"credit":9},"hosted":["cleaver"]}]),
        );
        if paid {
            play(&mut g, "run", None, Some("hq"));
            play(&mut g, "dynamic-ability", Some("cleaver"), None);
        } else {
            // Same balance. The previous program was trashed last turn.
            g.rig[0].credits = 8;
            g.rig[0].credit_spent = 1;
            g.rig[0].used = Some(g.serial - 1);
        }
        let (v, _, mut b) = sample(&mut g, &lists);
        assert!(v.rig[0].used.is_empty());
        // Public policy features and legal actions can match while the
        // next checkpoint differs. Admission checks that fact separately.
        let mut other = g.clone();
        other.rig[0].used = (!paid).then_some(other.serial);
        let changed = observe(&other);
        assert_eq!(v.offers, changed.offers);
        assert_eq!(
            serde_json::to_value(&v).unwrap(),
            serde_json::to_value(&changed).unwrap()
        );
        assert!(!changed.same_deal(&b.view, &b.addresses));
        let mut reopened = reopen_world(&g);
        g.begin_recording();
        for game in [&mut g, &mut reopened, &mut b.game] {
            assert_eq!(game.rig[0].credits, 8);
            assert_eq!(game.rig[0].used == Some(game.serial), paid);
            finish_actions(game);
            for _ in 0..8 {
                if game.active != Runner {
                    break;
                }
                pass(game);
            }
            assert_eq!(game.active, Corp);
            assert_eq!(game.rig.len(), if paid { 1 } else { 2 });
            assert_eq!(
                game.runner
                    .discard
                    .iter()
                    .filter(|p| p.id.name() == "cleaver")
                    .count(),
                usize::from(paid)
            );
        }
    }
}

#[test]
fn a_runner_install_during_a_corp_window_keeps_its_turn_end_draw() {
    use trace7_rules::runner::Choice;
    for fresh in [false, true] {
        let rig = if fresh {
            json!([{"id":"street_peddler","hosted":["the_class_act"]}])
        } else {
            json!(["the_class_act"])
        };
        let p: Position = serde_json::from_value(json!({
            "id":"world","side":"corp","clicks":1,"target":{"kind":"points"},"rig":rig,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":9,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":6,
                      "deck":["diesel","overclock","sure_gamble","corroder","cleaver"]}
        })).unwrap();
        let lists = pile(&p.decks().unwrap());
        let mut g = p.open().unwrap();
        g.objective = None;
        if fresh {
            pass(&mut g);
            assert_eq!(g.side, Runner);
            let held = g.hosted[0].uid;
            g.apply(Action::Ability {
                uid: g.rig[0].uid,
                index: 0,
            })
            .unwrap();
            if g.actions().contains(&Action::Runner(Choice::Pick(held))) {
                g.apply(Action::Runner(Choice::Pick(held))).unwrap();
            }
        }
        let (v, _, mut b) = sample(&mut g, &lists);
        assert_eq!(v.side, Corp);
        assert_eq!(v.rig[0].id, Some(id("the_class_act").unwrap()));
        assert!(!v.rig[0].installed_this_turn);
        let mut reopened = reopen_world(&g);
        for game in [&mut g, &mut reopened, &mut b.game] {
            assert_eq!(game.rig[0].installed == game.serial, fresh);
            finish_actions(game);
            for _ in 0..8 {
                if game.active != Corp || game.phase == Phase::Choice {
                    break;
                }
                pass(game);
            }
            if fresh {
                assert_eq!(game.side, Runner);
                assert!(game.observe(Corp, &game.actions()).is_err());
                assert_eq!(game.actions().len(), 5);
                let keep_out = game.runner.deck[1].uid;
                game.apply(Action::Select(keep_out)).unwrap();
                assert_eq!(game.runner.deck.last().unwrap().uid, keep_out);
            }
            assert_eq!(game.active, Runner);
            assert_eq!(game.runner.hand.len(), if fresh { 4 } else { 0 });
        }
    }
}

#[test]
fn mirror_can_refill_a_spent_unit_but_not_a_growing_allowance() {
    use trace7_rules::runner::Choice;
    for spent in [false, true] {
        let (mut g, lists) = position(
            Runner,
            json!([]),
            json!([]),
            json!(["mirror",{"id":"pheromones","counters":{"credit":1,"virus":2}}]),
        );
        g.rig[1].credit_spent = i16::from(spent);
        let (_, _, mut b) = sample(&mut g, &lists);
        for game in [&mut g, &mut b.game] {
            let pick = Action::Runner(Choice::Pick(game.rig[1].uid));
            play(game, "run", None, Some("rd"));
            for _ in 0..32 {
                if game.run.is_none() || game.actions().contains(&pick) {
                    break;
                }
                pass(game);
            }
            assert_eq!(game.actions().contains(&pick), spent);
            if spent {
                let mut decline = game.clone();
                decline.apply(Action::Runner(Choice::Pass)).unwrap();
                assert_eq!(decline.rig[1].credits, 1);
                game.apply(pick).unwrap();
                assert_eq!(game.rig[1].credits, 2);
                assert_eq!(game.rig[1].credit_spent, 0);
            } else {
                assert!(game.run.is_none());
                assert_eq!(game.rig[1].credits, 1);
            }
        }
    }
}

#[test]
fn the_last_borehole_counter_wins_at_the_next_corp_turn_start() {
    for counters in [1, 2] {
        let (mut g, lists) = position(
            Runner,
            json!([]),
            json!([{"id":"remote1","root":[{"id":"superdeep_borehole","rezzed":true,
                                            "counters":{"badPub":counters}}]}]),
            json!([]),
        );
        let (_, _, mut b) = sample(&mut g, &lists);
        for game in [&mut g, &mut b.game] {
            assert_eq!(game.bad_pub, 0);
            finish_actions(game);
            for _ in 0..8 {
                if game.is_finished() || game.bad_pub != 0 {
                    break;
                }
                pass(game);
            }
            assert_eq!(game.bad_pub, 1);
            assert_eq!(
                game.server("remote1").unwrap().root[0].publicity,
                counters - 1
            );
            assert_eq!(game.winner, (counters == 1).then_some(Corp));
        }
    }
}

#[test]
fn a_corp_draw_on_the_runner_turn_consumes_the_first_draw_even_before_rez() {
    for prior in [false, true] {
        let (mut g, mut lists) = position(
            Runner,
            json!(["ice_wall", "ice_wall", "ice_wall"]),
            json!([{"id":"remote1","root":[{"id":"daily_business_show","rezzed":!prior}]}]),
            json!(["eden_shard"]),
        );
        if prior {
            g.corp.deck.append(&mut g.corp.hand);
            let event = &mut g.runner.hand[0];
            lists[1].remove(&event.id);
            event.id = id("fisk_investment_seminar").unwrap();
            lists[1].insert(event.id, 1);
            play(&mut g, "play", Some("fisk_investment_seminar"), None);
            // Give the Corp its actual rez window before the next action.
            assert_eq!(g.phase, Phase::Response);
            pass(&mut g);
            play(&mut g, "rez", Some("daily_business_show"), None);
        }
        let (_, _, mut branch) = sample(&mut g, &lists);
        g.begin_recording();
        for (path, game) in [("original", &mut g), ("sampled", &mut branch.game)] {
            assert_eq!((game.corp.hand.len(), game.corp.deck.len()), (3, 2));
            play(game, "ability", Some("eden_shard"), None);
            assert!(game.rig.is_empty());
            if prior {
                assert_eq!(game.winner, None, "{path}");
                assert_eq!((game.corp.hand.len(), game.corp.deck.len()), (5, 0));
                assert!(!game.waiting_for_answer());
            } else {
                // A first draw would require three cards, before moving any.
                assert_eq!(game.winner, Some(Runner));
                assert_eq!((game.corp.hand.len(), game.corp.deck.len()), (3, 2));
            }
        }
    }
}

#[test]
fn failed_runs_and_card_access_expire_after_the_adjacent_turn() {
    for previous in [false, true] {
        let (mut g, mut lists) = position(Corp, json!([]), json!([]), json!([]));
        // The sampled deal has its own serial. Neither aging a fact nor
        // transporting its numeric serial works across extra turns.
        g.turn = 3;
        g.serial = 7;
        let when = Some(g.serial - if previous { 1 } else { 2 });
        g.failed_run = when;
        g.accessed_turn = when;
        lists[0].clear();
        for (card, name) in g
            .corp
            .deck
            .iter_mut()
            .zip(["successful_demonstration", "trojan_horse"])
        {
            card.id = id(name).unwrap();
            lists[0].insert(card.id, 1);
        }
        let (_, _, mut branch) = sample(&mut g, &lists);
        for (path, game) in [("original", &mut g), ("sampled", &mut branch.game)] {
            for _ in 0..2 {
                play(game, "draw", None, None);
            }
            for _ in 0..4 {
                if game.phase == Phase::Action {
                    break;
                }
                if game.can_combine() {
                    game.combine().unwrap();
                } else {
                    pass(game);
                }
            }
            assert_eq!(game.phase, Phase::Action);
            for name in ["successful_demonstration", "trojan_horse"] {
                assert_eq!(
                    observe(game)
                        .offers
                        .iter()
                        .any(|a| a.kind == "play" && a.id == Some(id(name).unwrap())),
                    previous,
                    "{path} {name}"
                );
            }
        }
    }
}

#[test]
fn a_runner_commitment_restricts_the_next_corp_turn_after_reopen() {
    for blocked in [false, true] {
        let (mut g, mut lists) = position(
            Runner,
            json!([]),
            json!([{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]),
            json!(["kati_jones"]),
        );
        if blocked {
            let event = &mut g.runner.hand[0];
            lists[1].remove(&event.id);
            event.id = id("the_price_of_freedom").unwrap();
            lists[1].insert(event.id, 1);
            play(&mut g, "play", Some("the_price_of_freedom"), None);
        } else {
            play(&mut g, "credit", None, None);
        }
        let (_, _, mut branch) = sample(&mut g, &lists);
        let mut reopened = reopen_world(&g);
        for game in [&mut g, &mut reopened, &mut branch.game] {
            for _ in 0..2 {
                play(game, "credit", None, None);
            }
            play(game, "end-turn", None, None);
            let (v, _, b) = sample(game, &lists);
            assert_eq!(v.side, Corp);
            for board in [&v, &b.view] {
                assert_eq!(board.offers.iter().any(|a| a.kind == "advance"), !blocked);
            }
            assert_eq!(game.corp.deck.len(), 1);
        }
    }
}

#[test]
fn a_settled_daily_business_show_batch_cannot_reopen_or_disable_the_next_draw() {
    let (mut g, lists) = position(
        Corp,
        json!([]),
        json!([{"id":"remote1","root":[{"id":"daily_business_show","rezzed":true}]}]),
        json!([]),
    );
    play(&mut g, "draw", None, None);
    if g.waiting_for_answer() {
        assert!(observe(&g).continuation.is_none());
        play(&mut g, "select", Some("hedge_fund"), None);
    }
    let (_, _, mut branch) = sample(&mut g, &lists);
    for game in [&mut g, &mut branch.game] {
        assert_eq!((game.corp.hand.len(), game.corp.deck.len()), (1, 1));
        play(game, "draw", None, None);
        assert_eq!(game.winner, None);
        assert_eq!((game.corp.hand.len(), game.corp.deck.len()), (2, 0));
        assert!(!game.waiting_for_answer());
    }
}

#[test]
fn off_turn_choices_do_not_disclose_which_private_fact_holds() {
    let (mut g, _) = position(Corp, json!([]), json!([]), json!([]));
    g.combine().unwrap();
    assert!(observe(&g).continuation.is_some());
    g.accessed_turn = Some(g.serial);
    let v = observe(&g);
    assert!(v.continuation.is_none());
    g.runner_state.this_turn.trashable_access = Some(g.serial);
    assert!(v == observe(&g));

    let (mut g, _) = position(Runner, json!([]), json!([]), json!([]));
    g.combine().unwrap();
    g.this_turn.installed_ice = true;
    let v = observe(&g);
    assert!(v.continuation.is_some());
    g.this_turn.installed_hq = true;
    assert!(v == observe(&g));
}

#[test]
fn a_delayed_click_loss_waits_for_the_opponents_start() {
    let (mut g, lists) = position(Corp, json!(["load_testing"]), json!([]), json!([]));
    play(&mut g, "play", Some("load_testing"), None);
    let (_, _, mut branch) = sample(&mut g, &lists);
    for (path, game) in [("original", &mut g), ("sampled", &mut branch.game)] {
        assert_eq!(game.corp.clicks, 2);
        for _ in 0..2 {
            play(game, "credit", None, None);
        }
        play(game, "end-turn", None, None);
        let (v, _, _) = sample(game, &lists);
        assert_eq!(v.side, Runner);
        assert_eq!(v.runner.clicks, 3, "{path}");
    }
}

#[test]
fn a_scored_agenda_keeps_its_advance_and_turn_end_instructions() {
    for advance in [false, true] {
        let (mut g, lists) = position(
            Corp,
            json!([]),
            json!([{"id":"remote1","root":[{"id":"viral_weaponization","installed":0,"counters":{"advancement": if advance {3} else {4}}}]}]),
            json!([]),
        );
        g.corp.identity.id = id("issuaq_adaptics_sustaining_diversity").unwrap();
        if advance {
            play(&mut g, "advance", Some("viral_weaponization"), None);
        }
        let (_, _, mut branch) = sample(&mut g, &lists);
        for (path, game) in [("original", &mut g), ("sampled", &mut branch.game)] {
            play(game, "score", Some("viral_weaponization"), None);
            let issuaq = Action::Select(game.corp.identity.uid);
            if game.actions().contains(&issuaq) {
                game.apply(issuaq).unwrap();
            }
            assert_eq!(game.corp.identity.power, i16::from(!advance), "{path}");
            let (_, _, mut scored) = sample(game, &lists);
            for next in [game, &mut scored.game] {
                for _ in 0..next.corp.clicks {
                    play(next, "credit", None, None);
                }
                play(next, "end-turn", None, None);
                let (v, _, _) = sample(next, &lists);
                assert_eq!(v.side, Runner);
                assert_eq!(next.runner.hand.len(), 0, "{path}");
            }
        }
    }
}

#[test]
fn the_install_lock_outlasts_the_printed_reminder_without_showing_its_target() {
    let (mut g, lists) = position(
        Corp,
        json!(["mushin_no_shin", "nico_campaign"]),
        json!([]),
        json!([]),
    );
    play(&mut g, "play", Some("mushin_no_shin"), None);
    let (corp, _, _) = sample(&mut g, &lists);
    assert_eq!(corp.restrictions.len(), 1);
    for _ in 0..g.corp.clicks {
        play(&mut g, "credit", None, None);
    }
    play(&mut g, "end-turn", None, None);
    let (v, _, mut branch) = sample(&mut g, &lists);
    assert_eq!(v.side, Runner);
    for board in [&v, &branch.view] {
        assert!(board.restrictions.is_empty());
        assert!(board.servers.last().unwrap().root[0].id.is_none());
    }
    for game in [&mut g, &mut branch.game] {
        play(game, "credit", None, None);
        game.apply(Action::Continue).unwrap();
        assert_eq!(game.side, Corp);
        assert!(
            !game
                .actions()
                .iter()
                .any(|a| matches!(a, Action::Rez { .. }))
        );
        for _ in 0..game.runner.clicks {
            play(game, "credit", None, None);
        }
        play(game, "end-turn", None, None);
        let (corp, _, _) = sample(game, &lists);
        assert!(corp.offers.iter().any(|a| a.kind == "rez"));
    }
}

#[test]
fn a_secret_campus_is_sampled_without_learning_the_corps_answer() {
    use trace7_rules::cards::Central::{Archives, Hq, Rd};
    let (mut g, lists) = position(Runner, json!([]), json!([]), json!([]));
    g.corp.identity.id = id("melies_u_only_the_brightest").unwrap();
    g.secret_server = Some(Hq);
    let (v, proposals, _) = sample(&mut g, &lists);
    for choice in [Rd, Archives] {
        g.secret_server = Some(choice);
        let (other, repeated, _) = sample(&mut g, &lists);
        assert!(v == other);
        assert_eq!(repeated, proposals);
    }
    let evidence = Evidence::observe(&v, &Memory::default(), &lists[0]);
    let draws = worlds(&v, lists.each_ref(), &evidence, 32, 0).unwrap();
    for choice in [Hq, Rd, Archives] {
        let world = draws
            .iter()
            .find(|w| w.deal.central == Some(choice))
            .unwrap();
        let branch = world.branch(&v).unwrap();
        assert_eq!(branch.game.secret_server, Some(choice));
        assert_eq!(branch.view.corp.face, 0);
    }
    let mut missing = proposals[0].clone();
    missing.deal.central = None;
    assert!(missing.branch(&v).is_none());
}

#[test]
fn surge_knows_which_program_gained_its_counter_this_turn() {
    let (mut g, mut lists) = position(
        Runner,
        json!([]),
        json!([]),
        json!([{"id":"datasucker"},{"id":"imp","counters":{"virus":1}}]),
    );
    let event = &mut g.runner.hand[0];
    lists[1].remove(&event.id);
    event.id = id("surge").unwrap();
    lists[1].insert(event.id, 1);
    play(&mut g, "run", None, Some("archives"));
    let (_, _, mut branch) = sample(&mut g, &lists);
    for game in [&mut g, &mut branch.game] {
        assert_eq!((game.rig[0].virus, game.rig[1].virus), (1, 1));
        play(game, "play", Some("surge"), None);
        for _ in 0..5 {
            if game.rig[0].virus == 3 {
                break;
            }
            pass(game);
        }
        assert_eq!((game.rig[0].virus, game.rig[1].virus), (3, 1));
    }
}

#[test]
fn sundew_receives_income_only_on_the_runners_first_spent_click() {
    for prior in [false, true] {
        let (mut g, lists) = position(
            Runner,
            json!([]),
            json!([
                {"id":"remote1","root":[{"id":"sundew","rezzed":true}]}
            ]),
            json!([]),
        );
        if prior {
            play(&mut g, "credit", None, None);
        }
        let (_, _, mut branch) = sample(&mut g, &lists);
        for game in [&mut g, &mut branch.game] {
            assert_eq!(game.corp.credits, if prior { 11 } else { 9 });
            play(game, "credit", None, None);
            assert_eq!(game.corp.credits, 11);
        }
    }
}

#[test]
fn identical_menus_cannot_discard_an_end_of_turn_grant() {
    let (mut g, lists) = position(Corp, json!([]), json!([]), json!([]));
    let (plain, draws, _) = sample(&mut g, &lists);
    // Midnight-3 Arcology skips discard. While HQ is below its limit
    // this is invisible in the menu but still matters after a later draw.
    g.turn_effects.skip_discard = true;
    let changed = observe(&g);
    assert_eq!(plain.offers, changed.offers);
    assert!(draws[0].branch(&changed).is_none());
    let evidence = Evidence::observe(&changed, &Memory::default(), &lists[0]);
    assert!(
        worlds(&changed, lists.each_ref(), &evidence, 4, 0)
            .unwrap()
            .is_empty()
    );
    assert!(g.turn_effects.skip_discard);
}

#[test]
fn a_late_verbal_plasticity_observes_the_basic_draw_without_spending_its_own_copy() {
    let (mut g, mut lists) = position(Runner, json!([]), json!([]), json!([]));
    g.runner.clicks = 4;
    let resource = &mut g.runner.hand[0];
    lists[1].remove(&resource.id);
    resource.id = id("verbal_plasticity").unwrap();
    lists[1].insert(resource.id, 1);
    play(&mut g, "draw", None, None);
    play(&mut g, "play", Some("verbal_plasticity"), None);
    let (v, _, branch) = sample(&mut g, &lists);
    assert_eq!(v.rig[0].used, [true]);
    for game in [&g, &branch.game] {
        assert_eq!(game.rig[0].used, None);
        assert_eq!(trace7_rules::runner::first_draw_bonus(game), 0);
    }
}

#[test]
fn host_destinations_rebind_to_the_right_copy_and_the_child_survives_derez() {
    let (mut g, lists) = position(
        Corp,
        json!(["pad_campaign"]),
        json!([
            {"id":"remote1","root":[{"id":"full_immersion_recstudio","rezzed":true}]},
            {"id":"remote2","root":[{"id":"full_immersion_recstudio","rezzed":true}]}
        ]),
        json!([]),
    );
    let (v, _, mut b) = sample(&mut g, &lists);
    let host = v.servers.iter().find(|s| s.id == "remote2").unwrap();
    let site = format!("host/{}", host.root[0].uid);
    let choice = v
        .offers
        .iter()
        .find(|o| o.server.as_ref() == Some(&site))
        .unwrap();
    let index = b.resolve(choice).unwrap();
    b.game.apply(b.game.actions()[index].clone()).unwrap();
    let root = &mut b
        .game
        .servers
        .iter_mut()
        .find(|s| s.id == "remote2")
        .unwrap()
        .root;
    assert_eq!(root.len(), 2);
    assert_eq!(root[1].id, id("pad_campaign").unwrap());
    assert_eq!(root[1].host, Some(root[0].uid));
    root[0].rezzed = false;
    let (_, _, reopened) = sample(&mut b.game, &lists);
    let root = &reopened.game.server("remote2").unwrap().root;
    assert!(!root[0].rezzed);
    assert_eq!(root[1].host, Some(root[0].uid));
}

#[test]
fn the_third_mining_action_refunds_one_click_after_resampling() {
    let (mut g, lists) = position(
        Corp,
        json!([]),
        json!([
            {"id":"remote1","root":[{"id":"wage_workers","rezzed":true}]},
            {"id":"remote2","root":[{"id":"regolith_mining_license","rezzed":true,"counters":{"credit":15}}]}
        ]),
        json!([]),
    );
    for _ in 0..2 {
        play(&mut g, "ability", Some("regolith_mining_license"), None);
    }
    let (v, draws, mut branch) = sample(&mut g, &lists);
    let offer = v
        .offers
        .iter()
        .find(|o| o.id == Some(id("regolith_mining_license").unwrap()) && o.kind == "ability")
        .unwrap();
    assert_eq!(offer.prior_actions, 2);
    let mut different = offer.clone();
    different.prior_actions = 1;
    assert!(branch.resolve(&different).is_none());
    let mut missing = v.clone();
    missing.continuation = None;
    assert!(draws[0].branch(&missing).is_none());
    let mut changed = v.clone();
    let refund = &mut changed
        .servers
        .iter_mut()
        .find(|s| s.id == "remote1")
        .unwrap()
        .root[0]
        .refund;
    assert!(refund.take().is_some());
    assert!(draws[0].branch(&changed).is_none());
    let index = branch.resolve(offer).unwrap();
    branch
        .game
        .apply(branch.game.actions()[index].clone())
        .unwrap();
    play(&mut g, "ability", Some("regolith_mining_license"), None);
    for game in [&g, &branch.game] {
        assert_eq!(game.corp.clicks, 1);
        assert_eq!(game.server("remote2").unwrap().root[0].credits, 6);
    }
}

#[test]
fn active_clicks_and_spent_refunds_belong_to_the_particular_observer() {
    for late in [false, true] {
        let (mut g, lists) = position(
            Corp,
            json!([]),
            json!([
                {"id":"remote1","root":[{"id":"jeeves_model_bioroids","rezzed":!late}]},
                {"id":"remote2","root":[{"id":"regolith_mining_license","rezzed":true,"counters":{"credit":15}}]}
            ]),
            json!([]),
        );
        g.corp.clicks = 7;
        play(&mut g, "credit", None, None);
        if late {
            play(&mut g, "rez", Some("jeeves_model_bioroids"), None);
        }
        play(&mut g, "credit", None, None);
        let (_, _, mut b) = sample(&mut g, &lists);
        for game in [&mut g, &mut b.game] {
            play(game, "credit", None, None);
            assert_eq!(game.corp.clicks, if late { 4 } else { 5 });
            if late {
                play(game, "credit", None, None);
                assert_eq!(game.corp.clicks, 4);
            }
        }
        let (_, _, mut spent) = sample(&mut b.game, &lists);
        let clicks = spent.game.corp.clicks;
        // A different repeated action cannot earn that spent refund.
        for _ in 0..3 {
            play(
                &mut spent.game,
                "ability",
                Some("regolith_mining_license"),
                None,
            );
        }
        assert_eq!(spent.game.corp.clicks, clicks - 3);
        assert_eq!(spent.game.server("remote2").unwrap().root[0].credits, 6);
    }
}

#[test]
fn a_late_current_cannot_turn_the_next_encounter_back_into_the_first() {
    for prior in [false, true] {
        let (mut g, mut lists) = position(
            Runner,
            json!([]),
            json!([{"id":"hq","ice":[{"id":"enigma","rezzed":true}]}]),
            json!([]),
        );
        g.runner.clicks = 4;
        let card = &mut g.runner.hand[0];
        lists[1].remove(&card.id);
        card.id = id("scrubbed").unwrap();
        lists[1].insert(card.id, 1);
        if prior {
            play(&mut g, "run", None, Some("hq"));
        }
        let (v, _, mut branch) = sample(&mut g, &lists);
        assert_eq!(v.runner.encountered, prior);
        for game in [&mut g, &mut branch.game] {
            play(game, "play", Some("scrubbed"), None);
            play(game, "run", None, Some("hq"));
            for _ in 0..8 {
                if game.window() == Some("encounter-ice") {
                    break;
                }
                pass(game);
            }
            assert_eq!(game.window(), Some("encounter-ice"));
            let view = observe(game);
            let hq = view.servers.iter().find(|s| s.id == "hq").unwrap();
            assert_eq!(hq.ice[0].strength, Some(if prior { 2 } else { 0 }));
        }
    }
}

#[test]
fn reconstruction_checks_the_capacity_of_the_complete_rig_in_either_order() {
    for seat in [Corp, Runner] {
        for occupied in [0, 1] {
            let mut chips = [json!("netchip"), json!("netchip")];
            chips[occupied] = json!({"id":"netchip","hosted":["garrote"]});
            let (mut g, lists) = position(seat, json!([]), json!([]), json!(chips));
            let (v, worlds, _) = sample(&mut g, &lists);
            for w in worlds {
                let branch = w.branch(&v).unwrap();
                let card = branch.view.attachments().next().unwrap();
                assert_eq!(card.host, branch.view.rig[occupied].uid);
                assert_eq!(card.card.id, Some(id("garrote").unwrap()));
                assert_eq!(branch.view.runner.memory, v.runner.memory);
            }
        }
    }
}

#[test]
fn a_tenma_exchange_moves_a_live_bioroid_to_an_existing_host_in_every_world() {
    let (mut g, lists) = position(
        Corp,
        json!([]),
        json!([
            {"id":"remote1","root":[{"id":"tenma_line","rezzed":true}]},
            {"id":"rd","root":[{"id":"awakening_center","rezzed":true,"hosted":[{"id":"eli_1_0","rezzed":true}]}]},
            {"id":"hq","ice":[{"id":"mother_goddess","rezzed":true}]}
        ]),
        json!([]),
    );
    play(&mut g, "ability", Some("tenma_line"), None);
    play(&mut g, "select", Some("mother_goddess"), None);
    let (v, worlds, _) = sample(&mut g, &lists);
    for w in worlds {
        let branch = w.branch(&v).unwrap();
        assert_eq!(
            branch.view.attachments().next().unwrap().card.id,
            Some(id("mother_goddess").unwrap())
        );
        assert_eq!(
            branch.game.server("hq").unwrap().ice[0].id,
            id("eli_1_0").unwrap()
        );
        assert_eq!(branch.view.corp.clicks, 2);
    }
}

#[test]
fn a_hosted_mirror_survives_reconstruction_without_evidence_of_its_previous_donor() {
    for seat in [Corp, Runner] {
        for rezzed in [true, false] {
            let (mut g, lists) = position(
                seat,
                json!([]),
                json!([{"id":"hq","root":[{"id":"awakening_center","rezzed":true,
                    "hosted":[{"id":"mother_goddess","rezzed":rezzed}]}]}]),
                json!([]),
            );
            let (v, worlds, _) = sample(&mut g, &lists);
            let attachment = v.attachments().next().unwrap();
            let mirror = id("mother_goddess").unwrap();
            assert!(attachment.permits(mirror));
            assert!(!attachment.permits(id("ice_wall").unwrap()));
            let visible = (seat == Corp || rezzed).then_some(mirror);
            assert_eq!(attachment.card.id, visible);
            for w in worlds {
                let b = w.branch(&v).unwrap();
                let restored = b.view.attachments().next().unwrap();
                assert_eq!(restored.card.id, visible);
                assert_eq!(restored.card.rezzed, rezzed);
                let child = b.game.installed().find(|p| p.id == mirror).unwrap();
                assert_eq!(
                    b.game.piece(child.host.unwrap()).unwrap().id,
                    id("awakening_center").unwrap()
                );
            }
        }
    }
}

#[test]
fn installed_descendants_rebind_on_both_sides_without_revealing_a_hosted_agenda() {
    for seat in [Corp, Runner] {
        let (mut g, lists) = position(
            seat,
            json!([]),
            json!([
                {"id":"remote1","root":[{"id":"full_immersion_recstudio","rezzed":true,
                    "hosted":[{"id":"offworld_office","counters":{"advancement":2}}]}]}
            ]),
            json!([{"id":"scheherazade","hosted":[{"id":"progenitor",
            "hosted":[{"id":"imp","counters":{"virus":2}}]}]}]),
        );
        let (v, draws, branch) = sample(&mut g, &lists);
        for view in [&v, &branch.view] {
            let s = view.servers.iter().find(|s| s.id == "remote1").unwrap();
            assert_eq!(s.root.len(), 1);
            let agenda = &s.root[0].hosted[0];
            assert_eq!(
                agenda.id,
                if seat == Corp {
                    Some(id("offworld_office").unwrap())
                } else {
                    None
                }
            );
            assert_eq!(agenda.counters.advancement, 2);
            let child = &view.rig[0].hosted[0].hosted[0];
            assert_eq!(child.id, Some(id("imp").unwrap()));
            assert_eq!(child.counters.virus, 2);
            assert_eq!(view.attachments().count(), 3);
        }
        for w in draws {
            assert_eq!(w.deal.held.len(), usize::from(seat == Runner));
            let rebound = w.branch(&v).unwrap();
            assert_eq!(rebound.game.rig.len(), 3);
            let child = rebound
                .game
                .rig
                .iter()
                .find(|p| p.id == id("imp").unwrap())
                .unwrap();
            let host = rebound.game.piece(child.host.unwrap()).unwrap();
            assert_eq!(host.id, id("progenitor").unwrap());
            assert_eq!(
                rebound.game.piece(host.host.unwrap()).unwrap().id,
                id("scheherazade").unwrap()
            );
        }
    }
}

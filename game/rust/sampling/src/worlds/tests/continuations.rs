use super::*;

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

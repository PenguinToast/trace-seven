//! tests/engine/engine.test.ts 213–320. Set up installations outside the
//! turn budget, then resolve payments, interrupts and access decisions live.
use super::super::ice_rows::restore;
use super::*;

// NRDB 452, 454–458
#[test]
fn carnivore_commits_both_cards_before_loup_draws_and_respects_ansel() {
    ruling!(rene_loup_arcemont_party_animal);
    for name in ["palisade", "offworld_office", "hedge_fund"] {
        let mut g = table();
        g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
        grip(&mut g, 5);
        let console = rig(&mut g, "carnivore");
        let target = g.create_copy(id(name).unwrap()).unwrap();
        let uid = target.uid;
        g.corp.deck.insert(0, target);
        let start = g.runner.hand.len();
        let pay = Encounter(Choice::TrashWithGrip {
            uid: console,
            count: 2,
        });
        approach(&mut g, "rd");
        // The restriction is applied by Ansel's final subroutine.
        g.run.as_mut().unwrap().run_effects_mut().locked = true;
        drive(&mut g, |g| at(g, Window::Access), |_, _| None);
        assert!(g.actions().contains(&pay), "{name}");
        let quote = view::action(&g, &pay);
        assert_eq!(quote["access"], "ability");
        assert_eq!(quote["accessSource"], "carnivore");
        assert!(!g.actions().contains(&Encounter(Choice::Steal)));
        g.apply(Encounter(Choice::Leave)).unwrap();
        pass(&mut g);
        assert_eq!(g.corp.deck[0].uid, uid);
        approach(&mut g, "rd");
        drive(&mut g, |g| at(g, Window::Access), |_, _| None);
        assert_eq!(view::action(&g, &pay)["access"], "trash");
        g.apply(pay).unwrap();
        for remaining in [start, start - 1] {
            let menu = g.actions();
            assert_eq!(g.runner.hand.len(), start);
            assert_eq!(menu.len(), remaining, "{name}: {menu:?}");
            g.apply(menu[0].clone()).unwrap();
            if remaining == start {
                g = restore(&g);
            }
        }
        pass(&mut g);
        assert_eq!(g.runner.hand.len(), start - 1);
        assert_eq!(g.runner.discard.len(), 2);
        assert_eq!(g.runner.points, 0);
        assert!(has(&g.corp.discard, uid));
    }
}

// NRDB 496, 550–552
#[test]
fn whitespace_drains_and_tests_the_pool_without_touching_run_credits() {
    ruling!(overclock);
    let mut g = table();
    let wall = rez(&mut g, "whitespace", "rd");
    encounter(&mut g, wall);
    g.run.as_mut().unwrap().credits = 5;
    g.runner.credits = 9;
    arrow(&mut g, wall, 0);
    assert_eq!(g.runner.credits, 6);
    assert_eq!(g.run.as_ref().unwrap().credits, 5);
    arrow(&mut g, wall, 1);
    assert!(ended(&g));
    assert_eq!(g.runner.credits, 6);
}

// NRDB 484, 492
#[test]
fn two_optimizers_discount_only_the_first_program_and_unity_counts_itself() {
    ruling!(dzmz_optimizer);
    let mut g = table();
    for _ in 0..2 {
        rig(&mut g, "dzmz_optimizer");
    }
    let [unity, cleaver] = ["unity", "cleaver"].map(|name| add(&mut g, name));
    g.runner.credits = 20;
    let [u, b] = [unity, cleaver].map(|uid| piece(&g, uid).id.card());
    for uid in [unity, cleaver] {
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Install{uid:target,..} if *target==uid))
            .unwrap();
        g.apply(action).unwrap();
        // Keep the preceding breaker during optional program replacement.
        settle(&mut g);
        pass(&mut g);
        assert!(has(&g.rig, unity) && has(&g.rig, uid));
        if uid == unity {
            assert_eq!(g.runner.credits, 22 - u.cost.unwrap());
        }
    }
    assert_eq!(g.runner.credits, 22 - u.cost.unwrap() - b.cost.unwrap());
    rez(&mut g, "funhouse", "rd");
    approach(&mut g, "rd");
    let pump = Encounter(Choice::Pump {
        uid: unity,
        cost: 1,
        amount: 2,
    });
    drive(
        &mut g,
        |g| {
            at(g, Window::EncounterIce) && g.actions().contains(&pump)
                || ended(g)
                || at(g, Window::Movement)
        },
        |_, m| prefer(m, Encounter(Choice::TakeTags(1))),
    );
    assert!(g.actions().contains(&pump), "{:?}", g.actions());
    let pool = g.runner.credits;
    g.apply(pump).unwrap();
    settle(&mut g);
    assert_eq!(
        g.runner.credits,
        pool - 1,
        "{:?} {:?}",
        g.phase,
        g.actions()
    );
    assert_eq!(
        run::strength(&g, unity),
        Some(u.strength.unwrap() + 2),
        "{:?} {:?}",
        g.phase,
        g.actions()
    );
    assert_eq!(run::strength(&g, cleaver), b.strength);
    drive(&mut g, |g| at(g, Window::Movement) || ended(g), |_, _| None);
    assert!(!ended(&g));
}

// NRDB 459, 460, 472, 473, 477
#[test]
fn a_turn_trigger_derezzes_the_host_without_dislodging_either_virus() {
    ruling!(botulus);
    let mut g = table();
    let ice = rez(&mut g, "palisade", "hq");
    let [bot, tr] = ["botulus", "tranquilizer"].map(|name| {
        let uid = add(&mut g, name);
        install_on(&mut g, uid, ice);
        uid
    });
    g.piece_mut(tr).unwrap().virus = 3;
    assert!(piece(&g, ice).rezzed);
    assert_eq!(piece(&g, bot).id.card().strength, None);
    runner::notify_on(&mut g, Event::TurnStarted, None).unwrap();
    settle(&mut g);
    assert!(!piece(&g, ice).rezzed);
    for uid in [bot, tr] {
        assert_eq!(piece(&g, uid).host, Some(ice));
    }
    g.rez(ice, 0).unwrap();
    settle(&mut g);
    assert!(piece(&g, ice).rezzed);
    g.trash(ice).unwrap();
    settle(&mut g);
    for uid in [bot, tr] {
        assert!(has(&g.runner.discard, uid));
    }
}

// NRDB 490, 491
#[test]
fn conduit_locks_multiaccess_at_breach_and_a_lost_source_cannot_extend_the_next_one() {
    ruling!(conduit_access_count);
    let mut g = table();
    let source = rig(&mut g, "conduit");
    g.begin_recording();
    let donor = rig(&mut g, "hivemind");
    g.piece_mut(donor).unwrap().virus = 2;
    activate(&mut g, source);
    assert_eq!(g.run.as_ref().unwrap().virus_access(&g), Some(2));
    drive(&mut g, |g| at(g, Window::Access), |_, _| None);
    g.piece_mut(donor).unwrap().virus = 0;
    assert_eq!(g.viruses(g.piece(source).unwrap()), 0);
    let recorded = access_count(&g);
    g = restore(&g);
    assert_eq!(g.run.as_ref().unwrap().virus_access(&g), Some(2));
    g.begin_recording();
    drive(&mut g, done, |_, m| {
        prefer(m, Answer(false)).or_else(|| prefer(m, Encounter(Choice::Leave)))
    });
    assert_eq!(recorded + access_count(&g), 3);

    g.piece_mut(donor).unwrap().virus = 2;
    activate(&mut g, source);
    g.trash(source).unwrap();
    settle(&mut g);
    assert_eq!(g.run.as_ref().unwrap().virus_access(&g), Some(0));
    // The historical initiator is still the same physical card. Even
    // getting that exact copy back before the breach cannot revive it.
    let mut reinstalled = restore(&g);
    let heap = &mut reinstalled.runner.discard;
    let index = heap.iter().position(|p| p.uid == source).unwrap();
    let mut card = heap.remove(index);
    card.faceup = true;
    card.virus = 1;
    reinstalled.rig.push(card);
    assert_eq!(reinstalled.viruses(reinstalled.piece(source).unwrap()), 3);
    assert_eq!(
        reinstalled.run.as_ref().unwrap().virus_access(&reinstalled),
        Some(0)
    );
    for game in [&mut g, &mut reinstalled] {
        game.begin_recording();
        drive(game, done, |_, m| prefer(m, Encounter(Choice::Leave)));
        assert_eq!(access_count(game), 1);
    }
}

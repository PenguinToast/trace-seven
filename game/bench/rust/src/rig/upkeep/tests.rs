use super::*;
use crate::catalog::id;
use crate::menu::test_game;

fn menu(g: &Game) -> Vec<Action> {
    let mut v = vec![];
    g.actions(&mut v);
    v
}

fn pick(g: &mut Game, pred: impl Fn(&Action) -> bool) {
    let a = menu(g).into_iter().find(pred).unwrap();
    g.apply(a).unwrap();
}

fn pass(g: &mut Game) {
    for _ in 0..2 {
        pick(g, |a| a.kind == "continue");
    }
}

#[test]
fn alarm_clock_suspends_unspent_income_and_returns_to_the_same_order() {
    let mut g = test_game(Side::Runner, &[], 4, 5);
    for (name, credit) in [("daily_casts", 2), ("alarm_clock", 0), ("rezeki", 0)] {
        place(&mut g, id(name).unwrap(), credit, None).unwrap();
    }
    g.phase = Phase::Start;
    pass(&mut g);
    pick(&mut g, |a| {
        a.trigger == Some("turnStart") && a.rig == Some(1)
    });
    for run in [false, true] {
        let mut branch = g.clone();
        pick(&mut branch, |a| a.answer == Some(run));
        if run {
            assert_eq!(branch.run.as_ref().unwrap().server, "hq");
            assert_eq!(branch.clicks[RUNNER], 4);
            pass(&mut branch);
            pass(&mut branch);
            pick(&mut branch, |a| a.kind == "jack-out");
        }
        assert!(branch.run.is_none());
        assert_eq!(branch.credits[RUNNER], 5);
        let order = menu(&branch);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].rig, Some(0));
        assert_eq!(order[1].rig, Some(2));
        // Paying out Daily Casts removes it. The last listener has moved.
        branch.apply(order[0]).unwrap();
        assert_eq!(branch.discard[RUNNER], [id("daily_casts").unwrap()]);
        assert_eq!(branch.credits[RUNNER], 8);
        assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
        assert!(!crate::reactions::resolving(&branch, "turnStart"));
    }
}

#[test]
fn alarm_clock_toll_is_separate_and_resumes_remaining_income_once() {
    let mut g = test_game(Side::Runner, &[], 4, 5);
    g.identities[0] = id(crate::identity::EARTH).unwrap();
    for name in ["alarm_clock", "rezeki"] {
        place(&mut g, id(name).unwrap(), 0, None).unwrap();
    }
    g.phase = Phase::Start;
    pass(&mut g);
    pick(&mut g, |a| {
        a.trigger == Some("turnStart") && a.rig == Some(0)
    });
    pick(&mut g, |a| {
        a.answer == Some(true) && a.purpose == Some("run")
    });
    assert!(g.run.is_none());
    assert_eq!(g.credits[RUNNER], 5);
    let offers = menu(&g);
    assert_eq!(
        offers.iter().map(|a| a.answer).collect::<Vec<_>>(),
        [Some(true), Some(false)]
    );
    for pay in [false, true] {
        let mut branch = g.clone();
        pick(&mut branch, |a| {
            a.answer == Some(pay) && a.purpose.is_none()
        });
        if pay {
            assert_eq!(branch.run.as_ref().unwrap().server, "hq");
            assert_eq!(branch.credits[RUNNER], 4);
            pass(&mut branch);
            pass(&mut branch);
            pick(&mut branch, |a| a.kind == "jack-out");
        }
        assert!(branch.run.is_none() && branch.rig.run_source.is_none());
        assert_eq!(branch.credits[RUNNER], if pay { 5 } else { 6 });
        assert_eq!(branch.clicks[RUNNER], 4);
        assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
        assert!(!crate::reactions::resolving(&branch, "turnStart"));
    }
}

#[test]
fn hoshiko_losses_wait_for_class_act_and_respect_income_order() {
    let mut g = test_game(Side::Runner, &[], 4, 0);
    g.identities[RUNNER] = id("hoshiko_shiro_untold_protagonist").unwrap();
    g.identity.digital = true;
    place(&mut g, id("the_class_act").unwrap(), 0, None).unwrap();
    place(&mut g, id("rezeki").unwrap(), 0, None).unwrap();
    let second = g.deal.runner.deck[1];
    g.phase = Phase::Start;
    pass(&mut g);
    for income_first in [false, true] {
        let mut branch = g.clone();
        pick(&mut branch, |a| a.rig.is_some() == income_first);
        assert_eq!(branch.credits[RUNNER], i16::from(income_first));
        assert!(branch.deal.runner.hand.is_empty());
        pick(&mut branch, |a| a.deck_position == Some(1));
        assert_eq!(branch.deal.runner.hand, [second]);
        assert_eq!(branch.credits[RUNNER], i16::from(!income_first));
        assert_eq!(branch.phase, Phase::Response);
    }
}

#[test]
fn action_end_resumes_cacophony_only_after_the_underdome_draw() {
    let mut g = test_game(Side::Runner, &[], 0, 5);
    g.identities[0] = id("melies_u_only_the_brightest").unwrap();
    let corp_credits = g.credits[0];
    for name in ["the_class_act", "underdome_irregulars", "cacophony"] {
        place(&mut g, id(name).unwrap(), 0, None).unwrap();
    }
    g.rig.pieces[2].power = Some(2);
    g.rig.ice_rez = Some(g.serial);
    let expected = g.deal.runner.deck[1..3].to_vec();
    pick(&mut g, |a| a.kind == "end-turn");
    pick(&mut g, |a| {
        a.trigger == Some("actionEnd") && a.rig == Some(1)
    });
    pick(&mut g, |a| a.first_option == Some(true));
    assert!(g.deal.runner.hand.is_empty());
    pick(&mut g, |a| a.deck_position == Some(1));
    assert_eq!(g.deal.runner.hand, expected);
    assert_eq!(focus_id(&g), id("cacophony").ok());
    assert_eq!(g.credits[0], corp_credits);
    pick(&mut g, |a| a.answer == Some(false));
    assert_eq!(g.credits[0], corp_credits + 1);
    assert_eq!(g.phase, Phase::End);
    assert!(!crate::reactions::resolving(&g, "actionEnd"));
}

#[test]
fn hackerspace_has_an_independent_discount_and_ordered_children() {
    let mut g = test_game(
        Side::Runner,
        &["hackerspace", "paladin_poemu", "juli_moreira_lee"],
        4,
        3,
    );
    pick(&mut g, |a| a.hand == Some(0));
    pass(&mut g);
    for child in 0..2 {
        pick(&mut g, |a| a.hand == Some(0) && a.kind == "play");
        if child == 1 {
            assert_eq!(menu(&g).len(), 1);
        }
        pick(&mut g, |a| a.rig == Some(0) && a.purpose == Some("host"));
        pass(&mut g);
    }
    assert_eq!(g.credits[RUNNER], 0);
    assert_eq!(g.hand_limit(Side::Runner), 7);
    mute(&mut g, 0).unwrap();
    assert_eq!(g.hand_limit(Side::Runner), 5);
    assert_eq!(hosts::path(&g, 2), "rig.0.hosted.1");
    g.serial += 2;
    assert_eq!(g.hand_limit(Side::Runner), 7);
    assert_eq!(hosts::path(&g, 2), "rig.0.hosted.1");
    trash_source(&mut g, 1);
    assert_eq!(hosts::path(&g, 1), "rig.0.hosted.0");
    assert_eq!(g.rig.hand_limit(g.serial), 5);
    trash_source(&mut g, 0);
    assert!(g.rig.pieces.is_empty());
    assert_eq!(g.discard[RUNNER].len(), 3);
}

#[test]
fn pudlat_excludes_every_copy_of_the_first_name_before_shuffling() {
    let mut g = test_game(Side::Runner, &["asmund_pudlat"], 4, 9);
    let virus = id("fermenter").unwrap();
    let weapon = id("jeitinho").unwrap();
    g.deal.runner.deck = vec![virus, weapon, virus, id("sure_gamble").unwrap()];
    pick(&mut g, |a| a.kind == "play");
    let counter = g.deal.chance.counter();
    pick(&mut g, |a| a.id == Some(virus));
    assert_eq!(g.deal.runner.deck.len(), 4);
    assert!(g.rig.pieces[0].extra_hosts.is_empty());
    assert!(!menu(&g).iter().any(|a| a.id == Some(virus)));
    pick(&mut g, |a| a.id == Some(weapon));
    assert_eq!(g.deal.chance.counter(), counter + 1);
    assert_eq!(g.rig.pieces[0].extra_hosts, [virus, weapon]);
    assert_eq!(g.rig.memory(), 0);
    assert!(g.deal.runner.deck.contains(&virus));
}

#[test]
fn nihilist_can_spend_two_different_sources_and_corp_can_deny_the_draw() {
    let mut g = test_game(Side::Runner, &[], 4, 10);
    g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
    place(&mut g, id("the_nihilist").unwrap(), 0, None).unwrap();
    place(&mut g, id("fermenter").unwrap(), 0, None).unwrap();
    pick(&mut g, |a| a.rig == Some(1));
    assert_eq!(g.rig.pieces[0].virus, Some(2));
    let top = g.deal.corp.deck[0];
    test_runner_start(&mut g).unwrap();
    pick(&mut g, |a| {
        a.trigger == Some("turnStart") && a.rig == Some(0)
    });
    pick(&mut g, |a| a.answer == Some(true));
    pick(&mut g, |a| a.rig == Some(1));
    pick(&mut g, |a| a.rig == Some(0));
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.rig.pieces[0].virus, Some(1));
    let mut allow = g.clone();
    pick(&mut allow, |a| a.answer == Some(false));
    assert_eq!(allow.deal.runner.hand.len(), 2);
    assert_eq!(allow.identity.power, 0);
    pick(&mut g, |a| a.answer == Some(true));
    assert!(g.deal.runner.hand.is_empty());
    assert_eq!(g.discard[0].last(), Some(&top));
    assert_eq!(g.archives_public.last(), Some(&false));
    assert_eq!(g.identity.power, 1);
    assert_eq!(g.rig.first_trash, Some(g.serial));
}

#[test]
fn nihilist_trash_enables_interference_operations_on_the_following_corp_turn() {
    let mut g = test_game(Side::Runner, &[], 0, 10);
    let operations = ["oppo_research", "active_policing", "bring_them_home"];
    g.deal.corp.hand = operations.map(|name| id(name).unwrap()).into();
    g.credits[0] = 10;
    place(&mut g, id("the_nihilist").unwrap(), 0, None).unwrap();
    g.rig.pieces[0].virus = Some(2);
    g.phase = Phase::Start;
    pass(&mut g);
    pick(&mut g, |a| a.answer == Some(true));
    for _ in 0..2 {
        pick(&mut g, |a| a.rig == Some(0));
    }
    assert_eq!(g.side, Side::Corp);
    for trash in [false, true] {
        let mut branch = g.clone();
        pick(&mut branch, |a| a.answer == Some(trash));
        pass(&mut branch);
        pick(&mut branch, |a| a.kind == "end-turn");
        pass(&mut branch); // End the Runner turn.
        pass(&mut branch); // Mandatory Corp draw.
        pass(&mut branch);
        assert_eq!((branch.side, branch.phase), (Side::Corp, Phase::Action));
        let actions = menu(&branch);
        for name in operations {
            assert_eq!(
                actions
                    .iter()
                    .any(|a| a.kind == "play" && a.id == id(name).ok()),
                trash,
                "{name}"
            );
        }
        assert!(!crate::menu::available(&branch, "game_over"));
    }
}

#[test]
fn jeitinho_only_scores_after_all_three_centrals_and_can_win_on_zero_points() {
    let mut g = test_game(Side::Runner, &[], 0, 0);
    let id = id("jeitinho").unwrap();
    g.scored[RUNNER] = vec![id, id];
    place(&mut g, id, 0, None).unwrap();
    g.rig.successful_centrals = HQ | RD;
    let mut two = g.clone();
    test_turn_end(&mut two).unwrap();
    assert_eq!(two.rig.pieces.len(), 1);
    g.rig.successful_centrals = ALL;
    test_turn_end(&mut g).unwrap();
    pick(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.winner, Some(Side::Runner));
    assert_eq!(g.reason, Some("jeitinho"));
    assert_eq!(g.points[RUNNER], 0);
    assert_eq!(g.scored[RUNNER].len(), 3);
    assert!(g.discard[RUNNER].is_empty());
}

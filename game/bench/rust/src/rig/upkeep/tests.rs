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
    trigger(&mut g, 0).unwrap();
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
fn jeitinho_only_scores_after_all_three_centrals_and_can_win_on_zero_points() {
    let mut g = test_game(Side::Runner, &[], 0, 0);
    let id = id("jeitinho").unwrap();
    g.scored[RUNNER] = vec![id, id];
    place(&mut g, id, 0, None).unwrap();
    g.rig.successful_centrals = HQ | RD;
    let mut two = g.clone();
    turn_end(&mut two).unwrap();
    assert_eq!(two.rig.pieces.len(), 1);
    g.rig.successful_centrals = ALL;
    turn_end(&mut g).unwrap();
    pick(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.winner, Some(Side::Runner));
    assert_eq!(g.reason, Some("jeitinho"));
    assert_eq!(g.points[RUNNER], 0);
    assert_eq!(g.scored[RUNNER].len(), 3);
    assert!(g.discard[RUNNER].is_empty());
}

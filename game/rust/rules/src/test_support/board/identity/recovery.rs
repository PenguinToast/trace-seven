use super::*;
use crate::{
    Game,
    mission::Mission,
    setup::{Setup, Site},
};

fn scenario(corp_identity: Option<&str>) -> Board {
    let mut decks = crate::test_support::rig::starter_decks();
    if let Some(identity) = corp_identity {
        decks[0].identity = id(identity).unwrap();
    }
    let ice = id("eli_1_0").unwrap();
    let root = id("red_herrings").unwrap();
    decks[0].copies = vec![ice; 20];
    decks[0].copies.push(root);
    decks[1].identity = id("adam_compulsive_hacker").unwrap();
    let setup = Setup {
        servers: vec![Site {
            id: "hq".into(),
            ice: vec![ice],
            root: vec![root],
        }],
        ..Setup::default()
    };
    let state =
        Game::recorded_deal("adam", decks, Some((Mission::new("theft").unwrap(), setup))).unwrap();
    Board::start(state, "adam".into())
}

fn assert_hq(b: &Board) {
    let s = b.game.servers.iter().find(|s| s.id == "hq").unwrap();
    let prints = |pile: &[Piece]| pile.iter().map(|p| p.id.name()).collect::<Vec<_>>();
    assert_eq!(prints(&s.ice), ["eli_1_0"]);
    assert_eq!(prints(&s.root), ["red_herrings"]);
}

// tests/server/directiveRecovery.test.ts:8
#[test]
fn a_saved_directive_choice_keeps_the_scenario_installations_and_draws_once() {
    let mut live = scenario(None);
    let mut restored = live.reopen();
    for b in [&mut live, &mut restored] {
        assert_eq!(b.game.side, Runner);
        assert!(b.game.runner.hand.is_empty());
        assert!(b.offers().iter().any(|v| v["id"] == "find_the_truth"));
        assert_hq(b);
        exact(b, Action::Name(id("find_the_truth").unwrap()));
        assert_hq(b);
        assert_eq!(b.game.runner.hand.len(), 5);
        assert_eq!(b.game.corp.hand.len(), 5);
    }
    assert_eq!(frame(&live, Runner), frame(&restored, Runner));
}

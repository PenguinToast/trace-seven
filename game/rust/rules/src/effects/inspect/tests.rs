use super::*;
use crate::{
    test_support::{restore, table},
    view::view,
};

/// White Hat, Invasion of Privacy, Ibrahim Salem, and the matching-kind
/// shuffle all let one seat choose physical cards in the other seat's hand.
#[test]
fn inspections_offer_only_eligible_prints_independently_of_opposing_hand_order() {
    for (step, chooser, hand, prints) in [
        (
            RevealHq(2),
            Runner,
            ["ice_wall", "hedge_fund", "ice_wall"],
            &["hedge_fund", "ice_wall", "ice_wall"][..],
        ),
        (
            RevealGripToTrash(2),
            Corp,
            ["sure_gamble", "mimic", "daily_casts"],
            &["daily_casts", "sure_gamble"],
        ),
        (
            TrashNamed(Kind::Event),
            Corp,
            ["sure_gamble", "daily_casts", "dirty_laundry"],
            &["dirty_laundry", "sure_gamble"],
        ),
        (
            ShuffleGrip {
                kind: Kind::Event,
                max: 2,
            },
            Corp,
            ["sure_gamble", "mimic", "dirty_laundry"],
            &["dirty_laundry", "sure_gamble"],
        ),
    ] {
        let mut g = table();
        let owner = chooser.other();
        g.active = chooser;
        g.side = chooser;
        let cards = &mut g.player_mut(owner).hand;
        cards.truncate(hand.len());
        for (card, print) in cards.iter_mut().zip(hand) {
            card.id = id(print).unwrap();
        }
        let private: Vec<_> = g.player(owner).hand.iter().map(|p| g.handle(p)).collect();
        let source = g.player(chooser).identity.uid;
        let mut other = restore(&g);
        other.player_mut(owner).hand.reverse();
        for game in [&mut g, &mut other] {
            begin(game, source, step).unwrap();
        }
        let menu = g.actions();
        assert_eq!(menu, other.actions());
        let seen = g.observe(chooser, &menu).unwrap();
        assert!(seen == other.observe(chooser, &other.actions()).unwrap());
        assert!(g.observe(owner, &menu).is_err());
        let board = view(&g, chooser, &menu);
        assert_eq!(board, view(&other, chooser, &other.actions()));
        let rows = board["actions"].as_array().unwrap();
        assert_eq!(rows.len(), menu.len());
        assert_eq!(
            menu.iter()
                .filter(|a| matches!(a, Action::Select(_)))
                .count(),
            prints.len()
        );
        for (i, &print) in prints.iter().enumerate() {
            let offer = &seen.offers[i];
            assert_eq!(offer.id, Some(id(print).unwrap()));
            assert!(offer.card_pick && offer.card.is_none());
            assert_eq!(rows[i]["id"], print);
            assert_eq!(rows[i]["kind"], offer.kind.key());
            assert_eq!(
                rows[i]["pickPurpose"].as_str(),
                offer.pick_purpose.map(crate::terms::PickPurpose::key)
            );
            assert_eq!(rows[i]["cardPick"], true);
            assert!(rows[i].get("card").is_none());
        }
        assert!(private.iter().all(|h| !board.to_string().contains(h)));
        let Action::Select(uid) = menu[0] else {
            panic!()
        };
        let mut g = restore(&g);
        g.apply(Action::Select(uid)).unwrap();
        if matches!(step, TrashNamed(_)) {
            assert!(g.runner.discard.iter().any(|p| p.uid == uid));
            continue;
        }
        let mut g = restore(&g);
        let menu = g.actions();
        assert!(!menu.contains(&Action::Select(uid)));
        let next = view(&g, chooser, &menu);
        assert!(private.iter().all(|h| !next.to_string().contains(h)));
        if !matches!(step, ShuffleGrip { .. }) {
            assert_eq!(next["pickProgress"]["picked"].as_array().unwrap().len(), 1);
        }
        g.apply(Action::Answer(false)).unwrap();
        assert!(!g.player(owner).hand.iter().any(|p| p.uid == uid));
        assert_eq!(g.player(owner).hand.len(), 2);
    }
}

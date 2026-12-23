//! Physical handles in the journal are captured on the relevant side of
//! each movement. A print alone cannot identify a choice from the deck.
use crate::{
    Action, Location, Occurrence,
    Side::{Corp, Runner},
    Source, id,
    test_support::{install, restore, table},
};

#[test]
fn a_same_title_or_group_reveal_does_not_identify_a_later_private_choice() {
    for n in [1, 2] {
        let mut g = table();
        let cleaver = id("cleaver").unwrap();
        for p in &mut g.runner.deck[..2] {
            p.id = cleaver;
        }
        g.begin_recording();
        g.reveal_group(Runner, vec![cleaver; n], Some(Location::Deck), false);
        let p = g.runner.deck.remove(1);
        let old = Source::from(&p);
        g.give_to_hand(p, Location::Deck);
        let in_hand = Source::from(g.runner.hand.last().unwrap());
        assert_ne!(old.handle, in_hand.handle);
        assert_eq!(old.uid, in_hand.uid);
        assert!(matches!(&g.activity().events.last().unwrap().fact,
            Occurrence::ToHand{card,from:Location::Deck,public:false,revealed:false} if *card==in_hand));
    }
}

#[test]
fn facedown_trash_records_installed_and_held_origins_before_rotating_handles() {
    let mut g = table();
    let uid = install(&mut g, "spin_doctor");
    let p = g
        .server_mut("hq")
        .unwrap()
        .root
        .iter_mut()
        .find(|p| p.uid == uid)
        .unwrap();
    p.rezzed = false;
    let installed = Source::from(&*p);
    let prior = Source::from(&g.corp.hand[0]);
    g.begin_recording();
    g.trash_corp_group(Corp, vec![uid], false).unwrap();
    g.trash_hq_group(vec![prior.uid], crate::state::HqTrash::Private)
        .unwrap();
    let events: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|event| match &event.fact {
            Occurrence::Trash {
                card, from, faceup, ..
            } => Some((*card, from.clone(), *faceup)),
            _ => None,
        })
        .collect();
    assert_eq!(
        events,
        [
            (installed, Location::Installed(Some("hq".into())), false),
            (prior, Location::Hand, false)
        ]
    );
    for card in [installed, prior] {
        let moved = g.corp.discard.iter().find(|p| p.uid == card.uid).unwrap();
        assert_ne!(moved.handle, card.handle);
        assert!(!moved.faceup);
    }
}

#[test]
fn simultaneous_draws_remember_hand_handles_after_an_interrupted_replacement() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    install(&mut g, "the_class_act");
    g.runner.deck[0].id = id("cleaver").unwrap();
    let kept = g.runner.deck[0].uid;
    let bottom = g.runner.deck[1].uid;
    let corp = g.corp.deck[0].uid;
    g.begin_recording();
    g.draw_together(1).unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(bottom)).unwrap();
    assert_eq!(g.runner.deck.last().unwrap().uid, bottom);
    let draws: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            Occurrence::Draw { side, cards } => Some((*side, cards.clone())),
            _ => None,
        })
        .collect();
    let corp_card = Source::from(g.corp.hand.iter().find(|p| p.uid == corp).unwrap());
    let runner_card = Source::from(g.runner.hand.iter().find(|p| p.uid == kept).unwrap());
    assert_eq!(
        draws,
        [(Corp, vec![corp_card]), (Runner, vec![runner_card])]
    );
}

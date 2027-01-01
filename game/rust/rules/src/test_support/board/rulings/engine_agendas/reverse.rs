use super::*;
use crate::Event::TurnStarted;
use crate::corp_extra::orders::Choice;
use crate::test_support::board::identity::{deal, start};

const GENESIS: &str = "reboot_project_genesis";

#[test]
fn the_reboot_greenhouse_places_five_only_on_the_copy_selected_after_recovery() {
    let name = "reboot_jinteki_biotech_life_imagined";
    let mut b = deal("biotech", name, "history:reboot-new_normal:");
    exact(&mut b, Action::Keep);
    exact(&mut b, Action::Keep);
    exact(&mut b, Action::CorpChoice(Choice::Amount(3)));
    finish(&mut b);
    let first = install(&mut b, "ice_wall", "rd");
    let second = install(&mut b, "ice_wall", "hq");
    act(&mut b, Corp);
    let identity = b.game.corp.identity.uid;
    ability(&mut b, identity, 0);
    choose(&mut b, first);
    assert_eq!(
        (piece(&b, first).advancement, piece(&b, second).advancement),
        (5, 0)
    );
    assert_eq!(b.game.corp.clicks, 0);
    assert_eq!(frame(&b, Runner)["corp"]["identity"]["face"], 3);
}

#[test]
fn injunction_retains_its_reverse_on_derez_but_returns_to_the_front_when_trashed_or_added() {
    let patent = "reboot_patent_acquisition";
    let mut b = setup(Corp);
    let p = score(&mut b, patent);
    resolve(&mut b, |_, a| mode(a, "hq"));
    let installed = piece(&b, p);
    assert_eq!(installed.id.name(), "reboot_injunction");
    assert!(installed.rezzed);
    assert_eq!(run::live_subroutines(&b.game, installed).count(), 2);
    assert!(!has(&b.game.corp.scored, p));
    b.game.derez(p).unwrap();
    assert_eq!(piece(&b, p).id.name(), "reboot_injunction");
    b.game.rez(p, 0).unwrap();
    settle(&mut b);
    b.game.corp.clicks = 2;
    ability(&mut b, p, 0);
    assert_eq!(piece(&b, p).id.name(), patent);
    assert!(has(&b.game.corp.scored, p) && b.game.this_turn.scored);
    assert_eq!((b.game.corp.points, b.game.corp.clicks), (1, 1));
    let q = claim(&mut b, patent, 0);
    resolve(&mut b, |_, a| mode(a, "rd"));
    b.game.trash_by(Runner, q).unwrap();
    assert_eq!(piece(&b, q).id.name(), patent);
    assert!(has(&b.game.corp.discard, q));
}

#[test]
fn the_two_genesis_copies_share_a_secret_reverse_and_revert_independently() {
    let mut decks = crate::test_support::rig::starter_decks();
    let front = id(GENESIS).unwrap();
    let back = id("reboot_cocytus").unwrap();
    decks[0].copies.extend([front, front]);
    let mut b = Board::start(
        crate::Game::new("versions", decks).unwrap(),
        "versions".into(),
    );
    assert!(b.game.corp.hand.is_empty());
    exact(&mut b, Action::CorpChoice(Choice::Reverse(back)));
    assert_eq!(b.game.corp.hand.len(), 5);
    assert!(!frame(&b, Runner).to_string().contains(back.name()));
    let copies = b
        .game
        .corp
        .deck
        .iter()
        .chain(&b.game.corp.hand)
        .filter(|p| p.id == front)
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    assert_eq!(copies.len(), 2);
    start(&mut b, Corp);
    for copy in copies {
        if !has(&b.game.corp.hand, copy) {
            let p = b.game.take(copy).unwrap();
            b.game.corp.hand.push(p);
        }
        b.game.install_corp(copy, "new".into(), 0).unwrap();
        settle(&mut b);
        b.game.rez(copy, 0).unwrap();
        settle(&mut b);
        assert_eq!(piece(&b, copy).power, 3);
        for _ in 0..3 {
            emit(&mut b, copy, TurnStarted);
            resolve(&mut b, |_, a| mode(a, "hq"));
        }
        assert_eq!(piece(&b, copy).id, back);
        assert!(piece(&b, copy).rezzed);
        assert!(has(&b.game.server("hq").unwrap().ice, copy));
        b.game.return_to_hand(copy).unwrap();
        assert_eq!(piece(&b, copy).id, front);
        assert!(has(&b.game.corp.hand, copy));
    }
}

#[test]
fn the_acheron_reverse_recycles_two_archived_cards_and_phlegethon_protects_its_own_server() {
    let mut b = setup(Corp);
    let first = discard(&mut b, "hedge_fund");
    let second = discard(&mut b, "ice_wall");
    let left = discard(&mut b, "hedge_fund");
    let host = live(&mut b, "reboot_consolidation", "hq");
    let slot = format!("host/{}", b.game.uid(host));
    let p = live(&mut b, GENESIS, &slot);
    for _ in 0..3 {
        emit(&mut b, p, TurnStarted);
        resolve(&mut b, |b, a| {
            mode(a, &slot)
                .or_else(|| card(b, a, first))
                .or_else(|| card(b, a, second))
                .or_else(|| accept(b))
        });
    }
    assert_eq!(piece(&b, p).id.name(), "reboot_acheron");
    assert_eq!(piece(&b, p).host, Some(host));
    assert!(has(&b.game.corp.discard, left));
    assert!(has(&b.game.corp.deck, first) && has(&b.game.corp.deck, second));
    let bank = b.game.corp.credits;
    emit(&mut b, p, TurnStarted);
    assert_eq!(b.game.corp.credits, bank + 1);
    live(&mut b, "reboot_phlegethon", "hq");
    let n = b.game.runner.hand.len();
    act(&mut b, Runner);
    for (server, expected) in [("rd", n), ("hq", n - 2)] {
        start_run(&mut b, server);
        assert_eq!(b.game.runner.hand.len(), expected);
        resolve(&mut b, |b, _| {
            next(b, Action::Encounter(run::Choice::JackOut))
        });
    }
}

#[test]
fn iris_opens_with_fixed_consolidation_and_two_discounted_asset_slots() {
    let mut b = deal("iris", "reboot_iris_capital_trading_tomorrow", "starter");
    assert!(b.game.corp.hand.is_empty());
    b.choose(|a| a["server"] == "hq");
    assert_eq!(b.game.corp.hand.len(), 5);
    let host = b
        .game
        .server("hq")
        .unwrap()
        .root
        .iter()
        .find(|p| p.id.name() == "reboot_consolidation")
        .unwrap()
        .uid;
    assert!(piece(&b, host).rezzed);
    let slot = format!("host/{}", b.game.uid(host));
    start(&mut b, Corp);
    let open = |b: &Board, uid| {
        b.game
            .install_destinations(piece(b, uid))
            .any(|(site, _)| site == slot)
    };
    for name in ["hostile_takeover", "snare", "chairman_hiro"] {
        let target = hand(&mut b, name);
        assert!(!open(&b, target), "{name}");
    }
    let mut children = Vec::new();
    for name in ["pad_campaign", "adonis_campaign"] {
        let target = install(&mut b, name, &slot);
        children.push(target);
        let p = piece(&b, target);
        assert_eq!(p.host, Some(host));
        assert_eq!(
            b.game.rez_quote(p).unwrap().paid,
            p.id.card().cost.unwrap() - 1
        );
    }
    let extra = hand(&mut b, "pad_campaign");
    assert!(!open(&b, extra));
    hand(&mut b, "manegarm_skunkworks");
    act(&mut b, Runner);
    start_run(&mut b, "hq");
    assert!(!crate::corp_extra::selection::swappable(&b.game).any(|p| p.uid == host));
    let mut accessed = std::collections::HashSet::new();
    resolve(&mut b, |b, _| {
        if let Some(uid) = b.game.accessed_card() {
            assert_ne!(uid, host);
            accessed.insert(uid);
        }
        b.game.actions().iter().position(|a| {
            matches!(
                a, Action::Encounter(crate::run::Choice::Root(uid)) if children.contains(uid)
            )
        })
    });
    assert!(children.iter().all(|uid| accessed.contains(uid)));
    b.game.trash_by(Runner, host).unwrap();
    assert!(b.game.derez(host).is_err());
    b.game.return_to_hand(host).unwrap();
    b.game.remove_from_game(host).unwrap();
    b.game.trash_installed(None, host).unwrap();
    assert!(installed(&b, host) && piece(&b, host).rezzed);
    assert_eq!(
        b.game.installed().filter(|p| p.host == Some(host)).count(),
        2
    );
}

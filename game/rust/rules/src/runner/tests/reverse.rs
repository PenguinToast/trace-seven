use super::*;

#[test]
fn a_heap_install_turns_over_the_same_copy_and_trashing_restores_the_front() {
    let mut game = table();
    let mut p = game.runner.deck.pop().unwrap();
    p.id = id("reboot_hype").unwrap();
    p.faceup = true;
    let uid = p.uid;
    game.runner.discard.push(p);
    install_heap_program(&mut game, uid).unwrap();
    game.settle().unwrap();
    let mut game = restore(&game);
    assert_eq!(game.piece(uid).unwrap().id, id("reboot_hope").unwrap());
    let wallet = game.runner.credits;
    game.trigger(uid, crate::Event::Stolen).unwrap();
    game.settle().unwrap();
    assert_eq!(game.runner.credits, wallet);
    let discarded = game.runner.discard.last().unwrap();
    assert_eq!(discarded.uid, uid);
    assert_eq!(discarded.id, id("reboot_hype").unwrap());
}

#[test]
fn an_ice_rez_switches_the_tax_to_a_discount_only_on_its_host() {
    let mut game = table();
    let host = install(&mut game, "ice_wall");
    let source = install(&mut game, "reboot_molotov");
    let breaker = install(&mut game, "corroder");
    assert!(bonuses(&game).any(|m| m == Modifier::IceRezTax(2)));
    ice_rezzed(&mut game, host, true).unwrap();
    game.settle().unwrap();
    let mut game = restore(&game);
    let card = game.piece(source).unwrap();
    assert_eq!(card.id, id("reboot_blaze").unwrap());
    assert_eq!(card.host, Some(host));
    assert_eq!(card.credits, 1);
    assert!(!bonuses(&game).any(|m| m == Modifier::IceRezTax(2)));
    assert_eq!(crate::pay::ability(&game, breaker), game.runner.credits);
    game.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..16 {
        if game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == crate::run::Window::EncounterIce)
        {
            break;
        }
        game.apply(Action::Continue).unwrap();
    }
    assert_eq!(crate::pay::ability(&game, breaker), game.runner.credits + 1);
    assert_eq!(crate::pay::ability(&game, source), game.runner.credits);
    game.trash(host).unwrap();
    assert!(
        game.runner
            .discard
            .iter()
            .any(|p| p.uid == source && p.id == id("reboot_molotov").unwrap())
    );
}

#[test]
fn successful_event_installs_its_reverse_and_pays_only_for_icebreakers() {
    let mut game = table();
    game.corp.hand.clear();
    let uid = play(&mut game, "reboot_futureproofing");
    let after_play = game.runner.credits;
    assert!(
        !game
            .actions()
            .contains(&Action::Runner(Choice::Run("archives".into())))
    );
    game.apply(Action::Runner(Choice::Run("hq".into())))
        .unwrap();
    for _ in 0..32 {
        if game.run.is_none() {
            break;
        }
        game.apply(Action::Continue).unwrap();
    }
    let mut game = restore(&game);
    assert!(game.runner.resolving.is_empty());
    assert!(game.runner.discard.is_empty());
    assert_eq!(game.piece(uid).unwrap().id, id("reboot_epiph4ny").unwrap());
    assert_eq!(game.runner.credits, after_play);
    assert_eq!(
        crate::pay::install(&game, id("corroder").unwrap()),
        after_play + 7
    );
    assert_eq!(crate::pay::install(&game, id("djinn").unwrap()), after_play);
    game.return_to_hand(uid).unwrap();
    assert_eq!(
        game.piece(uid).unwrap().id,
        id("reboot_futureproofing").unwrap()
    );
}

//! Attacked roots, temporary subtype changes, and suppression.
use super::*;
use crate::{run::Choice, view};

fn fire(b: &mut Board, root: Uid, credits: i16, clicks: u8) {
    let server = site(b, root);
    let source = install(b, "light_the_fire", "");
    act(b, Runner);
    b.game.runner.clicks = clicks;
    b.game.runner.credits = credits;
    activate(b, source);
    if b.game.run.is_none() {
        pick(b, &server);
    }
}

#[test]
fn suppression_disables_on_rez_and_paid_abilities_until_the_root_is_trashed() {
    for print in ["spin_doctor", "calvin_b4l3y"] {
        let mut b = table();
        let card = install(&mut b, print, "new");
        let hand = b.game.corp.hand.len();
        b.hold(Corp, "initiation");
        fire(&mut b, card, 5, 4);
        through(&mut b, |b| {
            b.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Rez{uid,..} if *uid==card))
        });
        rez(&mut b, card);
        assert!(piece(&b, card).rezzed);
        assert!(abilities(&b, card).is_empty());
        finish(&mut b);
        assert!(has(&b.game.corp.discard, card));
        assert_eq!(b.game.corp.hand.len(), hand);
    }
}

#[test]
fn a_prevented_success_leaves_the_attacked_root_blank_during_access() {
    for print in ["bellona", "project_vacheron", "urtica_cipher"] {
        let mut b = table();
        hold_agendas(&mut b, "transport_monopoly", 1, 2);
        let source = b.game.corp.scored[0].uid;
        let root = install(&mut b, print, "new");
        b.hold(Corp, "initiation");
        fire(&mut b, root, 0, 4);
        during(&mut b, |a| {
            a["id"] == "transport_monopoly" && a["kind"] == "ability"
        });
        if print != "urtica_cipher" {
            during(&mut b, |a| a["access"] == "steal");
        }
        finish(&mut b);
        assert_eq!(piece(&b, source).agenda, 1);
        assert_eq!(b.game.runner.hand.len(), 4);
        assert_eq!(has(&b.game.runner.scored, root), print != "urtica_cipher");
        assert_eq!(installed(&b, root), print == "urtica_cipher");
        assert_eq!(piece(&b, root).agenda, 0);
    }
}

#[test]
fn ansel_protects_the_facedown_root_from_trash_without_reenabling_its_ability() {
    let mut b = table();
    let trap = install(&mut b, "urtica_cipher", "new");
    let remote = site(&b, trap);
    live(&mut b, "ansel_1_0", &remote);
    fire(&mut b, trap, 5, 1);
    through(&mut b, |b| {
        b.game
            .actions()
            .contains(&Action::Encounter(Choice::Decline))
    });
    choose_action(&mut b, Action::Encounter(Choice::Decline));
    finish(&mut b);
    assert!(b.game.this_turn.successful.servers().contains(&remote));
    assert_eq!(b.game.runner.hand.len(), 4);
    assert!(installed(&b, trap));
}

fn rez_windows(b: &mut Board, ice: Uid) -> Vec<String> {
    let mut windows = Vec::new();
    explicit(b, Action::Run("rd".into()));
    for _ in 0..50 {
        if b.game.run.is_none() {
            return windows;
        }
        let menu = b.game.actions();
        if menu
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==ice))
        {
            windows.push(b.game.window().unwrap().into());
        }
        let pass = if menu.contains(&Action::Continue) {
            Action::Continue
        } else {
            Action::Encounter(Choice::Leave)
        };
        explicit(b, pass);
    }
    panic!("unresolved R&D run");
}

#[test]
fn hush_suppresses_extra_rez_windows_but_preserves_normal_approach() {
    let mut b = table();
    let ice = install(&mut b, "rime", "rd");
    top(&mut b, "hedge_fund");
    act(&mut b, Runner);
    assert!(rez_windows(&mut b, ice).iter().any(|s| s == "initiation"));
    let hush = hosted(&mut b, "hush", ice);
    assert_eq!(piece(&b, hush).host, Some(ice));
    assert_eq!(rez_windows(&mut b, ice), ["approach-ice"]);
    b.game.trash(hush).unwrap();
    b.game.settle().unwrap();
    finish(&mut b);
    assert!(rez_windows(&mut b, ice).iter().any(|s| s == "initiation"));
}

#[test]
fn leaving_bellona_is_neither_a_trash_nor_a_use_of_loups_ability() {
    let mut b = table();
    identity::identity(&mut b, "rene_loup_arcemont_party_animal");
    let virus = install(&mut b, "audrey_v2", "");
    let bellona = archived(&mut b, "bellona");
    let root = install(&mut b, "spin_doctor", "new");
    act(&mut b, Runner);
    b.run("archives");
    finish(&mut b);
    assert!(has(&b.game.corp.discard, bellona));
    assert_ne!(b.game.runner_state.access_trash, Some(b.game.serial));
    assert_eq!((b.game.runner.hand.len(), piece(&b, virus).virus), (5, 0));
    b.run(&site(&b, root));
    during(&mut b, |a| a["access"] == "trash");
    assert!(b.game.activity().events.iter().any(|e| matches!(
        e.fact, Occurrence::Trash { card, by: Some(Runner), .. } if card.uid == root
    )));
    // Smart may already have resolved the reactions. Audrey's paid pump
    // is also legal in the next window and references that same copy.
    if let Some(order) = b.game.actions().into_iter().find(|a| {
        matches!(a, Action::Runner(choice) if b.game.ordered_runner_trigger(choice)
            .is_some_and(|t| t.source == virus && t.event == Event::AccessTrash))
    }) {
        choose_action(&mut b, order);
    }
    finish(&mut b);
    assert!(has(&b.game.corp.discard, root));
    assert_eq!((b.game.runner.hand.len(), piece(&b, virus).virus), (6, 1));
}

#[test]
fn recall_protection_outlasts_the_consumed_whistleblower_name() {
    let mut b = table();
    let source = live(&mut b, "perfect_recall", "new");
    let remote = site(&b, source);
    let score_card = install(&mut b, "greenmail", &remote);
    edit(&mut b, score_card).advancement = 3;
    score(&mut b, score_card);
    assert_eq!(piece(&b, source).power, 2);
    let named = hand(&mut b, "bellona");
    let copy = install(&mut b, "bellona", &remote);
    install(&mut b, "whistleblower", "");
    act(&mut b, Runner);
    b.game.runner.credits = 0;
    b.run(&remote);
    during(&mut b, |a| {
        a["id"] == "perfect_recall" && a["kind"] == "ability"
    });
    identity::choose(&mut b, named);
    through(&mut b, |b| b.offers().iter().any(|a| a["answer"] == true));
    identity::boolean(&mut b, true);
    choose_action(&mut b, Action::Name(crate::id("bellona").unwrap()));
    let choices = |b: &Board| {
        let v = view::view(&b.game, Runner, &[]);
        let names = &v["choices"];
        assert!(!names.to_string().contains(&b.game.uid(named)));
        names
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["valueMessage"].to_string().contains("Bellona"))
            .map(|r| r["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert!(
        b.game
            .run
            .as_ref()
            .unwrap()
            .run_effects()
            .free_steals
            .iter()
            .any(|(print, _)| *print == piece(&b, copy).id)
    );
    assert_eq!(choices(&b), ["perfect_recall", "whistleblower"]);
    through(&mut b, |b| {
        b.game
            .actions()
            .contains(&Action::Encounter(Choice::Root(copy)))
    });
    explicit(&mut b, Action::Encounter(Choice::Root(copy)));
    if b.game.actions().contains(&Action::Encounter(Choice::Leave)) {
        explicit(&mut b, Action::Encounter(Choice::Leave));
    }
    assert!(installed(&b, copy));
    assert!(
        b.game
            .run
            .as_ref()
            .unwrap()
            .run_effects()
            .free_steals
            .is_empty()
    );
    assert_eq!(choices(&b), ["perfect_recall"]);
}

#[test]
fn granting_bioroid_to_f2p_shuts_off_its_credit_break_until_the_encounter_ends() {
    let mut b = table();
    let ice = live(&mut b, "f2p", "rd");
    let lock = install(&mut b, "hakarl_1_0", "rd");
    let payment = live(&mut b, "spin_doctor", "new");
    let pelangi = install(&mut b, "pelangi", "");
    act(&mut b, Runner);
    b.hold(Corp, "initiation");
    b.run("rd");
    through(&mut b, |b| b.game.side == Corp);
    b.game.rez(lock, 0).unwrap();
    b.game.settle().unwrap();
    select(&mut b, lock, payment);
    assert!(!piece(&b, payment).rezzed);
    let run = b.game.run.as_mut().unwrap();
    run.position = 1;
    b.hold(Runner, "encounter-ice");
    through(&mut b, |b| {
        b.game.side == Runner && b.game.window() == Some("encounter-ice")
    });
    assert_eq!(b.game.run.as_ref().unwrap().ice, Some(ice));
    let payment = Action::Encounter(Choice::CreditBreak(2));
    assert!(b.game.actions().contains(&payment));
    ability(&mut b, pelangi, 0);
    choose_action(&mut b, crate::runner::subtype_choice("bioroid"));
    assert!(b.game.ice_has_type(piece(&b, ice), "bioroid"));
    assert!(!b.game.actions().contains(&payment));
    assert_eq!(
        b.game.printed_ability_lock(piece(&b, ice)).unwrap().0.uid,
        lock
    );
    assert!(b.reopen().game.apply(payment).is_err());
    b.hold(Runner, "movement");
    through(&mut b, |b| {
        b.game
            .actions()
            .contains(&Action::Encounter(Choice::Decline))
            || b.game.window() == Some("movement")
    });
    if b.game
        .actions()
        .contains(&Action::Encounter(Choice::Decline))
    {
        choose_action(&mut b, Action::Encounter(Choice::Decline));
    }
    through(&mut b, |b| b.game.window() == Some("movement"));
    assert!(!b.game.ice_has_type(piece(&b, ice), "bioroid"));
}

use super::*;

// Keep approach priority open, as the TS fixture does with its Corp stop.
// Advance one canonical decision at a time until the paid offer is present.
#[track_caller]
fn defend(b: &mut Board, attacked: Uid, root: Uid) {
    let server = site(b, attacked);
    explicit(b, Action::Run(server));
    for _ in 0..12 {
        if b.game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Ability { uid, .. } if *uid == root))
        {
            assert_eq!(b.game.side, Corp);
            activate(b, root);
            return;
        }
        explicit(b, Action::Continue);
    }
    panic!("missing defense for {}", piece(b, root).id.name());
}

#[test]
fn consuming_the_counter_or_tag_denies_the_breach() {
    for print in ["b_1001", "bio_vault", "embolus", "the_red_room"] {
        let mut b = table();
        let agenda = install(&mut b, "project_atlas", "new");
        let server = site(&b, agenda);
        let root = live(
            &mut b,
            print,
            match print {
                "b_1001" => "new",
                "the_red_room" => "hq",
                _ => &server,
            },
        );
        match print {
            "b_1001" => b.game.runner.tags = 1,
            "bio_vault" => edit(&mut b, root).advancement = 2,
            _ => edit(&mut b, root).power = 1,
        }
        runner(&mut b);
        defend(&mut b, agenda, root);
        finish(&mut b);
        assert!(installed(&b, agenda));
        assert_eq!(
            (b.game.runner.tags, piece(&b, root).power),
            (0, 0),
            "{print}"
        );
        if print == "bio_vault" {
            assert!(has(&b.game.corp.discard, root));
        }
    }
}

#[test]
fn approach_defenses_survive_through_the_end_of_the_run() {
    for print in [
        "panic_button",
        "signal_jamming",
        "ryon_knight",
        "self_destruct",
        "georgia_emelyov",
    ] {
        let mut b = table();
        let root = live(
            &mut b,
            print,
            if print == "panic_button" { "hq" } else { "new" },
        );
        let server = site(&b, root);
        let ice = live(
            &mut b,
            "ice_wall",
            if print == "georgia_emelyov" {
                "hq"
            } else {
                &server
            },
        );
        runner(&mut b);
        if print == "ryon_knight" {
            for _ in 0..3 {
                b.kind("credit");
            }
        }
        defend(&mut b, ice, root);
        match print {
            "georgia_emelyov" => b.choose(|a| a["server"] == "hq" || a["mode"] == "hq"),
            "panic_button" => assert_eq!((b.game.corp.hand.len(), b.game.corp.credits), (6, 4)),
            "signal_jamming" => assert!(b.game.run.as_ref().unwrap().run_effects().no_install),
            "ryon_knight" => assert_eq!(b.game.runner.core, 1),
            "self_destruct" => assert!(has(&b.game.corp.discard, ice)),
            _ => unreachable!(),
        }
        through(&mut b, |b| b.game.run.is_none());
        if print == "self_destruct" {
            assert_eq!(b.game.runner.hand.len(), 2);
        }
        if print == "georgia_emelyov" {
            assert_eq!(
                (
                    b.game.runner.hand.len(),
                    b.game.corp.credits,
                    site(&b, root)
                ),
                (4, 3, "hq".into())
            );
        }
    }
}

#[test]
fn breaking_or_firing_a_subroutine_pays_the_corresponding_reward() {
    for print in [
        "fractal_threat_matrix",
        "mason_bellamy",
        "henry_phillips",
        "valley_grid",
        "synth_dna_modification",
        "chief_slee",
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let server = site(&b, root);
        let ap = print == "synth_dna_modification";
        live(
            &mut b,
            if ap { "neural_katana" } else { "ice_wall" },
            &server,
        );
        let breaker = install(&mut b, if ap { "mimic" } else { "cleaver" }, "");
        let cards = [b.game.runner.deck[0].uid, b.game.runner.deck[1].uid];
        b.game.runner.tags = 1;
        attack(&mut b, root);
        if print != "chief_slee" {
            let handle = b.game.uid(breaker);
            during(&mut b, |a| {
                a["card"] == handle && !a["breakQuote"].is_null()
            });
        }
        finish(&mut b);
        match print {
            "chief_slee" => assert_eq!(piece(&b, root).power, 1),
            "fractal_threat_matrix" => assert!(
                cards
                    .into_iter()
                    .all(|uid| has(&b.game.runner.discard, uid))
            ),
            "mason_bellamy" => assert_eq!(b.game.runner.clicks, 2),
            "henry_phillips" => assert_eq!(b.game.corp.credits, 7),
            "valley_grid" => assert_eq!(b.game.hand_limit(Runner), 4),
            "synth_dna_modification" => assert_eq!(b.game.runner.hand.len(), 4),
            _ => unreachable!(),
        }
    }
}

fn blocked(b: &Board, root: Uid) {
    let server = site(b, root);
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["kind"] == "run" && a["server"] == server)
    );
}

#[test]
fn successful_hq_run_removes_the_lock_and_reduces_the_tariff() {
    let mut b = table();
    let block = live(&mut b, "off_the_grid", "new");
    let root = live(&mut b, "reduced_service", "new");
    amount(&mut b, root, 0);
    edit(&mut b, root).power = 2;
    runner(&mut b);
    blocked(&b, block);
    b.run("hq");
    through(&mut b, |b| {
        has(&b.game.corp.discard, block)
            || b.offers().iter().any(|a| a["card"] == b.game.uid(block))
    });
    if !has(&b.game.corp.discard, block) {
        let handle = b.game.uid(block);
        b.choose(|a| a["card"] == handle);
    }
    through(&mut b, |b| {
        has(&b.game.corp.discard, block) && piece(b, root).power == 1
    });
    assert!(has(&b.game.corp.discard, block));
    assert_eq!(piece(&b, root).power, 1);
}

#[test]
fn mwanza_pays_for_four_central_accesses_and_itself() {
    let mut b = table();
    let root = live(&mut b, "mwanza_city_grid", "rd");
    for _ in 0..4 {
        top(&mut b, "ice_wall");
    }
    attack(&mut b, root);
    let handle = b.game.uid(root);
    during(&mut b, |a| a["card"] == handle);
    finish(&mut b);
    assert_eq!(b.game.corp.credits, 15);
}

#[test]
fn front_company_damages_only_the_first_archives_run() {
    let mut b = table();
    let root = live(&mut b, "front_company", "new");
    runner(&mut b);
    blocked(&b, root);
    for _ in 0..2 {
        b.run("archives");
        finish(&mut b);
        assert_eq!(b.game.runner.hand.len(), 3);
    }
}

//! Distinguish optional choices by their visibility and by the exact window
//! where a decision resolves. Each continuation takes a fresh restored copy.
use super::reactions::public_reveals;
use super::*;
use crate::{Action, Occurrence, Side};

// rig:252
#[test]
fn the_start_of_turn_look_is_private_but_a_paid_draw_reveal_is_public() {
    for take in [false, true] {
        let mut look = Board::open(corp(
            json!([{"id":"deep_thought","counters":{"virus":3}}]),
            1,
        ));
        look.kind("credit");
        look.kind("end-turn");
        look.answer(take);
        let mut draw = Board::open(corp(json!(["bug"]), 4));
        draw.kind("draw");
        draw.answer(take);
        assert_eq!(draw.game.runner.credits, if take { 22 } else { 24 });
        let hedge = id("hedge_fund").unwrap();
        for seat in [Side::Corp, Side::Runner] {
            let private = look.game.activity().events.iter().any(|e| matches!(&e.fact,
                Occurrence::Look{side,deck:Side::Corp,ids,..} if *side==seat && ids.contains(&hedge)
            ));
            assert_eq!(private, take && seat == Side::Runner);
            assert_eq!(
                look.game.looks[seat as usize].contains(&(Side::Corp, hedge)),
                private
            );
            assert_eq!(public_reveals(&draw).contains(&"hedge_fund"), take);
        }
    }
}

// rig:317
#[test]
fn predicting_printed_cost_offers_the_prize_only_on_an_exact_hit_including_zero() {
    let mut start = table(json!(["rng_key"]), &[], json!([]), &[]);
    start.run("rd");
    start.pass();
    for claim in ["draw", "gain", "miss", "decline"] {
        let mut b = start.reopen();
        match claim {
            "decline" => b.choose(|a| a["labelMessage"]["key"] == "Decline"),
            "miss" => b.mode(0),
            _ => b.mode(5),
        }
        let hit = matches!(claim, "draw" | "gain");
        assert_eq!(
            b.game.actions().contains(&Action::Answer(true))
                && b.game.actions().contains(&Action::Answer(false)),
            hit
        );
        let mut reveals = public_reveals(&b);
        if hit {
            b.choose(|a| {
                a["labelMessage"]["key"]
                    == if claim == "gain" {
                        "Gain {0} credits"
                    } else {
                        "Draw {0} cards"
                    }
            });
            reveals.extend(public_reveals(&b));
        }
        assert_eq!(b.game.runner.credits, if claim == "gain" { 27 } else { 24 });
        assert_eq!(
            b.game.runner.hand.len(),
            if claim == "draw" { 2 } else { 0 }
        );
        assert_eq!(
            reveals,
            if claim == "decline" {
                vec![]
            } else {
                vec!["hedge_fund"]
            }
        );
    }
    let mut p = position(json!(["rng_key"]), &[], json!([]), &[]);
    p["corp"]["deck"] = json!(["beanstalk_royalties"]);
    let mut zero = Board::open(p);
    zero.run("rd");
    zero.pass();
    zero.mode(0);
    zero.choose(|a| a["labelMessage"]["key"] == "Gain {0} credits");
    assert_eq!(zero.game.runner.credits, 27);
}

// rig:377
#[test]
fn redirecting_pays_for_the_chosen_central_before_declaring_success() {
    let mut start = table(
        json!(["baker",{"id":"ghost_runner","counters":{"credit":2}}]),
        &[],
        json!([]),
        &[],
    );
    start.card("baker");
    start.pass();
    start.pass();
    for dest in ["stay", "rd", "hq"] {
        let mut b = start.reopen();
        b.mode(dest);
        let site = if dest == "stay" { "archives" } else { dest };
        assert_eq!(
            installed(&b, "ghost_runner").unwrap().credits,
            if dest == "stay" { 2 } else { 1 }
        );
        assert!(
            b.game
                .activity()
                .events
                .iter()
                .any(|e| matches!(&e.fact,Occurrence::SuccessfulRun(target) if target==site))
        );
    }
}

// Puzzles preserve each authored copy. Recreate the ordinary starter deal
// here so the normal joint decline option can only be exercised by a real
// merged offer. The ruling fixture sets its starting seat to the Runner.
fn identical_copies(print: &str, archives: bool) -> Board {
    let mut g = super::starter();
    // The normal Rust deal opens a Corp turn after the second Keep.
    // The ruling fixture starts a Runner turn instead.
    g.apply(Action::Keep).unwrap();
    g.apply(Action::Keep).unwrap();
    g.begin_turn(Side::Runner).unwrap();
    g.runner.credits = 10;
    for _ in 0..2 {
        let card = g.create_copy(id(print).unwrap()).unwrap();
        let uid = card.uid;
        g.runner.hand.insert(0, card);
        crate::runner::install_free(&mut g, uid).unwrap();
        g.settle().unwrap();
        // The TS fixture declines a voluntary replacement while installing
        // the second copy. That is a distinct decision from the later skip.
        if matches!(
            g.runner_pending,
            Some(crate::runner::Pending::Memory { .. })
        ) {
            let mut setup = Board::start(g, "rules".into());
            setup.decline();
            g = setup.game;
        }
    }
    if archives {
        let card = g.create_copy(id("hedge_fund").unwrap()).unwrap();
        g.corp.discard.push(card);
    } else {
        let mut ice = g.create_copy(id("rototurret").unwrap()).unwrap();
        ice.rezzed = true;
        g.servers[0].ice.push(ice);
    }
    let mut b = Board::start(g, "rules".into());
    b.until_action();
    b
}

// rig:398
#[test]
fn one_joint_decline_preserves_both_interchangeable_sources_and_their_target() {
    for card in [
        "engolo",
        "laamb",
        "panchatantra",
        "malandragem",
        "heliamphora",
    ] {
        let archives = card == "heliamphora";
        let mut b = identical_copies(card, archives);
        let credits = b.game.runner.credits;
        b.run(if archives { "archives" } else { "hq" });
        if archives {
            b.pass();
        }
        let menu = b.game.actions();
        let runner = crate::view::view(&b.game, Side::Runner, &menu);
        assert_eq!(runner["reaction"]["source"], card);
        assert_eq!(runner["reaction"]["pending"], json!([card]));
        let corp = crate::view::view(&b.game, Side::Corp, &menu);
        assert!(corp["reaction"]["pending"].is_null());
        if matches!(card, "engolo" | "laamb" | "panchatantra") {
            // A hold exposes the single answer alongside the shortcut.
            // Smart shows only the joint decline. Manual keeps just one.
            let no = Action::Answer(false);
            let index = menu.iter().position(|a| *a == no).unwrap();
            let row = &runner["actions"][index];
            assert!(row["answer"] == false || row["mode"] == "decline");
            assert!(!b.game.automation().useful_offer(&no));
            let mut manual = b.reopen();
            manual.game.manual_windows[Side::Runner as usize] = true;
            let g = &manual.game;
            assert!(g.automation().useful_offer(&no));
            assert_eq!(g.actions(), g.legal_actions());
            let shown = crate::view::view(g, Side::Runner, &g.actions());
            assert!(shown["reaction"]["pending"].is_null());
        }
        b.mode(if archives {
            "skip-card"
        } else {
            "skip-encounter"
        });
        assert_eq!(b.game.runner.credits, credits);
        assert_eq!(b.game.rig.iter().filter(|p| p.id.name() == card).count(), 2);
        if archives {
            assert_eq!(pile(&b.game.corp.discard), ["hedge_fund"]);
        } else {
            assert_eq!(
                b.game.run.as_ref().unwrap().phase,
                run::Window::EncounterIce
            );
            let ice = &b.game.servers[0].ice[0];
            assert!(!b.game.ice_has_type(ice, "code gate"));
            assert!(!b.game.ice_has_type(ice, "barrier"));
            assert!(b.game.rig.iter().all(|p| p.used.is_none()));
        }
    }
}

// rig:574
#[test]
fn a_held_encounter_can_spend_the_new_counter_to_boost_a_different_breaker() {
    let mut b = table(
        json!([{"id":"takobi","counters":{"power":1}},"corroder","mimic"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    b.run("hq");
    b.burst("corroder");
    let mut declined = b.reopen();
    declined.answer(false);
    assert_eq!(installed(&declined, "takobi").unwrap().power, 1);
    b.answer(true);
    assert_eq!(installed(&b, "takobi").unwrap().power, 2);
    b.hold(Side::Runner, "encounter-ice");
    b.card("takobi");
    b.card("mimic");
    assert_eq!(installed(&b, "takobi").unwrap().power, 0);
    assert_eq!(strength(&b, "mimic"), 6);
}

#[test]
fn a_saved_joint_decline_is_scoped_to_the_deciding_seat_and_the_current_copies() {
    let mut b = identical_copies("engolo", false);
    b.run("hq");
    let mut restored = b.reopen();
    let g = &mut restored.game;
    let menu = g.actions();
    let skip = menu
        .iter()
        .find(|a| {
            matches!(
                a,
                Action::Runner(crate::runner::Choice::SkipEncounterCopies(_))
            )
        })
        .unwrap()
        .clone();
    assert!(g.observe(Side::Corp, &menu).is_err());
    let runner = g.observe(Side::Runner, &menu).unwrap();
    let offered = &runner.offers[menu.iter().position(|a| a == &skip).unwrap()];
    assert_eq!(
        offered.decline_scope(),
        Some(crate::terms::DeclineScope::Encounter)
    );
    assert_eq!(offered.mode.as_deref(), Some("skip-encounter"));
    // A new target, a lost source or a different activation state must
    // never let an old decline remove the interrupted continuation.
    g.rig[1].used = Some(g.serial);
    assert!(!g.actions().contains(&skip));
    let runner = crate::view::view(g, Side::Runner, &g.actions());
    assert!(runner["reaction"]["pending"].is_null());
    assert!(g.apply(skip).is_err());
    assert_eq!(g.runner.credits, 10);
    assert_eq!(g.rig.len(), 2);
}

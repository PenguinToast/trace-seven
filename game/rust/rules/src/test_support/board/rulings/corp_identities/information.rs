use super::*;
use crate::Occurrence;

const HIRAM: &str = "hiram_0mission_svensson_shadow_of_the_past";

fn looks(b: &Board) -> usize {
    b.game
        .activity()
        .events
        .iter()
        .filter(|e| {
            matches!(
                &e.fact,
                Occurrence::Look {
                    side: Runner,
                    deck: Corp,
                    public_count: false,
                    revealed: false,
                    ..
                }
            )
        })
        .count()
}

fn inspect_install(b: &mut Board, print: &str) -> Uid {
    b.game.begin_recording();
    let uid = install(b, print, "");
    let mut count = 0;
    resolve(b, |b, a| {
        count += looks(b);
        card(b, a, b.game.runner.identity.uid)
    });
    count += looks(b);
    assert_eq!(count, 1, "{print} install, {:?}", b.game.activity().events);
    uid
}

#[test]
fn only_runner_hardware_installs_and_runner_trashes_allow_private_inspection() {
    ruling!(
        [1300, 1307, 1308],
        "Hiram sees each install, never uniqueness, host loss or exposure"
    );
    let mut b = setup(Runner);
    identity(&mut b, HIRAM);
    let old = inspect_install(&mut b, "masterwork_v37");
    inspect_install(&mut b, "masterwork_v37");
    assert!(has(&b.game.runner.discard, old));
    b.game.begin_recording();
    let host = install(&mut b, "leech", "");
    let child = hand(&mut b, "boomerang");
    let card = b.game.take(child).unwrap();
    b.game.host_card(card, host, false).unwrap();
    b.game.trash(host).unwrap();
    b.game.settle().unwrap();
    assert!(has(&b.game.runner.discard, child));
    assert_eq!(looks(&b), 0);
    assert!(b.game.looks[0].is_empty());
    assert!(b.game.revealed.is_empty());
}

#[test]
fn hiram_can_inspect_before_designating_the_installed_hardware_target() {
    ruling!([1301], "Hiram may inspect before Boomerang chooses an ice");
    let mut b = setup(Runner);
    let who = identity(&mut b, HIRAM);
    let ice = install(&mut b, "palisade", "rd");
    install(&mut b, "ice_wall", "hq");
    b.game.begin_recording();
    let hardware = install(&mut b, "boomerang", "");
    let mut observed = false;
    resolve(&mut b, |b, a| {
        if let Some(i) = card(b, a, ice) {
            assert_eq!(looks(b), 1);
            observed = true;
            return Some(i);
        }
        card(b, a, who)
    });
    assert!(observed);
    assert!(
        b.game
            .runner_state
            .marked_ice
            .contains(&(hardware, Some(ice)))
    );
}

#[test]
fn sabotage_is_one_batch_and_precedes_the_look_for_the_hardware_trash() {
    ruling!(
        [1302],
        "Time Bomb’s sabotage finishes before Hiram looks at R&D"
    );
    let mut b = setup(Runner);
    identity(&mut b, HIRAM);
    b.game.successful.push("rd".into());
    let timer = inspect_install(&mut b, "time_bomb");
    edit(&mut b, timer).power = 3;
    let first = top(&mut b, "byte");
    for _ in 0..3 {
        top(&mut b, "palisade");
    }
    b.game.begin_recording();
    b.game.trigger(timer, crate::Event::TurnStarted).unwrap();
    settle(&mut b);
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.runner.discard, timer));
    assert_eq!(b.game.corp.deck[0].uid, first);
    let events = &b.game.activity().events;
    let sabotage=events.iter().position(|e|matches!(&e.fact,Occurrence::Sabotage{source:Some(s),hq:0,cards} if *s==id("time_bomb").unwrap()&&cards.len()==3)).unwrap();
    let inspected=events.iter().position(|e|matches!(&e.fact,Occurrence::Look{side:Runner,deck:Corp,ids,..} if ids==&[id("byte").unwrap()])).unwrap();
    assert!(sabotage < inspected);
    assert_eq!(
        events
            .iter()
            .filter_map(|e| if let Occurrence::Trash { card, .. } = &e.fact {
                Some(card.uid)
            } else {
                None
            })
            .collect::<Vec<_>>(),
        vec![timer]
    );
}

#[test]
fn the_runner_sees_the_hardware_cost_before_breaching_or_picking_a_derez_target() {
    ruling!(
        [1303, 1306],
        "Hiram looks after hardware costs, before the breach or choosing what to derez"
    );
    for (catalog, manual) in [(true, false), (false, true), (false, false)] {
        let mut b = setup(Runner);
        identity(&mut b, HIRAM);
        b.game.begin_recording();
        let target = inspect_install(
            &mut b,
            if catalog {
                "cataloguer"
            } else {
                "maglectric_rapid_748_mod"
            },
        );
        let asset = live(&mut b, "nico_campaign", "new");
        // The original one-target ruling is observable in Manual. In
        // Smart, give the player a real choice after the private look.
        if manual {
            crate::run::configure(&mut b.game, [false, true]);
            crate::run::set_smart(&mut b.game, false, [true, false]);
        } else if !catalog {
            live(&mut b, "nico_campaign", "new");
        }
        let mut seen = false;
        let mut inspections = 0;
        if catalog {
            b.game.runner.clicks = 1;
            b.game.successful.push("rd".into());
            edit(&mut b, target).power = 1;
            finish(&mut b);
            roots::activate(&mut b, target);
        } else {
            start_run(&mut b, "hq");
        }
        resolve(&mut b, |b, a| {
            inspections += looks(b);
            if (catalog && b.game.accessed_card().is_some())
                || (!catalog && card(b, a, asset).is_some())
            {
                assert_eq!(inspections, 1);
                assert!(has(&b.game.runner.discard, target));
                seen = true;
            }
            card(b, a, asset).or_else(|| accept(b))
        });
        assert!(seen);
        if !catalog {
            assert!(!piece(&b, asset).rezzed);
        }
    }
}

#[test]
fn runner_paid_damage_counts_each_hardware_trash_but_never_corp_damage() {
    ruling!(
        [1172, 1304, 1305],
        "Semak-samun’s Runner damage cost triggers Hiram but not Âu Cơ"
    );
    for paid in [true, false] {
        let mut b = setup(Runner);
        identity(&mut b, HIRAM);
        let who = identity(&mut b, "au_co_the_gold_standard_in_clones");
        live(&mut b, if paid { "semak_samun" } else { "tithe" }, "rd");
        b.game.runner.deck.append(&mut b.game.runner.hand);
        for _ in 0..3 {
            hand(&mut b, "boomerang");
        }
        start_run(&mut b, "rd");
        let mut count = 0;
        resolve(&mut b, |b, _| {
            count += looks(b);
            b.game.actions().iter().position(|a| {
                matches!(
                    a,
                    Action::Encounter(run::Choice::TakeDamage(3))
                        | Action::Runner(runner::Choice::OrderPart(_, _))
                )
            })
        });
        count += looks(&b);
        assert_eq!(piece(&b, who).power, if paid { 0 } else { 1 });
        assert_eq!(count, if paid { 3 } else { 0 });
    }
}

#[test]
fn the_named_central_is_secret_until_a_success_and_the_real_run_target_decides() {
    ruling!(
        [1337, 1338, 1339, 1340],
        "Méliès secretly predicts the attacked central, including Eru and Maintenance Access"
    );
    for (mode, choice, face) in [
        ("eru", "archives", 3),
        ("maintenance", "hq", 1),
        ("miss", "rd", 2),
        ("no run", "hq", 0),
    ] {
        let mut b = table();
        let who = identity(&mut b, "melies_u_only_the_brightest");
        discard(&mut b, "hedge_fund");
        roots::start(&mut b);
        super::super::super::identity::through(&mut b, |b| {
            b.offers().iter().any(|a| a["mode"] == choice)
        });
        b.choose(|a| a["mode"] == choice);
        turn(&mut b, Runner);
        assert!(frame(&b, Runner)["corp"]["identity"]["face"].is_null());
        let first = top(&mut b, "hedge_fund");
        if mode == "eru" {
            let ability = install(&mut b, "eru_ayase_pessoa", "");
            finish(&mut b);
            roots::activate(&mut b, ability);
        } else if mode != "no run" {
            play(&mut b, "maintenance_access");
        }
        let mut correct = false;
        resolve(&mut b, |b, _| {
            if b.game.side == Corp && b.game.prompt.is_some_and(|p| p.source == who) {
                let g = &b.game;
                let seen = g.observe(Corp, &g.actions()).unwrap().focus.unwrap();
                assert_eq!(seen.id, Some(piece(b, first).id));
                assert_ne!(seen.uid, g.uid(first));
                assert_eq!(g.announced_pick(&Action::Answer(true)), Some(first));
                assert!(
                    crate::visibility::Board { g, seat: Runner }
                        .rd_focus()
                        .is_none()
                );
                correct = true;
            }
            None
        });
        if mode == "eru" {
            assert!(b.accesses.iter().any(|s| s == "rd"));
        }
        assert_eq!(correct, matches!(mode, "eru" | "maintenance"));
        assert!(has(&b.game.corp.deck, first));
        assert_eq!(piece(&b, who).face, face);
        let pool = b.game.corp.credits;
        turn(&mut b, Corp);
        assert_eq!(b.game.corp.credits, pool + i16::from(mode == "no run"));
        assert_eq!(piece(&b, who).face, 0);
    }
}

#[test]
fn run_credits_from_bad_publicity_cannot_fund_the_cost_of_starting_a_run() {
    ruling!(
        [1383],
        "Earth Station must be paid before receiving bad publicity credits"
    );
    let mut b = setup(Runner);
    identity(&mut b, "earth_station_sea_headquarters");
    b.game.bad_pub = 1;
    b.game.runner.credits = 0;
    let run = Action::Run("hq".into());
    assert!(!b.game.actions().contains(&run));
    assert!(b.game.apply(run).is_err());
    assert!(b.game.ran.is_empty());
    b.game.runner.credits = 1;
    b.run("hq");
    assert_eq!(b.game.run.as_ref().unwrap().credits, 1);
    assert_eq!(b.game.runner.credits, 0);
    resolve(&mut b, |b, _| {
        b.game
            .actions()
            .iter()
            .position(|x| *x == Action::Encounter(run::Choice::JackOut))
    });
}

#[test]
fn reality_plus_pays_between_the_credit_loss_and_the_runner_transfer() {
    ruling!(
        [1395],
        "Reality Plus pays after the Transfer loss and before the Runner gains twice that loss"
    );
    let mut b = setup(Runner);
    let corp = identity(&mut b, "nbn_reality_plus");
    let transfer = hand(&mut b, "transfer_of_wealth");
    let paid = piece(&b, transfer).id.card().cost.unwrap();
    b.game.corp.credits = 1;
    play_copy(&mut b, transfer);
    let mut seen = false;
    resolve(&mut b, |b, a| {
        if b.game.prompt.is_some_and(|p| p.source == corp) {
            seen = true;
            assert_eq!(b.game.corp.credits, 0);
            assert_eq!(b.game.runner.credits, 5 - paid);
            return a
                .iter()
                .position(|x| x["mode"] == "gain")
                .or_else(|| accept(b));
        }
        None
    });
    assert!(seen);
    assert_eq!(b.game.corp.credits, 2);
    assert_eq!(b.game.runner.credits, 7 - paid);
}

#[test]
fn a_prior_safety_first_draw_invalidates_lats_equal_hand_condition() {
    ruling!(
        [374],
        "Lat and another end-of-turn draw check hand size in the chosen order (Safety First fixture)"
    );
    let mut b = setup(Runner);
    let lat = identity(&mut b, "lat_ethical_freelancer");
    let safety = install(&mut b, "safety_first", "");
    b.game.corp.hand.truncate(2);
    b.game.runner.hand.truncate(2);
    b.game.runner.clicks = 0;
    exact(&mut b, Action::EndTurn);
    let mut chosen = false;
    for _ in 0..12 {
        if b.game.active == Corp {
            break;
        }
        let a = b.offers();
        assert!(b.game.prompt.is_none_or(|p| p.source != lat));
        if let Some(i) = card(&b, &a, safety) {
            chosen = true;
            b.choose_index(i, None);
        } else {
            b.choose_index(pass(&a).unwrap(), None);
        }
    }
    assert!(chosen);
    assert_eq!(b.game.runner.hand.len(), 3);
}

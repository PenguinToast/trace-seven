//! Shared identity, score and breaker outcomes from outcomesShared.test.ts.
use super::windows::{in_pile, offered};
use super::*;
use crate::{corp_extra::orders, run::Choice, runner, view};
use trace7_cards::Central;

#[track_caller]
fn pump(g: &mut Game, card: Uid, fee: i16, gain: i16) {
    let print = piece(g, card).id.name();
    let (before, pool) = (run::strength(g, card).unwrap(), g.runner.credits);
    let action = Action::Encounter(Choice::Pump {
        uid: card,
        cost: fee,
        amount: gain,
    });
    assert!(
        g.actions().contains(&action),
        "{print}: {action:?} absent from {:?}",
        g.actions()
    );
    g.apply(action).unwrap();
    play(g, |_, _| None);
    assert_eq!(g.runner.credits, pool - fee, "{print}");
    assert_eq!(run::strength(g, card), Some(before + gain), "{print}");
}

#[track_caller]
fn break_one(g: &mut Game, card: Uid, fee: i16) {
    let print = piece(g, card).id.name();
    let pool = g.runner.credits;
    let action =
        offered(g, card).unwrap_or_else(|| panic!("{print}: expected break in {:?}", g.actions()));
    // A free alternate may own the bulk shortcut. Select the ordinary
    // paid activation explicitly and answer its row picker.
    g.apply(action).unwrap();
    play(g, |_, menu| {
        [Choice::Sub(0), Choice::Done]
            .map(Action::Encounter)
            .into_iter()
            .find(|a| menu.contains(a))
    });
    assert!(g.run.as_ref().unwrap().subs[0].broken, "{print}");
    assert_eq!(g.runner.credits, pool - fee, "{print}");
}

fn next_action(g: &mut Game) {
    drive(g, |g| g.phase == Phase::Action, |_, _| None);
}

fn install(g: &mut Game, print: &str) -> Uid {
    next_action(g);
    let target = add(g, print);
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install { uid, .. } if *uid == target))
        .unwrap();
    g.apply(action).unwrap();
    play(g, |_, _| None);
    assert!(in_pile(&g.rig, target));
    target
}

fn through_hq(g: &mut Game) {
    approach(g, "hq");
    drive(
        g,
        |g| g.run.is_none(),
        |_, menu| {
            [
                Action::Answer(true),
                Action::Runner(runner::Choice::Confirm(true)),
            ]
            .into_iter()
            .find(|a| menu.contains(a))
        },
    );
}

fn face(g: &Game, owner: crate::Side) -> u64 {
    view::view(g, Runner, &g.actions())[owner.name()]["identity"]["face"]
        .as_u64()
        .unwrap_or_default()
}

#[test]
fn dewi_flips_for_a_credit_at_capacity_then_draws_only_with_spare_memory() {
    let mut g = table();
    g.runner.identity.id = id("dewi_subrotoputri_pedagogical_dhalang").unwrap();
    for _ in 0..3 {
        put(&mut g, "unity", "");
    }
    through_hq(&mut g);
    assert_eq!(face(&g, Runner), 0);
    let fourth = put(&mut g, "cleaver", "");
    through_hq(&mut g);
    assert_eq!(face(&g, Runner), 1);
    assert_eq!(g.runner.credits, 31);
    through_hq(&mut g);
    assert_eq!(face(&g, Runner), 1);
    g.trash(fourth).unwrap();
    play(&mut g, |_, _| None);
    through_hq(&mut g);
    assert_eq!(face(&g, Runner), 0);
    assert_eq!(g.runner.credits, 31);
    assert_eq!(g.runner.hand.len(), 1);
}

#[test]
fn all_campuses_reveal_on_the_first_central_and_only_recover_on_a_match() {
    let sites = [
        (Central::Hq, "hq"),
        (Central::Rd, "rd"),
        (Central::Archives, "archives"),
    ];
    for (index, (campus, site)) in sites.into_iter().enumerate() {
        for predicted in [true, false] {
            let mut g = table();
            g.corp.identity.id = id("melies_u_only_the_brightest").unwrap();
            let top = g.corp.deck[0].uid;
            let retrieved = add(&mut g, "seamless_launch");
            let p = g.detach(retrieved).unwrap();
            g.corp.discard.push(p);
            g.active = Corp;
            g.side = Corp;
            g.phase = Phase::End;
            let answer = Action::CorpChoice(orders::Choice::Server(campus));
            drive(&mut g, |g| g.actions().contains(&answer), |_, _| None);
            g.apply(answer).unwrap();
            next_action(&mut g);
            assert_eq!(face(&g, Corp), 0);
            let server = if predicted {
                site
            } else {
                sites[(index + 1) % 3].1
            };
            approach(&mut g, server);
            drive(
                &mut g,
                |g| g.run.is_none(),
                |g, menu| {
                    [Action::Select(retrieved), Action::Answer(true)]
                        .into_iter()
                        .find(|a| g.side == Corp && menu.contains(a))
                },
            );
            assert_eq!(face(&g, Corp), index as u64 + 1, "{site} via {server}");
            assert_eq!(in_pile(&g.corp.discard, top), predicted);
            assert_eq!(in_pile(&g.corp.deck, top), !predicted);
            assert_eq!(in_pile(&g.corp.hand, retrieved), predicted);
            assert_eq!(in_pile(&g.corp.discard, retrieved), !predicted);
            next_action(&mut g);
            g.runner.clicks = 0;
            g.apply(Action::EndTurn).unwrap();
            next_action(&mut g);
            assert_eq!(g.corp.identity.face, 0);
        }
    }
}

#[test]
fn freedom_of_information_rechecks_current_tags_before_scoring() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    let card = put(&mut g, "freedom_of_information", "new");
    g.piece_mut(card).unwrap().advancement = 2;
    g.tag(2).unwrap();
    g.after_action().unwrap();
    play(&mut g, |_, _| None);
    assert!(g.actions().contains(&Action::Score(card)));
    g.remove_tags_by(Runner, 1).unwrap();
    assert!(!g.actions().contains(&Action::Score(card)));
    g.piece_mut(card).unwrap().advancement += 1;
    g.apply(Action::Score(card)).unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(g.corp.points, 2);
}

#[test]
fn dzmz_discounts_only_the_first_program_and_t400_affects_both_capacities() {
    let mut g = table();
    put(&mut g, "dzmz_optimizer", "");
    let diamond = put(&mut g, "t400_memory_diamond", "");
    assert_eq!(runner::max_memory(&g), 6);
    assert_eq!(g.hand_limit(Runner), 6);
    install(&mut g, "unity");
    assert_eq!(g.runner.credits, 28);
    install(&mut g, "cleaver");
    assert_eq!(g.runner.credits, 25);
    g.trash(diamond).unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(runner::max_memory(&g), 5);
    assert_eq!(g.hand_limit(Runner), 5);
}

#[test]
fn carmen_and_marjanah_reduce_install_and_break_costs_after_a_success() {
    for success in [false, true] {
        let mut g = table();
        if success {
            through_hq(&mut g);
        }
        install(&mut g, "carmen");
        assert_eq!(g.runner.credits, if success { 27 } else { 25 });
        let card = put(&mut g, "marjanah", "");
        let ice = rez(&mut g, "palisade", "hq");
        encounter(&mut g, ice);
        pump(&mut g, card, 1, 1);
        break_one(&mut g, card, if success { 1 } else { 2 });
    }
}

#[test]
fn boi_tata_discounts_both_abilities_only_for_a_runner_trash() {
    for actor in [Some(Runner), Some(Corp), None] {
        let mut g = table();
        let card = put(&mut g, "boi_tata", "");
        let victim = put(&mut g, "cleaver", "");
        g.trash_installed(actor, victim).unwrap();
        play(&mut g, |_, _| None);
        let ice = rez(&mut g, "tithe", "hq");
        encounter(&mut g, ice);
        let discount = i16::from(actor == Some(Runner));
        pump(&mut g, card, 3 - discount, 3);
        break_one(&mut g, card, 2 - discount);
    }
}

#[test]
fn unity_and_echelon_count_themselves_and_only_installed_breakers() {
    let mut g = table();
    let unity = put(&mut g, "unity", "");
    let echelon = put(&mut g, "echelon", "");
    put(&mut g, "conduit", "");
    assert_eq!(run::strength(&g, echelon), Some(2));
    let ice = rez(&mut g, "whitespace", "hq");
    encounter(&mut g, ice);
    pump(&mut g, unity, 1, 2);
    g.trash(echelon).unwrap();
    play(&mut g, |_, _| None);
    pump(&mut g, unity, 1, 1);
}

#[test]
fn gauss_rising_tide_and_shibboleth_track_turn_heap_and_either_score_area() {
    let mut g = table();
    let [gauss, tide, decoder] =
        ["gauss", "rising_tide", "shibboleth"].map(|print| put(&mut g, print, ""));
    assert_eq!(run::strength(&g, gauss), Some(4));
    g.serial += 1;
    assert_eq!(run::strength(&g, gauss), Some(1));
    let p = g.create_copy(id("unity").unwrap()).unwrap();
    g.runner.discard.push(p);
    assert_eq!(run::strength(&g, tide), Some(1));
    g.trash(gauss).unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(run::strength(&g, tide), Some(2));
    let card = g.detach(gauss).unwrap();
    g.runner.hand.push(card);
    assert_eq!(run::strength(&g, tide), Some(1));
    for side in [Corp, Runner] {
        for (points, expected) in [(3, 3), (4, 1)] {
            g.player_mut(side).points = points;
            assert_eq!(run::strength(&g, decoder), Some(expected));
        }
        g.player_mut(side).points = 0;
    }
}

#[test]
fn sang_kancil_discounts_a_run_event_but_not_a_basic_run() {
    for event in [false, true] {
        let mut g = table();
        let card = put(&mut g, "sang_kancil", "");
        rez(&mut g, "whitespace", "hq");
        next_action(&mut g);
        if event {
            let source = add(&mut g, "tread_lightly");
            let play = g
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Play { uid, .. } if *uid == source))
                .unwrap();
            g.apply(play).unwrap();
        } else {
            g.apply(Action::Run("hq".into())).unwrap();
        }
        drive(
            &mut g,
            |g| at(g, Window::EncounterIce) && g.side == Runner,
            |_, menu| {
                let hq = Action::Runner(runner::Choice::Run("hq".into()));
                menu.contains(&hq).then_some(hq)
            },
        );
        pump(&mut g, card, if event { 1 } else { 3 }, 2);
        assert_eq!(
            run::strength(&g, card),
            piece(&g, card).id.card().strength.map(|n| n + 2)
        );
    }
}

#[test]
fn alternate_interfaces_and_counter_breakers_also_offer_their_ordinary_prices() {
    for (print, defender, price, power, fee) in [
        ("begemot", "palisade", 0, 0, Some(1)),
        ("euler", "whitespace", 1, 1, Some(2)),
        ("living_mural", "tithe", 1, 2, Some(1)),
        ("nanuq", "tithe", 1, 1, Some(2)),
        ("odore", "tithe", 3, 3, Some(2)),
        ("orca", "tithe", 2, 3, Some(2)),
        ("penrose", "whitespace", 0, 0, Some(1)),
        ("revolver", "tithe", 2, 3, None),
        ("utae", "whitespace", 1, 1, None),
    ] {
        let mut g = table();
        let ice = rez(&mut g, defender, "hq");
        add(&mut g, "sure_gamble");
        let card = put(&mut g, print, "");
        if print == "begemot" {
            assert_eq!(run::strength(&g, card), Some(3));
        }
        encounter(&mut g, ice);
        if power > 0 {
            pump(&mut g, card, price, power);
        }
        if let Some(fee) = fee {
            break_one(&mut g, card, fee);
        }
    }
}

#[test]
fn printed_click_and_credit_breaks_charge_the_selected_rows_and_close_f2p_while_tagged() {
    for (print, clicks, credits, slots) in [
        ("ansel_2_0", 2, 0, 2),
        ("bran_1_0", 1, 0, 1),
        ("bumi_1_0", 1, 0, 1),
        ("hakarl_1_0", 1, 0, 1),
        ("n_pot", 0, 3, 1),
        ("f2p", 0, 2, 1),
    ] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        encounter(&mut g, ice);
        let action = Action::Encounter(if clicks > 0 {
            Choice::ClickBreak(clicks)
        } else {
            Choice::CreditBreak(credits)
        });
        if print == "f2p" {
            g.runner.tags = 1;
            assert!(!g.actions().iter().any(|a| matches!(
                a,
                Action::Encounter(Choice::ClickBreak(_) | Choice::CreditBreak(_))
            )));
            g.runner.tags = 0;
        }
        assert!(g.actions().contains(&action), "{print}");
        g.apply_break(action, &g.uid(ice), (0..slots).collect())
            .unwrap();
        assert_eq!(g.runner.clicks, 4 - clicks, "{print}");
        assert_eq!(g.runner.credits, 30 - credits, "{print}");
        assert_eq!(
            g.run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .filter(|s| s.broken)
                .count(),
            slots,
            "{print}"
        );
    }
}

#[test]
fn simultaneous_install_discounts_stop_at_zero_and_keep_their_physical_sources() {
    for (print, base) in [("leech", 1), ("unity", 3)] {
        let mut g = table();
        let sources = [
            put(&mut g, "dzmz_optimizer", ""),
            put(&mut g, "dzmz_optimizer", ""),
        ];
        next_action(&mut g);
        g.begin_recording();
        let card = install(&mut g, print);
        let paid = (base - 2i16).max(0);
        assert_eq!(g.runner.credits, 30 - paid);
        let receipt = g
            .activity()
            .events
            .iter()
            .find(|e| {
                matches!(e.fact,
            crate::Occurrence::Installed { card: target, .. } if target.uid == card)
            })
            .unwrap();
        let parts: Vec<_> = g
            .activity()
            .modifiers
            .iter()
            .filter_map(|m| match *m {
                crate::ModifierChange::Price {
                    receipt: owner,
                    source: Some(source),
                    base: from,
                    paid: cost,
                    amount,
                } if owner == receipt.id => {
                    assert_eq!((from, cost, amount), (base, paid, -1));
                    Some(source.uid)
                }
                _ => None,
            })
            .collect();
        assert_eq!(parts, sources[..(base - paid) as usize]);
    }
}

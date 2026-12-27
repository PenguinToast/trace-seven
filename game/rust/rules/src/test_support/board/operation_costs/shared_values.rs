//! Shared board calculations from outcomesSharedValues.test.ts. Use the
//! same eight-card decks and voluntary answers as the rigCases fixture.
use super::super::{
    Board,
    identity::{hand, identity, top},
    operation_modes::{play_copy, score},
    program_audit::{drain, fixture, install, live, put, put_with, run_to_end, strength, take_yes},
    roots::{edit, has, installed, piece},
};
use crate::{
    Action, Game, Kind, Occurrence,
    Side::{Corp, Runner},
    Uid, run, runner,
};

fn draw(g: &mut Game, n: usize) {
    g.draw(Runner, n).unwrap();
    g.settle().unwrap();
    drain(g, |_| None);
}

fn trash(g: &mut Game, uid: Uid) {
    g.trash(uid).unwrap();
    g.settle().unwrap();
    drain(g, |_| None);
}

fn place(b: &mut Board, print: &str) -> Uid {
    let card = install(b, print, "new");
    assert!(installed(b, card), "{print}");
    card
}

fn score_three(b: &mut Board, print: &str) {
    let target = place(b, print);
    edit(b, target).advancement = 3;
    score(b, target);
    drain(&mut b.game, |_| None);
    assert!(has(&b.game.corp.scored, target));
}

#[test]
fn printed_general_memory_lasts_only_while_hardware_is_installed() {
    for card in trace7_catalog::all() {
        if card.kind != Kind::Hardware || card.text.contains("Use the MU on") {
            continue;
        }
        let Some(amount) = card
            .text
            .strip_prefix('+')
            .and_then(|s| s.split_once("[mu]"))
            .and_then(|(n, _)| n.parse::<i16>().ok())
        else {
            continue;
        };
        let mut b = fixture();
        draw(&mut b.game, 4);
        let uid = put(&mut b, &card.id);
        assert_eq!(runner::max_memory(&b.game), 4 + amount, "{}", card.id);
        trash(&mut b.game, uid);
        assert_eq!(runner::max_memory(&b.game), 4, "{}", card.id);
    }
}

#[test]
fn hand_size_bonuses_track_each_seat_and_damage_and_counters() {
    let mut b = fixture();
    identity(&mut b, "haas_bioroid_precision_design");
    assert_eq!(b.game.hand_limit(Corp), 6);
    draw(&mut b.game, 4);
    let hippo = put(&mut b, "hippocampic_mechanocytes");
    assert_eq!(b.game.hand_limit(Runner), 7);
    edit(&mut b, hippo).power -= 1;
    assert_eq!(b.game.hand_limit(Runner), 6);
    let marrow = put(&mut b, "marrow");
    assert_eq!(b.game.hand_limit(Runner), 8);
    trash(&mut b.game, marrow);
    put(&mut b, "supercorridor");
    assert_eq!(b.game.hand_limit(Runner), 6);
    b.game.active = Corp;
    b.game.side = Corp;
    score_three(&mut b, "superconducting_hub");
    assert_eq!(b.game.hand_limit(Corp), 8);
    assert_eq!(b.game.hand_limit(Runner), 6);
}

#[test]
fn basic_advancement_obeys_each_printed_rez_condition_and_places_one_counter() {
    for card in trace7_catalog::all()
        .iter()
        .filter(|c| c.text.contains("You can advance this "))
    {
        let mut b = fixture();
        b.game.active = Corp;
        b.game.side = Corp;
        let uid = place(&mut b, &card.id);
        let action = Action::Advance(uid);
        if card
            .text
            .contains("You can advance this ice if it is rezzed")
        {
            assert!(!b.game.actions().contains(&action), "{}", card.id);
            edit(&mut b, uid).rezzed = true;
            assert!(b.game.actions().contains(&action), "{}", card.id);
            continue;
        }
        assert!(b.game.actions().contains(&action), "{}", card.id);
        b.game.apply(action).unwrap();
        assert_eq!(piece(&b, uid).advancement, 1, "{}", card.id);
        assert_eq!(b.game.corp.credits, 29, "{}", card.id);
        assert!(!piece(&b, uid).rezzed, "{}", card.id);
    }
}

#[test]
fn rd_access_reports_the_print_only_to_the_authorized_audience() {
    for print in [
        "behold",
        "byte",
        "esca",
        "ganked",
        "increased_drop_rates",
        "mavirus",
        "nightmare_archive",
        "hedge_fund",
    ] {
        let mut b = fixture();
        draw(&mut b.game, 5);
        let target = top(&mut b, print);
        b.game.begin_recording();
        run_to_end(&mut b.game, "rd", |_| None);
        let mut accesses = b.game.activity().events.iter().filter_map(|e| {
            let Occurrence::Accessed {
                card, from, public, ..
            } = &e.fact
            else {
                return None;
            };
            (card.uid == target && from == "rd").then_some((card.print.name(), *public))
        });
        assert_eq!(
            accesses.next(),
            Some((print, print != "hedge_fund")),
            "{print}"
        );
        assert_eq!(accesses.next(), None);
    }
}

#[test]
fn advancement_threat_and_power_change_strength_at_the_correct_thresholds() {
    let mut b = fixture();
    for print in ["tree_line", "colossus", "pharos", "logjam"] {
        let target = live(&mut b, print, "hq");
        let base = piece(&b, target).id.card().strength.unwrap();
        for n in [2, 3, 4] {
            edit(&mut b, target).advancement = n;
            let bonus = if print == "pharos" {
                5 * i16::from(n >= 3)
            } else {
                n
            };
            assert_eq!(strength(&b.game, target), base + bonus, "{print} at {n}");
        }
    }
    let boto = live(&mut b, "boto", "hq");
    assert_eq!(strength(&b.game, boto), 4);
    b.game.runner.points = 4;
    assert_eq!(strength(&b.game, boto), 6);
    let hyper = put(&mut b, "hyperbaric");
    assert_eq!(strength(&b.game, hyper), 1);
    edit(&mut b, hyper).power += 2;
    assert_eq!(strength(&b.game, hyper), 3);
}

#[test]
fn hosted_trojans_distinguish_the_host_its_neighbor_and_other_servers() {
    let mut b = fixture();
    let host = live(&mut b, "bathynomus", "archives");
    let peer = live(&mut b, "rime", "archives");
    let other = live(&mut b, "bathynomus", "rd");
    let strengths = |b: &Board| [host, peer, other].map(|uid| strength(&b.game, uid));
    assert_eq!(strengths(&b), [5, 1, 1]);
    for print in ["monkeywrench", "chromatophores", "chisel"] {
        let card = put_with(&mut b, print, |g| {
            let target = Action::Runner(runner::Choice::Host(host));
            g.actions().contains(&target).then_some(target)
        });
        assert_eq!(piece(&b, card).host, Some(host), "{print}");
        if print == "chisel" {
            edit(&mut b, card).virus = 2;
        }
    }
    assert_eq!(strengths(&b), [1, 0, 1]);
    for subtype in ["barrier", "sentry", "code gate"] {
        assert!(b.game.ice_has_type(piece(&b, host), subtype), "{subtype}");
    }
}

#[test]
fn bling_offers_its_hosted_event_as_a_basic_play() {
    let mut b = fixture();
    let event = b.game.runner.deck[0].uid;
    put_with(&mut b, "bling", take_yes);
    let play = Action::Play {
        uid: event,
        cost: 5,
    };
    assert!(b.game.actions().contains(&play), "{:?}", b.game.actions());
    b.game.apply(play).unwrap();
    assert_eq!(b.game.runner.credits, 34);
    assert!(has(&b.game.runner.discard, event));
}

#[test]
fn stolen_qualifier_and_backroom_and_scored_qualifier_use_their_full_points() {
    let mut b = fixture();
    hand(&mut b, "megaprix_qualifier");
    run_to_end(&mut b.game, "hq", |_| None);
    assert_eq!(b.game.runner.points, 1);
    b.game.active = Corp;
    b.game.side = Corp;
    b.game.tag(1).unwrap();
    b.game.settle().unwrap();
    let op = hand(&mut b, "backroom_machinations");
    play_copy(&mut b, op);
    drain(&mut b.game, |_| None);
    score_three(&mut b, "megaprix_qualifier");
    assert_eq!(b.game.corp.points, 3);
    assert_eq!(b.game.runner.points, 1);
}

#[test]
fn hush_suppresses_only_the_extra_winchester_row_in_hq_until_trashed() {
    let mut b = fixture();
    let ice = live(&mut b, "winchester", "hq");
    let rows = |b: &Board| run::live_subroutines(&b.game, piece(b, ice)).count();
    assert_eq!(rows(&b), 3);
    let hush = put(&mut b, "hush");
    assert_eq!(rows(&b), 2);
    trash(&mut b.game, hush);
    assert_eq!(rows(&b), 3);
}

#[test]
fn prevention_priority_can_return_to_the_runner_after_the_corp_prevents_one() {
    ruling!(
        [432, 836],
        "CR 9.2.9 interrupt priority returns to a seat that declined when the opponent prevents part of a damage packet"
    );
    use trace7_cards::behavior::Damage;
    let mut b = fixture();
    let shield = put(&mut b, "airbladex_jsrf_ed");
    let condenser = live(&mut b, "prana_condenser", "new");
    draw(&mut b.game, 3);
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    b.game.damage(3, Damage::Net).unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.side, Runner);
    b.game.apply(Action::Prevent(1)).unwrap();
    assert_eq!(b.game.side, Corp);
    let mut decline = b.reopen();
    decline.game.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.game.runner.hand.len(), 1);
    assert_eq!(piece(&decline, shield).power, 2);
    assert_eq!(piece(&decline, condenser).power, 0);

    b.game.apply(Action::Answer(true)).unwrap();
    let mut b = b.reopen();
    assert_eq!(b.game.side, Runner);
    b.game.apply(Action::Prevent(1)).unwrap();
    assert_eq!(piece(&b, condenser).power, 1);
    assert_eq!(piece(&b, shield).power, 1);
    assert_eq!(b.game.runner.hand.len(), 3);
}

mod prices;

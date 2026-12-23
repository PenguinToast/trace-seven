use super::*;
use crate::{Occurrence, corp_extra::orders::Choice, test_support::board::identity::discard};

#[test]
fn corp_spends_one_click_to_reclaim_stolen_minutes() {
    let mut b = board();
    let uid = steal(&mut b, "15_minutes");
    assert!(has(&b.game.runner.scored, uid));
    passes(&mut b);
    act(&mut b, Corp);
    choose(&mut b, uid);
    assert_eq!(b.game.runner.points, 0);
    assert!(has(&b.game.corp.deck, uid));
    assert_eq!(b.game.corp.clicks, 3);
}

#[test]
fn turntable_and_exchange_move_the_same_copy_with_its_counter_and_restore_its_bonus() {
    for print in [
        "project_beale",
        "domestic_sleepers",
        "market_research",
        "megaprix_qualifier",
    ] {
        let mut b = board();
        install(&mut b, "turntable", "");
        if print == "megaprix_qualifier" {
            hold_agendas(&mut b, print, 1, 0);
        }
        b.game.runner.tags = 1;
        let before = b.game.corp.points;
        let target = score(&mut b, print, 2);
        if print == "domestic_sleepers" {
            choose(&mut b, target);
        }
        let bonus = before + piece(&b, target).id.card().points.unwrap() + 1;
        assert_eq!(piece(&b, target).agenda, 1, "{print}");
        assert_eq!(b.game.corp.points, bonus, "{print}");
        let stolen = steal(&mut b, "hostile_takeover");
        if b.game.actions().contains(&Action::Answer(true)) {
            boolean(&mut b, true);
        }
        if offered(&b, target) {
            choose(&mut b, target);
        }
        passes(&mut b);
        assert!(has(&b.game.corp.scored, stolen));
        assert!(has(&b.game.runner.scored, target));
        assert_eq!(piece(&b, target).agenda, 1);
        assert_eq!(
            b.game.runner.points,
            piece(&b, target).id.card().points.unwrap()
        );
        act(&mut b, Corp);
        hand(&mut b, "exchange_of_information");
        b.card("exchange_of_information");
        for uid in [stolen, target] {
            if b.game.phase != Phase::Action && offered(&b, uid) {
                choose(&mut b, uid);
            }
        }
        assert!(has(&b.game.corp.scored, target));
        assert!(has(&b.game.runner.scored, stolen));
        assert_eq!(b.game.corp.points, bonus);
    }
}

#[test]
fn theft_bonuses_do_not_require_active_score_text() {
    for print in ["clone_retirement", "vulcan_coverup", "hyperloop_extension"] {
        let mut b = board();
        let stolen = steal(&mut b, print);
        assert!(has(&b.game.runner.scored, stolen));
        let income = print == "hyperloop_extension";
        assert_eq!(b.game.bad_pub, u8::from(!income));
        assert_eq!(b.game.corp.credits, if income { 33 } else { 30 });
        assert!(b.game.winner.is_none());
    }
}

#[test]
fn stealing_only_offers_fully_fundable_costs_and_takes_no_partial_payment() {
    for print in ["degree_mill", "ikawah_project", "obokata_protocol"] {
        let mut b = board();
        let prize = top(&mut b, print);
        let breaker = install(&mut b, "corroder", "");
        for _ in 0..5 {
            hand(&mut b, "sure_gamble");
        }
        if print == "obokata_protocol" {
            live(&mut b, "ben_musashi", "rd");
        }
        act(&mut b, Runner);
        b.game.runner.clicks = 1;
        b.run("rd");
        passes(&mut b);
        if print == "obokata_protocol" {
            exact(&mut b, Action::Encounter(crate::run::Choice::Central));
            passes(&mut b);
        }
        assert!(
            !b.offers().iter().any(|a| a["access"] == "steal"),
            "{print}"
        );
        if b.game.run.is_some() {
            b.choose(|a| a["access"] == "leave");
        }
        assert_eq!(b.game.runner.hand.len(), 5);
        assert!(installed(&b, breaker));
        assert_eq!(b.game.runner.credits, 30);
        assert!(has(&b.game.corp.deck, prize));
    }
}

#[test]
fn programming_partitions_seven_distinct_identical_prints_and_preserves_the_tail() {
    let mut b = board();
    let deck = ids(&b.game.corp.deck);
    score(&mut b, "bacterial_programming", 0);
    boolean(&mut b, true);
    choose(&mut b, deck[4]);
    decline(&mut b);
    choose(&mut b, deck[2]);
    decline(&mut b);
    for uid in [deck[6], deck[0], deck[1], deck[3]] {
        choose(&mut b, uid);
    }
    assert!(has(&b.game.corp.hand, deck[4]));
    assert!(has(&b.game.corp.discard, deck[2]));
    assert_eq!(b.game.corp.deck[0].uid, deck[6]);
    assert_eq!(ids(&b.game.corp.deck[5..]), deck[7..]);
}

pub(super) fn first_run_event(accept: bool) {
    let mut b = board();
    hold_agendas(&mut b, "better_citizen_program", 1, 0);
    act(&mut b, Runner);
    hand(&mut b, "the_makers_eye");
    hand(&mut b, "corroder");
    b.card("the_makers_eye");
    boolean(&mut b, accept);
    super::super::roots::finish(&mut b);
    assert_eq!(b.game.runner.tags, u16::from(accept));
    b.card("corroder");
    assert_eq!(b.game.phase, Phase::Action);
    assert_eq!(b.game.runner.tags, u16::from(accept));
}

#[test]
fn playing_a_run_event_consumes_the_better_citizen_trigger() {
    first_run_event(true)
}

#[test]
fn daylight_costs_one_click_and_one_counter_and_cannot_repeat() {
    let mut b = board();
    hand(&mut b, "diesel");
    hand(&mut b, "sure_gamble");
    b.game.bad_pub = 1;
    let source = score(&mut b, "broad_daylight", 0);
    boolean(&mut b, true);
    assert_eq!(piece(&b, source).agenda, 2);
    choose(&mut b, source);
    assert_eq!(b.game.corp.clicks, 3);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(piece(&b, source).agenda, 1);
    assert!(!offered(&b, source));
}

#[test]
fn mining_damage_replaces_credit_income_only_at_two_tags() {
    for tags in [1, 2] {
        let mut b = board();
        b.game.runner.tags = tags;
        for _ in 0..7 {
            hand(&mut b, "diesel");
        }
        score(&mut b, "meteor_mining", 0);
        assert_eq!(b.game.actions().len(), usize::from(tags) + 1);
        b.choose_index(if tags == 1 { 0 } else { 2 }, None);
        assert_eq!(b.game.corp.credits, if tags == 1 { 37 } else { 30 });
        assert_eq!(b.game.runner.hand.len(), if tags == 1 { 7 } else { 0 });
    }
}

#[test]
fn kusanagi_counts_every_advancement_above_two() {
    let mut b = board();
    let p = agenda(&mut b, "project_kusanagi", "new");
    b.game.piece_mut(p).unwrap().advancement = 5;
    exact(&mut b, Action::Score(p));
    assert_eq!(piece(&b, p).agenda, 3);
}

#[test]
fn rebranding_gives_executives_but_not_upgrades_the_advertisement_subtype() {
    let mut b = board();
    let asset = live(&mut b, "jackson_howard", "new");
    assert!(!b.game.corp_has_type(piece(&b, asset), "advertisement"));
    score(&mut b, "rebranding_team", 0);
    assert!(b.game.corp_has_type(piece(&b, asset), "advertisement"));
    let upgrade = hand(&mut b, "crisium_grid");
    assert!(!b.game.corp_has_type(piece(&b, upgrade), "advertisement"));
}

pub(super) fn timely(from_archives: bool, position: usize) {
    let mut b = board();
    let source = score(&mut b, "timely_public_release", 0);
    let guard = if from_archives { live } else { install };
    let mut expected = vec![guard(&mut b, "ice_wall", "hq")];
    let archived = (!from_archives).then(|| discard(&mut b, "enigma"));
    let target = if from_archives {
        discard(&mut b, "palisade")
    } else {
        expected.push(live(&mut b, "palisade", "hq"));
        hand(&mut b, "tollbooth")
    };
    b.game.corp.credits = 0;
    choose(&mut b, source);
    if offered(&b, target) {
        choose(&mut b, target);
    }
    exact(
        &mut b,
        Action::CorpChoice(Choice::IceSlot {
            server: "hq".into(),
            position,
        }),
    );
    if b.game.phase == Phase::Replace {
        decline(&mut b);
    }
    assert_eq!(piece(&b, source).agenda, 0);
    assert_eq!(b.game.corp.credits, 0);
    if let Some(card) = archived {
        assert!(has(&b.game.corp.discard, card));
    }
    expected.insert(position, target);
    assert_eq!(ids(&b.game.server("hq").unwrap().ice), expected);
}

#[test]
fn public_release_installs_from_archives_inside_the_existing_defense_for_free() {
    timely(true, 0);
}

#[test]
fn expend_advances_vanity_only_and_still_requires_the_last_advance() {
    let mut b = board();
    let target = install(&mut b, "vanity_project", "new");
    let site = super::super::roots::site(&b, target);
    let upgrade = super::super::roots::install(&mut b, "crisium_grid", &site);
    let cost = hand(&mut b, "slash_and_burn_agriculture");
    b.game.piece_mut(target).unwrap().advancement = 3;
    passes(&mut b);
    b.kind("expend");
    assert!(!b.game.actions().contains(&Action::Select(upgrade)));
    if piece(&b, target).advancement == 3 {
        choose(&mut b, target);
    }
    assert!(has(&b.game.corp.discard, cost));
    assert!(piece(&b, cost).faceup);
    assert_eq!(b.game.corp.clicks, 3);
    assert_eq!(b.game.corp.credits, 29);
    assert_eq!(piece(&b, target).advancement, 5);
    assert!(!b.game.actions().contains(&Action::Score(target)));
    passes(&mut b);
    exact(&mut b, Action::Advance(target));
    exact(&mut b, Action::Score(target));
    assert_eq!(b.game.corp.points, 4);
}

#[test]
fn unrestricted_search_shuffles_before_publicly_revealing_the_selected_agenda() {
    for print in ["project_atlas", "graft"] {
        let mut b = board();
        let target = top(&mut b, "hostile_takeover");
        let source = score(&mut b, print, 1);
        if print == "project_atlas" {
            choose(&mut b, source);
        }
        choose(&mut b, target);
        if b.game.phase != Phase::Action {
            decline(&mut b);
        }
        assert!(has(&b.game.corp.hand, target));
        let events = &b.game.activity().events;
        let shuffle = events
            .iter()
            .position(|e| matches!(e.fact, Occurrence::Shuffled { side: Corp, .. }))
            .unwrap();
        let reveal=events.iter().position(|e|matches!(&e.fact,Occurrence::Reveal{ids,..} if ids.contains(&piece(&b,target).id))).unwrap();
        assert!(shuffle < reveal, "{print}");
    }
}

#[test]
fn holding_priority_exposes_legal_untargeted_spends_without_changing_the_rules() {
    for print in [
        "project_vitruvius",
        "project_atlas",
        "astroscript_pilot_program",
        "sensor_net_activation",
        "timely_public_release",
        "lotus_haze",
        "remastered_edition",
    ] {
        let mut b = board();
        hold_agendas(&mut b, print, 1, 1);
        let source = b.game.corp.scored[0].uid;
        let observer = (print != "remastered_edition").then(|| live(&mut b, "mark_yale", "new"));
        if print == "project_atlas" {
            b.game.corp.deck.clear();
        }
        act(&mut b, Corp);
        let menu = b.game.actions();
        let offer = menu
            .iter()
            .find(|a| matches!(a,Action::Ability{uid,..} if *uid==source))
            .unwrap_or_else(|| panic!("{print} {menu:?}"));
        assert!(!b.game.automation().useful_offer(offer), "{print}");
        b.game.manual_windows[Corp as usize] = true;
        assert_eq!(b.game.actions(), menu);
        exact(&mut b, offer.clone());
        assert_eq!(b.game.phase, Phase::Action, "{print}");
        assert_eq!(piece(&b, source).agenda, 0);
        if let Some(observer) = observer {
            let events = &b.game.activity().events;
            let spent = events
                .iter()
                .find(|e| {
                    matches!(e.fact, Occurrence::Counter {
                kind: crate::CounterKind::Agenda, delta: -1, card, ..
            } if card.uid == source)
                })
                .unwrap();
            let reward = events
                .iter()
                .find(|e| matches!(e.fact, Occurrence::Credits(ref t) if t.delta == 1))
                .unwrap();
            assert_eq!(reward.origin.cause.source().unwrap().uid, observer);
            assert_eq!(reward.parent, Some(spent.id));
        }
        assert_eq!(
            b.game.corp.credits,
            if print == "remastered_edition" {
                30
            } else {
                31
            }
        );
        assert!(!offered(&b, source));
    }
}

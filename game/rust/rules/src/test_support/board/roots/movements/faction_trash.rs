//! First trash in a turn, across stack, grip and installed cards.
use super::*;
use crate::{Effect, Event, Location, Occurrence};

fn anarch() -> Board {
    let mut b = table();
    identity(&mut b, "rene_loup_arcemont_party_animal");
    b
}

fn power_gain(b: &Board, tracker: Uid) -> &crate::JournalEntry {
    let events = &b.game.activity().events;
    let power = events.iter().find(|entry| {
        matches!(entry.fact, Occurrence::Counter { card, delta: 1, .. } if card.uid == tracker)
    }).expect("power gain");
    assert_eq!(power.origin.cause.source().unwrap().uid, tracker);
    power
}

fn power_parent(b: &Board, tracker: Uid) -> &crate::JournalEntry {
    let power = power_gain(b, tracker);
    b.game
        .activity()
        .events
        .iter()
        .find(|entry| Some(entry.id) == power.parent)
        .expect("event that earned the power")
}

#[test]
fn the_trashing_player_is_distinct_from_the_source_and_the_turn_owner() {
    let mut b = anarch();
    let tracker = live(&mut b, "storgotic_resonator", "new");
    let matrix = live(&mut b, "fractal_threat_matrix", "new");
    start(&mut b);
    let tv = live(&mut b, "kala_ghoda_real_tv", "new");
    let other = top(&mut b, "sure_gamble");
    let matched = top(&mut b, "cleaver");
    let own = top(&mut b, "cleaver");
    activate(&mut b, tv);
    assert!(b.game.activity().events.iter().any(|entry| {
        matches!(entry.fact, Occurrence::Trash { card, from: Location::Deck, by: Some(Runner), .. } if card.uid == own)
            && entry.origin.cause.source().is_some_and(|source| source.uid == tv)
    }));
    assert_eq!(piece(&b, tracker).power, 0);
    let mut b = b.reopen();
    b.game.begin_recording();
    b.game.trigger(matrix, Event::FullBreakHere).unwrap();
    b.game.settle().unwrap();
    assert_eq!(piece(&b, tracker).power, 1);
    let events = &b.game.activity().events;
    let trashed: Vec<_> = events
        .iter()
        .filter_map(|entry| match entry.fact {
            Occurrence::Trash {
                card,
                by: Some(Corp),
                from: Location::Deck,
                ..
            } => Some((card.uid, entry.id)),
            _ => None,
        })
        .collect();
    assert_eq!(
        trashed.iter().map(|e| e.0).collect::<Vec<_>>(),
        [matched, other]
    );
    assert_eq!(power_parent(&b, tracker).id, trashed[0].1);
}

#[test]
fn damage_trash_waits_for_destination_then_resolves_in_turn_order() {
    for active in [Runner, Corp] {
        let mut b = anarch();
        identity(&mut b, "skorpios_defense_systems_persuasive_power");
        let tracker = live(&mut b, "storgotic_resonator", "new");
        let ice = live(&mut b, "tithe", "rd");
        if active == Runner {
            runner(&mut b);
        } else {
            start(&mut b);
        }
        let grip = std::mem::take(&mut b.game.runner.hand);
        b.game.runner.deck.extend(grip);
        let event = hand(&mut b, "steelskin_scarring");
        b.game.begin_recording();
        b.game.start_card(ice);
        b.game
            .damage_from(ice, 1, trace7_cards::behavior::Damage::Net)
            .unwrap();
        b.game.settle().unwrap();
        let hit = b.game.activity().events.iter().find(|e| {
            matches!(&e.fact, Occurrence::Damage { lost, .. } if lost.len() == 1 && lost[0].uid == event)
        }).expect("initial damage").id;
        assert_eq!(piece(&b, tracker).power, 0);
        assert_ne!(b.game.runner_state.first_faction_trash, Some(b.game.serial));
        // Each answer also resumes the serialized position and compares journals.
        choose_action(&mut b, Action::Select(event));
        assert!(has(&b.game.runner.removed, event));
        assert_eq!(b.game.side, Runner);
        assert_eq!(piece(&b, tracker).power, i16::from(active == Corp));
        if active == Corp {
            assert_eq!(power_gain(&b, tracker).parent, Some(hit));
        }
        choose_action(&mut b, Action::Runner(crate::runner::Choice::Confirm(true)));
        assert_eq!(b.game.runner.hand.len(), 2);
        assert_eq!(piece(&b, tracker).power, 1);
        if active == Runner {
            assert_eq!(power_gain(&b, tracker).parent, Some(hit));
        }
    }
}

#[test]
fn a_matching_grip_trash_spends_the_turn_limit_even_before_rez() {
    let mut b = anarch();
    let cleaver = hand(&mut b, "cleaver");
    b.game.trash_by(Corp, cleaver).unwrap();
    b.game.settle().unwrap();
    let mut b = b.reopen();
    let tracker = live(&mut b, "storgotic_resonator", "new");
    let installed = install(&mut b, "cleaver", "");
    b.game.trash_by(Corp, installed).unwrap();
    b.game.settle().unwrap();
    assert!(has(&b.game.runner.discard, cleaver));
    assert!(has(&b.game.runner.discard, installed));
    assert_eq!(piece(&b, tracker).power, 0);
}

#[test]
fn losing_a_host_and_other_game_rule_trashes_do_not_count_as_corp_trashes() {
    ruling!(
        [389],
        "game-rule trashes, including a lost host, do not power Storgotic (fixture)"
    );
    let mut b = anarch();
    let tracker = live(&mut b, "storgotic_resonator", "new");
    let host = install(&mut b, "unity", "");
    let child = install(&mut b, "cleaver", "");
    edit(&mut b, child).host = Some(host);
    b.game.trash_by(Corp, host).unwrap();
    b.game.settle().unwrap();
    let event = hand(&mut b, "moshing");
    b.game.trash(event).unwrap();
    b.game.settle().unwrap();
    assert!(has(&b.game.runner.discard, child));
    assert!(has(&b.game.runner.discard, event));
    assert_eq!(piece(&b, tracker).power, 0);
}

#[test]
fn neutral_runner_cards_do_not_match_a_factionless_identity() {
    ruling!(
        [780, 781, 824],
        "neutral is factionless, singleton overrides copy limits and Ampère caps faction agendas"
    );
    let mut b = table();
    identity(&mut b, "nova_initiumia_catalyst_impetus");
    let tracker = live(&mut b, "storgotic_resonator", "new");
    let neutral = hand(&mut b, "sure_gamble");
    b.game.trash_by(Corp, neutral).unwrap();
    b.game.settle().unwrap();
    assert_eq!(piece(&b, tracker).power, 0);
}

#[test]
fn runner_self_damage_leaves_the_limit_for_corp_damage_during_the_run() {
    let mut b = anarch();
    let tracker = live(&mut b, "storgotic_resonator", "new");
    let tithe = live(&mut b, "tithe", "rd");
    top(&mut b, "hedge_fund");
    runner(&mut b);
    b.game.runner.hand.clear();
    hand(&mut b, "cleaver");
    hand(&mut b, "cleaver");
    install(&mut b, "ghosttongue", "");
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(piece(&b, tracker).power, 0);
    let lost = b.game.runner.hand[0].uid;
    b.run("rd");
    through(&mut b, |b| piece(b, tracker).power == 1);
    let hit = power_parent(&b, tracker);
    assert!(
        matches!(&hit.fact, Occurrence::Damage { lost: cards, .. } if cards.len() == 1 && cards[0].uid == lost)
    );
    assert_eq!(hit.origin.cause.source().unwrap().uid, tithe);
    finish(&mut b);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(piece(&b, tracker).power, 1);
}

#[test]
fn vera_trashes_the_chosen_grip_card_on_steal_then_the_corp_spends_the_power() {
    let mut b = anarch();
    let vera = live(&mut b, "vera_ivanovna_shuyskaya", "new");
    let tracker = live(&mut b, "storgotic_resonator", "new");
    let cleaver = hand(&mut b, "cleaver");
    top(&mut b, "greenmail");
    runner(&mut b);
    b.run("rd");
    during(&mut b, |a| a["access"] == "steal");
    answer(&mut b, vera, true);
    choose_action(&mut b, Action::Select(cleaver));
    assert!(has(&b.game.runner.discard, cleaver));
    let trash = power_parent(&b, tracker);
    assert!(
        matches!(trash.fact, Occurrence::Trash { card, by: Some(Corp), from: Location::Hand, faceup: true, .. } if card.uid == cleaver)
    );
    assert_eq!(trash.origin.cause.source().unwrap().uid, vera);
    finish(&mut b);
    assert_eq!(piece(&b, tracker).power, 1);
    let before = b.game.runner.hand.len();
    b.game.begin_turn(Corp).unwrap();
    b.game.settle().unwrap();
    finish(&mut b);
    b.game.corp.clicks = 1;
    activate(&mut b, tracker);
    assert_eq!(b.game.corp.clicks, 0);
    assert_eq!(piece(&b, tracker).power, 0);
    assert_eq!(b.game.runner.hand.len(), before - 1);
}

#[test]
fn simultaneous_qualifying_cards_trigger_each_first_trash_observer_once() {
    let mut b = table();
    let corp = identity(&mut b, "nuvem_sa_law_of_the_land");
    identity(&mut b, "hoshiko_shiro_untold_protagonist");
    install(&mut b, "aniccam", "");
    let tracker = live(&mut b, "storgotic_resonator", "new");
    b.game.active = Corp;
    b.game.corp.credits = 30;
    b.game.runner.hand.clear();
    for _ in 0..2 {
        top(&mut b, "hedge_fund");
        hand(&mut b, "wildcat_strike");
    }
    b.game
        .effects(Corp, corp, &[Effect::TrashFromRd(2)])
        .unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.corp.credits, 32);
    b.game
        .effects(Corp, corp, &[Effect::RevealAndTrashByCost(10)])
        .unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(piece(&b, tracker).power, 1);

    let mut b = table();
    let corp = identity(&mut b, "epiphany_analytica_nations_undivided");
    let resource = install(&mut b, "cacophony", "");
    b.game.active = Runner;
    top(&mut b, "hedge_fund");
    top(&mut b, "hedge_fund");
    b.game
        .effects(Runner, resource, &[Effect::TrashFromRd(2)])
        .unwrap();
    b.game.settle().unwrap();
    assert_eq!(piece(&b, corp).power, 1);
    assert_eq!(piece(&b, resource).power, 1);
}

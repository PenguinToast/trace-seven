//! Alternative effects and paid answers from tests/engine/auditOperationModes.test.ts.
//! Go through the click action so every case also checks the actual play price.
use super::*;
use crate::Side::Runner;

fn cost(name: &str) -> i16 {
    id(name).unwrap().card().cost.unwrap()
}

fn return_to_action(g: &mut Game) {
    for _ in 0..2 {
        if g.phase == Phase::Action {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.phase, Phase::Action);
}

#[test]
fn public_trail_uses_the_quoted_alternatives_and_requires_funds_to_avoid_the_tag() {
    let mut g = corp();
    g.corp.credits = 15;
    g.last_runner.successful.ensure_total(1);
    g.runner.credits = 8;
    let mut short = g.clone();
    short.runner.credits = 7;
    play(&mut short, "public_trail");
    assert_eq!((short.runner.credits, short.runner.tags), (7, 1));

    play(&mut g, "public_trail");
    assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
    let mut tagged = restore(&g);
    tagged.apply(Action::Answer(true)).unwrap();
    assert_eq!((tagged.runner.credits, tagged.runner.tags), (8, 1));

    let mut paid = restore(&g);
    paid.apply(Action::Answer(false)).unwrap();
    assert_eq!((paid.runner.credits, paid.runner.tags), (0, 0));
    return_to_action(&mut paid);
    play(&mut paid, "threat_level_alpha");
    paid.apply(Action::Bid(0)).unwrap();
    assert_eq!(paid.runner.tags, 1);
}

fn mode(id: ModeId) -> Action {
    Action::CorpChoice(orders::Choice::Mode(id))
}

#[test]
fn red_level_and_kpi_allow_two_distinct_choices_at_the_printed_cost() {
    let mut g = corp();
    let ice = install(&mut g, "ice_wall");
    let credits = g.corp.credits;
    let clicks = g.corp.clicks;
    play(&mut g, "red_level_clearance");
    g.apply(mode(ModeId::GainClick)).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&mode(ModeId::GainClick)));
    g.apply(mode(ModeId::GainCredits)).unwrap();
    assert_eq!(g.corp.clicks, clicks);
    assert_eq!(g.corp.credits, credits + 2 - cost("red_level_clearance"));

    return_to_action(&mut g);
    let name = "key_performance_indicators";
    play(&mut g, name);
    g.apply(mode(ModeId::GainCredits)).unwrap();
    g.apply(mode(ModeId::PlaceAdvancement)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(ice)).unwrap();
    assert_eq!(
        g.corp.credits,
        credits + 4 - cost("red_level_clearance") - cost(name)
    );
    assert_eq!(g.piece(ice).unwrap().advancement, 1);
}

#[test]
fn fully_operational_counts_only_a_protected_occupied_remote_and_allows_repeat_income() {
    let mut g = corp();
    for (i, root) in [Some("hostile_takeover"), Some("pad_campaign"), None]
        .into_iter()
        .enumerate()
    {
        let mut site = crate::Server::new(format!("remote{}", i + 1));
        if let Some(name) = root {
            install(&mut g, name);
            site.root
                .push(g.server_mut("hq").unwrap().root.pop().unwrap());
        }
        if i != 1 {
            install(&mut g, "ice_wall");
            site.ice
                .push(g.server_mut("hq").unwrap().ice.pop().unwrap());
        }
        g.servers.push(site);
    }
    let hand = g.corp.hand.len();
    let credits = g.corp.credits;
    g.begin_recording();
    play(&mut g, "fully_operational");
    let play = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Played { .. }))
        .unwrap()
        .origin;
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(mode(ModeId::GainCredits)).unwrap();
    let events = &g.activity().events;
    let note = events
        .iter()
        .position(|e| matches!(e.fact, crate::Occurrence::PlayRepeats(1)))
        .unwrap();
    assert_eq!(events[note].origin, play);
    assert!(
        events[..note]
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Credits(_)))
    );
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(mode(ModeId::GainCredits)).unwrap();
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::PlayRepeats(_)))
    );
    assert_eq!(g.corp.credits, credits + 4 - cost("fully_operational"));
    assert_eq!(g.corp.hand.len(), hand - 1);
    assert!(!g.actions().contains(&mode(ModeId::GainCredits)));
}

#[test]
fn scapegoat_leaves_publicity_and_rotates_only_the_chosen_public_handle() {
    let mut g = corp();
    let chosen = install(&mut g, "kati_jones");
    let keep = install(&mut g, "cleaver");
    let old = g.piece(chosen).unwrap().handle;
    g.bad_pub = 2;
    play(&mut g, "scapegoat");
    assert_eq!(g.side, Runner);
    g.apply(Action::Answer(false)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    g.apply(Action::Select(chosen)).unwrap();
    assert_eq!(g.bad_pub, 2);
    let p = g.runner.deck.iter().find(|p| p.uid == chosen).unwrap();
    assert_ne!(p.handle, old);
    assert!(g.rig.iter().any(|p| p.uid == keep));
}

#[test]
fn reverse_infection_income_does_not_purge_or_mill() {
    let mut g = corp();
    let uid = install(&mut g, "consume");
    g.piece_mut(uid).unwrap().virus = 5;
    let deck = g.runner.deck.len();
    let before = g.corp.credits;
    play(&mut g, "reverse_infection");
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.credits, before + 2 - cost("reverse_infection"));
    assert_eq!(g.piece(uid).unwrap().virus, 5);
    assert_eq!(g.runner.deck.len(), deck);
}

#[test]
fn cerebral_cast_preserves_each_bid_and_offers_core_damage_only_on_a_mismatch() {
    for equal in [true, false] {
        let mut g = corp();
        g.runner.credits = 5;
        g.last_runner.successful.ensure_total(1);
        play(&mut g, "cerebral_cast");
        g.apply(Action::Bid(i16::from(equal))).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Bid(1)).unwrap();
        if !equal {
            g.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(g.runner.credits, 4);
        assert_eq!(g.corp.credits, 5 - cost("cerebral_cast") - i16::from(equal));
        assert_eq!(g.runner.tags, 0);
        assert_eq!(g.runner.core, u8::from(!equal));
    }
}

#[test]
fn snatch_and_grab_declining_the_tag_trashes_only_the_selected_connection() {
    let mut g = corp();
    let target = install(&mut g, "kati_jones");
    let keep = install(&mut g, "daily_casts");
    g.runner.credits = 0;
    play(&mut g, "snatch_and_grab");
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.actions(), [Action::Select(target)]);
    g.apply(Action::Select(target)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.tags, 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == target));
    assert!(g.rig.iter().any(|p| p.uid == keep));
}

#[test]
fn matching_voter_intimidation_bids_leave_the_resource_installed() {
    let mut g = corp();
    let mut stolen = g.corp.deck.pop().unwrap();
    stolen.id = id("hostile_takeover").unwrap();
    g.add_to_score_area(stolen, Runner, false).unwrap();
    let target = install(&mut g, "kati_jones");
    let before = g.runner.credits;
    let op = g.corp.hand[0].uid;
    play(&mut g, "voter_intimidation");
    g.apply(Action::Bid(1)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(g.runner.credits, before - 1);
    assert!(g.rig.iter().any(|p| p.uid == target));
    assert!(g.corp.discard.iter().any(|p| p.uid == op));
}

#[test]
fn a_sole_virus_target_can_resolve_with_the_chosen_mode() {
    let mut manual = corp();
    let virus = install(&mut manual, "consume");
    manual.piece_mut(virus).unwrap().virus = 3;
    play(&mut manual, "business_as_usual");
    let mut smart = restore(&manual);
    smart.manual_windows[Corp as usize] = false;
    manual.apply(mode(ModeId::RemoveVirus)).unwrap();
    assert_eq!(manual.actions(), [Action::Select(virus)]);
    assert_eq!(manual.piece(virus).unwrap().virus, 3);
    smart.apply(mode(ModeId::RemoveVirus)).unwrap();
    assert_eq!(smart.piece(virus).unwrap().virus, 0);
    assert!(smart.prompt.is_none());
    manual.apply(Action::Select(virus)).unwrap();
    assert_eq!(smart.corp.credits, manual.corp.credits);
    assert_eq!(smart.corp.clicks, manual.corp.clicks);
}

#[test]
fn business_as_usual_keeps_removal_and_advancement_targets_separate() {
    let mut g = corp();
    let a = install(&mut g, "ice_wall");
    let b = install(&mut g, "ice_wall");
    let card = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(card);
    let virus = install(&mut g, "consume");
    g.piece_mut(virus).unwrap().virus = 3;
    g.piece_mut(a).unwrap().virus = 1;
    g.corp.credits = 15;
    play(&mut g, "business_as_usual");
    let mut g = restore(&g);
    g.apply(mode(ModeId::RemoveVirus)).unwrap();
    g.apply(Action::Select(virus)).unwrap();
    assert_eq!(g.piece(a).unwrap().advancement, 0);
    assert_eq!(g.piece(a).unwrap().virus, 1);
    assert_eq!(g.piece(virus).unwrap().virus, 0);

    return_to_action(&mut g);
    play(&mut g, "business_as_usual");
    let mut advance = restore(&g);
    advance.apply(mode(ModeId::Advance)).unwrap();
    advance.apply(Action::Select(a)).unwrap();
    let mut advance = restore(&advance);
    assert!(!advance.actions().contains(&Action::Select(a)));
    advance.apply(Action::Select(b)).unwrap();
    assert_eq!(advance.piece(a).unwrap().advancement, 1);
    assert_eq!(advance.piece(b).unwrap().advancement, 1);
    assert_eq!(advance.piece(a).unwrap().virus, 1);
}

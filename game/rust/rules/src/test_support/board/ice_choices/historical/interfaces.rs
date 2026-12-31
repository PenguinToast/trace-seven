use super::*;
use crate::runner::Choice as Rig;

fn pump(g: &mut Game, source: Uid, amount: i16) {
    choose(
        g,
        |a| matches!(a,Action::Encounter(Choice::Pump{uid,..}) if *uid==source),
    );
    play(g, |_, a| {
        a.iter()
            .find(|a| **a == Action::Runner(Rig::Amount(amount)))
            .cloned()
    });
}

fn owns_ability(g: &Game, source: Uid) -> bool {
    g.actions()
        .iter()
        .any(|a| matches!(a,Action::Ability{uid,..} if *uid==source))
}

// historicalIce:544
#[test]
fn chameleon_returns_and_only_study_guides_purchased_power_survives() {
    let mut g = table();
    grip(&mut g, 4);
    let chameleon = put(&mut g, "chameleon", "");
    g.trigger(chameleon, Event::DiscardEnded).unwrap();
    play(&mut g, |_, _| None);
    assert!(has(&g.runner.hand, chameleon));
    let [guide, faust] = ["study_guide", "faust"].map(|p| put(&mut g, p, ""));
    let wall = rez(&mut g, "ice_wall", "rd");
    encounter(&mut g, wall);
    ability(&mut g, guide);
    let base = strength(&g, faust).unwrap();
    pump(&mut g, faust, 0);
    g.apply(Action::Encounter(Choice::Interface(faust)))
        .unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(strength(&g, faust), Some(base + 2));
    assert_eq!(g.runner.hand.len(), 3);
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    enter(&mut g, Window::Movement);
    assert_eq!(strength(&g, guide), Some(1));
    assert_eq!(strength(&g, faust), Some(base));
}

// historicalIce:678
#[test]
fn harvester_discards_excess_and_the_replacing_deva_uses_its_own_restriction() {
    let mut g = table();
    grip(&mut g, 5);
    let harvester = rez(&mut g, "harvester", "rd");
    first(&mut g, harvester, 0);
    assert_eq!(g.runner.hand.len(), runner::hand_size(&g));
    let installed = put(&mut g, "sadyojata", "");
    let selected = add(&mut g, "vamadeva");
    add(&mut g, "aghora");
    g.phase = Phase::Response;
    g.side = Runner;
    ability(&mut g, installed);
    play(&mut g, |_, a| pick(a, selected));
    assert!(has(&g.runner.hand, installed));
    assert!(has(&g.rig, selected));
    let wall = rez(&mut g, "ice_wall", "rd");
    encounter(&mut g, harvester);
    assert!(g.breaker_restriction(piece(&g, selected)).is_some());
    g.run.as_mut().unwrap().ice = Some(wall);
    assert!(g.breaker_restriction(piece(&g, selected)).is_none());
}

// historicalIce:694
#[test]
fn interrupt_taxes_both_the_sacrificial_interface_and_the_normal_break() {
    let mut g = table();
    let interrupt = rez(&mut g, "interrupt_0", "rd");
    let ice = rez(&mut g, "enigma", "rd");
    let [hunger, burner] = ["endless_hunger", "desperado"].map(|p| put(&mut g, p, ""));
    encounter(&mut g, ice);
    first(&mut g, interrupt, 0);
    run::boost(&mut g, hunger, 5);
    let stop = Action::Encounter(Choice::Interface(hunger));
    assert_eq!(view::action(&g, &stop)["creditCost"], 1);
    g.apply(stop).unwrap();
    pick_one(&mut g, burner);
    let rows = &g.run.as_ref().unwrap().subs;
    assert!(rows[1].broken && !rows[0].broken);
    assert!(has(&g.runner.discard, burner));
    g.trash_by(Runner, hunger).unwrap();
    let blade = put(&mut g, "gordian_blade", "");
    assert!(
        g.actions()
            .iter()
            .any(|a| matches!(a,Action::Encounter(Choice::Break{uid,cost:2,..}) if *uid==blade))
    );
}

// historicalIce:716
#[test]
fn magnet_moves_and_blanks_one_knight_and_brahman_can_return_itself() {
    let mut g = table();
    let [a, b] = ["ice_wall", "ice_wall"].map(|p| rez(&mut g, p, "rd"));
    let [first, second] = ["knight", "knight"].map(|p| put(&mut g, p, ""));
    g.piece_mut(first).unwrap().host = Some(a);
    g.piece_mut(second).unwrap().host = Some(b);
    let magnet = put(&mut g, "magnet", "rd");
    g.rez(magnet, 0).unwrap();
    play(&mut g, |_, m| pick(m, second));
    assert_eq!(piece(&g, second).host, Some(magnet));
    let brahman = put(&mut g, "brahman", "");
    encounter(&mut g, magnet);
    assert!(g.suppressed(second));
    assert!(full(&g, second).is_none() && !owns_ability(&g, second));
    g.apply(full(&g, brahman).unwrap()).unwrap();
    drive(
        &mut g,
        |g| g.run.as_ref().unwrap().phase == Window::Movement,
        |_, a| pick(a, brahman),
    );
    assert_eq!(g.runner.deck[0].uid, brahman);
}

// historicalIce:735
#[test]
fn fairchild_allows_different_choices_for_each_price() {
    let (mut g, three) = setup("fairchild_3_0", 5);
    let base = rez(&mut g, "fairchild", "rd");
    let [a, b] = ["mimic", "corroder"].map(|p| put(&mut g, p, ""));
    g.runner.credits = 16;
    first(&mut g, three, 0);
    row(&mut g, three, 1, |_, m| {
        pick(m, a).or_else(|| m.last().cloned())
    });
    assert!(has(&g.runner.discard, a));
    assert_eq!(g.runner.credits, 13);
    g.run.as_mut().unwrap().ice = Some(base);
    for i in 0..4 {
        row(&mut g, base, i, |_, m| {
            pick(m, b).or_else(|| {
                m.iter()
                    .find(|a| {
                        matches!(a, Action::Encounter(Choice::Pay(_) | Choice::CoreDamage(_)))
                    })
                    .cloned()
            })
        });
    }
    assert!(!ended(&g));
    assert!(has(&g.runner.discard, b));
    assert_eq!(g.runner.credits, 5);
}

// historicalIce:754
#[test]
fn data_ward_payment_precedes_damage_drain_and_an_advanced_mausolus_stop() {
    let mut g = table();
    grip(&mut g, 5);
    let [mausolus, dna, ward] =
        ["mausolus", "dna_tracker", "data_ward"].map(|p| rez(&mut g, p, "rd"));
    g.runner.credits = 7;
    approach(&mut g, "rd");
    enter(&mut g, Window::EncounterIce);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(ward));
    assert_eq!(g.runner.tags, 0);
    first(&mut g, dna, 1);
    assert_eq!(g.runner.hand.len(), 4);
    assert_eq!(g.runner.credits, 2);
    g.place_advancement(mausolus, 3).unwrap();
    first(&mut g, mausolus, 2);
    assert!(ended(&g));
    assert_eq!(g.runner.tags, 1);
}

// historicalIce:773
#[test]
fn sherlock_and_mind_game_bottom_the_selected_programs() {
    let (mut g, sherlock) = setup("sherlock_2_0", 0);
    let mind = rez(&mut g, "mind_game", "hq");
    let [a, b, c] = ["mimic", "corroder", "yog_0"].map(|p| put(&mut g, p, ""));
    row(&mut g, sherlock, 0, |_, m| pick(m, a));
    assert_eq!(g.runner.deck.last().unwrap().uid, a);
    row(&mut g, mind, 0, |g, m| {
        bids(g, m, 0, 1)
            .or_else(|| pick(m, b))
            .or_else(|| server(m, "rd"))
    });
    assert!(ended(&g));
    assert_eq!(g.runner.deck.last().unwrap().uid, b);
    assert!(has(&g.rig, c));
}

#[test]
fn mind_game_removes_a_created_facedown_payment_without_bottoming_it() {
    let (mut g, mind) = setup("mind_game", 0);
    let copy = g.create_event(crate::id("easy_mark").unwrap()).unwrap();
    g.install_facedown(copy).unwrap();
    let mut g = restore(&g);
    let before: Vec<_> = g.runner.deck.iter().map(crate::Source::from).collect();
    g.begin_recording();
    row(&mut g, mind, 0, |g, m| {
        bids(g, m, 0, 1)
            .or_else(|| pick(m, copy))
            .or_else(|| server(m, "rd"))
    });
    assert!(ended(&g));
    assert!(!has(&g.rig, copy));
    assert!(has(&g.runner.removed, copy));
    assert!(g.runner.deck.iter().map(crate::Source::from).eq(before));
    let events = &g.activity().events;
    assert!(events.iter().any(|e| matches!(
        e.fact, crate::Occurrence::Removed { card, from: crate::Location::Installed(None), .. }
            if card.uid == copy
    )));
    assert!(!events.iter().any(|e| matches!(
        e.fact, crate::Occurrence::Returned { card, .. } if card.uid == copy
    )));
}

// historicalIce:789
#[test]
fn herald_advances_and_macrophage_and_bulwark_trash_distinct_programs() {
    let (mut g, herald) = setup("herald", 0);
    let wall = put(&mut g, "ice_wall", "rd");
    row(&mut g, herald, 1, |_, a| {
        pick(a, wall).or(Some(Action::CorpChoice(Order::Amount(2))))
    });
    assert_eq!(piece(&g, wall).advancement, 2);
    let [a, b, c] = ["crypsis", "crypsis", "corroder"].map(|p| put(&mut g, p, ""));
    for (print, i, victim) in [("macrophage", 1, a), ("bulwark", 0, c)] {
        let ice = rez(&mut g, print, "rd");
        row(&mut g, ice, i, |_, m| pick(m, victim));
        assert!(has(&g.runner.discard, victim));
    }
    assert!(has(&g.rig, b));
}

// historicalIce:803
#[test]
fn paperclip_from_the_heap_limits_the_break_count_to_its_boost() {
    let mut g = table();
    rez(&mut g, "hive", "rd");
    let clip = zone(&mut g, "paperclip", "discard");
    g.runner.credits = 10;
    approach(&mut g, "rd");
    enter(&mut g, Window::EncounterIce);
    assert!(has(&g.rig, clip));
    pump(&mut g, clip, 3);
    assert_eq!(
        g.run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .filter(|s| s.broken)
            .count(),
        3
    );
}

// historicalIce:818
#[test]
fn fawkes_and_dai_v_have_different_stealth_requirements() {
    let (mut g, _) = setup("ice_wall", 0);
    let [fawkes, mantle, dai] = ["fawkes", "mantle", "dai_v"].map(|p| put(&mut g, p, ""));
    let before = strength(&g, fawkes).unwrap();
    pump(&mut g, fawkes, 2);
    assert_eq!(strength(&g, fawkes), Some(before + 2));
    assert_eq!(piece(&g, mantle).credits, 0);
    assert!(!owns_ability(&g, dai));
    g.piece_mut(mantle).unwrap().credits = 2;
    ability(&mut g, dai);
    play(&mut g, |_, _| None);
    assert!(g.fully_broken_this_encounter());
    assert_eq!(piece(&g, mantle).credits, 0);
}

// historicalIce:836
#[test]
fn fawkes_needs_a_pool_credit_to_reach_architect() {
    for amount in [1, 2] {
        let (mut g, _) = setup("architect", 0);
        let [fawkes, mantle] = ["fawkes", "mantle"].map(|p| put(&mut g, p, ""));
        let credits = g.runner.credits;
        pump(&mut g, fawkes, amount);
        assert_eq!(piece(&g, mantle).credits, 0);
        assert_eq!(g.runner.credits, credits - amount + 1);
        assert_eq!(strength(&g, fawkes), Some(1 + amount));
        assert_eq!(
            g.actions()
                .iter()
                .any(|a| matches!(a,Action::Encounter(Choice::Break{uid,..}) if *uid==fawkes)),
            amount == 2
        );
    }
}

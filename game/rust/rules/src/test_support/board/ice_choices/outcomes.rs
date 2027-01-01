//! Full consequences from tests/engine/outcomesIceTargets.test.ts.
//! Biawak shares the trash-or-end matrix in optional.rs.
use super::triggers::{ability, as_corp, complete};
use super::*;
use crate::{Effect, Event, Occurrence, Phase, runner, trace};

fn trash(g: &Game, uid: Uid, by: Option<crate::Side>) -> u64 {
    g.activity()
        .events
        .iter()
        .find_map(|event| match event.fact {
            Occurrence::Trash {
                card, by: actor, ..
            } if card.uid == uid => {
                assert_eq!(actor, by);
                Some(event.origin.invocation)
            }
            _ => None,
        })
        .expect("missing trash event")
}

fn printed(g: &Game, ice: Uid) -> i16 {
    g.piece(ice).unwrap().id.card().strength.unwrap()
}

#[test]
fn a_discounted_anvil_fires_its_first_arrow_without_a_second_encounter() {
    let mut g = table();
    let ice = rez(&mut g, "mycoweb", "hq");
    let target = put(&mut g, "anvil", "rd");
    let cost = g.piece(target).unwrap().id.card().cost.unwrap();
    g.begin_recording();
    let mut checked = false;
    complete(&mut g, "hq", |_, a| {
        if let Some(action) = pick(a, target) {
            assert_eq!(targets(a), [target]);
            checked = true;
            return Some(action);
        }
        pick_sub(a, 0)
    });
    assert!(checked);
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Encountered { .. }))
            .count(),
        1
    );
    assert!(g.piece(ice).unwrap().rezzed && g.piece(target).unwrap().rezzed);
    assert_eq!(g.corp.credits, 30 - cost + 2 + 1);
    assert_eq!(g.runner.credits, 29);
}

#[test]
fn ezam_preserves_installed_state_during_the_swap_and_inspects_rd_privately() {
    let mut g = table();
    let ice = rez(&mut g, "ezam", "hq");
    let target = put(&mut g, "akhet", "rd");
    g.piece_mut(target).unwrap().advancement = 2;
    as_corp(&mut g);
    ability(&mut g, ice);
    play(&mut g, |_, a| pick(a, target));
    assert_eq!(g.corp.clicks, 3);
    assert_eq!(ids(&g.server("hq").unwrap().ice), [target]);
    assert_eq!(ids(&g.server("rd").unwrap().ice), [ice]);
    assert!(g.piece(ice).unwrap().rezzed && !g.piece(target).unwrap().rezzed);
    assert_eq!(g.piece(target).unwrap().advancement, 2);
    g.side = Runner;
    g.active = Runner;
    g.phase = Phase::Action;
    let top = zone(&mut g, "offworld_office", "deck");
    g.begin_recording();
    complete(&mut g, "rd", |_, a| {
        a.contains(&Action::Answer(true))
            .then_some(Action::Answer(true))
    });
    assert_eq!(g.corp.deck.last().unwrap().uid, top);
    assert_eq!(g.runner.points, 0);
    let seen: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            Occurrence::Look {
                side,
                deck: Corp,
                ids,
                ..
            } if ids.iter().any(|p| p.name() == "offworld_office") => Some(*side),
            _ => None,
        })
        .collect();
    assert_eq!(seen, [Corp]);
    assert!(
        !crate::view::view(&g, Runner, &[])
            .to_string()
            .contains("offworld_office")
    );
}

#[test]
fn akhet_can_advance_either_side_and_meet_its_own_strength_threshold() {
    let (mut g, ice) = setup("akhet", 0);
    let target = put(&mut g, "cleaver", "");
    g.piece_mut(ice).unwrap().advancement = 2;
    for uid in [target, ice] {
        row(&mut g, ice, 0, |_, a| pick(a, uid));
    }
    assert_eq!(g.corp.credits, 32);
    assert_eq!(g.piece(target).unwrap().advancement, 1);
    assert_eq!(run::strength(&g, ice), Some(printed(&g, ice) + 3));
}

#[test]
fn vasilisa_enables_both_syailendra_counters_in_time_to_resolve_the_full_encounter() {
    let mut g = table();
    let ice = rez(&mut g, "syailendra", "hq");
    rez(&mut g, "vasilisa", "hq");
    g.piece_mut(ice).unwrap().advancement = 2;
    add(&mut g, "sure_gamble");
    complete(&mut g, "hq", |_, a| {
        pick(a, ice).or_else(|| {
            a.contains(&Action::Answer(true))
                .then_some(Action::Answer(true))
        })
    });
    assert_eq!(g.corp.credits, 29);
    assert_eq!(g.piece(ice).unwrap().advancement, 5);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.runner.credits, 28);
    assert!(g.runner.hand.is_empty());
}

#[test]
fn vicsek_tags_and_trashes_itself_before_capacitor_counts_the_tags() {
    let mut g = table();
    let cap = rez(&mut g, "capacitor", "hq");
    let ice = rez(&mut g, "vicsek", "hq");
    g.runner.tags = 1;
    add(&mut g, "sure_gamble");
    complete(&mut g, "hq", |_, _| None);
    assert!(has(&g.corp.discard, ice));
    assert_eq!(g.runner.tags, 3);
    assert_eq!(run::strength(&g, cap), Some(printed(&g, cap) + 2));
    assert_eq!(g.corp.credits, 33);
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn returning_keiko_demands_an_immediate_game_trash_to_free_memory() {
    let (mut g, ice) = setup("f2p", 0);
    let console = put(&mut g, "keiko", "");
    let programs = [0; 3].map(|_| put(&mut g, "mayfly", ""));
    assert_eq!(runner::max_memory(&g), 6);
    g.begin_recording();
    row(&mut g, ice, 0, |g, a| {
        pick(a, if g.side == Corp { console } else { programs[1] })
    });
    assert!(has(&g.runner.hand, console));
    assert_eq!(runner::max_memory(&g), 4);
    assert!(has(&g.runner.discard, programs[1]));
    trash(&g, programs[1], None);
}

#[test]
fn printed_trashes_are_independent_instructions_and_never_touch_hardware() {
    for print in ["bloop", "stavka", "bumi_1_0"] {
        let mut g = table();
        rez(&mut g, print, "hq");
        let one = put(&mut g, "cleaver", "");
        let two = put(&mut g, "unity", "");
        let hardware = put(&mut g, "buffer_drive", "");
        add(&mut g, "sure_gamble");
        g.begin_recording();
        complete(&mut g, "hq", |g, a| {
            if g.side == Runner {
                decline(a)
            } else {
                pick(a, one).or_else(|| pick(a, two))
            }
        });
        assert!(has(&g.runner.discard, one), "{print}");
        let first = trash(&g, one, Some(Corp));
        if print == "bumi_1_0" {
            assert!(has(&g.rig, two));
        } else {
            assert!(has(&g.runner.discard, two));
            assert_ne!(first, trash(&g, two, Some(Corp)));
        }
        assert_eq!(g.runner.core, u8::from(print != "stavka"));
        assert!(has(&g.rig, hardware));
    }
}

#[test]
fn hagen_and_hammer_trash_the_ai_and_only_hammer_can_trash_the_hardware() {
    for print in ["hagen", "hammer"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let specialist = put(&mut g, "cleaver", "");
        let ai = put(&mut g, "mayfly", "");
        let hardware = put(&mut g, "keiko", "");
        if print == "hagen" {
            assert_eq!(run::strength(&g, ice), Some(printed(&g, ice) - 2));
        }
        complete(&mut g, "hq", |_, a| {
            pick(a, ai).or_else(|| pick(a, hardware))
        });
        assert!(has(&g.rig, specialist));
        assert!(has(&g.runner.discard, ai));
        assert_eq!(has(&g.runner.discard, hardware), print == "hammer");
        assert_eq!(has(&g.rig, hardware), print == "hagen");
        if print == "hagen" {
            assert_eq!(run::strength(&g, ice), Some(printed(&g, ice) - 1));
        }
    }
}

#[test]
fn cloud_eater_and_tyr_offer_the_entire_rig_and_record_corp_as_the_trashing_side() {
    for print in ["cloud_eater", "tyr"] {
        let (mut g, ice) = setup(print, 0);
        let rig = ["cleaver", "keiko", "daily_casts"].map(|p| put(&mut g, p, ""));
        g.begin_recording();
        row(&mut g, ice, usize::from(print == "tyr"), |g, a| {
            assert_eq!(g.side, Corp);
            assert_eq!(targets(a), rig);
            pick(a, rig[2])
        });
        assert!(has(&g.runner.discard, rig[2]));
        trash(&g, rig[2], Some(Corp));
        assert_eq!(g.corp.credits, if print == "tyr" { 33 } else { 30 });
    }
}

#[test]
fn empiricist_returns_the_selected_hq_copy_after_drawing_before_damage_and_tags() {
    let mut g = table();
    rez(&mut g, "empiricist", "hq");
    let old = add(&mut g, "palisade");
    let drawn = g.corp.deck[0].uid;
    for _ in 0..3 {
        add(&mut g, "sure_gamble");
    }
    complete(&mut g, "hq", |_, a| pick(a, old));
    assert_eq!(g.corp.deck[0].uid, old);
    assert!(has(&g.corp.hand, drawn));
    assert_eq!(g.runner.tags, 1);
    assert!(g.runner.hand.is_empty());
}

#[test]
fn flywheel_pays_twice_when_a_draw_is_declined_and_tsarevna_draws_two() {
    let (mut g, ice) = setup("flywheel", 0);
    first(&mut g, ice, 0);
    row(&mut g, ice, 1, |_, a| decline(a));
    assert_eq!(g.corp.credits, 32);
    assert_eq!(g.corp.hand.len(), 1);
    let other = rez(&mut g, "unsmiling_tsarevna", "rd");
    first(&mut g, other, 2);
    assert_eq!(g.corp.hand.len(), 3);
}

#[test]
fn sleipnir_draws_then_shuffles_the_selected_agenda_from_either_zone() {
    for origin in ["discard", "hand"] {
        let mut g = table();
        rez(&mut g, "sleipnir", "hq");
        let card = zone(&mut g, "offworld_office", origin);
        let drawn = g.corp.deck[0].uid;
        complete(&mut g, "hq", |_, a| pick(a, card));
        assert!(g.this_turn.successful.is_empty());
        assert!(has(&g.corp.hand, drawn));
        assert!(has(&g.corp.deck, card));
        assert_eq!(g.corp.deck.len(), 8);
    }
}

#[test]
fn lycian_loses_its_subtype_at_either_turn_end_and_may_rez_as_another_type() {
    let mut g = table();
    let ice = put(&mut g, "lycian_multi_munition", "hq");
    for (side, mask, chosen, other) in [
        (Runner, 2, "sentry", "barrier"),
        (Corp, 1, "barrier", "sentry"),
    ] {
        g.active = side;
        g.side = side;
        g.rez(ice, 0).unwrap();
        play(&mut g, |_, _| {
            Some(Action::CorpChoice(Order::GainTypes(mask)))
        });
        assert!(g.ice_has_type(g.piece(ice).unwrap(), chosen));
        assert!(!g.ice_has_type(g.piece(ice).unwrap(), other));
        g.trigger(ice, Event::TurnEnded).unwrap();
        play(&mut g, |_, _| None);
        assert!(!g.piece(ice).unwrap().rezzed);
        assert!(!g.ice_has_type(g.piece(ice).unwrap(), chosen));
    }
}

fn traces(g: &Game) -> Vec<trace::Resolution> {
    g.activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Trace(t) => Some(t),
            _ => None,
        })
        .collect()
}

#[test]
fn winchester_resolves_a_tied_trace_then_only_ends_the_run_on_hq() {
    let mut g = table();
    let ice = rez(&mut g, "winchester", "hq");
    let other = rez(&mut g, "winchester", "rd");
    let program = put(&mut g, "cleaver", "");
    let hardware = put(&mut g, "buffer_drive", "");
    assert_eq!(run::live_subroutines(&g, g.piece(ice).unwrap()).count(), 3);
    assert_eq!(
        run::live_subroutines(&g, g.piece(other).unwrap()).count(),
        2
    );
    g.begin_recording();
    complete(&mut g, "hq", |g, a| {
        if let Some(Effect::Trace(b)) = g.prompt.map(|p| p.effect) {
            return bids(g, a, 0, if b.base == 4 { 4 } else { 0 });
        }
        pick(a, hardware).or_else(|| decline(a))
    });
    let observed = traces(&g)
        .into_iter()
        .map(|t| {
            (
                t.source.uid,
                t.base,
                t.runner,
                t.strength() > t.resistance(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        observed,
        [(ice, 4, 4, false), (ice, 3, 0, true), (ice, 3, 0, true)]
    );
    assert_eq!(g.runner.credits, 26);
    assert!(has(&g.rig, program));
    assert!(has(&g.runner.discard, hardware));
    assert!(g.this_turn.successful.is_empty());
    complete(&mut g, "rd", |g, a| {
        bids(g, a, 0, 0).or_else(|| pick(a, program))
    });
    assert!(has(&g.runner.discard, program));
    assert!(g.this_turn.successful.servers().iter().any(|s| s == "rd"));
}

#[test]
fn flip_switch_resolves_before_trebuchet_bids_then_link_and_run_credits_preserve_access() {
    let (mut g, ice) = setup("trebuchet", 0);
    let flip = put(&mut g, "flip_switch", "");
    put(&mut g, "cybertrooper_talut", "");
    g.run.as_mut().unwrap().credits = 1;
    g.manual_funding = [false, true];
    g.runner.credits = 1;
    g.begin_recording();
    let mut stages = Vec::new();
    row(&mut g, ice, 1, |g, a| {
        if g.funding.is_some() {
            stages.push("funding");
            return Some(Action::Funding(1));
        }
        if let Some(Effect::Trace(b)) = g.prompt.map(|p| p.effect) {
            stages.push(if g.side == Corp { "corp" } else { "runner" });
            assert_eq!(b.base, 0);
            assert_eq!(trace::link(g, b), 1);
            assert_eq!(b.corp, (g.side == Runner).then_some(2));
            if g.side == Runner {
                assert_eq!(a, [Action::Bid(0), Action::Bid(1), Action::Bid(2)]);
            }
            return bids(g, a, 2, 1);
        }
        stages.push("interrupt");
        assert!(g.prompt.is_some_and(|p| p.source == flip));
        Some(Action::Answer(true))
    });
    assert_eq!(stages, ["interrupt", "corp", "runner", "funding"]);
    assert!(has(&g.runner.discard, flip));
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
    assert_eq!(g.runner.credits, 1);
    assert!(!g.run.as_ref().unwrap().steal_locked());
    let reports = traces(&g);
    assert_eq!(reports.len(), 1);
    let t = reports[0];
    assert_eq!(
        (
            t.source.uid,
            t.base,
            t.link,
            t.corp,
            t.runner,
            t.strength() > t.resistance()
        ),
        (ice, 0, 1, 2, 1, false)
    );
    row(&mut g, ice, 1, |g, a| bids(g, a, 0, 0));
    assert!(g.run.as_ref().unwrap().steal_locked());
}

#[test]
fn descent_returns_to_hq_and_the_game_trashes_its_hosted_trojan() {
    let mut g = table();
    let ice = rez(&mut g, "descent", "hq");
    let trojan = put(&mut g, "botulus", "");
    assert_eq!(g.piece(trojan).unwrap().host, Some(ice));
    as_corp(&mut g);
    g.begin_recording();
    g.trigger(ice, Event::TurnStarted).unwrap();
    play(&mut g, |_, _| Some(Action::Answer(true)));
    assert!(has(&g.corp.hand, ice));
    assert!(has(&g.runner.discard, trojan));
    trash(&g, trojan, None);
}

#[test]
fn multiple_flip_switches_only_offer_one_interrupt_and_consume_only_the_selected_copy() {
    use trace7_cards::{ice::Template, trace::Bid};
    for skip in [false, true] {
        let (mut g, ice) = setup("trebuchet", 0);
        let one = put(&mut g, "flip_switch", "");
        let two = put(&mut g, "flip_switch", "");
        trace::begin_at(
            &mut g,
            ice,
            Bid {
                base: 6,
                row: Some(Template::Printed(crate::id("trebuchet").unwrap(), 1)),
                ..Bid::ABILITY
            },
        )
        .unwrap();
        let mut offers = 0;
        play(&mut g, |g, a| {
            if let Some(Effect::Trace(b)) = g.prompt.map(|p| p.effect) {
                assert_eq!(b.base, if skip { 6 } else { 0 });
                return bids(g, a, 0, 0);
            }
            offers += 1;
            assert_eq!(targets(a), [one, two]);
            if skip { decline(a) } else { pick(a, two) }
        });
        assert_eq!(offers, 1);
        assert!(has(&g.rig, one));
        assert_eq!(has(&g.rig, two), skip);
        assert_eq!(has(&g.runner.discard, two), !skip);
    }
}

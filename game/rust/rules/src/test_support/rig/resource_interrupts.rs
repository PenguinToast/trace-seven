//! tests/matches/resourcesInterrupts.test.ts — continue the same interrupted
//! run, response, or end-of-turn sequence on the original and restored game.
use super::{resource_table::*, *};
use crate::{
    Action::{Answer, Bid, Prevent, RemoveTag},
    Side::{Corp, Runner},
};

fn spring(b: &mut Board) {
    run_at(b, "remote1");
    until(b, |b| {
        b.game.side == Corp && b.game.actions().contains(&Answer(true))
    });
    pick(b, Answer(true));
}

fn ambush(resource: &str, trap: &str) -> Board {
    let mut b = deal(
        &[resource],
        &[],
        json!({"servers":[{"id":"remote1","root":[trap]}],"rigPower":{"jarogniew_mercs":2}}),
    );
    spring(&mut b);
    b
}

// resourcesInterrupts:6
#[test]
fn a_threat_reward_can_be_declined_taken_as_cash_or_used_to_clear_the_tag() {
    let print = "valentina_ferreira_carvalho";
    for (choice, left, tagged) in [
        (crate::runner::Mode::Decline, 18, true),
        (crate::runner::Mode::Gain, 20, true),
        (crate::runner::Mode::RemoveTags, 19, false),
    ] {
        let mut b = deal(
            &[],
            &[print, "jarogniew_mercs"],
            json!({"corp":{"scoredAgenda":"bellona"}}),
        );
        play(&mut b, "jarogniew_mercs");
        play(&mut b, print);
        reward(&mut b, choice);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.tags, u16::from(tagged));
        assert_eq!(b.game.runner.credits, left);
    }
}

#[test]
fn smart_install_order_only_stops_for_a_second_available_reward() {
    use crate::{Action, runner::Choice};
    let print = "valentina_ferreira_carvalho";
    for high in [false, true] {
        let config = if high {
            json!({"corp":{"scoredAgenda":"bellona"}})
        } else {
            json!({})
        };
        // Bling requires an actual zero-credit install. The resource costs
        // two, so install it with the discount from the event.
        let mut b = deal(&["bling"], &["career_fair", print, "daily_casts"], config);
        b.game.manual_windows[Runner as usize] = false;
        let bling = installed(&b, "bling").unwrap().uid;
        play(&mut b, "career_fair");
        let balance = b.game.runner.credits;
        b.card(print);
        let valentina = installed(&b, print).unwrap().uid;
        assert_eq!(b.game.runner.credits, balance);
        if high {
            let actions = b.game.actions();
            for uid in [bling, valentina] {
                assert!(actions.contains(&Action::Runner(Choice::Order(uid))));
            }
        } else {
            assert_eq!(
                b.game.prompt.map(|p| p.source),
                Some(bling),
                "Expected the sole optional install reaction, got {:?} {:?}",
                b.game.phase,
                b.game.actions()
            );
            pick(&mut b, Answer(false));
            ready(&mut b, Runner);
            assert!(b.game.hosted.is_empty());
        }
    }
}

// resourcesInterrupts:37
#[test]
fn an_optional_snare_response_rejoins_the_remaining_tag_and_net_damage() {
    for (resource, kept, paid) in [
        ("biometric_spoofing", 4, 0),
        ("bio_modeled_network", 4, 0),
        ("sacrificial_clone", 0, 20),
        ("guru_davinder", 5, 4),
        ("caldera", 3, 3),
        ("decoy", 2, 0),
        ("new_angeles_city_hall", 2, 2),
    ] {
        for yes in [true, false] {
            let mut b = ambush(resource, "snare");
            let amount = matches!(resource, "caldera" | "new_angeles_city_hall");
            if amount {
                // Tags and net damage have distinct continuations. Both
                // present the chosen prevention amount as the signed mode.
                b.mode(i16::from(yes));
            } else {
                pick(&mut b, Answer(yes));
            }
            ready(&mut b, Runner);
            assert_eq!(
                b.game.runner.hand.len(),
                if yes {
                    kept
                } else if resource == "guru_davinder" {
                    5
                } else {
                    2
                },
                "{resource} {yes}"
            );
            assert_eq!(
                b.game.runner.credits,
                20 - if yes { paid } else { 0 },
                "{resource} {yes}"
            );
            assert_eq!(
                b.game.runner.tags,
                u16::from(
                    !yes || !matches!(
                        resource,
                        "sacrificial_clone" | "decoy" | "new_angeles_city_hall"
                    )
                ),
                "{resource} {yes}"
            );
            assert_eq!(
                installed(&b, resource).is_some(),
                amount
                    || if resource == "guru_davinder" {
                        yes
                    } else {
                        !yes
                    },
                "{resource} {yes}"
            );
        }
    }
}

// resourcesInterrupts:50
#[test]
fn the_defensive_trace_can_be_skipped_or_stop_either_part_of_an_ambush() {
    for trap in ["snare", "byte"] {
        for effect in ["pass", "prevent-tag", "prevent-net"] {
            let mut b = ambush("no_one_home", trap);
            let prevent = effect != "pass";
            pick(&mut b, Answer(prevent));
            let v = crate::view::view(&b.game, Corp, &b.game.actions());
            assert_eq!(v["traceBid"]["base"].as_i64(), prevent.then_some(0));
            if prevent {
                pick(&mut b, Bid(0));
                pick(&mut b, Bid(0));
                pick(&mut b, Answer(effect == "prevent-tag"));
            }
            ready(&mut b, Runner);
            assert_eq!(b.game.runner.tags, u16::from(effect != "prevent-tag"));
            assert_eq!(
                b.game.runner.hand.len(),
                if effect == "prevent-net" { 5 } else { 2 }
            );
            assert_eq!(b.game.rig.len(), usize::from(!prevent));
        }
    }
}

// resourcesInterrupts:68
#[test]
fn avoiding_the_meat_damage_does_not_avoid_the_prisec_tag() {
    for print in ["citadel_sanctuary", "jarogniew_mercs", "crash_space"] {
        for yes in [true, false] {
            let mut b = ambush(print, "prisec");
            let citadel = print == "citadel_sanctuary";
            pick(
                &mut b,
                if citadel {
                    Answer(yes)
                } else {
                    Prevent(usize::from(yes))
                },
            );
            ready(&mut b, Runner);
            assert_eq!(b.game.runner.tags, 1);
            assert_eq!(
                b.game.runner.hand.len(),
                if !yes {
                    4
                } else if citadel {
                    0
                } else {
                    5
                }
            );
            if print == "jarogniew_mercs" {
                assert_eq!(installed(&b, print).unwrap().power, if yes { 1 } else { 2 });
            } else {
                assert_eq!(installed(&b, print).is_some(), !yes);
            }
        }
    }
}

fn gallery(b: &mut Board, take: bool) {
    let target = b
        .game
        .runner
        .hand
        .iter()
        .find(|p| p.id.name() == "cleaver")
        .unwrap()
        .uid;
    let uid = b.game.uid(target);
    until(b, |b| {
        b.offers()
            .iter()
            .any(|a| a["card"] == uid && a["kind"] != "play")
    });
    if take {
        b.choose(|a| a["card"] == uid);
    } else {
        b.decline();
    }
}

// resourcesInterrupts:80
#[test]
fn tag_removal_opens_the_optional_discounted_install() {
    for take in [true, false] {
        let mut b = deal(
            &["thunder_art_gallery"],
            &["jarogniew_mercs", "cleaver"],
            json!({}),
        );
        play(&mut b, "jarogniew_mercs");
        ready(&mut b, Runner);
        pick(&mut b, RemoveTag);
        gallery(&mut b, take);
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.runner.credits, if take { 16 } else { 18 });
        assert_eq!(installed(&b, "cleaver").is_some(), take);
    }
}

// resourcesInterrupts:93
#[test]
fn the_empty_grip_draw_uses_the_invested_amount_then_discards_the_bag() {
    let mut b = deal(
        &[],
        &["bug_out_bag"],
        json!({"servers":[{"id":"remote1","root":["snare"]}]}),
    );
    let bag = play(&mut b, "bug_out_bag");
    pick(
        &mut b,
        crate::Action::Runner(crate::runner::Choice::Amount(3)),
    );
    play(&mut b, "sure_gamble");
    spring(&mut b);
    assert!(b.game.runner.hand.is_empty());
    end_runner(&mut b);
    assert_eq!(b.game.runner.hand.len(), 3);
    assert!(b.game.runner.discard.iter().any(|p| p.uid == bag));
}

#[test]
fn safety_first_draws_only_below_the_modified_grip_limit() {
    for (rig, count, limit, draws) in [
        (json!(["safety_first"]), 2, 2, 0),
        (json!(["safety_first", "brain_cage", "brain_chip"]), 7, 8, 1),
        (json!(["safety_first", "brain_cage", "brain_chip"]), 8, 8, 0),
    ] {
        // The position already includes three stolen points for Brain Chip.
        let mut b = table(rig, &vec!["diesel"; count], json!([]), &[]);
        b.game.runner.core = 1;
        assert_eq!(b.game.hand_limit(Runner), limit);
        let stack = b.game.runner.deck.len();
        end_runner(&mut b);
        ready(&mut b, Corp);
        assert_eq!(b.game.runner.hand.len(), count + draws);
        assert_eq!(b.game.runner.deck.len(), stack - draws);
    }
}

// resourcesInterrupts:107
#[test]
fn the_end_of_turn_trace_can_clear_a_tag_from_the_prior_click_reward() {
    let mut b = deal(&["joshua_b", "citadel_sanctuary"], &[], json!({}));
    pick(&mut b, Answer(true));
    end_runner(&mut b);
    pick(&mut b, Answer(false));
    end_runner(&mut b);
    until(&mut b, |b| b.game.actions().contains(&Bid(0)));
    assert_eq!(b.game.runner.tags, 1);
    pick(&mut b, Bid(0));
    pick(&mut b, Bid(1));
    assert_eq!(b.game.runner.tags, 0);
}

// resourcesInterrupts:120
#[test]
fn one_hit_opens_three_damage_abilities_and_a_draw() {
    let clan = "clan_vengeance";
    let mut b = deal(
        &[clan, "officer_frank", "first_responders", "synthetic_blood"],
        &[],
        json!({"servers":[{"id":"remote1","root":["prisec"]}]}),
    );
    spring(&mut b);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 5);
    assert_eq!(installed(&b, clan).unwrap().power, 1);
    for print in ["first_responders", "officer_frank", clan] {
        ready(&mut b, Runner);
        ability(&mut b, print);
    }
    ready(&mut b, Runner);
    assert_eq!(b.game.corp.hand.len(), 2);
    assert_eq!(b.game.runner.hand.len(), 6);
    assert_eq!(b.game.runner.credits, 17);
}

// resourcesInterrupts:139
#[test]
fn paparazzi_prevents_meat_damage_without_avoiding_the_tag() {
    let mut b = ambush("paparazzi", "prisec");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 5);
}

// resourcesInterrupts:146
#[test]
fn declining_net_prevention_still_opens_the_paid_window_for_damage_reactions() {
    let mut b = deal(
        &["no_one_home", "salvaged_vanadis_armory", "safety_first"],
        &[],
        json!({"servers":[{"id":"rd","ice":["neural_katana"]}],"corp":{"readyIce":"rd"}}),
    );
    run_at(&mut b, "rd");
    pick(&mut b, Answer(false));
    let before = b.game.corp.deck.len();
    ability(&mut b, "salvaged_vanadis_armory");
    ready(&mut b, Runner);
    assert_eq!(b.game.corp.deck.len(), before - 3);
    assert_eq!(b.game.runner.hand.len(), 2);
    end_runner(&mut b);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// resourcesInterrupts:163
#[test]
fn tag_avoidance_unlocks_the_same_discount_without_the_basic_action_cost() {
    let mut b = deal(
        &["thunder_art_gallery", "decoy"],
        &["jarogniew_mercs", "cleaver"],
        json!({}),
    );
    play(&mut b, "jarogniew_mercs");
    pick(&mut b, Answer(true));
    gallery(&mut b, true);
    assert_eq!(b.game.runner.tags, 0);
    assert!(installed(&b, "cleaver").is_some());
    assert_eq!(b.game.runner.credits, 18);
}

//! Paparazzi satisfies tagged conditions without adding even a virtual tag.
use super::super::super::{identity, operation_modes, roots};
use super::*;
use crate::{Event, Occurrence};

fn paparazzi() -> Board {
    let mut b = fixture();
    install(&mut b, "paparazzi", "");
    assert!(b.game.is_tagged());
    assert_eq!(b.game.effective_tags(), 0);
    b
}

#[test]
fn mindscaping_warns_only_when_the_effective_tag_count_is_zero() {
    for (mut b, damage) in [(paparazzi(), 0), (informer(), 1)] {
        assert!(b.game.is_tagged());
        assert_eq!(b.game.runner.tags, 0);
        let grip = b.game.runner.hand.len();
        play(&mut b, "mindscaping");
        let view = crate::view::view(&b.game, Corp, &b.game.actions());
        let row = &view["effectChoices"]["rows"][1];
        assert_eq!(row["labelMessage"]["args"]["0"], damage);
        assert_eq!(
            row["warningMessage"]["key"].as_str(),
            (damage == 0).then_some("No tags")
        );
        let runner = crate::view::view(&b.game, Runner, &b.game.actions());
        assert!(runner.get("effectChoices").is_none());
        boolean(&mut b, false);
        assert_eq!(grip - b.game.runner.hand.len(), damage);
    }
}

#[test]
fn market_research_scores_the_paparazzi_bonus_without_a_tag_counter() {
    for (print, bonus) in [("market_research", 1), ("reboot_market_research", 2)] {
        let mut b = paparazzi();
        let agenda = identity::agenda(&mut b, print, "new");
        let printed = piece(&b, agenda).id.card().points.unwrap();
        operation_modes::score(&mut b, agenda);
        assert_eq!(piece(&b, agenda).agenda, 1);
        assert_eq!(b.game.corp.points, printed + bonus);
        assert_eq!(b.game.runner.tags, 0);
    }
}

#[test]
fn paparazzi_activates_both_predictive_model_and_esca_on_access() {
    for print in ["quantum_predictive_model", "esca"] {
        let mut b = paparazzi();
        let target = top(&mut b, print);
        operation_modes::runner(&mut b);
        let grip = b.game.runner.hand.len();
        let credits = b.game.runner.credits;
        b.run("rd");
        roots::finish(&mut b);
        if print == "quantum_predictive_model" {
            assert!(has(&b.game.corp.scored, target));
            assert_eq!(b.game.corp.points, 1);
        } else {
            assert_eq!(b.game.runner.hand.len(), grip - 1);
            assert_eq!(b.game.runner.credits, credits - 1);
        }
        assert_eq!(b.game.runner.tags, 0);
    }
}

#[test]
fn paparazzi_prevents_the_tagged_damage_instead_of_receiving_a_tag() {
    for (print, prevented) in [("orbital_superiority", 4), ("door_to_door", 1)] {
        let mut b = paparazzi();
        let grip = b.game.runner.hand.len();
        if print == "orbital_superiority" {
            let agenda = identity::agenda(&mut b, print, "new");
            operation_modes::score(&mut b, agenda);
        } else {
            play(&mut b, print);
            b.game.begin_turn(Runner).unwrap();
            b.game.settle().unwrap();
            roots::through(&mut b, |b| b.game.actions().contains(&Action::Bid(0)));
            identity::exact(&mut b, Action::Bid(0));
            identity::exact(&mut b, Action::Bid(0));
        }
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.runner.hand.len(), grip);
        assert!(
            b.game.activity().events.iter().any(|e| matches!(
                &e.fact, Occurrence::DamagePrevented(r)
                    if r.card.print.name() == "paparazzi" && r.prevented == prevented
            )),
            "{print}"
        );
    }
}

#[test]
fn paparazzi_permits_the_judge_rez_and_doubles_reality_income() {
    let mut b = fixture();
    b.game.corp.credits = 15;
    let judge = install(&mut b, "zealous_judge", "new");
    let print = piece(&b, judge).id;
    assert!(b.game.rez_restriction(print).is_some());
    install(&mut b, "paparazzi", "");
    assert!(b.game.rez_restriction(print).is_none());
    b.game.rez(judge, 0).unwrap();
    b.game.settle().unwrap();
    assert!(piece(&b, judge).rezzed);
    let reality = live(&mut b, "reality_threedee", "new");
    let bank = b.game.corp.credits;
    b.game.trigger(reality, Event::TurnStarted).unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.corp.credits, bank + 2);
    assert_eq!(b.game.runner.tags, 0);
}

#[test]
fn amanuensis_counts_physical_tags_only_at_the_end_of_the_turn() {
    for mut b in [paparazzi(), informer()] {
        operation_modes::runner(&mut b);
        let source = install(&mut b, "amanuensis", "");
        for tags in [0, 1] {
            let mut branch = b.reopen();
            branch.game.runner.tags = tags;
            crate::runner::notify(&mut branch.game, Event::DiscardEnded).unwrap();
            branch.game.settle().unwrap();
            branch.present();
            roots::finish(&mut branch);
            assert_eq!(piece(&branch, source).power, i16::from(tags != 0));
            assert_eq!(branch.game.runner.tags, tags);
        }
    }
}

#[test]
fn play_forecast_tracks_the_same_counters_as_the_live_play_and_granted_costs() {
    use crate::play::{PlayForecast, Requirements};
    let def = |name| crate::definition(id(name).unwrap()).unwrap();
    for mut b in [fixture(), informer(), paparazzi()] {
        let view = b.game.observe(Corp, &[]).unwrap();
        for counters in 0..=2 {
            let forecast = PlayForecast::after_tags(&view.runner, counters.into());
            b.game.runner.tags = counters;
            for name in [
                "scorched_earth",
                "boom",
                "end_of_the_line",
                "eye_for_an_eye",
            ] {
                let card = def(name);
                let actual = b
                    .game
                    .unmet_requirement(card)
                    .map_or(Requirements::Met, Requirements::Blocked);
                assert_eq!(forecast.requirements(card), actual, "{name} {counters}");
            }
            // The cost waiver bypasses spending a tag, never the printed condition.
            let op = def("observe_and_destroy");
            b.game.runner.credits = 5;
            let forecast = forecast.requirements(op);
            assert!(b.game.play_restriction(op, true).is_none());
            if counters == 0 {
                assert_eq!(
                    forecast,
                    Requirements::Blocked(crate::cards::Condition::RemovableTag)
                );
                assert!(!forecast.met_or_offered(true));
            } else {
                assert_eq!(forecast, Requirements::Unknown);
                assert!(!forecast.met_or_offered(false));
                assert!(forecast.met_or_offered(true));
            }
            b.game.runner.credits = 6;
            assert!(b.game.play_restriction(op, true).is_some());
        }
    }
}

#[test]
fn play_forecast_rechecks_success_responses_at_the_projected_threat() {
    use crate::play::PlayForecast;
    let mut b = fixture();
    let d = crate::definition(id("measured_response").unwrap()).unwrap();
    b.game.last_runner.successful.ensure_total(1);
    for points in [3, 4, 5] {
        b.game.runner.points = points;
        assert_eq!(
            PlayForecast::success_response(d, points.into()),
            points >= 4
        );
        assert_eq!(b.game.unmet_requirement(d).is_none(), points >= 4);
    }
    b.game.last_runner.successful.clear();
    assert!(b.game.unmet_requirement(d).is_some());
}

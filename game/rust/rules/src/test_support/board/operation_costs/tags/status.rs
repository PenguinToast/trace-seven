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

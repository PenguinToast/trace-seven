//! tests/ai/installHorizon.test.ts
use super::*;
use crate::{List, tests::pilot::Pilot};
use serde_json::json;
use trace7_rules::{Phase, id};

fn position(
    hand: &[&str],
    stack: &[&str],
    credits: i16,
    rig: &str,
    guards: &[&str],
    central: &str,
) -> Pilot {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":1,
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"gabriel_santiago_consummate_professional","credits":credits,"deck":stack,"hand":hand},
        "servers":[{"id":"remote1","ice":guards},{"id":"hq","ice":[central]},{"id":"rd","ice":[central]}],
        "rig":[rig]
    }));
    p.game.turn = 1;
    p.game.serial = 2;
    p.game.goal = 6;
    p.game.phase = Phase::Action;
    p.opponent = List::from([
        (id("ice_wall").unwrap(), 1),
        (id(central).unwrap(), 2),
        (id("project_atlas").unwrap(), 3),
    ]);
    if guards.len() == 2 {
        p.opponent.insert(id("enigma").unwrap(), 1);
    }
    p
}

#[test]
fn a_virus_installed_now_grows_in_time_but_a_draw_cannot_cover_next_turn() {
    for guards in [&["ice_wall", "enigma"][..], &["ice_wall"][..]] {
        for held in [true, false] {
            let mut hand = vec!["surfer"; 3];
            let mut stack = vec!["surfer"];
            if held {
                hand.push("parasite")
            } else {
                stack.push("parasite")
            }
            let mut p = position(&hand, &stack, 10, "gordian_blade", guards, "architect");
            p.own = List::from([
                (id("surfer").unwrap(), 4),
                (id("parasite").unwrap(), 1),
                (id("gordian_blade").unwrap(), 1),
            ]);
            let wall = p.game.uid(p.game.server("remote1").unwrap().ice[0].uid);
            let v = p.observe();
            let seat = Seat::new(&v, &p.memory, p.context());
            let plan = seat.bound_install();
            if !held {
                assert!(plan.is_none_or(|p| p.turn != 1));
                continue;
            }
            let plan = plan.expect("funded next-turn route");
            assert_eq!(p.pick().id, Some(id("parasite").unwrap()));
            assert_eq!(plan.choice, Parameter::Ice(wall));
            assert_eq!(plan.turn, 1);
            // Full reach requires every installed layer to be known and payable.
            assert_eq!(plan.server, "remote1");
            assert_eq!(
                v.servers
                    .iter()
                    .find(|s| s.id == plan.server)
                    .unwrap()
                    .ice
                    .len(),
                guards.len()
            );
        }
    }
}

#[test]
fn pay_for_the_exact_strength_after_the_temporary_install_bonus_expires() {
    let p = position(
        &["atman", "surfer", "surfer", "surfer"],
        &["sure_gamble"],
        7,
        "llds_processor",
        &["ice_wall"],
        "enigma",
    );
    let v = p.observe();
    let plan = Seat::new(&v, &p.memory, p.context())
        .bound_install()
        .expect("next-turn coverage");
    assert_eq!(p.pick().id, Some(id("atman").unwrap()));
    assert_eq!(plan.turn, 1);
    assert_eq!(plan.choice, Parameter::Power(1));
}

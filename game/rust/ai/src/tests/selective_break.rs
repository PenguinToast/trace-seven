use super::*;
use trace7_rules::{
    Action, Game,
    Side::Runner,
    puzzle::Position,
    run::{self, Choice},
};

fn encounter(ice: &str, tool: &str, root: &str, archived: bool) -> (Game, Action) {
    let position: Position = serde_json::from_value(serde_json::json!({
        "id":"combined-break", "side":"runner", "clicks": 3,
        "solutionPool":8, "solutionVersion":10,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle", "credits":6,
                "hand":["offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker", "credits":10,
                  "hand":["sure_gamble"],"deck":["creative_commission"]},
        "rig":[tool],
        "servers":[{"id":"hq", "ice":[ice,"interrupt_0"], "root":[{"id":root,"rezzed":true}]}]
    }))
    .unwrap();
    let mut g = if archived {
        position.open_recording()
    } else {
        position.open()
    }
    .unwrap();
    run::configure(&mut g, [true; 2]);
    for _ in 0..40 {
        let menu = g.actions();
        if menu.contains(&Action::Run("hq".into())) {
            g.apply(Action::Run("hq".into())).unwrap();
            continue;
        }
        if let Some(pump) = menu
            .iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
            && g.observe(g.side, &menu)
                .unwrap()
                .run
                .as_ref()
                .and_then(|r| r.ice.as_ref()?.id)
                .is_some_and(|print| print.name() == ice)
        {
            return (g, pump.clone());
        }
        assert!(menu.contains(&Action::Continue), "run stalled at {ice}");
        g.apply(Action::Continue).unwrap();
    }
    panic!("could not reach {ice}");
}

fn hard() -> Context<'static> {
    Context {
        level: ARCHITECT,
        ..Default::default()
    }
}

#[test]
fn each_fixed_combined_activation_pays_the_live_surcharge() {
    let (g, _) = encounter("kamali_1_0", "mkultra", "shackleton_grid", false);
    let view = g.observe(Runner, &g.actions()).unwrap();
    let memory = Memory::default();
    let seat = Seat::new(&view, &memory, hard());
    let ice = view.run.as_ref().unwrap().ice.as_ref().unwrap();
    assert_eq!(seat.breaker_price(&view.rig[0], ice), Some(10));
}

#[test]
fn variable_break_surcharge_changes_the_estimate_without_inflating_strength() {
    for archived in [false, true] {
        let (mut g, pump) = encounter("eli_1_0", "paperclip", "midway_station_grid", archived);
        g.apply(pump).unwrap();
        let view = g.observe(Runner, &g.actions()).unwrap();
        let memory = Memory::default();
        let seat = Seat::new(&view, &memory, hard());
        let ice = view.run.as_ref().unwrap().ice.as_ref().unwrap();
        assert_eq!(seat.breaker_price(&view.rig[0], ice), Some(6));
        let choice = decide(&view, &memory, hard()).unwrap();
        assert_eq!(view.offers[choice.index].amount, Some(3));
    }
}

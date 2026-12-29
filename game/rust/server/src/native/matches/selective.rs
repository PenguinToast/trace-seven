//! Shared selective break fixtures. Reach the encounter through legal actions
//! so the run, its payments and all target handles survive a real checkpoint.
use serde_json::{Value, json};
use trace7_live::manual::priority::PaidWindow;
use trace7_live::manual::{Action, Binding, ManualMatch, Side::Runner, view};

pub(super) fn encounter(ice: &str, rig: Value, credits: i16) -> ManualMatch {
    position(ice, rig, credits, false, false)
}

pub(super) fn position(
    ice: &str,
    rig: Value,
    credits: i16,
    overclock: bool,
    taxes: bool,
) -> ManualMatch {
    let mut hq = json!({"id":"hq","ice":[ice],"root":[]});
    if overclock {
        hq["root"] = json!([{"id":"shackleton_grid","rezzed":true}]);
    }
    if taxes {
        hq["ice"] = json!([ice, "interrupt_0"]);
        hq["root"] = json!([{"id":"midway_station_grid","rezzed":true}]);
    }
    let setup = puzzle(hq, rig, credits, overclock);
    let mut game = ManualMatch::from_puzzle(&setup).unwrap();
    if overclock {
        game.set_manual_funding([false, true]);
    }
    approach(game, ice, overclock)
}

pub(super) fn midway(ice: &str, rig: Value, credits: i16, archived: bool) -> ManualMatch {
    midway_at(ice, rig, credits, archived.then_some(8))
}

pub(super) fn midway_at(ice: &str, rig: Value, credits: i16, recorded: Option<u8>) -> ManualMatch {
    let hq = json!({"id":"hq","ice":[ice],"root":[{"id":"midway_station_grid","rezzed":true}]});
    let mut setup = puzzle(hq, rig, credits, false);
    let mut game = if let Some(pool) = recorded {
        setup["solutionPool"] = pool.into();
        setup["solutionVersion"] = 10.into();
        ManualMatch::from_recorded_puzzle(&setup)
    } else {
        ManualMatch::from_puzzle(&setup)
    }
    .unwrap();
    game.set_manual_funding([false, true]);
    approach(game, ice, false)
}

fn puzzle(hq: Value, rig: Value, credits: i16, overclock: bool) -> Value {
    let event = if overclock {
        "overclock"
    } else {
        "sure_gamble"
    };
    json!({
        "id":"quoted", "side":"runner", "clicks":3,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":6,
                "hand":["offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,
                  "hand":[event],"deck":["creative_commission"]},
        "rig":rig, "servers":[hq]
    })
}

fn approach(mut game: ManualMatch, ice: &str, overclock: bool) -> ManualMatch {
    for _ in 0..40 {
        let g = game.trusted_game();
        let actor = g.side;
        let menu = game.menu(actor);
        if actor == Runner
            && g.paid_window() == Some(PaidWindow::EncounterIce)
            && g.run
                .as_ref()
                .and_then(|r| r.ice)
                .and_then(|uid| g.piece(uid))
                .is_some_and(|p| p.id.name() == ice)
        {
            return game;
        }
        let index = menu
            .iter()
            .position(|a| {
                if overclock {
                    matches!(a, Action::Play { .. })
                        || (matches!(a, Action::Runner(_))
                            && view::action(g, a)["labelMessage"]["key"] == "HQ")
                } else {
                    matches!(a,Action::Run(id) if id=="hq")
                }
            })
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("reaching {ice} from {menu:?}"));
        game.apply(actor, game.revision(), index).unwrap();
    }
    panic!("could not reach {ice}")
}

pub(super) fn binding(game: &ManualMatch) -> Binding<'static> {
    Binding {
        key: &[9; 32],
        id: "quoted",
        seed: "puzzle/quoted",
        formats: ["puzzle"; 2],
        step: game.revision() as u32,
    }
}

pub(super) fn restore(game: &ManualMatch) -> ManualMatch {
    let at = binding(game);
    let (_, frame) = at.save_step(game, &(), None).unwrap();
    at.resume_step::<()>(&frame).unwrap().0
}

pub(super) fn rows(game: &mut ManualMatch, index: usize, subs: &[usize]) {
    let g = game.trusted_game();
    let r = g.run.as_ref().unwrap();
    let ice = g.uid(r.ice.unwrap());
    let handles = subs
        .iter()
        .map(|&i| g.row_handle(r.row_id(i).unwrap()))
        .collect::<Vec<_>>();
    game.apply_break(Runner, game.revision(), index, &ice, &handles)
        .unwrap();
}

pub(super) fn offered(game: &ManualMatch, accept: impl Fn(&Value) -> bool) -> usize {
    let g = game.trusted_game();
    let menu = game.menu(g.side);
    menu.iter()
        .position(|a| accept(&view::action(g, a)))
        .unwrap_or_else(|| panic!("missing choice in {menu:?}"))
}

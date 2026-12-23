//! Encounter scenarios from tests/matches/iceFixture.ts. Start from an
//! explicit Pressure Test deal so edits to the puzzle cannot change the tests.
use super::Board;
use crate::{
    Piece, Side, id,
    run::{self, Window},
};
use Side::{Corp, Runner};
use serde_json::{Value, json};

mod costs;
mod restrictions;
mod subroutines;

pub(super) fn position(ice: Value, config: Value, active: Side) -> Value {
    let server = config["server"].as_str().unwrap_or("hq");
    let mut row = config["inner"].as_array().cloned().unwrap_or_default();
    row.push(ice);
    let mut servers = vec![json!({"id":server,"ice":row})];
    if !config["root"].is_null() {
        servers[0]["root"] = config["root"].clone();
    }
    if let Some(other) = config["neighbors"].as_array() {
        servers.extend_from_slice(other);
    }
    let mut pos = json!({
        "id":"pressure-test","side":"runner","active":active,"target":{"kind":"points"},
        "turns":2,"clicks":if active==Corp {3} else {4},
        "rig":["corroder","crypsis","aurora","desperado","akamatsu_mem_chip","daily_casts","daily_casts"],
        "servers":servers,
        "corp":{
            "identity":"weyland_consortium_building_a_better_world","credits":16,
            "hand":["ice_wall","pad_campaign","hedge_fund","project_atlas"],
            "deck":["hedge_fund","ballista","hedge_fund","palisade","offworld_office","palisade","pharos","orbital_superiority"],
            "discard":["wall_of_static","adonis_campaign"]
        },
        "runner":{
            "identity":"noise_hacker_extraordinaire","credits":16,
            "hand":["sure_gamble","diesel","corroder","akamatsu_mem_chip","daily_casts"],
            "deck":["diesel","sure_gamble","corroder","daily_casts","aurora","diesel","sure_gamble"],
            "discard":["crypsis","aurora"]
        }
    });
    for side in ["corp", "runner"] {
        if let Some(replace) = config[side].as_object() {
            pos[side].as_object_mut().unwrap().extend(replace.clone());
        }
    }
    if config["rig"].is_array() {
        pos["rig"] = config["rig"].clone();
    }
    pos
}

pub(super) fn attack(ice: Value, config: Value) -> Board {
    let hold = ice["rezzed"] == false;
    start_run(ice, config, hold)
}

fn start_run(mut ice: Value, config: Value, hold: bool) -> Board {
    // The puzzle loader cannot place hosted programs. Issue each copy as
    // part of the normal rig, then attach it to the outer ice before play.
    let guests = ice.as_object_mut().and_then(|o| o.remove("hosted"));
    let server = config["server"].as_str().unwrap_or("hq").to_owned();
    let pool = config["replayPool"].as_u64();
    let mut p = position(ice, config, Runner);
    let rig = p["rig"].as_array_mut().unwrap();
    let unhosted = rig.len();
    if let Some(Value::Array(guests)) = guests {
        rig.extend(guests);
    }
    let mut b = if let Some(pool) = pool {
        p["solutionPool"] = json!(pool);
        p["solutionVersion"] = json!(10);
        let game = serde_json::from_value::<crate::puzzle::Position>(p)
            .unwrap()
            .open_recording()
            .unwrap();
        Board::start(game, "puzzle/pressure-test".into())
    } else {
        Board::open(p)
    };
    let host = b.game.server(&server).unwrap().ice.last().unwrap().uid;
    for guest in &mut b.game.rig[unhosted..] {
        guest.host = Some(host);
    }
    b.until_action();
    if hold {
        b.hold(Corp, "approach-ice");
    }
    b.run(&server);
    b
}

pub(super) fn rez(print: &str, config: Value) -> Board {
    let mut b = attack(json!({"id":print,"rezzed":false}), config);
    activate(&mut b, print, "rez");
    b
}

#[track_caller]
fn activate(b: &mut Board, print: &str, kind: &str) {
    for _ in 0..8 {
        if b.game.side == Corp {
            break;
        }
        b.kind("continue");
    }
    b.choose(|a| a["id"] == print && a["kind"] == kind);
}

fn finished(b: &Board) -> bool {
    b.game
        .run
        .as_ref()
        .is_none_or(|r| r.phase == Window::Movement)
}

pub(super) fn proceed(b: &mut Board) {
    for _ in 0..32 {
        if finished(b) || !b.offers().iter().any(|a| a["kind"] == "continue") {
            return;
        }
        b.kind("continue");
    }
    panic!("encounter never reached a decision");
}

/// Some choices have no public mode value. Match a typed legal action in
/// this exact menu and submit the corresponding seat option on both paths.
#[track_caller]
pub(super) fn pick_action(b: &mut Board, test: impl Fn(&crate::Action) -> bool) {
    proceed(b);
    let menu = b.game.actions();
    let index = menu
        .iter()
        .position(test)
        .unwrap_or_else(|| panic!("missing choice among {menu:?}"));
    b.choose_index(index, None);
}

#[track_caller]
pub(super) fn choose(b: &mut Board, name: &str) {
    proceed(b);
    let amount = match name {
        "#zero" => Some(0),
        _ => name.trim_start_matches('#').parse::<i64>().ok(),
    };
    let offers = b.offers();
    let index = offers
        .iter()
        .position(|a| {
            let n = a["mode"]
                .as_i64()
                .or_else(|| a["bid"].as_i64())
                .or_else(|| a["amountOffer"]["value"].as_i64());
            a["mode"] == name
                || a["id"] == name
                || a["server"] == name
                || (name == "yes" && a["answer"] == true)
                || (name == "no" && a["answer"] == false)
                || (name == "#positive" && n.is_some_and(|v| v > 0))
                || (amount.is_some() && n == amount)
        })
        .unwrap_or_else(|| panic!("missing {name} among {offers:?}"));
    b.choose_index(index, None);
}

pub(super) fn resolve(b: &mut Board) {
    for _ in 0..32 {
        proceed(b);
        if finished(b) {
            return;
        }
        b.choose_index(0, None);
    }
    panic!("encounter did not finish");
}

#[track_caller]
pub(super) fn break_row(b: &mut Board, print: &str, n: usize) {
    for _ in 0..8 {
        if b.game.run.as_ref().unwrap().phase == Window::EncounterIce {
            break;
        }
        b.kind("continue");
    }
    let menu = b.offers();
    let index = menu
        .iter()
        .position(|a| a["id"] == print && !a["breakQuote"].is_null())
        .unwrap_or_else(|| panic!("no break for {print} among {menu:?}"));
    b.choose_index(index, Some(&[n]));
}

fn hq(b: &Board) -> &[Piece] {
    &b.game.server("hq").unwrap().ice
}

fn strength(b: &Board, i: usize) -> i16 {
    run::strength(&b.game, hq(b)[i].uid).unwrap()
}

fn pile(p: &[Piece]) -> Vec<&'static str> {
    p.iter().map(|p| p.id.name()).collect()
}

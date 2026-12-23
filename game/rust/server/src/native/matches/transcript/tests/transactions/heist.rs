//! Direct public effects of Heist cards across live, resumed and observer frames.
use super::*;
use trace7_heist::{
    Attempt, Job, Outcome, Route,
    System::{self, *},
    loadout::{Loadout, Runner as Pilot},
    opponent::Opponent,
};
use trace7_rules::{heist::Raid, id};

fn table(runner: &[System], corp: &[System], servers: Value, deck: &[&str], credits: i16) -> Table {
    scenario(runner, corp, servers, deck, credits, |_| {})
}
pub(super) fn scenario(
    runner: &[System],
    corp: &[System],
    mut servers: Value,
    deck: &[&str],
    credits: i16,
    edit: impl FnOnce(&mut Value),
) -> Table {
    let signature = id("docklands_pass").unwrap();
    let mut route = Route::deal(1, None, signature, None, Job::Warehouse).unwrap();
    route.job = Job::Hq;
    route.stage = 4;
    for site in &mut route.sites {
        site.result = Some(Outcome::Off);
    }
    for (site, (system, status)) in route.sites.iter_mut().zip(
        runner
            .iter()
            .map(|&s| (s, Outcome::Stolen))
            .chain(corp.iter().map(|&s| (s, Outcome::Lost))),
    ) {
        site.system = system;
        site.result = Some(status);
    }
    if !corp.is_empty() {
        let root: Vec<_> = corp
            .iter()
            .map(|k| json!({"id":format!("heist_upgrade_{}",k.key()),"rezzed":true}))
            .collect();
        let existing = servers.as_array_mut().unwrap();
        existing.push(json!({"id":format!("remote{}",1+existing.iter().filter(|x|x["id"].as_str().is_some_and(|s|s.starts_with("remote"))).count()),"root":root}));
    }
    let rig: Vec<_> = runner
        .iter()
        .map(|s| format!("heist_hardware_{}", s.key()))
        .collect();
    let mut setup = json!({
        "id":"quoted","target":{"kind":"points"},"turns":3,"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":7,"hand":["palisade"],"deck":deck},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,
            "hand":["sure_gamble","diesel","sure_gamble"],"deck":["sure_gamble","sure_gamble"]},
        "servers":servers,"rig":rig
    });
    edit(&mut setup);
    let t = Table::position(setup);
    let mut game = t.game.trusted_game().clone();
    let kit = Loadout {
        runner: Pilot::Criminal,
        signature,
        loot: vec![],
        kit_count: Some(1),
        guests: vec![],
        suppliers: vec![],
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    };
    let h = Attempt::new(route, kit, Opponent::choose("systems", None, &[]), 2).unwrap();
    game.heist = Some(Raid::new(h, None));
    game.begin_raid().unwrap();
    Table::new(ManualMatch::opened(game))
}

fn run(t: &mut Table, lane: &str) {
    t.step(Action::Run(lane.into()));
    for _ in 0..64 {
        let g = t.game.trusted_game();
        if g.run.is_none() {
            return;
        }
        let menu = t.game.menu(g.side);
        let next = [
            Action::Encounter(RunChoice::Steal),
            Action::Continue,
            Action::Encounter(RunChoice::Leave),
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .unwrap_or_else(|| menu[0].clone());
        t.apply(next);
    }
    panic!("unsettled run")
}

fn awards(t: &Table, want: &[(&str, &str, i16)]) {
    for seat in ["corp", "runner", "public", "omni"] {
        let mut found = vec![];
        for frame in &t.frames {
            let v = frame.view(seat);
            for row in v["resources"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["activation"] == "system")
            {
                let owner = ledger::owner(&v, row);
                assert_eq!(owner["type"], "system");
                let source = &owner["cause"]["id"];
                let print = id(source.as_str().unwrap()).unwrap();
                assert_eq!(row["source"], print.card().title);
                found.push(json!([source, row["kind"], row["amount"]]));
            }
        }
        assert_eq!(json!(found), json!(want), "{seat}");
    }
}

#[test]
fn live_system_awards_keep_each_owner_and_amount_across_successive_runs() {
    let mut t = table(
        &[Crosslink],
        &[Afterimage],
        json!([{"id":"hq","ice":[{"id":"palisade","rezzed":true}]}]),
        &["palisade"],
        5,
    );
    for lane in ["hq", "archives", "archives"] {
        run(&mut t, lane);
    }
    awards(
        &t,
        &[
            ("heist_upgrade_afterimage", "credits", 3),
            ("heist_hardware_crosslink", "credits", 1),
        ],
    );
}

#[test]
fn express_pays_once_at_the_second_distinct_breach() {
    let mut t = table(&[Express], &[], json!([]), &["regolith_mining_license"], 2);
    for lane in ["hq", "hq", "rd", "archives"] {
        run(&mut t, lane);
    }
    awards(&t, &[("heist_hardware_express", "credits", 2)]);
}

#[test]
fn protected_remote_and_low_pool_grants_are_expiring_run_credits_with_physical_sources() {
    for (ice, amount) in [(1, 1), (3, 2)] {
        let mut t = table(
            &[Perimeter, Salvage],
            &[],
            json!([{"id":"remote1","root":["regolith_mining_license"],"ice":vec!["palisade";ice]}]),
            &["palisade"],
            0,
        );
        run(&mut t, "remote1");
        awards(&t, &[("heist_hardware_perimeter", "runCredits", amount)]);
        assert_eq!(t.game.trusted_game().runner.credits, 0);
    }
    let mut t = table(&[Capacitor], &[], json!([]), &["palisade"], 2);
    run(&mut t, "hq");
    awards(&t, &[("heist_hardware_capacitor", "runCredits", 3)]);
    assert_eq!(t.game.trusted_game().runner.credits, 2);
}

#[test]
fn reserve_cell_records_the_one_credit_ice_discount_at_rez() {
    let mut t = table(
        &[],
        &[Capacitor],
        json!([{"id":"hq","ice":[{"id":"palisade","rezzed":false}]}]),
        &["palisade"],
        3,
    );
    t.step(Action::Run("hq".into()));
    t.choose(|a| matches!(a, Action::Rez { cost: 2, .. }));
    for seat in ["corp", "runner", "public", "omni"] {
        let v = t.frames.last().unwrap().view(seat);
        let receipt = v["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["kind"] == "price")
            .unwrap();
        assert_eq!(receipt["base"], 3);
        assert_eq!(receipt["paid"], 2);
        assert_eq!(
            receipt["parts"],
            json!([{"label":view::printed_title(id("heist_upgrade_capacitor").unwrap()),"amount":-1}])
        );
    }
}

#[test]
fn scrap_yard_receipt_counts_each_occupied_remote_only_once() {
    let mut t = table(
        &[],
        &[Salvage],
        json!([{"id":"remote1","root":["nico_campaign","manegarm_skunkworks"]},{"id":"remote2","ice":["palisade"]}]),
        &["palisade", "palisade"],
        5,
    );
    for _ in 0..4 {
        t.step(Action::Credit);
    }
    t.step(Action::EndTurn);
    for _ in 0..12 {
        if t.game.trusted_game().active == Corp {
            break;
        }
        t.apply(Action::Continue);
    }
    awards(&t, &[("heist_upgrade_salvage", "credits", 2)]);
}

#[test]
fn first_steal_damage_is_attributed_to_the_live_backup_upgrade() {
    let mut t = table(
        &[],
        &[Backup],
        json!([]),
        &["offworld_office", "palisade"],
        5,
    );
    run(&mut t, "rd");
    assert_eq!(t.game.trusted_game().runner.discard.len(), 1);
    for seat in ["corp", "runner", "public", "omni"] {
        let hit = t
            .frames
            .iter()
            .map(|f| f.view(seat))
            .flat_map(|v| v["events"].as_array().cloned().unwrap_or_default())
            .find(|r| r["kind"] == "damage")
            .unwrap();
        assert_eq!(hit["cause"]["id"], "heist_upgrade_backup", "{hit}");
    }
}

fn rows(t: &Table, seat: &str, key: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|f| f.view(seat)[key].as_array().cloned().unwrap_or_default())
        .collect()
}

#[test]
fn preventing_the_entire_hit_after_restore_still_identifies_the_backup_copy() {
    let mut t = scenario(
        &[],
        &[Backup, Workbench],
        json!([]),
        &["offworld_office", "palisade"],
        5,
        |p| {
            p["rig"] = json!([{"id":"airbladex_jsrf_ed","counters":{"power":3}}]);
        },
    );
    t.step(Action::Run("rd".into()));
    t.step(Action::Encounter(RunChoice::Steal));
    t.step(Action::Prevent(1));
    assert!(t.game.trusted_game().runner.discard.is_empty());
    for seat in ["corp", "runner", "public", "omni"] {
        let v = t.frames.last().unwrap().view(seat);
        let copy = v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["root"].as_array().unwrap())
            .find(|r| r["id"] == "heist_upgrade_backup")
            .unwrap();
        let log = rows(&t, seat, "logMessages");
        let hit = log
            .iter()
            .find(|m| m["kind"] == "damage")
            .unwrap_or_else(|| panic!("{log:?}"));
        assert_eq!(hit["cause"]["id"], copy["id"], "{hit}");
        assert_eq!(hit["cause"]["uid"], copy["uid"]);
        assert_eq!(
            hit["message"]["args"]["0"]["args"]["damage"]["args"]["n"], 0,
            "{hit}"
        );
    }
}

#[test]
fn workbench_owns_the_draw_after_the_class_act_but_only_the_runner_sees_the_selection() {
    let mut t = scenario(
        &[Slipstream, Workbench],
        &[],
        json!([]),
        &["palisade"],
        id("makler").unwrap().card().cost.unwrap(),
        |p| {
            p["rig"]
                .as_array_mut()
                .unwrap()
                .push(json!("the_class_act"));
            p["runner"]["hand"] = json!(["makler"]);
            p["runner"]["deck"] = json!(["jailbreak", "sure_gamble", "sure_gamble"]);
        },
    );
    t.step(Action::Credit);
    t.choose(|a| matches!(a, Action::Install { .. }));
    let pending = t.frames.len() - 1;
    let top = t.game.trusted_game().runner.deck[0].uid;
    t.step(Action::Select(top));
    for seat in ["runner", "corp", "public", "omni"] {
        let v = t.frames[pending].view(seat);
        let p = v["rig"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "heist_hardware_workbench")
            .unwrap();
        let reward = v["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["activation"] == "system")
            .unwrap_or_else(|| panic!("{}", v["resources"]));
        let payment = ledger::owner(&v, reward);
        assert_eq!(reward["amount"], 2);
        assert_eq!(payment["cause"]["id"], p["id"]);
        assert_eq!(payment["cause"]["uid"], p["uid"]);
        let events = rows(&t, seat, "events");
        let draw = events.iter().rev().find(|d| d["kind"] == "draw").unwrap();
        assert_eq!(draw["count"], 1);
        assert_eq!(
            draw["cause"]["event"], payment["eventId"],
            "draw {draw}, payment {payment}"
        );
        let logs = rows(&t, seat, "logMessages");
        assert_eq!(logs.last().unwrap()["raw"], "runner draws 1 card");
        assert_eq!(
            logs.iter().any(|m| m.to_string().contains("Jailbreak")),
            matches!(seat, "runner" | "omni"),
            "{seat} {logs:?}"
        );
    }
}

#[test]
fn the_corp_upgrade_and_runner_program_keep_distinct_names_after_compaction() {
    use crate::native::matches::playback;
    let mut t = table(&[], &[Afterimage, Workbench], json!([]), &["palisade"], 5);
    for _ in 0..2 {
        run(&mut t, "archives");
    }
    let program = id("afterimage").unwrap();
    assert_eq!(program.card().side, Runner);
    let upgrade = id("heist_upgrade_afterimage").unwrap();
    assert_ne!(view::printed_title(program), view::printed_title(upgrade));
    for seat in ["corp", "runner", "public", "omni"] {
        let log = rows(&t, seat, "logMessages");
        let entry = log
            .iter()
            .find(|m| m["raw"] == "Echo Loop · Corp gains 3 credits")
            .unwrap_or_else(|| panic!("{log:?}"));
        assert_eq!(entry["side"], "corp");
        assert_eq!(entry["message"]["args"]["0"], view::printed_title(upgrade));
        assert_ne!(entry["message"]["args"]["0"], view::printed_title(program));
        let mut stream = playback::compact(
            json!({"corp":{},"runner":{},"side":seat,"log":[entry["raw"]],"logMessages":[entry]}),
        )
        .unwrap();
        playback::messages::expand(&mut stream).unwrap();
        assert_eq!(stream["logMessages"][0], *entry);
    }
}

fn contains(value: &Value, fragment: &Value) -> bool {
    value == fragment
        || match value {
            Value::Array(v) => v.iter().any(|v| contains(v, fragment)),
            Value::Object(v) => v.values().any(|v| contains(v, fragment)),
            _ => false,
        }
}

#[test]
fn eye_for_an_eye_names_the_same_upgrade_at_access_and_at_grip_payment() {
    let mut t = scenario(
        &[],
        &[Afterimage, Workbench],
        json!([]),
        &["palisade"],
        8,
        |p| {
            p["runner"]["hand"] = json!(["eye_for_an_eye", "sure_gamble"]);
            p["servers"][0]["id"] = "hq".into();
        },
    );
    t.choose(|a| matches!(a, Action::Play { .. }));
    let upgrade = id("heist_upgrade_afterimage").unwrap();
    let uid = t
        .game
        .trusted_game()
        .server("hq")
        .unwrap()
        .root
        .iter()
        .find(|p| p.id == upgrade)
        .unwrap()
        .uid;
    let mut prompts = 0;
    for _ in 0..32 {
        let g = t.game.trusted_game();
        let v = t.game.acting_view(g.side).unwrap();
        let prompt = &v["promptMessage"];
        if contains(prompt, &view::printed_title(upgrade)) {
            assert!(!contains(
                prompt,
                &view::printed_title(id("afterimage").unwrap())
            ));
            prompts += 1;
        }
        let menu = t.game.menu(g.side);
        if menu.contains(&Action::Credit) {
            break;
        }
        let a = menu
            .iter()
            .find(|a| matches!(a,Action::Encounter(RunChoice::Root(u))if *u==uid))
            .or_else(|| {
                menu.iter()
                    .find(|a| matches!(a, Action::Encounter(RunChoice::TrashWithGrip { .. })))
            })
            .or_else(|| {
                menu.iter()
                    .find(|a| matches!(a, Action::Continue | Action::Encounter(RunChoice::Leave)))
            })
            .unwrap_or(&menu[0])
            .clone();
        t.apply(a);
    }
    assert_eq!(prompts, 2);
    assert!(
        t.game
            .trusted_game()
            .corp
            .discard
            .iter()
            .any(|p| p.uid == uid)
    );
}

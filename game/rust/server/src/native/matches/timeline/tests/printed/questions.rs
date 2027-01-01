//! Public turn questions use the same rules and effects when answered early
//! or after both priority passes. Compare the private seats and observers
//! before consent as well as the settled state of each branch.
use super::*;
use crate::native::matches::perspective;

mod targets;

fn last_click(active: Side, mut layout: Value) -> Table {
    layout["clicks"] = 1.into();
    let mut t = Table::open(active, layout);
    assert_eq!(t.game.trusted_game().player(active).clicks, 1);
    t.meta.settings.insert("room".into(), "turn".into());
    t
}

fn stop(t: &mut Table, owner: Side, window: &str) {
    t.timing
        .update(owner, &format!("stop/{window}/always"))
        .unwrap();
    t.timing.configure(&mut t.game);
}

fn close(t: &mut Table) {
    t.act("credit");
    t.act("end-turn");
}

fn watch(t: &Table, role: &str) -> Value {
    perspective::project(&[Corp, Runner].map(|p| t.view(p)), role).unwrap()
}

fn same_hidden(t: &Table, passed: &Table, other: Side, print: &str) {
    assert_eq!(t.view(other), passed.view(other), "{print} other seat");
    for role in ["omni", "public"] {
        assert_eq!(watch(t, role), watch(passed, role), "{print} {role}");
    }
}

fn answer(t: &mut Table, value: &Value) {
    t.take(|a| a["kind"] == "choice" && (a["mode"] == *value || a["answer"] == *value));
}

fn compare(t: &mut Table, print: &str, value: Value) -> Table {
    let side = t.side();
    let other = if side == Corp { Runner } else { Corp };
    assert_eq!(
        t.view(side)["earlyChoice"]["id"],
        print,
        "{print} {:?}",
        t.menu()
    );
    let mut later = t.fork();
    later.act("continue");
    let selected =
        t.offer(|a| a["kind"] == "choice" && (a["mode"] == value || a["answer"] == value));
    t.apply(&selected);
    assert_eq!(t.view(side)["earlyChoice"]["state"], "queued", "{print}");
    let notice = t.view(side)["earlyChoice"].clone();
    assert!(notice["answer"]["key"].is_string(), "{print}");
    assert_ne!(notice["answer"]["key"], "Private decision", "{print}");
    if selected["mode"].is_string() {
        assert_eq!(notice["answer"], selected["labelMessage"], "{print}");
    }
    assert_eq!(t.side(), other);
    same_hidden(t, &later, other, print);
    let mut queued = t.fork();
    assert_eq!(queued.view(side)["earlyChoice"], notice, "{print}");
    queued.act("continue");
    later.act("continue");
    assert!(later.view(side).get("earlyChoice").is_none(), "{print}");
    later.resume();
    answer(&mut later, &value);
    let a = watch(&queued, "omni");
    let b = watch(&later, "omni");
    for field in ["corp", "runner", "rig", "servers", "choices"] {
        assert_eq!(a[field], b[field], "{print} {field}");
    }
    assert_eq!(queued.side(), later.side(), "{print}");
    let actor = queued.side();
    let actual = queued.view(actor);
    let expected = later.view(actor);
    for field in ["phase", "promptMessage", "actions"] {
        assert_eq!(actual[field], expected[field], "{print} {field}");
    }
    assert_eq!(queued.game.menu(actor), later.game.menu(actor), "{print}");
    queued
}

#[test]
fn public_start_answers_wait_for_a_pass_and_reopen_the_same_followups() {
    for print in [
        "csr_campaign",
        "reaper_function",
        "gaslight",
        "balanced_coverage",
        "federal_fundraising",
        "charlotte_cacador",
        "descent",
        "luana_campos",
        "idiosyncresis",
        "au_co_the_gold_standard_in_clones",
        "wall_to_wall",
    ] {
        let mut layout = json!({
            "runner":{"hand":["diesel","boomerang","sure_gamble","leech"]},
            "corp":{"deck":["hedge_fund","ice_wall","hedge_fund","palisade","offworld_office"]}
        });
        if print == "au_co_the_gold_standard_in_clones" {
            layout["corp"]["identity"] = print.into();
        } else {
            let advancements = if matches!(print, "idiosyncresis" | "charlotte_cacador") {
                2
            } else {
                0
            };
            layout["servers"] = json!([{"id":"remote1","root":[{"id":print,"rezzed":true,"counters":{"advancement":advancements}}]}]);
        }
        let mut t = last_click(Runner, layout);
        // Authored puzzle openings cannot seed identity counters or
        // bad publicity. These ordinary match positions already earned them.
        if matches!(print, "luana_campos" | "au_co_the_gold_standard_in_clones") {
            let mut g = t.game.trusted_game().clone();
            if print == "luana_campos" {
                g.bad_pub = 1;
            } else {
                g.corp.identity.power = 2;
            }
            t.game = ManualMatch::opened(g);
        }
        stop(&mut t, Runner, "start-window");
        close(&mut t);
        let value = match print {
            "wall_to_wall" => json!("gain"),
            "balanced_coverage" => json!("operation"),
            _ => json!(true),
        };
        let next = compare(&mut t, print, value);
        if print == "wall_to_wall" {
            assert_eq!(next.view(Corp)["effectChoices"]["step"], 2);
        }
    }
    for print in [
        "the_nihilist",
        "alarm_clock",
        "solidarity_badge",
        "amelia_earhart",
    ] {
        let mut card = json!({"id":print});
        if print == "the_nihilist" {
            card["counters"] = json!({"virus":2});
        }
        if matches!(print, "solidarity_badge" | "amelia_earhart") {
            card["counters"] = json!({"power":3});
        }
        let mut t = last_click(
            Corp,
            json!({"rig":[card],"runner":{"deck":["diesel","sure_gamble","leech"]}}),
        );
        stop(&mut t, Corp, "start-window");
        close(&mut t);
        compare(
            &mut t,
            print,
            if print == "solidarity_badge" {
                json!("draw")
            } else {
                json!(true)
            },
        );
    }
}

#[test]
fn runner_upkeep_and_agenda_dividends_wait_until_priority_closes() {
    for print in [
        "lat_ethical_freelancer",
        "jeitinho",
        "trickster_taka",
        "fencer_fueno",
        "mystic_maemi",
    ] {
        let mut layout = json!({
            "runner":{"hand":["diesel","sure_gamble","leech"]},
            "corp":{"hand":["hedge_fund","ice_wall","hedge_fund"]}
        });
        if print == "lat_ethical_freelancer" {
            layout["runner"]["identity"] = print.into();
        } else {
            layout["rig"] =
                json!([{"id":print,"counters":{"credit":if print=="jeitinho"{0}else{3}}}]);
        }
        let mut t = last_click(Runner, layout);
        if print == "jeitinho" {
            let mut g = t.game.trusted_game().clone();
            g.this_turn.successful = ["hq".into(), "rd".into(), "archives".into()].into();
            t.game = ManualMatch::opened(g);
        }
        stop(&mut t, Corp, "end-window");
        close(&mut t);
        compare(&mut t, print, json!(true));
    }
    for print in [
        "project_ingatan",
        "sericulture_expansion",
        "embedded_reporting",
        "off_the_books",
    ] {
        let mut t = last_click(
            Corp,
            json!({
                "corp":{"scored":[{"id":print,"counters":{"agenda":1}}],"discard":["palisade"]},
                "servers":[{"id":"rd","ice":["palisade"]}]
            }),
        );
        stop(&mut t, Runner, "end-window");
        close(&mut t);
        let next = compare(&mut t, print, json!(true));
        assert_eq!(next.game.trusted_game().corp.scored[0].agenda, 0);
    }
}

#[test]
fn a_secret_campus_is_not_disclosed_by_the_queued_or_committed_server() {
    let print = "melies_u_only_the_brightest";
    let mut t = last_click(Corp, json!({"corp":{"identity":print}}));
    stop(&mut t, Runner, "end-window");
    close(&mut t);
    let mut other = t.fork();
    let selected = compare(&mut t, print, json!("archives"));
    answer(&mut other, &json!("hq"));
    same_hidden(&t, &other, Runner, print);
    other.act("continue");
    assert_eq!(selected.view(Runner), other.view(Runner));
    assert_eq!(watch(&selected, "public"), watch(&other, "public"));
    assert_eq!(selected.view(Corp)["choices"][0]["server"], "archives");
}

#[test]
fn the_last_click_sabotage_question_needs_two_power_and_hands_over_the_corp_choice() {
    for power in [1, 2] {
        let mut t = last_click(
            Runner,
            json!({
                "rig":[{"id":"cacophony","counters":{"power":power}}],
                "corp":{"hand":["hedge_fund","palisade"],"deck":["ice_wall","hedge_fund","palisade","hedge_fund"]}
            }),
        );
        t.act("credit");
        if power == 1 {
            assert!(t.view(Runner).get("earlyChoice").is_none());
            t.act("end-turn");
            assert_eq!(
                t.game.trusted_game().active,
                Corp,
                "unavailable sabotage: {:?}",
                t.menu()
            );
        } else {
            assert_eq!(t.view(Runner)["earlyChoice"]["id"], "cacophony");
            answer(&mut t, &json!(true));
            assert_eq!(t.game.trusted_game().rig[0].power, 0);
            assert_eq!(t.game.trusted_game().active, Runner);
            assert_eq!(t.side(), Corp);
        }
    }
}

#[test]
fn automatic_trash_and_unavailable_payout_skip_useless_stops() {
    let mut t = last_click(
        Runner,
        json!({
            "rig":[{"id":"mystic_maemi","counters":{"credit":3}}],
            "servers":[{"id":"remote1","root":[{"id":"charlotte_cacador","rezzed":true}]}]
        }),
    );
    close(&mut t);
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.id.name() == "mystic_maemi")
    );
    assert_eq!(t.view(Corp)["phase"], "action");
}

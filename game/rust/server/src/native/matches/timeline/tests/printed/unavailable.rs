//! tests/engine/unavailableActions.test.ts. Confirm a private explanation
//! stays consistent with the signed options before and after recovery.
use super::*;
use crate::native::matches::{perspective, playback};
use trace7_live::manual::view;

#[track_caller]
fn disabled<'a>(v: &'a Value, slot: &str, kind: &str) -> &'a Value {
    let entries = &v["unavailable"][slot];
    let a = rows(entries)
        .iter()
        .find(|a| a["kind"] == kind || a["access"] == kind)
        .unwrap_or_else(|| {
            panic!(
                "missing {kind} for {slot} in {} during {}/{} with actions {}",
                v["unavailable"], v["phase"], v["window"], v["actions"]
            )
        });
    assert!(a.get("key").is_none());
    a
}
fn mentions(value: &Value, needle: &Value) -> bool {
    value == needle
        || value
            .as_object()
            .is_some_and(|map| map.values().any(|v| mentions(v, needle)))
}
fn name(id: &str) -> Value {
    view::printed_title(trace7_rules::id(id).unwrap())
}
const PRIORITY: &str = "Requires priority in a paid ability window.";

#[test]
fn printed_boost_and_break_keep_their_order_across_funding_and_closed_choices() {
    for (print, detail) in [("penrose", Some("barrier")), ("switchblade", None)] {
        for credits in [0, 1] {
            let mut t = Table::normal(
                Runner,
                json!({"runner":{"hand":["aircheck"]},
                    "rig":[print,{"id":"mantle","counters":{"credit":credits}},"penumbral_toolkit"]}),
            );
            let slot = t.rig_slot(0);
            let initial = player(&t, Runner);
            let entries = rows(&initial["unavailable"][&slot]);
            let boost = if credits == 0 {
                assert_eq!(entries[0]["reason"]["key"], "Requires a stealth credit.");
                assert_eq!(entries[0]["kind"], "pump");
                &entries[0]
            } else {
                rows(&initial["actions"])
                    .iter()
                    .find(|a| a["card"] == slot && a["dynamic"] == "pump")
                    .unwrap()
            };
            assert_eq!(boost["abilityOrder"], 0);
            let alternate = disabled(&initial, &slot, "break");
            assert_eq!(alternate["abilityOrder"], 1);
            assert_eq!(alternate["terms"]["detail"]["key"].as_str(), detail);

            t.take(|a| a["kind"] == "play" && a["id"] == "aircheck");
            t.resume();
            let pending = player(&t, Runner);
            let hints = rows(&pending["unavailable"][&slot]);
            for (i, kind) in ["pump", "break"].into_iter().enumerate() {
                assert_eq!(hints[i]["kind"], kind);
                assert_eq!(hints[i]["abilityOrder"], i);
                assert_eq!(hints[i]["reason"]["key"], PRIORITY);
            }
            if detail.is_some() {
                let basic = &hints[2];
                assert_eq!(basic["terms"]["detail"]["key"], "code gate");
                assert_eq!(basic["reason"]["key"], "Only while encountering ice.");
                assert!(basic.get("abilityOrder").is_none());
            }
        }
    }
}

#[test]
fn a_first_action_cost_is_private_to_each_origin_and_expires_before_a_new_credit_can_fund_it() {
    let deal = |credits| {
        Table::normal(
            Corp,
            json!({"corp":{"credits":credits,"hand":["petty_cash"],"discard":["petty_cash"]}}),
        )
    };
    let slots = |t: &Table| {
        let g = t.game.trusted_game();
        [g.handle(&g.corp.hand[0]), g.handle(&g.corp.discard[0])]
    };
    let live = deal(2);
    for mut t in [live.fork(), live] {
        let v = player(&t, Corp);
        for slot in slots(&t) {
            assert!(!rows(&v["actions"]).iter().any(|a| a["card"] == slot));
            let a = disabled(&v, &slot, "play");
            assert_eq!(rows(&v["unavailable"][&slot]).len(), 1);
            assert_eq!(
                a["reason"],
                json!({"key":"Requires {0}. You have {1} available.","args":{"0":{"key":"{0}₡","args":{"0":3}},"1":{"key":"{0}₡","args":{"0":2}}}})
            );
            let price = &a["terms"]["cost"];
            assert!(
                mentions(price, &json!({"key":"{0}₡","args":{"0":3}}))
                    || mentions(price, &json!({"key":"Pay {0}₡","args":{"0":3}})),
                "{a}"
            );
            assert!(player(&t, Runner)["unavailable"][&slot].is_null());
        }
        let pair = [Corp, Runner].map(|seat| board::view(&t.game, seat));
        for audience in ["public", "omni"] {
            assert!(
                perspective::project(&pair, audience)
                    .unwrap()
                    .get("unavailable")
                    .is_none()
            );
        }
        assert!(playback::compact(v).unwrap().get("unavailable").is_none());
        t.act("credit");
        let v = player(&t, Corp);
        assert_eq!(t.game.trusted_game().corp.credits, 3);
        for slot in slots(&t) {
            assert!(!rows(&v["actions"]).iter().any(|a| a["card"] == slot));
            let a = disabled(&v, &slot, "play");
            assert!(
                a["reason"]["key"]
                    .as_str()
                    .unwrap()
                    .contains("not finished an action"),
                "{a}"
            );
        }
    }
    let ready = deal(3);
    let v = player(&ready, Corp);
    for slot in slots(&ready) {
        assert!(rows(&v["actions"]).iter().any(|a| a["card"] == slot));
        assert!(v["unavailable"][&slot].is_null());
    }
}

#[test]
fn the_current_prohibition_explains_only_the_runners_own_blocked_play() {
    for active in [true, false] {
        let live = Table::normal(
            Runner,
            json!({
                "runner":{"credits":15,"hand":["employee_strike","sure_gamble"]},
                "servers":[{"id":"remote1","root":[{"id":"the_news_now_hour","rezzed":active}]}]
            }),
        );
        for t in [live.fork(), live] {
            let v = player(&t, Runner);
            let g = t.game.trusted_game();
            let slot = g.handle(&g.runner.hand[0]);
            let offered = |print| rows(&v["actions"]).iter().any(|a| a["id"] == print);
            assert!(offered("sure_gamble"));
            assert_eq!(offered("employee_strike"), !active);
            assert!(player(&t, Corp)["unavailable"][&slot].is_null());
            if active {
                let a = disabled(&v, &slot, "play");
                assert_eq!(a["reason"]["args"]["0"], name("the_news_now_hour"));
                assert_eq!(a["reason"]["args"]["1"]["key"], "Cannot play Currents.");
            } else {
                assert!(v["unavailable"][&slot].is_null());
            }
        }
    }
}

#[test]
fn a_repeat_event_shows_the_same_tax_below_and_at_the_signed_threshold() {
    for balance in [4, 6, 7] {
        let live = Table::normal(
            Runner,
            json!({
                "runner":{"credits":balance,"hand":["sure_gamble"],"discard":["sure_gamble"]},
                "servers":[{"id":"remote1","root":[{"id":"student_loans","rezzed":true}]}]
            }),
        );
        for mut t in [live.fork(), live] {
            let g = t.game.trusted_game();
            let slot = g.handle(&g.runner.hand[0]);
            let v = player(&t, Runner);
            assert!(player(&t, Corp)["unavailable"][&slot].is_null());
            if balance < 7 {
                assert!(!t.menu().iter().any(|a| a["card"] == slot));
                let row = disabled(&v, &slot, "play");
                let fee = json!({"key":"{0}₡","args":{"0":7}});
                assert!(mentions(&row["terms"]["cost"], &fee));
                assert_eq!(row["reason"]["args"]["0"], fee);
                assert_eq!(row["reason"]["args"]["1"]["args"]["0"], balance);
            } else {
                assert!(v["unavailable"][&slot].is_null());
                let play = t.offer(|a| a["kind"] == "play" && a["card"] == slot);
                assert_eq!(play["creditCost"], 7);
                t.apply(&play);
                t.stale(&play);
                t.resume();
                let runner = &t.game.trusted_game().runner;
                assert_eq!(runner.credits, 9);
                assert_eq!(runner.clicks, 3);
                assert_eq!(runner.discard.len(), 2);
            }
        }
    }
}

#[test]
fn a_discounted_host_means_selecting_a_destination_before_committing_an_install_price() {
    let t = Table::normal(
        Runner,
        json!({"rig":["hackerspace"],"runner":{"hand":["asmund_pudlat"],"credits":0}}),
    );
    let g = t.game.trusted_game();
    let slot = g.handle(&g.runner.hand[0]);
    let v = player(&t, Runner);
    let terms = &disabled(&v, &slot, "install")["terms"];
    assert_eq!(terms["detail"]["key"], "Choose where to install", "{terms}");
    assert_eq!(terms["cost"], json!({"key":"{0}[click]","args":{"0":1}}));
}

#[test]
fn a_score_lock_names_its_declaration_only_to_the_owner_of_the_target() {
    let mut t = Table::normal(
        Corp,
        json!({"servers":[
            {"id":"remote1","root":[{"id":"luminal_transubstantiation","counters":{"advancement":6}}]},
            {"id":"remote2","root":[{"id":"offworld_office","counters":{"advancement":4}}]}
        ]}),
    );
    let source = t.root_slot("remote1");
    let target = t.root_slot("remote2");
    t.take(|a| a["kind"] == "score" && a["card"] == source);
    for _ in 0..2 {
        let v = player(&t, Corp);
        assert!(
            !rows(&v["actions"])
                .iter()
                .any(|a| a["card"] == target && a["kind"] == "score")
        );
        let a = disabled(&v, &target, "score");
        assert!(
            mentions(&a["reason"], &name("luminal_transubstantiation")),
            "{a}"
        );
        let opponent = player(&t, Runner);
        assert!(opponent["unavailable"][&target].is_null());
        assert!(!opponent["choices"].to_string().contains(&target));
        t.resume();
    }
}

#[test]
fn the_approached_copy_waits_for_priority_and_the_other_copy_waits_for_approach() {
    let mut t = Table::normal(
        Runner,
        json!({"servers":[
            {"id":"hq","ice":[{"id":"ping","rezzed":false}]},
            {"id":"rd","ice":[{"id":"ping","rezzed":false}]}
        ]}),
    );
    let here = t.protecting("rd");
    let away = t.protecting("hq");
    t.approach("approach-ice");
    for mut t in [t.fork(), t] {
        let v = player(&t, Corp);
        assert_eq!(v["decision"], "runner");
        assert_eq!(disabled(&v, &here, "rez")["reason"]["key"], PRIORITY);
        assert_eq!(
            disabled(&v, &away, "rez")["reason"]["key"],
            "Only when the Runner approaches this ice."
        );
        assert!(
            rows(&v["prepare"]["actions"])
                .iter()
                .any(|a| a["card"] == here && a["kind"] == "rez"),
            "{}",
            v["prepare"]
        );
        t.act("continue");
        assert_eq!(t.side(), Corp);
        t.offer(|a| a["card"] == here && a["kind"] == "rez");
    }
}

#[test]
fn a_visible_suppression_explains_an_ability_without_naming_the_hidden_host_to_the_runner() {
    let t = Table::normal(
        Corp,
        json!({"servers":[{"id":"rd","ice":[{"id":"ezam","rezzed":false,"hosted":["hush"]}]}]}),
    );
    let ice = t.protecting("rd");
    let v = player(&t, Corp);
    let disabled = &v["unavailable"][&ice];
    let swap = rows(disabled)
        .iter()
        .find(|a| a["terms"]["effect"]["key"] == "Swap with another piece of ice")
        .unwrap_or_else(|| panic!("{disabled}"));
    assert!(mentions(&swap["reason"], &name("hush")), "{swap}");
    let other = player(&t, Runner);
    assert!(other["unavailable"][&ice].is_null());
    assert!(!other["servers"].to_string().contains("ezam"));
}

#[test]
fn an_extra_action_cannot_repeat_the_same_mode_on_the_same_copy() {
    let asset = json!({"id":"working_prototype","rezzed":true,"counters":{"power":6}});
    let mut t = Table::normal(
        Corp,
        json!({"corp":{"identity":"mirrormorph_endless_iteration"},"servers":[
            {"id":"remote1","root":[asset]},{"id":"remote2","root":[asset]}
        ]}),
    );
    let first = t.root_slot("remote1");
    let second = t.root_slot("remote2");
    let gain = t.offer(|a| a["card"] == first && a["abilityMode"] == "gain");
    t.apply(&gain);
    t.act("credit");
    t.act("draw");
    t.act("action");
    for _ in 0..2 {
        let mut v = player(&t, Corp);
        let modes = |slot: &str| {
            rows(&v["actions"])
                .iter()
                .filter(|a| a["card"] == slot)
                .map(|a| a["abilityMode"].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(modes(&first), [json!("return-resource")]);
        assert_eq!(modes(&second), [json!("gain"), json!("return-resource")]);
        let a = &v["unavailable"][&first][0];
        assert_eq!(a["abilityMode"], "gain", "{}", v["unavailable"]);
        assert_eq!(a["terms"], gain["terms"]);
        assert!(mentions(
            &a["reason"],
            &name("mirrormorph_endless_iteration")
        ));
        assert!(
            a["reason"]
                .to_string()
                .contains("Requires a different action this turn")
        );
        assert!(v["unavailable"][&second].is_null());
        v["unavailable"][&first][0]["terms"] = Value::Null;
        assert_eq!(
            player(&t, Corp)["unavailable"][&first][0]["terms"],
            gain["terms"]
        );
        t.resume();
    }
}
fn encounter(rig: Value, credits: i16, ice: &str) -> Table {
    let mut t = Table::normal(
        Runner,
        json!({"rig":rig,"runner":{"credits":credits},"servers":[{"id":"rd","ice":[ice]}]}),
    );
    t.approach("encounter-ice");
    t
}

#[track_caller]
fn highlight<'a>(v: &'a Value, slot: &str, field: &str, ice: &str) -> &'a Value {
    let disabled = &v["unavailable"][slot];
    let a = rows(disabled)
        .iter()
        .find(|a| a[field] == ice)
        .unwrap_or_else(|| panic!("no {field} for {slot} and {ice} in {disabled}"));
    assert!(a.get("key").is_none());
    a
}

#[test]
fn a_strength_shortfall_keeps_the_pump_and_clears_after_it_resolves() {
    // Palisade's strength bonus applies only while protecting a remote.
    let mut t = Table::normal(
        Runner,
        json!({"rig":["cleaver"],"runner":{"credits":10},"servers":[{"id":"remote1","root":["nico_campaign"],"ice":["palisade"]}]}),
    );
    t.stop(Runner, "encounter-ice");
    t.take(|a| a["kind"] == "run" && a["server"] == "remote1");
    t.pass_to(|t| t.side() == Runner && t.game.trusted_game().window() == Some("encounter-ice"));
    let tool = t.rig_slot(0);
    let v = player(&t, Runner);
    let a = disabled(&v, &tool, "break");
    assert!(a["reason"].to_string().contains("Requires strength"), "{a}");
    assert!(
        !t.menu()
            .iter()
            .any(|a| a["card"] == tool && a["breakCount"].is_number())
    );
    t.take(|a| a["card"] == tool && a["dynamic"] == "pump");
    t.offer(|a| a["card"] == tool && a["breakCount"].is_number());
    let v = player(&t, Runner);
    assert!(
        !rows(&v["unavailable"][&tool])
            .iter()
            .any(|a| a["kind"] == "break")
    );
}

#[test]
fn spending_the_last_virus_unlocks_the_matching_breaker_and_only_marks_the_exhausted_tool() {
    let mut t = encounter(
        json!(["rising_tide",{"id":"leech","counters":{"virus":1}},"unity"]),
        1,
        "palisade",
    );
    let [tide, leech, decoder] = [0, 1, 2].map(|i| t.rig_slot(i));
    let ice = t.protecting("rd");
    let v = player(&t, Runner);
    let a = highlight(&v, &tide, "encounterBreak", &ice);
    assert_eq!(
        a["reason"],
        json!({"key":"Requires strength {0}.","args":{"0":2}})
    );
    assert_eq!(a["terms"]["cost"], json!({"key":"{0}₡","args":{"0":1}}));
    assert!(
        !rows(&v["unavailable"][&decoder])
            .iter()
            .any(|a| a.get("encounterBreak").is_some())
    );
    t.offer(|a| a["card"] == tide && a["dynamic"] == "pump");
    assert!(
        !t.menu()
            .iter()
            .any(|a| a["card"] == tide && a["dynamic"] == "auto-pump-and-break")
    );
    t.take(|a| a["kind"] == "ability" && a["card"] == leech);
    t.resume();
    let v = player(&t, Runner);
    assert!(
        !rows(&v["unavailable"][&tide])
            .iter()
            .any(|a| a.get("encounterBreak").is_some())
    );
    t.offer(|a| a["card"] == tide && a["dynamic"] == "auto-pump-and-break" && a["creditCost"] == 1);
    assert!(!t.menu().iter().any(|a| a["card"] == leech));
    let spent = highlight(&v, &leech, "encounterAbility", &ice);
    assert!(
        spent["reason"].to_string().contains("virus counter"),
        "{spent}"
    );
    assert!(player(&t, Corp)["unavailable"][&leech].is_null());
    assert!(playback::compact(v).unwrap().get("unavailable").is_none());
}

#[test]
fn closed_priority_and_lasting_break_locks_never_highlight_nonpayable_interfaces() {
    use trace7_rules::{Source, run::BreakLock};
    let tools = json!(["atman", "wyrm", "corroder"]);
    let closed = Table::normal(Runner, json!({"rig":tools,"runner":{"credits":0}}));
    let outside = player(&closed, Runner);
    let mut t = encounter(tools, 0, "palisade");
    let ice = t.protecting("rd");
    let v = player(&t, Runner);
    let mut g = t.game.trusted_game().clone();
    let cause = Source::from(&g.server("rd").unwrap().ice[0]);
    for (i, p) in g.rig.iter().enumerate() {
        let slot = t.rig_slot(i);
        highlight(&v, &slot, "encounterBreak", &ice);
        assert!(
            !rows(&outside["unavailable"][closed.rig_slot(i)])
                .iter()
                .any(|a| a.get("encounterBreak").is_some())
        );
        g.run.as_mut().unwrap().break_locks.push(BreakLock {
            source: cause,
            target: Source::from(p),
        });
    }
    t.stop(Corp, "encounter-ice");
    t.act("continue");
    assert_eq!(t.side(), Corp);
    let waiting = player(&t, Runner);
    let menu = g.actions();
    let mut locked = view::view(&g, Runner, &menu);
    locked["unavailable"] = crate::native::matches::hints::explain(&locked, &g).unwrap();
    for i in 0..3 {
        let slot = t.rig_slot(i);
        for v in [&waiting, &locked] {
            assert!(
                !rows(&v["unavailable"][&slot])
                    .iter()
                    .any(|a| a.get("encounterBreak").is_some()),
                "{}",
                v["unavailable"][&slot]
            );
        }
    }
}

#[test]
fn mid_encounter_funding_unlocks_both_modes_without_highlighting_an_unrelated_subtype() {
    let mut t = encounter(
        json!([{"id":"coalescence","counters":{"power":1}},"banner","hyperbaric"]),
        0,
        "whitespace",
    );
    let [cash, banner, tool] = [0, 1, 2].map(|i| t.rig_slot(i));
    let ice = t.protecting("rd");
    let v = player(&t, Runner);
    for field in ["encounterAbility", "encounterBreak"] {
        highlight(&v, &tool, field, &ice);
    }
    assert!(
        !rows(&v["unavailable"][&banner])
            .iter()
            .any(|a| a.get("encounterAbility").is_some())
    );
    t.take(|a| a["kind"] == "ability" && a["card"] == cash);
    let v = player(&t, Runner);
    highlight(&v, &cash, "encounterAbility", &ice);
    t.offer(|a| a["card"] == tool && a["dynamic"] == "auto-pump-and-break");
    let pump = t.offer(|a| a["card"] == tool && a["dynamic"] == "pump");
    assert_eq!(pump["quickAbility"], json!({"repeat":true}));
}

#[test]
fn trashing_the_encountered_ice_closes_its_abilities_even_before_the_window_closes() {
    let mut t = encounter(json!(["cleaver", "arruaceiras_crew"]), 12, "ping");
    let [blade, crew] = [0, 1].map(|i| t.rig_slot(i));
    for mode in ["weaken", "trash"] {
        t.take(|a| a["card"] == crew && a["abilityMode"] == mode);
    }
    for _ in 0..2 {
        let v = player(&t, Runner);
        assert_eq!(v["window"], "encounter-ice");
        assert!(t.game.trusted_game().server("rd").unwrap().ice.is_empty());
        assert!(player(&t, Corp)["prepare"].is_null());
        assert!(
            !rows(&v["actions"])
                .iter()
                .any(|a| a["card"] == blade && a["breakCount"].is_number())
        );
        assert_eq!(
            disabled(&v, &blade, "break")["reason"]["key"],
            "Only while encountering ice."
        );
        t.resume();
    }
}

#[test]
fn alternate_access_keeps_the_same_grip_tax_as_the_unaffordable_discounted_basic_trash() {
    let mut t = Table::normal(
        Runner,
        json!({"rig":["demolisher","gourmand"],"runner":{"credits":0,"hand":["sure_gamble","diesel"]},"servers":[{"id":"rd","root":[{"id":"daniela_jorge_inacio","rezzed":true}]}]}),
    );
    let card = t.root_slot("rd");
    t.run("rd");
    if let Some(access) = t
        .menu()
        .iter()
        .find(|a| a["pickPurpose"] == "access" && a["card"] == card)
    {
        t.apply(access);
    }
    t.pass_to(|t| t.menu().iter().any(|a| a["access"] == "leave"));
    let v = player(&t, Runner);
    let offers = rows(&v["actions"]);
    assert_eq!(offers.len(), 2, "{offers:?}");
    assert_eq!(offers[0]["access"], "leave");
    assert_eq!(offers[1]["accessSource"], "gourmand");
    let cost = &disabled(&v, &card, "trash")["terms"]["cost"];
    assert!(
        mentions(cost, &json!({"key":"{0}₡","args":{"0":1}})),
        "{cost}"
    );
    for value in [cost, &offers[1]["labelMessage"]] {
        assert!(
            value.to_string().contains("return")
                && value.to_string().contains("random cards")
                && value.to_string().contains('2'),
            "{value}"
        );
    }
}
#[test]
fn the_combined_menu_keeps_paid_plays_open_after_an_opposing_response() {
    let mut t = Table::normal(
        Corp,
        json!({"rig":["no_free_lunch"],"servers":[
        {"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]},
        {"id":"remote2","root":["offworld_office"]}]}),
    );
    let spin = t.root_slot("remote1");
    let unfinished = t.root_slot("remote2");
    let a = player(&t, Runner)["responses"][0].clone();
    assert_eq!(a["card"], t.rig_slot(0));
    t.reply(Runner, &a["key"]).unwrap();
    for _ in 0..2 {
        let v = player(&t, Corp);
        assert_eq!(v["phase"], "action");
        assert!(v["window"].is_null());
        assert!(rows(&v["actions"]).iter().any(|a| a["card"] == spin));
        assert!(
            v["unavailable"][&spin].is_null(),
            "{}",
            v["unavailable"][&spin]
        );
        let a = disabled(&v, &unfinished, "score");
        assert!(
            a["reason"].to_string().contains("advancement counters"),
            "{a}"
        );
        t.resume();
    }
}

#[test]
fn preparation_keeps_both_modes_and_both_copies_while_the_opponent_has_priority() {
    let mut t = Table::at_corp_start(Corp, json!({"rig":["no_free_lunch","no_free_lunch"]}));
    let first = t.rig_slot(0);
    let other = t.rig_slot(1);
    let v = player(&t, Runner);
    let key = rows(&v["prepare"]["actions"])
        .iter()
        .find(|a| a["card"] == first && a["abilityMode"] == "gain")
        .unwrap_or_else(|| panic!("{}", v["prepare"]))["key"]
        .as_str()
        .unwrap();
    t.timing.prepare(&t.meta, &t.game, Runner, key).unwrap();
    for _ in 0..2 {
        let v = player(&t, Runner);
        let selected = rows(&v["prepare"]["actions"])
            .iter()
            .find(|a| a["key"] == v["prepared"])
            .unwrap();
        assert_eq!(selected["card"], first);
        for uid in [&first, &other] {
            let hints = rows(&v["unavailable"][uid]);
            let modes = hints
                .iter()
                .map(|a| {
                    (
                        a["abilityMode"].as_str().unwrap(),
                        a["reason"]["key"].as_str().unwrap(),
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(
                modes,
                [
                    ("gain", PRIORITY),
                    ("remove-tag", "The Runner must be tagged.")
                ]
            );
        }
        t.resume();
    }
}

#[test]
fn a_score_shortfall_takes_precedence_over_a_priority_shortfall() {
    let t = Table::at_corp_start(
        Runner,
        json!({"servers":[
            {"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]},
            {"id":"remote2","root":["offworld_office"]}
        ]}),
    );
    let v = player(&t, Corp);
    assert_eq!(v["decision"], "runner");
    assert_eq!(
        disabled(&v, &t.root_slot("remote1"), "score")["reason"]["key"],
        PRIORITY
    );
    assert!(
        disabled(&v, &t.root_slot("remote2"), "score")["reason"]
            .to_string()
            .contains("advancement")
    );
}

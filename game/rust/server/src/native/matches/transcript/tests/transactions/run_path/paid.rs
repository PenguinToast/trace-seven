use super::*;
use crate::native::matches::hints;
use trace7_live::manual::Game;
use trace7_rules::run::Window;

fn first_offer(g: &Game, when: impl Fn(&Value) -> bool) -> Option<(Action, Value)> {
    g.actions().into_iter().find_map(|a| {
        let row = view::action(g, &a);
        when(&row).then_some((a, row))
    })
}
pub(super) fn hint_list(g: &Game, uid: u32) -> Vec<Value> {
    let v = view::view(g, Runner, &g.actions());
    let unavailable = hints::explain(&v, g).unwrap_or(Value::Null);
    unavailable[&g.uid(uid)]
        .as_array()
        .cloned()
        .unwrap_or_default()
}
fn matching(g: &Game, id: &str, when: impl Fn(&Value) -> bool) -> (Action, Value) {
    first_offer(g, |v| v["id"] == id && when(v))
        .unwrap_or_else(|| panic!("missing {id} in {:?}", g.actions()))
}

pub(super) fn at_ice(server: &str, servers: Value, rig: Value) -> Game {
    let mut t = Table::position(position(servers, rig));
    t.step(Action::Run(server.into()));
    for _ in 0..16 {
        let g = t.game.trusted_game();
        if g.side == Runner && g.phase_name() == "encounter-ice" {
            return g.clone();
        }
        t.apply(Action::Continue);
    }
    panic!("missed encounter")
}

// paidInterfaces:71
#[test]
fn paid_ice_effects_can_end_the_run_under_a_subroutine_only_shield() {
    let mut t = Table::position(position(
        json!([{"id":"hq","ice":[{"id":"event_horizon","hosted":["chromatophores"]}]}]),
        json!(["banner"]),
    ));
    t.step(Action::Run("hq".into()));
    while t.game.trusted_game().window() != Some("encounter-ice") {
        t.step(Action::Continue);
    }
    let ice = t.game.trusted_game().run.as_ref().unwrap().ice.unwrap();
    let (ability, _) = matching(t.game.trusted_game(), "banner", |_| true);
    t.apply(ability);
    t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==ice));
    play(&mut t, |_, _| None);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 28);
    assert!(g.corp.discard.iter().any(|p| p.uid == ice));
    assert!(g.this_turn.successful.is_empty());
    assert!(t.lines("corp").iter().any(|s|s=="Runner spends 2 credits · Banner · Event Horizon’s subroutines can’t end the run this encounter"),"{:?}",t.lines("corp"));
}

// paidInterfaces:88
#[test]
fn direct_payment_covers_one_activation_even_when_selecting_fewer_subroutines() {
    for (name, title, rows, price) in [
        ("ansel_2_0", "Ansel 2.0", &[1][..], "2 clicks"),
        ("ansel_2_0", "Ansel 2.0", &[0, 1], "2 clicks"),
        ("n_pot", "N-Pot", &[1], "3 credits"),
    ] {
        let mut t = Table::new(encounter(name, json!([]), 20));
        let g = t.game.trusted_game();
        let (action, offer) = matching(g, name, |a| a.get("breakQuote").is_some());
        let r = g.run.as_ref().unwrap();
        let ice = offer["breakQuote"]["ice"].as_str().unwrap();
        let picked = rows
            .iter()
            .map(|&i| g.row_handle(r.row_id(i).unwrap()))
            .collect::<Vec<_>>();
        t.submit(action, binding(&t.game), Some((ice, &picked)));
        let count = if picked.len() == 1 {
            "1 subroutine"
        } else {
            "2 subroutines"
        };
        let expected = if name == "ansel_2_0" {
            assert_eq!(
                offer["terms"]["cost"],
                json!({"key":"Lose {0} clicks","args":{"0":2}})
            );
            format!("Runner loses {price} · Runner breaks {count} · {title}")
        } else {
            format!("Runner spends {price} and breaks {count} · {title}")
        };
        for seat in ALL {
            let actual = t
                .lines(seat)
                .into_iter()
                .filter(|line| {
                    line.contains("spends") || line.contains("breaks") || line.contains("loses")
                })
                .collect::<Vec<_>>();
            assert_eq!(actual, [expected.as_str()]);
        }
    }
}

// paidInterfaces:106
#[test]
fn a_stealth_pump_preserves_the_run_credit_for_the_barrier_mode_and_ignores_trash_funds() {
    let mut g = at_ice(
        "remote1",
        json!([{"id":"remote1","root":["nico_campaign"],"ice":["palisade"]}]),
        json!([
            {"id":"mantle","counters":{"credit":1}},
            {"id":"azimat","counters":{"credit":2}},
            "penrose"
        ]),
    );
    g.runner.credits = 0;
    let ice = g.run.as_ref().unwrap().ice.unwrap();
    let p = g.rig[2].uid;
    g.run.as_mut().unwrap().credits = 1;
    g.rig[2].installed = g.serial;
    let blocked = hint_list(&g, p);
    let barrier = blocked
        .iter()
        .find(|v| v["terms"]["detail"]["key"] == "barrier")
        .unwrap_or_else(|| panic!("{blocked:?}"));
    assert_eq!(barrier["encounterBreak"], g.uid(ice));
    let gate = blocked
        .iter()
        .find(|v| v["terms"]["detail"]["key"] == "code gate")
        .unwrap_or_else(|| panic!("{blocked:?}"));
    assert!(gate.get("encounterBreak").is_none());
    let (a, _) = matching(&g, "penrose", |a| a["dynamic"] == "pump");
    g.apply(a).unwrap();
    assert_eq!(trace7_rules::run::strength(&g, p), Some(5));
    assert_eq!(g.rig[0].credits, 0);
    assert_eq!(g.run.as_ref().unwrap().credits, 1);
    assert!(first_offer(&g, |a| a["id"] == "penrose" && a["dynamic"] == "pump").is_none());
    let (a, row) = matching(&g, "penrose", |a| a.get("breakCount").is_some());
    assert_eq!(row["terms"], barrier["terms"]);
    g.apply_break(a, &g.uid(ice), vec![0]).unwrap();
    let r = g.run.as_ref().unwrap();
    assert!(r.subs[0].broken);
    assert_eq!(r.credits, 0);
    assert_eq!(g.rig[1].credits, 2);
    g.run.as_mut().unwrap().subs[0].broken = false;
    let legal = |g: &Game| {
        first_offer(g, |a| a["id"] == "penrose" && a.get("breakCount").is_some()).is_some()
    };
    assert!(!legal(&g));
    g.run.as_mut().unwrap().credits = 1;
    g.serial += 1;
    assert!(!legal(&g));
    assert!(
        !hint_list(&g, p)
            .iter()
            .any(|a| a.get("encounterBreak").is_some())
    );
}

// paidInterfaces:143
#[test]
fn a_spent_hosted_virus_disables_only_its_own_hosts_remaining_rows() {
    let mut g = encounter("palisade", json!(["botulus"]), 10)
        .trusted_game()
        .clone();
    let uid = g.rig[0].uid;
    let host = g.run.as_ref().unwrap().ice.unwrap();
    let other = g.corp.deck[0].uid;
    g.rig[0].host = Some(other);
    g.rig[0].virus = 0;
    let hint = |g: &Game| {
        hint_list(g, uid)
            .into_iter()
            .find(|a| a.get("encounterBreak").is_some())
    };
    assert!(hint(&g).is_none());
    g.rig[0].host = Some(host);
    let blocked = hint(&g).unwrap();
    assert_eq!(blocked["encounterBreak"], g.uid(host));
    assert!(blocked.get("key").is_none());
    g.rig[0].virus = 1;
    assert!(hint_list(&g, uid).is_empty());
    matching(&g, "botulus", |a| a.get("breakCount").is_some());
    g.rig[0].virus = 0;
    g.run.as_mut().unwrap().subs[0].broken = true;
    assert!(hint(&g).is_none());
}

// paidInterfaces:162
#[test]
fn outside_pump_quotes_keep_the_price_and_duration_when_funding_disappears() {
    for name in ["unity", "propeller"] {
        for retained in [false, true] {
            let mut g = encounter("palisade", json!([name, "gamedragon_pro"]), 10)
                .trusted_game()
                .clone();
            let p = g.rig[0].uid;
            if retained {
                g.rig[1].host = Some(p)
            } else {
                g.rig.pop();
            }
            g.rig[0].power = 2;
            g.run.as_mut().unwrap().phase = Window::Movement;
            let pump = |a: &Value| a["id"] == name && a["dynamic"] == "pump";
            let (_, funded) =
                first_offer(&g, pump).unwrap_or_else(|| panic!("{name} {:?}", g.actions()));
            assert_eq!(
                funded["terms"]["detail"]["key"],
                if retained {
                    "this run"
                } else {
                    "expires immediately"
                }
            );
            if name == "unity" {
                g.runner.credits = 0;
            } else {
                g.rig[0].power = 0;
            }
            assert!(first_offer(&g, pump).is_none());
            let blocked = hint_list(&g, p)
                .into_iter()
                .filter(|v| v["kind"] == "pump")
                .collect::<Vec<_>>();
            assert_eq!(blocked.len(), 1);
            assert_eq!(blocked[0]["terms"], funded["terms"]);
        }
    }
}

// paidInterfaces:183
#[test]
fn the_printed_click_price_is_independent_of_the_target_batch() {
    for count in [1, 2] {
        let mut g = at_ice(
            "hq",
            json!([{"id":"hq","ice":["ansel_2_0"]},{"id":"rd","ice":["ansel_2_0"]}]),
            json!([]),
        );
        let other = g.servers.iter().find(|s| s.id == "rd").unwrap().ice[0].uid;
        assert!(
            !hint_list(&g, other)
                .iter()
                .any(|v| v.get("encounterBreak").is_some())
        );
        let ice = g.run.as_ref().unwrap().ice.unwrap();
        // Keep the real, immutable definition and limit the second quote to
        // one selectable instruction. The price must still be two clicks.
        if count == 1 {
            for row in g.run.as_mut().unwrap().subs.iter_mut().skip(1) {
                row.fired = true;
            }
        }
        g.runner.clicks = 1;
        assert!(
            first_offer(&g, |a| a["id"] == "ansel_2_0"
                && a.get("breakCount").is_some())
            .is_none()
        );
        let disabled = hint_list(&g, ice);
        let blocked = disabled.iter().find(|a| a["kind"] == "break").unwrap();
        assert_eq!(blocked["encounterBreak"], g.uid(ice));
        assert_eq!(
            blocked["reason"],
            json!({
                "key":"Requires {0}. You have {1} available.",
                "args":{
                    "0":{"key":"{0}[click]","args":{"0":2}},
                    "1":{"key":"{0}[click]","args":{"0":1}}
                }
            })
        );
        g.runner.clicks = 2;
        let (a, quote) = matching(&g, "ansel_2_0", |a| a.get("breakCount").is_some());
        assert_eq!(quote["terms"], blocked["terms"]);
        assert_eq!(quote["breakQuote"]["max"], count);
        g.apply_break(a, &g.uid(ice), (0..count).collect()).unwrap();
        assert_eq!(g.runner.clicks, 0);
        assert_eq!(
            g.run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .filter(|r| r.broken)
                .count(),
            count
        );
    }
}

// paidInterfaces:230
#[test]
fn the_printed_interface_lists_its_tag_restriction_only_while_tagged() {
    let mut g = encounter("f2p", json!(["num"]), 10).trusted_game().clone();
    let ice = g.run.as_ref().unwrap().ice.unwrap();
    matching(&g, "f2p", |a| a.get("breakCount").is_some());
    g.runner.tags = 1;
    assert!(
        hint_list(&g, ice)
            .iter()
            .any(|v| v["reason"].to_string().contains("untagged"))
    );
}

// paidInterfaces:208
#[test]
fn satisfying_a_target_requirement_keeps_the_printed_batch_and_cost() {
    for (source, ice, per) in [
        ("tunnel_vision", "diviner", 2),
        ("umbrella", "diviner", 3),
        ("living_mural", "tithe", 1),
    ] {
        let mut g = at_ice(
            "hq",
            json!([{"id":"hq","ice":[ice]},{"id":"rd","ice":[if source=="living_mural"{json!({"id":"ping","hosted":[source]})}else{json!("ping")}]}]),
            if source == "living_mural" {
                json!([])
            } else {
                json!([source])
            },
        );
        let uid = g.rig.iter().find(|p| p.id.name() == source).unwrap().uid;
        let ice = g.run.as_ref().unwrap().ice.unwrap();
        let blocked = hint_list(&g, uid);
        let printed = blocked
            .iter()
            .find(|v| v["kind"] == "break")
            .unwrap_or_else(|| panic!("{source} {blocked:?}"));
        assert!(
            first_offer(&g, |a| a["id"] == source
                && (a.get("breakCount").is_some()
                    || a.get("breakQuote").is_some()
                    || a["dynamic"] == "auto-pump-and-break"))
            .is_none()
        );
        match source {
            "tunnel_vision" => g.runner_state.this_turn.mark = Some("hq".into()),
            "umbrella" => {
                let mut virus = g.runner.hand.remove(0);
                virus.id = trace7_rules::id("botulus").unwrap();
                virus.host = Some(ice);
                virus.faceup = true;
                g.rig.push(virus);
            }
            _ => g.rig.iter_mut().find(|p| p.uid == uid).unwrap().host = Some(ice),
        }
        for _ in 0..5 {
            if first_offer(&g, |a| a["id"] == source && a.get("breakCount").is_some()).is_some() {
                break;
            }
            let (a, _) = matching(&g, source, |a| a["dynamic"] == "pump");
            g.apply(a).unwrap();
            while g.side != Runner {
                g.apply(Action::Continue).unwrap();
            }
        }
        let (_, legal) = matching(&g, source, |a| a.get("breakCount").is_some());
        assert_eq!(legal["breakCount"], per, "{source}");
        assert_eq!(printed["terms"], legal["terms"], "{source}");
    }
}

// paidInterfaces:12
#[test]
fn each_printed_strength_gap_links_the_encounter_or_its_combined_pump() {
    use trace7_rules::run::strength;
    let mut failures = vec![];
    let mut checked = 0;
    for name in ["palisade", "tithe", "diviner"] {
        let start = encounter(
            name,
            json!(["cleaver",{"id":"mantle","counters":{"credit":2}}]),
            30,
        );
        for print in trace7_catalog::prints().filter(|p| p.card().has_subtype("icebreaker")) {
            let mut g = start.trusted_game().clone();
            let target = g.run.as_ref().unwrap().ice.unwrap();
            let source = g.rig[0].uid;
            let id = print.name();
            g.rig[0].id = print;
            g.rig[0].virus = 1;
            g.rig[0].power = 1;
            g.runner_state.this_turn.mark = Some("hq".into());
            g.piece_mut(target).unwrap().virus = 1;
            if matches!(id, "living_mural" | "ika" | "knight") {
                g.rig[0].host = Some(target);
            }
            if id == "umbrella" {
                g.rig[1].id = trace7_rules::id("botulus").unwrap();
                g.rig[1].host = Some(target);
            } else if !matches!(id, "dai_v" | "switchblade") {
                g.rig.pop();
            }
            let Some(rating) = strength(&g, source) else {
                continue;
            };
            let delta = rating - strength(&g, target).unwrap();
            g.run.as_mut().unwrap().strengthen(target, delta);
            let matching = |a: &Value| a["card"] == g.uid(source) && a["breakCount"].is_number();
            let printed = first_offer(&g, matching).is_some();
            g.run.as_mut().unwrap().strengthen(target, 1);
            let ice = g.uid(target);
            let retained = |g: &Game| {
                hint_list(g, source)
                    .iter()
                    .any(|a| a["encounterBreak"] == ice)
            };
            if printed {
                checked += 1;
                if !retained(&g) {
                    let pump = first_offer(&g, |a| {
                        a["card"] == g.uid(source)
                            && a["dynamic"] == "pump"
                            && a["encounterBreak"] == ice
                    })
                    .is_some();
                    g.runner.credits = 0;
                    if !pump || !retained(&g) {
                        failures.push((id, name, "no targeted gap"));
                    }
                }
            } else if let Some(rule) = trace7_rules::definition(print).and_then(|d| d.breaker)
                && rule
                    .class
                    .subtype()
                    .is_some_and(|kind| !g.piece(target).unwrap().id.card().has_subtype(kind))
                && retained(&g)
            {
                failures.push((id, name, "wrong class"));
            }
        }
    }
    assert!(checked > 0);
    assert!(failures.is_empty(), "{failures:?}");
}

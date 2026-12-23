//! Run the ice declaration cases through the same signed-step round trip
//! as the rest of the transcript tests. Each audience gets its own log.
use super::*;
use trace7_rules::{Kind, corp_extra::orders::Choice};

const THUNDERBOLT: &str = "thunderbolt_armaments_peace_through_power";
const GRID: &str = "brasilia_government_grid";

fn ice(print: &str, rezzed: bool, rig: Value, other: bool) -> Table {
    let mut table = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":if matches!(print,"unsmiling_tsarevna"|"tithe"){THUNDERBOLT}else{"the_syndicate_profit_over_principle"},
                "credits":30,"hand":["offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":["diesel"]},
        "rig":rig,
        "servers":[{"id":"hq","ice":[{"id":print,"rezzed":rezzed}],
            "root":if print=="tithe" {json!([{"id":GRID,"rezzed":true}])} else {json!([])}},
            {"id":"rd","ice":if other {json!([{"id":"palisade","rezzed": print=="tithe"}])}else{json!([])}}]
    }));
    let uid = table.game.trusted_game().server("hq").unwrap().ice[0].uid;
    table.step(Action::Run("hq".into()));
    if !rezzed {
        table.choose(|a| matches!(a,Action::Rez{uid:id,..} if *id==uid));
    }
    table
}

#[test]
fn brasilia_attributes_the_derez_and_the_boost_in_either_trigger_order() {
    for grid_first in [true, false] {
        let mut t = ice("tithe", false, json!([]), true);
        let g = t.game.trusted_game();
        let grid = g.server("hq").unwrap().root[0].uid;
        let other = g.server("rd").unwrap().ice[0].uid;
        let identity = g.corp.identity.uid;
        t.step(Action::Select(if grid_first { grid } else { identity }));
        t.step(Action::Select(other));
        let lines = t.lines("runner");
        let source = trace7_rules::id(GRID).unwrap().card().title.as_str();
        let grid_lines: Vec<_> = lines
            .iter()
            .filter(|l| l.ends_with(&format!(" · {source}")))
            .cloned()
            .collect();
        assert_eq!(
            grid_lines,
            [
                format!("Corp derezzes Palisade · {source}"),
                format!("Tithe gains 3 strength this run · {source}")
            ],
            "{lines:?}"
        );
        let grant = lines
            .iter()
            .position(|l| l.ends_with(" · Tithe · +1 strength · Extra subroutine"))
            .unwrap();
        let boost = lines.iter().position(|l| l == &grid_lines[1]).unwrap();
        assert_eq!(boost < grant, grid_first);
    }
}

#[test]
fn printed_limits_explain_the_restriction_without_naming_facedown_ice() {
    let mut t = ice("unsmiling_tsarevna", false, json!([]), false);
    let identity = t.game.trusted_game().corp.identity.uid;
    t.step(Action::Select(identity));
    t.step(Action::Answer(true));
    let line =
        "Unsmiling Tsarevna · Runner can break only 1 printed subroutine per encounter this run";
    assert!(t.lines("runner").iter().any(|l| l == line));
    let mut t = ice("anvil", true, json!(["stick_and_poke", "unity"]), true);
    let other = t.game.trusted_game().server("rd").unwrap().ice[0].uid;
    t.step(Action::Select(other));
    let logs = t.lines("runner");
    assert!(
        logs.iter()
            .any(|l| l == "Anvil · Runner can’t break printed subroutines this encounter"),
        "{logs:?}"
    );
    assert!(!logs.iter().any(|l| l.contains("Palisade")));
}

#[test]
fn hafrun_names_only_public_breakers_and_never_logs_the_hq_cost() {
    for (faceup, explicit) in [(true, false), (false, false), (true, true), (false, true)] {
        let mut rig = vec![json!({"id":"cleaver","faceup":faceup})];
        if explicit {
            rig.push(json!("unity"));
        }
        let mut t = ice("hafrun", false, Value::Array(rig), false);
        let g = t.game.trusted_game();
        let cost = g.corp.hand[0].uid;
        let tool = g.rig[0].uid;
        assert_eq!(g.rig[0].faceup, faceup);
        t.step(Action::Select(cost));
        // Smart resolves the required singleton with the HQ cost. With
        // another target the same restriction crosses a saved decision.
        if explicit {
            t.apply(Action::Select(tool));
        }
        let target = if faceup { "Cleaver" } else { "A facedown card" };
        let expected = format!("Hafrún · {target} · Can’t break subroutines this run");
        for seat in ["corp", "runner", "public", "omni"] {
            let lines = t.lines(seat);
            assert!(lines.contains(&expected), "{seat} {lines:?}");
            assert!(
                !lines
                    .iter()
                    .any(|l| l.contains("Offworld Office") || (!faceup && l.contains("Cleaver"))),
                "{seat} {lines:?}"
            );
        }
    }
}

#[test]
fn type_choice_names_the_ice_and_the_declared_type() {
    for print in ["saisentan", "engram_flush"] {
        let mut t = ice(print, true, json!([]), false);
        t.step(Action::CorpChoice(Choice::Type(Kind::Hardware)));
        let name = &trace7_rules::id(print).unwrap().card().title;
        assert_eq!(
            t.lines("runner").last(),
            Some(&format!("Corp chooses Hardware · {name}"))
        );
    }
}

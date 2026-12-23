//! Mixed scoring lines are compared before any action is committed and
//! checked again against the actual score and remaining credits.
use super::office::*;
use trace7_rules::id;

fn table(cash: i16, agenda: &str) -> Office {
    let mut t = Office::standard();
    t.identity("jinteki_replicating_perfection");
    t.game.turn = 3;
    t.game.goal = 7;
    t.game.corp.credits = cash;
    t.add(agenda);
    t.add("biotic_labor");
    t
}

fn plan(t: &Office) -> Option<(String, Vec<&'static str>)> {
    let view = t.observe();
    let seat = crate::Seat::new(&view, &t.memory, t.context());
    let line = seat.fast_score()?;
    let prints = line
        .sequence
        .iter()
        .filter_map(|&i| view.offers[i].id.map(|id| id.name()))
        .collect();
    Some((line.target.to_owned(), prints))
}

#[test]
fn distinct_click_operations_plus_either_valid_placement_finishes_from_hq() {
    for tool in ["shipment_from_tennin", "psychographics"] {
        let mut t = table(13, "the_future_perfect");
        t.add("nanomanagement");
        t.add(tool);
        if tool == "psychographics" {
            t.game.runner.tags = 2;
        }
        let (_, line) = plan(&t).unwrap();
        for print in ["biotic_labor", "nanomanagement", tool] {
            assert!(line.contains(&print), "{line:?}");
        }
        t.turn(3);
        assert_eq!(t.game.corp.scored[0].id, id("the_future_perfect").unwrap());
        assert_eq!(t.game.corp.credits, 0);
    }
}

#[test]
fn failed_conditions_or_resources_prevent_a_mixed_fast_score() {
    for block in ["lastRun", "cash", "clot", "copy", "timing"] {
        let mut t = table(if block == "cash" { 12 } else { 13 }, "the_future_perfect");
        t.add(if block == "timing" {
            "seamless_launch"
        } else {
            "shipment_from_tennin"
        });
        if block != "copy" {
            t.add("nanomanagement");
        }
        if block == "lastRun" {
            t.game.successful_last_turn = true;
        }
        if block == "clot" {
            t.rig("clot");
        }
        for _ in 0..16 {
            assert!(plan(&t).is_none(), "{block}");
            if t.game.corp.clicks == 0 {
                break;
            }
            t.act();
        }
        assert!(t.game.corp.scored.is_empty(), "{block}");
    }
}

#[test]
fn bank_then_recheck_a_mixed_acceleration_line_on_the_new_turn() {
    let mut t = table(9, "nisei_mk_ii");
    t.add("nanomanagement");
    t.turn(3);
    assert!(
        t.game
            .corp
            .hand
            .iter()
            .any(|p| p.id.name() == "nisei_mk_ii")
    );
    assert_eq!(t.game.corp.credits, 12);
    t.next_turn();
    t.turn(3);
    assert_eq!(t.game.corp.scored[0].id, id("nisei_mk_ii").unwrap());
}

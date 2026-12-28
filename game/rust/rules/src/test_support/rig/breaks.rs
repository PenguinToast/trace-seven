//! tests/matches/rigBreaks.test.ts. Each trial starts from the same
//! encounter and spends a real offered ability with its own quoted terms.
use super::*;
use crate::{Kind, Occurrence, run::Window};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    prints: Vec<String>,
    offers: Vec<Branches>,
}

#[derive(Default, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Branches {
    direct: Option<Trial>,
    one: Option<Trial>,
    max: Option<Trial>,
}

// Retain all three dimensions checked by the TS driver. A missing offer,
// skipped payment, or failure to expose the remaining rows must not shrink
// the set of assertions exercised on replay.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Trial {
    moves: usize,
    rows: usize,
    #[serde(default)]
    counter: bool,
}

fn encounter(print: &str) -> Board {
    let c = id(print).unwrap().card();
    let design = print.strip_prefix("reboot_").unwrap_or(print);
    let ice = match design {
        "chameleon" => "endless_eula",
        "deus_x" => "yagura",
        "gingerbread" => "shadow",
        "sharpshooter" | "endless_hunger" => "rototurret",
        "vamadeva" => "vanilla",
        "sadyojata" => "cobra",
        _ if c.has_subtype("killer") => "rototurret",
        _ if c.has_subtype("decoder") => "yagura",
        _ => "endless_eula",
    };
    let mut tool = json!({"id":print});
    match design {
        "audrey_v2" | "darwin" | "god_of_war" | "botulus" | "musaazi" | "yusuf" | "crypsis" => {
            tool["counters"] = json!({"virus":3})
        }
        "cerberus_cuj_0_h3" | "cerberus_lady_h1" | "cerberus_rex_h2" | "overmind" | "mammon"
        | "revolver" | "study_guide" => tool["counters"] = json!({"power":3}),
        _ => {}
    }
    let mut rig = vec![tool];
    match design {
        "endless_hunger" => rig.push(json!("cache")),
        "dai_v" | "switchblade" => rig.push(json!({"id":"ghost_runner","counters":{"credit":3}})),
        "baba_yaga" => rig.push(json!("corroder")),
        "umbrella" => rig.push(json!("botulus")),
        "matryoshka" => rig.push(json!(print)),
        _ => {}
    }
    let mut site = json!({"id":ice});
    if c.has_subtype("klesha") {
        site["counters"] = json!({"virus":1});
    }
    let mut p = position(
        json!(rig),
        &["sure_gamble", "diesel", "diesel"],
        json!([site]),
        &[],
    );
    p["flags"] = json!({"mark:hq":1});
    let mut b = Board::open(p);
    let wall = b.game.servers[0].ice[0].uid;
    let source = b.game.rig[0].uid;
    match design {
        "knight" | "ika" | "botulus" | "living_mural" | "slap_vandal" => {
            b.game.rig[0].host = Some(wall)
        }
        "cyber_cypher" => b.game.runner_state.designated.push((source, "hq".into())),
        "baba_yaga" => b.game.rig[1].host = Some(source),
        "umbrella" => b.game.rig[1].host = Some(wall),
        "matryoshka" => {
            let copy = b.game.rig.remove(1);
            b.game.host_card(copy, source, true).unwrap();
        }
        _ => {}
    }
    b.run("hq");
    for _ in 0..8 {
        if b.game.run.as_ref().unwrap().phase == Window::EncounterIce {
            break;
        }
        b.kind("continue");
    }
    assert_eq!(b.game.run.as_ref().unwrap().phase, Window::EncounterIce);
    if b.offers().iter().any(|a| a["answer"] == false) {
        b.choose(|a| a["answer"] == false);
    }
    b
}

fn cash(b: &Board) -> i16 {
    b.game.runner.credits + installed(b, "ghost_runner").map_or(0, |p| p.credits)
}

fn recorded_rows(b: &Board) -> impl Iterator<Item = usize> + '_ {
    b.game
        .activity()
        .events
        .iter()
        .flat_map(|e| match &e.fact {
            Occurrence::Broken { indices, .. } => indices.as_slice(),
            _ => &[],
        })
        .copied()
}

fn check(start: &Board, index: usize, selected: Option<&[usize]>) -> Trial {
    let a = &start.offers()[index];
    let print = a["id"].as_str().unwrap();
    let q = &a["breakQuote"];
    let count = start.game.run.as_ref().unwrap().subs.len();
    let batches = selected.map_or(1, |rows| {
        (rows.len() as u64).div_ceil(q["per"].as_u64().unwrap())
    });
    let cost = if selected.is_some() {
        q["boost"].as_u64().unwrap() + q["price"].as_u64().unwrap() * batches
    } else {
        a["creditCost"].as_u64().unwrap_or_default()
    };
    let counter = if selected.is_none() && !a["breakCounter"].is_null() {
        &a["breakCounter"]
    } else {
        &q["breakCounter"]
    };
    let mut b = start.reopen();
    b.choose_index(index, selected);
    let mut rows = recorded_rows(&b).collect::<Vec<_>>();
    let mut moves = 1;
    for _ in 0..16 {
        if b.game.phase_name() != "choice" {
            break;
        }
        let opts = b.offers();
        let pick = opts
            .iter()
            .rposition(|a| a["subIndex"].is_number())
            .or_else(|| {
                opts.iter()
                    .position(|a| a["mode"] == "decline" || a["answer"] == false)
            })
            .unwrap_or(0);
        b.choose_index(pick, None);
        moves += 1;
        rows.extend(recorded_rows(&b));
    }
    if let Some(chosen) = selected {
        assert_eq!(rows, chosen, "{print}: selected rows");
    } else {
        assert_eq!(
            rows.len(),
            count.min(a["breakCount"].as_u64().unwrap_or(count as u64) as usize),
            "{print}: ordinary break"
        );
    }
    let reward = match print {
        "bukhgalter" if rows.len() == count => 2,
        "makler" if rows.len() == count => 1,
        _ => 0,
    };
    assert_eq!(
        cash(start) - cash(&b),
        cost as i16 - reward,
        "{print}: price of {selected:?}"
    );
    let donor = matches!(print, "yusuf" | "musaazi");
    if donor {
        assert_eq!(
            counter,
            &json!({"type":"virus","count":1,"from":"installed"})
        );
        let held = |s: &Board| s.game.rig.iter().map(|p| p.virus).sum::<i16>();
        assert_eq!(held(start) - held(&b), batches as i16, "{print}");
    } else if !counter.is_null() {
        let held = |s: &Board| {
            installed(s, print).map_or(0, |p| match counter["type"].as_str().unwrap() {
                "virus" => p.virus,
                "power" => p.power,
                other => panic!("unrecognized break cost {other}"),
            })
        };
        assert_eq!(
            held(start) - held(&b),
            (counter["count"].as_u64().unwrap() * batches) as i16,
            "{print}"
        );
    }
    assert_eq!(rows.iter().collect::<BTreeSet<_>>().len(), rows.len());
    let mut inspected = 0;
    if let Some(r) = b
        .game
        .run
        .as_ref()
        .filter(|r| r.phase == Window::EncounterIce)
    {
        for (i, row) in r.subs.iter().enumerate() {
            assert_eq!(
                row.by
                    .and_then(|uid| b.game.piece(uid))
                    .map(|p| p.id.name()),
                rows.contains(&i).then_some(print),
                "{print}: attribution of row {i}"
            );
            inspected += 1;
        }
    }
    Trial {
        moves,
        rows: inspected,
        counter: !counter.is_null(),
    }
}

fn plans(b: &Board, index: usize, a: &Value) -> Branches {
    let mut trials = Branches::default();
    let q = &a["breakQuote"];
    if q.is_null() || a["breakCount"].is_number() {
        trials.direct = Some(check(b, index, None));
    }
    if q.is_null() {
        return trials;
    }
    let eligible = q["eligible"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_u64().unwrap() as usize)
        .collect::<Vec<_>>();
    let max = q["max"].as_u64().unwrap() as usize;
    for n in [1, max].into_iter().collect::<BTreeSet<_>>() {
        let selected = &eligible[eligible.len() - n..];
        if q["exact"].as_u64().is_some_and(|x| x != n as u64)
            || q["fixedBatch"] == true
                && n != max
                && !(n as u64).is_multiple_of(q["per"].as_u64().unwrap())
            || q["nativeLimit"].as_u64().is_some_and(|l| {
                selected
                    .iter()
                    .filter(|i| {
                        q["native"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|item| *item == **i)
                    })
                    .count()
                    > l as usize
            })
        {
            continue;
        }
        let result = Some(check(b, index, Some(selected)));
        if n == 1 {
            trials.one = result
        } else {
            trials.max = result
        }
    }
    trials
}

#[test]
fn every_offered_break_charges_its_quote_and_reports_each_selected_subroutine_once() {
    let groups: Vec<Group> = serde_json::from_str(include_str!("trials.json")).unwrap();
    let prints = trace7_catalog::prints()
        .filter(|id| {
            let c = id.card();
            c.kind == Kind::Program
                && (c.has_subtype("icebreaker") || id.name() == "botulus")
                && !matches!(id.name(), "banner" | "flashbang")
        })
        .map(|id| id.name())
        .collect::<BTreeSet<_>>();
    let mut checked = BTreeSet::new();
    let mut failed = Vec::new();
    for group in &groups {
        for print in &group.prints {
            assert!(checked.insert(print.as_str()));
            let result = std::panic::catch_unwind(|| {
                eprintln!("checking {print}");
                let b = encounter(print);
                let trials = b
                    .offers()
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| {
                        a["id"] == print.as_str()
                            && (a["breakCount"].is_number()
                                || !a["breakQuote"].is_null()
                                || a["dynamic"] == "auto-pump-and-break")
                    })
                    .map(|(i, a)| plans(&b, i, a))
                    .collect::<Vec<_>>();
                assert!(!trials.is_empty(), "{print} offers no breaks");
                assert_eq!(
                    trials, group.offers,
                    "{print}: reviewed direct/selected branches"
                );
            });
            if result.is_err() {
                failed.push(print.as_str());
            }
        }
    }
    assert!(failed.is_empty(), "Failed prints: {failed:?}");
    assert_eq!(checked, prints);
}

#[test]
fn a_copied_interface_cannot_purchase_a_second_activation_in_one_plan() {
    let mut b = encounter("baba_yaga").reopen();
    let index = b
        .offers()
        .iter()
        .position(|a| a["id"] == "baba_yaga" && a["breakCount"] == 1)
        .unwrap();
    let q = &b.offers()[index]["breakQuote"];
    assert_eq!(q["max"], 1);
    let ice = q["ice"].as_str().unwrap();
    let before = b.offers();
    let action = b.game.actions()[index].clone();
    let cash_before = cash(&b);
    assert!(b.game.apply_break(action, ice, vec![0, 1]).is_err());
    assert_eq!(b.offers(), before);
    assert_eq!(cash(&b), cash_before);
    b.choose_index(index, Some(&[1]));
    assert_eq!(cash_before - cash(&b), 1);
    assert_eq!(recorded_rows(&b).collect::<Vec<_>>(), [1]);
}

#[test]
fn only_a_forced_program_return_can_be_automated_after_a_break() {
    use crate::Side::Runner;
    use trace7_cards::Event;

    for (rig, choices) in [
        (json!(["brahman", "cache"]), 1),
        (json!(["brahman", "corroder"]), 2),
    ] {
        let mut b = table(rig, &[], json!([]), &[]);
        b.game.manual_windows[Runner as usize] = true;
        let source = b.game.rig[0].uid;
        b.game
            .trigger(source, Event::EncounterEndedAfterBreak)
            .unwrap();
        b.game.settle().unwrap();
        let menu = b.game.actions();
        assert_eq!(menu.len(), choices);
        assert_eq!(b.game.automation().selection(&menu), None);
        let mut smart = b.reopen();
        smart.game.manual_windows[Runner as usize] = false;
        assert_eq!(smart.game.actions(), menu);
        assert_eq!(
            smart.game.automation().selection(&menu),
            (choices == 1).then_some(0)
        );
        b.game.apply(menu[0].clone()).unwrap();
        assert_eq!(b.game.runner.deck[0].uid, source);
    }
}

// rigBreaks:109
#[test]
fn suppressing_or_derezzing_ice_reaches_movement_without_a_break_entry() {
    for (print, ice, rezzed, credits) in [
        ("banner", "vanilla", true, 22),
        ("flashbang", "rototurret", false, 18),
    ] {
        let mut b = table(json!([print]), &[], json!([ice]), &[]);
        b.run("hq");
        assert!(recorded_rows(&b).next().is_none());
        b.choose(|a| a["id"] == print && a["dynamic"] != "pump");
        assert!(recorded_rows(&b).next().is_none());
        if rezzed {
            b.kind("continue");
            assert!(recorded_rows(&b).next().is_none());
        }
        assert_eq!(b.game.servers[0].ice[0].rezzed, rezzed);
        assert_eq!(b.game.run.as_ref().unwrap().phase, Window::Movement);
        assert_eq!(b.game.runner.credits, credits);
    }
}

// rigBreaks:127
#[test]
fn alternate_interfaces_apply_the_quoted_price_to_a_single_row() {
    for (print, ice, price) in [
        ("adept", "endless_eula", 2),
        ("adept", "rototurret", 2),
        ("sage", "endless_eula", 2),
        ("sage", "yagura", 2),
        ("euler", "yagura", 0),
        ("penrose", "endless_eula", 1),
        ("utae", "yagura", 1),
        ("odore", "rototurret", 0),
    ] {
        let rig = if matches!(print, "utae" | "odore") {
            json!(["dreamnet", "the_twinning", "cookbook"])
        } else {
            json!([])
        };
        let mut b = table(rig, &[print], json!([ice]), &[]);
        b.card(print);
        b.run("hq");
        let offers = b.offers();
        let index = offers
            .iter()
            .position(|a| {
                a["breakCount"] == 1
                    && a["creditCost"] == price
                    && (print != "utae" || a["abilityMode"] == "virtual")
            })
            .unwrap_or_else(|| panic!("no alternate {print} interface on {ice}"));
        check(&b, index, None);
        // All eight TS branches support both the ordinary and planned pick.
        assert!(!offers[index]["breakQuote"].is_null());
        check(&b, index, Some(&[1]));
    }
}

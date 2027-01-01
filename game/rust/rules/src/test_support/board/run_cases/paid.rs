//! Printed, paid and selectable interfaces across card designs.
use super::super::ice_rows::encounter;
use super::*;
use trace7_catalog::PrintId;

fn available(g: &Game, card: Uid) -> Vec<Value> {
    let slot = g.uid(card);
    g.actions()
        .iter()
        .map(|a| view::action(g, a))
        .filter(|a| a["card"] == slot)
        .collect()
}

fn expected(print: PrintId, ice: PrintId, class: &str) -> bool {
    let card = print.card();
    let target = ice.card();
    match print.name().strip_prefix("reboot_").unwrap_or(print.name()) {
        "endless_hunger" => ice.name() == "palisade",
        "sadyojata" => target.subtypes.len() >= 3,
        "vamadeva" => {
            crate::definition(ice)
                .unwrap()
                .ice
                .as_ref()
                .unwrap()
                .subs
                .len()
                == 1
        }
        "aghora" => target.cost.unwrap_or_default() >= 5,
        "baba_yaga" | "chameleon" => class == "fracter",
        "deus_x" => target.has_subtype("ap"),
        "walrus" if print.name() == "reboot_walrus" => {
            class == "fracter" || target.has_subtype("ap") || target.has_subtype("destroyer")
        }
        "sharpshooter" => target.has_subtype("destroyer"),
        "gingerbread" => target.has_subtype("tracer"),
        _ => card.has_subtype(class) || card.has_subtype("ai"),
    }
}

fn installed(g: &mut Game, program: PrintId, ice: Uid) -> Uid {
    let uid = put(g, program.name(), "");
    if program.card().has_subtype("klesha") {
        g.piece_mut(ice).unwrap().virus = 1;
    }
    match program
        .name()
        .strip_prefix("reboot_")
        .unwrap_or(program.name())
    {
        "dai_v" | "switchblade" => {
            let source = put(g, "mantle", "");
            g.piece_mut(source).unwrap().credits = 2;
        }
        "umbrella" => {
            put(g, "botulus", "");
        }
        "musaazi" | "yusuf" | "god_of_war" | "audrey_v2" => g.piece_mut(uid).unwrap().virus = 1,
        "mammon" => g.piece_mut(uid).unwrap().power = 1,
        "matryoshka" => {
            let mut copy = g.create_copy(program).unwrap();
            copy.host = Some(uid);
            copy.faceup = true;
            g.hosted.push(copy);
        }
        "tunnel_vision" => g.runner_state.this_turn.mark = Some("hq".into()),
        "baba_yaga" => {
            let target = put(g, "corroder", "");
            g.piece_mut(target).unwrap().host = Some(uid);
        }
        "ika" | "knight" => g.piece_mut(uid).unwrap().host = Some(ice),
        _ => {}
    }
    uid
}

// paidInterfaces:12
#[test]
fn every_icebreaker_checks_class_phase_and_strength_separately_from_a_combined_boost() {
    let mut failures = vec![];
    for program in trace7_catalog::prints().filter(|p| p.card().has_subtype("icebreaker")) {
        for (ice, class) in [
            ("palisade", "fracter"),
            ("tithe", "killer"),
            ("diviner", "decoder"),
        ] {
            let mut g = table();
            let target = rez(&mut g, ice, "hq");
            add(&mut g, "sure_gamble");
            let source = installed(&mut g, program, target);
            let print = program.name();
            encounter(&mut g, target);
            if print.ends_with("wyrm") {
                let amount = run::strength(&g, target).unwrap();
                g.run
                    .as_mut()
                    .unwrap()
                    .run_effects_mut()
                    .ice_strength
                    .push((target, -amount));
            }
            let direct = |rows: &[Value]| {
                rows.iter().any(|a| {
                    a.get("breakCount").is_some()
                        || print == "banner"
                        || (print == "flashbang" && a["creditCost"] == 6)
                })
            };
            let gap =
                run::strength(&g, target).unwrap() - run::strength(&g, source).unwrap_or_default();
            run::boost(&mut g, source, gap);
            g.run.as_mut().unwrap().phase = Window::ApproachIce;
            let before = direct(&available(&g, source));
            g.run.as_mut().unwrap().phase = Window::EncounterIce;
            let equal = direct(&available(&g, source));
            run::boost(&mut g, source, -1);
            let lower = available(&g, source);
            let matches = expected(program, id(ice).unwrap(), class);
            if before
                || equal != matches
                || direct(&lower)
                || (!matches
                    && lower.iter().any(|a| {
                        a.get("breakQuote").is_some() || a["dynamic"] == "auto-pump-and-break"
                    }))
            {
                failures.push((print, ice, matches, before, equal, direct(&lower)));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "(program, ice, matches, approach, equal, below) {failures:?}"
    );
}

// paidInterfaces:230
#[test]
fn a_late_tag_prevents_the_printed_interface_without_preventing_a_program_break() {
    let mut g = table();
    let ice = rez(&mut g, "f2p", "hq");
    let tool = put(&mut g, "num", "");
    encounter(&mut g, ice);
    run::boost(&mut g, tool, 10);
    let stale = Action::Encounter(Choice::CreditBreak(2));
    assert!(g.actions().contains(&stale));
    let handle = g.uid(ice);
    g.runner.tags = 1;
    assert!(g.apply_break(stale, &handle, vec![0]).is_err());
    assert!(!g.run.as_ref().unwrap().subs[0].broken);
    let actual = g
        .actions()
        .into_iter()
        .find(|a| {
            let row = view::action(&g, a);
            row["card"] == g.uid(tool) && row["breakQuote"].is_object()
        })
        .unwrap();
    g.apply_break(actual, &handle, vec![0]).unwrap();
    assert!(g.run.as_ref().unwrap().subs[0].broken);
}

// paidInterfaces:88
#[test]
fn paying_ice_then_restoring_before_selecting_a_row_preserves_the_price() {
    use crate::Occurrence;
    for (ice, choice, credit_cost, click_cost) in [
        ("ansel_2_0", Choice::ClickBreak(2), 0, 2),
        ("n_pot", Choice::CreditBreak(3), 3, 0),
    ] {
        let mut g = table();
        let uid = rez(&mut g, ice, "hq");
        encounter(&mut g, uid);
        let expected = (g.runner.credits - credit_cost, g.runner.clicks - click_cost);
        g.begin_recording();
        g.apply(Action::Encounter(choice)).unwrap();
        assert_eq!((g.runner.credits, g.runner.clicks), expected);
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Encounter(Choice::Sub(1))).unwrap();
        if g.actions().contains(&Action::Encounter(Choice::Done)) {
            g.apply(Action::Encounter(Choice::Done)).unwrap();
        }
        assert_eq!((g.runner.credits, g.runner.clicks), expected);
        let settled: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match &e.fact {
                Occurrence::Broken {
                    source,
                    ice,
                    indices,
                    clicks,
                    paid,
                    ..
                } => Some((source.uid, ice.uid, indices.clone(), *clicks, *paid)),
                _ => None,
            })
            .collect();
        assert_eq!(
            settled,
            [(uid, uid, vec![1], click_cost, credit_cost.unsigned_abs())]
        );
    }
}

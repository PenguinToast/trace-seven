use super::{Action, ManualMatch, Menu, Side::Corp, Step};
use serde_json::{Value, json};

fn reach_pick(position: Value) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&position).unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..48 {
        let g = game.trusted_game();
        let side = g.side;
        let actions = game.menu(side);
        if side == Corp && actions.iter().any(|a| matches!(a, Action::Select(_))) {
            return game;
        }
        let index = actions
            .iter()
            .position(|a| {
                matches!(a, Action::Run(site) if site == "hq")
                    || matches!(a, Action::Rez { uid, .. } if g.piece(*uid).unwrap().id.name() == "archer")
                    || matches!(a, Action::Answer(true))
            })
            .or_else(|| actions.iter().position(|a| *a == Action::Continue))
            .or_else(|| actions.iter().position(|a| *a == Action::EndTurn))
            .unwrap_or_else(|| panic!("unexpected menu {actions:?}"));
        game.apply(side, game.revision(), index).unwrap();
    }
    panic!("did not reach a pick")
}

fn index(m: &Menu<'_>, step: Value) -> Option<usize> {
    m.index(&serde_json::from_value::<Step>(step).unwrap())
}

#[test]
fn a_recorded_skip_identifies_the_tool_and_scope_even_when_the_old_tape_said_no() {
    use super::Side::Runner;
    for (site, tool, rig, scope, ordinary) in [
        (
            "archives",
            "heliamphora",
            json!(["heliamphora", "heliamphora"]),
            "skip-card",
            true,
        ),
        (
            "archives",
            "heliamphora",
            json!(["heliamphora", "heliamphora"]),
            "skip-card",
            false,
        ),
        (
            "rd",
            "malandragem",
            json!([
                {"id":"malandragem","counters":{"power":2}},
                {"id":"malandragem","counters":{"power":2}}
            ]),
            "skip-encounter",
            false,
        ),
    ] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"skip", "side":"runner", "active":"runner", "clicks":2, "target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                    "discard":["hedge_fund"],"deck":["hedge_fund","hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble"]},
            "rig":rig,"servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]
        })).unwrap();
        if ordinary {
            // In ordinary play Smart asks the first host directly. A puzzle
            // retains the ordering step and offers a separate joint decline.
            let mut state = game.trusted_game().clone();
            state.objective = None;
            game = ManualMatch::opened(state);
        }
        game.set_priority([false; 2], false, false);
        let mut found = false;
        for _ in 0..40 {
            let g = game.trusted_game();
            let side = g.side;
            let actions = game.menu(side);
            if let Some(i) = actions.iter().position(|a| g.decline_scope(a).is_some()) {
                let menu = Menu::new(&game, Runner).unwrap();
                let mut step = json!(menu.record(i).unwrap());
                assert_eq!(step["kind"], "choice");
                assert_eq!(step["mode"], scope);
                assert_eq!(step["source"]["id"], tool);
                assert_eq!(index(&menu, step.clone()), Some(i));
                step["source"]["id"] = json!("daily_casts");
                assert_eq!(index(&menu, step.clone()), None);
                step["source"]["id"] = json!(tool);
                step["mode"] = json!("skip-faceup");
                assert_eq!(index(&menu, step), None);
                assert_eq!(actions[i] == Action::Answer(false), ordinary, "{actions:?}");
                let legacy = if ordinary {
                    json!({"actor":"runner","kind":"choice","source":{"id":tool},"answer":false})
                } else {
                    json!({"actor":"runner","kind":"choice","mode":"decline"})
                };
                assert_eq!(index(&menu, legacy), Some(i), "{actions:?}");
                found = true;
                break;
            }
            let i = actions
                .iter()
                .position(|a| matches!(a, Action::Run(s) if s == site))
                .or_else(|| actions.iter().position(|a| *a == Action::Continue))
                .unwrap_or_else(|| panic!("unexpected menu {actions:?}"));
            game.apply(side, game.revision(), i).unwrap();
        }
        assert!(found, "expected {scope}");
    }
}

fn archer(agenda: bool, bow: bool) -> ManualMatch {
    let mut p = json!({
        "id":"quoted", "side":"runner", "active":"runner", "clicks":1, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                "scored":["offworld_office"],"deck":["hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble","diesel"]},
        "servers":[{"id":"hq","ice":[{"id":"archer","rezzed":false}]},
                   {"id":"rd","ice":[{"id":"reboot_bowstring","rezzed":true}]}]
    });
    if !agenda {
        p["corp"]["scored"] = json!([]);
    }
    if !bow {
        p["servers"][1]["ice"] = json!([]);
    }
    reach_pick(p)
}

#[test]
fn the_question_names_the_rez_cost_not_the_first_payment_on_offer() {
    use super::Side::Runner;
    use crate::native::matches::{puzzles::Plan, selective::restore};
    let empty = Plan::load_scripts(&json!("runner"), [json!({})].iter(), 0).unwrap();
    let mixed = archer(true, true);
    let mut menu = Menu::new(&mixed, Corp).unwrap();
    let key = |m: &Menu<'_>| empty.moment(m, Runner).unwrap().display();
    menu.write_instructions = false;
    assert_eq!(key(&menu)["question"], "choice/v1/forfeit");
    menu.write_instructions = true;
    let at = key(&menu);
    assert_eq!(at["question"], "choice/v2/effect/RezPayment");
    let i = index(
        &menu,
        json!({"actor":"corp","kind":"select","targets":[{"id":"reboot_bowstring"}]}),
    )
    .unwrap();
    let selected = json!(menu.record(i).unwrap());
    assert_eq!(selected["purpose"], "trash");
    menu.seat.offers.clear();
    assert_eq!(key(&menu), at);
    let old = archer(false, true);
    let mut one = Menu::new(&old, Corp).unwrap();
    one.write_instructions = false;
    assert_eq!(key(&one)["question"], "choice/v1/trash");
    one.write_instructions = true;
    assert_eq!(key(&one), at);
    let scripted = |game: &ManualMatch, question: Value| {
        let mut plan =
            Plan::load(&json!({"side":"runner","decisions":[{"at":question,"move":selected}]}))
                .unwrap()
                .unwrap();
        plan.choose(game, 1).unwrap().map(|r| r.into_move())
    };
    assert!(scripted(&archer(true, false), at.clone()).is_none());
    let mut prior = at.clone();
    prior["question"] = json!("choice/v1/trash");
    assert!(scripted(&old, prior.clone()).is_some());
    assert!(scripted(&mixed, prior.clone()).is_none());
    prior["question"] = json!("choice/v1/forfeit");
    assert!(scripted(&mixed, prior).is_some());
    let mut other = at.clone();
    other["question"] = json!("choice/v2/selection/TrashFromHq");
    assert!(scripted(&old, other).is_none());
    for (parent, scored) in [(&mixed, 1), (&old, 0)] {
        for mut child in [parent.clone(), restore(parent)] {
            let before = child.trusted_game().corp.credits;
            let mut here = Menu::new(&child, Corp).unwrap();
            here.write_instructions = true;
            assert_eq!(key(&here), at);
            assert!(
                index(&here, selected.clone()).is_some(),
                "{selected}, {scored}"
            );
            let choice = scripted(&child, at.clone()).expect("missing Archer payment");
            choice.apply(&mut child, Corp).unwrap();
            let paused = restore(&child);
            let g = paused.trusted_game();
            assert!(g.server("hq").unwrap().ice[0].rezzed);
            assert_eq!(g.corp.credits, before - 4);
            assert_eq!(g.corp.scored.len(), scored);
            assert_eq!(
                g.corp
                    .discard
                    .iter()
                    .filter(|c| c.id.name() == "reboot_bowstring")
                    .count(),
                1
            );
        }
    }
}

#[test]
fn a_new_question_on_an_alternative_line_does_not_hide_a_legacy_payment() {
    use super::Side::Runner;
    use crate::native::matches::{puzzles::Plan, selective::restore};
    let game = archer(true, true);
    let empty = Plan::load_scripts(&json!("runner"), [json!({})].iter(), 0).unwrap();
    let menu = Menu::new(&game, Corp).unwrap();
    let mut current = empty.moment(&menu, Runner).unwrap().display();
    current["question"] = json!("choice/v2/effect/RezPayment");
    let mut old = current.clone();
    old["question"] = json!("choice/v1/forfeit");
    let credits = game.trusted_game().corp.credits;
    for (threshold, trash) in [(credits + 1, false), (credits, true)] {
        let scripts = [
            json!({"decisions":[{"at":old,"move":{"actor":"corp","kind":"select",
                "purpose":"forfeit","targets":[{"id":"offworld_office"}]}}]}),
            json!({"decisions":[{"at":current,"when":{"side":"corp","resource":"credits",
                "atLeast":threshold},"move":{"actor":"corp","kind":"select",
                "purpose":"trash","targets":[{"id":"reboot_bowstring"}]}}]}),
        ];
        for first in [0, 1] {
            let mut plan = Plan::load_scripts(&json!("runner"), scripts.iter(), first).unwrap();
            let mut child = restore(&game);
            let payment = plan
                .choose(&child, 1)
                .unwrap()
                .expect("missing eligible payment");
            payment.into_move().apply(&mut child, Corp).unwrap();
            let g = child.trusted_game();
            assert!(g.server("hq").unwrap().ice[0].rezzed);
            assert_eq!(g.corp.credits, credits - 4);
            assert_eq!(g.corp.scored.len(), usize::from(trash));
            assert_eq!(
                g.corp
                    .discard
                    .iter()
                    .any(|c| c.id.name() == "reboot_bowstring"),
                trash
            );
            assert!(plan.reached(usize::from(trash)));
            assert!(!plan.reached(usize::from(!trash)));
        }
    }
}

#[test]
fn old_unlabelled_rez_picks_record_the_exact_payment_on_extension() {
    let game = archer(true, true);
    let m = Menu::new(&game, Corp).unwrap();
    for (id, correct, wrong) in [
        ("offworld_office", "forfeit", "trash"),
        ("reboot_bowstring", "trash", "forfeit"),
    ] {
        let mut step = json!({"actor":"corp","kind":"select","targets":[{"id":id}]});
        let i = index(&m, step.clone()).unwrap();
        let written = serde_json::to_value(m.record(i).unwrap()).unwrap();
        assert_eq!(written["purpose"], correct);
        assert_eq!(written["targets"][0]["id"], id);
        assert_eq!(index(&m, written), Some(i));
        step["purpose"] = json!(wrong);
        assert_eq!(index(&m, step), None);
    }
}

#[test]
fn old_archive_reveal_is_bound_to_the_selected_copy() {
    let game = reach_pick(json!({
        "id":"cohort", "side":"corp", "active":"runner", "clicks":0, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                "hand":["ice_wall"],"discard":[{"id":"ice_wall","faceup":false}],
                "deck":["petty_cash","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"cohort_guidance_program","rezzed":true}]}]
    }));
    let m = Menu::new(&game, Corp).unwrap();
    let mut step = json!({"actor":"corp","kind":"select","purpose":"trash",
        "targets":[{"id":"ice_wall","uid":"archives.1"}]});
    let i = index(&m, step.clone()).unwrap();
    let written = serde_json::to_value(m.record(i).unwrap()).unwrap();
    assert!(written["purpose"].is_null());
    assert_eq!(written["targets"][0]["id"], "ice_wall");
    assert_eq!(index(&m, written), Some(i));
    step["targets"][0] = json!({"id":"ice_wall"});
    assert_eq!(index(&m, step.clone()), None);
    step["targets"][0]["uid"] = json!("hq.1");
    let hand = index(&m, step.clone()).unwrap();
    assert_ne!(hand, i);
    let written = serde_json::to_value(m.record(hand).unwrap()).unwrap();
    assert_eq!(written["purpose"], "trash");
    assert_eq!(index(&m, written), Some(hand));
    step["targets"][0]["uid"] = json!("archives.2");
    assert_eq!(index(&m, step.clone()), None);
    step["targets"][0]["uid"] = json!("archives.1");
    step["source"] = json!({"id":"hedge_fund"});
    assert_eq!(index(&m, step), None);
}

fn drawings(deck: [&str; 3]) -> ManualMatch {
    use super::Side::Runner;
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"draw-subject","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["diesel"],"deck":deck},
        "rig":["find_the_truth"]
    }))
    .unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..24 {
        let g = game.trusted_game();
        let side = g.side;
        let a = game.menu(side);
        if side == Runner && a.iter().any(|x| g.ordered_draw_subject(x).is_some()) {
            assert_eq!(
                a.iter()
                    .filter(|x| g.ordered_draw_subject(x).is_some())
                    .count(),
                3
            );
            return game;
        }
        let index = a
            .iter()
            .position(|x| matches!(x, Action::Play { .. }))
            .or_else(|| a.iter().position(|x| *x == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected draw menu {a:?}"));
        game.apply(side, game.revision(), index).unwrap();
    }
    panic!("no draw choice")
}

#[test]
fn private_draw_triggers_follow_the_authorized_print_through_a_deck_edit() {
    use super::Side::Runner;
    let game = drawings(["corroder", "sure_gamble", "sure_gamble"]);
    let moved = drawings(["sure_gamble", "sure_gamble", "corroder"]);
    let gone = drawings(["sure_gamble", "sure_gamble", "diesel"]);
    let a = Menu::new(&game, Runner).unwrap();
    let b = Menu::new(&moved, Runner).unwrap();
    let c = Menu::new(&gone, Runner).unwrap();
    let mut variants = std::collections::HashSet::new();
    for (i, action) in a.actions().iter().enumerate() {
        let g = game.trusted_game();
        let Some(subject) = g.ordered_draw_card(Runner, action) else {
            continue;
        };
        assert!(g.ordered_draw_card(Corp, action).is_none());
        let step = a.record(i).unwrap();
        let wire = json!(step);
        assert!(!wire.to_string().contains(subject.id.name()));
        assert!(variants.insert(step.variant.clone().unwrap()));
        let j = index(&b, wire).unwrap();
        let next = moved
            .trusted_game()
            .ordered_draw_card(Runner, &b.actions()[j])
            .unwrap();
        assert_eq!(next.id, subject.id);
        let mut reverse = a.actions().to_vec();
        reverse.reverse();
        assert_eq!(
            g.draw_subject(&reverse, action),
            g.draw_subject(a.actions(), action)
        );
        if subject.id.name() == "corroder" {
            assert!(c.index(&step).is_none());
            // Prove the old rank-only selector could follow the wrong print.
            let mut old = step;
            old.variant = a.offer_variant(&old, i);
            assert_eq!(a.index(&old), Some(i));
            let k = b.index(&old).unwrap();
            assert_ne!(
                moved.trusted_game().ordered_draw_subject(&b.actions()[k]),
                Some(subject.id)
            );
        } else {
            assert!(c.index(&step).is_some());
        }
    }
    assert_eq!(variants.len(), 3);

    let keys = a.offer_keys();
    let order = a
        .actions()
        .iter()
        .enumerate()
        .filter_map(|(i, action)| {
            let id = game.trusted_game().ordered_draw_subject(action)?;
            Some((i, id))
        })
        .rev()
        .collect::<Vec<_>>();
    let first = order[0].0;
    let plan = json!({"orderKeys":order.iter().map(|(i,_)| &keys[*i]).collect::<Vec<_>>()});
    let mut ordered = a.record(first).unwrap();
    ordered.bundle =
        Some(super::super::bundle::selected(&a, &keys[first], plan.as_object().unwrap()).unwrap());
    let encoded = json!(ordered);
    assert!(!encoded.to_string().contains("corroder"));
    let recovered: Step = serde_json::from_value(encoded).unwrap();
    let command = recovered.offered(&b).unwrap();
    let (actions, _) = command.group().unwrap();
    let subjects = actions
        .iter()
        .map(|action| moved.trusted_game().ordered_draw_subject(action).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        subjects,
        order.iter().map(|(_, id)| *id).collect::<Vec<_>>()
    );
    assert!(recovered.offered(&c).is_err());
}

#[test]
fn a_deposit_demo_uses_the_answered_amount_and_the_active_source() {
    use super::super::{board, played_move};
    use super::Side::Runner;
    let mut game=ManualMatch::from_puzzle(&json!({
        "id":"deposit","side":"runner","active":"corp","clicks":0,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,"deck":["hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["diesel"]},
        "rig":[{"id":"algo_trading","counters":{"credit":3}}]
    })).unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..32 {
        let g = game.trusted_game();
        let side = g.side;
        let menu = game.menu(side);
        if menu.contains(&Action::Deposit(0)) {
            let offers = Menu::new(&game, Runner).unwrap();
            let view = board::view(&game, Runner);
            for n in [0, 1, 2, 3] {
                let i = menu.iter().position(|a| *a == Action::Deposit(n)).unwrap();
                let mut wire = json!(offers.record(i).unwrap());
                assert_eq!(wire["kind"], "choice");
                assert_eq!(wire["amount"], n);
                assert_eq!(wire["source"]["id"], "algo_trading");
                let restored: Step = serde_json::from_value(wire.clone()).unwrap();
                let chosen = restored.offered(&offers).unwrap();
                let fact = played_move(&game, &view, &wire, &chosen).unwrap();
                assert_eq!(fact["source"], json!({"id":"algo_trading"}));
                assert_eq!(fact["amount"], n);
                assert_eq!(fact["reply"], "deposit");
                assert!(fact.get("instruction").is_none());
                wire["source"]["id"] = json!("daily_casts");
                assert_eq!(index(&offers, wire), None);
            }
            return;
        }
        let i = menu
            .iter()
            .position(|a| {
                g.trigger_part(menu, a)
                    .is_some_and(|(e, _)| e == Some(trace7_rules::Event::FundDeposit))
            })
            .or_else(|| menu.iter().position(|a| *a == Action::EndTurn))
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("no deposit choice");
}

#[test]
fn a_recorded_hook_spends_the_named_copy_and_leaves_the_selected_row() {
    use super::super::{author::encode, with_modes};
    use super::{RunChoice, Side::Runner};
    let encounter = |rig: &[&str]| {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"hooks", "side":"runner", "clicks":4, "target":{"kind":"points"},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["diesel"]},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "rig":rig,"servers":[{"id":"rd","ice":[{"id":"enigma","rezzed":true}]}]
        }))
        .unwrap();
        game.set_priority([true; 2], false, false);
        for _ in 0..40 {
            let side = game.trusted_game().side;
            let menu = game.menu(side);
            if menu
                .iter()
                .any(|a| matches!(a, Action::Encounter(RunChoice::KeepSub { .. })))
            {
                return game;
            }
            let i = menu
                .iter()
                .position(|a| matches!(a,Action::Run(s) if s=="rd"))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
            game.apply(side, game.revision(), i).unwrap();
        }
        panic!("no Hook offer")
    };
    let game = encounter(&["grappling_hook", "grappling_hook"]);
    let changed = encounter(&["grappling_hook"]);
    let menu = Menu::new(&game, Runner).unwrap();
    let after = Menu::new(&changed, Runner).unwrap();
    let view = with_modes(&game, Runner, game.acting_view(Runner).unwrap());
    for (slot, tool) in game.trusted_game().rig.iter().enumerate() {
        let action = Action::Encounter(RunChoice::KeepSub {
            uid: tool.uid,
            except: 1,
        });
        let i = menu.actions().iter().position(|a| *a == action).unwrap();
        let mut wire = json!(menu.record(i).unwrap());
        assert_eq!(wire["effect"], "keep");
        assert_eq!(wire["index"], 1);
        assert_eq!(
            wire["breaker"],
            json!({"id":"grappling_hook","uid":format!("rig.{}",slot+1)})
        );
        // A positional script is still usable. The old verifier can read the
        // new syntax but cannot verify a row, so it must refuse it.
        let mut positional = wire.clone();
        assert!(
            positional
                .as_object_mut()
                .unwrap()
                .remove("variant")
                .is_some()
        );
        let mut legacy = view.clone();
        for row in legacy["actions"].as_array_mut().unwrap() {
            row.as_object_mut().unwrap().remove("variant");
        }
        assert_eq!(encode::record(&legacy, i), Some(positional.clone()));
        assert_eq!(index(&menu, positional), Some(i));
        assert_eq!(
            serde_json::from_value::<Step>(wire.clone())
                .unwrap()
                .resolve(&legacy),
            None
        );
        assert_eq!(index(&menu, wire.clone()), Some(i));
        assert_eq!(index(&after, wire.clone()).is_some(), slot == 0);

        // Old tapes used an ability with a collision selector per row.
        let mut old: Step = serde_json::from_value(json!({
            "actor":"runner","kind":"ability","source":wire["breaker"]
        }))
        .unwrap();
        old.variant = menu.offer_variant(&old, i);
        assert_eq!(menu.index(&old), Some(i));

        wire.as_object_mut().unwrap().remove("breaker");
        assert_eq!(index(&menu, wire), None);
        let mut branch = game.clone();
        branch.apply(Runner, branch.revision(), i).unwrap();
        let g = branch.trusted_game();
        assert!(g.runner.discard.iter().any(|p| p.uid == tool.uid));
        assert_eq!(g.rig.len(), 1);
        let rows = &g.run.as_ref().unwrap().subs;
        assert!(rows[0].broken);
        assert!(!rows[1].broken);
    }
}

#[test]
fn a_temporary_access_ice_uses_its_encounter_slot_without_linking_the_deck_copy() {
    use super::{RunChoice, Side::Runner};
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"echo", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["diesel"]},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["chrysalis","hedge_fund"]}
    })).unwrap();
    game.set_priority([true; 2], false, false);
    let physical = game.trusted_game().corp.deck[0].uid;
    for _ in 0..40 {
        let g = game.trusted_game();
        if g.side == Runner
            && let Some(copy) = g.run.as_ref().and_then(|r| r.temporary_ice())
        {
            let menu = Menu::new(&game, Runner).unwrap();
            let ice = menu.visible_print(&g.handle(copy)).unwrap();
            assert_eq!(ice.uid.as_deref(), Some("encounter.1"));
            assert!(menu.public_card(&ice, copy.uid));
            assert!(!menu.public_card(&ice, physical));
            return;
        }
        let menu = game.menu(g.side);
        let i = menu
            .iter()
            .position(|a| matches!(a, Action::Run(s) if s=="rd"))
            .or_else(|| {
                menu.iter().position(|a| {
                    matches!(a, Action::Continue | Action::Encounter(RunChoice::Central))
                })
            })
            .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
        game.apply(g.side, game.revision(), i).unwrap();
    }
    panic!("no temporary encounter")
}

fn eli(rezzed: bool, deck: &[&str], fire: bool) -> ManualMatch {
    use super::RunChoice;
    use trace7_live::manual::CorpChoice;
    let target = if fire {
        Action::CorpChoice(CorpChoice::Subroutine(0))
    } else {
        Action::Encounter(RunChoice::ClickBreak(1))
    };
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"prefix", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":deck},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "rig":["grappling_hook"], "servers":[{"id":"rd",
            "ice":[{"id":"eli_1_0","rezzed":true}],
            "root":[{"id":"warden_fatuma","rezzed":rezzed},{"id":"zato_city_grid","rezzed":fire}]}]
    }))
    .unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..40 {
        let side = game.trusted_game().side;
        let actions = game.menu(side);
        if actions.contains(&target) {
            return game;
        }
        let i = actions
            .iter()
            .position(|a| matches!(a, Action::Run(s) if s=="rd"))
            .or_else(|| actions.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected menu {actions:?}"));
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("no {target:?}")
}

#[test]
fn a_recorded_fire_cannot_replace_click_loss_with_end_the_run() {
    use trace7_live::manual::CorpChoice;
    let mut game = eli(true, &["diesel"], true);
    let mut lost = eli(false, &["diesel"], true);
    let menu = Menu::new(&game, Corp).unwrap();
    let fire = Action::CorpChoice(CorpChoice::Subroutine(0));
    let i = menu.actions().iter().position(|a| *a == fire).unwrap();
    let mut exact = menu.record(i).unwrap();
    assert!(exact.selection(&lost).is_err());
    for (current, grant) in [(&mut game, true), (&mut lost, false)] {
        if !grant {
            // A positional instruction deliberately follows the current row.
            assert!(exact.variant.take().is_some());
        }
        let clicks = current.trusted_game().runner.clicks;
        exact
            .selection(current)
            .unwrap()
            .apply(current, Corp)
            .unwrap();
        let pay = current
            .menu(Corp)
            .iter()
            .position(|a| *a == Action::Answer(true))
            .unwrap();
        current.apply(Corp, current.revision(), pay).unwrap();
        let g = current.trusted_game();
        assert_eq!(g.run.is_some(), grant);
        assert_eq!(g.runner.clicks, if grant { clicks - 1 } else { clicks });
        assert!(g.corp.discard.iter().any(|p| p.id.name() == "eli_1_0"));
    }
}

#[test]
fn a_granted_prefix_cannot_become_a_printed_row_even_at_the_same_price() {
    use super::{RunChoice, Side::Runner};
    let game = eli(true, &["diesel"], false);
    // Registration assigns physical ids in print order. Carmen sorts
    // before the Hook, so adding it really does shift the source.
    let shifted = eli(true, &["diesel", "carmen"], false);
    let lost = eli(false, &["diesel"], false);
    assert_ne!(
        game.trusted_game().rig[0].uid,
        shifted.trusted_game().rig[0].uid
    );
    let menu = Menu::new(&game, Runner).unwrap();
    let rebuilt = Menu::new(&shifted, Runner).unwrap();
    let changed = Menu::new(&lost, Runner).unwrap();
    let ice = &menu.seat.run.as_ref().unwrap().ice.as_ref().unwrap().uid;
    let click = menu
        .actions()
        .iter()
        .position(|a| *a == Action::Encounter(RunChoice::ClickBreak(1)))
        .unwrap();
    let hook = menu
        .actions()
        .iter()
        .position(|a| matches!(a, Action::Encounter(RunChoice::KeepSub { except: 0, .. })))
        .unwrap();
    let cost = menu.partial_break(click, ice, vec![0]).unwrap();
    assert_eq!(cost.clicks, Some(1));
    let mut batched = game.clone();
    let mut direct = game.clone();
    let clicks = game.trusted_game().runner.clicks;
    cost.selection(&batched)
        .unwrap()
        .apply(&mut batched, Runner)
        .unwrap();
    direct.apply(Runner, direct.revision(), click).unwrap();
    let select = direct
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::Encounter(RunChoice::Sub(0)))
        .unwrap();
    let row = Menu::new(&direct, Runner).unwrap().record(select).unwrap();
    row.selection(&direct)
        .unwrap()
        .apply(&mut direct, Runner)
        .unwrap();
    for seat in [Runner, Corp] {
        assert_eq!(direct.view(seat), batched.view(seat));
    }
    let after = batched.trusted_game();
    assert_eq!(after.runner.clicks, clicks - 1);
    assert_eq!(
        after
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>(),
        [true, false, false]
    );
    let mut raised = json!(cost);
    raised["clicks"] = 2.into();
    assert_eq!(index(&menu, raised), None);
    for (mut step, expected) in [(cost, click), (menu.record(hook).unwrap(), hook)] {
        assert_eq!(menu.index(&step), Some(expected));
        assert!(rebuilt.index(&step).is_some());
        assert_eq!(changed.index(&step), None);
        // Deliberately positional lines still choose the first eligible row.
        assert!(step.variant.take().is_some());
        assert!(changed.index(&step).is_some());
    }
    let mut played = shifted.clone();
    let key = rebuilt.index(&menu.record(hook).unwrap()).unwrap();
    played.apply(Runner, played.revision(), key).unwrap();
    let g = played.trusted_game();
    assert_eq!(
        g.runner
            .discard
            .iter()
            .filter(|c| c.id.name() == "grappling_hook")
            .count(),
        1
    );
    assert_eq!(
        g.run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .map(|r| r.broken)
            .collect::<Vec<_>>(),
        [false, true, true]
    );
}

#[test]
fn ranking_a_row_cannot_be_replayed_as_a_break_or_firing() {
    use trace7_live::manual::{RowOperation, Side::Runner};
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"rank", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"hand":["diesel"]},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "rig":["street_magic"],"servers":[{"id":"rd","ice":[{"id":"heimdall_1_0","rezzed":true}]}]
    }))
    .unwrap();
    game.set_priority([true; 2], false, false);
    let mut ranks = [1, 0].into_iter();
    for _ in 0..40 {
        let g = game.trusted_game();
        if ranks.len() == 0 && g.run.is_none() {
            assert_eq!(g.runner.hand.len(), 1);
            return;
        }
        let side = g.side;
        let actions = game.menu(side);
        let index = if actions.iter().any(|a| {
            g.row_choice(a)
                .is_some_and(|p| p.operation == RowOperation::Order)
        }) {
            assert_eq!(side, Runner);
            let row = ranks.next().unwrap();
            let menu = Menu::new(&game, side).unwrap();
            let i = actions
                .iter()
                .position(|a| g.row_choice(a).is_some_and(|p| p.index == row))
                .unwrap();
            let step = menu.record(i).unwrap();
            let mut saved = serde_json::to_value(&step).unwrap();
            assert_eq!(saved["effect"], "order");
            assert_eq!(saved["index"], row);
            let old = json!({"kind":"choice","actor":"runner","amount":row});
            assert_eq!(index(&menu, old), Some(i));
            for (op, expected) in [("order", Some(i)), ("break", None), ("fire", None)] {
                saved["effect"] = op.into();
                let read: Step = serde_json::from_value(saved.clone()).unwrap();
                assert_eq!(menu.index(&read), expected);
            }
            i
        } else {
            actions
                .iter()
                .position(|a| matches!(a, Action::Run(s) if s=="rd"))
                .or_else(|| actions.iter().position(|a| *a == Action::Continue))
                .unwrap()
        };
        game.apply(side, game.revision(), index).unwrap();
    }
    panic!("order did not resolve")
}

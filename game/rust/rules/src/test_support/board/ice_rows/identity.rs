//! Printed and granted subroutines, their sources and the scope of
//! declarations. Mirrors tests/engine/iceIdentityAudit.test.ts.
use super::windows::{boosted, in_pile, offered};
use super::*;
use crate::{Kind, Occurrence, corp_extra::orders, run::Choice, view};
use trace7_cards::ice::Alternative;

const THUNDERBOLT: &str = "thunderbolt_armaments_peace_through_power";

fn enter(g: &mut Game, select: impl FnMut(&Game, &[Action]) -> Option<Action>) {
    approach(g, "hq");
    drive(g, |g| at(g, Window::EncounterIce), select);
}

#[track_caller]
fn break_rows(g: &mut Game, tool: Uid, rows: &[usize]) {
    let action = offered(g, tool).unwrap_or_else(|| panic!("{:?}", g.actions()));
    let ice = g.run.as_ref().unwrap().ice.unwrap();
    g.apply_break(action, &g.uid(ice), rows.to_vec()).unwrap();
    play(g, |_, _| None);
    for (i, s) in g.run.as_ref().unwrap().subs.iter().enumerate() {
        assert_eq!(s.broken, rows.contains(&i));
        assert_eq!(s.by, rows.contains(&i).then_some(tool));
    }
}

#[test]
fn tsarevna_limits_printed_rows_and_permits_the_extra_thunderbolt_row() {
    let mut g = table();
    g.corp.identity.id = id(THUNDERBOLT).unwrap();
    let tool = put(&mut g, "carmen", "");
    let ice = put(&mut g, "unsmiling_tsarevna", "hq");
    g.begin_recording();
    enter(&mut g, |_, menu| {
        menu.iter()
            .find(|a| {
                matches!(a, Action::Rez { uid, .. } if *uid == ice) || **a == Action::Answer(true)
            })
            .cloned()
    });
    assert_eq!(g.run.as_ref().unwrap().subs.len(), 4);
    let limit = g.break_limits(tool);
    assert_eq!((limit.printed, limit.total), (1, 2));
    boosted(&mut g, tool);
    break_rows(&mut g, tool, &[0, 3]);
}

#[test]
fn anvil_locks_only_printed_rows_and_the_runner_trashes_their_own_resource() {
    let mut g = table();
    let ice = rez(&mut g, "anvil", "hq");
    let payment = put(&mut g, "palisade", "rd");
    let extra = put(&mut g, "stick_and_poke", "");
    let tool = put(&mut g, "unity", "");
    enter(&mut g, |_, m| {
        m.contains(&Action::Select(payment))
            .then_some(Action::Select(payment))
    });
    assert!(in_pile(&g.corp.discard, payment));
    assert!(g.public_piece(payment).is_none());
    let limit = g.break_limits(tool);
    assert_eq!((limit.printed, limit.total), (0, 1));
    boosted(&mut g, tool);
    break_rows(&mut g, tool, &[0]);
    fire(&mut g, ice, 2);
    play(&mut g, |g, m| {
        assert_eq!(g.side, Runner);
        m.iter()
            .find(|a| matches!(a, Action::Select(uid) if *uid == extra))
            .cloned()
    });
    assert!(in_pile(&g.runner.discard, extra));
    assert_eq!(g.runner_state.this_turn.trashed_own, Some(g.serial));
}

#[test]
fn gold_farmer_charges_and_rewards_gamenet_only_for_the_two_printed_rows() {
    let mut g = table();
    g.corp.identity.id = id("gamenet_where_dreams_are_real").unwrap();
    rez(&mut g, "gold_farmer", "hq");
    let tool = put(&mut g, "gauss", "");
    put(&mut g, "stick_and_poke", "");
    enter(&mut g, |_, _| None);
    boosted(&mut g, tool);
    let rows = &g.run.as_ref().unwrap().subs;
    assert!(rows[0].granted);
    assert_eq!(rows.len(), 3);
    let (pool, corp) = (g.runner.credits, g.corp.credits);
    let price = run::break_plan(&g, tool).unwrap().price;
    break_rows(&mut g, tool, &[0, 1, 2]);
    // The isolated reference calls breakSubs directly, without paying the
    // interface. The legal activation here additionally pays for each row.
    assert_eq!(g.runner.credits + 3 * price, pool - 2);
    assert_eq!(g.corp.credits, corp + 2);
}

#[test]
fn each_hardware_declaration_is_journaled_and_visible_before_the_first_arrow() {
    for print in ["saisentan", "engram_flush"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        g.begin_recording();
        let choice = Action::CorpChoice(orders::Choice::Type(Kind::Hardware));
        enter(&mut g, |_, a| a.contains(&choice).then(|| choice.clone()));
        assert!(g.run.as_ref().unwrap().subs.iter().all(|s| !s.fired));
        let v = view::view(&g, Runner, &g.actions());
        let which = v["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["source"] == g.uid(ice))
            .unwrap();
        assert_eq!(which["valueMessage"]["key"], "hardware");
        let e = g.activity().events.last().unwrap();
        assert!(matches!(e.fact, Occurrence::TypeChosen(Kind::Hardware)));
        assert_eq!(e.origin.cause.source().unwrap().uid, ice);
    }
}

#[test]
fn bloop_only_an_all_costs_waiver_bypasses_the_additional_rez_cost() {
    let mut g = table();
    let ice = put(&mut g, "bloop", "rd");
    assert_eq!(g.discounted_rez_cost(piece(&g, ice), 999), None);
    assert!(!piece(&g, ice).rezzed);
    pay_rez(&mut g, ice, 0);
}

#[test]
fn colossus_selects_both_members_of_a_single_trash_before_removing_either() {
    let mut g = table();
    let ice = rez(&mut g, "colossus", "hq");
    g.piece_mut(ice).unwrap().advancement = 3;
    let program = put(&mut g, "cleaver", "");
    let resource = put(&mut g, "penumbral_toolkit", "");
    encounter(&mut g, ice);
    g.begin_recording();
    fire(&mut g, ice, 1);
    let mut picks = vec![];
    play(&mut g, |g, menu| {
        assert!(in_pile(&g.rig, program) && in_pile(&g.rig, resource));
        let Action::Select(uid) = menu[0] else {
            panic!("{menu:?}")
        };
        picks.push(uid);
        None
    });
    assert_eq!(picks, [program, resource]);
    assert!(in_pile(&g.runner.discard, program) && in_pile(&g.runner.discard, resource));
    let events: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, Occurrence::Trash { .. }))
        .collect();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].origin, events[1].origin);
}

#[test]
fn damage_as_a_cost_bypasses_airblade_without_rewarding_au_co() {
    for (print, n) in [("cloud_eater", 3), ("seraph", 2)] {
        let mut g = table();
        g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
        rez(&mut g, print, "hq");
        let tool = put(&mut g, "airbladex_jsrf_ed", "");
        for _ in 0..4 {
            add(&mut g, "sure_gamble");
        }
        let cost = Action::Encounter(Choice::Alternative(Alternative::PayNet(n)));
        let mut paid = false;
        let mut select = |_: &Game, m: &[Action]| {
            if m.contains(&cost) {
                paid = true;
                return Some(cost.clone());
            }
            assert!(!paid || m.contains(&Action::Continue), "{m:?}");
            m.contains(&Action::Answer(false))
                .then_some(Action::Answer(false))
        };
        enter(&mut g, &mut select);
        // One of these instructions resolves on encounter end.
        for row in &mut g.run.as_mut().unwrap().subs {
            row.broken = true;
        }
        drive(
            &mut g,
            |g| at(g, Window::Movement) || at(g, Window::ApproachServer),
            select,
        );
        assert!(paid, "{print}");
        assert_eq!(piece(&g, tool).power, 3);
        assert_eq!(g.runner.hand.len(), 4 - usize::from(n));
        assert_eq!(g.corp.identity.power, 0);
    }
}

#[test]
fn printed_fixed_price_interfaces_match_their_type_and_charge_once_for_the_last_rows() {
    // Read the same printed clauses as iceIdentityAudit.test.ts:216. Never
    // infer the expected price or interface from the implementation under test.
    let mut tested = 0;
    for card in trace7_catalog::all() {
        let text = &card.text;
        if text.matches("Interface →").count() != 1
            || text.contains("can only interface")
            || text.contains("instead break")
        {
            continue;
        }
        let Some((fee, tail)) = text
            .split_once("Interface → ")
            .and_then(|(_, s)| s.split_once("[credit]: Break "))
        else {
            continue;
        };
        let Some((n, tail)) = tail.strip_prefix("up to ").unwrap_or(tail).split_once(' ') else {
            continue;
        };
        let Some((kind, _)) = tail.split_once(" subroutine") else {
            continue;
        };
        if !matches!(kind, "barrier" | "code gate" | "sentry") {
            continue;
        }
        let (Ok(fee), Ok(n)) = (fee.parse::<i16>(), n.parse::<usize>()) else {
            continue;
        };
        tested += 1;
        for (ice_type, print) in [
            ("barrier", "boto"),
            ("code gate", "attini"),
            ("sentry", "lionsmane"),
        ] {
            let mut g = table();
            let tool = put(&mut g, &card.id, "");
            let ice = rez(&mut g, print, "hq");
            encounter(&mut g, ice);
            let diff = run::strength(&g, ice).unwrap() - run::strength(&g, tool).unwrap();
            if diff > 0 {
                g.run
                    .as_mut()
                    .unwrap()
                    .break_history_mut()
                    .strengthen(tool, diff)
                    .unwrap();
            }
            let action = offered(&g, tool);
            if kind != ice_type {
                assert!(action.is_none(), "{} vs {ice_type}", card.id);
                continue;
            }
            let a = action.unwrap_or_else(|| panic!("{} vs {print}: {:?}", card.id, g.actions()));
            let q = view::action(&g, &a);
            assert_eq!(q["breakQuote"]["per"], n, "{}: {q}", card.id);
            let count = g.run.as_ref().unwrap().subs.len();
            let pool = g.runner.credits;
            break_rows(
                &mut g,
                tool,
                &(count.saturating_sub(n)..count).collect::<Vec<_>>(),
            );
            assert_eq!(g.runner.credits, pool - fee, "{}", card.id);
            if text.contains("Spend credits only from stealth") {
                continue;
            }
            let Some((price, gain)) = text.lines().find_map(|s| {
                let (price, s) = s.split_once("[credit]: +")?;
                Some((
                    price.parse::<i16>().ok()?,
                    s.split_once(" strength.")?.0.parse::<i16>().ok()?,
                ))
            }) else {
                continue;
            };
            let base = run::strength(&g, tool).unwrap();
            let pool = g.runner.credits;
            let pump = Action::Encounter(Choice::Pump {
                uid: tool,
                cost: price,
                amount: gain,
            });
            assert!(
                g.actions().contains(&pump),
                "{}: {:?}",
                card.id,
                g.actions()
            );
            g.apply(pump).unwrap();
            play(&mut g, |_, _| None);
            assert_eq!(run::strength(&g, tool), Some(base + gain), "{}", card.id);
            assert_eq!(g.runner.credits, pool - price, "{}", card.id);
        }
    }
    assert_eq!(tested, 88);
}

fn check_gap(g: &Game, tool: Uid, ice: Uid, strength: i16, sources: &[&str]) {
    assert_eq!(run::strength(g, ice), Some(strength));
    let hint = view::strength_requirement(g, piece(g, ice), piece(g, tool), strength);
    let gap = serde_json::json!({"key":"Requires strength {0}.","args":{"0":strength}});
    let [first, others @ ..] = sources else {
        assert_eq!(hint, gap);
        return;
    };
    let args = &hint["args"];
    assert_eq!(hint["key"], "@join");
    assert_eq!(args["1"], gap);
    assert_eq!(args["separator"], "\n");
    let title = |print: &str| view::printed_title(id(print).unwrap());
    if others.is_empty() {
        assert_eq!(args["0"], title(first));
    } else {
        let names = &args["0"]["args"];
        assert_eq!(names["separator"], " + ");
        assert_eq!(names.as_object().unwrap().len(), sources.len() + 1);
        for (i, s) in sources.iter().enumerate() {
            assert_eq!(names[i.to_string()], title(s));
        }
    }
}

#[test]
fn tributary_and_ezam_keep_their_original_ice_and_sources_after_leaving_play() {
    let mut g = table();
    let tool = put(&mut g, "cleaver", "");
    let before = rez(&mut g, "palisade", "hq");
    let a = rez(&mut g, "tributary", "rd");
    let b = rez(&mut g, "ezam", "archives");
    encounter(&mut g, before);
    g.begin_recording();
    for src in [a, b] {
        fire(&mut g, src, 1);
        play(&mut g, |_, _| None);
    }
    for src in [a, b] {
        g.trash(src).unwrap();
    }
    let after = rez(&mut g, "palisade", "rd");
    let base = run::strength(&g, after).unwrap();
    g = restore(&g);
    check_gap(&g, tool, before, base + 3, &["tributary", "ezam"]);
    g.run.as_mut().unwrap().ice = Some(after);
    check_gap(&g, tool, after, base, &[]);
    g.run = None;
    assert_eq!(run::strength(&g, before), run::strength(&g, after));
}

#[test]
fn strength_hint_deduplicates_repeated_run_effects_and_drops_expired_live_modifiers() {
    let mut g = table();
    let ice = rez(&mut g, "palisade", "hq");
    let source = rez(&mut g, "tributary", "hq");
    let rime = rez(&mut g, "rime", "hq");
    let tool = put(&mut g, "cleaver", "");
    encounter(&mut g, ice);
    g.begin_recording();
    for _ in 0..2 {
        fire(&mut g, source, 1);
        play(&mut g, |_, _| None);
    }
    g.trash(source).unwrap();
    check_gap(&g, tool, ice, 7, &["tributary", "rime"]);
    assert!(
        view::view(&g, Runner, &g.actions())
            .get("choices")
            .is_none()
    );
    g.trash(rime).unwrap();
    check_gap(&g, tool, ice, 6, &["tributary"]);
}

#[test]
fn send_a_message_can_rez_a_hosted_bioroid_without_making_it_a_protector() {
    let mut g = table();
    let center = rez(&mut g, "awakening_center", "rd");
    let host = format!("host/{}", g.uid(center));
    let ice = put(&mut g, "viktor_1_0", &host);
    let agenda = put(&mut g, "send_a_message", "new");
    g.piece_mut(agenda).unwrap().advancement = 5;
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
    g.corp.credits = 0;
    g.corp_apply(Action::Score(agenda)).unwrap();
    g.settle().unwrap();
    for take in [false, true] {
        let mut branch = restore(&g);
        let answer = if take {
            Action::Select(ice)
        } else {
            Action::Answer(false)
        };
        assert!(branch.actions().contains(&answer));
        branch.apply(answer).unwrap();
        assert_eq!(piece(&branch, ice).rezzed, take);
        assert_eq!(piece(&branch, ice).host, Some(center));
        assert!(branch.server("rd").unwrap().ice.is_empty());
        assert_eq!(branch.corp.credits, 0);
    }
}

#[test]
fn brasilia_can_derez_a_hosted_donor_or_decline_after_reopen() {
    let mut g = table();
    let center = rez(&mut g, "awakening_center", "rd");
    let host = format!("host/{}", g.uid(center));
    let donor = rez(&mut g, "viktor_1_0", &host);
    let hidden = put(&mut g, "eli_1_0", &host);
    let grid = rez(&mut g, "brasilia_government_grid", "hq");
    let ice = put(&mut g, "tithe", "hq");
    approach(&mut g, "hq");
    g.rez(ice, 0).unwrap();
    g.settle().unwrap();
    let menu = g.actions();
    assert!(menu.contains(&Action::Select(donor)));
    assert!(menu.contains(&Action::Answer(false)));
    assert!(!menu.contains(&Action::Select(hidden)));
    assert!(!menu.contains(&Action::Select(ice)));
    for take in [false, true] {
        let mut branch = restore(&g);
        branch
            .apply(if take {
                Action::Select(donor)
            } else {
                Action::Answer(false)
            })
            .unwrap();
        let base = piece(&branch, ice).id.card().strength.unwrap();
        assert_eq!(
            run::strength(&branch, ice),
            Some(base + if take { 3 } else { 0 })
        );
        assert_eq!(piece(&branch, grid).used == Some(branch.serial), take);
        assert_eq!(piece(&branch, donor).rezzed, !take);
        assert_eq!(piece(&branch, donor).host, Some(center));
        assert!(!piece(&branch, hidden).rezzed);
        assert!(branch.server("rd").unwrap().ice.is_empty());
    }
}

#[test]
fn brasilia_and_thunderbolt_strength_and_the_granted_arrow_expire_with_the_run() {
    for order in [THUNDERBOLT, "brasilia_government_grid"] {
        let mut g = table();
        g.corp.identity.id = id(THUNDERBOLT).unwrap();
        let grid = rez(&mut g, "brasilia_government_grid", "hq");
        let other = rez(&mut g, "palisade", "rd");
        let ice = put(&mut g, "tithe", "hq");
        let eligible = |g: &Game, source| {
            g.matches_subject(piece(g, source), crate::Event::IceRezzed, Some(ice))
        };
        for source in [g.corp.identity.uid, grid] {
            assert!(!eligible(&g, source));
        }
        approach(&mut g, "hq");
        for source in [g.corp.identity.uid, grid] {
            assert!(eligible(&g, source));
        }
        g.begin_recording();
        g.rez(ice, 0).unwrap();
        play(&mut g, |g, menu| {
            let first = if order == THUNDERBOLT {
                g.corp.identity.uid
            } else {
                grid
            };
            [Action::Select(first), Action::Select(other)]
                .into_iter()
                .find(|a| menu.contains(a))
        });
        let bonuses: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| {
                let Occurrence::IceStrengthThisRun {
                    ice: boosted,
                    amount,
                    extra_row,
                } = e.fact
                else {
                    return None;
                };
                assert_eq!(boosted.uid, ice);
                assert_eq!(amount, if extra_row { 1 } else { 3 });
                Some(e.origin.cause.source().unwrap().print.name())
            })
            .collect();
        assert_eq!(bonuses.len(), 2);
        assert_eq!(bonuses[0], order);
        assert!(!piece(&g, other).rezzed);
        let base = piece(&g, ice).id.card().strength.unwrap();
        assert_eq!(run::strength(&g, ice), Some(base + 4));
        g.trash(grid).unwrap();
        g = restore(&g);
        let row = run::live_subroutines(&g, piece(&g, ice)).nth(2).unwrap();
        assert!(
            matches!(row.label, trace7_cards::ice::RowLabel::GrantedBy(by, _) if by.name()==THUNDERBOLT)
        );
        fire(&mut g, ice, 2);
        play(&mut g, |_, _| None);
        assert!(ended(&g));
        assert!(!eligible(&g, g.corp.identity.uid));
        g.run = None;
        assert_eq!(run::strength(&g, ice), Some(base));
        assert_eq!(run::live_subroutines(&g, piece(&g, ice)).count(), 2);
    }
}

#[test]
fn a_strength_reward_waits_for_the_reaction_to_its_trash_cost() {
    let mut g = table();
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let paid = rez(&mut g, "f2p", "rd");
    let ice = put(&mut g, "stavka", "hq");
    g.corp.deck[0].id = id("ice_wall").unwrap();
    approach(&mut g, "hq");
    g.rez(ice, 0).unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(paid)).unwrap();
    assert!(in_pile(&g.corp.discard, paid));
    let mut legacy = g.clone();
    legacy
        .queue
        .iter_mut()
        .find_map(|task| match task {
            crate::effects::Task::StrengthenIce { bound, .. } => bound.take(),
            _ => None,
        })
        .unwrap();
    for mut original in [restore(&legacy), restore(&g), g] {
        assert_eq!(run::strength(&original, ice), Some(2));
        // At the real payment pause, isolate two ways the reward can
        // expire. The already trashed card stays paid in both cases.
        let mut replaced = original.clone();
        let mut copy = replaced.take(ice).unwrap();
        replaced.begin_corp_installation(&mut copy);
        copy.rezzed = true;
        replaced.server_mut("rd").unwrap().ice.push(copy);
        let mut later = original.clone();
        let owner = later.open_attack().unwrap();
        later.run.as_mut().unwrap().owner = owner;
        for mut expired in [restore(&replaced), replaced, restore(&later), later] {
            expired.apply(Action::Answer(false)).unwrap();
            assert_eq!(run::strength(&expired, ice), Some(2));
            assert!(in_pile(&expired.corp.discard, paid));
            assert_eq!(expired.corp.credits, original.corp.credits);
        }
        original.apply(Action::Answer(false)).unwrap();
        assert_eq!(run::strength(&original, ice), Some(7));
    }
}

#[test]
fn the_active_runner_can_answer_a_damage_reaction_before_the_corp_earns_its_counter() {
    let mut g = table();
    g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
    let ice = put(&mut g, "anemone", "hq");
    let cost = add(&mut g, "hedge_fund");
    add(&mut g, "steelskin_scarring");
    add(&mut g, "sure_gamble");
    approach(&mut g, "hq");
    g.rez(ice, 0).unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(cost)).unwrap();
    assert_eq!(g.side, Runner);
    let mut g = restore(&g);
    assert!(g.runner.hand.is_empty());
    assert_eq!(g.corp.identity.power, 1);
    play(&mut g, |_, m| m.first().cloned());
    assert_eq!(g.corp.identity.power, 2);
}

#[test]
fn an_optional_hq_trash_without_a_payment_target_returns_to_run_priority() {
    for name in ["hafrun", "anemone"] {
        let mut g = table();
        let ice = put(&mut g, name, "hq");
        let tool = put(&mut g, "cleaver", "");
        approach(&mut g, "hq");
        assert!(g.corp.hand.is_empty());
        g.rez(ice, 0).unwrap();
        g.settle().unwrap();
        assert!(matches!(g.phase, Phase::Run), "{:?}", g.actions());
        assert!(g.run.as_ref().unwrap().break_lock(tool).is_none());
        assert!(g.corp.discard.is_empty());
        assert!(!g.is_finished());
    }
}

fn hafrun(hidden: bool) -> (Game, Uid, Uid, Uid, Uid) {
    let mut g = table();
    g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
    let ice = put(&mut g, "hafrun", "hq");
    let barrier = rez(&mut g, "palisade", "rd");
    let tool = put(&mut g, "cleaver", "");
    g.piece_mut(tool).unwrap().faceup = !hidden;
    let cost = add(
        &mut g,
        if hidden {
            "offworld_office"
        } else {
            "hedge_fund"
        },
    );
    approach(&mut g, "hq");
    g.begin_recording();
    g.rez(ice, 0).unwrap();
    let mut targeted = false;
    play(&mut g, |g, m| {
        if m.contains(&Action::Select(tool)) {
            let saved = restore(g);
            assert_eq!(saved.corp.identity.power, 1);
            assert!(in_pile(&saved.corp.discard, cost));
            targeted = true;
        }
        [
            Action::Select(cost),
            Action::Select(tool),
            Action::Answer(true),
        ]
        .into_iter()
        .find(|a| m.contains(a))
    });
    assert!(targeted);
    assert_eq!(g.corp.identity.power, 1);
    assert!(in_pile(&g.corp.discard, cost));
    assert!(g.run.as_ref().unwrap().break_lock(tool).is_some());
    (g, ice, barrier, tool, cost)
}

fn observed_break_locks(g: &Game) -> Vec<String> {
    g.observe(g.side, &[]).unwrap().run.unwrap().break_locks
}

#[test]
fn hafrun_lock_survives_the_source_but_not_the_next_run() {
    let (mut g, ice, barrier, tool, _) = hafrun(false);
    g.trash(ice).unwrap();
    g = restore(&g);
    assert!(g.run.as_ref().unwrap().break_lock(tool).is_some());
    assert_eq!(observed_break_locks(&g), [g.handle(g.piece(tool).unwrap())]);
    g.run = None;
    encounter(&mut g, barrier);
    assert!(observed_break_locks(&g).is_empty());
    boosted(&mut g, tool);
    break_rows(&mut g, tool, &[0]);
}

#[test]
fn hafrun_facedown_targets_and_hq_costs_stay_private() {
    let (g, _, _, tool, cost) = hafrun(true);
    assert!(g.public_piece(tool).is_none());
    assert!(g.public_piece(cost).is_none());
    assert!(observed_break_locks(&g).is_empty());
}

#[test]
fn hafrun_smart_target_waits_for_the_hq_payment_and_respects_multiple_choices() {
    for second in [false, true] {
        let mut g = table();
        let ice = put(&mut g, "hafrun", "hq");
        let target = put(&mut g, "cleaver", "");
        if second {
            put(&mut g, "unity", "");
        }
        let cost = add(&mut g, "hedge_fund");
        approach(&mut g, "hq");
        g.rez(ice, 0).unwrap();
        g.settle().unwrap();
        let mut smart = restore(&g);
        smart.manual_windows[Corp as usize] = false;
        let options = smart.resolve_forced().unwrap();
        assert!(options.contains(&Action::Answer(false)));
        assert!(options.contains(&Action::Select(cost)));
        assert!(smart.corp.discard.is_empty());
        let mut declined = restore(&smart);
        declined.apply(Action::Answer(false)).unwrap();
        assert!(declined.corp.discard.is_empty());
        assert!(declined.run.as_ref().unwrap().break_lock(target).is_none());

        let manual = g.apply_and_offer(Action::Select(cost)).unwrap();
        let offered = smart.apply_and_offer(Action::Select(cost)).unwrap();
        assert!(manual.contains(&Action::Select(target)));
        if second {
            assert_eq!(offered, manual);
            assert!(smart.run.as_ref().unwrap().break_lock(target).is_none());
        } else {
            let after = g.apply_and_offer(Action::Select(target)).unwrap();
            assert_eq!(offered, after);
            assert!(smart.run.as_ref().unwrap().break_lock(target).is_some());
        }
        assert!(in_pile(&smart.corp.discard, cost));
    }
}

#[test]
fn colossus_keeps_both_targets_installed_through_protection_and_restore() {
    use crate::runner::Choice::{Pass, Pick};
    for protect in [true, false] {
        let mut g = table();
        let ice = rez(&mut g, "colossus", "hq");
        g.piece_mut(ice).unwrap().advancement = 3;
        let program = put(&mut g, "cleaver", "");
        let hidden = put(&mut g, "unity", "");
        g.piece_mut(hidden).unwrap().faceup = false;
        let resource = put(&mut g, "penumbral_toolkit", "");
        let shield = put(&mut g, "sacrificial_construct", "");
        encounter(&mut g, ice);
        fire(&mut g, ice, 1);
        assert_eq!(g.actions(), [Action::Select(program)]);
        g.apply(Action::Select(program)).unwrap();
        g.apply(Action::Select(resource)).unwrap();
        g = restore(&g);
        assert!(in_pile(&g.rig, program) && in_pile(&g.rig, resource));
        g.apply(Action::Runner(if protect { Pick(program) } else { Pass }))
            .unwrap();
        play(&mut g, |_, _| None);
        assert!(in_pile(&g.rig, hidden));
        assert!(in_pile(&g.runner.discard, resource));
        assert_eq!(in_pile(&g.runner.discard, program), !protect);
        assert_eq!(in_pile(&g.runner.discard, shield), protect);
    }
}

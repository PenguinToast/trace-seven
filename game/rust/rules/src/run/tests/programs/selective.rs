//! Native counterparts to tests/engine/selectiveBreak.test.ts. The fixture
//! installs use real physical cards, including both copies of identical rows.
use super::plans::{broken, check_activations, decline_damage, quote};
use super::*;
use crate::Occurrence;
use runner::Choice::{Amount, Pick};
use serde_json::Value;

fn position(ice: &str, rig: &[&str], credits: i16) -> (Game, Uid, Vec<Uid>) {
    let mut g = table();
    g.runner.credits = credits;
    g.runner.clicks = 3;
    let ice = install(&mut g, ice);
    let rig = rig.iter().map(|print| install(&mut g, print)).collect();
    (g, ice, rig)
}

pub(super) fn begin(g: &mut Game, interrupt: bool, shackleton: bool) {
    if interrupt {
        install(g, "interrupt_0");
    }
    if shackleton {
        install(g, "shackleton_grid");
        g.manual_funding[Runner as usize] = true;
        let print = &mut g.runner.hand[0];
        print.id = id("overclock").unwrap();
        let uid = print.uid;
        g.apply(Action::Play { uid, cost: 1 }).unwrap();
        if g.run.is_none() {
            g.apply(Action::Runner(runner::Choice::Run("hq".into())))
                .unwrap();
        }
        pass(g, Window::EncounterIce);
    } else {
        if interrupt {
            install(g, "midway_station_grid");
        }
        encounter(g, "hq");
    }
    if interrupt {
        pass(g, Window::Movement);
        pass(g, Window::EncounterIce);
        assert_eq!(active(g).unwrap().run_effects().breaker_tax, 2);
    }
    g.begin_recording();
}

fn offered(g: &Game, predicate: impl Fn(&Value) -> bool) -> Action {
    g.actions()
        .into_iter()
        .find(|a| predicate(&action(g, a)))
        .unwrap_or_else(|| panic!("Missing choice in {:?}", g.actions()))
}

fn pump(g: &Game, source: Uid) -> Action {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Pump{uid,..}) if *uid == source))
        .unwrap_or_else(|| panic!("No pump for {source} in {:?}", g.actions()))
}

fn history(g: &Game) -> Vec<(&'static str, Vec<usize>, usize, bool)> {
    g.activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            Occurrence::Broken {
                source,
                indices,
                live,
                full,
                ..
            } => Some((source.print.name(), indices.clone(), *live, *full)),
            _ => None,
        })
        .collect()
}

pub(super) fn spend_overclock(g: &mut Game, cost: i16, amount: i16) {
    let funding = g.funding.as_ref().unwrap();
    assert_eq!(funding.cost, cost);
    assert_eq!(
        funding.advice(g).warning,
        Some(id("shackleton_grid").unwrap())
    );
    g.apply(Action::Funding(amount)).unwrap();
}

/// :76 · A mid-activation strength gain allows either a decline or a break and Hippo reaction.
#[test]
fn reaching_strength_can_decline_or_break_and_trigger_hippo_after_restore() {
    for (print, wall) in [
        ("mkultra", "neural_katana"),
        ("black_orchestra", "lotus_field"),
        ("paperclip", "wall_of_static"),
    ] {
        let (mut g, ice, pieces) = position(wall, &[print, "hippo"], 10);
        begin(&mut g, false, false);
        g.apply(pump(&g, pieces[0])).unwrap();
        let paid = if print == "paperclip" {
            g = restore(&g);
            g.apply(Action::Runner(Amount(2))).unwrap();
            2
        } else {
            3
        };
        let mut skip = restore(&g);
        skip.begin_recording();
        skip.apply(Encounter(Choice::Done)).unwrap();
        assert_eq!(skip.runner.credits, 10 - paid);
        assert!(history(&skip).is_empty());
        let mut copy = restore(&g);
        copy.begin_recording();
        for game in [&mut g, &mut copy] {
            game.begin_recording();
            game.apply(Encounter(Choice::Sub(0))).unwrap();
            assert_eq!(game.runner.credits, 10 - paid);
            assert_eq!(active(game).unwrap().subs[0].by, Some(pieces[0]));
            assert_eq!(history(game), [(print, vec![0], 0, true)]);
        }
        let yes = offered(&g, |v| v["answer"] == true);
        let mut resumed = restore(&copy);
        resumed.begin_recording();
        for game in [&mut g, &mut resumed] {
            game.apply(yes.clone()).unwrap();
            assert!(game.corp.discard.iter().any(|p| p.uid == ice));
        }
        assert_eq!(
            serde_json::to_value(g).unwrap(),
            serde_json::to_value(resumed).unwrap()
        );
    }
}

/// :114 · A combined activation can spend the last credits before choosing a row.
#[test]
fn combined_break_does_not_require_a_second_payment() {
    for (print, wall, cost) in [
        ("mkultra", "rototurret", 6),
        ("black_orchestra", "yagura", 6),
        ("paperclip", "vanilla", 4),
    ] {
        let (mut g, _, pieces) = position(wall, &[print], cost);
        begin(&mut g, true, false);
        let activation = pump(&g, pieces[0]);
        let row = action(&g, &activation);
        assert!(row["breakCount"].as_i64().unwrap() > 0);
        assert_eq!(row["creditCost"], cost);
        g.apply(activation).unwrap();
        if print == "paperclip" {
            g = restore(&g);
            g.apply(Action::Runner(Amount(1))).unwrap();
        }
        assert_eq!(g.runner.credits, 0);
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Encounter(Choice::Sub(0))).unwrap();
        if g.actions().contains(&Encounter(Choice::Done)) {
            g.apply(Encounter(Choice::Done)).unwrap();
        }
        assert_eq!(history(&g)[0].1, [0]);
        assert_eq!(g.runner.credits, 0);
    }
}

/// :133 · MKUltra pays Interrupt 0 once before Shackleton and the break.
#[test]
fn combined_boost_pays_one_surcharge_before_the_interruption() {
    let (mut g, _, pieces) = position("kamali_1_0", &["mkultra"], 10);
    begin(&mut g, true, true);
    let source = pieces[0];
    let start = g.runner.credits;
    let first = pump(&g, source);
    assert_eq!(action(&g, &first)["creditCost"], 5);
    g.apply(first).unwrap();
    g = restore(&g);
    spend_overclock(&mut g, 5, 2);
    g = restore(&g);
    assert_eq!(g.side, Corp);
    // Even the same ice can be encountered again. Neither the boost nor
    // the optional break transfers to that later encounter.
    let mut later = g.clone();
    let before = strength(&later, source);
    current(&mut later).unwrap().encounter_index = active(&g).unwrap().active_encounter() + 1;
    decline_damage(&mut later);
    assert_eq!(later.runner.credits, start - 3);
    assert_eq!(strength(&later, source), before);
    assert_eq!(active(&later).unwrap().phase, Window::EncounterIce);
    assert!(!later.actions().contains(&Encounter(Choice::Sub(1))));
    decline_damage(&mut g);
    assert_eq!(g.runner.credits, start - 3);
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    g = restore(&g);
    assert!(g.apply(Encounter(Choice::Sub(1))).is_err());
    g.begin_recording();
    g.apply(Encounter(Choice::Done)).unwrap();
    assert_eq!(history(&g)[0].1, [1]);
    let next = action(&g, &pump(&g, source));
    assert_eq!(next["creditCost"], 5);
    assert_eq!(next["breakCount"], 2);
}

/// :155 · Older pools resume with the same X offer and stacked fee as new games.
#[test]
fn paperclip_distinguishes_the_boost_amount_from_the_total_debit() {
    for version in [8, crate::CURRENT_CARD_POOL] {
        let (mut g, _, pieces) = position("eli_1_0", &["paperclip"], 10);
        g.pool_version = version;
        begin(&mut g, true, false);
        let source = pieces[0];
        let open = pump(&g, source);
        assert_eq!(action(&g, &open)["creditCost"], 4);
        g.apply(open).unwrap();
        let amount = Action::Runner(Amount(3));
        assert_eq!(g.actions().len(), 7);
        let row = action(&g, &amount);
        assert_eq!(row["amountOffer"]["pay"], 6);
        assert_eq!(row["amountOffer"]["preferred"], true);
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(amount).unwrap();
        assert_eq!(g.runner.credits, 4);
        assert_eq!(strength(&g, source), Some(4));
        for i in [1, 0] {
            g.apply(Encounter(Choice::Sub(i))).unwrap();
        }
        assert_eq!(history(&g), [("paperclip", vec![1, 0], 0, true)]);
    }
}

/// :178 · Black Orchestra pays both taxes even when the boost misses or is declined.
#[test]
fn a_short_or_declined_boost_still_pays_both_taxes() {
    let (mut g, _, pieces) = position("viktor_2_0", &["black_orchestra"], 17);
    begin(&mut g, true, false);
    let uid = pieces[0];
    for value in [4, 6] {
        let activation = pump(&g, uid);
        assert_eq!(action(&g, &activation)["creditCost"], 6);
        g.apply(activation).unwrap();
        assert_eq!(strength(&g, uid), Some(value));
    }
    g.apply(Encounter(Choice::Done)).unwrap();
    assert_eq!(g.runner.credits, 5);
    assert!(history(&g).is_empty());
    assert!(
        !g.actions()
            .iter()
            .any(|a| action(&g, a)["card"] == g.uid(uid))
    );
    assert_eq!(
        crate::view::combined_pump_offer(&g, g.piece(uid).unwrap(), Some((3, 2))).1,
        6
    );
}

#[test]
fn encounter_strength_persists_while_the_runner_selects_breaks() {
    let (mut g, ice, pieces) = position("viktor_2_0", &["black_orchestra", "ice_carver"], 3);
    begin(&mut g, false, false);
    assert_eq!(strength(&g, ice), Some(4));
    g.apply(pump(&g, pieces[0])).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Break);
    let mut copy = restore(&g);
    for game in [&mut g, &mut copy] {
        assert_eq!(strength(game, ice), Some(4));
        assert_eq!(strength(game, pieces[0]), Some(4));
        game.apply(Encounter(Choice::Sub(1))).unwrap();
        assert_eq!(active(game).unwrap().subs[1].by, Some(pieces[0]));
        assert_eq!(game.runner.credits, 0);
    }
}

/// :193 · Dai V and Switchblade require the whole debit in stealth credits.
#[test]
fn a_stealth_break_cannot_mix_pool_credits_into_its_surcharge() {
    for (print, ice, price) in [("dai_v", "cobra", 5), ("switchblade", "rototurret", 4)] {
        for enough in [false, true] {
            let (mut g, wall, pieces) = position(ice, &[print, "ghost_runner", "cloak"], 10);
            let source = pieces[0];
            g.piece_mut(pieces[1]).unwrap().credits = if enough { price } else { price - 2 };
            g.piece_mut(pieces[2]).unwrap().credits = 1;
            g.manual_funding[Runner as usize] = true;
            begin(&mut g, true, false);
            let activation = Action::Ability {
                uid: source,
                index: 0,
            };
            if !enough {
                assert!(!g.actions().contains(&activation));
                assert_eq!(action(&g, &pump(&g, source))["creditCost"], 1);
                continue;
            }
            let row = action(&g, &activation);
            assert_eq!(row["creditCost"], price);
            if print == "switchblade" {
                assert_eq!(row["breakQuote"]["price"], price);
                g.apply_break(activation, &g.uid(wall), vec![1]).unwrap();
            } else {
                g.apply(activation).unwrap();
            }
            let mut g = restore(&g);
            let bill = g.funding.as_ref().unwrap();
            assert_eq!(bill.cost, price);
            assert_eq!(bill.sources.len(), 2);
            assert!(bill.sources.iter().all(|a| a.stealth));
            g.begin_recording();
            g.apply(Action::Funding(price - 1)).unwrap();
            assert_eq!(g.runner.credits, 10);
            assert_eq!(g.piece(pieces[1]).unwrap().credits, 1);
            assert_eq!(
                history(&g)[0].1,
                if print == "switchblade" {
                    vec![1]
                } else {
                    vec![0, 1]
                }
            );
        }
    }
}

/// :220 · Blackat counts any stealth in the cost, without taxing its pump.
#[test]
fn blackat_reads_the_actual_split_of_the_combined_break_payment() {
    let (mut g, _, pieces) = position("hive", &["blackat", "ghost_runner"], 10);
    g.piece_mut(pieces[1]).unwrap().credits = 2;
    g.manual_funding[Runner as usize] = true;
    begin(&mut g, true, false);
    assert_eq!(action(&g, &pump(&g, pieces[0]))["creditCost"], 2);
    let buy = Encounter(Choice::Interface(pieces[0]));
    assert_eq!(action(&g, &buy)["creditCost"], 4);
    g.apply(buy).unwrap();
    for (n, rows) in [(0, vec![1]), (1, vec![0, 2, 3])] {
        let mut h = restore(&g);
        assert_eq!(h.funding.as_ref().unwrap().cost, 4);
        h.begin_recording();
        h.apply(Action::Funding(n)).unwrap();
        for &i in &rows {
            h.apply(Encounter(Choice::Sub(i))).unwrap();
        }
        assert_eq!(history(&h)[0].1, rows);
        assert_eq!(h.runner.credits, 6 + n);
    }
}

fn older_installed_split(g: &Game, mut former: Box<interface::Payment>, card: Uid) -> Game {
    // The earlier writer stored the chosen sacrifice below an ordinary
    // balance. The signed funding question has to survive the upgrade.
    let mut previous = g.clone();
    previous.runner_state.interface_payments = false;
    let mut funding = serde_json::to_value(&previous.funding).unwrap();
    funding["resume"] = "Debit".into();
    previous.funding = serde_json::from_value(funding).unwrap();
    former.picked.push(card);
    previous
        .queue
        .push(crate::effects::Task::ResolveInterface(former));
    previous
}

/// :236 · Endless Hunger can spend credits on its target and refuses forged trash costs.
#[test]
fn a_trash_target_remains_installed_through_its_own_payment() {
    for (credits, returned) in [(1, false), (3, false), (3, true)] {
        let (mut g, _, pieces) = position("eli_1_0", &["endless_hunger", "ghost_runner"], 1);
        let [source, bank] = [pieces[0], pieces[1]];
        if returned {
            reinstall(&mut g, source);
        }
        g.piece_mut(bank).unwrap().credits = credits;
        g.manual_funding[Runner as usize] = true;
        begin(&mut g, true, false);
        let buy = Encounter(Choice::Interface(source));
        if credits == 1 {
            assert!(!g.actions().contains(&buy));
            continue;
        }
        assert_eq!(action(&g, &buy)["creditCost"], 3);
        g.apply(buy).unwrap();
        let Some(runner::Pending::InterfaceCost(former)) = g.runner_pending.clone() else {
            panic!("Missing installed cost");
        };
        // The private question is signed. Preserve the original field names,
        // omission of generation zero and order even for a returning breaker.
        let handle = g.piece(source).unwrap().handle;
        let generation = if returned { r#","incarnation":1"# } else { "" };
        assert!(
            serde_json::to_string(&former)
                .unwrap()
                .starts_with(&format!(
                    r#"{{"source":{source},"installation":{handle}{generation},"terms":"#
                ))
        );
        let mut g = restore(&g);
        g.apply(Action::Runner(Pick(bank))).unwrap();
        let mut previous = older_installed_split(&g, former, bank);
        let mut old = restore(&previous);
        assert_eq!(
            serde_json::to_value(old.decision_scope()).unwrap(),
            serde_json::to_value(previous.decision_scope()).unwrap()
        );
        old.apply(Action::Funding(3)).unwrap();
        old.apply(Encounter(Choice::Sub(1))).unwrap();
        assert_eq!(broken(&old), [1]);
        assert_eq!(old.runner.credits, 1);
        assert!(old.runner.discard.iter().any(|p| p.uid == bank));
        for task in previous.queue.iter_mut() {
            if let crate::effects::Task::ResolveInterface(cost) = task {
                cost.picked = vec![active(&g).unwrap().ice.unwrap()];
            }
        }
        assert!(previous.bind("production-rules", ["starter"; 2]).is_err());
        let mut forged = g.clone();
        // Even with the same UID, handle and credits, another installation
        // cannot inherit the sacrifice while the split is open.
        let replacement = forged.take(bank).unwrap();
        forged.rig.push(replacement);
        assert!(forged.bind("production-rules", ["starter"; 2]).is_err());
        let mut later = restore(&g);
        current(&mut later).unwrap().encounter_index = active(&g).unwrap().active_encounter() + 1;
        later.apply(Action::Funding(3)).unwrap();
        assert_eq!(later.runner.credits, 1);
        assert!(later.runner.discard.iter().any(|p| p.uid == bank));
        assert_eq!(active(&later).unwrap().phase, Window::EncounterIce);
        assert!(!later.actions().contains(&Encounter(Choice::Sub(1))));
        let mut g = restore(&g);
        g.apply(Action::Funding(3)).unwrap();
        assert_eq!(g.runner.credits, 1);
        assert!(g.runner.discard.iter().any(|p| p.uid == bank));
        g = restore(&g);
        g.apply(Encounter(Choice::Sub(1))).unwrap();
        assert_eq!(broken(&g), [1]);
        assert_eq!(active(&g).unwrap().subs[1].by, Some(source));
    }
}

#[test]
fn an_older_installed_split_owns_only_the_components_still_due() {
    let (mut g, _, rig) = position("enigma", &["endless_hunger", "daily_casts"], 10);
    let account = g.runner.hand[0].uid;
    let (source, card) = (rig[0], rig[1]);
    begin(&mut g, true, true);
    g.apply(Encounter(Choice::Interface(source))).unwrap();
    let Some(runner::Pending::InterfaceCost(former)) = g.runner_pending.clone() else {
        panic!("Missing installed cost");
    };
    g.apply(Action::Runner(Pick(card))).unwrap();
    let previous = older_installed_split(&g, former, card);

    // Both debits remain. The first observer must see the sacrifice gone,
    // even with the previous writer's still-open funding question.
    for mut split in [previous.clone(), restore(&previous)] {
        let credits = split.runner.credits;
        spend_overclock(&mut split, 2, 2);
        assert_eq!(split.side, Corp);
        assert_eq!(split.piece(account).unwrap().credits, 3);
        assert!(split.runner.discard.iter().any(|p| p.uid == card));
        assert!(broken(&split).is_empty());
        let mut paid = restore(&split);
        decline_damage(&mut paid);
        assert_eq!(broken(&paid), [1]);
        assert_eq!(paid.runner.credits, credits);
        assert_eq!(paid.piece(account).unwrap().credits, 3);
    }

    // After the older writer spent the credits, a reaction could move
    // the sacrifice. The debit stands. An unpaid card can't grant a break.
    for (moved, reinstalled) in [(false, false), (true, false), (true, true)] {
        let mut pending = previous.clone();
        pending.funding = None;
        pending.runner.credits -= 2;
        let credits = pending.runner.credits;
        let mut pending = restore(&pending);
        if reinstalled {
            reinstall(&mut pending, card);
        } else if moved {
            let target = pending.take(card).unwrap();
            pending.runner.hand.push(target);
        }
        let mut resumed = restore(&pending);
        resumed.resolve_forced().unwrap();
        assert_eq!(resumed.runner.credits, credits);
        assert_eq!(resumed.piece(account).unwrap().credits, 5);
        assert_eq!(resumed.runner.discard.iter().any(|p| p.uid == card), !moved);
        assert_eq!(
            resumed.runner.hand.iter().any(|p| p.uid == card),
            moved && !reinstalled
        );
        assert_eq!(resumed.rig.iter().any(|p| p.uid == card), reinstalled);
        assert_eq!(broken(&resumed), if moved { vec![] } else { vec![1] });
        assert!(resumed.rig.iter().any(|p| p.uid == source));
        assert!(resumed.funding.is_none());
    }
}

#[test]
fn a_mixed_stealth_cost_allocates_the_balance_before_outside_spend_reacts() {
    let (mut g, _, rig) = position("ice_wall", &["houdini", "penumbral_toolkit"], 10);
    let source = rig[0];
    let battery = rig[1];
    begin(&mut g, false, true);
    g.piece_mut(battery).unwrap().credits = 1;
    let before = strength(&g, source).unwrap();
    let pool = g.runner.credits;
    g.apply(pump(&g, source)).unwrap();
    assert_eq!(g.piece(battery).unwrap().credits, 0);
    assert_eq!(g.side, Runner);
    assert!(g.rig.iter().any(|p| p.uid == battery));
    for outside in [0, 1] {
        let mut paid = restore(&g);
        spend_overclock(&mut paid, 1, outside);
        assert_eq!(paid.runner.credits, pool - 1 + outside);
        assert!(paid.runner.discard.iter().any(|p| p.uid == battery));
        assert_eq!(strength(&paid, source), Some(before));
        let mut resumed = restore(&paid);
        decline_damage(&mut resumed);
        assert_eq!(strength(&resumed, source), Some(before + 4));
        assert_eq!(resumed.runner.credits, pool - 1 + outside);
    }
}

#[test]
fn a_surcharge_and_the_selected_card_are_paid_before_the_spend_reaction() {
    for print in ["endless_hunger", "faust"] {
        let (mut g, _, rig) = position("enigma", &[print, "daily_casts"], 10);
        let source = rig[0];
        let account = g.runner.hand[0].uid;
        begin(&mut g, true, true);
        let from_grip = print == "faust";
        let card = if from_grip {
            g.runner.hand[0].id = id("diesel").unwrap();
            g.runner.hand[0].uid
        } else {
            rig[1]
        };
        g.apply(Encounter(Choice::Interface(source))).unwrap();
        g.apply(Action::Runner(Pick(card))).unwrap();
        assert!(g.runner_state.interface_payments);
        assert!(!g.runner.discard.iter().any(|p| p.uid == card));
        let corp = crate::view::view(&g, Corp, &[]);
        assert!(!corp.to_string().contains("diesel"));
        let terms = serde_json::to_value(g.decision_scope()).unwrap();
        for mut paying in [restore(&g), g] {
            assert_eq!(
                serde_json::to_value(paying.decision_scope()).unwrap(),
                terms
            );
            let pool = paying.runner.credits;
            spend_overclock(&mut paying, 2, 2);
            assert_eq!(paying.side, Corp);
            assert!(broken(&paying).is_empty());
            assert!(paying.runner.discard.iter().any(|p| p.uid == card));
            assert_eq!(paying.runner.hand.len(), if from_grip { 3 } else { 4 });
            let mut after = restore(&paying);
            decline_damage(&mut after);
            if from_grip {
                after.apply(Encounter(Choice::Sub(1))).unwrap();
            }
            assert_eq!(broken(&after), [1]);
            assert_eq!(after.runner.credits, pool);
            assert_eq!(after.piece(account).unwrap().credits, 3);
            assert_eq!(
                after
                    .runner
                    .discard
                    .iter()
                    .filter(|p| p.uid == card)
                    .count(),
                1
            );
            assert!(after.funding.is_none());
        }
    }
}

#[test]
fn a_printed_credit_pump_belongs_to_its_original_encounter_and_installation() {
    let (mut g, _, rig) = position("hadrians_wall", &["pressure_spike"], 10);
    g.corp.points = 4;
    let source = rig[0];
    let account = g.runner.hand[0].uid;
    begin(&mut g, false, true);
    let before = strength(&g, source).unwrap();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    spend_overclock(&mut g, 2, 2);
    assert_eq!(strength(&g, source), Some(before));
    for mut paid in [restore(&g), g] {
        let mut replaced = paid.clone();
        let program = replaced.take(source).unwrap();
        replaced.rig.push(program);
        let mut later = paid.clone();
        current(&mut later).unwrap().encounter_index =
            active(&paid).unwrap().active_encounter() + 1;
        for mut changed in [replaced, later] {
            decline_damage(&mut changed);
            assert_eq!(strength(&changed, source), Some(before));
            assert_eq!(changed.piece(account).unwrap().credits, 3);
        }
        decline_damage(&mut paid);
        assert_eq!(strength(&paid, source), Some(before + 9));
        assert_eq!(paid.piece(account).unwrap().credits, 3);
    }
}

fn same_turn(wall: &str, print: &str, grant: bool, credits: i16) -> (Game, Uid, Uid) {
    let (mut g, ice, _) = position(wall, &[], credits);
    if grant {
        install(&mut g, "stick_and_poke");
    }
    g.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
    g.runner.hand[0].id = id(print).unwrap();
    let source = g.runner.hand[0].uid;
    let ability = Action::Ability {
        uid: g.runner.identity.uid,
        index: 0,
    };
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..6 {
        if g.actions().contains(&ability) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    g.apply(ability).unwrap();
    g.apply(Action::Runner(Pick(source))).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(g.piece(source).unwrap().installed, g.serial);
    g.begin_recording();
    (g, ice, source)
}

/// :279 · A one-row plan charges the same pumps as an automatic break.
#[test]
fn a_single_selected_row_charges_the_entire_strength_gap() {
    for selected in [false, true] {
        let (mut g, ice, rig) = position("palisade", &["gauss"], 10);
        begin(&mut g, false, false);
        let all = full(&g, rig[0]).unwrap();
        let choose = quote(&g, rig[0]);
        let row = action(&g, &choose);
        let terms = &row["breakQuote"];
        assert_eq!(terms["eligible"], serde_json::json!([0]));
        assert_eq!(terms["boost"], 2);
        assert_eq!(
            action(&g, &all)["creditCost"],
            terms["price"].as_i64().unwrap() + 2
        );
        if selected {
            assert!(g.apply_break(choose.clone(), &g.uid(ice), vec![1]).is_err());
            g.apply_break(choose, &g.uid(ice), vec![0]).unwrap();
        } else {
            g.apply(all).unwrap();
        }
        assert_eq!(g.runner.credits, 7);
        assert_eq!(history(&g), [("gauss", vec![0], 0, true)]);
        pass(&mut g, Window::Movement);
    }
}

/// :298 · Arissana's Euler pays only its boost on the install turn.
#[test]
fn install_turn_quotes_zero_even_after_the_last_credit_pays_for_strength() {
    for manual in [false, true] {
        let (mut g, _, uid) = same_turn("hafrun", "euler", false, 3);
        if manual {
            g.apply(pump(&g, uid)).unwrap();
        }
        let buy = full(&g, uid).unwrap();
        let row = action(&g, &buy);
        assert_eq!(row["creditCost"], i16::from(!manual));
        assert_eq!(
            row["boostCredits"].as_i64().unwrap_or(0),
            i64::from(!manual)
        );
        g.apply(buy).unwrap();
        assert_eq!(g.runner.credits, 0);
        pass(&mut g, Window::Movement);
    }
    let (mut g, _, rig) = position("hafrun", &["euler"], 10);
    begin(&mut g, false, false);
    assert_eq!(action(&g, &full(&g, rig[0]).unwrap())["creditCost"], 3);
}

/// :314, :417 · One printed Afshar row and one grant can be selected.
#[test]
fn printed_limits_and_install_turn_prices_follow_the_selected_rows() {
    for euler in [false, true] {
        let (mut g, ice, uid) = if euler {
            same_turn("afshar", "euler", true, 10)
        } else {
            let (mut g, ice, rig) = position("afshar", &["unity", "stick_and_poke"], 10);
            begin(&mut g, false, false);
            (g, ice, rig[0])
        };
        let buy = quote(&g, uid);
        if euler {
            assert!(
                g.actions()
                    .iter()
                    .map(|a| action(&g, a))
                    .any(|a| a["breakCount"] == 2 && a["creditCost"] == 2)
            );
            assert_eq!(
                g.actions()
                    .iter()
                    .map(|a| action(&g, a))
                    .filter(|a| a["breakQuote"].is_object() && a["card"] == g.uid(uid))
                    .count(),
                1
            );
            assert_eq!(action(&g, &buy)["breakQuote"]["price"], 0);
        }
        assert!(g.apply_break(buy.clone(), &g.uid(ice), vec![1, 2]).is_err());
        g.apply_break(buy, &g.uid(ice), vec![0, 2]).unwrap();
        assert_eq!(broken(&g), [0, 2]);
        assert_eq!(g.runner.credits, 8);
        assert_eq!(
            history(&g)
                .iter()
                .map(|(_, rows, _, _)| rows.clone())
                .collect::<Vec<_>>(),
            [vec![0], vec![2]]
        );
        let copy = restore(&g);
        for game in [&g, &copy] {
            assert!(
                !game
                    .actions()
                    .iter()
                    .any(|a| action(game, a)["breakQuote"].is_object())
            );
        }
    }
}

const VIRTUALS: [&str; 3] = ["amelia_earhart", "trickster_taka", "fencer_fueno"];

/// :329 · Losing a virtual resource while Odore is interrupted cancels the free breaks.
#[test]
fn a_paid_boost_does_not_freeze_later_eligibility() {
    let (mut g, _, rig) = position("karuna", &["odore"], 10);
    let virtuals = VIRTUALS.map(|s| install(&mut g, s));
    begin(&mut g, false, true);
    let buy = full(&g, rig[0]).unwrap();
    assert_eq!(action(&g, &buy)["creditCost"], 3);
    g.apply(buy).unwrap();
    spend_overclock(&mut g, 3, 3);
    for changed in [false, true] {
        let mut copy = restore(&g);
        copy.begin_recording();
        if changed {
            copy.trash_by(Corp, virtuals[0]).unwrap();
        }
        copy.begin_recording();
        decline_damage(&mut copy);
        assert_eq!(crate::view::recorded(&copy, Runner)["run"]["credits"], 2);
        if changed {
            assert!(history(&copy).is_empty());
            assert_eq!(
                action(&copy, &full(&copy, rig[0]).unwrap())["creditCost"],
                2
            );
        } else {
            assert_eq!(
                history(&copy),
                [("odore", vec![0], 1, false), ("odore", vec![1], 0, true)]
            );
        }
    }
}

/// :346 · Repeating Utae's virtual and Penrose's install-turn break.
#[test]
fn alternate_breaks_pay_by_row_without_spending_the_once_per_run_mode() {
    let (mut g, _, rig) = position("whitespace", &["utae"], 10);
    for id in VIRTUALS {
        install(&mut g, id);
    }
    begin(&mut g, false, false);
    let row = action(&g, &offered(&g, |v| v["abilityMode"] == "virtual"));
    assert_eq!(row["breakQuote"]["price"], 1);
    g.apply(full(&g, rig[0]).unwrap()).unwrap();
    assert_eq!(g.runner.credits, 8);
    assert_eq!(
        history(&g),
        [("utae", vec![0], 1, false), ("utae", vec![1], 0, true)]
    );
    assert!(
        !active(&g)
            .unwrap()
            .run_effects()
            .activated
            .contains(&rig[0])
    );
    let (mut g, ice, uid) = same_turn("palisade", "penrose", true, 10);
    g.apply_break(quote(&g, uid), &g.uid(ice), vec![0, 1])
        .unwrap();
    assert_eq!(
        history(&g),
        [
            ("penrose", vec![0], 1, false),
            ("penrose", vec![1], 0, true)
        ]
    );
    assert_eq!(g.runner.credits, 5);
}

/// :362 · A boost can overshoot. Only matching ICE crosses its threshold.
#[test]
fn matching_strength_is_recorded_only_for_compatible_ice() {
    for wall in ["karuna", "pharos"] {
        let (mut g, _, rig) = position(wall, &["carmen", "cleaver"], 10);
        begin(&mut g, false, false);
        g.apply(pump(&g, rig[0])).unwrap();
        let (from, to, matched) = g
            .activity()
            .events
            .iter()
            .find_map(|e| match e.fact {
                Occurrence::Boost {
                    from, to, matched, ..
                } => Some((from, to, matched)),
                _ => None,
            })
            .unwrap();
        assert_eq!((from, to, matched), (2, 5, (wall == "karuna").then_some(3)));
    }
}

/// :372 · Partial breaks preserve duplicate labels and pay each activation separately.
#[test]
fn each_pump_waits_for_the_previous_reaction_before_spending_again() {
    let (mut g, ice, rig) = position("pharos", &["cleaver"], 1);
    begin(&mut g, false, true);
    assert!(full(&g, rig[0]).is_none());
    let source = quote(&g, rig[0]);
    let q = action(&g, &source);
    assert_eq!(q["breakQuote"]["max"], 2);
    assert_eq!(
        q["breakQuote"]["boost"].as_i64().unwrap() + q["breakQuote"]["price"].as_i64().unwrap(),
        5
    );
    let prior = serde_json::to_value(&g).unwrap();
    for bad in [vec![], vec![3], vec![1, 1], vec![0, 1, 2]] {
        assert!(g.apply_break(source.clone(), &g.uid(ice), bad).is_err());
    }
    assert!(g.apply_break(source.clone(), "other", vec![0]).is_err());
    assert_eq!(serde_json::to_value(&g).unwrap(), prior);
    g.apply_break(source, &g.uid(ice), vec![1, 2]).unwrap();
    let mut copy = restore(&g);
    copy.begin_recording();
    for (resolved, remaining) in [3, 1, 0].into_iter().enumerate() {
        assert_eq!(
            crate::view::recorded(&g, Runner)["run"]["credits"],
            remaining
        );
        let boosts = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                Occurrence::Boost { to, .. } => Some(to),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(boosts, [4, 5][..resolved]);
        assert!(history(&g).is_empty());
        decline_damage(&mut g);
        decline_damage(&mut copy);
        copy = restore(&copy);
        copy.begin_recording();
    }
    assert_eq!(
        serde_json::to_value(&g).unwrap(),
        serde_json::to_value(copy).unwrap()
    );
    assert_eq!(broken(&g), [1, 2]);
    check_activations(&g, "cleaver", 3);
    assert_eq!(history(&g), [("cleaver", vec![1, 2], 1, false)]);
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.tags, 1);
}

#[test]
fn a_paid_pump_cannot_transfer_strength_or_buy_another_break_in_a_new_window() {
    let (mut g, ice, rig) = position("pharos", &["cleaver"], 1);
    let uid = rig[0];
    begin(&mut g, false, true);
    g.apply_break(quote(&g, uid), &g.uid(ice), vec![1, 2])
        .unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(strength(&g, uid), Some(3));
    for mut stale in [g.clone(), restore(&g)] {
        // The response is still the Corp's. A different encounter cannot
        // inherit this paid increase or the unpaid second pump.
        let next = active(&stale).unwrap().active_encounter() + 1;
        current(&mut stale).unwrap().encounter_index = next;
        stale.begin_recording();
        decline_damage(&mut stale);
        assert_eq!(strength(&stale, uid), Some(3));
        assert_eq!(crate::view::recorded(&stale, Runner)["run"]["credits"], 3);
        assert!(stale.funding.is_none());
        assert!(broken(&stale).is_empty());
        assert!(
            !stale
                .activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Boost { .. }))
        );
    }
}

#[test]
fn turn_long_strength_survives_the_window_but_the_requested_break_does_not() {
    let (mut g, ice, rig) = position("pharos", &["cleaver", "gebrselassie"], 1);
    let uid = rig[0];
    g.piece_mut(rig[1]).unwrap().host = Some(uid);
    begin(&mut g, false, true);
    g.apply_break(quote(&g, uid), &g.uid(ice), vec![1, 2])
        .unwrap();
    let mut later = restore(&g);
    let owner = later.open_attack().unwrap();
    current(&mut later).unwrap().owner = owner;
    decline_damage(&mut later);
    assert_eq!(strength(&later, uid), Some(4));
    assert_eq!(crate::view::recorded(&later, Runner)["run"]["credits"], 3);
    assert!(broken(&later).is_empty());
}

#[test]
fn a_retained_granted_pump_follows_one_installation_through_one_run() {
    let (mut g, _, rig) = position("enigma", &["baba_yaga", "gordian_blade"], 10);
    let (host, from) = (rig[0], rig[1]);
    g.piece_mut(from).unwrap().host = Some(host);
    begin(&mut g, false, true);
    g.apply(Encounter(Choice::Granted {
        uid: host,
        from,
        grant: Grant::Boost { cost: 1, amount: 1 },
    }))
    .unwrap();
    spend_overclock(&mut g, 1, 1);
    assert_eq!(strength(&g, host), Some(0));
    let mut same_run = restore(&g);
    current(&mut same_run).unwrap().encounter_index = active(&g).unwrap().active_encounter() + 1;
    decline_damage(&mut same_run);
    assert_eq!(strength(&same_run, host), Some(1));
    let mut different_run = restore(&g);
    let owner = different_run.open_attack().unwrap();
    current(&mut different_run).unwrap().owner = owner;
    let mut reinstalled = restore(&g);
    reinstalled.piece_mut(host).unwrap().handle += 1000;
    let mut same_handle = restore(&g);
    reinstall(&mut same_handle, host);
    for mut expired in [different_run, reinstalled, restore(&same_handle)] {
        decline_damage(&mut expired);
        assert_eq!(strength(&expired, host), Some(0));
        assert_eq!(expired.runner.credits, 9);
        assert_eq!(crate::view::recorded(&expired, Runner)["run"]["credits"], 4);
    }
}

// Model the departure and return in isolation during a payment reaction,
// without changing the public handle, board position or encounter.
fn reinstall(g: &mut Game, uid: Uid) {
    let original = g.piece(uid).unwrap().installation_id();
    let slot = g.rig.iter().position(|p| p.uid == uid).unwrap();
    let copy = g.take(uid).unwrap();
    g.rig.insert(slot, copy);
    assert!(original.in_rig(g).is_none());
}

#[test]
fn full_break_credit_stays_with_the_original_installation_and_encounter() {
    let (mut g, ice, rig) = position("komainu", &["golden", "crescentus"], 10);
    g.runner.hand.truncate(1);
    let (golden, tool) = (rig[0], rig[1]);
    let derez = |uid| Action::Ability { uid, index: 0 };
    begin(&mut g, false, false);
    g.apply(full(&g, golden).unwrap()).unwrap();
    assert_eq!(g.runner.credits, 8);
    grant(&mut g, ice, id("marker").unwrap()).unwrap();
    assert!(g.run.as_ref().unwrap().subs.iter().any(|row| !row.broken));
    for mut branch in [g.clone(), restore(&g)] {
        assert!(branch.actions().contains(&derez(golden)));
        assert!(branch.actions().contains(&derez(tool)));
        let mut returned = branch.clone();
        returned.apply(derez(golden)).unwrap();
        assert_eq!(returned.runner.credits, 6);
        assert!(returned.runner.hand.iter().any(|p| p.uid == golden));
        assert!(!returned.piece(ice).unwrap().rezzed);
        reinstall(&mut branch, golden);
        let branch = restore(&branch);
        assert!(!branch.actions().contains(&derez(golden)));
        assert!(branch.actions().contains(&derez(tool)));
    }
}

#[test]
fn two_installations_of_one_card_cannot_claim_a_solo_break() {
    for split in [false, true] {
        let (mut g, ice, rig) = position("komainu", &["golden", "crescentus"], 10);
        g.runner.hand.truncate(2);
        let golden = rig[0];
        begin(&mut g, false, false);
        g.apply_break(quote(&g, golden), &g.uid(ice), vec![0])
            .unwrap();
        if split {
            reinstall(&mut g, golden);
        }
        let mut g = restore(&g);
        g.apply(full(&g, golden).unwrap()).unwrap();
        let g = restore(&g);
        assert_eq!(g.runner.credits, 6);
        assert_eq!(
            g.actions().contains(&Action::Ability {
                uid: golden,
                index: 0
            }),
            !split
        );
        assert!(g.actions().contains(&Action::Ability {
            uid: rig[1],
            index: 0
        }));
    }
}

#[test]
fn a_paid_strength_grant_belongs_to_the_recipient_even_if_the_grantor_leaves() {
    let (mut g, _, rig) = position("enigma", &["corroder", "dedicated_processor"], 10);
    let (uid, from) = (rig[0], rig[1]);
    g.piece_mut(from).unwrap().host = Some(uid);
    let overclock = g.runner.hand[0].uid;
    begin(&mut g, false, true);
    g.apply(Encounter(Choice::Granted {
        uid,
        from,
        grant: Grant::Ability(0),
    }))
    .unwrap();
    spend_overclock(&mut g, 2, 2);
    assert_eq!(strength(&g, uid), Some(2));
    assert_eq!(g.piece(overclock).unwrap().credits, 3);
    let attachment = g.detach(from).unwrap();
    g.runner.discard.push(attachment);
    for changed in [false, true] {
        let mut branch = g.clone();
        if changed {
            reinstall(&mut branch, uid);
        }
        for mut state in [branch.clone(), restore(&branch)] {
            state.begin_recording();
            decline_damage(&mut state);
            assert_eq!(strength(&state, uid), Some(if changed { 2 } else { 6 }));
            assert_eq!(state.runner.credits, 9);
            assert_eq!(state.piece(overclock).unwrap().credits, 3);
            check_activations(&state, "corroder", usize::from(!changed));
        }
    }
}

#[test]
fn a_pending_redirect_leaves_the_forced_encounters_own_rows_live() {
    let (mut g, ice, rig) = position("lionsmane", &["carmen"], 10);
    begin(&mut g, false, false);
    reroute::redirect_outside(&mut g, "archives").unwrap();
    assert!(g.interaction_target(ice).is_none());

    // A second pass trigger encounters the same physical ice before
    // traversal resumes. Neither payments nor row IDs belong to the caller.
    forced::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    let source = rig[0];
    let mut selected = restore(&g);
    selected
        .apply_break(pump(&selected, source), &selected.uid(ice), vec![2])
        .unwrap();
    assert_eq!(broken(&selected), [2]);
    assert_eq!(selected.runner.credits, 7);

    for mut game in [restore(&g), g] {
        game.apply(full(&game, source).unwrap()).unwrap();
        assert_eq!(broken(&game), [0, 1, 2]);
        assert_eq!(game.runner.credits, 5);
        let run = active(&game).unwrap();
        assert!(run.forced[0].encounter.subs.iter().all(|row| !row.broken));
        for _ in 0..2 {
            game.apply(Continue).unwrap();
        }
        let run = active(&game).unwrap();
        assert!(!run.forced_encounter());
        assert_eq!(run.server, "archives");
        assert!(game.interaction_target(ice).is_none());
    }
}

/// :408 · Gold Farmer can remove the credits for the next row.
#[test]
fn gold_farmer_interrupts_a_full_break_before_the_second_charge() {
    let (mut g, _, rig) = position("gold_farmer", &["marjanah"], 4);
    begin(&mut g, false, false);
    g.apply(full(&g, rig[0]).unwrap()).unwrap();
    assert_eq!(g.runner.credits, 1);
    assert_eq!(history(&g), [("marjanah", vec![0], 1, false)]);
}

/// :432 · Týr charges one click per row and grants the Corp the same number.
#[test]
fn selected_bioroid_clicks_are_separate_charges_and_grants() {
    let (mut g, ice, _) = position("tyr", &[], 10);
    begin(&mut g, false, false);
    let click = offered(&g, |v| v["breakQuote"].is_object());
    assert!(
        g.apply_break(click.clone(), &g.uid(ice), vec![0, 1, 2])
            .is_err()
    );
    g.apply_break(click, &g.uid(ice), vec![0, 2]).unwrap();
    assert_eq!(broken(&g), [0, 2]);
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.next_clicks, 2);
    check_activations(&g, "tyr", 2);
    assert_eq!(
        history(&g),
        [("tyr", vec![0], 2, false), ("tyr", vec![2], 1, false)]
    );
}

/// :447 · N-Pot keeps the original credit activation through both reloads.
#[test]
fn the_origin_survives_overclock_payment_and_targeting() {
    let (mut g, ice, _) = position("n_pot", &[], 10);
    begin(&mut g, false, true);
    let pay = offered(&g, |v| v["kind"] == "runner-ability");
    g.apply(pay).unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    spend_overclock(&mut g, 3, 3);
    let origin = g
        .activity()
        .events
        .iter()
        .find_map(|e| matches!(e.fact,Occurrence::Credits(t) if t.delta<0).then_some(e.origin))
        .unwrap();
    assert!(matches!(origin.cause,crate::Cause::Card(card) if card.uid==ice));
    decline_damage(&mut g);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let broken = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Broken { .. }))
        .unwrap();
    assert_eq!(broken.origin, origin);
}

#[test]
fn a_selected_ice_credit_break_waits_for_the_payment_reaction() {
    let (mut g, ice, _) = position("n_pot", &[], 10);
    // Leave only three cards after Overclock. Accepting the damage ends
    // the game before the purchased subroutine can be broken.
    g.runner.deck.push(g.runner.hand.pop().unwrap());
    begin(&mut g, false, true);
    g.apply_break(Encounter(Choice::CreditBreak(3)), &g.uid(ice), vec![2])
        .unwrap();
    spend_overclock(&mut g, 3, 3);
    assert!(broken(&g).is_empty() && history(&g).is_empty());
    assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
    let mut reopened = restore(&g);
    reopened.begin_recording();
    for game in [&mut g, &mut reopened] {
        let mut lethal = game.clone();
        lethal.apply(Action::Answer(true)).unwrap();
        assert_eq!(lethal.reason.as_deref(), Some("flatline"));
        assert!(broken(&lethal).is_empty() && history(&lethal).is_empty());
        decline_damage(game);
        assert_eq!(broken(game), [2]);
        assert_eq!(game.runner.credits, 9);
        assert_eq!(crate::view::recorded(game, Runner)["run"]["credits"], 2);
        check_activations(game, "n_pot", 1);
        assert!(
            game.activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Broken { paid: 3, .. }))
        );
    }
}

#[test]
fn a_paid_exact_break_with_stale_intent_returns_to_the_same_live_choice_as_manual_play() {
    let (mut g, ice, rig) = position("enigma", &["utae", "stick_and_poke"], 10);
    begin(&mut g, false, true);
    let source = rig[0];
    current(&mut g)
        .unwrap()
        .break_history_mut()
        .strengthen(source, 2)
        .unwrap();
    assert!(active(&g).unwrap().subs[0].granted);
    let buy = Encounter(Choice::PerRow {
        uid: source,
        index: 0,
        cost: 2,
        count: 2,
    });
    let pay = |mut branch: Game, planned| {
        if planned {
            branch
                .apply_break(buy.clone(), &branch.uid(ice), vec![0, 2])
                .unwrap();
        } else {
            branch.apply(buy.clone()).unwrap();
        }
        spend_overclock(&mut branch, 2, 1);
        assert!(broken(&branch).is_empty() && history(&branch).is_empty());
        branch
    };
    let mut unchanged = pay(g.clone(), true);
    decline_damage(&mut unchanged);
    assert_eq!(history(&unchanged), [("utae", vec![0, 2], 1, false)]);
    for smart in [false, true] {
        g.manual_windows = [!smart; 2];
        for planned in [false, true] {
            let mut branch = restore(&pay(g.clone(), planned));
            let offered = &active(&branch).unwrap().subs;
            let surviving = [offered[1].id, offered[2].id];
            // Remove A while paying to break two rows. Neither B nor C
            // has been announced. The player chooses the first live row.
            current(&mut branch)
                .unwrap()
                .run_effects_mut()
                .grants
                .clear();
            crate::run::encounter::refresh_rows(&mut branch).unwrap();
            decline_damage(&mut branch);
            assert_eq!(
                branch.actions(),
                [Encounter(Choice::Sub(0)), Encounter(Choice::Sub(1))]
            );
            assert!(broken(&branch).is_empty());
            let mut branch = restore(&branch);
            branch.begin_recording();
            branch.apply(Encounter(Choice::Sub(1))).unwrap();
            assert_eq!(branch.runner.credits, 8);
            assert_eq!(crate::view::recorded(&branch, Runner)["run"]["credits"], 4);
            assert_eq!(active(&branch).unwrap().run_effects().activated, [source]);
            assert!(!branch.actions().contains(&buy));
            assert_eq!(broken(&branch), [0, 1]);
            check_activations(&branch, "utae", 1);
            let receipts: Vec<_> = branch
                .activity()
                .events
                .iter()
                .filter_map(|e| match &e.fact {
                    Occurrence::Broken { paid, rows, .. } => Some((*paid, rows.as_slice())),
                    _ => None,
                })
                .collect();
            assert_eq!(receipts.len(), 1);
            let (paid, rows) = receipts[0];
            assert_eq!(paid, 2);
            assert_eq!(rows.len(), 2);
            assert!(surviving.iter().all(|row| rows.contains(row)));
        }
    }
}

#[test]
fn a_new_mandatory_second_target_is_never_added_to_a_lone_shortcut() {
    let (mut g, ice, rig) = position("viktor_1_0", &["savant"], 10);
    begin(&mut g, false, true);
    current(&mut g).unwrap().subs[0].fired = true;
    let pair = Encounter(Choice::Break {
        uid: rig[0],
        cost: 2,
        count: BreakLimit::Fixed(2),
    });
    g.apply_break(pair, &g.uid(ice), vec![1]).unwrap();
    spend_overclock(&mut g, 2, 1);
    let mut g = restore(&g);
    install(&mut g, "warden_fatuma");
    crate::run::encounter::refresh_rows(&mut g).unwrap();
    decline_damage(&mut g);
    assert_eq!(
        g.actions(),
        [Encounter(Choice::Sub(0)), Encounter(Choice::Sub(2))]
    );
    assert!(broken(&g).is_empty());
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Sub(2))).unwrap();
    assert_eq!(broken(&g), [0, 2]);
    assert_eq!(g.runner.credits, 8);
}

#[test]
fn a_legacy_paid_break_with_stale_intent_neither_rebuys_nor_replaces_a_row() {
    let (mut g, ice, rig) = position("endless_eula", &["corroder"], 10);
    begin(&mut g, false, true);
    g.apply_break(quote(&g, rig[0]), &g.uid(ice), vec![1, 4])
        .unwrap();
    spend_overclock(&mut g, 1, 1);
    // Older pending saves had a paid price and a limit, before the
    // encounter stamp was part of the deferred instruction.
    let paid = g
        .queue
        .iter_mut()
        .find_map(|task| match task {
            crate::effects::Task::PaidActivation(paid) => Some(paid),
            _ => None,
        })
        .unwrap();
    let mut saved = serde_json::to_value(&**paid).unwrap();
    saved["effect"] = serde_json::json!({"Break": {"count": {"Fixed": 1}, "alternate": false}});
    **paid = serde_json::from_value(saved).unwrap();
    let mut g = restore(&g);
    current(&mut g).unwrap().subs[1].fired = true;
    decline_damage(&mut g);
    assert_eq!(active(&g).unwrap().phase, Window::Break);
    assert!(broken(&g).is_empty());
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Encounter(Choice::Sub(5))).unwrap();
    assert_eq!(broken(&g), [5]);
    assert!(g.funding.is_none());
    assert_eq!(g.runner.credits, 9);
    assert_eq!(crate::view::recorded(&g, Runner)["run"]["credits"], 4);
}

#[test]
fn after_announcement_only_the_surviving_target_is_broken() {
    let (mut g, ice, rig) = position("viktor_1_0", &["utae", "stick_and_poke"], 10);
    install(&mut g, "tyrs_hand");
    begin(&mut g, false, false);
    let uid = rig[0];
    current(&mut g)
        .unwrap()
        .break_history_mut()
        .strengthen(uid, 3)
        .unwrap();
    let buy = Encounter(Choice::PerRow {
        uid,
        index: 0,
        cost: 2,
        count: 2,
    });
    for planned in [false, true] {
        let mut branch = restore(&g);
        branch.begin_recording();
        if planned {
            branch
                .apply_break(buy.clone(), &branch.uid(ice), vec![0, 2])
                .unwrap();
        } else {
            branch.apply(buy.clone()).unwrap();
            branch.apply(Encounter(Choice::Sub(0))).unwrap();
            branch.apply(Encounter(Choice::Sub(2))).unwrap();
        }
        // Tyr's Hand sees the actual announcement of A and C. Removing
        // A now cannot substitute B, even though B moves into A's slot.
        assert!(branch.breaking_card(0).is_some() && branch.breaking_card(2).is_some());
        let mut branch = restore(&branch);
        current(&mut branch)
            .unwrap()
            .run_effects_mut()
            .grants
            .clear();
        crate::run::encounter::refresh_rows(&mut branch).unwrap();
        assert!(branch.breaking_card(0).is_none() && branch.breaking_card(1).is_some());
        let mut branch = restore(&branch);
        branch.begin_recording();
        branch.apply(Action::Answer(false)).unwrap();
        assert_eq!(history(&branch), [("utae", vec![1], 1, false)]);
        assert_eq!(broken(&branch), [1]);
        assert_eq!(branch.runner.credits, 8);
        assert_eq!(active(&branch).unwrap().run_effects().activated, [uid]);
    }
}

#[test]
fn a_lost_row_or_reinstalled_breaker_stops_only_the_unpaid_activations() {
    let (mut g, ice, rig) = position("endless_eula", &["corroder"], 10);
    begin(&mut g, false, true);
    let uid = rig[0];
    for all in [false, true] {
        let mut branch = restore(&g);
        branch.begin_recording();
        if all {
            branch.apply(full(&branch, uid).unwrap()).unwrap();
        } else {
            branch
                .apply_break(quote(&branch, uid), &branch.uid(ice), vec![1, 4])
                .unwrap();
        }
        spend_overclock(&mut branch, 1, 1);
        let debit = branch
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Credits(t) if t.delta == -1))
            .unwrap()
            .origin;
        let mut lost_row = restore(&branch);
        current(&mut lost_row).unwrap().subs[4].fired = true;
        reinstall(&mut branch, uid);
        for mut state in [lost_row, restore(&branch), branch] {
            state.begin_recording();
            decline_damage(&mut state);
            assert_eq!(broken(&state), [if all { 0 } else { 1 }]);
            assert!(state.funding.is_none());
            assert_eq!(state.runner.credits, 9);
            assert_eq!(crate::view::recorded(&state, Runner)["run"]["credits"], 4);
            check_activations(&state, "corroder", 1);
            assert!(
                state
                    .activity()
                    .events
                    .iter()
                    .any(|e| e.origin == debit
                        && matches!(e.fact, Occurrence::Broken { paid: 1, .. }))
            );
        }
    }
}

#[test]
fn a_pre_upgrade_break_allocation_can_pay_for_a_copy_already_reinstalled() {
    let (mut g, ice, rig) = position("endless_eula", &["corroder"], 10);
    let uid = rig[0];
    reinstall(&mut g, uid);
    begin(&mut g, false, true);
    g.apply_break(quote(&g, uid), &g.uid(ice), vec![1]).unwrap();
    let mut saved = serde_json::to_value(g.funding.as_ref().unwrap()).unwrap();
    // Numeric IDs in previous batches did not imply first installation.
    saved["batch"]["source"] = uid.into();
    let mut legacy = g.clone();
    legacy.funding = Some(serde_json::from_value(saved).unwrap());
    for mut state in [restore(&g), restore(&legacy)] {
        spend_overclock(&mut state, 1, 1);
        decline_damage(&mut state);
        assert_eq!(broken(&state), [1]);
        assert_eq!(active(&state).unwrap().displayed_credits(&state), 4);
    }
    // A new unpaid plan must still belong to its offered installation.
    reinstall(&mut g, uid);
    assert!(g.apply(Action::Funding(1)).is_err());
    assert_eq!(active(&g).unwrap().displayed_credits(&g), 5);
    assert!(broken(&g).is_empty());
}

#[test]
fn shackleton_damage_leaves_only_one_grip_toll_for_an_already_paid_break() {
    let (mut g, ice, _) = position("n_pot", &[], 10);
    let overclock = g.runner.hand[0].uid;
    g.runner.hand.push(g.runner.deck.pop().unwrap());
    let agenda = install(&mut g, "armored_servers");
    let mut scored = g.take(agenda).unwrap();
    scored.faceup = true;
    scored.rezzed = false;
    scored.agenda = 1;
    g.corp.scored.push(scored);
    begin(&mut g, false, true);
    g.side = Corp;
    g.apply(Action::Ability {
        uid: agenda,
        index: 0,
    })
    .unwrap();
    g.side = Runner;
    g.apply_break(Encounter(Choice::CreditBreak(3)), &g.uid(ice), vec![1, 2])
        .unwrap();
    spend_overclock(&mut g, 3, 1);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(broken(&g), [1]);
    let mut g = restore(&g);
    g.apply(Action::Select(g.runner.hand[0].uid)).unwrap();
    assert!(g.runner.hand.is_empty() && g.funding.is_none());
    assert_eq!(broken(&g), [1]);
    assert_eq!(g.runner.credits, 7);
    assert_eq!(g.piece(overclock).unwrap().credits, 4);
}

#[test]
fn a_paid_count_without_selected_targets_must_use_the_remaining_live_rows() {
    let (mut g, _, rig) = position("enigma", &["utae"], 10);
    let overclock = g.runner.hand[0].uid;
    begin(&mut g, false, true);
    let uid = rig[0];
    current(&mut g)
        .unwrap()
        .break_history_mut()
        .strengthen(uid, 2)
        .unwrap();
    g.apply(Encounter(Choice::PerRow {
        uid,
        index: 0,
        cost: 2,
        count: 2,
    }))
    .unwrap();
    spend_overclock(&mut g, 2, 1);
    for lost in [1, 2] {
        let mut branch = restore(&g);
        for row in &mut current(&mut branch).unwrap().subs[..lost] {
            row.fired = true;
        }
        branch.begin_recording();
        decline_damage(&mut branch);
        assert_eq!(branch.runner.credits, 8);
        assert_eq!(branch.piece(overclock).unwrap().credits, 4);
        assert_eq!(active(&branch).unwrap().credits, 0);
        assert_eq!(active(&branch).unwrap().run_effects().activated, [uid]);
        assert_eq!(active(&branch).unwrap().phase, Window::EncounterIce);
        if lost == 1 {
            assert_eq!(broken(&branch), [1]);
            check_activations(&branch, "utae", 1);
        } else {
            assert!(broken(&branch).is_empty() && history(&branch).is_empty());
        }
    }
}

#[test]
fn a_copied_break_rejects_a_stale_fee_but_keeps_its_choice_after_the_fee() {
    let (mut g, ice, rig) = position(
        "enigma",
        &["baba_yaga", "gordian_blade", "stick_and_poke"],
        10,
    );
    install(&mut g, "midway_station_grid");
    let (host, from) = (rig[0], rig[1]);
    g.piece_mut(from).unwrap().host = Some(host);
    begin(&mut g, false, true);
    current(&mut g)
        .unwrap()
        .break_history_mut()
        .strengthen(host, 2)
        .unwrap();
    let activation = Encounter(Choice::Granted {
        uid: host,
        from,
        grant: Grant::Break {
            cost: 2,
            count: BreakLimit::Fixed(1),
        },
    });
    g.apply_break(activation, &g.uid(ice), vec![0]).unwrap();
    spend_overclock(&mut g, 1, 0);
    let mut stale = restore(&g);
    current(&mut stale)
        .unwrap()
        .run_effects_mut()
        .grants
        .clear();
    crate::run::encounter::refresh_rows(&mut stale).unwrap();
    assert!(stale.apply(Action::Funding(1)).is_err());
    assert_eq!(stale.runner.credits, 8);
    spend_overclock(&mut g, 1, 1);
    let mut g = restore(&g);
    current(&mut g).unwrap().run_effects_mut().grants.clear();
    crate::run::encounter::refresh_rows(&mut g).unwrap();
    decline_damage(&mut g);
    assert_eq!(
        g.actions(),
        [Encounter(Choice::Sub(0)), Encounter(Choice::Sub(1))]
    );
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    assert_eq!(g.runner.credits, 8);
    assert_eq!(crate::view::recorded(&g, Runner)["run"]["credits"], 4);
    assert_eq!(history(&g), [("baba_yaga", vec![1], 1, false)]);
}

#[test]
fn trashing_the_breaker_is_quoted_and_charged_to_the_actual_recipient() {
    for copied in [false, true] {
        for fee in [0, 1] {
            let (mut g, ice, rig) = position("rototurret", &["baba_yaga", "sharpshooter"], 8);
            let (host, program) = (rig[0], rig[1]);
            g.piece_mut(program).unwrap().host = Some(host);
            if fee > 0 {
                install(&mut g, "midway_station_grid");
            }
            begin(&mut g, false, false);
            let recipient = if copied { host } else { program };
            let activation = quote(&g, recipient);
            let offer = action(&g, &activation);
            let cost = &offer["terms"]["cost"];
            assert_eq!(offer["breakQuote"]["trashSelf"], true);
            assert_eq!(offer["breakQuote"]["price"], fee);
            assert_eq!(&offer["breakQuote"]["otherCostMessage"], cost);
            if fee > 0 {
                assert_eq!(offer["creditCost"], fee);
                assert_eq!(cost["args"]["0"], fee);
                assert_eq!(cost["args"]["1"]["key"], "Trash this card");
            } else {
                assert_eq!(cost["key"], "Trash this card");
            }
            g.apply_break(activation, &g.uid(ice), vec![0]).unwrap();
            assert_eq!(broken(&g), [0]);
            assert_eq!(g.runner.credits, 8 - fee);
            assert!(g.runner.discard.iter().any(|p| p.uid == program));
            assert_eq!(g.runner.discard.iter().any(|p| p.uid == host), copied);
        }
    }
}

#[test]
fn a_copied_counter_break_waits_for_its_fee_and_uses_the_recipients_counter() {
    let (mut g, ice, rig) = position("enigma", &["baba_yaga", "cerberus_rex_h2"], 10);
    install(&mut g, "midway_station_grid");
    let (host, from) = (rig[0], rig[1]);
    g.piece_mut(from).unwrap().host = Some(host);
    g.piece_mut(from).unwrap().power = 2;
    g.piece_mut(host).unwrap().power = 1;
    begin(&mut g, false, true);
    current(&mut g)
        .unwrap()
        .break_history_mut()
        .strengthen(host, 2)
        .unwrap();
    let activation = Encounter(Choice::Granted {
        uid: host,
        from,
        grant: Grant::Break {
            cost: 1,
            count: BreakLimit::Fixed(2),
        },
    });
    let offer = action(&g, &activation);
    assert_eq!(offer["breakQuote"]["price"], 1);
    assert_eq!(offer["breakQuote"]["breakCounter"]["type"], "power");
    assert_eq!(offer["breakQuote"]["breakCounter"]["count"], 1);
    assert_eq!(offer["terms"]["cost"]["args"]["0"], 1);
    assert_eq!(
        offer["terms"]["cost"]["args"]["1"]["key"],
        "{n} power counter"
    );
    g.apply_break(activation, &g.uid(ice), vec![1]).unwrap();
    spend_overclock(&mut g, 1, 1);
    assert!(broken(&g).is_empty());
    assert_eq!(g.piece(host).unwrap().power, 0);
    let mut g = restore(&g);
    g.begin_recording();
    decline_damage(&mut g);
    assert_eq!(g.piece(host).unwrap().power, 0);
    assert_eq!(g.piece(from).unwrap().power, 2);
    assert_eq!(history(&g), [("baba_yaga", vec![1], 1, false)]);
    assert_eq!(crate::view::recorded(&g, Runner)["run"]["credits"], 4);
}

#[test]
fn choosing_a_shared_virus_cannot_skip_the_credit_reaction() {
    let (mut g, ice, rig) = position("rototurret", &["god_of_war", "hivemind"], 10);
    install(&mut g, "midway_station_grid");
    let (breaker, shared) = (rig[0], rig[1]);
    g.piece_mut(breaker).unwrap().virus = 1;
    g.piece_mut(shared).unwrap().virus = 1;
    begin(&mut g, false, true);
    let activation = Encounter(Choice::Break {
        uid: breaker,
        cost: 1,
        count: BreakLimit::Fixed(1),
    });
    g.apply_break(activation, &g.uid(ice), vec![1]).unwrap();
    spend_overclock(&mut g, 1, 1);
    let mut stale = restore(&g);
    current(&mut stale).unwrap().subs[1].fired = true;
    assert!(stale.apply(Action::Runner(Pick(shared))).is_err());
    assert_eq!(stale.piece(shared).unwrap().virus, 1);
    assert!(broken(&stale).is_empty());
    for paid in [breaker, shared] {
        let mut branch = restore(&g);
        branch.apply(Action::Runner(Pick(paid))).unwrap();
        assert!(broken(&branch).is_empty());
        let mut changed = restore(&branch);
        current(&mut changed).unwrap().subs[1].fired = true;
        decline_damage(&mut changed);
        assert_eq!(broken(&changed), [0]);
        assert_eq!(changed.piece(paid).unwrap().virus, 0);
        let mut branch = restore(&branch);
        branch.begin_recording();
        decline_damage(&mut branch);
        assert_eq!(history(&branch), [("god_of_war", vec![1], 1, false)]);
        for uid in [breaker, shared] {
            assert_eq!(branch.piece(uid).unwrap().virus, i16::from(uid != paid));
        }
        assert_eq!(crate::view::recorded(&branch, Runner)["run"]["credits"], 4);
    }
}

/// :469 · Endurance enables Poison Vial and the last charge trashes it.
#[test]
fn the_first_power_break_enables_a_different_installed_tool() {
    let (mut g, ice, rig) = position("pharos", &["endurance", "poison_vial"], 10);
    g.piece_mut(rig[0]).unwrap().power = 2;
    g.piece_mut(rig[1]).unwrap().power = 1;
    begin(&mut g, false, false);
    assert!(
        !g.actions()
            .iter()
            .any(|a| action(&g, a)["card"] == g.uid(rig[1]))
    );
    let all = quote(&g, rig[0]);
    assert!(
        g.apply_break(all.clone(), &g.uid(ice), vec![0, 1, 2])
            .is_err()
    );
    g.apply_break(all, &g.uid(ice), vec![0, 2]).unwrap();
    assert_eq!(g.piece(rig[0]).unwrap().power, 0);
    g.apply_break(quote(&g, rig[1]), &g.uid(ice), vec![1])
        .unwrap();
    assert_eq!(g.runner.discard[0].uid, rig[1]);
    assert_eq!(broken(&g).len(), 3);
    assert_eq!(
        history(&g),
        [
            ("endurance", vec![0, 2], 1, false),
            ("poison_vial", vec![1], 0, true)
        ]
    );
}

/// :487 · Lobisomem spends one power and an exact credit amount for the entire batch.
#[test]
fn the_exact_credit_batch_spends_power_only_after_validating_all_rows() {
    let (mut g, ice, rig) = position("pharos", &["lobisomem"], 10);
    g.piece_mut(rig[0]).unwrap().power = 1;
    begin(&mut g, false, false);
    for _ in 0..2 {
        g.apply(pump(&g, rig[0])).unwrap();
    }
    let two = offered(&g, |v| v["breakQuote"]["exact"] == 2);
    assert!(g.apply_break(two.clone(), &g.uid(ice), vec![2]).is_err());
    g.apply_break(two, &g.uid(ice), vec![1, 2]).unwrap();
    assert_eq!(broken(&g), [1, 2]);
    assert_eq!(g.piece(rig[0]).unwrap().power, 0);
    assert_eq!(g.runner.credits, 6);
}

/// :499 · The discarded Boomerang can be shuffled back under a fresh handle.
#[test]
fn the_break_keeps_its_historical_source_after_the_copy_is_shuffled_back() {
    let (mut g, ice, rig) = position("pharos", &["boomerang"], 10);
    let uid = rig[0];
    g.trigger(uid, Event::Installed).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(Pick(ice))).unwrap();
    begin(&mut g, false, false);
    let handle = g.piece(uid).unwrap().handle;
    g.apply_break(quote(&g, uid), &g.uid(ice), vec![1, 2])
        .unwrap();
    assert_eq!(g.runner.discard[0].uid, uid);
    assert_eq!(broken(&g), [1, 2]);
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.apply(Action::Runner(Pick(uid))).unwrap();
    let returned = g.runner.deck.iter().find(|p| p.uid == uid).unwrap();
    assert_ne!(returned.handle, handle);
    let source = g
        .activity()
        .events
        .iter()
        .find_map(|e| match e.fact {
            Occurrence::Broken { source, .. } => Some(source),
            _ => None,
        })
        .unwrap();
    assert_eq!((source.uid, source.handle), (uid, handle));
}

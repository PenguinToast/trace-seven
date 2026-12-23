//! Exercise the resource ledger against independent event and board facts.
//! Mutate receipts after projection so their own summaries cannot validate them.
use super::*;
use trace7_live::manual::{EventId, Origin, Rule};
use trace7_rules::Game;
mod check;

fn position(
    side: Side,
    clicks: u8,
    corp: &[&str],
    runner: &[&str],
    root: Value,
    rig: Value,
) -> Table {
    Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"turns":3,"side":side,"clicks":clicks,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":["hedge_fund","ice_wall","palisade"],"hand":corp},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "deck":["diesel","sure_gamble","diesel"],"hand":runner},
        "servers":if root.is_null(){json!([])}else{json!([{"id":"remote1","root":[root]}])},
        "rig":rig
    }))
}

fn setup(t: Table, prepare: impl FnOnce(&mut Game)) -> Table {
    let mut g = t.game.trusted_game().clone();
    prepare(&mut g);
    Table::new(ManualMatch::opened(g))
}

pub(super) fn before(t: &Table) -> Frame {
    let snapshot = Frame {
        seats: SIDES.map(|s| board::view(&t.game, s)),
        observers: None,
    };
    // A suspended answer may end a run started several decisions ago.
    // Only the events that viewer actually received can serve as parents.
    let prior = |viewer: &str| {
        let mut view = snapshot.view(viewer);
        let mut events = Vec::new();
        for frame in &t.frames {
            events.extend_from_slice(check::items(&frame.view(viewer)["events"]));
        }
        view["events"] = Value::Array(events);
        view
    };
    Frame {
        seats: ["corp", "runner"].map(prior),
        observers: Some(["public", "omni"].map(prior)),
    }
}

// The reference also exercises direct mutations without an intervening player
// action. Reopen their journal as a separate authenticated native frame.
pub(super) fn project(t: &Table, game: Game, history: &Activity) -> Frame {
    let next = ManualMatch::opened(game);
    let at = binding(&next);
    let (_, saved) = at.save_step(&next, history, None).unwrap();
    let (next, history) = at.resume_step::<Activity>(&saved).unwrap();
    let mut events = Events::derive(&next, &history);
    events.bind_slots(&Slots::capture(&t.game));
    let seats = SIDES.map(|seat| {
        let mut view = board::view(&next, seat);
        events.project(&next, seat, Corp, "continue", &mut view);
        view
    });
    let (observers, _) = crate::native::matches::timeline::test_tracks(
        &next, events, Corp, "continue", &seats, None,
    );
    Frame {
        seats,
        observers: Some(observers),
    }
}

pub(super) fn journal(facts: impl IntoIterator<Item = (Cause, Fact)>) -> Activity {
    let mut history = Activity::default();
    for (i, (cause, fact)) in facts.into_iter().enumerate() {
        let invocation = i as u64 + 1;
        history.events.push(JournalEntry {
            id: EventId::from_raw(invocation),
            parent: None,
            origin: Origin {
                invocation,
                cause,
                public_slot: cause.source().is_some(),
                face: 0,
            },
            fact,
        })
    }
    history
}

fn advance(t: &mut Table) {
    for _ in 0..12 {
        if t.last()[0]["resources"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
        {
            return;
        }
        t.apply(Action::Continue);
    }
    panic!("no payout")
}

pub(super) fn verify(
    previous: &Frame,
    next: &Frame,
    mut assertions: impl FnMut(&str, &Value, &[Value], &dyn Fn(&[Value])),
) {
    for viewer in ["corp", "runner", "omni", "public"] {
        let old = previous.view(viewer);
        let view = next.view(viewer);
        let rows = view["resources"].as_array().map_or(&[][..], Vec::as_slice);
        let audit = |rows: &[Value]| check::ledger(&old, &view, viewer, rows);
        if let Err(problem) = audit(rows) {
            panic!(
                "{viewer} {problem}\nrows {}\nlines {}\nevents {}",
                view["resources"], view["logMessages"], view["events"]
            );
        }
        assertions(viewer, &view, rows, &|changed| {
            assert!(audit(changed).is_err(), "accepted {changed:?}")
        })
    }
}

fn tamper(row: &Value, key: &str, value: Value) -> Value {
    let mut copy = row.clone();
    copy[key] = value;
    copy
}

fn hedge(previous_credit: bool) -> (Frame, Table) {
    let mut t = position(Corp, 3, &["hedge_fund"], &[], Value::Null, json!([]));
    if previous_credit {
        t.step(Action::Credit);
    }
    let old = before(&t);
    let uid = t.game.trusted_game().corp.hand[0].uid;
    t.step(Action::Play { uid, cost: 5 });
    (old, t)
}

#[test]
fn hedge_fund_has_one_gain_distinct_from_the_price_and_play() {
    let (old, t) = hedge(false);
    verify(&old, t.frames.last().unwrap(), |_, _, rows, reject| {
        let [cost, gain] = rows else {
            panic!("expected price and payout")
        };
        assert_eq!(cost["amount"], -5);
        assert_eq!(cost["reason"], "paid");
        assert_eq!(gain["amount"], 9);
        assert_ne!(cost["owner"], gain["owner"]);
        for owner in [
            cost["owner"].clone(),
            json!(3),
            json!("unannounced"),
            json!("payment"),
        ] {
            reject(&[cost.clone(), tamper(gain, "owner", owner)]);
        }
        reject(&rows[..1]);
        reject(&[cost.clone(), gain.clone(), gain.clone()]);
        for (key, value) in [
            ("amount", json!(4)),
            ("amount", json!(-9)),
            ("sourceId", json!("sure_gamble")),
            ("source", json!("Sure Gamble")),
        ] {
            reject(&[cost.clone(), tamper(gain, key, value)]);
        }
    });
}

#[test]
fn only_new_play_captions_and_silent_resolutions_require_a_current_cause() {
    let (_, t) = hedge(true);
    let view = t.frames.last().unwrap().view("public");
    let mut lines = t
        .frames
        .iter()
        .flat_map(|f| check::items(&f.view("public")["logMessages"]).to_vec())
        .collect::<Vec<_>>();
    let events = check::items(&view["events"]);
    let count = view["logCount"].as_u64().unwrap() as usize;
    let from = count - check::items(&view["logMessages"]).len();
    assert_eq!(lines.len(), count);
    assert!(from > 0);
    let prior = t.frames.first().unwrap().view("public");
    let test = |lines: &[Value], events: &[Value]| {
        check::causes(&lines[from..], from, events, check::items(&prior["events"]))
    };
    assert_eq!(test(&lines, events), Ok(()));
    lines[0].as_object_mut().unwrap().remove("cause");
    assert_eq!(test(&lines, events), Ok(()));
    for cause in [
        Value::Null,
        json!({"kind":"hidden","uid":events[0]["uid"]}),
        json!({"kind":"entry","at":count}),
    ] {
        let mut damaged = lines.clone();
        damaged.last_mut().unwrap()["cause"] = cause;
        assert!(test(&damaged, events).is_err());
    }
    let mut damaged = events.to_vec();
    let resolve = damaged.last_mut().unwrap();
    assert_eq!(resolve["kind"], "resolve");
    resolve.as_object_mut().unwrap().remove("cause");
    assert!(test(&lines, &damaged).is_err());
}

#[test]
fn loss_and_gain_preserve_order_across_private_lines() {
    let t = ledger::table(
        "the_syndicate_profit_over_principle",
        json!(["hedge_fund"]),
        json!(["makler"]),
        json!([{"id":"hq","ice":[{"id":"palisade","rezzed":true}]}]),
        5,
        0,
    );
    let g = t.game.trusted_game();
    let change = |delta| {
        Fact::Credits(Transaction {
            side: Runner,
            pool: Pool::Credits,
            delta,
            loss: delta < 0,
            purpose: None,
        })
    };
    let history = journal([
        (
            Cause::Card((&g.server("hq").unwrap().ice[0]).into()),
            change(-2),
        ),
        (
            Cause::Rule(Rule::Action),
            Fact::Look {
                side: Corp,
                deck: Corp,
                ids: vec![g.corp.deck[0].id],
                public_count: false,
                revealed: false,
            },
        ),
        (Cause::Card((&g.rig[0]).into()), change(2)),
    ]);
    verify(
        &before(&t),
        &project(&t, g.clone(), &history),
        |viewer, _, rows, reject| {
            let [loss, gain] = rows else {
                panic!("two changes")
            };
            assert_eq!(loss["amount"], -2);
            assert_eq!(gain["amount"], 2);
            assert_eq!(loss["sourceId"], "palisade");
            assert_eq!(gain["sourceId"], "makler");
            assert_eq!(
                gain["owner"].as_u64().unwrap() - loss["owner"].as_u64().unwrap(),
                if matches!(viewer, "corp" | "omni") {
                    2
                } else {
                    1
                }
            );
            reject(&rows[1..]);
            reject(&[gain.clone(), loss.clone()]);
            reject(&[tamper(loss, "side", json!("corp")), gain.clone()]);
            reject(&[tamper(loss, "source", gain["source"].clone()), gain.clone()]);
        },
    );
}

#[test]
fn final_campaign_payout_debits_exactly_the_departing_copy() {
    let mut t = position(
        Runner,
        0,
        &[],
        &[],
        json!({"id":"nico_campaign","rezzed":true,"counters":{"credit":3}}),
        json!([]),
    );
    let old = before(&t);
    t.step(Action::EndTurn);
    advance(&mut t);
    verify(&old, t.frames.last().unwrap(), |_, _, rows, reject| {
        let [debit, gain] = rows else {
            panic!("one payout")
        };
        assert_eq!(debit["amount"], -3);
        assert_eq!(gain["amount"], 3);
        reject(&rows[1..]);
        reject(&[debit.clone(), debit.clone(), gain.clone()]);
        reject(&[
            tamper(debit, "bankUid", json!("other")),
            tamper(gain, "sourceUid", json!("other")),
        ]);
        for (key, value) in [
            ("owner", json!(gain["owner"].as_u64().unwrap() + 1)),
            ("amount", json!(-2)),
            ("bankUid", json!("other")),
            ("bank", json!("Daily Casts")),
            ("owner", json!("bank")),
        ] {
            reject(&[tamper(debit, key, value), gain.clone()]);
        }
    });
}

#[test]
fn scored_reserve_survives_exchange_after_paying_from_the_same_copy() {
    let mut t = position(
        Corp,
        0,
        &["hostile_takeover"],
        &[],
        json!({"id":"corporate_sales_team","counters":{"advancement":4}}),
        json!(["turntable"]),
    );
    let uid = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
    t.step(Action::Score(uid));
    let g = t.game.trusted_game();
    let bank = g.handle(&g.corp.scored[0]);
    assert_eq!(g.corp.scored[0].credits, 10);
    let old = before(&t);
    t.step(Action::EndTurn);
    advance(&mut t);
    verify(&old, t.frames.last().unwrap(), |_, _, rows, reject| {
        let [debit, gain] = rows else {
            panic!("one payout")
        };
        assert_eq!(debit["bankUid"], bank);
        assert_eq!(gain["sourceUid"], bank);
        assert_eq!(gain["amount"], 1);
        reject(&rows[1..]);
    });
    // Exchange via a real steal so movement, ownership, points and counters
    // all pass through the same authenticated replay path as the payout.
    t.step(Action::Run("hq".into()));
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::Central | RunChoice::Steal)));
    if t.game.trusted_game().runner.scored.is_empty() {
        t.step(Action::Encounter(RunChoice::Steal));
    }
    let paid = before(&t);
    t.step(Action::Select(uid));
    let g = t.game.trusted_game();
    assert_eq!(g.corp.scored[0].id.name(), "hostile_takeover");
    assert_eq!(g.runner.scored[0].credits, 9);
    verify(&paid, t.frames.last().unwrap(), |_, view, rows, _| {
        assert_eq!(view["runner"]["scored"][0]["uid"], bank);
        assert_eq!(view["runner"]["scored"][0]["counters"]["credit"], 9);
        assert!(rows.is_empty());
    });
}

#[test]
fn heist_failure_income_belongs_to_the_system_not_the_runner_ending_the_turn() {
    use trace7_heist::{
        Attempt, Job, Outcome, Route, System,
        loadout::{Loadout, Runner as Pilot},
        opponent::Opponent,
    };
    use trace7_rules::{heist::Raid, id};
    // Tailwind (internal key Slipstream) replaces edition 5's Surveillance.
    let mut t = setup(
        position(
            Runner,
            4,
            &[],
            &[],
            json!({"id":"heist_upgrade_slipstream","rezzed":true}),
            json!([]),
        ),
        |g| {
            let signature = id("docklands_pass").unwrap();
            let mut route = Route::deal(1, None, signature, None, Job::Warehouse).unwrap();
            route.job = Job::Hq;
            for site in &mut route.sites {
                site.result = Some(Outcome::Off);
            }
            route.sites[0].system = System::Slipstream;
            route.sites[0].result = Some(Outcome::Scored);
            let kit = Loadout {
                runner: Pilot::Criminal,
                signature,
                loot: vec![],
                kit_count: Some(0),
                guests: vec![],
                suppliers: vec![],
                lender: None,
                lead: None,
                sideboard: None,
                gear: None,
            };
            let attempt =
                Attempt::new(route, kit, Opponent::choose("systems", None, &[]), 2).unwrap();
            g.heist = Some(Raid::new(attempt, None));
            g.begin_raid().unwrap();
        },
    );
    for _ in 0..4 {
        t.step(Action::Credit);
    }
    let old = before(&t);
    t.step(Action::EndTurn);
    advance(&mut t);
    verify(&old, t.frames.last().unwrap(), |_, view, rows, reject| {
        let [reward] = rows else {
            panic!("one system reward")
        };
        assert_eq!(reward["side"], "corp");
        assert_eq!(reward["amount"], 2);
        assert_eq!(reward["source"], "Tailwind");
        assert_eq!(reward["activation"], "system");
        let cause = ledger::owner(view, reward);
        assert_eq!(cause["type"], "system");
        assert_eq!(cause["cause"]["id"], "heist_upgrade_slipstream");
        reject(&[tamper(reward, "source", json!("End turn"))]);
        reject(&[]);
    });
}

#[test]
fn equal_tags_are_distinct_and_ordered_around_bad_publicity() {
    let t = position(Corp, 3, &[], &[], Value::Null, json!([]));
    let mut g = t.game.trusted_game().clone();
    g.runner.tags = 2;
    g.bad_pub = 1;
    let tag = || Fact::Tags {
        by: Corp,
        delta: 1,
        purpose: None,
    };
    let history =
        journal([tag(), Fact::BadPublicity(1), tag()].map(|f| (Cause::Rule(Rule::Action), f)));
    verify(
        &before(&t),
        &project(&t, g, &history),
        |_, _, rows, reject| {
            let [first, bad, last] = rows else {
                panic!("tags around bad publicity")
            };
            assert_eq!(first["kind"], "tags");
            assert_eq!(bad["kind"], "badPub");
            assert_eq!(last["kind"], "tags");
            reject(&[last.clone(), bad.clone(), first.clone()]);
            reject(&[
                first.clone(),
                tamper(bad, "owner", first["owner"].clone()),
                last.clone(),
            ]);
            reject(&[first.clone(), last.clone()]);
        },
    );
}

#[test]
fn cashing_out_clears_the_harvester_on_trash_before_the_gain() {
    let mut t = position(
        Corp,
        3,
        &[],
        &[],
        json!({"id":"cybersand_harvester","rezzed":true,"counters":{"credit":3}}),
        json!([]),
    );
    let uid = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
    let old = before(&t);
    t.choose(|a| matches!(a,Action::Ability{uid:copy,..} if *copy==uid));
    verify(&old, t.frames.last().unwrap(), |_, _, rows, reject| {
        let [clear, gain] = rows else {
            panic!("clear then gain")
        };
        assert_eq!(clear["amount"], -3);
        assert_eq!(gain["amount"], 3);
        assert!(clear["owner"].as_u64().unwrap() < gain["owner"].as_u64().unwrap());
        reject(&[tamper(clear, "owner", gain["owner"].clone()), gain.clone()]);
        reject(&rows[1..]);
    });
}

fn installed(print: &str) -> (Frame, Table) {
    let mut t = position(Runner, 4, &[], &[print], Value::Null, json!([]));
    t.step(Action::Credit);
    let old = before(&t);
    t.choose(|a| matches!(a, Action::Install { .. }));
    (old, t)
}

#[test]
fn telework_load_belongs_to_the_install_and_covers_the_entire_bank() {
    let (old, t) = installed("telework_contract");
    let g = t.game.trusted_game();
    let bank = g.handle(&g.rig[0]);
    verify(&old, t.frames.last().unwrap(), |_, _, rows, reject| {
        let [cost, load] = rows else {
            panic!("cost and load")
        };
        assert_eq!(load["amount"], 9);
        assert_eq!(load["bankUid"], bank);
        reject(&rows[..1]);
        for (key, value) in [
            ("bankUid", Value::Null),
            ("amount", json!(8)),
            ("owner", json!(1)),
            ("owner", json!("bank")),
        ] {
            reject(&[cost.clone(), tamper(load, key, value)]);
        }
    });
}

#[test]
fn recurring_credit_refills_are_separate_for_identity_and_identical_hardware() {
    let mut t = setup(
        position(
            Corp,
            0,
            &[],
            &[],
            Value::Null,
            json!(["cezve",{"id":"cezve","counters":{"credit":1}}]),
        ),
        |g| {
            g.runner.identity.id = trace7_rules::id("reboot_whizzard_master_gamer").unwrap();
            g.runner.identity.credits = 0;
            g.rig[0].credits = 0;
        },
    );
    let g = t.game.trusted_game();
    let handles = [&g.runner.identity, &g.rig[0], &g.rig[1]].map(|p| g.handle(p));
    let old = before(&t);
    t.step(Action::EndTurn);
    advance(&mut t);
    verify(&old, t.frames.last().unwrap(), |_, view, rows, reject| {
        let [refill, full, partial] = rows else {
            panic!("three refills")
        };
        for ((uid, amount), row) in handles.iter().zip([3, 2, 1]).zip(rows) {
            assert_eq!(row["bankUid"], *uid);
            assert_eq!(row["amount"], amount);
            let face = std::iter::once(&view["runner"]["identity"])
                .chain(check::items(&view["rig"]))
                .find(|face| face["uid"] == *uid)
                .unwrap();
            assert_eq!(face["recurringCredit"], true);
        }
        reject(&rows[1..]);
        reject(&[
            refill.clone(),
            tamper(full, "bankUid", json!(handles[2])),
            partial.clone(),
        ]);
    });
}

#[test]
fn clearing_a_facedown_bank_never_exposes_a_public_bank_handle() {
    let t = position(
        Corp,
        3,
        &[],
        &[],
        json!({"id":"nico_campaign","rezzed":false,"counters":{"credit":3}}),
        json!([]),
    );
    let mut g = t.game.trusted_game().clone();
    let bank = &g.server("remote1").unwrap().root[0];
    let (uid, old) = (bank.uid, g.handle(bank));
    g.begin_recording();
    g.trash(uid).unwrap();
    let history = g.activity().clone();
    verify(
        &before(&t),
        &project(&t, g, &history),
        |_, _, rows, reject| {
            let [clear] = rows else {
                panic!("one private reserve")
            };
            assert_eq!(clear["amount"], -3);
            assert!(clear.get("bankUid").is_none());
            reject(&[tamper(clear, "bankUid", json!(old))]);
        },
    );
}

#[test]
fn replacing_a_facedown_bank_retains_its_private_name_through_replay() {
    let mut t = position(
        Corp,
        3,
        &["spin_doctor"],
        &[],
        json!({"id":"nico_campaign","rezzed":false,"counters":{"credit":3}}),
        json!([]),
    );
    t.choose(|a| matches!(a, Action::Install { server: Some(site), .. } if site == "remote1"));
    let frame = t.frames.last().unwrap();
    for viewer in ["corp", "omni", "runner", "public"] {
        let view = frame.view(viewer);
        let row = check::items(&view["resources"])
            .iter()
            .find(|r| r["kind"] == "storedCredits")
            .unwrap_or_else(|| panic!("missing reserve for {viewer}"));
        assert_eq!(row["amount"], -3);
        assert!(row.get("bankUid").is_none());
        if matches!(viewer, "corp" | "omni") {
            assert_eq!(row["bank"], "Nico Campaign");
            assert_eq!(
                row["bankMessage"],
                json!({"key":"@card","args":{"0":"Nico Campaign"}})
            );
        } else {
            assert!(row.get("bank").is_none());
            assert!(row.get("bankMessage").is_none());
            assert!(!view.to_string().contains("nico_campaign"));
            assert!(!view.to_string().contains("Nico Campaign"));
        }
    }
}

#[test]
fn side_hustle_loads_on_install_then_tops_up_on_run_before_payout() {
    let (old, t) = installed("side_hustle");
    verify(&old, t.frames.last().unwrap(), |_, _, rows, _| {
        let [cost, load] = rows else {
            panic!("install cost and first credit")
        };
        assert_eq!(load["owner"], cost["owner"]);
    });
    let mut t = position(
        Runner,
        3,
        &[],
        &[],
        Value::Null,
        json!([{"id":"side_hustle","counters":{"credit":5}}]),
    );
    let old = before(&t);
    t.step(Action::Run("hq".into()));
    verify(&old, t.frames.last().unwrap(), |_, _, rows, _| {
        let [load, gain, debit] = rows else {
            panic!("load and payout")
        };
        assert_eq!(load["amount"], 1);
        assert!(load["owner"].as_u64().unwrap() < gain["owner"].as_u64().unwrap());
        assert_eq!(gain["amount"], 6);
        assert_eq!(debit["amount"], -6);
        assert_eq!(debit["owner"], gain["owner"]);
    });
}

use super::*;
use trace7_live::manual::{CorpChoice, Pool, Transaction};

const AUDIENCES: [&str; 4] = ["runner", "corp", "public", "omni"];
fn run(ice: &str, rig: Value) -> Table {
    let mut data = setup(Runner);
    data["rig"] = rig;
    data["servers"] = json!([{"id":"hq","ice":[ice]}]);
    let mut t = Table::position(data);
    t.step(Action::Run("hq".into()));
    t
}
fn gain() -> Fact {
    Fact::Credits(Transaction {
        pool: Pool::Credits,
        side: Runner,
        delta: 2,
        loss: false,
        purpose: None,
    })
}

#[test]
fn full_break_pays_each_account_before_the_first_break_refund_without_marking_an_identical_gain() {
    for recurring in [false, true] {
        let rig = if recurring {
            json!(["bukhgalter",{"id":"cezve","counters":{"credit":2}}])
        } else {
            json!(["bukhgalter"])
        };
        let mut t = run("karuna", rig);
        t.smart();
        let g = t.game.trusted_game();
        let source = Source::from(&g.rig[0]);
        let uid = g.handle(&g.rig[0]);
        let bank = g.rig.get(1).map(|p| g.handle(p));
        let balance = g.runner.credits;
        let previous = gain_audit::before(&t);
        t.choose(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
        let after = t.game.trusted_game();
        gain_audit::verify(&previous, t.frames.last().unwrap(), |_, _, rows, reject| {
            let mut bad = rows.to_vec();
            bad.last_mut().unwrap()["amount"] = 1.into();
            reject(&bad);
            reject(&rows[..rows.len() - 1]);
        });
        assert_eq!(
            after.runner.credits,
            balance - if recurring { 0 } else { 2 }
        );
        let ordinary = gain_audit::journal([(Cause::Card(source), gain())]);
        let mut projected = after.clone();
        projected.runner.credits += 2;
        projected.generation = 0;
        let next = gain_audit::project(&t, projected, &ordinary);
        for seat in AUDIENCES {
            let v = t.frames.last().unwrap().view(seat);
            let rows = cards(&v["resources"]);
            let refund = rows.last().unwrap();
            assert_eq!(refund["activation"], "refund", "{rows:?}");
            assert_eq!(refund["amount"], 2);
            assert_eq!(refund["sourceUid"], uid);
            let owner = ledger::owner(&v, refund);
            assert_eq!(cards(&v["logMessages"]).last().unwrap()["kind"], "economy");
            assert_eq!(
                refund["sourceMessage"],
                cards(&v["logMessages"]).last().unwrap()["message"]["args"]["1"]
            );
            assert_eq!(owner["action"]["kind"], "ability");
            assert_eq!(owner["action"]["uid"], uid);
            let gross = rows[..rows.len() - 1]
                .iter()
                .map(|row| {
                    assert_eq!(row["reason"], "paid");
                    assert!(row.get("activation").is_none());
                    row["amount"].as_i64().unwrap()
                })
                .sum::<i64>();
            assert_eq!(gross, -4);
            let named = rows
                .iter()
                .filter(|row| row["bank"] == "Cezve")
                .map(|row| {
                    assert_eq!(row["bankUid"].as_str(), bank.as_deref());
                    assert_eq!(row["reason"], "paid");
                    row["amount"].as_i64().unwrap()
                })
                .sum::<i64>();
            assert_eq!(named, if recurring { -2 } else { 0 }, "{rows:?}");
            let caption = cards(&v["logMessages"]).last().unwrap();
            assert_eq!(caption["action"], owner["action"]);
            assert_eq!(caption["action"]["uid"], uid);
            assert_eq!(caption["raw"], "runner gains 2 credits · Bukhgalter");
            let plain = next.view(seat);
            let other = &plain["resources"][0];
            assert!(other.get("activation").is_none());
            assert_eq!(other["sourceUid"], uid);
            assert_eq!(other["amount"], 2);
            assert_eq!(plain["logMessages"][0]["message"], caption["message"]);
        }
    }
}

#[test]
fn manual_break_pays_silently_then_announces_only_the_actual_refund() {
    let mut t = Table::new(encounter("karuna", json!(["bukhgalter"]), 10));
    for _ in 0..2 {
        t.choose(|a| matches!(a, Action::Encounter(RunChoice::Pump { .. })));
    }
    let start = t.last()[1]["logCount"].clone();
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::Break { .. })));
    assert_eq!(t.last()[1]["logCount"], start);
    let row = &t.last()[1]["resources"][0];
    assert_eq!(row["owner"], "payment");
    let pending = row["action"]["key"].clone();
    t.step(Action::Encounter(RunChoice::Sub(0)));
    let complete = cards(&t.last()[1]["events"])
        .iter()
        .find(|e| e["break"].is_object())
        .unwrap();
    assert_eq!(complete["action"]["key"], pending);
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::Break { .. })));
    assert_eq!(
        t.lines("runner").last().unwrap(),
        "runner gains 2 credits · Bukhgalter"
    );
    let refund = cards(&t.last()[1]["resources"]).last().unwrap();
    assert_eq!(refund["activation"], "refund");
    assert_eq!(refund["amount"], 2);
}

#[test]
fn same_value_payouts_from_distinct_campaigns_keep_their_owners_across_two_draws() {
    let mut data = setup(Runner);
    data["turns"] = 3.into();
    data["clicks"] = 0.into();
    data["servers"] = json!([
        {"id":"remote1","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":3}}]},
        {"id":"remote2","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":9}}]}
    ]);
    let mut t = Table::position(data);
    let g = t.game.trusted_game();
    let copies = ["remote1", "remote2"].map(|s| g.handle(&g.server(s).unwrap().root[0]));
    t.smart();
    let initial = gain_audit::before(&t);
    t.step(Action::EndTurn);
    let frame = t.frames.last().unwrap();
    gain_audit::verify(&initial, frame, |seat, v, rows, reject| {
        let gains = rows
            .iter()
            .filter(|r| r["amount"] == 3 && r["kind"] == "credits")
            .collect::<Vec<_>>();
        assert_eq!(gains.len(), 2, "{seat}: {v}");
        for id in &copies {
            let row = gains.iter().find(|r| r["sourceUid"] == *id).unwrap();
            let owner = ledger::owner(v, row);
            assert_eq!(owner["action"]["uid"], *id);
            let debit = rows
                .iter()
                .find(|r| r["bankUid"] == *id && r["amount"] == -3)
                .unwrap();
            assert_eq!(debit["owner"], row["owner"]);
        }
        let [a, b] = [&gains[0]["owner"], &gains[1]["owner"]];
        assert_ne!(a, b);
        for first in [a, b] {
            let mut wrong = rows.to_vec();
            for row in &mut wrong {
                if &row["owner"] == a {
                    row["owner"] = first.clone()
                } else if &row["owner"] == b {
                    row["owner"] = a.clone()
                }
            }
            reject(&wrong);
        }
        let lines = cards(&v["logMessages"]);
        assert_eq!(
            lines
                .iter()
                .filter(|l| l["raw"] == "corp gains 3 credits · Nico Campaign")
                .count(),
            2
        );
        assert_eq!(lines.last().unwrap()["raw"], "corp draws 1 card");
        let draws = cards(&v["events"])
            .iter()
            .filter(|e| e["kind"] == "draw")
            .collect::<Vec<_>>();
        assert_eq!(draws.len(), 2);
        assert_eq!(draws[0]["action"]["uid"], copies[0]);
        assert_ne!(draws[1]["action"]["uid"], copies[0]);
        if matches!(seat, "public" | "runner") {
            assert!(draws.iter().all(|e| e.get("cards").is_none()));
        }
    });
}

#[test]
fn paired_deposits_preserve_each_bank_before_its_payout_in_both_timing_modes() {
    for manual in [false, true] {
        let mut data = setup(Runner);
        let bank = json!({"id":"side_hustle","counters":{"credit":5}});
        data["rig"] = json!([bank, bank]);
        data["runner"]["deck"] = json!(["diesel", "diesel"]);
        let mut game = Table::position(data).game.trusted_game().clone();
        game.objective = None;
        let mut t = Table::new(ManualMatch::opened(game));
        if manual {
            let timing = Timing::manual();
            timing.configure(&mut t.game);
            t.timing = Some(timing);
        } else {
            t.smart();
        }
        t.step(Action::Run("hq".into()));
        assert_eq!(t.last()[1]["reaction"]["ordering"] == true, manual);
        if manual {
            let action = t.game.menu(Runner)[0].clone();
            t.apply(action);
        }
        for seat in AUDIENCES {
            let v = t.frames.last().unwrap().view(seat);
            let rows = cards(&v["resources"]);
            let changes = rows
                .iter()
                .map(|row| row["amount"].as_i64().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(changes, [1, 6, -6, 1, 6, -6], "{seat}: {rows:?}");
            for payout in rows.chunks_exact(3) {
                assert_eq!(payout[0]["bankUid"], payout[1]["sourceUid"]);
                assert_eq!(payout[2]["bankUid"], payout[1]["sourceUid"]);
            }
            assert_ne!(rows[1]["sourceUid"], rows[4]["sourceUid"]);
        }
    }
}

#[test]
fn hidden_income_preserves_the_amount_without_ever_disclosing_the_unrezzed_copy() {
    let mut data = setup(Corp);
    data["servers"] =
        json!([{"id":"remote1","root":[{"id":"regolith_mining_license","rezzed":false}]}]);
    let t = Table::position(data);
    let mut g = t.game.trusted_game().clone();
    let p = &g.server("remote1").unwrap().root[0];
    let hidden = Source::from(p);
    let mut history = gain_audit::journal([(
        Cause::Card(hidden),
        Fact::Credits(Transaction {
            side: Corp,
            delta: 2,
            pool: Pool::Credits,
            loss: false,
            purpose: None,
        }),
    )]);
    history.events[0].origin.public_slot = false;
    g.corp.credits += 2;
    let frame = gain_audit::project(&t, g, &history);
    for viewer in ["runner", "public"] {
        let v = frame.view(viewer);
        let change = &v["resources"][0];
        assert_eq!(change["amount"], 2);
        assert!(change.get("sourceId").is_none());
        let text = change.to_string();
        assert!(
            !text.contains("regolith_mining_license") && !text.contains("Regolith Mining License")
        );
    }
}

#[test]
fn the_first_operation_refunds_its_click_and_unpaid_variable_costs_keep_the_title_private() {
    let mut p = setup(Corp);
    p["corp"]["identity"] = "nebula_talent_management_making_stars".into();
    p["corp"]["hand"] = json!(["hedge_fund"]);
    let mut g = Table::position(p).game.trusted_game().clone();
    g.corp.identity.face = 1;
    let mut t = Table::new(ManualMatch::opened(g));
    t.choose(|a| matches!(a, Action::Play { .. }));
    let v = t.frames.last().unwrap().view("public");
    assert_eq!(v["corp"]["clicks"], 3);
    let rows = cards(&v["clickChanges"]);
    assert!(
        rows.iter().any(|row| row["amount"] == 1 || row["to"] == 3),
        "{rows:?}"
    );

    let mut p = setup(Corp);
    p["corp"]["hand"] = json!(["ip_enforcement"]);
    p["runner"]["tags"] = 2.into();
    let mut t = Table::position(p);
    t.choose(|a| matches!(a, Action::Play { .. }));
    for seat in ["runner", "public"] {
        let v = t.frames.last().unwrap().view(seat);
        assert!(!v.to_string().contains("ip_enforcement"), "{seat}");
        assert!(cards(&v["events"]).iter().all(|e| e["kind"] != "play"));
    }
    let a = t.game.menu(Corp)[0].clone();
    t.apply(a);
    assert_eq!(
        piles::witnessed(&t, "public", "play")[0]["id"],
        "ip_enforcement"
    );
}

#[test]
fn automatic_and_explicit_advancements_share_the_prompt_and_keep_distinct_causes() {
    const SOURCE: &str = "stoke_the_embers";
    let prompt = json!({"key":"Place {0} advancement counters","args":{"0":1}});
    for forced in [true, false] {
        let mut p = setup(Corp);
        p["corp"]["hand"] = json!(["ip_enforcement"]);
        p["runner"]["tags"] = 3.into();
        p["runner"]["scored"] = json!([SOURCE]);
        if !forced {
            p["rig"] = json!(["cleaver"]);
        }
        let mut t = Table::position(p);
        t.smart();
        t.choose(|a| matches!(a, Action::Play { .. }));
        t.step(Action::CorpChoice(CorpChoice::Amount(2)));
        let agenda = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
        t.step(Action::Answer(true));
        if !forced {
            let v = &t.last()[Corp as usize];
            assert_eq!(v["promptMessage"], prompt);
            let choices = menu(&t);
            assert_eq!(choices.len(), 2);
            assert!(choices.iter().all(|a| a["pickPurpose"] == "advance"));
            choose(&mut t, |a| a["id"] == SOURCE && a["kind"] == "select");
        }
        assert_eq!(t.game.trusted_game().piece(agenda).unwrap().advancement, 2);
        for seat in AUDIENCES {
            let v = t.frames.last().unwrap().view(seat);
            let lines = cards(&v["logMessages"]);
            let reminders = lines
                .iter()
                .filter(|line| line["message"]["args"]["0"] == prompt);
            let sees_source = matches!(seat, "corp" | "omni");
            let private = forced && sees_source;
            assert_eq!(reminders.count(), usize::from(private), "{seat}: {lines:?}");
            let events = cards(&v["events"]);
            let receipts = cards(&v["boardReceipts"]);
            assert_eq!(receipts.len(), 2);
            for (receipt, source) in receipts.iter().zip([SOURCE, "ip_enforcement"]) {
                assert_eq!(receipt["counter"], "advancement");
                assert_eq!(receipt["amount"], 1);
                let event = events
                    .iter()
                    .find(|e| e["eventId"] == receipt["event"])
                    .unwrap();
                // Revealing the title does not expose an installed copy as a cause.
                if source == SOURCE && !sees_source {
                    assert_eq!(event["cause"], json!({"kind":"hidden"}), "{seat}");
                } else {
                    assert_eq!(event["cause"]["id"], source, "{seat}");
                }
                assert_eq!(receipt["at"], event["at"]);
            }
            if forced {
                let offset =
                    receipts[0]["at"].as_u64().unwrap() - events[0]["at"].as_u64().unwrap();
                assert_eq!(events[0]["kind"], "reveal");
                assert_eq!(offset, 1 + u64::from(private));
            }
        }
    }
}

#[test]
fn successive_operation_effects_retain_their_own_play_reference_after_a_private_prefix() {
    let mut p = setup(Corp);
    p["corp"]["hand"] = json!(["fully_operational"]);
    p["servers"] = json!([{"id":"remote1","root":[{"id":"nico_campaign","rezzed":false}],"ice":[{"id":"palisade","rezzed":false}]}]);
    let mut t = Table::position(p);
    ledger::private_prefix(&mut t, Corp);
    t.choose(|a| matches!(a, Action::Play { .. }));
    assert_ne!(t.last()[0]["logCount"], t.last()[1]["logCount"]);
    for _ in 0..2 {
        choose(&mut t, |a| a["mode"] == "gain-2-credits");
    }
    for seat in AUDIENCES {
        let play = piles::witnessed(&t, seat, "play");
        assert_eq!(play.len(), 1);
        let mut payouts = Vec::new();
        for f in &t.frames {
            let v = f.view(seat);
            for r in cards(&v["resources"]).iter().filter(|r| r["amount"] == 2) {
                let owner = ledger::owner(&v, r);
                assert_eq!(r["sourceId"], "fully_operational");
                assert_eq!(owner["action"]["uid"], play[0]["action"]["uid"]);
                payouts.push(owner["eventId"].clone());
            }
        }
        assert_eq!(payouts.len(), 2);
        assert_ne!(payouts[0], payouts[1]);
    }

    let mut p = setup(Corp);
    p["corp"]["hand"] = json!(["predictive_planogram"]);
    let mut t = Table::position(p);
    t.choose(|a| matches!(a, Action::Play { .. }));
    let a = t.game.menu(Corp)[0].clone();
    t.apply(a);
    assert_eq!(
        t.lines("runner").last().unwrap(),
        "corp gains 3 credits · Predictive Planogram"
    );
    assert_eq!(
        piles::witnessed(&t, "runner", "resolve")[0]["destination"],
        "discard"
    );
}

#[test]
fn two_identical_tithes_keep_distinct_cascade_parents_and_seat_local_offsets() {
    let mut p = setup(Runner);
    p["servers"] = json!([{"id":"hq","ice":["tithe","tithe"]}]);
    let mut t = Table::position(p);
    ledger::private_prefix(&mut t, Corp);
    t.step(Action::Run("hq".into()));
    until(&mut t, |t| {
        t.frames
            .iter()
            .filter(|f| {
                cards(&f.seats[0]["resources"])
                    .iter()
                    .any(|r| r["sourceId"] == "tithe" && r["amount"] == 1)
            })
            .count()
            == 2
    });
    for seat in AUDIENCES {
        let mut parents = vec![];
        let mut copies = vec![];
        for frame in &t.frames {
            let v = frame.view(seat);
            for row in cards(&v["resources"])
                .iter()
                .filter(|r| r["sourceId"] == "tithe" && r["amount"] == 1)
            {
                let e = ledger::owner(&v, row);
                let fire = cards(&v["events"])
                    .iter()
                    .find(|f| f["eventId"] == e["cause"]["event"])
                    .unwrap();
                assert_eq!(fire["at"].as_u64().unwrap() + 1, e["at"]);
                let cascade = cards(&v["cascades"])
                    .iter()
                    .find(|c| c["ice"]["uid"] == row["sourceUid"])
                    .unwrap();
                assert!(cascade.get("owners").is_none());
                assert_eq!(v["receipts"], true);
                assert_eq!(cascade["owner"], fire["at"]);
                assert_eq!(cascade["event"], fire["eventId"]);
                assert_eq!(cascade["action"], fire["action"]);
                assert_eq!(fire["cause"]["id"], "tithe");
                assert_eq!(fire["cause"]["uid"], row["sourceUid"]);
                assert!(cascade.get("cause").is_none());
                parents.push(fire["eventId"].clone());
                copies.push(row["sourceUid"].clone());
            }
        }
        assert_eq!(parents.len(), 2);
        assert_ne!(parents[0], parents[1]);
        assert_ne!(copies[0], copies[1]);
    }
}

#[test]
fn interleaved_auto_break_pauses_to_confirm_the_open_funding_account() {
    let mut t = run(
        "ansel_1_0",
        json!(["echelon","cleaver","marjanah",{"id":"trickster_taka","counters":{"credit":1}},"keiko","the_twinning"]),
    );
    t.game.set_manual_funding([false, true]);
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
    assert!(t.last()[1]["funding"].is_object());
    assert!(t.last()[0].get("funding").is_none());
    choose(&mut t, |a| a["mode"] == 1);
    let v = &t.last()[1];
    let amounts = cards(&v["resources"])
        .iter()
        .map(|r| r["amount"].as_i64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(amounts, [-1, -2, 1, -1, -1, -1]);
    let rows = cards(&v["resources"]);
    assert_eq!(rows[0]["bank"], "Trickster Taka");
    assert_eq!(rows[0]["owner"], rows[1]["owner"]);
    assert_eq!(rows[2]["sourceId"], "keiko");
    assert_ne!(rows[2]["owner"], rows[1]["owner"]);
    let owners = rows[3..]
        .iter()
        .map(|r| {
            let e = ledger::owner(v, r);
            assert_eq!(r["sourceId"], "echelon");
            assert!(e["break"].is_object(), "{e}");
            e["eventId"].clone()
        })
        .collect::<Vec<_>>();
    assert_ne!(owners[0], owners[1]);
    assert_ne!(owners[1], owners[2]);
    assert_eq!(amounts[3..].iter().sum::<i64>(), -3);
}

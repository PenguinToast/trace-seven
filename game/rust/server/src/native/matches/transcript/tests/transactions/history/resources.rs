use super::*;

// resourceChanges:309
#[test]
fn whitespace_loses_only_available_pool_credits_and_the_run_owns_the_expiry() {
    let mut t = ledger::table(
        SYNDICATE,
        json!(["hedge_fund"]),
        json!([]),
        json!([{"id":"rd","ice":[{"id":"whitespace","rezzed":true}]}]),
        1,
        2,
    );
    t.step(Action::Run("rd".into()));
    for _ in 0..16 {
        if t.game.trusted_game().run.is_none() {
            break;
        }
        t.apply(Action::Continue);
    }
    assert!(t.game.trusted_game().run.is_none());
    let v = json!({"events":history(&t, "runner","events")});
    let rows = history(&t, "runner", "resources");
    assert_eq!(rows.len(), 3, "{rows:?}");
    let lines = t.lines("runner");
    for (row, kind, delta, source, label) in [
        (
            &rows[0],
            "runCredits",
            2,
            "Bad publicity",
            "Runner runs R&D",
        ),
        (
            &rows[1],
            "credits",
            -1,
            "Whitespace",
            "runner loses 1 credit · Whitespace",
        ),
        (
            &rows[2],
            "runCredits",
            -2,
            "Run ends",
            "Whitespace ends the run",
        ),
    ] {
        ledger::owner(&v, row);
        assert_eq!(row["kind"], kind);
        assert_eq!(row["side"], "runner");
        assert_eq!(row["amount"], delta);
        assert_eq!(row["source"], source);
        if source == "Whitespace" {
            assert_eq!(
                row["sourceMessage"],
                json!({"key":"@card","args":{"0":source}})
            );
        } else {
            assert_eq!(row["sourceMessage"], json!({"key":source}));
        }
        assert_eq!(lines[row["owner"].as_u64().unwrap() as usize - 1], label);
    }
    assert_eq!(rows[1]["sourceId"], "whitespace");
    assert_eq!(rows[2]["reason"], "expired");
}

use trace7_live::manual::{Location, Rule};

fn source(frame: &Value, id: &str) -> Value {
    frame
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == id)
        .unwrap_or_else(|| panic!("missing {id} in {frame}"))
        .clone()
}

fn police(v: &Value) -> &Value {
    &v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["root"].as_array().unwrap())
        .find(|p| p["id"] == "full_immersion_recstudio")
        .unwrap()["hosted"][0]
}

// resourceChanges:283
#[test]
fn recurring_credit_belongs_to_active_banks_including_fenris_and_hosted_net_police() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":SYNDICATE,"credits":8,"deck":["ice_wall"]},
        "runner":{"identity":"whizzard_master_gamer","credits":12,"deck":["diesel"],"hand":["net_celebrity","dj_fenris"]},
        "servers":[{"id":"remote1","root":[{"id":"full_immersion_recstudio","rezzed":true,"hosted":["net_police"]}]}],
        "rig":["telework_contract"]
    }));
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.choose(|a| matches!(a, Action::Install { .. }));
    t.step(Action::Name(
        trace7_rules::id("ele_smoke_scovak_cynosure_of_the_net").unwrap(),
    ));
    let views = ["runner", "corp", "public", "omni"];
    for seat in views {
        let v = t.frames.last().unwrap().view(seat);
        assert!(police(&v).get("recurringCredit").is_none());
    }
    t.choose(|a| matches!(a, Action::Rez { .. }));
    for seat in views {
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(police(&v)["recurringCredit"], true, "{seat}");
        assert_eq!(v["runner"]["identity"]["recurringCredit"], true);
        assert_eq!(
            source(&v["runner"]["other"], "net_celebrity")["recurringCredit"],
            true
        );
        let dj = source(&v["rig"], "dj_fenris");
        assert_eq!(dj["recurringCredit"], true);
        assert!(dj.get("stealthCredit").is_none());
        assert_eq!(
            dj["hosted"][0]["id"],
            "ele_smoke_scovak_cynosure_of_the_net"
        );
        assert!(dj["hosted"][0].get("recurringCredit").is_none());
        assert!(dj["hosted"][0].get("stealthCredit").is_none());
        assert!(
            source(&v["rig"], "telework_contract")
                .get("recurringCredit")
                .is_none()
        );
    }
}

// changeSummary:237. The client joins settled receipts to physical cards
// by handle, including cards nested under an installed host.
#[test]
fn only_the_settled_stealth_share_identifies_its_hosted_bank() {
    for spend in [0, 1] {
        let mut t = ledger::table(
            SYNDICATE,
            json!(["hedge_fund"]),
            json!([{"id":"djinn","hosted":[{"id":"mantle","counters":{"credit":1}}]},"blackat"]),
            json!([{"id":"hq","ice":[{"id":"hive","rezzed":true}]}]),
            5,
            0,
        );
        t.game.set_manual_funding([false, true]);
        t.step(Action::Run("hq".into()));
        t.choose(|a| matches!(a, Action::Encounter(RunChoice::Pump { cost: 2, .. })));
        let before = &t.last()[Runner as usize];
        assert!(before["funding"].is_object());
        assert!(t.last()[Corp as usize].get("funding").is_none());
        let bank = source(&before["rig"], "djinn")["hosted"][0].clone();
        assert_eq!(bank["counters"]["credit"], 1);
        assert_eq!(bank["stealthCredit"], true);
        t.step(Action::Funding(spend));
        for seat in ["runner", "corp", "public", "omni"] {
            let after = t.frames.last().unwrap().view(seat);
            let host = source(&after["rig"], "djinn");
            assert!(host.get("stealthCredit").is_none());
            let child = &host["hosted"][0];
            assert_eq!(child["uid"], bank["uid"]);
            assert_eq!(child["recurringCredit"], true);
            assert_eq!(child["stealthCredit"], true);
            assert_eq!(child["counters"]["credit"], 1 - spend);
            let paid = after["resources"].as_array().unwrap();
            let pool = paid.iter().find(|r| r["kind"] == "credits").unwrap();
            assert_eq!(pool["amount"], spend - 2);
            let debit = paid.iter().find(|r| r["kind"] == "storedCredits");
            assert_eq!(debit.is_some(), spend == 1);
            if let Some(row) = debit {
                assert_eq!(row["reason"], "paid");
                assert_eq!(row["amount"], -1);
                assert_eq!(row["bankUid"], bank["uid"]);
                assert_eq!(row["cause"], pool["cause"]);
            }
        }
    }
}

fn movement(side: Side, delta: i16) -> Fact {
    Fact::Credits(Transaction {
        side,
        pool: Pool::Credits,
        delta,
        loss: false,
        purpose: None,
    })
}

// resourceChanges:358
#[test]
fn two_prevention_payments_are_distinct_and_only_the_surviving_tag_has_a_receipt() {
    // The TS fixture gives the identity a stand-in prevention ability.
    // Journal the two costs and the one actual change to the tag balance.
    let t = Table::position(
        json!({"id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":SYNDICATE,"credits":5,"discard":["oppo_research"],"deck":["ice_wall"]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"]}}),
    );
    let mut g = t.game.trusted_game().clone();
    let op = Source::from(&g.corp.discard[0]);
    let id = Cause::Card(Source::from(&g.runner.identity));
    let history = gain_audit::journal([
        (id, movement(Runner, -1)),
        (
            Cause::Play(op),
            Fact::Tags {
                by: Corp,
                delta: 1,
                purpose: None,
            },
        ),
        (id, movement(Runner, -1)),
    ]);
    g.runner.tags += 1;
    g.runner.credits -= 2;
    let frame = gain_audit::project(&t, g, &history);
    let v = frame.view("runner");
    let rows = v["resources"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{rows:?}");
    for row in rows {
        ledger::owner(&v, row);
        assert_eq!(row["side"], "runner");
    }
    for row in [&rows[0], &rows[2]] {
        assert_eq!(row["kind"], "credits");
        assert_eq!(row["reason"], "paid");
        assert_eq!(row["sourceId"], CATALYST);
        assert_eq!(row["identity"], CATALYST);
        assert_eq!(row["amount"], -1);
        assert_eq!(row["sourceMessage"], title(id.source().unwrap()));
    }
    assert_ne!(rows[0]["owner"], rows[2]["owner"]);
    assert_ne!(rows[0]["cause"]["event"], rows[2]["cause"]["event"]);
    assert_eq!(rows[1]["kind"], "tags");
    assert_eq!(rows[1]["amount"], 1);
    assert_eq!(rows[1]["sourceId"], "oppo_research");
    assert_eq!(rows[1]["sourceMessage"], title(op));
}

// resourceChanges:402
#[test]
fn revealing_during_an_ability_cannot_retroactively_identify_its_private_source() {
    let t = ledger::table(
        SYNDICATE,
        json!(["ice_wall"]),
        json!([]),
        json!([{"id":"remote1","root":["regolith_mining_license"]}]),
        5,
        0,
    );
    let mut g = t.game.trusted_game().clone();
    let card = g
        .servers
        .iter_mut()
        .find(|s| s.id == "remote1")
        .unwrap()
        .root
        .first_mut()
        .unwrap();
    let cause = Cause::Card(Source::from(&*card));
    let mut history = gain_audit::journal([(cause, movement(Corp, 2)), (cause, movement(Corp, 1))]);
    history.events[0].origin.public_slot = false;
    history.events[1].origin = history.events[0].origin;
    history
        .modifiers
        .push(trace7_live::manual::ModifierChange::Settlement {
            debit: history.events[0].id,
            result: history.events[1].id,
        });
    card.faceup = true;
    g.corp.credits += 3;
    let frame = gain_audit::project(&t, g, &history);
    for seat in ["runner", "public"] {
        let v = frame.view(seat);
        assert_eq!(v["corp"]["credits"], 11);
        let rows = v["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        for (row, amount) in rows.iter().zip([2, 1]) {
            assert_eq!(row["amount"], amount);
            assert_eq!(row["source"], "Card ability", "{seat} {row}");
            assert!(row.get("sourceId").is_none() && row.get("sourceUid").is_none());
        }
        for field in ["logMessages", "resources", "events"] {
            let payload = v[field].to_string();
            assert!(
                !payload.contains("regolith_mining_license")
                    && !payload.contains("Regolith Mining License"),
                "{field} {payload}"
            );
        }
    }
}

// resourceChanges:421
#[test]
fn a_second_ice_install_from_public_archives_keeps_the_fee_anonymous() {
    let t = Table::position(
        json!({"id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":SYNDICATE,"credits":5,"discard":[{"id":"ping","faceup":true}],"deck":["ice_wall"]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"]},
        "servers":[{"id":"rd","ice":["whitespace"]}]}),
    );
    let mut g = t.game.trusted_game().clone();
    let mut ping = g.corp.discard.pop().unwrap();
    assert!(ping.faceup);
    ping.faceup = false;
    ping.handle += 100;
    let card = Source::from(&ping);
    let cause = Cause::Rule(Rule::Install);
    let mut history = gain_audit::journal([
        (
            cause,
            Fact::Credits(Transaction {
                side: Corp,
                pool: Pool::Credits,
                delta: -1,
                loss: false,
                purpose: Some(PaymentReason::Install(card.uid)),
            }),
        ),
        (
            cause,
            Fact::Installed {
                public: false,
                server: Some("rd".into()),
                card,
                from: Location::Discard,
                hand: None,
                host: None,
                click_cost: 0,
                swap: None,
            },
        ),
    ]);
    history.events[1].origin = history.events[0].origin;
    history
        .modifiers
        .push(trace7_live::manual::ModifierChange::Settlement {
            debit: history.events[0].id,
            result: history.events[1].id,
        });
    g.corp.credits -= 1;
    g.servers
        .iter_mut()
        .find(|s| s.id == "rd")
        .unwrap()
        .ice
        .push(ping);
    let frame = gain_audit::project(&t, g, &history);
    for seat in VIEWERS {
        let v = frame.view(seat);
        let rows = v["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(ledger::owner(&v, row)["kind"], "install");
        assert_eq!(row["side"], "corp");
        assert_eq!(row["kind"], "credits");
        assert_eq!(row["reason"], "paid");
        assert_eq!(row["amount"], -1);
        if seat == "corp" {
            assert_eq!(row["sourceId"], "ping");
            assert_eq!(row["sourceMessage"], title(card));
        } else {
            assert_eq!(row["source"], "Install");
            assert_eq!(row["sourceMessage"], json!({"key":"Install"}));
            assert!(row.get("sourceId").is_none() && row.get("sourceUid").is_none());
        }
    }
}

// resourceChanges:380
#[test]
fn both_balances_restore_from_the_exact_final_telework_payout() {
    let mut t = ledger::table(
        SYNDICATE,
        json!(["ice_wall"]),
        json!([{"id":"telework_contract","counters":{"credit":3}}]),
        json!([]),
        5,
        0,
    );
    let g = t.game.trusted_game();
    let uid = g.rig[0].uid;
    let source = g.handle(&g.rig[0]);
    t.step(Action::Ability { uid, index: 0 });
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == uid)
    );
    let v = &t.last()[Corp as usize];
    let mut compact = playback::compact(v.clone()).unwrap();
    let balances = compact["resources"].as_array().unwrap();
    assert_eq!(balances.len(), 2);
    for r in balances {
        assert!(r.get("bankUid").is_none() && r.get("sourceUid").is_none());
        assert_eq!(r["owner"], balances[0]["owner"]);
    }
    assert_eq!(balances[0]["via"], "bank");
    assert_eq!(balances[1]["via"], "copy");
    playback::messages::expand(&mut compact).unwrap();
    assert_eq!(compact["resources"], v["resources"]);
    let debit = &compact["resources"][0];
    let gain = &compact["resources"][1];
    assert_eq!(debit["bankUid"], source);
    assert_eq!(gain["sourceUid"], source);
    assert_eq!(debit["cause"], gain["cause"]);
    ledger::owner(&compact, debit);
    ledger::owner(&compact, gain);
}

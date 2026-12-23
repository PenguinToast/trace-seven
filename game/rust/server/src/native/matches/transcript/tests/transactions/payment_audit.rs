//! Adversarial ledger checks for tests/engine/paymentAudit.test.ts. The
//! expected costs come from the fixture's choices and their results, never
//! from the credit delta or rendered announcement. Table reopens every step.
use super::ledger::{has_owner, table};
use super::*;

#[derive(Clone, Copy, Debug)]
enum Account<'a> {
    Pool,
    Run,
    Bank(&'a str, &'a str),
}

#[derive(Clone, Copy, Debug)]
struct Charge<'a> {
    side: &'static str,
    source: Option<&'a str>,
    owner: Option<&'a Value>,
    account: Account<'a>,
    cost: i64,
}

impl<'a> Charge<'a> {
    fn runner(source: &'a str, cost: i64, owner: &'a Value) -> Self {
        Self {
            side: "runner",
            source: Some(source),
            cost,
            owner: Some(owner),
            account: Account::Pool,
        }
    }
}

fn events(v: &Value) -> impl Iterator<Item = &Value> {
    v["events"].as_array().into_iter().flatten()
}

fn rows(v: &Value) -> &[Value] {
    v["resources"].as_array().map_or(&[], Vec::as_slice)
}

fn check(rows: &[Value], expected: &[Charge<'_>]) -> std::result::Result<(), &'static str> {
    let mut paid = rows.iter().filter(|d| d["reason"] == "paid");
    for claim in expected {
        let row = paid.next().ok_or("missing payment")?;
        if row["side"] != claim.side || claim.source.is_some_and(|id| row["sourceId"] != id) {
            return Err("wrong source");
        }
        if !match claim.owner {
            Some(event) => has_owner(row, event),
            None => row["owner"] == "payment",
        } {
            return Err("wrong payment owner");
        }
        let account = match claim.account {
            Account::Pool => row["kind"] == "credits",
            Account::Run => row["kind"] == "runCredits",
            Account::Bank(uid, title) => {
                row["kind"] == "storedCredits"
                    && row["bankUid"] == uid
                    && row["bank"] == title
                    && row["bankMessage"] == json!({"key":"@card","args":{"0":title}})
            }
        };
        if !account || claim.cost <= 0 || row["amount"] != -claim.cost {
            return Err("wrong payment account or amount");
        }
    }
    if paid.next().is_some() {
        return Err("duplicate debit");
    }
    Ok(())
}

fn audit(v: &Value, expected: &[Charge<'_>]) {
    if let Err(e) = check(rows(v), expected) {
        panic!("{e} for {expected:?}: {:?}", rows(v));
    }
}

fn runner(hand: Value) -> Table {
    Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"hand":hand,"deck":["diesel"]}
    }))
}

#[test]
fn plays_and_installs_cannot_borrow_a_payout_or_duplicate_a_pool_debit() {
    for (print, kind) in [("sure_gamble", "play"), ("telework_contract", "install")] {
        let mut t = runner(json!([print]));
        let cost = i64::from(trace7_live::manual::id(print).unwrap().card().cost.unwrap());
        t.choose(|a| matches!(a, Action::Play { .. } | Action::Install { .. }));
        let v = &t.last()[Runner as usize];
        let event = events(v)
            .find(|e| e["kind"] == kind && e["id"] == print)
            .unwrap();
        let expected = [Charge::runner(print, cost, event)];
        audit(v, &expected);
        let [paid, effect] = rows(v) else {
            panic!("expected payment then gain: {:?}", rows(v))
        };
        assert!(effect["amount"].as_i64().unwrap() > 0);
        for mut changed in [
            vec![effect.clone()],
            vec![paid.clone(), paid.clone(), effect.clone()],
        ] {
            assert!(check(&changed, &expected).is_err());
            if cost > 1 && changed.len() == 3 {
                changed[0]["amount"] = (-1).into();
                changed[1]["amount"] = (1 - cost).into();
                assert!(check(&changed, &expected).is_err());
            }
        }
        for (key, value) in [("owner", json!(0)), ("sourceId", json!("other"))] {
            let mut changed = rows(v).to_vec();
            changed[0][key] = value;
            assert!(check(&changed, &expected).is_err());
        }
    }
}

fn encounter_gate(server: &str) -> Table {
    let mut t = table(
        "the_syndicate_profit_over_principle",
        json!(["hedge_fund"]),
        json!(["bukhgalter"]),
        json!([{"id":server,"ice":["karuna"],"root":[]}]),
        10,
        0,
    );
    t.step(Action::Run(server.into()));
    t
}

fn paid_actions(v: &Value) -> Vec<Charge<'_>> {
    events(v)
        .filter(|e| e["type"] == "payment" || e["break"].is_object())
        .map(|e| Charge::runner("bukhgalter", 1, e))
        .collect()
}

#[test]
fn equal_boosts_and_breaks_own_individual_debits_in_activation_order() {
    let mut t = encounter_gate("rd");
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
    let v = &t.last()[Runner as usize];
    let expected = paid_actions(v);
    assert_eq!(expected.len(), 4);
    audit(v, &expected);
    let [a, b, c, d, refund] = rows(v) else {
        panic!("expected four uses and a refund")
    };
    assert_eq!(refund["amount"], 2);
    let mut wrong = d.clone();
    wrong["owner"] = refund["owner"].clone();
    for changes in [
        [b, a, c, d, refund],
        [a, b, d, c, refund],
        [a, a, c, d, refund],
        [a, b, c, &wrong, refund],
    ] {
        assert!(check(&changes.map(Clone::clone), &expected).is_err());
    }
}

#[test]
fn manual_break_suspends_its_own_charge_only_when_a_target_is_needed() {
    let mut t = Table::new(encounter("karuna", json!(["bukhgalter"]), 10));
    let uid = t.game.trusted_game().handle(&t.game.trusted_game().rig[0]);
    for _ in 0..2 {
        t.choose(|a| matches!(a, Action::Encounter(RunChoice::Pump { .. })));
        let v = &t.last()[Runner as usize];
        let expected = paid_actions(v);
        assert_eq!(expected.len(), 1);
        audit(v, &expected);
    }
    let break_one =
        |t: &mut Table| t.choose(|a| matches!(a, Action::Encounter(RunChoice::Break { .. })));
    break_one(&mut t);
    let v = &t.last()[Runner as usize];
    audit(
        v,
        &[Charge {
            side: "runner",
            source: Some("bukhgalter"),
            cost: 1,
            owner: None,
            account: Account::Pool,
        }],
    );
    let pending = rows(v)[0].clone();
    assert_eq!(
        pending["cause"],
        json!({"kind":"card","id":"bukhgalter","uid":uid})
    );
    assert!(pending["action"]["key"].is_string());
    t.step(Action::Encounter(RunChoice::Sub(0)));
    let v = &t.last()[Runner as usize];
    audit(v, &[]);
    let broken = events(v).find(|e| e["break"].is_object()).unwrap();
    assert_eq!(broken["action"], pending["action"]);
    break_one(&mut t);
    let v = &t.last()[Runner as usize];
    let expected = paid_actions(v);
    assert_eq!(expected.len(), 1);
    audit(v, &expected);
    let mut changed = rows(v).to_vec();
    assert_ne!(changed[0]["action"]["key"], pending["action"]["key"]);
    changed[0]["owner"] = "payment".into();
    assert!(check(&changed, &expected).is_err());
}

#[test]
fn sealed_bids_charge_together_but_trace_charges_before_the_runner_responds() {
    for kind in ["psi", "trace"] {
        let psi = kind == "psi";
        let mut t = if psi {
            let mut t = table(
                "the_syndicate_profit_over_principle",
                json!(["hedge_fund"]),
                json!([]),
                json!([{"id":"hq","root":[{"id":"adrian_seis","rezzed":true}]}]),
                10,
                0,
            );
            t.step(Action::Run("hq".into()));
            t
        } else {
            super::operation_modes::operation("scapenet", [8, 10])
        };
        let initial = t.game.trusted_game().corp.credits;
        t.step(Action::Bid(1));
        let v = &t.last()[Corp as usize];
        let corp = Charge {
            side: "corp",
            source: None,
            cost: 1,
            owner: None,
            account: Account::Pool,
        };
        if psi {
            audit(v, &[])
        } else {
            audit(v, &[corp])
        }
        assert_eq!(
            t.game.trusted_game().corp.credits,
            initial - i16::from(!psi)
        );
        t.step(Action::Bid(1));
        let v = &t.last()[Runner as usize];
        let result = events(v).find(|e| e["kind"] == kind).unwrap();
        assert_eq!(result["corp"], 1);
        assert_eq!(result["runner"], 1);
        let mut expected = vec![];
        if psi {
            expected.push(Charge {
                owner: Some(result),
                ..corp
            });
        }
        expected.push(Charge {
            side: "runner",
            owner: Some(result),
            ..corp
        });
        audit(v, &expected);
        for i in 0..expected.len() {
            let mut changed = rows(v).to_vec();
            changed[i]["owner"] = "payment".into();
            assert!(check(&changed, &expected).is_err());
        }
    }
}

#[test]
fn public_split_charge_checks_each_account_even_when_the_total_matches() {
    let mut t = table(
        "the_syndicate_profit_over_principle",
        json!(["hedge_fund"]),
        json!([{"id":"cezve","counters":{"credit":2}}]),
        json!([{"id":"rd","ice":["funhouse"],"root":[]}]),
        6,
        1,
    );
    let bank = t.game.trusted_game().handle(&t.game.trusted_game().rig[0]);
    t.step(Action::Run("rd".into()));
    t.step(Action::Encounter(RunChoice::TakeTags(1)));
    t.step(Action::Encounter(RunChoice::Pay(4)));
    let v = t.frames.last().unwrap().view("public");
    let event = events(&v).find(|e| e["type"] == "payment").unwrap();
    let pool = Charge::runner("funhouse", 1, event);
    let expected = [
        Charge {
            account: Account::Run,
            ..pool
        },
        Charge {
            account: Account::Bank(&bank, "Cezve"),
            cost: 2,
            ..pool
        },
        pool,
    ];
    audit(&v, &expected);
    let mut changed = rows(&v).to_vec();
    changed[0]["amount"] = (-2).into();
    changed[1]["amount"] = (-1).into();
    assert!(check(&changed, &expected).is_err());
    let mut changed = rows(&v).to_vec();
    changed[1]["bank"] = "other".into();
    assert!(check(&changed, &expected).is_err());
}

#[test]
fn completed_tag_removal_requires_its_own_result() {
    use trace7_live::manual::Rule;
    let t = runner(json!([]));
    let mut g = t.game.trusted_game().clone();
    g.runner.tags = 1;
    for _ in 0..4 {
        if g.actions().contains(&Action::RemoveTag) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.begin_recording();
    g.apply(Action::RemoveTag).unwrap();
    let mut facts = g.activity().clone();
    let debit = facts
        .events
        .iter()
        .find(|e| matches!(e.fact, Fact::Credits(t) if t.is_payment()))
        .unwrap();
    assert!(matches!(
        debit.origin.cause,
        Cause::Rule(Rule::RemoveTag { .. })
    ));
    let origin = debit.origin;
    let claimed = |facts: &Activity| {
        facts.events.iter().any(|e| {
            e.origin == origin
                && matches!(
                    e.fact,
                    Fact::Tags {
                        by: Runner,
                        delta: -1,
                        purpose: None
                    }
                )
        })
    };
    assert!(claimed(&facts));
    // Both movements still exist. Detaching the result from this
    // invocation must not silently turn the charge into a standalone one.
    let result = facts
        .events
        .iter_mut()
        .find(|e| matches!(e.fact, Fact::Tags { .. }))
        .unwrap();
    result.origin.invocation += 1;
    assert!(!claimed(&facts));
}

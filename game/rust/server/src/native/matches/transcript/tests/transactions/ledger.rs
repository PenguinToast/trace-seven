use super::*;

pub(super) fn table(
    corp: &str,
    deck: Value,
    rig: Value,
    servers: Value,
    credits: i16,
    bad_pub: u8,
) -> Table {
    let position = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":corp,"credits":8,"deck":deck},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,"deck":["diesel"]},
        "servers":servers,"rig":rig
    }));
    let mut g = position.game.trusted_game().clone();
    g.bad_pub = bad_pub;
    Table::new(ManualMatch::opened(g))
}

pub(super) fn has_owner(row: &Value, event: &Value) -> bool {
    row["cause"]["kind"] == "event"
        && event["eventId"].is_string()
        && row["cause"]["event"] == event["eventId"]
        && event["at"].is_u64()
        && event["at"] == row["owner"]
        && (event.get("action").is_none() || row["action"] == event["action"])
}

pub(super) fn owner<'a>(v: &'a Value, row: &Value) -> &'a Value {
    assert_eq!(row["cause"]["kind"], "event");
    let event = v["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["eventId"] == row["cause"]["event"])
        .unwrap();
    assert!(has_owner(row, event), "row {row} event {event}");
    event
}

// A prior private look advances only the owner's and omniscient cursors.
// Use the same filtering and link bookkeeping as a move in the live timeline.
pub(super) fn private_prefix(t: &mut Table, side: Side) {
    use trace7_live::manual::{EventId, Origin, Rule};
    assert!(t.frames.is_empty());
    let mut history = Activity::default();
    history.events.push(JournalEntry {
        id: EventId::from_raw(1),
        parent: None,
        origin: Origin {
            invocation: 1,
            cause: Cause::Rule(Rule::Setup),
            public_slot: false,
            face: 0,
        },
        fact: Fact::Look {
            side,
            deck: side,
            ids: vec![t.game.trusted_game().player(side).deck[0].id],
            public_count: false,
            revealed: false,
        },
    });
    let facts = Events::derive(&t.game, &history);
    let seats = SIDES.map(|viewer| {
        let mut seat = board::view(&t.game, viewer);
        t.links[viewer as usize] = facts
            .project(&t.game, viewer, side, "continue", &mut seat)
            .anchors;
        assert_eq!(seat["logCount"], u64::from(viewer == side));
        seat
    });
    let (observers, tracks) = crate::native::matches::timeline::test_tracks(
        &t.game, facts, side, "continue", &seats, None,
    );
    assert_eq!(observers[0]["logCount"], 0);
    assert_eq!(observers[1]["logCount"], 1);
    t.tracks = Some(tracks);
    t.frames.push(Frame {
        seats,
        observers: Some(observers),
    });
}

#[test]
fn three_accounts_share_the_funhouse_receipt_but_not_the_gamenet_gain() {
    let id = "gamenet_where_dreams_are_real";
    let mut t = table(
        id,
        json!(["hedge_fund"]),
        json!([{"id":"cezve","counters":{"credit":2}}]),
        json!([{"id":"rd","ice":["funhouse"],"root":[]}]),
        6,
        1,
    );
    let g = t.game.trusted_game();
    let bank = g.handle(&g.rig[0]);
    let ice = g.handle(&g.server("rd").unwrap().ice[0]);
    t.step(Action::Run("rd".into()));
    let opened = &t.last()[Runner as usize];
    let [credit] = opened["resources"].as_array().unwrap().as_slice() else {
        panic!(
            "expected the bad publicity grant alone: {}",
            opened["resources"]
        );
    };
    assert_eq!(credit["side"], "runner");
    assert_eq!(credit["kind"], "runCredits");
    assert_eq!(credit["amount"], 1);
    assert_eq!(credit["source"], "Bad publicity");
    assert_eq!(credit["sourceMessage"], json!({"key":"Bad publicity"}));
    assert_eq!(owner(opened, credit)["start"]["server"], "rd");
    assert_eq!(
        t.lines("runner")[credit["owner"].as_u64().unwrap() as usize - 1],
        "Runner runs R&D"
    );
    t.step(Action::Encounter(RunChoice::TakeTags(1)));
    let tagged = &t.last()[Runner as usize];
    let tags = &tagged["resources"][0];
    assert_eq!(tagged["resources"].as_array().unwrap().len(), 1);
    owner(tagged, tags);
    assert_eq!(tags["side"], "runner");
    assert_eq!(tags["sourceId"], "funhouse");
    assert_eq!(
        t.lines("runner")[tags["owner"].as_u64().unwrap() as usize - 1],
        "Runner takes 1 tag · Funhouse"
    );
    assert_eq!(tags["sourceUid"], ice);
    assert_eq!(tags["kind"], "tags");
    assert_eq!(tags["amount"], 1);
    t.step(Action::Encounter(RunChoice::Pay(4)));
    let g = t.game.trusted_game();
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.rig[0].credits, 0);
    let empty = t.last()[Corp as usize]["rig"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["uid"] == bank)
        .unwrap();
    assert_eq!(empty["recurringCredit"], true);
    assert_eq!(empty["counters"]["credit"], 0);
    for seat in ["corp", "runner", "public", "omni"] {
        let v = t.frames.last().unwrap().view(seat);
        let rows = v["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        for (i, (kind, n)) in [("runCredits", -1), ("storedCredits", -2), ("credits", -1)]
            .iter()
            .enumerate()
        {
            let r = &rows[i];
            assert_eq!(r["side"], "runner");
            assert_eq!(r["kind"], *kind);
            assert_eq!(r["amount"], *n);
            assert_eq!(r["sourceId"], "funhouse");
            assert_eq!(r["reason"], "paid");
            assert_eq!(r["owner"], rows[0]["owner"]);
            assert_eq!(owner(&v, r)["type"], "payment");
        }
        assert_eq!(rows[1]["bankUid"], bank);
        assert_eq!(
            rows[1]["bankMessage"],
            json!({"key":"@card","args":{"0":"Cezve"}})
        );
        assert_eq!(rows[3]["side"], "corp");
        assert_eq!(rows[3]["kind"], "credits");
        assert_eq!(rows[3]["identity"], id);
        assert_eq!(rows[3]["sourceId"], id);
        assert_eq!(rows[3]["amount"], 1);
        assert_eq!(owner(&v, &rows[3])["type"], "gain");
        assert_ne!(rows[0]["owner"], rows[3]["owner"]);
        let log = t.lines(seat);
        assert_eq!(
            log[rows[0]["owner"].as_u64().unwrap() as usize - 1],
            "Runner pays 4 credits to avoid 1 tag · Funhouse · 1 from run credits · 2 from Cezve · 1 from pool"
        );
        assert_eq!(
            log[rows[3]["owner"].as_u64().unwrap() as usize - 1],
            "Corp gains 1 credit · GameNET: Where Dreams are Real"
        );
    }
}

#[test]
fn access_payment_uses_the_audience_before_the_target_moves() {
    for server in ["remote1", "rd"] {
        let public = server == "remote1";
        let mut t = table(
            "the_syndicate_profit_over_principle",
            if public {
                json!(["hedge_fund"])
            } else {
                json!(["nico_campaign", "hedge_fund"])
            },
            json!([]),
            if public {
                json!([{"id":"remote1","root":["nico_campaign"]}])
            } else {
                json!([])
            },
            6,
            0,
        );
        t.step(Action::Run(server.into()));
        for _ in 0..24 {
            let menu = t.game.menu(t.game.trusted_game().side);
            if menu.contains(&Action::Encounter(RunChoice::Trash(2))) {
                break;
            }
            let next = menu
                .iter()
                .find(|a| {
                    matches!(
                        a,
                        Action::Encounter(RunChoice::Root(_) | RunChoice::Central)
                    )
                })
                .cloned()
                .unwrap_or(Action::Continue);
            t.apply(next);
        }
        t.step(Action::Encounter(RunChoice::Trash(2)));
        for seat in ["corp", "runner", "public", "omni"] {
            let v = t.frames.last().unwrap().view(seat);
            let debit = &v["resources"][0];
            let payment = owner(&v, debit);
            assert_eq!(payment["type"], "payment");
            assert_eq!(debit["amount"], -2);
            let known = public || matches!(seat, "runner" | "omni");
            let cause = if known {
                json!({"kind":"card","id":"nico_campaign"})
            } else {
                json!({"kind":"hidden"})
            };
            assert_eq!(payment["cause"], cause, "{server} {seat}");
            assert_eq!(
                debit["sourceId"].as_str(),
                known.then_some("nico_campaign"),
                "{server} {seat}"
            );
            let at = debit["owner"].as_u64().unwrap() as usize;
            assert_eq!(
                t.lines(seat)[at - 1].contains("Nico Campaign"),
                known,
                "{server} {seat}"
            );
        }
    }
}

#[test]
fn interrupted_steal_keeps_the_aggregate_payment_private_after_restore() {
    let mut t = table(
        "the_syndicate_profit_over_principle",
        json!(["bellona", "hedge_fund"]),
        json!([]),
        json!([{"id":"rd","ice":[],"root":[{"id":"shackleton_grid","rezzed":true}]}]),
        6,
        1,
    );
    t.game.set_manual_funding([false, true]);
    t.step(Action::Run("rd".into()));
    t.step(Action::Encounter(RunChoice::Central));
    t.step(Action::Encounter(RunChoice::Steal));
    let price = &t.last()[Runner as usize]["funding"];
    assert_eq!(price["warning"], "shackleton_grid");
    assert_eq!(price["sources"][0]["suggested"], 0);
    t.step(Action::Funding(1));
    assert_eq!(t.game.trusted_game().corp.deck[0].id.name(), "bellona");
    assert_eq!(t.last()[Corp as usize]["focus"]["id"], "shackleton_grid");
    let interrupt = t.frames.len() - 1;
    assert_ne!(
        t.last()[Corp as usize]["resources"][0]["owner"],
        t.last()[Runner as usize]["resources"][0]["owner"]
    );
    for (seat, known) in [
        ("corp", false),
        ("runner", true),
        ("public", false),
        ("omni", true),
    ] {
        let v = t.frames.last().unwrap().view(seat);
        let rows = v["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["amount"], -1);
        assert_eq!(rows[0]["kind"], "runCredits");
        assert_eq!(rows[1]["amount"], -4);
        assert_eq!(rows[1]["kind"], "credits");
        for r in rows {
            assert_eq!(r["side"], "runner");
            assert_eq!(r["reason"], "paid");
            assert_eq!(owner(&v, r)["type"], "payment");
            assert_eq!(r["owner"], rows[0]["owner"]);
            assert_eq!(r["sourceId"].as_str(), known.then_some("bellona"));
        }
        let label = if known {
            "to steal · Bellona"
        } else {
            "on access"
        };
        let line = format!("Runner pays 5 credits {label} · 1 from run credits · 4 from pool");
        let at = rows[0]["owner"].as_u64().unwrap();
        assert_eq!(t.lines(seat)[at as usize - 1], line, "{seat}");
        assert_eq!(rows[0]["cause"], rows[1]["cause"]);
        let payment = owner(&v, &rows[0]);
        assert!(payment.get("action").is_none());
        let cause = if known {
            json!({"kind":"card","id":"bellona"})
        } else {
            json!({"kind":"hidden"})
        };
        assert_eq!(payment["cause"], cause);
        let caption = v["logMessages"].as_array().unwrap().last().unwrap();
        assert_eq!(caption["raw"], line);
        assert_eq!(caption["cause"], cause);
        if !known {
            let messages = v["logMessages"].to_string().to_lowercase();
            assert!(!messages.contains("bellona") && !messages.contains("steal"));
        }
    }
    // Table::apply reopens every pending window from the signed frame.
    // Declining the interrupt must not claim the same five credits again.
    assert_eq!(t.game.trusted_game().runner.credits, 2);
    t.step(Action::Answer(false));
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 2);
    assert_eq!(g.runner.scored[0].id.name(), "bellona");
    assert!(!g.activity().transactions().any(|t| t.is_payment()));
    for seat in ["corp", "public"] {
        let paid = t.frames[interrupt].view(seat);
        let caption = paid["logMessages"].as_array().unwrap().last().unwrap();
        assert_eq!(caption["cause"], json!({"kind":"hidden"}));
        assert_eq!(
            caption["raw"],
            "Runner pays 5 credits on access · 1 from run credits · 4 from pool"
        );
    }
}

fn full(t: &mut Table, site: &str) {
    t.step(Action::Run(site.into()));
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
}

#[test]
fn two_runs_only_refund_the_first_makler_break() {
    let mut t = table(
        "the_syndicate_profit_over_principle",
        json!(["hedge_fund"]),
        json!(["makler"]),
        json!([{"id":"remote1","ice":["palisade"],"root":[]}]),
        8,
        0,
    );
    for first in [true, false] {
        let before = t.game.trusted_game().runner.credits;
        full(&mut t, "remote1");
        let broken = t.frames.len() - 1;
        for _ in 0..32 {
            if t.game.trusted_game().run.is_none() {
                break;
            }
            t.apply(Action::Continue);
        }
        assert!(t.game.trusted_game().run.is_none());
        assert_eq!(
            t.game.trusted_game().runner.credits,
            before - if first { 3 } else { 4 }
        );
        for seat in ["runner", "corp", "public"] {
            let v = t.frames[broken].view(seat);
            let mut expected = vec![
                "Runner pays 2 credits for +2 strength · Makler",
                "Makler breaks 1 subroutine · 2 credits",
            ];
            if first {
                expected.push("Runner gains 1 credit · Makler");
            }
            let log = t.lines(seat);
            let encounter = log
                .iter()
                .rposition(|line| line == "Encounter Palisade")
                .unwrap();
            let success = log
                .iter()
                .rposition(|line| line == "Successful run on Server 1")
                .unwrap();
            assert_eq!(log[encounter + 1..success], expected, "{seat}: {log:?}");
            let rows = v["resources"].as_array().unwrap();
            assert_eq!(rows.len(), expected.len());
            for (r, text) in rows.iter().zip(expected) {
                assert_eq!(log[r["owner"].as_u64().unwrap() as usize - 1], text);
            }
        }
    }
}

#[test]
fn each_repeated_activation_uses_its_own_bank_and_event() {
    let mut t = table(
        "the_syndicate_profit_over_principle",
        json!(["hedge_fund"]),
        json!(["bukhgalter",{"id":"cezve","counters":{"credit":2}},{"id":"penumbral_toolkit","counters":{"credit":2}}]),
        json!([{"id":"rd","ice":["karuna"],"root":[]}]),
        0,
        0,
    );
    let g = t.game.trusted_game();
    let uid = g.handle(&g.rig[0]);
    let bank = g.handle(&g.rig[1]);
    let tool = g.handle(&g.rig[2]);
    private_prefix(&mut t, Runner);
    full(&mut t, "rd");
    for seat in ["corp", "runner", "omni", "public"] {
        let v = t.frames.last().unwrap().view(seat);
        let rows = v["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 5);
        let mut actions = std::collections::BTreeSet::new();
        let mut seen = std::collections::BTreeSet::new();
        for (i, r) in rows.iter().enumerate() {
            assert_eq!(r["amount"], if i == 4 { 2 } else { -1 });
            assert_eq!(
                r["bankUid"].as_str(),
                [
                    Some(bank.as_str()),
                    Some(bank.as_str()),
                    Some(tool.as_str()),
                    Some(tool.as_str()),
                    None
                ][i]
            );
            let e = owner(&v, r);
            seen.insert(e["eventId"].as_str().unwrap());
            assert_eq!(r["action"]["uid"], uid);
            assert_eq!(r["action"], e["action"]);
            assert!(actions.insert(r["action"]["key"].as_str().unwrap()));
            if i == 2 || i == 3 {
                assert_eq!(e["kind"], "run");
                assert!(e["break"].is_object());
                let events = v["events"].as_array().unwrap();
                let at = events.iter().position(|x| x == e).unwrap();
                let funding = events[..at]
                    .iter()
                    .find(|x| x["eventId"] == r["fundingEvent"])
                    .unwrap();
                assert_eq!(funding["kind"], "effect");
                assert_eq!(funding["type"], "funding");
                seen.insert(funding["eventId"].as_str().unwrap());
                assert_eq!(funding["action"], e["action"]);
            } else {
                assert_eq!(e["kind"], "effect");
                assert_eq!(e["type"], if i == 4 { "gain" } else { "payment" });
                assert!(r.get("fundingEvent").is_none());
            }
        }
        assert_eq!(seen.len(), 7);
    }
}

// Check the announced target and cost against the movements independently.
// A trigger can insert unrelated events between both costs and their result.
fn check_trash_links(header: &Value, moves: &[Value]) -> std::result::Result<(), &'static str> {
    let payment = header["logCount"].as_u64().unwrap();
    let charge = owner(header, &header["resources"][0]);
    assert_eq!(charge["type"], "payment");
    let cause = json!({"kind":"event","event":charge["eventId"]});
    let line = header["logMessages"].as_array().unwrap().last().unwrap();
    assert_eq!(line["kind"], "economy");
    assert_eq!(line["side"], "corp");
    assert_eq!(line["message"]["key"], "@join");
    let terms = &line["message"]["args"];
    assert_eq!(
        terms["0"]["key"],
        "Corp spends {clicks} and {credits} to trash a resource"
    );
    assert_eq!(terms["2"]["key"], "Trash {0} from HQ");
    let count = terms["2"]["args"]["0"].as_u64().unwrap() as usize;
    if moves.iter().any(|m| {
        m["cause"] != cause || m["owner"] != payment || m["at"].as_u64().unwrap() <= payment
    }) {
        return Err("unclaimed movement");
    }
    let Some((result, costs)) = moves.split_last() else {
        return Err("missing result");
    };
    if costs.len() != count
        || result["role"] != "result"
        || costs.iter().any(|m| m["role"] != "cost")
    {
        return Err("missing or duplicate link");
    }
    if costs
        .iter()
        .any(|m| m["zone"] != "hand" || m["side"] != "corp")
    {
        return Err("wrong cost");
    }
    let target = result["id"]
        .as_str()
        .and_then(|name| trace7_catalog::id(name).ok())
        .map(printed_title);
    if result["side"] != "runner" || target.as_ref() != Some(&terms["1"]) {
        return Err("wrong result");
    }
    Ok(())
}

#[test]
fn each_private_hq_cost_and_result_follow_the_original_payment() {
    let position = json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"au_co_the_gold_standard_in_clones","credits":8,
            "hand":["petty_cash","hedge_fund"],"deck":["hedge_fund"],"scored":["send_a_message"]},
        "runner":{"identity":"sebastiao_souza_pessoa_activist_organizer","credits":6,"tags":1},
        "rig":["manuel_lattes_de_moura"]
    });
    for private in [false, true] {
        let mut t = Table::position(position.clone());
        if private {
            private_prefix(&mut t, Corp);
        }
        let target = t.game.trusted_game().rig[0].uid;
        t.step(Action::trash(target));
        let paid = t.last();
        assert_eq!(
            paid[Corp as usize]["logCount"] != paid[Runner as usize]["logCount"],
            private
        );
        let begin = t.frames.len();
        let hand = &t.game.trusted_game().corp.hand;
        let (first, second) = (hand[0].uid, hand[1].uid);
        t.step(Action::Select(first));
        let corp = &t.game.trusted_game().corp;
        assert_eq!((corp.hand.len(), corp.identity.power), (2, 0));
        assert!(!t.game.menu(Corp).contains(&Action::Select(first)));
        t.step(Action::Select(second));
        let corp = &t.game.trusted_game().corp;
        assert_eq!((corp.hand.len(), corp.identity.power), (0, 1));
        for viewer in ["runner", "corp", "public", "omni"] {
            let header = t.frames[begin - 1].view(viewer);
            let lines = t.lines(viewer);
            let start = header["logCount"].as_u64().unwrap() as usize;
            let reactions: Vec<_> = lines[start..]
                .iter()
                .enumerate()
                .filter_map(|(i, line)| line.contains("power counter").then_some(start + i + 1))
                .collect();
            assert_eq!(reactions.len(), 1, "{viewer}: {lines:?}");
            let audience = if matches!(viewer, "corp" | "omni") {
                Corp
            } else {
                Runner
            };
            assert_eq!(
                header["logCount"],
                t.frames[begin - 1].seats[audience as usize]["logCount"]
            );
            let message = &header["logMessages"].as_array().unwrap().last().unwrap()["message"];
            assert_eq!(message["key"], "@join");
            assert_eq!(message["args"]["1"]["key"], "@card");
            assert_eq!(message["args"]["2"]["args"]["0"], 2);
            let payment = &header["logCount"];
            let trash = t.frames[begin..]
                .iter()
                .flat_map(|frame| {
                    let v = frame.view(viewer);
                    v["events"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|e| e["kind"] == "trash" || e.get("role").is_some())
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            assert_eq!(trash.len(), 3);
            assert!(trash.iter().all(|e| e["kind"] == "trash"));
            assert_eq!(check_trash_links(&header, &trash), Ok(()));
            assert_eq!(
                check_trash_links(&header, &trash[1..]),
                Err("missing or duplicate link")
            );
            let mut wrong = trash.clone();
            wrong[2]["id"] = "petty_cash".into();
            assert_eq!(check_trash_links(&header, &wrong), Err("wrong result"));
            let mut retargeted = trash.clone();
            retargeted[2]["cause"]["event"] = trash[0]["eventId"].clone();
            assert_eq!(
                check_trash_links(&header, &retargeted),
                Err("unclaimed movement")
            );
            for (e, role) in trash.iter().zip(["cost", "cost", "result"]) {
                assert_eq!(e["owner"], *payment);
                assert_eq!(e["role"], role);
                assert!(e["at"].as_u64().unwrap() > payment.as_u64().unwrap());
            }
            let at = |i: usize| trash[i]["at"].as_u64().unwrap() as usize;
            assert!(
                at(0) <= at(1) && at(1) < reactions[0] && reactions[0] < at(2),
                "{viewer}: {lines:?} {trash:?}"
            );
            if matches!(viewer, "corp" | "omni") {
                assert_eq!(trash[0]["id"], "petty_cash");
                assert_eq!(trash[1]["id"], "hedge_fund");
            } else {
                assert!(
                    trash[..2]
                        .iter()
                        .all(|e| e.get("id").is_none() && e.get("uid").is_none())
                );
            }
            assert_eq!(trash[2]["id"], "manuel_lattes_de_moura");
        }
    }
}

#[test]
fn only_the_selected_resource_is_the_result_when_its_child_is_trashed() {
    let start = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":6,"tags":1},
        "rig":["hackerspace","the_artist"]
    }));
    let mut g = start.game.trusted_game().clone();
    let host = g.rig[0].uid;
    g.rig[1].host = Some(host);
    let mut t = Table::new(ManualMatch::opened(g));
    t.step(Action::trash(host));
    let v = &t.last()[Runner as usize];
    let trash = v["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "trash")
        .collect::<Vec<_>>();
    assert_eq!(trash.len(), 2);
    assert_eq!(trash[0]["id"], "hackerspace");
    assert_eq!(trash[0]["role"], "result");
    assert_eq!(trash[0]["owner"], v["resources"][0]["owner"]);
    assert_eq!(trash[0]["cause"], v["resources"][0]["cause"]);
    assert_eq!(trash[1]["id"], "the_artist");
    assert!(trash[1].get("role").is_none());
    assert!(trash[1].get("owner").is_none());
    let parent = json!({"kind":"event","event":trash[0]["eventId"]});
    assert_eq!(trash[1]["cause"], parent);
    assert_eq!(
        v["logMessages"].as_array().unwrap().last().unwrap()["cause"],
        parent
    );
    let mut compact = playback::compact(v.clone()).unwrap();
    playback::messages::expand(&mut compact).unwrap();
    assert_eq!(compact["events"], v["events"]);
    assert_eq!(compact["logMessages"], v["logMessages"]);
}

#[test]
fn the_tagged_resource_offer_does_not_identify_facedown_installations() {
    let position = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":6,"tags":1},
        "rig":["telework_contract","daily_casts"]
    }));
    let mut g = position.game.trusted_game().clone();
    g.rig[0].faceup = false;
    let hidden = g.rig[0].uid;
    let live = g.rig[1].uid;
    let mut t = Table::new(ManualMatch::opened(g));
    t.step(Action::Credit);
    for _ in 0..3 {
        let g = t.game.trusted_game();
        let menu = t.game.menu(g.side);
        if menu.contains(&Action::trash(live)) {
            assert!(!menu.contains(&Action::trash(hidden)));
            return;
        }
        t.apply(Action::Continue);
    }
    panic!("missing public resource");
}

//! Native producers of board transitions. Receipts must remain distinct when
//! the balances cancel or the browser batches several visible decisions.
use super::*;

fn history(t: &Table, viewer: &str, key: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|f| {
            f.view(viewer)[key]
                .take()
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .collect()
}

#[test]
fn a_final_two_credit_installment_adds_two_clicks_after_the_three_click_refresh() {
    let mut t = table(
        "runner",
        json!({"deck":["hedge_fund","ice_wall"]}),
        json!({}),
        json!([{"id":"remote1","root":[{"id":"otto_campaign","rezzed":true,"counters":{"credit":2}}]}]),
    );
    edit(&mut t, |g| g.runner.clicks = 0);
    let g = t.game.trusted_game();
    let copy = g.handle(&g.server("remote1").unwrap().root[0]);
    t.step(Action::EndTurn);
    until_action(&mut t);
    let g = t.game.trusted_game();
    assert_eq!(g.corp.clicks, 5);
    assert_eq!(g.corp.discard[0].id.name(), "otto_campaign");
    for seat in AUDIENCES {
        let rows = history(&t, seat, "clickChanges");
        let gains = rows
            .iter()
            .filter(|r| r.get("source").is_some())
            .collect::<Vec<_>>();
        assert_eq!(gains.len(), 1, "{seat} {rows:?}");
        assert_eq!(
            gains[0],
            &json!({"side":"corp","before":3,"amount":2,"source":{"uid":copy,"id":"otto_campaign"}})
        );
    }
}

#[test]
fn two_basic_draws_of_the_same_title_have_distinct_private_targets_across_restore() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"deck":["sure_gamble","sure_gamble","sure_gamble"]}),
        json!([]),
    );
    t.step(Action::Draw);
    t.step(Action::Draw);
    let g = t.game.trusted_game();
    let handles = g
        .runner
        .hand
        .iter()
        .map(|p| g.handle(p))
        .collect::<Vec<_>>();
    assert_ne!(handles[0], handles[1]);
    for seat in AUDIENCES {
        let rows = events(&t, seat, "draw");
        assert_eq!(rows.len(), 2);
        assert!(rows[0]["eventId"].is_string());
        assert_ne!(rows[0]["eventId"], rows[1]["eventId"]);
        for (row, uid) in rows.iter().zip(&handles) {
            assert_eq!(row["count"], 1);
            if matches!(seat, "runner" | "omni") {
                assert_eq!(row["uids"], json!([uid]));
            } else {
                assert!(row.get("uids").is_none());
            }
        }
    }
}

#[test]
fn the_selected_breaker_owns_the_rebate_even_when_its_cost_equals_its_reward() {
    for (ice, breaker, cost, reward) in [
        ("palisade", "makler", 2, 1),
        ("karuna", "bukhgalter", 4, 2),
        ("tithe", "bukhgalter", 2, 2),
    ] {
        let mut t = table(
            "runner",
            json!({}),
            json!({"rig":[breaker,breaker]}),
            json!([{"id":"hq","ice":[{"id":ice,"rezzed":true}]}]),
        );
        let g = t.game.trusted_game();
        let copy = g.handle(&g.rig[1]);
        let start = g.runner.credits;
        t.step(Action::Run("hq".into()));
        choose(&mut t, |a| {
            a["card"] == copy && a["dynamic"] == "auto-pump-and-break"
        });
        assert_eq!(t.game.trusted_game().runner.credits, start - cost + reward);
        for seat in AUDIENCES {
            let paid = t.frames.last().unwrap().view(seat);
            let rows = paid["resources"].as_array().unwrap();
            let (gain, charges) = rows.split_last().unwrap();
            assert_eq!(gain["amount"], reward, "{ice} {seat} {rows:?}");
            assert_eq!(gain["sourceUid"], copy);
            assert_eq!(
                charges
                    .iter()
                    .map(|r| r["amount"].as_i64().unwrap())
                    .sum::<i64>(),
                -i64::from(cost)
            );
            assert!(charges.iter().all(|r| r["reason"] == "paid"));
        }
    }
}

#[test]
fn a_pending_operation_charges_once_and_resolves_to_removed_only_after_the_answer() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"hand":["harmony_ar_therapy"],"discard":["sure_gamble"]}),
        json!([]),
    );
    t.choose(|a| matches!(a, Action::Play { .. }));
    assert_eq!(t.game.trusted_game().runner.credits, 18);
    for seat in AUDIENCES {
        assert!(events(&t, seat, "resolve").is_empty());
        assert!(
            history(&t, seat, "resources")
                .iter()
                .any(|r| r["amount"] == -2)
        );
    }
    choose(&mut t, |a| a["kind"] == "choice");
    assert_eq!(t.game.trusted_game().runner.credits, 18);
    for seat in AUDIENCES {
        let cleanup = events(&t, seat, "resolve");
        let play = events(&t, seat, "play");
        assert_eq!(play.len(), 1);
        assert_eq!(cleanup.len(), 1);
        assert_eq!(cleanup[0]["destination"], "removed");
        assert_eq!(cleanup[0]["cause"]["playEvent"], play[0]["eventId"]);
        assert_eq!(
            history(&t, seat, "resources")
                .iter()
                .filter(|r| r["amount"] == -2)
                .count(),
            1
        );
    }
}

#[test]
fn removing_the_last_tag_keeps_the_basic_payment_and_the_refund_separate() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"tags":1,"rig":["valentina_ferreira_carvalho"]}),
        json!([]),
    );
    let g = t.game.trusted_game();
    let refund = g.handle(&g.rig[0]);
    t.step(Action::Credit);
    t.step(Action::RemoveTag);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.runner.credits, 20);
    for seat in AUDIENCES {
        let after = t.frames.last().unwrap().view(seat);
        let rows = after["resources"].as_array().unwrap();
        let changed = rows
            .iter()
            .map(|r| (r["kind"].as_str().unwrap(), r["amount"].as_i64().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(
            changed,
            [("credits", -2), ("tags", -1), ("credits", 1)],
            "{seat} {rows:?}"
        );
        assert_eq!(rows[2]["sourceUid"], refund);
        assert_eq!(rows[0]["owner"], rows[1]["owner"]);
        assert_ne!(rows[1]["owner"], rows[2]["owner"]);
    }
}

#[test]
fn an_uncommitted_split_is_private_and_never_links_the_installed_ice_to_hq() {
    let mut t = table(
        "corp",
        json!({"hand":["whitespace"]}),
        json!({}),
        json!([
           {"id":"rd","ice":[{"id":"palisade","rezzed":false},{"id":"ping","rezzed":false}]},
           {"id":"remote1","root":[{"id":"cybersand_harvester","rezzed":true,"counters":{"credit":2}}]}
        ]),
    );
    t.game.set_manual_funding([true, false]);
    until_action(&mut t);
    let g = t.game.trusted_game();
    let slot = g.handle(&g.corp.hand[0]);
    let bank = g.handle(&g.server("remote1").unwrap().root[0]);
    let action = Action::Install {
        uid: g.corp.hand[0].uid,
        server: Some("rd".into()),
        cost: 2,
    };
    t.commit(action, binding(&t.game), |game, side, index| {
        game.apply_install(side, game.revision(), index, &[])
            .unwrap()
    });
    for viewer in AUDIENCES {
        let pending = t.frames.last().unwrap().view(viewer);
        if viewer == "corp" {
            assert!(pending["funding"].is_object());
        }
        if matches!(viewer, "runner" | "public") {
            assert!(pending.get("funding").is_none());
            assert!(!pending.to_string().contains("whitespace"));
        }
        assert!(
            pending.get("resources").is_none(),
            "{viewer} {}",
            pending["resources"]
        );
    }
    t.step(Action::Funding(1));
    let g = t.game.trusted_game();
    assert_eq!(g.corp.credits, 19);
    assert_eq!(g.server("remote1").unwrap().root[0].credits, 1);
    for viewer in AUDIENCES {
        let final_view = t.frames.last().unwrap().view(viewer);
        let rows = final_view["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(rows.iter().all(|r| r["amount"] == -1));
        assert!(rows.iter().any(|r| r["bankUid"] == bank), "{rows:?}");
        assert!(rows.iter().any(|r| r["kind"] == "credits"));
        if matches!(viewer, "runner" | "public") {
            assert!(!final_view.to_string().contains("whitespace"));
            assert!(!final_view.to_string().contains(&slot));
        }
    }
}

#[test]
fn bad_publicity_expiring_and_spent_run_credits_do_not_merge_with_an_event_bonus() {
    for (overclock, bad_pub) in [(false, 2), (true, 0), (true, 2)] {
        let grip = if overclock {
            json!(["overclock"])
        } else {
            json!([])
        };
        let mut t = table(
            "runner",
            json!({}),
            json!({"hand":grip,"rig":["cleaver"]}),
            json!([{"id":"hq","ice":[{"id":"palisade","rezzed":true}]}]),
        );
        edit(&mut t, |g| g.bad_pub = bad_pub);
        if overclock {
            t.choose(|a| matches!(a, Action::Play { .. }));
            t.step(Action::Runner(Choice::Run("hq".into())));
        } else {
            t.step(Action::Run("hq".into()));
        }
        let initial = i16::from(bad_pub) + if overclock { 5 } else { 0 };
        let g = t.game.trusted_game();
        let start = t.last();
        for v in start {
            assert_eq!(v["run"]["credits"], initial);
        }
        let source = start[0]["runSource"]["uid"].clone();
        assert_eq!(source.is_string(), overclock);
        let pool = g.runner.credits;
        t.choose(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
        for v in t.last() {
            assert_eq!(v["run"]["credits"], initial - 1);
        }
        t.step(Action::Encounter(RunChoice::JackOut));
        for _ in 0..8 {
            if t.game.trusted_game().run.is_none() {
                break;
            }
            t.apply(Action::Continue);
        }
        assert!(t.game.trusted_game().run.is_none());
        assert_eq!(t.game.trusted_game().runner.credits, pool);
        for viewer in AUDIENCES {
            let rows = history(&t, viewer, "resources");
            let run = rows
                .iter()
                .filter(|r| {
                    r["kind"] == "runCredits"
                        || (overclock && r["kind"] == "storedCredits" && r["bankUid"] == source)
                })
                .collect::<Vec<_>>();
            let publicity = run
                .iter()
                .filter(|r| r["sourceMessage"] == json!({"key":"Bad publicity"}))
                .map(|r| r["amount"].as_i64().unwrap())
                .sum::<i64>();
            assert_eq!(publicity, i64::from(bad_pub), "{viewer} {run:?}");
            let expired = run
                .iter()
                .filter(|r| r["reason"] == "expired")
                .map(|r| r["amount"].as_i64().unwrap())
                .sum::<i64>();
            assert_eq!(
                expired,
                i64::from(1 - initial),
                "{viewer} {source:?} {rows:?}"
            );
            assert!(
                run.iter()
                    .any(|r| r["amount"] == -1 && r["reason"] == "paid"),
                "{run:?}"
            );
        }
    }
}

#[test]
fn successful_run_income_survives_the_intervening_second_run_question() {
    let mut t = table(
        "runner",
        json!({"deck":["hedge_fund","hedge_fund","hedge_fund"]}),
        json!({"hand":["trick_shot"]}),
        json!([{"id":"remote1","root":[{"id":"nico_campaign","rezzed":false}]}]),
    );
    t.choose(|a| matches!(a, Action::Play { .. }));
    for v in t.last() {
        assert_eq!(v["run"]["credits"], 4);
    }
    let mut saw_six = false;
    for _ in 0..32 {
        let g = t.game.trusted_game();
        let menu = t.game.menu(g.side);
        if menu.contains(&Action::Answer(true)) {
            break;
        }
        saw_six |= t.last().iter().all(|v| v["run"]["credits"] == 6);
        let a = menu
            .iter()
            .find(|a| matches!(a, Action::Encounter(RunChoice::Central | RunChoice::Leave)))
            .cloned()
            .unwrap_or(Action::Continue);
        assert!(menu.contains(&a), "{menu:?}");
        t.apply(a);
    }
    assert!(saw_six);
    for viewer in AUDIENCES {
        let waiting = t.frames.last().unwrap().view(viewer);
        assert_eq!(waiting["run"]["credits"], 0, "{viewer} {}", waiting["run"]);
        assert!(
            history(&t, viewer, "resources")
                .iter()
                .all(|r| r["reason"] != "expired")
        );
    }
    t.apply(Action::Answer(true));
    for v in t.last() {
        assert_eq!(v["run"]["credits"], 6);
    }
}

#[test]
fn passive_income_and_the_withdrawal_follow_three_different_installed_copies() {
    let mut t = table(
        "corp",
        json!({}),
        json!({"rig":["rezeki","rezeki",{"id":"daily_casts","counters":{"credit":8}}]}),
        json!([]),
    );
    edit(&mut t, |g| g.corp.clicks = 0);
    let g = t.game.trusted_game();
    let copies = g.rig.iter().map(|p| g.handle(p)).collect::<Vec<_>>();
    t.smart();
    t.step(Action::EndTurn);
    until_action(&mut t);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 24);
    assert_eq!(g.rig[2].credits, 6);
    for seat in AUDIENCES {
        let rows = history(&t, seat, "resources");
        let payout = rows
            .iter()
            .filter(|r| r["kind"] == "credits" && r["side"] == "runner")
            .collect::<Vec<_>>();
        assert_eq!(payout.len(), 3, "{seat} {rows:?}");
        for (i, id) in copies.iter().enumerate() {
            let row = payout.iter().find(|r| r["sourceUid"] == *id).unwrap();
            assert_eq!(row["amount"], if i == 2 { 2 } else { 1 });
            if i == 2 {
                assert!(
                    rows.iter().any(|r| r["amount"] == -2
                        && r["bankUid"] == *id
                        && r["owner"] == row["owner"]),
                    "{rows:?}"
                );
            }
        }
    }
}

#[test]
fn deposits_report_the_entire_withdrawal_even_after_self_trash_or_an_immediate_reload() {
    for (name, stored, amount) in [
        ("pennyshaver", 0, 1),
        ("pennyshaver", 5, 6),
        ("telework_contract", 3, 3),
    ] {
        let mut t = table(
            "runner",
            json!({}),
            json!({"rig":[{"id":name,"counters":{"credit":stored}}]}),
            json!([]),
        );
        let g = t.game.trusted_game();
        let uid = g.rig[0].uid;
        let slot = g.handle(&g.rig[0]);
        choose_card(&mut t, uid);
        let g = t.game.trusted_game();
        assert_eq!(g.runner.credits, 20 + amount);
        assert_eq!(g.rig.is_empty(), name == "telework_contract");
        for viewer in AUDIENCES {
            let rows = history(&t, viewer, "resources");
            let gain = rows
                .iter()
                .find(|r| r["amount"] == amount && r["kind"] == "credits")
                .unwrap();
            assert_eq!(gain["sourceUid"], slot, "{viewer} {name} {rows:?}");
            assert!(
                rows.iter().any(|r| r["amount"] == -amount
                    && r["kind"] == "storedCredits"
                    && r["bankUid"] == slot
                    && r["owner"] == gain["owner"]),
                "{viewer} {name} {rows:?}"
            );
        }
    }
}

#[test]
fn a_play_from_archives_reports_both_click_changes_when_their_net_is_zero() {
    let mut t = table(
        "corp",
        json!({"discard":[{"id":"petty_cash","faceup":true}]}),
        json!({}),
        json!([]),
    );
    choose(&mut t, |a| a["kind"] == "play");
    assert_eq!(t.game.trusted_game().corp.clicks, 3);
    for seat in AUDIENCES {
        let rows = history(&t, seat, "clickChanges");
        let delta = rows
            .iter()
            .map(|r| r["amount"].as_i64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(delta, [-1, 1], "{seat} {rows:?}");
    }
}

#[test]
fn counter_targets_keep_their_own_causal_sources_around_a_private_look() {
    use trace7_rules::CounterKind::{Power, Virus};
    let t = table(
        "runner",
        json!({}),
        json!({"rig":[{"id":"friday_chip","counters":{"virus":2}},"leech","leech","orca","airbladex_jsrf_ed"]}),
        json!([]),
    );
    let mut g = t.game.trusted_game().clone();
    let p = g.rig.iter().map(Source::from).collect::<Vec<_>>();
    let slots = g.rig.iter().map(|c| g.handle(c)).collect::<Vec<_>>();
    let credit = |src: usize, target: usize, kind, delta, remaining| {
        (
            Cause::Card(p[src]),
            Fact::Counter {
                card: p[target],
                purpose: None,
                kind,
                delta,
                remaining,
            },
        )
    };
    let changes = gain_audit::journal([
        credit(0, 0, Virus, -1, 1),
        credit(1, 1, Virus, 1, 1),
        (
            Cause::Card(p[1]),
            Fact::Look {
                side: Corp,
                deck: Corp,
                ids: vec![g.corp.deck[0].id],
                public_count: false,
                revealed: false,
            },
        ),
        credit(0, 2, Virus, 1, 1),
        credit(1, 1, Virus, 1, 2),
        credit(3, 4, Power, 1, 1),
    ]);
    g.rig[0].virus = 1;
    g.rig[1].virus = 2;
    g.rig[2].virus = 1;
    g.rig[4].power = 1;
    let after = gain_audit::project(&t, g, &changes);
    for viewer in AUDIENCES {
        let v = after.view(viewer);
        let rows = v["boardReceipts"].as_array().unwrap();
        let events = v["events"].as_array().unwrap();
        assert_eq!(rows.len(), 5, "{viewer} {rows:?}");
        let mut previous = None;
        for (row, (src, target)) in rows.iter().zip([(0, 0), (1, 1), (0, 2), (1, 1), (3, 4)]) {
            assert_eq!(row["kind"], "counter");
            assert_eq!(row["uid"], slots[target]);
            let event = events
                .iter()
                .find(|e| e["eventId"] == row["event"])
                .unwrap();
            assert_eq!(event["at"], row["at"]);
            assert_eq!(event["cause"]["uid"], slots[src], "{event}");
            assert_ne!(previous, Some(&row["event"]));
            previous = Some(&row["event"]);
        }
        assert_ne!(rows[1]["event"], rows[3]["event"]);
        let gap = rows[2]["at"].as_u64().unwrap() - rows[1]["at"].as_u64().unwrap();
        assert_eq!(
            gap,
            if matches!(viewer, "corp" | "omni") {
                2
            } else {
                1
            }
        );
    }
}

#[test]
fn a_revealed_transfer_keeps_its_explicit_parent_across_a_private_look_and_a_later_draw() {
    use trace7_live::manual::{Location, Rule};
    let t = table(
        "corp",
        json!({"deck":["hedge_fund","whitespace","ice_wall"]}),
        json!({}),
        json!([]),
    );
    let mut g = t.game.trusted_game().clone();
    let pieces = g.corp.deck.drain(..2).collect::<Vec<_>>();
    g.corp.hand.extend(pieces);
    let card = Source::from(&g.corp.hand[0]);
    let fetched = g.handle(&g.corp.hand[0]);
    let drawn = Source::from(&g.corp.hand[1]);
    let mut changes = gain_audit::journal(
        [
            Fact::Reveal {
                side: Corp,
                ids: vec![card.print],
                from: Some(Location::Deck),
                by_source: false,
            },
            Fact::Look {
                side: Corp,
                deck: Corp,
                ids: vec![drawn.print],
                public_count: false,
                revealed: false,
            },
            Fact::ToHand {
                card,
                from: Location::Deck,
                public: true,
                revealed: true,
            },
            Fact::Draw {
                side: Corp,
                cards: vec![drawn],
            },
        ]
        .map(|f| (Cause::Rule(Rule::Action), f)),
    );
    changes.events[2].parent = Some(changes.events[0].id);
    let after = gain_audit::project(&t, g, &changes);
    for viewer in AUDIENCES {
        let v = after.view(viewer);
        let events = v["events"].as_array().unwrap();
        let find = |kind: &str| events.iter().find(|e| e["kind"] == kind).unwrap();
        let reveal = find("reveal");
        let transfer = find("transfer");
        let draw = find("draw");
        assert_eq!(transfer["revealAt"], reveal["at"]);
        assert_eq!(transfer["revealEvent"], reveal["eventId"]);
        assert_eq!(transfer["revealed"], true);
        assert_ne!(transfer["revealEvent"], draw["eventId"]);
        let own = matches!(viewer, "corp" | "omni");
        assert_eq!(
            transfer["at"].as_u64().unwrap(),
            reveal["at"].as_u64().unwrap() + u64::from(own)
        );
        assert_eq!(
            transfer["handUid"].as_str(),
            own.then_some(fetched.as_str())
        );
    }
}

#[test]
fn simultaneous_returns_keep_private_ice_separate_from_a_public_program_going_to_stack() {
    use trace7_live::manual::{Location, Rule};
    let t = table(
        "corp",
        json!({}),
        json!({"rig":["conduit"]}),
        json!([{"id":"rd","ice":["karuna"]}]),
    );
    let mut g = t.game.trusted_game().clone();
    let mut ice = g.server_mut("rd").unwrap().ice.remove(0);
    let old_ice = Source::from(&ice);
    let slot = g.handle(&ice);
    g.rotate(&mut ice);
    let hand = Source::from(&ice);
    let private = g.handle(&ice);
    g.corp.hand.push(ice);
    let mut prog = g.rig.remove(0);
    let old_prog = Source::from(&prog);
    let program = g.handle(&prog);
    g.rotate(&mut prog);
    g.runner.deck.insert(0, prog);
    let changes = gain_audit::journal(
        [
            Fact::Returned {
                card: old_ice,
                from: Location::Installed(Some("rd".into())),
                hand: Some(hand),
                public: false,
                reported: true,
            },
            Fact::Returned {
                card: old_prog,
                from: Location::Installed(None),
                hand: None,
                public: true,
                reported: true,
            },
        ]
        .map(|f| (Cause::Rule(Rule::Action), f)),
    );
    let after = gain_audit::project(&t, g, &changes);
    for seat in AUDIENCES {
        let v = after.view(seat);
        let rows = v["events"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        let own = matches!(seat, "corp" | "omni");
        assert_eq!(rows[0]["kind"], "return");
        assert_eq!(rows[0]["destination"], "hand");
        assert_eq!(rows[0]["uid"], slot);
        assert_eq!(rows[0]["id"].as_str(), own.then_some("karuna"));
        assert_eq!(rows[0]["handUid"].as_str(), own.then_some(private.as_str()));
        assert_eq!(rows[1]["destination"], "deck");
        assert_eq!(rows[1]["uid"], program);
        assert_eq!(rows[1]["id"], "conduit");
        if !own {
            assert!(!v.to_string().contains("Karuna"));
        }
    }
}

#[test]
fn both_ice_keep_the_public_derez_receipt_after_the_faces_turn_down() {
    use trace7_live::manual::Rule;
    let t = table(
        "corp",
        json!({}),
        json!({}),
        json!([{"id":"hq","ice":[{"id":"palisade","rezzed":true},{"id":"karuna","rezzed":true}]}]),
    );
    let mut g = t.game.trusted_game().clone();
    let copies = g
        .server("hq")
        .unwrap()
        .ice
        .iter()
        .map(|p| (Source::from(p), g.handle(p)))
        .collect::<Vec<_>>();
    let changes = gain_audit::journal(copies.iter().map(|(card, _)| {
        let ice = g.piece_mut(card.uid).unwrap();
        ice.rezzed = false;
        ice.faceup = false;
        (
            Cause::Rule(Rule::Action),
            Fact::Derezzed {
                card: *card,
                by: Corp,
                lock: None,
            },
        )
    }));
    let after = gain_audit::project(&t, g, &changes);
    for seat in AUDIENCES {
        let v = after.view(seat);
        let receipts = v["boardReceipts"].as_array().unwrap();
        assert_eq!(receipts.len(), 2);
        for (r, (_, slot)) in receipts.iter().zip(&copies) {
            assert_eq!(r["uid"], slot.as_str());
            assert_eq!(r["kind"], "derez");
        }
        assert_ne!(receipts[0]["event"], receipts[1]["event"]);
        let captions = v["logMessages"].to_string();
        for (card, _) in &copies {
            let name = card.print.card().title.as_str();
            assert!(captions.contains(name), "{seat} {captions}");
        }
        if matches!(seat, "runner" | "public") {
            assert!(!v["servers"].to_string().contains("karuna"));
        }
    }
}

#[test]
fn an_install_and_immediate_rez_do_not_publish_the_private_hand_link_or_swallow_advancement() {
    use trace7_live::manual::{Location, Rule};
    let t = table("corp", json!({"hand":["pharos"]}), json!({}), json!([]));
    let mut g = t.game.trusted_game().clone();
    let mut piece = g.corp.hand.remove(0);
    let hand = Source::from(&piece);
    let private = g.handle(&piece);
    g.rotate(&mut piece);
    piece.rezzed = true;
    piece.faceup = true;
    piece.advancement = 1;
    let card = Source::from(&piece);
    let slot = g.handle(&piece);
    g.server_mut("hq").unwrap().ice.push(piece);
    let changes = gain_audit::journal(
        [
            Fact::Installed {
                public: false,
                server: Some("hq".into()),
                card,
                from: Location::Hand,
                hand: Some(hand),
                host: None,
                click_cost: 0,
                swap: None,
            },
            Fact::Rezzed { card, paid: 0 },
            Fact::Counter {
                card,
                purpose: None,
                kind: trace7_rules::CounterKind::Advancement,
                delta: 1,
                remaining: 1,
            },
        ]
        .map(|f| (Cause::Rule(Rule::Action), f)),
    );
    let after = gain_audit::project(&t, g, &changes);
    for seat in AUDIENCES {
        let v = after.view(seat);
        let events = v["events"].as_array().unwrap();
        assert_eq!(events.len(), 3, "{seat}: {events:?}");
        assert_eq!(events[0]["kind"], "install");
        assert_eq!(events[0]["uid"], slot);
        let receipts = v["boardReceipts"].as_array().unwrap();
        for kind in ["rez", "counter"] {
            let row = receipts.iter().find(|r| r["kind"] == kind).unwrap();
            assert_eq!(row["uid"], slot);
            let nth = if kind == "rez" { 1 } else { 2 };
            assert_eq!(row["event"], events[nth]["eventId"]);
            assert_eq!(row["at"], events[nth]["at"]);
            assert_ne!(row["event"], events[0]["eventId"]);
        }
        let own = matches!(seat, "corp" | "omni");
        assert_eq!(
            events[0].to_string().contains(&private),
            own,
            "{seat} {:?}",
            events[0]
        );
    }
}

#[test]
fn a_full_break_keeps_both_rows_and_the_selected_unity_after_the_encounter() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"rig":["unity"]}),
        json!([{"id":"rd","ice":[{"id":"whitespace","rezzed":true}]}]),
    );
    t.step(Action::Run("rd".into()));
    let g = t.game.trusted_game();
    let source = g.handle(&g.rig[0]);
    let slot = g.handle(&g.server("rd").unwrap().ice[0]);
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
    for _ in 0..16 {
        if t.game
            .trusted_game()
            .run
            .as_ref()
            .is_none_or(|r| r.ice.is_none())
        {
            break;
        }
        t.apply(Action::Continue);
    }
    assert!(
        t.game
            .trusted_game()
            .run
            .as_ref()
            .is_none_or(|r| r.ice.is_none())
    );
    for seat in AUDIENCES {
        let runs = events(&t, seat, "run");
        let breaks = runs
            .iter()
            .filter_map(|e| e.get("break"))
            .collect::<Vec<_>>();
        assert!(
            breaks
                .iter()
                .all(|b| b["source"]["uid"] == source && b["ice"]["uid"] == slot)
        );
        let indices = breaks
            .iter()
            .flat_map(|b| b["indices"].as_array().unwrap())
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(
            indices,
            json!([0, 1]).as_array().unwrap().clone(),
            "{seat} {breaks:?}"
        );
        assert_eq!(breaks.last().unwrap()["full"], true);
    }
}

#[test]
fn self_trash_and_core_damage_link_the_hand_limit_to_the_hit_in_every_audience() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"rig":["light_the_fire"],"hand":["sure_gamble","diesel"]}),
        json!([{"id":"remote1","root":["offworld_office"]}]),
    );
    let uid = t.game.trusted_game().rig[0].uid;
    t.step(Action::Ability { uid, index: 0 });
    assert!(t.game.trusted_game().rig.is_empty());
    for seat in AUDIENCES {
        let damage = events(&t, seat, "damage");
        assert_eq!(damage.len(), 1);
        let stats = history(&t, seat, "statChanges");
        let limit = stats.iter().find(|s| s["stat"] == "handSize").unwrap();
        assert_eq!(limit["from"], 5);
        assert_eq!(limit["to"], 4);
        assert!(damage[0]["eventId"].is_string());
        assert_eq!(
            limit["cause"]["event"], damage[0]["eventId"],
            "{seat} {stats:?}"
        );
    }
}

#[test]
fn a_counter_gain_and_spend_leave_distinct_receipts_with_no_net_change() {
    let t = table("runner", json!({}), json!({"rig":["conduit"]}), json!([]));
    let g = t.game.trusted_game();
    let card = Source::from(&g.rig[0]);
    let slot = g.handle(&g.rig[0]);
    let changes = gain_audit::journal([(1, 1), (-1, 0)].map(|(delta, remaining)| {
        (
            Cause::Card(card),
            Fact::Counter {
                card,
                kind: trace7_rules::CounterKind::Virus,
                purpose: None,
                delta,
                remaining,
            },
        )
    }));
    let after = gain_audit::project(&t, g.clone(), &changes);
    for seat in AUDIENCES {
        let v = after.view(seat);
        let receipts = v["boardReceipts"].as_array().unwrap();
        assert_eq!(receipts.len(), 2);
        for (r, amount) in receipts.iter().zip([1, -1]) {
            assert_eq!(r["uid"], slot);
            assert_eq!(r["counter"], "virus");
            assert_eq!(r["amount"], amount);
        }
        assert_ne!(receipts[0]["event"], receipts[1]["event"]);
    }
}

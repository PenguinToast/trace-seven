//! Public costs and nested encounters survive every seat checkpoint.
use super::*;
use trace7_rules::{
    id,
    run::{self, Window},
};

fn position(servers: Value, rig: Value) -> Table {
    Table::position(json!({
        "id":"interactions","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":20,
            "hand":["sure_gamble","diesel","sure_gamble","diesel","sure_gamble"],"deck":["diesel"]},
        "servers":servers,"rig":rig
    }))
}
fn defender(t: &Table, server: &str) -> u32 {
    t.game.trusted_game().server(server).unwrap().ice[0].uid
}
fn rezzing(t: &mut Table, server: &str) {
    let id = defender(t, server);
    t.step(Action::Run(server.into()));
    t.choose(|a| matches!(a,Action::Rez{uid,..} if *uid==id));
}
pub(super) fn through(t: &mut Table, until: impl Fn(&trace7_rules::Game) -> bool) {
    for _ in 0..52 {
        let g = t.game.trusted_game();
        if until(g) {
            return;
        }
        let m = t.game.menu(g.side);
        let a = m
            .iter()
            .find(|a| matches!(a, Action::Continue))
            .or_else(|| m.first())
            .unwrap_or_else(|| {
                panic!(
                    "empty menu for {:?} after {:?}, run {:?} and winner {:?}",
                    g.side,
                    t.lines("runner"),
                    g.run.as_ref().map(|r| (r.phase, r.ice)),
                    g.winner
                )
            })
            .clone();
        t.apply(a);
    }
    panic!("did not reach the intended run window")
}
fn prices(t: &Table, seat: usize) -> Vec<&Value> {
    t.frames
        .iter()
        .flat_map(|f| {
            f.seats[seat]["boardReceipts"]
                .as_array()
                .into_iter()
                .flatten()
        })
        .filter(|r| r["kind"] == "price")
        .collect()
}

#[test]
fn power_spend_and_derez_result_share_the_original_action_across_reconnect() {
    fn rd_ice(view: &Value) -> &Value {
        let server = view["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "rd")
            .unwrap();
        &server["ice"][0]
    }

    for spent in [0, 4] {
        let mut t = position(
            json!([{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]),
            json!([{"id":"baklan_bochkin","counters":{"power":4}}]),
        );
        let tool = t.game.trusted_game().rig[0].uid;
        t.step(Action::Run("rd".into()));
        t.choose(|a| matches!(a, Action::Ability { uid, .. } if *uid == tool));
        let prompt = t.frames.len() - 1;
        t.step(Action::Runner(trace7_rules::runner::Choice::Amount(spent)));
        for viewer in ["runner", "corp", "public", "omni"] {
            // Use this viewer's slot after the puzzle has adopted its
            // authenticated match binding, while the ice is still rezzed.
            let before = t.frames[prompt].view(viewer);
            let handle = rd_ice(&before)["uid"].as_str().unwrap();
            assert_eq!(before["run"]["ice"], handle, "{viewer}");
            let v = t.frames.last().unwrap().view(viewer);
            assert_eq!(rd_ice(&v)["uid"], handle, "{viewer}");
            assert_eq!(rd_ice(&v)["rezzed"] == true, spent == 0, "{viewer}");
            let lines = v["logMessages"].as_array().unwrap();
            assert!(
                !v["boardReceipts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|r| { r["kind"] == "counter" && r["counter"] == "power" })
            );
            let outcomes: Vec<_> = lines
                .iter()
                .filter(|line| line["message"]["args"]["0"]["key"] == "Runner spends {counter}")
                .collect();
            assert_eq!(outcomes.len(), 1, "{viewer}: {lines:?}");
            let args = &outcomes[0]["message"]["args"];
            assert_eq!(args["0"]["args"]["counter"]["args"]["n"], spent);
            assert_eq!(
                args["1"],
                view::printed_title(id("baklan_bochkin").unwrap())
            );
            let receipts = v["boardReceipts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["kind"] == "derez")
                .collect::<Vec<_>>();
            if spent == 0 {
                assert_eq!(args["2"]["key"], "No derez");
                assert!(receipts.is_empty());
            } else {
                assert_eq!(args["2"]["key"], "Derezzed {card}");
                assert_eq!(receipts.len(), 1);
                assert_eq!(receipts[0]["uid"], handle, "{viewer}");
            }
        }
    }
}

#[test]
fn a_power_spend_is_visible_at_trash_replacement_and_the_result_is_not_a_second_payment() {
    for (spent, met) in [(1, false), (4, true)] {
        let mut t = Table::position(json!({
            "id":"power", "target":{"kind":"points"}, "side":"runner", "clicks":4,
            "corp":{"identity":"skorpios_defense_systems_persuasive_power","credits":10,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"hand":["sure_gamble"],"deck":["diesel"]},
            "rig":[{"id":"baklan_bochkin","counters":{"power":4}}],
            "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]
        }));
        let tool = t.game.trusted_game().rig[0].uid;
        t.step(Action::Run("rd".into()));
        t.choose(|a| matches!(a, Action::Ability { uid, .. } if *uid == tool));
        t.step(Action::Runner(trace7_rules::runner::Choice::Amount(spent)));
        let pause = t.frames.len() - 1;
        assert_eq!(t.game.trusted_game().side, Side::Corp);
        assert_eq!(t.game.trusted_game().runner.tags, 0);
        t.step(Action::Select(tool));
        assert_eq!(t.game.trusted_game().runner.tags, 1);
        for viewer in ["corp", "runner", "public", "omni"] {
            let first = t.frames[pause].view(viewer);
            let receipts = &first["boardReceipts"];
            let payments: Vec<_> = receipts
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["kind"] == "counter" && r["counter"] == "power")
                .collect();
            assert_eq!(payments.len(), 1, "{viewer}: {receipts:?}");
            assert_eq!(payments[0]["amount"], -spent);
            assert!(
                !receipts
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["kind"] == "derez")
            );
            let result = t.frames.last().unwrap().view(viewer);
            let log = result["logMessages"].to_string();
            assert!(!log.contains("Runner spends {counter}"));
            assert!(
                log.contains(if met { "Derezzed {card}" } else { "No derez" }),
                "{viewer}: {log}"
            );
            let mut flips = 0;
            for r in result["boardReceipts"].as_array().into_iter().flatten() {
                assert_ne!(r["counter"], "power");
                flips += usize::from(r["kind"] == "derez");
            }
            assert_eq!(flips, usize::from(met));
        }
    }
}

#[test]
fn echo_counts_its_own_rez_and_survives_the_extra_cost_on_bloops_public_receipt() {
    ruling!(echo);
    let mut t = position(
        json!([{"id":"rd","ice":[{"id":"echo","rezzed":false}]},{"id":"hq","ice":[{"id":"bloop","rezzed":false}]}]),
        json!([]),
    );
    let echo = defender(&t, "rd");
    let bloop = defender(&t, "hq");
    rezzing(&mut t, "rd");
    through(&mut t, |g| g.run.is_none());
    assert_eq!(t.game.trusted_game().piece(echo).unwrap().power, 1);
    rezzing(&mut t, "hq");
    through(&mut t, |g| g.piece(bloop).unwrap().rezzed);
    let g = t.game.trusted_game();
    assert!(!g.piece(echo).unwrap().rezzed);
    assert_eq!(g.piece(echo).unwrap().power, 1);
    for (i, seat) in ["corp", "runner"].into_iter().enumerate() {
        let list = prices(&t, i);
        let receipt = list.last().expect("public additional payment");
        assert_eq!(
            receipt["extra"],
            json!({"key":"Derezzed {card}","args":{"card":view::printed_title(id("echo").unwrap())}})
        );
        let lines = t.lines(seat);
        let at = receipt["at"].as_u64().unwrap() as usize - 1;
        assert!(lines[at].starts_with("Corp rezzes Bloop"), "{lines:?}");
        if seat == "runner" {
            assert!(lines[..at].iter().all(|s| !s.contains("Bloop")));
        }
    }
    through(&mut t, |g| g.run.is_none());
    rezzing(&mut t, "rd");
    through(&mut t, |g| g.piece(echo).unwrap().power == 2);
    let g = t.game.trusted_game();
    assert_eq!(run::live_subroutines(g, g.piece(echo).unwrap()).count(), 2);
}

#[test]
fn chromatophores_changes_even_unrezzed_ice_and_cats_cradle_owns_the_surcharge() {
    ruling!(chromatophores);
    let mut t = position(
        json!([{"id":"hq","ice":[{"id":"palisade","rezzed":false,"hosted":["chromatophores"]}]}]),
        json!(["cats_cradle"]),
    );
    let card = defender(&t, "hq");
    let g = t.game.trusted_game();
    assert!(!g.piece(card).unwrap().rezzed);
    assert!(g.ice_has_type(g.piece(card).unwrap(), "code gate"));
    let before = g.corp.credits;
    rezzing(&mut t, "hq");
    through(&mut t, |g| g.piece(card).unwrap().rezzed);
    assert_eq!(t.game.trusted_game().corp.credits, before - 4);
    for i in 0..2 {
        let all = prices(&t, i);
        let receipt = all.last().unwrap();
        assert_eq!(
            receipt["parts"],
            json!([{"label":view::printed_title(id("cats_cradle").unwrap()),"amount":1}])
        );
    }
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
    through(&mut t, |g| {
        g.run
            .as_ref()
            .is_none_or(|r| matches!(r.phase, Window::Movement | Window::RunEnd))
    });
    assert_eq!(
        t.game.trusted_game().run.as_ref().unwrap().phase,
        Window::Movement
    );
}

#[test]
fn konjin_hides_both_bids_until_payment_and_resumes_after_doomscroll() {
    for (corp, runner) in [(0, 0), (1, 2)] {
        let mut t = position(
            json!([{"id":"rd","ice":[{"id":"konjin","rezzed":true}]},{"id":"hq","ice":[{"id":"doomscroll","rezzed":true}]}]),
            json!([]),
        );
        let ice = defender(&t, "rd");
        let before = [
            t.game.trusted_game().corp.credits,
            t.game.trusted_game().runner.credits,
        ];
        t.step(Action::Run("rd".into()));
        for (actor, bid) in [(Corp, corp), (Runner, runner)] {
            through(&mut t, |g| g.actions().contains(&Action::Bid(0)));
            let g = t.game.trusted_game();
            assert_eq!(g.side, actor);
            assert_eq!(before, [g.corp.credits, g.runner.credits]);
            assert!(t.lines("runner").iter().all(|l| !l.contains("bid")));
            for seat in ["corp", "runner"] {
                assert!(t.frames.iter().all(|f| {
                    f.view(seat)["events"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .all(|e| e["kind"] != "psi")
                }));
            }
            t.apply(Action::Bid(bid));
        }
        through(&mut t, |g| {
            g.run
                .as_ref()
                .is_some_and(|r| r.phase == Window::EncounterIce && r.ice == Some(ice))
                && g.phase == trace7_rules::Phase::Run
        });
        for seat in ["corp", "runner"] {
            let mut bids = Vec::new();
            for frame in &t.frames {
                let v = frame.view(seat);
                for e in v["events"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|e| e["kind"] == "psi")
                {
                    bids.push(json!([e["id"], e["corp"], e["runner"]]));
                }
            }
            assert_eq!(bids, [json!(["konjin", corp, runner])]);
        }
        let g = t.game.trusted_game();
        assert_eq!(g.runner.tags, u16::from(corp != runner));
        assert_eq!(
            t.lines("runner")
                .iter()
                .any(|x| x == "Encounter Doomscroll · Konjin"),
            corp != runner
        );
        assert_eq!(
            [g.corp.credits, g.runner.credits],
            [before[0] - corp, before[1] - runner]
        );
        assert_eq!(g.run.as_ref().unwrap().ice, Some(ice));
    }
}

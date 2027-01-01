use super::*;

fn choose_offer(t: &mut Table, pick: impl Fn(&Value) -> bool) {
    let mut selected = None;
    for _ in 0..24 {
        let g = t.game.trusted_game();
        let menu = t.game.menu(g.side);
        if let Some(a) = menu.iter().find(|a| pick(&view::action(g, a))) {
            selected = Some(a.clone());
            break;
        }
        assert!(menu.contains(&Action::Continue), "stalled at {menu:?}");
        t.apply(Action::Continue);
    }
    t.apply(selected.expect("missing choice"));
}

fn finish(t: &mut Table) {
    for _ in 0..28 {
        let g = t.game.trusted_game();
        if g.run.is_none() {
            return;
        }
        let menu = t.game.menu(g.side);
        let action = [
            Action::Continue,
            Action::Encounter(RunChoice::Leave),
            Action::Encounter(RunChoice::Central),
            Action::Encounter(RunChoice::Done),
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .unwrap_or_else(|| panic!("missing pass in {menu:?}"));
        t.apply(action);
    }
    panic!("run did not finish");
}

fn has_card(m: &Value, name: &str) -> bool {
    if m["key"] == "@card" && m["args"]["0"] == name {
        return true;
    }
    m["args"]
        .as_object()
        .is_some_and(|args| args.values().any(|a| has_card(a, name)))
}

// runCostLog:17
#[test]
fn a_declined_run_has_a_private_receipt_and_stacked_tolls_pay_once() {
    let mut t = Table::position(
        json!({"id":"quoted","target":{"kind":"points"},"side":"runner","clicks":5,
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":10,"hand":["overclock"],"deck":["diesel"]},
        "servers":[{"id":"hq","root":[
            {"id":"cold_site_server","rezzed":true,"counters":{"power":1}},
            {"id":"cold_site_server","rezzed":true,"counters":{"power":2}}]},
            {"id":"rd","root":[{"id":"cold_site_server","rezzed":true,"counters":{"power":4}}]}]}),
    );
    let run = Action::Run("hq".into());
    let fee = view::action(t.game.trusted_game(), &run)["costExplanation"].clone();
    let name = "Cold Site Server";
    assert!(has_card(&fee, name), "{fee}");
    for key in ["{0}[click]", "{0}₡"] {
        assert!(
            fee.to_string()
                .contains(&json!({"key":key,"args":{"0":3}}).to_string()),
            "{fee}"
        );
    }
    t.choose(|a| matches!(a, Action::Play { .. }));
    let pick = Action::Runner(Choice::Run("hq".into()));
    assert_eq!(
        view::action(t.game.trusted_game(), &pick)["costExplanation"],
        fee
    );
    t.step(pick);
    let prompt = &t.last()[Runner as usize]["promptMessage"];
    assert!(has_card(prompt, name), "{prompt}");
    let g = t.game.trusted_game();
    let before = (g.runner.credits, g.runner.clicks);
    t.step(Action::Runner(Choice::Confirm(false)));
    let g = t.game.trusted_game();
    assert_eq!(before, (g.runner.credits, g.runner.clicks));
    assert!(g.this_turn.ran.is_empty());
    let decline = "Runner declines to pay 3 credits and 3 clicks to run HQ · Cold Site Server";
    let receipt = history(&t, "runner", "logMessages");
    let line = t
        .lines("runner")
        .iter()
        .position(|l| l == decline)
        .unwrap_or_else(|| panic!("{receipt:?}"));
    assert!(has_card(&receipt[line]["message"], name));
    t.step(run);
    for seat in VIEWERS {
        let lines = t.lines(seat);
        let mut expected = Vec::new();
        if seat == "runner" {
            expected.push(decline)
        }
        expected.extend([
            "Runner pays 3 credits to run · Cold Site Server",
            "Runner spends 3 clicks · Cold Site Server",
        ]);
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.contains(" · Cold Site Server"))
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            lines.iter().any(|s| s.contains("declines to pay")),
            seat == "runner"
        );
    }
}

// runCostLog:53
#[test]
fn lucky_charm_names_the_prevented_stop_without_claiming_a_second_end() {
    for prevent in [true, false] {
        let t = ledger::table(
            SYNDICATE,
            json!(["hedge_fund"]),
            json!(["lucky_charm"]),
            json!([{"id":"rd","root":[{"id":"manegarm_skunkworks","rezzed":true}]}]),
            8,
            0,
        );
        let mut g = t.game.trusted_game().clone();
        g.this_turn.successful.push("hq".into());
        g.this_turn.ran = g.this_turn.successful.clone();
        let mut t = Table::new(ManualMatch::opened(g));
        t.step(Action::Run("rd".into()));
        t.step(Action::Encounter(RunChoice::EndRun));
        choose_offer(&mut t, |a| a["answer"] == prevent);
        finish(&mut t);
        assert_eq!(
            t.game
                .trusted_game()
                .this_turn
                .successful
                .servers()
                .iter()
                .any(|s| s == "rd"),
            prevent
        );
        let lines = t.lines("public");
        assert_eq!(
            lines
                .iter()
                .any(|s| s == "Manegarm Skunkworks ends the run"),
            !prevent,
            "{lines:?}"
        );
        assert_eq!(
            lines
                .iter()
                .any(|s| s == "Lucky Charm · Prevented Manegarm Skunkworks from ending the run"),
            prevent,
            "{lines:?}"
        );
    }
}

// runCostLog:67
#[test]
fn anoetic_void_preserves_two_anonymous_hq_trash_events_before_the_stop() {
    let mut t = Table::position(
        json!({"id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":SYNDICATE,"credits":5,"hand":["urtica_cipher","offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":10,"deck":["diesel"]},
        "servers":[{"id":"hq","root":[{"id":"anoetic_void","rezzed":true}]}]}),
    );
    t.step(Action::Run("hq".into()));
    choose_offer(&mut t, |a| a["answer"] == true);
    // If all of HQ is owed, both cards can be paid during resolution.
    // Any remaining explicit picks must use the current hand handles.
    for _ in 0..12 {
        let g = t.game.trusted_game();
        if g.corp.hand.is_empty() {
            break;
        }
        let menu = t.game.menu(g.side);
        let act = menu
            .iter()
            .find(|a| matches!(a,Action::Select(uid) if g.corp.hand.iter().any(|p| p.uid == *uid)))
            .cloned()
            .unwrap_or(Action::Continue);
        t.apply(act);
    }
    assert!(t.game.trusted_game().corp.hand.is_empty());
    finish(&mut t);
    for seat in ["runner", "public"] {
        let lines = t.lines(seat);
        assert_eq!(
            lines
                .iter()
                .filter(|s| s.as_str() == "Trashed a facedown card · From HQ · Anoetic Void")
                .count(),
            2,
            "{lines:?}"
        );
        let messages = history(&t, seat, "logMessages");
        for secret in [
            "Urtica Cipher",
            "urtica_cipher",
            "Offworld Office",
            "offworld_office",
        ] {
            assert!(
                !json!(messages).to_string().contains(secret)
                    && !lines.iter().any(|l| l.contains(secret))
            );
        }
        assert_eq!(lines.last().unwrap(), "Anoetic Void ends the run");
        let trash = history(&t, seat, "events")
            .into_iter()
            .filter(|e| e["kind"] == "trash")
            .collect::<Vec<_>>();
        assert_eq!(trash.len(), 2);
        assert_ne!(trash[0]["eventId"], trash[1]["eventId"]);
        assert!(
            trash
                .iter()
                .all(|e| e.get("id").is_none() && e.get("uid").is_none())
        );
    }
}

// runCostLog:109
#[test]
fn lampades_logs_the_power_cost_and_only_the_required_stealth_spend() {
    for (id, title, cost) in [
        ("cerebral_overwriter", "Cerebral Overwriter", ""),
        (
            "regolith_mining_license",
            "Regolith Mining License",
            " and 2 stealth credits",
        ),
    ] {
        let mut t = ledger::table(
            SYNDICATE,
            json!([id]),
            json!([{"id":"lampades","counters":{"power":3}},{"id":"penumbral_toolkit","counters":{"credit":2}}]),
            json!([]),
            8,
            0,
        );
        let target = t.game.trusted_game().corp.deck[0].uid;
        t.step(Action::Run("rd".into()));
        t.choose(|a| matches!(a, Action::Encounter(RunChoice::TrashWithStealth { .. })));
        finish(&mut t);
        let g = t.game.trusted_game();
        assert!(g.corp.discard.iter().any(|p| p.uid == target));
        assert_eq!(g.rig[0].power, 2);
        let lines = t.lines("public");
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.contains(" · Lampades"))
                .cloned()
                .collect::<Vec<_>>(),
            [
                format!("Runner spends 1 power counter{cost} · Lampades"),
                format!("Trashed {title} · Lampades")
            ],
            "{lines:?}"
        );
    }
}

#[test]
fn a_stealth_reaction_observes_the_paid_power_before_trashing_the_card() {
    use trace7_rules::runner::{
        Choice::Mode,
        Mode::{Draw, Load},
    };
    for response in [Draw, Load] {
        let mut t = ledger::table(
            SYNDICATE,
            json!(["regolith_mining_license"]),
            json!([{"id":"lampades","counters":{"power":2}},{"id":"penumbral_toolkit","counters":{"credit":3}},"net_mercur"]),
            json!([]),
            8,
            0,
        );
        let target = t.game.trusted_game().corp.deck[0].uid;
        t.step(Action::Run("rd".into()));
        t.choose(|a| matches!(a, Action::Encounter(RunChoice::TrashWithStealth { .. })));
        let g = t.game.trusted_game();
        assert_eq!(g.accessed_card(), Some(target));
        assert_eq!((g.rig[0].power, g.rig[1].credits), (1, 1));
        assert_eq!(g.corp.deck[0].uid, target);
        t.step(Action::Runner(Mode(response)));
        finish(&mut t);
        let g = t.game.trusted_game();
        assert_eq!((g.rig[0].power, g.rig[1].credits), (1, 1));
        assert_eq!(g.corp.discard.iter().filter(|p| p.uid == target).count(), 1);
        assert_eq!(
            t.lines("public")
                .iter()
                .filter(|s| s.contains("spends") && s.contains("Lampades"))
                .count(),
            1
        );
    }
}

// runCostLog:127
#[test]
fn only_the_runner_sees_why_a_hidden_rd_steal_was_left_unpaid() {
    for credits in [4, 5] {
        let mut t = ledger::table(
            SYNDICATE,
            json!(["bellona"]),
            json!([]),
            json!([]),
            credits,
            0,
        );
        let agenda = t.game.trusted_game().corp.deck[0].uid;
        t.step(Action::Run("rd".into()));
        t.step(Action::Encounter(RunChoice::Leave));
        finish(&mut t);
        let g = t.game.trusted_game();
        assert_eq!(g.runner.credits, credits);
        assert_eq!(g.corp.deck[0].uid, agenda);
        let lines = t.lines("runner");
        assert!(
            lines.iter().any(|s| if credits == 4 {
                s.contains("Bellona") && s.contains("Can’t steal") && s.contains("5₡")
            } else {
                s.contains("declines to pay to steal Bellona")
            }),
            "{lines:?}"
        );
        for seat in ["corp", "public"] {
            assert!(
                !t.lines(seat)
                    .iter()
                    .any(|s| s.contains("Bellona") || s.contains("steal"))
            );
        }
    }
}

// runCostLog:85
#[test]
fn random_grip_costs_are_paid_once_per_steal_access_tool_or_outside_trash() {
    for action in ["steal", "tool", "outside"] {
        let hand = if action == "tool" {
            json!(["sure_gamble", "sure_gamble", "carmen", "cleaver"])
        } else {
            json!(["carmen", "cleaver"])
        };
        let rig = match action {
            "tool" => json!(["carnivore"]),
            "outside" => json!(["political_operative"]),
            _ => json!([]),
        };
        let t = Table::position(
            json!({"id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":SYNDICATE,"credits":5,"deck":["offworld_office"]},
            "runner":{"identity":CATALYST,"credits":8,"hand":hand,"deck":["diesel"]},
            "servers":[{"id":"rd","root":[{"id":"daniela_jorge_inacio","rezzed":true}]}],"rig":rig}),
        );
        let mut g = t.game.trusted_game().clone();
        let tax = &g.server("rd").unwrap().root[0];
        let tax_uid = tax.uid;
        let tax_handle = g.handle(tax);
        let expected = ["cleaver", "carmen"].map(|name| {
            g.runner
                .hand
                .iter()
                .find(|c| c.id.name() == name)
                .unwrap()
                .uid
        });
        // Place these copies at the two positions selected from the shrinking
        // grip by the fixture seed. Keep the production sampler intact.
        let mut random = g.clone();
        let mut slots = (0..g.runner.hand.len()).collect::<Vec<_>>();
        for uid in expected {
            let i = slots.remove(random.random(slots.len()));
            let source = g.runner.hand.iter().position(|c| c.uid == uid).unwrap();
            g.runner.hand.swap(i, source);
        }
        let mut t = Table::new(ManualMatch::opened(g));
        if action == "outside" {
            t.choose(|a| matches!(a, Action::Ability { .. }));
            choose_offer(&mut t, |a| a["card"] == tax_handle);
        } else {
            t.step(Action::Run("rd".into()));
            if action == "tool" {
                t.step(Action::Encounter(RunChoice::Root(tax_uid)));
                t.choose(|a| matches!(a, Action::Encounter(RunChoice::TrashWithGrip { .. })));
                // Accept the first card, then the unavoidable final card
                // may settle automatically after the earlier consent.
                t.choose(|a| matches!(a, Action::Select(_)));
                if t.game
                    .trusted_game()
                    .run
                    .as_ref()
                    .and_then(|r| r.grip_progress())
                    .is_some()
                {
                    t.choose(|a| matches!(a, Action::Select(_)));
                }
            } else {
                t.step(Action::Encounter(RunChoice::Central));
                t.step(Action::Encounter(RunChoice::Steal));
            }
        }
        let g = t.game.trusted_game();
        assert_eq!(
            g.runner
                .deck
                .iter()
                .skip(1)
                .map(|p| p.uid)
                .collect::<Vec<_>>(),
            expected,
            "{action}"
        );
        assert!(g.runner.hand.is_empty());
        let lines = t.lines("public");
        assert_eq!(
            lines
                .iter()
                .filter(|s| s.contains("bottom of the stack"))
                .collect::<Vec<_>>(),
            [
                "Runner puts 2 random cards from grip on the bottom of the stack · Daniela Jorge Inácio"
            ],
            "{action} {lines:?}"
        );
        assert!(
            lines
                .iter()
                .all(|s| !s.contains("Carmen") && !s.contains("Cleaver"))
        );
        if action == "tool" {
            assert_eq!(
                lines
                    .iter()
                    .filter(|s| s.as_str() == "Trashed Sure Gamble · From grip · Carnivore")
                    .count(),
                2,
                "{lines:?}"
            );
        }
    }
}

// runTargets:105
#[test]
fn a_refused_toll_keeps_the_active_identity_face_in_the_private_log() {
    let mut t = Table::position(json!({
        "id":"flipped","target":{"kind":"points"},"side":"runner","clicks":1,
        "corp":{"identity":"earth_station_sea_headquarters","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":8,"hand":["overclock"],"deck":["diesel"]},
        "servers":[{"id":"remote1","root":[
            {"id":"cold_site_server","rezzed":true,"counters":{"power":1}}]}]
    }));
    let mut game = t.game.trusted_game().clone();
    game.corp.identity.face = 1;
    let print = game.corp.identity.id.card();
    let title = &print.faces[0].title;
    t.game = ManualMatch::opened(game);
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(Action::Runner(Choice::Run("remote1".into())));
    let prompt = &t.last()[Runner as usize]["promptMessage"];
    assert!(has_card(prompt, title), "{prompt}");
    assert!(has_card(prompt, "Cold Site Server"));
    t.step(Action::Runner(Choice::Pass));
    for viewer in VIEWERS {
        let rows = history(&t, viewer, "logMessages");
        let mentions = rows.iter().filter(|row| {
            let m = &row["message"];
            has_card(m, title) && has_card(m, "Cold Site Server") && !has_card(m, &print.title)
        });
        assert_eq!(
            mentions.count(),
            usize::from(viewer == "runner"),
            "{viewer} {rows:?}"
        );
    }
}

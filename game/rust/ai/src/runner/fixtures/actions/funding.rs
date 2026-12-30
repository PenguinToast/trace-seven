use super::*;

#[test]
fn preserve_the_buy_in_for_a_transaction_when_both_plays_fit() {
    for (cash, clicks) in [(4, 3), (5, 2)] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":clicks,"rig":["grimoire"],
                "runner":{"credits":cash,"hand":["sure_gamble","parasite","corroder"]},
                "corp":{"credits":5,"hand":["hedge_fund"]},
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[("ice_wall", 2), ("hedge_fund", 3), ("project_atlas", 3)],
        );
        if cash == 4 {
            assert_eq!(p.step().kind, "credit");
            settle(&mut p);
        }
        assert_eq!(p.step().id, id("sure_gamble").ok());
        settle(&mut p);
        assert_eq!(p.step().id, id("parasite").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 7);
        assert!(p.game.server("rd").unwrap().ice.is_empty());
    }
}

// tests/ai/bioroidFunding.test.ts
#[test]
fn reserve_run_credits_for_inner_ice_but_stop_a_funded_bioroid_install() {
    for (cash, expected) in [(4, 2), (12, 0)] {
        let mut p = access_position(json!({
            "corp":{"hand":["hedge_fund"]},
            "runner":{"credits":cash,"hand":["overclock"]},
            "rig":["curupira","sang_kancil"],
            "servers":[{"id":"rd","ice":[{"id":"sleipnir","rezzed":true},{"id":"bran_1_0","rezzed":true}]}]
        }));
        p.level = 1;
        p.choose(|a| a.kind == "play" && a.id == id("overclock").ok());
        let mut clicks = 0;
        let mut picks = Vec::new();
        for _ in 0..100 {
            if p.game.winner.is_some() || p.game.phase == Phase::Action {
                break;
            }
            if p.game.side != Runner {
                let menu = p.game.actions();
                p.apply(if menu.contains(&Action::Continue) {
                    Action::Continue
                } else {
                    menu[0].clone()
                });
                continue;
            }
            let dest = |a: &Offer| {
                a.pick_purpose == Some(PickPurpose::Run) && a.mode.as_deref() == Some("rd")
            };
            let a = if p.game.run.is_none() && p.observe().offers.iter().any(dest) {
                p.choose(dest)
            } else {
                p.step()
            };
            if a.kind == "runner-ability" && a.id == id("bran_1_0").ok() {
                clicks += 1;
            }
            picks.push((a.kind, a.id.map(|x| x.name().to_owned()), a.ability_mode));
        }
        assert!(
            p.game.winner.is_some() || p.game.phase == Phase::Action,
            "{picks:?}"
        );
        assert_eq!(clicks, expected, "{cash} {picks:?}");
        assert!(
            p.observe().central_runs.iter().any(|s| s == "rd"),
            "{cash} {picks:?}"
        );
    }
}

#[test]
fn earn_a_hosted_spend_reward_without_triggering_an_active_grid() {
    use trace7_rules::run::Choice;
    for protected in [false, true] {
        let mut p = access_position(json!({
            "runner":{"credits":10,"hand":["sure_gamble"],"deck":["sure_gamble"]},
            "rig":["cleaver","the_twinning","trickster_taka"],
            "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}],
                        "root":[{"id":"shackleton_grid","rezzed":protected}]}]
        }));
        p.game
            .rig
            .iter_mut()
            .find(|p| p.id.name() == "trickster_taka")
            .unwrap()
            .credits = 1;
        p.apply(Action::Run("hq".into()));
        for _ in 0..20 {
            if let Some(pump) = p
                .game
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
            {
                p.apply(pump);
                break;
            }
            p.pass();
        }
        let v = p.observe();
        assert_eq!(v.suggested_funding, Some(0));
        let choice = p.step();
        assert_eq!(choice.amount, Some(i64::from(!protected)));
        assert_eq!(choice.funding_bonus, !protected);
        assert_eq!(
            p.observe()
                .rig
                .iter()
                .find(|p| p.id == id("the_twinning").ok())
                .unwrap()
                .counters
                .power,
            i64::from(!protected)
        );
    }
}

#[test]
fn spend_restricted_stealth_on_the_final_break_to_leave_cash_for_the_root() {
    use trace7_rules::run::Choice;
    for (credit, clicks, source, spend) in [
        (3, 1, "mantle", true),
        (3, 2, "mantle", false),
        (3, 1, "trickster_taka", true),
        (4, 1, "trickster_taka", false),
    ] {
        let mut p = access_position(json!({
            "clicks":clicks, "runner":{"credits":credit, "discard":["cleaver"]},
            "rig":["rising_tide","penrose",{"id":source,"counters":{"credit":1}}],
            "servers":[{"id":"remote1","ice":[{"id":"ice_wall","rezzed":true}],
                        "root":[{"id":"the_powers_that_be","rezzed":true}]}]
        }));
        p.apply(Action::Run("remote1".into()));
        for _ in 0..20 {
            if let Some(a) = p
                .game
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
            {
                p.apply(a);
                break;
            }
            p.pass();
        }
        let v = p.observe();
        assert_eq!(v.suggested_funding, Some(0));
        assert_eq!(v.focus.as_ref().and_then(|p| p.id), id(source).ok());
        assert_eq!(v.run.as_ref().unwrap().phase, "encounter-ice");
        assert_eq!(p.step().amount, Some(i64::from(spend)));
        assert_eq!(
            p.game.runner.credits,
            if spend { credit } else { credit - 1 }
        );
    }
}

#[test]
fn a_mature_bank_can_pay_for_an_encounter_on_its_last_run() {
    for held in [4, 5] {
        let mut p = access_position(json!({
            "clicks":1,"runner":{"credits":0},
            "rig":["corroder",{"id":"side_hustle","counters":{"credit":held}}],
            "servers":[{"id":"remote1","ice":[{"id":"ice_wall","rezzed":true}],
              "root":["offworld_office"]}]
        }));
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.runner.points = p.game.goal - 2;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let event = v
            .offers
            .iter()
            .find(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"))
            .unwrap();
        let mut visit = None;
        s.quote_offer(event, "remote1", 0, Launch::Now, Some(&mut visit));
        if held == 5 {
            assert!(visit.is_some());
            assert_eq!(p.step().server.as_deref(), Some("remote1"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
            assert_eq!(p.game.runner.credits, 5);
        } else {
            assert_ne!(p.pick().server.as_deref(), Some("remote1"));
        }
    }
}

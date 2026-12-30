//! Keep settlement within the window under test. A support asset should
//! not get credit for a rez during a later encounter or breach.
use super::office::Office;
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid,
};

pub(super) fn actions(t: &mut Office, clicks: u8) -> usize {
    t.game.corp.clicks = clicks;
    t.game.active = Corp;
    t.game.side = Corp;
    t.memory = Default::default();
    let mut taken = 0;
    for _ in 0..24 {
        let a = t.pick();
        if matches!(a.kind, OfferKind::EndTurn | OfferKind::Continue) {
            return taken;
        }
        if a.click_cost > 0
            || matches!(
                a.kind,
                OfferKind::Credit | OfferKind::Draw | OfferKind::Play | OfferKind::Advance
            )
        {
            taken += 1;
        }
        t.act();
        if t.game.winner.is_some() {
            return taken;
        }
    }
    panic!("Corp action phase did not end");
}

#[test]
fn fund_next_turns_advances_when_the_price_would_close_the_offer() {
    for (clicks, first, end) in [(2, "play", 8), (1, "advance", 4)] {
        let mut t = Office::standard();
        t.live("palisade", "new");
        let room = t.game.servers.last().unwrap().id.clone();
        let uid = t.put("offworld_office", &room);
        t.add("hedge_fund");
        t.game.corp.credits = 5;
        t.game.corp.clicks = clicks;
        assert_eq!(t.pick().kind, first);
        t.turn(clicks);
        assert_eq!(t.game.corp.credits, end);
        assert_eq!(t.game.piece(uid).unwrap().advancement, 1);
    }
}

#[test]
fn an_uncombined_response_can_rez_a_mine_when_a_click_remains() {
    for left in [0, 1] {
        let mut t = Office::standard();
        t.game.corp.credits = 5;
        t.game.corp.clicks = left + 1;
        t.add("regolith_mining_license");
        t.choose(|a| a.kind == "play" && a.server.as_deref() == Some("new"));
        assert_eq!(t.observe().window, Some("response"));
        assert_eq!(t.pick().kind.key() == "rez", left > 0);
    }
}

pub(super) fn window(t: &mut Office, site: &str, stop: &str) {
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.phase = Phase::Action;
    t.memory = Default::default();
    t.apply(Action::Run(site.into()));
    let mut entered = false;
    for _ in 0..40 {
        if t.game.run.is_none() || t.game.winner.is_some() {
            return;
        }
        let v = t.observe();
        let phase = v.run.as_ref().unwrap().phase;
        if phase == stop {
            entered = true;
        }
        if entered && phase != stop && t.game.phase == Phase::Run {
            return;
        }
        if t.game.side == Corp {
            t.step();
        } else {
            let menu = t.game.actions();
            let pass = menu
                .iter()
                .find(|a| **a == Action::Continue)
                .unwrap_or(&menu[0]);
            t.apply(pass.clone());
        }
    }
    panic!("approach did not finish")
}

fn agenda(t: &mut Office, name: &str, counters: i16) -> Uid {
    let uid = t.put(name, "new");
    t.game.piece_mut(uid).unwrap().advancement = counters;
    uid
}

#[test]
fn leave_a_three_click_ability_hidden_until_there_are_three_usable_clicks() {
    let mut t = Office::new();
    let uid = t.put("humanoid_resources", "new");
    actions(&mut t, 2);
    assert!(!t.piece(uid).rezzed);
    actions(&mut t, 3);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == uid));
}

#[test]
fn mandatory_rez_draws_must_fit_before_recovering_a_sabotaged_agenda() {
    use trace7_rules::{cards::Response, resource};
    for level in 0..=crate::ARCHITECT {
        for left in [1, 2] {
            let mut t = Office::standard();
            t.level = level;
            let doctor = t.put("spin_doctor", "new");
            t.game.corp.deck.truncate(left);
            let prize = t.top("offworld_office");
            t.game.active = Runner;
            t.game.side = Runner;
            t.game.phase = Phase::Action;
            let source = t.game.runner.identity.uid;
            resource::resolve_effect(&mut t.game, source, Response::Sabotage(1)).unwrap();
            assert_eq!(t.game.corp.deck.len(), left);
            assert!(t.game.corp.discard.iter().any(|p| p.uid == prize));
            window(&mut t, "archives", "approach-server");
            assert!(t.game.winner.is_none(), "level {level}, R&D {left}");
            if left == 1 {
                assert!(!t.piece(doctor).rezzed);
            } else {
                assert!(t.game.corp.deck.iter().any(|p| p.uid == prize));
            }
        }
    }
}

#[test]
fn keep_an_archive_rescue_hidden_until_a_full_hq_must_defend_the_prize() {
    let mut t = Office::new();
    let doctor = t.put("spin_doctor", "new");
    let agenda = t.copy("off_the_books");
    let uid = agenda.uid;
    t.game.corp.discard.push(agenda);
    for _ in 0..5 {
        t.add("hedge_fund");
    }
    super::hand_recovery::window(&mut t, None);
    assert!(!t.piece(doctor).rezzed);
    window(&mut t, "archives", "approach-server");
    assert_eq!(t.game.corp.hand.len(), 7);
    assert!(t.game.corp.deck.iter().any(|p| p.uid == uid));
}

#[test]
fn prevent_breaking_the_approached_bioroid_even_with_another_legal_target() {
    let mut t = Office::new();
    t.live("ansel_1_0", "hq");
    let wall = t.put("ansel_1_0", "rd");
    let source = t.put("trieste_model_bioroids", "new");
    actions(&mut t, 0);
    assert!(!t.piece(source).rezzed);
    window(&mut t, "rd", "approach-ice");
    assert!(t.piece(source).rezzed && t.piece(wall).rezzed);
    assert_eq!(
        t.game
            .rez_marks
            .iter()
            .filter(|&&(from, to)| from == source && to == wall)
            .count(),
        1
    );
}

#[test]
fn collect_an_ice_rez_bonus_only_if_the_defender_can_still_be_paid() {
    for funded in [true, false] {
        let mut t = Office::new();
        let wall = t.put("palisade", "rd");
        let asset = t.put("cybersand_harvester", "new");
        t.game.corp.credits = t.piece(wall).id.card().cost.unwrap() + if funded { 2 } else { 0 };
        window(&mut t, "rd", "approach-ice");
        assert!(t.piece(wall).rezzed);
        assert_eq!(t.piece(asset).credits, if funded { 2 } else { 0 });
    }
}

#[test]
fn prepare_to_prevent_only_the_net_damage_that_can_occur_in_this_window() {
    for (name, expected) in [
        ("neural_katana", true),
        ("fairchild_3_0", false),
        ("flare", false),
    ] {
        let mut t = Office::new();
        t.live(name, "rd");
        let source = t.put("prana_condenser", "new");
        window(&mut t, "rd", "approach-ice");
        assert_eq!(t.piece(source).rezzed, expected, "{name}");
    }
    for breach in [true, false] {
        let mut t = Office::new();
        let prize = agenda(&mut t, "fetal_ai", 5);
        let source = t.put("prana_condenser", "new");
        for _ in 0..4 {
            t.add("sure_gamble");
        }
        if breach {
            let site = t.site(prize);
            window(&mut t, &site, "approach-server");
        } else {
            actions(&mut t, 1);
            assert!(t.scored(prize));
        }
        assert_eq!(t.piece(source).rezzed, breach);
    }
}

#[test]
fn save_the_runner_tag_for_a_breach_that_can_steal_an_agenda() {
    let mut t = Office::new();
    let source = t.put("b_1001", "new");
    t.game.runner.tags = 1;
    window(&mut t, "archives", "approach-server");
    assert!(!t.piece(source).rezzed);
    for _ in 0..30 {
        if t.game.run.is_none() {
            break;
        }
        let menu = t.game.actions();
        t.apply(
            menu.iter()
                .find(|a| **a == Action::Continue)
                .unwrap_or(&menu[0])
                .clone(),
        );
    }
    window(&mut t, "rd", "approach-server");
    assert!(t.game.run.is_none());
    assert_eq!(t.game.runner.tags, 0);
}

#[test]
fn withhold_the_credit_loss_until_the_score_is_affordable() {
    let mut t = Office::new();
    let source = t.put("magistrate_revontulet", "new");
    let prize = agenda(&mut t, "off_the_books", 2);
    let prior = t.game.runner.credits;
    actions(&mut t, 0);
    assert!(!t.piece(source).rezzed);
    actions(&mut t, 1);
    assert!(t.scored(prize));
    assert_eq!(t.game.runner.credits, prior - 3);
}

#[test]
fn late_rez_counts_completed_actions_but_never_backdates_click_spend() {
    for (source, late_refund) in [("wage_workers", true), ("jeeves_model_bioroids", false)] {
        let mut t = Office::prepared(crate::tests::pilot::Pilot::open(serde_json::json!({
            "side":"corp","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":vec!["sure_gamble";8]},
            "servers":[{"id":"remote1","root":[source]},{"id":"remote2","root":["project_vitruvius"]}]
        })));
        let prize = t.game.server("remote2").unwrap().root[0].uid;
        for _ in 0..2 {
            t.apply(Action::Advance(prize));
            t.settle();
        }
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        let next = v.offers.iter().position(|a| a.kind == "advance").unwrap();
        let setup = seat.asset_setup(next).map(|i| v.offers[i].kind.key());
        assert_eq!(setup, late_refund.then_some("rez"), "{source}");

        t.choose(|a| a.kind == "rez");
        t.settle();
        let pending = t
            .observe()
            .servers
            .into_iter()
            .find(|s| s.id == "remote1")
            .unwrap();
        assert_eq!(
            pending.root[0].refund.unwrap().advance,
            if late_refund { 1 } else { 3 }
        );
        let before = t.game.corp.clicks;
        t.apply(Action::Advance(prize));
        assert_eq!(t.game.corp.clicks, before - 1 + u8::from(late_refund));

        // Even public, rezzed sources expose no private planning data to the Runner.
        t.game.side = Runner;
        t.game.phase = Phase::Response;
        let runner = t.game.observe(Runner, &[]).unwrap();
        let asset = &runner
            .servers
            .iter()
            .find(|s| s.id == "remote1")
            .unwrap()
            .root[0];
        assert!(asset.rezzed && asset.refund.is_none());
    }
}

#[test]
fn refund_only_the_third_consecutive_credit_action() {
    for clicks in [2, 3] {
        let mut t = Office::prepared(crate::tests::pilot::Pilot::open(serde_json::json!({
            "side":"corp","clicks":clicks,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
            "servers":[{"id":"remote1","root":["wage_workers"]}]
        })));
        let source = t.game.server("remote1").unwrap().root[0].uid;
        let count = actions(&mut t, clicks);
        assert_eq!(t.piece(source).rezzed, clicks == 3);
        assert_eq!(count, if clicks == 3 { 4 } else { 2 });
    }
}

#[test]
fn the_free_install_allows_a_two_click_score_using_a_commercial_operation() {
    let mut t = Office::new();
    let source = t.put("synchrocyclotron", "new");
    let site = t.site(source);
    t.put("palisade", &site);
    let doctor = t.put("spin_doctor", "new");
    let site = t.site(doctor);
    t.put("palisade", &site);
    t.put("palisade", "new");
    let target = t.add("off_the_books");
    t.add("flood_the_market");
    t.game.corp.credits = 6;
    actions(&mut t, 2);
    assert!(t.piece(source).rezzed);
    assert!(t.scored(target));
}

#[test]
fn a_free_install_and_credit_benefit_can_replace_an_ordinary_ice_click() {
    let mut t = Office::standard();
    let ice = t.add("palisade");
    t.add("key_performance_indicators");
    t.game.corp.clicks = 1;
    t.game.corp.credits = 5;
    let alternative = |t: &Office| {
        let v = t.observe();
        let i = v
            .offers
            .iter()
            .position(|a| a.kind == "play" && a.server.as_deref() == Some("rd"))
            .unwrap();
        crate::Seat::new(&v, &t.memory, t.context()).fund_corp_action(i)
    };
    let index = alternative(&t).unwrap();
    let selected = t.game.actions()[index].clone();
    t.apply(selected);
    t.settle();
    assert_eq!(t.game.corp.credits, 6);
    assert_eq!(t.game.corp.clicks, 0);
    assert!(
        t.game
            .servers
            .iter()
            .any(|s| s.ice.iter().any(|p| p.uid == ice))
    );

    let mut t = Office::standard();
    t.add("palisade");
    t.add("key_performance_indicators");
    t.put("offworld_office", "new");
    assert!(alternative(&t).is_none());
}

fn better_funding(t: &Office) -> Option<usize> {
    let v = t.observe();
    let credit = v.offers.iter().position(|a| a.kind == "credit").unwrap();
    crate::Seat::new(&v, &t.memory, t.context()).fund_corp_action(credit)
}

#[test]
fn fund_a_basic_credit_plan_with_an_affordable_transaction_but_never_a_forced_discard() {
    let mut t = Office::standard();
    t.identity("the_syndicate_profit_over_principle");
    t.game.corp.credits = 4;
    t.add("hedge_fund");
    t.add("hansei_review");
    assert!(better_funding(&t).is_none());
    t.game.corp.credits = 5;
    let better = better_funding(&t).unwrap();
    let chosen = t.game.actions()[better].clone();
    t.apply(chosen);
    t.settle();
    assert_eq!(t.game.corp.credits, 9);
    assert!(better_funding(&t).is_none());
}

#[test]
fn keep_the_basic_action_for_distinct_or_repeated_click_rewards() {
    let mut t = Office::standard();
    t.identity("mirrormorph_endless_iteration");
    t.game.corp.credits = 5;
    t.add("hedge_fund");
    assert!(better_funding(&t).is_none());

    let mut t = Office::prepared(crate::tests::pilot::Pilot::open(serde_json::json!({
        "side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":3,
            "deck":vec!["hedge_fund";8],"hand":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "deck":vec!["sure_gamble";8]},
        "servers":[{"id":"remote1","root":["wage_workers"]}]
    })));
    for _ in 0..2 {
        t.apply(Action::Credit);
        t.settle();
    }
    assert!(
        t.observe()
            .offers
            .iter()
            .any(|a| a.kind == "play" && a.id == trace7_rules::id("hedge_fund").ok())
    );
    assert!(better_funding(&t).is_none());
}

#[test]
fn pay_for_a_transaction_before_an_ice_install_strands_it() {
    let mut t = Office::standard();
    t.game.corp.credits = 10;
    t.put("whitespace", "hq");
    t.add("curtain_wall");
    t.add("restructure");
    let prepay = |t: &Office| {
        let v = t.observe();
        let i = v
            .offers
            .iter()
            .position(|a| a.kind == "play" && a.server.as_deref() == Some("hq"))
            .unwrap();
        crate::Seat::new(&v, &t.memory, t.context()).fund_corp_action(i)
    };
    t.game.corp.clicks = 1;
    assert!(prepay(&t).is_none());
    t.game.corp.clicks = 2;
    t.game.corp.credits = 11;
    assert!(prepay(&t).is_none());
    t.game.corp.credits = 10;
    let transaction = prepay(&t).unwrap();
    let action = t.game.actions()[transaction].clone();
    t.apply(action);
    t.settle();
    t.choose(|a| a.kind == "play" && a.server.as_deref() == Some("hq"));
    assert_eq!(t.game.phase, Phase::Replace);
    t.apply(Action::Answer(false));
    assert_eq!(t.game.server("hq").unwrap().ice.len(), 2);
    assert_eq!(t.game.corp.credits, 14);
}

#[test]
fn prepare_the_end_of_actions_discount_only_with_an_ice_to_install() {
    use trace7_rules::observation::Interaction;
    let mut t = Office::standard();
    t.put("palisade", "hq");
    let upgrade = t.put("mercia_b4ll4rd", "new");
    t.game.corp.credits = 9;
    t.game.corp.clicks = 0;
    assert_eq!(t.pick().kind, "end-turn");
    let ice = t.add("whitespace");
    assert_eq!(t.step().kind, "rez");
    t.settle();
    assert_eq!(t.step().kind, "end-turn");
    let select = t.step();
    assert_eq!(select.id, trace7_rules::id("whitespace").ok());
    let Some(Interaction::InstallSites(sites)) = select.interaction else {
        panic!("missing discounted sites")
    };
    assert!(sites.iter().any(|(name, fee)| name == "hq" && *fee == 0));
    t.step();
    if t.game.phase == Phase::Replace {
        t.apply(Action::Answer(false));
    }
    assert_eq!(t.site(ice), t.site(upgrade));
    assert_eq!(t.game.corp.credits, 7);
}

#[test]
fn tag_pressure_starts_next_turn_but_the_response_waits_for_a_tagged_run() {
    for tagged in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 12;
        let source = t.put("reboot_city_surveillance", "new");
        let hit = t.put("reboot_dedicated_response_team", "new");
        actions(&mut t, 0);
        assert!(t.piece(source).rezzed);
        assert!(!t.piece(hit).rezzed);
        t.game.runner.tags = if tagged { 1 } else { 0 };
        window(&mut t, "rd", "approach-server");
        assert_eq!(t.piece(hit).rezzed, tagged);
    }
}

#[test]
fn a_funded_current_taxes_basic_runs_without_replaying_its_duplicate() {
    let mut t = Office::standard();
    let id = trace7_rules::id("enhanced_login_protocol").unwrap();
    t.add(id.name());
    t.add(id.name());
    t.game.corp.credits = 10;
    t.game.corp.clicks = 2;
    assert_eq!(t.step().id, Some(id));
    t.settle();
    assert_eq!(t.observe().corp.active_current, Some(id));
    assert_ne!(t.pick().id, Some(id));
}

#[test]
fn spend_the_full_turn_payout_before_an_ordinary_install_but_keep_a_winning_score() {
    for win in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 5;
        let source = t.put("humanoid_resources", "new");
        let guard = t.add("ice_wall");
        t.add("hedge_fund");
        if win {
            t.game.corp.points = t.game.goal - 1;
            t.add("post_truth_dividend");
        }
        t.turn(3);
        if win {
            assert_eq!(t.game.winner, Some(Corp));
            assert!(!t.piece(source).rezzed);
        } else {
            assert!(t.game.corp.discard.iter().any(|p| p.uid == source));
            assert!(
                t.game
                    .servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .any(|p| p.uid == guard)
            );
            assert!(t.game.corp.credits >= 8);
        }
    }
}

#[test]
fn queued_click_losses_share_one_refund_and_cannot_exceed_the_turn() {
    let mut t = Office::standard();
    for _ in 0..2 {
        t.add("load_testing");
    }
    let loss = |t: &Office| {
        t.observe()
            .offers
            .iter()
            .find_map(|a| a.denied_runner_clicks)
            .unwrap()
    };
    assert_eq!(loss(&t), 1);
    t.rig("adjusted_chronotype");
    assert_eq!(loss(&t), 0);
    t.choose(|a| a.id == trace7_rules::id("load_testing").ok());
    t.settle();
    assert_eq!(loss(&t), 1);
    t.game.next_clicks = -3;
    assert_eq!(loss(&t), 0);
}

#[test]
fn batch_install_protects_rd_and_a_scoring_lane_with_one_click() {
    let mut t = Office::standard();
    t.game.corp.credits = 8;
    t.game.corp.clicks = 2;
    t.add("shipment_from_mirrormorph");
    let first = t.add("ice_wall");
    assert_ne!(
        t.pick().id,
        trace7_rules::id("shipment_from_mirrormorph").ok()
    );
    let second = t.add("enigma");
    t.add("shipment_from_mirrormorph");
    t.game.corp.credits = 4;
    assert_ne!(
        t.pick().id,
        trace7_rules::id("shipment_from_mirrormorph").ok()
    );
    t.game.corp.credits = 8;
    assert_eq!(
        t.step().id,
        trace7_rules::id("shipment_from_mirrormorph").ok()
    );
    t.settle();
    let mut sites = [t.site(first), t.site(second)];
    sites.sort();
    assert_eq!(sites, ["rd", "remote1"]);
    assert_eq!(t.game.corp.clicks, 1);
}

#[test]
fn spend_the_spare_click_before_a_score_closes_the_income_offer() {
    let exercise = |clicks, credits, wins, kind| {
        let mut t = Office::standard();
        let uid = t.put("project_beale", "new");
        t.game.piece_mut(uid).unwrap().advancement = 2;
        t.add("hedge_fund");
        t.game.corp.clicks = clicks;
        t.game.corp.credits = credits;
        let score = if wins { t.game.goal - 2 } else { 0 };
        t.game.corp.points = score;
        assert_eq!(t.pick().kind, kind);
        t.turn(clicks);
        assert_eq!(t.game.corp.points, score + 2);
        if kind == "play" {
            assert_eq!(t.game.corp.credits, credits + 4 - 1);
        }
    };
    exercise(2, 5, false, "play");
    exercise(2, 6, false, "advance");
    exercise(1, 5, false, "advance");
    exercise(2, 5, true, "advance");
}
#[test]
fn income_from_the_score_can_leave_the_transaction_affordable() {
    let mut t = Office::standard();
    let uid = t.put("offworld_office", "new");
    t.game.piece_mut(uid).unwrap().advancement = 3;
    t.add("hedge_fund");
    t.game.corp.clicks = 2;
    t.game.corp.credits = 5;
    assert_eq!(t.pick().kind, "advance");
    t.turn(2);
    assert_eq!(t.game.corp.points, 2);
    assert!(t.game.corp.credits >= 11);
}

#[test]
fn modal_advance_finances_the_finish_on_the_selected_copy() {
    let mut t = Office::standard();
    let bait = t.put("hostile_takeover", "new");
    let target = t.put("project_vitruvius", "new");
    let op = t.add("key_performance_indicators");
    let ice = t.add("palisade");
    t.game.corp.points = t.game.goal - 2;
    t.game.corp.clicks = 3;
    t.game.corp.credits = 1;
    assert_eq!(t.act().card, t.handle(op));
    assert_eq!(t.game.corp.credits, 2);
    assert_eq!(t.piece(bait).advancement, 0);
    assert_eq!(t.piece(target).advancement, 1);
    assert!(t.in_hq(ice));
    t.turn(2);
    assert!(t.scored(target));
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn modal_advance_splits_a_batch_across_distinct_targets() {
    for print in ["business_as_usual", "shipment_from_kaguya"] {
        let mut t = Office::standard();
        let other = t.put("offworld_office", "new");
        let target = t.put("offworld_office", "new");
        t.game.piece_mut(target).unwrap().advancement = 2;
        let op = t.add(print);
        t.game.corp.credits = 0;
        t.game.corp.clicks = 1;
        let v = t.observe();
        assert!(
            crate::Seat::new(&v, &t.memory, t.context())
                .fast_score()
                .is_none()
        );
        t.game.piece_mut(target).unwrap().advancement += 1;
        assert_eq!(t.act().card, t.handle(op));
        assert_eq!(t.piece(target).advancement, 4);
        assert_eq!(t.piece(other).advancement, 1);
        t.turn(0);
        assert!(t.scored(target));
    }
}

#[test]
fn modal_advance_does_not_also_collect_a_paid_advance_reward() {
    let mut t = Office::standard();
    let target = t.put("oaktown_renovation", "new");
    let p = t.game.piece_mut(target).unwrap();
    p.faceup = true;
    p.advancement = 3;
    let op = t.add("key_performance_indicators");
    t.game.corp.credits = 1;
    t.turn(1);
    assert!(t.scored(target));
    assert!(t.in_hq(op));
    assert_eq!(t.game.corp.credits, 2);
}

#[test]
fn modal_advance_can_open_a_grid_after_installing_the_agenda() {
    let mut t = Office::standard();
    let grid = t.put("sansan_city_grid", "new");
    let target = t.add("hostile_takeover");
    let op = t.add("key_performance_indicators");
    t.game.corp.points = t.game.goal - 1;
    t.game.corp.clicks = 2;
    t.game.corp.credits = 4;
    let v = t.observe();
    assert!(
        crate::Seat::new(&v, &t.memory, t.context())
            .fast_score()
            .is_none()
    );
    t.game.corp.credits = 5;
    assert_eq!(t.pick().card, t.handle(target));
    t.act();
    assert_eq!(t.site(target), t.site(grid));
    assert_eq!(t.act().card, t.handle(op));
    for _ in 0..3 {
        if t.game.winner.is_none() {
            t.act();
        }
    }
    assert!(t.piece(grid).rezzed);
    assert!(t.scored(target));
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn modal_income_is_worth_spending_now_if_it_funds_the_reply() {
    for spare in [false, true] {
        let mut t = Office::standard();
        let wall = t.put("palisade", "hq");
        t.live("palisade", "rd");
        let target = t.put("project_vitruvius", "new");
        t.game.piece_mut(target).unwrap().advancement = 2;
        t.add("project_beale");
        let op = t.add("key_performance_indicators");
        t.game.runner.points = t.game.goal - 2;
        let price = t.piece(wall).id.card().cost.unwrap();
        t.game.corp.credits = price + i16::from(spare);
        t.turn(1);
        assert!(t.scored(target));
        assert_eq!(t.in_hq(op), spare);
        assert!(t.game.corp.credits >= price);
    }
}

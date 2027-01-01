//! Fresh information depends on the observed destination and draw cursor.
//! An unrevealed ice install cannot consume an agenda just seen in HQ.
use super::*;
use trace7_rules::{Side::Corp, observation::HqChange};

fn position(rig: &[&str]) -> Pilot {
    let mut p = access_position(json!({
        "corp":{"hand":["project_vitruvius"],"deck":["ice_wall","hedge_fund","project_vitruvius"]},"rig":rig
    }));
    p.opponent =
        serde_json::from_value(json!({"project_vitruvius":2,"hedge_fund":9,"ice_wall":1})).unwrap();
    p
}

fn read(p: &mut Pilot) -> Observation {
    let v = p.observe();
    p.memory = p.memory.observed(&v);
    p.memory.runs.observe(&v, p.level);
    v
}

fn quote(p: &Pilot, site: &str, source: Option<PrintId>) -> i64 {
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    s.route_cents(
        site,
        source,
        0,
        1,
        source.and_then(routes::source_run),
        Launch::Now,
    )
}

fn breach(p: &mut Pilot) {
    let v = read(p);
    let run = v
        .offers
        .iter()
        .find(|o| o.kind == "run" && o.server.as_deref() == Some("rd"))
        .unwrap();
    p.memory.runs.remember(&v, p.level, run);
    p.apply(Action::Run("rd".into()));
    settle(p);
    read(p);
}

#[test]
fn fund_the_second_known_access_before_repeating_the_run() {
    let mut p = access_position(json!({
        "runner":{"credits":2,"scored":["offworld_office","offworld_office"]},
        "corp":{"deck":["viper","reboot_napd_contract","hedge_fund"]},
        "rig":["r_d_interface"]
    }));
    p.opponent =
        serde_json::from_value(json!({"reboot_napd_contract":1,"hedge_fund":9,"viper":1})).unwrap();
    breach(&mut p);
    assert_eq!(
        p.memory.known_rd(),
        [id("viper").ok(), id("reboot_napd_contract").ok()]
    );
    assert_eq!(p.game.runner.credits, 2);
    let mut v = p.observe();
    let rd_points = |v: &Observation, cash| {
        let seat = Seat::new(v, &p.memory, p.context());
        seat.known_rd_points(seat.server("rd"), Access::None, None, cash, 1, 0)
    };
    assert_eq!(rd_points(&v, 2), None);
    assert_eq!(rd_points(&v, 3), Some(2));
    v.rig.clear();
    assert_eq!(rd_points(&v, 3), None, "the second card is out of reach");
    let clicks = p.game.runner.clicks;
    p.game.runner.clicks = 1;
    assert!(
        quote(&p, "rd", None) <= 0,
        "a last click cannot fund the known steal"
    );
    p.game.runner.clicks = clicks;
    assert_eq!(p.step().kind, "credit");
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

// centralFreshness:24
#[test]
fn either_a_draw_or_a_shuffle_reopens_rd_on_the_same_turn() {
    for shuffle in [false, true] {
        let mut p = position(&[]);
        breach(&mut p);
        assert!(
            quote(&p, "rd", None) < 0,
            "before={} fresh={:?} prefix={:?}",
            quote(&p, "rd", None),
            p.memory.runs.fresh_rd(),
            p.memory.known_rd()
        );
        if shuffle {
            p.game.shuffle(Corp);
        } else {
            p.game.draw(Corp, 1).unwrap();
        }
        read(&mut p);
        assert!(quote(&p, "rd", None) > 0);
    }
}

// centralFreshness:37
#[test]
fn a_mandatory_draw_moves_one_known_print_into_hq_and_leaves_the_other_on_top() {
    let mut p = position(&["r_d_interface"]);
    breach(&mut p);
    p.game.turn += 1;
    p.game.this_turn.successful.clear();
    p.game.draw(Corp, 1).unwrap();
    read(&mut p);
    assert_eq!(p.memory.known_hand(), [id("ice_wall").unwrap()]);
    assert_eq!(p.memory.known_rd(), [id("hedge_fund").ok()]);
    let before = ["hq", "rd"].map(|site| quote(&p, site, None));
    p.memory.knowledge.remember_public(&[], &[]);
    for (site, known) in ["hq", "rd"].into_iter().zip(before) {
        assert!(quote(&p, site, None) > known, "{site}");
    }
}

#[test]
fn passing_before_the_mandatory_draw_preserves_the_same_known_miss() {
    let mut p = position(&["r_d_interface"]);
    breach(&mut p);
    p.game.runner.clicks = 0;
    p.apply(Action::EndTurn);
    for _ in 0..3 {
        p.pass();
    }
    assert_eq!((p.game.phase, p.game.side), (Phase::Start, Runner));
    let direct = p.memory.clone();
    read(&mut p);
    assert_eq!(
        p.memory.known_rd(),
        [id("ice_wall").ok(), id("hedge_fund").ok()]
    );
    p.pass();
    p.pass();
    assert_eq!((p.game.phase, p.game.side), (Phase::Response, Runner));
    let after = read(&mut p);
    let direct = direct.observed(&after);
    assert_eq!(p.memory.known_hand(), [id("ice_wall").unwrap()]);
    assert_eq!(p.memory.known_hand(), direct.known_hand());
    assert_eq!(p.memory.known_rd(), [id("hedge_fund").ok()]);
    assert_eq!(p.memory.known_rd(), direct.known_rd());
}

#[test]
fn unknown_rd_movements_and_turn_gaps_expire_previous_accesses() {
    let mut p = position(&["r_d_interface"]);
    breach(&mut p);
    let before = || {
        let mut v = p.observe();
        v.turn += 1;
        v.active = Corp;
        v.window = Some("start-window");
        v
    };
    let mut shuffled = before();
    shuffled.corp_shuffles += 1;
    let mut moved = before();
    moved.corp.deck -= 1;
    let mut gap = before();
    gap.turn += 1;
    let mut drawn = before();
    drawn.turn += 1;
    drawn.corp.deck -= 1;
    drawn.corp_draws += 1;
    drawn.corp.hand_size += 1;
    let mut clipped = before();
    clipped.hq_changes.count += 32;
    for view in [shuffled, moved, gap, drawn, clipped] {
        let observed = p.memory.observed(&view);
        assert!(observed.known_rd().is_empty());
        assert!(observed.known_hand().is_empty());
    }
}

// centralFreshness:54
#[test]
fn a_facedown_ice_install_preserves_the_revealed_agenda_until_it_leaves_hq() {
    let mut p = position(&[]);
    p.game.draw(Corp, 1).unwrap();
    let mut v = p.observe();
    let agenda = id("project_vitruvius").unwrap();
    let ice = id("ice_wall").unwrap();
    for event in [HqChange::Seen(agenda), HqChange::Seen(ice)] {
        v.hq_changes.recent.push((v.corp_draws, event));
        v.hq_changes.count += 1;
    }
    let mut m = p.memory.observed(&v);
    assert_eq!(m.known_hand().len(), 2);
    v.corp.hand_size -= 1;
    v.hq_changes
        .recent
        .push((v.corp_draws, HqChange::HiddenIce));
    v.hq_changes.count += 1;
    m = m.observed(&v);
    assert_eq!(m.known_hand(), [agenda]);
    for need in [2, 3] {
        v.runner.points = v.runner.goal - need;
        let seat = Seat::new(&v, &m, p.context());
        assert_eq!(seat.visible_win(seat.server("hq")), need == 2);
    }
    v.corp.hand_size -= 1;
    v.hq_changes.recent.push((v.corp_draws, HqChange::Unknown));
    v.hq_changes.count += 1;
    assert!(m.observed(&v).known_hand().is_empty());
}

// centralFreshness:69
#[test]
fn a_known_miss_in_a_double_access_still_leaves_one_fresh_card() {
    for site in ["hq", "rd"] {
        let mut values = Vec::new();
        for rig in [&[][..], &["r_d_interface", "hq_interface"][..]] {
            let mut p = position(rig);
            let op = p.game.corp.deck.remove(1);
            p.game.corp.hand.push(op);
            read(&mut p);
            values.push(quote(&p, site, None));
            if !rig.is_empty() {
                p.memory
                    .knowledge
                    .remember_public(&["hedge_fund"], &["hedge_fund"]);
                values.push(quote(&p, site, None));
            }
        }
        assert!(values[2] >= values[0] - 1, "{site} {values:?}");
        assert!(values[2] < values[1], "{site} {values:?}");
    }
}

// centralFreshness:89
#[test]
fn the_last_click_favors_a_fresh_top_over_hq_but_never_a_bottom_access() {
    let mut p = position(&[]);
    for _ in 0..4 {
        let mut card = p.game.runner.deck.remove(0);
        card.id = id("corroder").unwrap();
        p.game.runner.hand.push(card);
    }
    let mut preference = |clicks, via| {
        p.game.runner.clicks = clicks;
        read(&mut p);
        quote(&p, "rd", via) - quote(&p, "hq", None)
    };
    assert!(preference(1, None) > preference(4, None));
    let bottom = id("showing_off").ok();
    assert_eq!(preference(1, bottom), preference(4, bottom));
}

// A known code gate can be priced precisely. A second paid activation
// must recompute the odds against unknown ice after paying for that run.
#[test]
fn a_central_payout_compares_the_decoder_route_and_the_unguarded_server_with_blind_ice() {
    let mut p = access_position(json!({
        "clicks":4,
        "corp":{"credits":15,"hand":vec!["hedge_fund";4],"deck":vec!["hedge_fund";17],
          "scored":["orbital_superiority"],"discard":["regolith_mining_license","nico_campaign","hedge_fund","government_subsidy","predictive_planogram"]},
        "runner":{"credits":8,"hand":["smartware_distributor","conduit","verbal_plasticity","carmen","tread_lightly"],"deck":vec!["sure_gamble";16],
          "scored":["offworld_office","orbital_superiority"],"discard":["wildcat_strike","creative_commission","leech","telework_contract","jailbreak","sure_gamble","jailbreak","jailbreak","sure_gamble"]},
        "rig":["unity",{"id":"red_team","counters":{"credit":6}}],
        "servers":[{"id":"hq","ice":[{"id":"tithe","rezzed":false}]},
          {"id":"rd","ice":[{"id":"funhouse","rezzed":true}]},
          {"id":"remote1","ice":[{"id":"funhouse","rezzed":true},{"id":"palisade","rezzed":true}],
          "root":[{"id":"nico_campaign","rezzed":false},{"id":"amaze_amusements","rezzed":false}]},
          {"id":"remote3","root":[{"id":"regolith_mining_license","counters":{"credit":3},"rezzed":true}]}]
    }));
    p.own = registered("boosted-runner");
    p.opponent = registered("boosted-corp");
    p.game.turn = 10;
    p.game.goal = 7;
    for c in &mut p.game.corp.discard {
        c.faceup = true;
    }
    for expected in ["rd", "archives"] {
        let v = p.observe();
        let i = v
            .offers
            .iter()
            .position(|a| a.kind == "ability" && a.id == id("red_team").ok())
            .unwrap();
        p.memory = crate::memory_after(&v, &p.memory, p.context(), i).unwrap();
        p.apply(p.game.actions()[i].clone());
        let v = p.observe();
        let m = p.memory.observed(&v);
        let s = Seat::new(&v, &m, p.context());
        assert_eq!(
            p.pick().mode.as_deref(),
            Some(expected),
            "{:?}",
            v.offers
                .iter()
                .map(|a| (a.mode.as_deref(), s.menu_score(a)))
                .collect::<Vec<_>>()
        );
        if expected == "rd" {
            p.step();
            settle(&mut p);
            p.until_action();
            p.choose(|a| a.kind == "remove-tag");
            p.until_action();
            assert_eq!(
                (
                    p.game.runner.credits,
                    p.game.runner.clicks,
                    p.game.runner.tags
                ),
                (5, 2, 0)
            );
        }
    }
}

#[test]
fn wide_finish_overrides_immediate_tag_cleanup() {
    for (event, pile) in [("jailbreak", "rd"), ("legwork", "hq")] {
        let mut p = access_position(json!({
            "runner":{"hand":[event],"credits":4,"tags":1},
            "corp":{"deck":["ice_wall","offworld_office"],"hand":["ice_wall","offworld_office"]},
            "clicks":1
        }));
        p.game.runner.points = p.game.goal - 2;
        p.opponent = serde_json::from_value(
            json!({"ice_wall":2,"offworld_office":2,"hedge_fund":9,"scorched_earth":2}),
        )
        .unwrap();
        p.memory = p.memory.observed(&p.observe());
        if pile == "rd" {
            p.memory
                .knowledge
                .remember_public(&["ice_wall", "offworld_office"], &[])
        } else {
            p.memory
                .knowledge
                .remember_public(&[], &["offworld_office"])
        }
        assert_eq!(p.step().id, Some(id(event).unwrap()));
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn a_wide_finish_needs_to_reach_and_pay_for_the_known_prize() {
    // One unknown HQ card beyond our samples can be the winning copy.
    let mut p = access_position(json!({
        "runner":{"hand":["legwork"], "tags":1, "credits":4},
        "corp":{"hand":["ice_wall","ice_wall","hedge_fund","offworld_office"]},
        "clicks":1
    }));
    p.game.runner.points = p.game.goal - 2;
    p.opponent = serde_json::from_value(
        json!({"ice_wall":2,"offworld_office":2,"hedge_fund":9,"scorched_earth":2}),
    )
    .unwrap();
    let v = read(&mut p);
    p.memory
        .knowledge
        .remember_public(&[], &["offworld_office"]);
    assert!(
        Seat::new(&v, &p.memory, p.context())
            .central_finish()
            .is_none()
    );

    // The run and the steal draw from the same credit pool.
    let mut p = access_position(json!({
        "runner":{"hand":["the_makers_eye"], "tags":1, "credits":4},
        "corp":{"deck":["ice_wall","reboot_napd_contract"]},
        "clicks":1
    }));
    p.game.runner.points = p.game.goal - 2;
    p.opponent = serde_json::from_value(
        json!({"ice_wall":2,"reboot_napd_contract":2,"hedge_fund":9,"scorched_earth":2}),
    )
    .unwrap();
    let mut v = read(&mut p);
    p.memory
        .knowledge
        .remember_public(&["ice_wall", "reboot_napd_contract"], &[]);
    assert!(
        Seat::new(&v, &p.memory, p.context())
            .central_finish()
            .is_none()
    );
    v.runner.credits += 1;
    assert!(
        Seat::new(&v, &p.memory, p.context())
            .central_finish()
            .is_some()
    );
}

#[test]
fn fund_the_wide_finish_with_one_spare_click() {
    let mut p = access_position(json!({
        "runner":{"hand":["the_makers_eye"], "tags":1, "credits":4},
        "corp":{"deck":["ice_wall","ice_wall","reboot_napd_contract"]},
        "clicks":2
    }));
    p.game.runner.points = p.game.goal - 2;
    p.opponent = serde_json::from_value(
        json!({"ice_wall":2,"reboot_napd_contract":2,"hedge_fund":9,"scorched_earth":2}),
    )
    .unwrap();
    read(&mut p);
    p.memory
        .knowledge
        .remember_public(&["ice_wall", "ice_wall", "reboot_napd_contract"], &[]);
    assert_eq!(p.step().kind, "credit");
    p.until_action();
    assert_eq!(p.step().id, id("the_makers_eye").ok());
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn spend_a_hosted_access_fee_and_keep_the_bank_for_the_known_steal() {
    for stored in [1, 2] {
        let mut p = access_position(json!({
            "runner":{"credits":3, "tags":1, "hand":["unity"]},
            "corp":{"deck":["ice_wall","reboot_napd_contract"]},
            "rig":["mu_safecracker", {"id":"penumbral_toolkit","counters":{"credit":stored}}],
            "clicks":1
        }));
        p.game.runner.points = p.game.goal - 2;
        p.opponent = serde_json::from_value(
            json!({"ice_wall":2,"reboot_napd_contract":2,"hedge_fund":9,"scorched_earth":2}),
        )
        .unwrap();
        let v = read(&mut p);
        p.memory
            .knowledge
            .remember_public(&["ice_wall", "reboot_napd_contract"], &[]);
        let finish = Seat::new(&v, &p.memory, p.context()).central_finish();
        assert_eq!(finish.is_some(), stored == 2);
        if stored == 2 {
            assert_eq!(p.step().server.as_deref(), Some("rd"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}

#[test]
fn price_and_buy_the_added_rd_card_using_only_remembered_positions() {
    let mut ranks = Vec::new();
    for (second, known, paid) in [
        ("hedge_fund", true, 0),
        ("hedge_fund", false, 2),
        ("offworld_office", true, 2),
        ("regolith_mining_license", true, 2),
    ] {
        let mut p = access_position(json!({
            "runner":{"credits":5},
            "corp":{"deck":["ice_wall",second]},
            "rig":["mu_safecracker", {"id":"penumbral_toolkit","counters":{"credit":4}}]
        }));
        p.opponent = serde_json::from_value(json!({
            "offworld_office":2,"hedge_fund":9,"ice_wall":1,"regolith_mining_license":1
        }))
        .unwrap();
        let v = read(&mut p);
        let cards = ["ice_wall", second];
        p.memory
            .knowledge
            .remember_public(&cards[..if known { 2 } else { 1 }], &[]);
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(
            seat.paid_access_bonus(seat.server("rd"), 1, None, 5, 0)
                .is_some(),
            paid > 0,
            "{second}"
        );
        ranks.push(quote(&p, "rd", None));
        let battery = p.game.rig[1].uid;
        breach(&mut p);
        if second != "regolith_mining_license" {
            assert_eq!(p.game.piece(battery).unwrap().credits, 4 - paid, "{second}");
        }
    }
    assert!(ranks[2] > ranks[1] && ranks[1] > ranks[0], "{ranks:?}");
}

#[test]
fn expiring_removal_empties_hq_instead_of_leaving_unpriced_ice() {
    for wide in [true, false] {
        let mut p = access_position(json!({
            "runner":{"credits":12,"hand":["demolition_run"]},
            "corp":{"hand":["ice_wall","viper","hedge_fund"]},
            "rig": if wide { vec!["hq_interface","hq_interface"] } else {vec![]}
        }));
        let via = id("demolition_run").ok();
        let found = quote(&p, "hq", via) - quote(&p, "hq", None);
        if wide {
            assert!(found > 350, "{found}");
            assert_eq!(p.step().id, via);
            settle(&mut p);
            assert!(p.game.corp.hand.is_empty());
        } else {
            assert!(found < 250, "{found}");
        }
    }
}

#[test]
fn an_event_payment_can_restore_the_width_needed_for_a_known_second_prize() {
    for sponsored in [false, true] {
        let mut p = access_position(json!({
            "runner":{"credits":1,"hand":["overclock"]},
            "corp":{"deck":["viper","reboot_napd_contract"]},
            "rig":[{"id":"the_twinning","counters":{"power":1}},
                {"id":"mystic_maemi","counters":{"credit":i16::from(sponsored)}}]
        }));
        p.opponent =
            serde_json::from_value(json!({"reboot_napd_contract":1,"hedge_fund":8,"viper":1}))
                .unwrap();
        p.game.runner.points = p.game.goal - 2;
        breach(&mut p);
        assert_eq!(
            p.memory.known_rd(),
            [id("viper").ok(), id("reboot_napd_contract").ok()]
        );
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.stored_access(true), 0);
        let event = v
            .offers
            .iter()
            .find(|a| a.id == id("overclock").ok())
            .unwrap();
        let mut visit = None;
        let price = s.quote_offer(event, "rd", 0, Launch::Now, Some(&mut visit));
        if !sponsored {
            assert!(price <= 0);
            continue;
        }
        let arrival = visit.expect("a sponsored event reaches the known second prize");
        assert_eq!(s.access_width(true, arrival.access.unwrap(), event.id), 2);
        assert_eq!(p.step().id, id("overclock").ok());
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn a_break_paid_by_the_rig_widens_only_the_first_breach() {
    let mut p = access_position(json!({
        "runner":{"credits":2},
        "corp":{"deck":["viper","offworld_office","offworld_office"]},
        "rig":["corroder","the_twinning",{"id":"cezve","counters":{"credit":2}}],
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    p.opponent =
        serde_json::from_value(json!({"offworld_office":2,"hedge_fund":8,"viper":1,"ice_wall":1}))
            .unwrap();
    for count in [2, 1] {
        let v = read(&mut p);
        let s = Seat::new(&v, &p.memory, p.context());
        let event = v
            .offers
            .iter()
            .find(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
            .unwrap();
        let mut visit = None;
        let price = s.quote_offer(event, "rd", 0, Launch::Now, Some(&mut visit));
        if count == 1 {
            assert!(price <= 0, "the second run only reaches a known miss");
            assert_eq!(s.charge_on_spend(true), 0);
            continue;
        }
        let arrival = visit.expect("first installed spend widens this breach");
        assert_eq!(s.access_width(true, arrival.access.unwrap(), None), count);
        breach(&mut p);
        assert_eq!(p.game.runner.scored.len(), 1);
    }
}

#[test]
fn a_companion_recharges_before_a_deferred_purchase_but_not_before_a_second_attack() {
    let p = access_position(json!({
        "runner":{"credits":5,"hand":["overclock","overclock"]},
        "rig":[{"id":"mystic_maemi","counters":{"credit":1}}]
    }));
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let event = id("overclock").ok();
    let setup = Default::default();
    assert_eq!(s.competing_event(event, setup, 1, 1), 1);
    assert_eq!(s.competing_event(event, setup, 0, 1), 0);
}

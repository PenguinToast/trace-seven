use super::*;
fn spire(t: &mut Office, n: i16) -> Uid {
    let mut p = t.copy("the_basalt_spire");
    let uid = p.uid;
    p.agenda = n;
    p.faceup = true;
    p.score_value = Some(p.id.card().points.unwrap());
    t.game.corp.points += p.score_value.unwrap();
    t.game.corp.scored.push(p);
    uid
}
fn discarded(t: &mut Office, print: &str) -> Uid {
    let mut p = t.copy(print);
    let uid = p.uid;
    p.faceup = true;
    t.game.corp.discard.push(p);
    uid
}
fn risk(t: &Office, grip: i64, credits: i64, threat: i64) -> bool {
    let v = t.observe();
    let mut m = Memory::default();
    m.knowledge.observe(&v, t.level, true);
    Seat::new(&v, &m, t.context()).response_risk(grip, credits, threat)
}

#[test]
fn automatic_archives_success_can_expose_a_last_click_install_or_income_event_to_damage() {
    let mut t = runner(None);
    t.game.corp.points = 4;
    archives(&mut t);
    let income = t.add("creative_commission");
    add(&mut t, "pinhole_threading", 2);
    t.game.runner.clicks = 1;
    t.game.runner.credits = 3;
    t.opponent = pool(&[("measured_response", 1)]);
    assert_eq!(action(&t).kind, "draw");
    t.opponent = safe();
    assert_eq!(action(&t).card, t.handle(income));
    t.add("dr_nuka_vrolyck");
    t.opponent = pool(&[("measured_response", 1)]);
    assert_ne!(action(&t).kind, "play");
    t.game.runner.credits = 4;
    assert_eq!(action(&t).card, t.handle(income));
}
#[test]
fn two_credit_clicks_cover_prevention_when_the_stack_cannot_refill_the_grip() {
    let mut t = runner(None);
    t.game.runner.points = 4;
    archives(&mut t);
    t.add("daily_casts");
    t.game.runner.deck.truncate(1);
    t.game.runner.clicks = 2;
    t.game.runner.credits = 6;
    t.opponent = pool(&[("measured_response", 1)]);
    assert_eq!(action(&t).kind, "credit");
}
#[test]
fn last_click_steal_risk_gives_way_to_immediate_match_points() {
    let mut t = runner(None);
    let uid = t.put("sacrifice_zone_expansion", "new");
    t.game.piece_mut(uid).unwrap().advancement = 2;
    add(&mut t, "pinhole_threading", 3);
    t.game.runner.credits = 2;
    t.game.runner.clicks = 1;
    t.game.runner.points = 2;
    let site = Some(t.site(uid));
    t.opponent = pool(&[("measured_response", 1), ("sacrifice_zone_expansion", 1)]);
    let v = t.observe();
    let target = v
        .servers
        .iter()
        .find(|s| Some(&s.id) == site.as_ref())
        .unwrap();
    assert_eq!(target.root[0].id, id("sacrifice_zone_expansion").ok());
    assert_ne!(action(&t).server, site);
    // Expiring credits cannot pay to prevent a hit next turn.
    t.game.bad_pub = 1;
    t.game.runner.credits = 7;
    assert_ne!(action(&t).server, site);
    t.game.runner.credits = 8;
    assert_eq!(action(&t).server, site);
    t.game.bad_pub = 0;
    t.game.runner.credits = 2;
    t.opponent = pool(&[("sacrifice_zone_expansion", 1)]);
    assert_eq!(action(&t).server, site);
    t.game.corp.points = 5;
    t.opponent = pool(&[("measured_response", 1), ("sacrifice_zone_expansion", 1)]);
    assert_eq!(action(&t).server, site);
    t.game.corp.points = 0;
    t.game.runner.points = 5;
    assert_eq!(action(&t).server, site);
}
#[test]
fn a_charged_spire_can_recover_one_affordable_hit_even_from_archives() {
    let mut t = runner(None);
    let uid = spire(&mut t, 2);
    t.opponent = pool(&[("measured_response", 1)]);
    t.game.corp.credits = 9;
    assert!(risk(&t, 3, 8, 4));
    assert!(!risk(&t, 4, 8, 4));
    assert!(!risk(&t, 3, 16, 4));
    t.game.corp.credits = 8;
    assert!(!risk(&t, 3, 8, 4));
    discarded(&mut t, "measured_response");
    assert!(risk(&t, 3, 7, 4));
    t.game
        .corp
        .scored
        .iter_mut()
        .find(|p| p.uid == uid)
        .unwrap()
        .agenda = 0;
    assert!(!risk(&t, 3, 7, 4));
}
#[test]
fn the_last_click_can_cover_two_possible_hits_and_one_recovery() {
    let mut t = runner(None);
    t.add("hedge_fund");
    spire(&mut t, 1);
    t.game.runner.points = 4;
    archives(&mut t);
    add(&mut t, "pinhole_threading", 3);
    t.game.runner.credits = 18;
    t.game.runner.clicks = 1;
    let bank = t.rig("debbie_downtown_moreira");
    // Installation at threat 4 loads two credits for its own run.
    t.game
        .rig
        .iter_mut()
        .find(|p| p.uid == bank)
        .unwrap()
        .credits = 2;
    t.opponent = pool(&[("measured_response", 2)]);
    assert_eq!(action(&t).kind, "draw");
    t.opponent = pool(&[("measured_response", 1)]);
    assert_ne!(action(&t).kind, "draw");
}
#[test]
fn the_fourth_card_stays_in_grip_when_a_last_click_breach_can_enable_damage() {
    for copies in [0, 1] {
        let mut t = runner(Some("sebastiao_souza_pessoa_activist_organizer"));
        let eru = t.rig("eru_ayase_pessoa");
        let connection = t.add("manuel_lattes_de_moura");
        add(&mut t, "pinhole_threading", 3);
        t.game.runner.points = 3;
        archives(&mut t);
        t.game.runner.credits = 1;
        t.game.runner.clicks = 1;
        t.opponent = pool(&[
            ("measured_response", copies),
            ("sacrifice_zone_expansion", 1),
        ]);
        use_mode(&mut t, eru, None);
        assert_eq!(
            t.game.runner.hand.iter().any(|p| p.uid == connection),
            copies > 0
        );
        assert_eq!(t.game.rig.iter().any(|p| p.uid == connection), copies == 0);
    }
}
#[test]
fn khusyuk_must_leave_time_to_clear_a_lethal_pass_tag() {
    let mut t = runner(None);
    t.live("virtual_service_agent", "rd");
    for _ in 0..3 {
        t.rig("dzmz_optimizer");
    }
    let event = t.add("khusyuk");
    add(&mut t, "pinhole_threading", 2);
    t.game.runner.credits = 8;
    t.game.runner.clicks = 1;
    t.opponent = pool(&[("virtual_service_agent", 1), ("end_of_the_line", 2)]);
    assert_ne!(action(&t).card, t.handle(event));
    t.opponent = pool(&[("virtual_service_agent", 1)]);
    assert_eq!(action(&t).card, t.handle(event));
    t.game.runner.clicks = 2;
    t.opponent = pool(&[("virtual_service_agent", 1), ("end_of_the_line", 2)]);
    assert_eq!(action(&t).card, t.handle(event));
}
#[test]
fn public_trail_requires_a_live_affordable_damage_operation() {
    let mut t = runner(None);
    t.add("hedge_fund");
    t.game.corp.credits = 5;
    assert!(!risk(&t, 3, 7, 0));
    t.game.corp.credits = 6;
    assert!(risk(&t, 3, 7, 0));
    assert!(!risk(&t, 4, 7, 0));
    assert!(!risk(&t, 3, 8, 0));
    t.opponent = pool(&[("public_trail", 2)]);
    assert!(!risk(&t, 3, 7, 0));
    t.opponent = pool(&[("end_of_the_line", 2)]);
    assert!(!risk(&t, 3, 7, 0));
    t.opponent = kill();
    discarded(&mut t, "end_of_the_line");
    assert!(!risk(&t, 3, 7, 0));
}
#[test]
fn pay_for_a_tag_escape_only_while_the_corp_can_follow_up() {
    for left in [0, 2] {
        let mut t = Office::standard();
        t.game.runner.credits = 8;
        t.game.runner.clicks = 0;
        t.game.corp.credits = 3 + id("public_trail").unwrap().card().cost.unwrap();
        t.game.corp.clicks = left + 1;
        t.game.last_runner.successful.ensure_total(1);
        t.add("end_of_the_line");
        add(&mut t, "sure_gamble", 3);
        let trail = t.add("public_trail");
        let handle = t.handle(trail);
        t.choose(|a| a.kind == "play" && a.card == handle);
        assert_eq!(t.game.side, Runner);
        t.opponent = kill();
        respond(&mut t);
        assert_eq!(t.game.runner.tags, u16::from(left == 0));
        assert_eq!(t.game.runner.credits, if left == 0 { 8 } else { 0 });
    }
}

#[test]
fn precision_design_recovers_the_missing_ice_and_retains_a_scoring_operation() {
    let mut t = Office::standard();
    t.identity("haas_bioroid_precision_design");
    t.own = pool(&[
        ("flood_the_market", 3),
        ("spin_doctor", 3),
        ("palisade", 3),
        ("send_a_message", 3),
        ("hedge_fund", 3),
    ]);
    let agenda = t.put("project_ingatan", "new");
    t.game.piece_mut(agenda).unwrap().advancement = 3;
    let ice = discarded(&mut t, "palisade");
    let tool = discarded(&mut t, "flood_the_market");
    t.game.corp.clicks = 0;
    t.apply(Action::Score(agenda));
    for _ in 0..12 {
        if t.in_hq(ice) {
            break;
        }
        if t.game.side == Corp {
            respond(&mut t);
        } else {
            t.pass();
        }
    }
    assert!(t.in_hq(ice));
    let index = t
        .game
        .corp
        .discard
        .iter()
        .position(|p| p.uid == tool)
        .unwrap();
    let mut card = t.game.corp.discard.remove(index);
    card.faceup = false;
    t.game.corp.hand.push(card);
    let limit = t.observe().corp.limit as usize;
    add(&mut t, "hedge_fund", limit - 1);
    for _ in 0..24 {
        if t.game.corp.hand.len() <= limit {
            break;
        }
        if t.game.phase == Phase::Action {
            t.apply(Action::EndTurn);
        } else if t.game.actions().contains(&Action::Continue) {
            t.pass();
        } else {
            respond(&mut t);
        }
    }
    assert!(t.in_hq(tool));
    assert_eq!(t.game.corp.hand.len(), limit);
}

#[test]
fn a_tag_can_remove_a_repeatable_route_to_an_agenda_in_rd() {
    let mut t = Office::standard();
    t.rig("telework_contract");
    let eru = t.rig("eru_ayase_pessoa");
    t.top("send_a_message");
    t.game.runner.tags = 1;
    t.game.corp.credits = 4;
    t.game.corp.clicks = 1;
    t.own = pool(&[("send_a_message", 1), ("hedge_fund", 8)]);
    t.opponent = pool(&[("telework_contract", 1), ("eru_ayase_pessoa", 1)]);
    let pick = action(&t);
    assert_eq!(pick.kind, "trash-resource");
    assert_eq!(pick.card, t.handle(eru));
    t.own = pool(&[("hedge_fund", 9)]);
    assert_ne!(action(&t).card, t.handle(eru));
}

#[test]
fn a_winning_trace_needs_a_legal_removal_target() {
    for (tool, eligible) in [("corroder", false), ("simulchip", true)] {
        let mut t = Office::standard();
        t.game.corp.credits = 1;
        t.game.corp.clicks = 1;
        t.game.runner.credits = 6;
        t.game.last_runner.successful.ensure_total(1);
        t.rig(tool);
        t.add("scapenet");
        let v = t.observe();
        let index = v
            .offers
            .iter()
            .position(|a| a.id == id("scapenet").ok())
            .unwrap();
        assert_eq!(v.offers[index].play_warning, !eligible);
        assert_eq!(t.step().id == id("scapenet").ok(), eligible);
    }
}

#[test]
fn score_recovery_uses_the_completed_remotes_to_finance_the_next_score() {
    for cash in [1, 8] {
        let mut t = Office::standard();
        t.identity("haas_bioroid_precision_design");
        for _ in 0..3 {
            let guard = t.live("palisade", "new");
            t.put("nico_campaign", &t.site(guard));
        }
        let target = t.put("project_ingatan", "new");
        t.game.piece_mut(target).unwrap().advancement = 3;
        let income = discarded(&mut t, "fully_operational");
        let flood = discarded(&mut t, "flood_the_market");
        discarded(&mut t, "whitespace");
        t.game.corp.clicks = 0;
        t.game.corp.credits = cash;
        t.apply(Action::Score(target));
        let want = if cash == 1 { income } else { flood };
        for _ in 0..12 {
            if t.in_hq(want) {
                break;
            }
            if t.game.side == Corp {
                respond(&mut t);
            } else {
                t.pass();
            }
        }
        assert!(t.in_hq(want));
    }
}

//! tests/ai/contest.test.ts, defending contested scoring windows.
use super::office::{Office, pool};
use crate::{ARCHITECT, Memory, Seat};
use trace7_rules::{Uid, id};

const OFFICE: &str = "offworld_office";

#[test]
fn a_cash_rich_runner_needs_grip_for_the_route_and_only_nonwinning_retaliation() {
    let mut t = Office::listed(&[("sure_gamble", 9)]);
    let ice = t.live("karuna", "new");
    let target = t.site(ice);
    let agenda = id("fujii_asset_retrieval").unwrap();
    t.put("fujii_asset_retrieval", &target);
    let mut v = t.observe();
    v.runner.credits = 25;
    v.runner.goal = 7;
    let check = |v: &crate::Observation| {
        let s = Seat::new(v, &t.memory, t.context());
        let room = s.server(&target);
        let quote = s.guard(room, 10);
        assert_eq!(quote.mandatory_damage(), 4, "{quote:?}");
        s.can_contest(room, agenda, quote)
    };
    v.runner.hand_size = 3;
    v.runner.points = 2;
    v.runner.deck = 2;
    assert!(!check(&v));
    v.runner.deck = 3;
    assert!(check(&v));
    v.runner.points = 4;
    v.runner.deck = 1;
    assert!(check(&v));
    v.runner.deck = 0;
    assert!(!check(&v));

    // Grip absorbs the hits, but cannot replace the fourth credit
    // needed for a different prize after three income clicks.
    v.runner.hand_size = 4;
    for credits in [0, 1] {
        v.runner.credits = credits;
        let s = Seat::new(&v, &t.memory, t.context());
        let room = s.server(&target);
        assert_eq!(
            s.can_contest(room, id("napd_contract").unwrap(), s.guard(room, 10)),
            credits == 1
        );
    }
}

#[test]
fn spending_a_one_shot_net_shield_on_the_way_in_leaves_the_stolen_hit_live() {
    let mut t = Office::listed(&[("guru_davinder", 1)]);
    t.rig("guru_davinder");
    let ice = t.live("karuna", "new");
    let room = t.site(ice);
    t.put("fujii_asset_retrieval", &room);
    let mut v = t.observe();
    v.runner.credits = 0;
    v.runner.deck = 0;
    // Neither another draw nor four credits to retain the shield
    // fits this turn. Only the first of three net hits is prevented.
    for n in [3, 4] {
        v.runner.hand_size = n;
        let s = Seat::new(&v, &t.memory, t.context());
        let target = s.server(&room);
        let g = s.guard(target, 10);
        assert_eq!(g.mandatory_damage(), 2, "{g:?}");
        assert_eq!(
            s.can_contest(target, id("fujii_asset_retrieval").unwrap(), g),
            n == 4
        );
    }
}

#[test]
fn the_encounter_fee_counts_toward_a_protected_score_even_with_a_live_decoder() {
    let mut t = Office::listed(&[("lobisomem", 1), ("conduit", 2), ("sure_gamble", 8)]);
    t.game.turn = 5;
    t.game.corp.clicks = 2;
    t.game.corp.credits = 10;
    t.game.runner.credits = 0;
    let wall = t.put("tollbooth", "new");
    let site = t.site(wall);
    t.rig("lobisomem");
    let prize = t.add("astroscript_pilot_program");
    t.add("red_herrings");
    let v = t.observe();
    let seat = Seat::new(&v, &t.memory, t.context());
    let guard = seat.guard(seat.server(&site), seat.credits);
    assert_eq!((guard.toll, guard.tax), (6, 6.));
    assert_eq!(t.pick().card, t.handle(prize));
    t.game.corp.credits = 7;
    assert_ne!(t.pick().card, t.handle(prize));
}

#[test]
fn a_breaker_account_cannot_fund_the_steal_after_discounting_the_guard() {
    let mut t = Office::listed(&[("gordian_blade", 1), ("mantle", 1)]);
    let wall = t.live("tollbooth", "new");
    let site = t.site(wall);
    t.rig("gordian_blade");
    let mantle = t.rig("mantle");
    t.game.piece_mut(mantle).unwrap().credits = 1;
    let v = t.observe();
    let actor = Seat::new(&v, &t.memory, t.context());
    let site = actor.server(&site);
    let guard = actor.guard(site, actor.credits);
    let agenda = trace7_rules::cards::definition(id("napd_contract").unwrap()).unwrap();
    // Three for entry, four to break (one from the program), four to steal.
    assert_eq!(guard.toll, 6);
    assert_eq!(
        guard.toll + i64::from(agenda.steal_fee) - actor.run_funding(site),
        10
    );
}

fn contest(ice: &str) -> (Office, String) {
    let mut t = Office::listed(&[
        ("marjanah", 1),
        ("telework_contract", 3),
        ("sure_gamble", 9),
    ]);
    t.game.turn = 5;
    t.game.corp.clicks = 1;
    t.game.corp.credits = 14;
    t.game.runner.credits = 3;
    let uid = t.live(ice, "new");
    t.rig("marjanah");
    for _ in 0..3 {
        t.add("end_of_the_line");
    }
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    let site = t.site(uid);
    (t, site)
}
fn install(t: &mut Office, site: &str, events: u16) -> bool {
    t.opponent.insert(id("overclock").unwrap(), events);
    t.pick().server.as_deref() == Some(site)
}
#[test]
fn a_last_click_install_requires_an_expensive_nonwinning_reply() {
    let (mut t, site) = contest("palisade");
    t.add("above_the_law");
    assert!(install(&mut t, &site, 0));
    assert!(!install(&mut t, &site, 3));
    t.game.bad_pub = 1;
    assert!(!install(&mut t, &site, 0));
    t.game.bad_pub = 0;
    t.game.runner.points = 4;
    assert!(!install(&mut t, &site, 0));
    let (mut t, site) = contest("bran_1_0");
    t.add("above_the_law");
    assert!(!install(&mut t, &site, 0));
}
#[test]
fn contests_must_leave_money_for_the_next_score_and_no_two_steal_win() {
    let (mut t, site) = contest("palisade");
    t.live("palisade", &site);
    t.game.corp.clicks = 3;
    t.game.runner.credits = 16;
    t.add("send_a_message");
    assert!(!install(&mut t, &site, 0));
    t.add("send_a_message");
    assert!(!install(&mut t, &site, 0));
    t.game.goal = 7;
    assert!(install(&mut t, &site, 0));
    assert!(!install(&mut t, &site, 3));
    t.game.corp.credits = 6;
    assert!(!install(&mut t, &site, 0));
}
#[test]
fn leave_the_fewest_hq_winners_after_a_remote_steal() {
    let (mut t, site) = contest("palisade");
    t.live("palisade", &site);
    t.game.corp.clicks = 3;
    t.game.runner.credits = 10;
    t.game.runner.points = 3;
    t.add("kingmaking");
    let targets = [t.add("let_them_dream"), t.add("let_them_dream")];
    let a = t.pick();
    assert_eq!(a.server.as_deref(), Some(site.as_str()));
    assert!(targets.iter().any(|&uid| a.card == t.handle(uid)));
}

fn race(ice: &[&str]) -> (Office, String, Uid) {
    let mut t = Office::standard();
    t.game.corp.credits = 12;
    t.game.runner.credits = 12;
    t.game.runner.points = 4;
    let uid = t.live(ice[0], "new");
    let site = t.site(uid);
    for name in &ice[1..] {
        t.live(name, &site);
    }
    for _ in 0..5 {
        t.add("sure_gamble");
    }
    let target = t.add(OFFICE);
    (t, site, target)
}
fn offer(t: &mut Office, agenda: Uid, name: &str, n: u16) -> bool {
    t.opponent = pool(&[(name, n)]);
    t.pick().card == t.handle(agenda)
}

#[test]
fn a_marked_tool_opens_just_one_layer_and_a_live_breaker_opens_both() {
    let (mut t, site, p) = race(&["palisade"]);
    assert!(offer(&mut t, p, "buzzsaw", 3));
    assert!(!offer(&mut t, p, "boomerang", 3));
    t.live("palisade", &site);
    assert!(offer(&mut t, p, "boomerang", 3));
    assert!(!offer(&mut t, p, "gauss", 2));
    for _ in 0..2 {
        let mut card = t.copy("gauss");
        card.faceup = true;
        t.game.runner.discard.push(card);
    }
    assert!(offer(&mut t, p, "gauss", 2));
}
#[test]
fn a_trojan_arms_the_existing_bypass_and_opens_a_second_layer() {
    let (mut t, site, p) = race(&["ballista"]);
    let wall = t.game.server(&site).unwrap().ice[0].uid;
    let bypass = t.rig("physarum_entangler");
    t.game.piece_mut(bypass).unwrap().host = Some(wall);
    t.live("palisade", &site);
    t.rig("umbrella");
    assert!(offer(&mut t, p, "physarum_entangler", 3));
    assert!(!offer(&mut t, p, "chromatophores", 2));
}
#[test]
fn charge_income_before_a_breach_and_count_only_an_affordable_play() {
    let (mut t, _, p) = race(&["n_pot"]);
    t.game.runner.credits = 4;
    assert!(offer(&mut t, p, "bravado", 2));
    assert!(!offer(&mut t, p, "overclock", 2));
    assert!(!offer(&mut t, p, "sure_gamble", 2));
    t.game.runner.credits = 2;
    assert!(offer(&mut t, p, "sure_gamble", 2));
}
#[test]
fn one_more_credit_funds_a_winning_steal_after_survivable_program_loss() {
    let (mut t, _, p) = race(&["bumi_1_0", "n_pot"]);
    t.game.runner.credits = 6;
    assert!(!offer(&mut t, p, "carmen", 3));
    t.game.runner.credits = 5;
    assert!(offer(&mut t, p, "carmen", 3));
}
#[test]
fn remove_the_more_dangerous_hq_target_when_both_score_the_same() {
    let (mut t, _, p) = race(&["palisade"]);
    t.add("let_them_dream");
    for clicks in [5, 3] {
        t.game.corp.clicks = clicks;
        assert!(offer(&mut t, p, "sure_gamble", 3));
    }
}
#[test]
fn a_steal_tax_protects_a_funded_score_only_against_an_unsubsidized_run() {
    let mut t = Office::standard();
    t.game.corp.credits = 12;
    t.game.runner.credits = 6;
    t.game.runner.points = 3;
    t.live("n_pot", "new");
    t.add("bellona");
    t.add("project_ingatan");
    for _ in 0..5 {
        t.add("jailbreak");
    }
    for (bank, events, expected) in [(12, 0, true), (12, 2, false), (4, 0, false)] {
        t.game.corp.credits = bank;
        // Zero still represents an announced list without a subsidy.
        t.opponent = crate::List::from([(id("overclock").unwrap(), events)]);
        assert_eq!(
            t.pick().id == id("bellona").ok(),
            expected,
            "{bank} {events}"
        );
    }
}
#[test]
fn repeated_rd_access_can_justify_a_concealed_last_click_install() {
    let (mut t, _, _) = race(&["bran_1_0"]);
    t.game.runner.points = 0;
    t.live("palisade", "hq");
    t.add("oracle_thinktank");
    t.top("send_a_message");
    t.top(OFFICE);
    t.own = pool(&[
        ("hedge_fund", 8),
        ("send_a_message", 1),
        (OFFICE, 2),
        ("oracle_thinktank", 1),
        ("bran_1_0", 1),
        ("palisade", 1),
    ]);
    t.opponent = pool(&[("conduit", 1), ("sure_gamble", 3)]);
    let target = id("oracle_thinktank").ok();
    t.game.corp.clicks = 1;
    assert_ne!(t.pick().id, target);
    let uid = t.rig("conduit");
    t.game.piece_mut(uid).unwrap().virus = 3;
    t.game.corp.clicks = 2;
    assert_ne!(t.pick().id, target);
    t.game.corp.clicks = 1;
    assert_eq!(t.pick().id, target);
}
#[test]
fn only_price_a_spare_layer_for_a_live_rd_prize_and_no_winning_hq_steal() {
    let mut t = Office::listed(&[("marjanah", 1), ("sure_gamble", 8)]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 9;
    t.game.runner.points = 4;
    t.game.runner.credits = 7;
    t.live("palisade", "rd");
    t.rig("marjanah");
    let ice = t.add("palisade");
    let prize = t.top(OFFICE);
    t.own = pool(&[("hedge_fund", 8), ("palisade", 2), (OFFICE, 2)]);
    let priority = |t: &Office| {
        let v = t.observe();
        let mut m = Memory::default();
        m.knowledge.observe(&v, ARCHITECT, true);
        let x = Seat::new(&v, &m, t.context());
        let a = v
            .offers
            .iter()
            .find(|a| a.card == t.handle(ice) && a.server.as_deref() == Some("rd"))
            .unwrap();
        x.ice_install(a, id("palisade").unwrap().card(), x.server("rd"))
    };
    t.add(OFFICE);
    let exposed = priority(&t);
    let other = t.game.corp.hand.remove(0);
    t.game.corp.discard.push(other);
    let defend = priority(&t);
    assert!(defend > exposed, "{defend} {exposed}");
    let old = t.game.corp.deck.remove(0);
    assert_eq!(old.uid, prize);
    t.game.corp.discard.push(old);
    assert!(priority(&t) < defend);
}

#[test]
fn paying_in_installed_cards_leaves_fewer_clicks_to_fund_a_breach() {
    let mut t = Office::listed(&[("lobisomem", 1), ("corroder", 1)]);
    t.game.corp.credits = 10;
    t.game.runner.credits = 3;
    let wall = t.live("tollbooth", "new");
    let room = t.site(wall);
    t.rig("lobisomem");
    t.add("degree_mill");
    for paid in [false, true] {
        if paid {
            t.rig("corroder");
        }
        let v = t.observe();
        let x = Seat::new(&v, &t.memory, t.context());
        let site = x.server(&room);
        let risk = x.contest_risk(site, crate::corp::defense::Layer::Current, 10, &v.hand[0]);
        assert_eq!(risk > 0.5, paid);
    }
}

#[test]
fn entry_is_paid_before_bad_publicity_and_before_counting_income_clicks() {
    let mut t = Office::standard();
    let root = t.live("cold_site_server", "new");
    t.game.piece_mut(root).unwrap().power = 2;
    let room = t.site(root);
    t.put(OFFICE, &room);
    t.game.bad_pub = 8;
    for cash in [0, 1] {
        t.game.runner.credits = cash;
        let v = t.observe();
        let s = Seat::new(&v, &t.memory, t.context());
        let site = s.server(&room);
        let wall = s.guard(site, 10);
        let target = site.root.iter().find(|p| p.id == id(OFFICE).ok()).unwrap();
        // Two more clicks to enter leave one wage. The run purse
        // cannot cover a shortfall, even on a completely open server.
        assert_eq!(s.can_contest(site, target.id.unwrap(), wall), cash == 1);
        assert_eq!(
            s.contest_risk(site, super::super::defense::Layer::Current, 0, target),
            cash as f64
        );
    }

    t.identity("earth_station_sea_headquarters");
    for cash in [0, 1] {
        t.game.runner.credits = cash;
        let v = t.observe();
        let s = Seat::new(&v, &t.memory, t.context());
        let hq = s.server("hq");
        assert_eq!(
            s.contest_within(hq, id(OFFICE).unwrap(), s.guard(hq, 0), 0),
            cash == 1
        );
    }
}

#[test]
fn an_installed_prize_and_a_joint_reply_charge_the_same_advance_and_local_costs() {
    let mut t = Office::standard();
    let mut fragment = t.copy("utopia_fragment");
    fragment.faceup = true;
    t.game.corp.scored.push(fragment);
    let agenda = t.put(OFFICE, "new");
    t.game.piece_mut(agenda).unwrap().advancement = 2;
    let room = t.site(agenda);
    t.live("strongbox", &room);
    t.live("ben_musashi", &room);
    // A four-credit steal and the Strongbox click leave two wages.
    // Paying net damage also needs both cards in hand on this route.
    for (cash, grip, works) in [(1, 2, false), (2, 1, false), (2, 2, true)] {
        let mut v = t.observe();
        v.runner.credits = cash;
        v.runner.hand_size = grip;
        v.runner.deck = 0;
        let s = Seat::new(&v, &t.memory, t.context());
        let site = s.server(&room);
        let target = site.root.iter().find(|p| p.id == id(OFFICE).ok()).unwrap();
        let wall = s.guard(site, 10);
        for route in [wall, s.scoring_guard(site, wall, 10)] {
            assert_eq!(
                s.can_contest(site, target.id.unwrap(), route),
                works,
                "{cash} {grip}"
            );
        }
        assert_eq!(
            s.contest_risk(site, super::super::defense::Layer::Current, 0, target),
            if works { 1. } else { 0. }
        );
    }
}

#[test]
fn both_seats_price_only_rezzed_roots_and_active_identity_text() {
    use trace7_rules::Side::{Corp, Runner};
    let mut t = Office::standard();
    t.identity("earth_station_sea_headquarters");
    let root = t.put("cold_site_server", "hq");
    t.game.piece_mut(root).unwrap().power = 2;
    for (rezzed, expected) in [(false, (1, 0)), (true, (3, 2))] {
        let p = t.game.piece_mut(root).unwrap();
        p.rezzed = rezzed;
        p.faceup = rezzed;
        for side in [Corp, Runner] {
            t.game.side = side;
            let v = t.game.observe(side, &[]).unwrap();
            let hq = v.servers.iter().find(|s| s.id == "hq").unwrap();
            assert_eq!(crate::runs::entry_fees(&v, hq, true, true), expected);
            if side == Runner && !rezzed {
                assert!(hq.root[0].id.is_none());
            }
        }
    }
}

#[test]
fn a_reward_on_success_can_pay_for_the_agenda_but_cannot_start_the_run() {
    use crate::corp::{defense::Layer, horizon::Grant};
    let mut t = Office::standard();
    let root = t.live("cold_site_server", "new");
    t.game.piece_mut(root).unwrap().power = 2;
    let room = t.site(root);
    t.put("napd_contract", &room);
    for (cash, bad, income, works) in [
        (0, 4, Grant::BeforeRun(1), true),
        (0, 4, Grant::OnSuccess(1), false),
        (1, 3, Grant::OnSuccess(1), true),
        (1, 3, Grant::OnSuccess(0), false),
    ] {
        t.game.bad_pub = bad;
        t.game.runner.credits = cash;
        let v = t.observe();
        let s = Seat::new(&v, &t.memory, t.context());
        let site = s.server(&room);
        let p = site
            .root
            .iter()
            .find(|p| p.id == id("napd_contract").ok())
            .unwrap();
        assert_eq!(
            s.funded_reveal_risk(site, Layer::Current, 0, 0, p, income),
            if works { 1. } else { 0. }
        );
    }
}

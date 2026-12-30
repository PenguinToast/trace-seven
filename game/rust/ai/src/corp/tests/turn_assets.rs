//! Test timing through the actual paid windows and bot's seat. Runner
//! clicks and passes are scripted to keep each Corp decision reproducible.
use super::office::Office;
use trace7_rules::observation::AccessKind;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
};

fn in_actions(t: &Office) -> bool {
    t.game.phase == Phase::Action || t.game.phase == Phase::Response && t.game.can_combine()
}

fn pass(t: &mut Office) {
    let menu = t.game.actions();
    let index = menu
        .iter()
        .position(|a| *a == Action::Continue)
        .unwrap_or(0);
    t.apply(menu[index].clone());
}

fn through(t: &mut Office, done: impl Fn(&Office) -> bool) {
    for _ in 0..80 {
        if done(t) {
            return;
        }
        if t.game.side == Corp {
            t.step();
        } else {
            pass(t);
        }
    }
    panic!(
        "turn failed to settle at {:?}: {:?}",
        t.game.phase,
        t.game.actions()
    )
}

pub(super) fn start(t: &mut Office) {
    t.game.reopen_response(Runner).unwrap();
    t.game.phase = Phase::Start;
    t.game.corp.clicks = 3;
    through(t, in_actions);
    if t.game.can_combine() {
        t.game.combine().unwrap();
    }
}

fn beginning() -> Office {
    let mut t = Office::new();
    t.game.reopen_response(Runner).unwrap();
    t.game.phase = Phase::Start;
    t.game.corp.clicks = 3;
    t
}

#[test]
fn leave_campaigns_hidden_until_the_first_payout_at_each_planning_depth() {
    for tier in [-1., 0., 0.5, 1., 1.5, 2.] {
        for (name, balance, hosted) in [
            ("nico_campaign", 6, 6),
            ("otto_campaign", 5, 4),
            ("anthill_excavation_contract", 6, 4),
        ] {
            let mut t = Office::new();
            t.game.corp.credits = 5;
            t.game.corp.clicks = 1;
            let uid = t.add(name);
            t.level = crate::planning_depth(tier, &t.observe());
            t.choose(|a| a.kind == "play" && a.server.as_deref() == Some("new"));
            through(&mut t, |t| t.game.active == Runner && in_actions(t));
            let room = t.site(uid);
            let v = t.game.observe(Runner, &t.game.actions()).unwrap();
            let root = &v.servers.iter().find(|s| s.id == room).unwrap().root;
            assert_eq!(root.len(), 1);
            assert_eq!(root[0].id, None);
            if t.game.can_combine() {
                t.game.combine().unwrap();
            }
            t.game.runner.clicks = 0;
            t.apply(Action::EndTurn);
            through(&mut t, |t| t.game.active == Corp);
            assert!(!t.piece(uid).rezzed, "{tier}, {name}");
            assert_eq!(t.game.corp.credits, 5);
            t.level = crate::planning_depth(tier, &t.observe());
            through(&mut t, in_actions);
            assert!(t.piece(uid).rezzed, "{tier}, {name}");
            assert_eq!(t.game.corp.credits, balance, "{tier}, {name}");
            assert_eq!(t.piece(uid).credits, hosted, "{tier}, {name}");
        }
    }
}

#[test]
fn runner_pays_for_trashing_an_unrezzed_campaign_before_the_corp_spends() {
    let mut t = Office::new();
    let uid = t.put("nico_campaign", "new");
    t.game.side = Runner;
    t.game.active = Runner;
    let remote = t.site(uid);
    t.apply(Action::Run(remote));
    let mut trash = false;
    for _ in 0..64 {
        if t.game.run.is_none() {
            break;
        }
        if t.game.side == Corp {
            t.step();
        } else if t
            .observe()
            .offers
            .iter()
            .any(|a| a.access == Some(AccessKind::Trash))
        {
            t.choose(|a| a.access == Some(AccessKind::Trash));
            trash = true;
        } else {
            pass(&mut t);
        }
    }
    assert!(trash && t.game.run.is_none());
    assert!(t.game.corp.discard.iter().any(|p| p.uid == uid));
    assert_eq!(t.game.corp.credits, 30);
    assert_eq!(t.game.runner.credits, 28);
}

#[test]
fn combined_start_questions_allow_a_second_campaign_to_rez_before_payout() {
    for name in ["csr_campaign", "clearinghouse"] {
        let mut t = beginning();
        t.live(name, "new");
        let uid = t.put("nico_campaign", "new");
        assert!(
            t.observe().offers.iter().any(|o| o.early_answer),
            "{name} {:?}",
            t.game.actions()
        );
        let action = t.step();
        assert_eq!(action.kind, "rez");
        assert!(t.piece(uid).rezzed);
        through(&mut t, in_actions);
        assert_eq!(t.piece(uid).credits, 6);
    }
}

#[test]
fn an_immediate_installment_restores_the_reserve_before_the_next_attack() {
    let mut t = Office::new();
    let wall = t.put("palisade", "new");
    let room = t.site(wall);
    t.put("send_a_message", &room);
    let uid = t.put("nico_campaign", "new");
    t.game.corp.credits = 3;
    start(&mut t);
    assert!(t.piece(uid).rezzed);
    assert_eq!(t.game.corp.credits, 4);
}

#[test]
fn resolve_bonus_clicks_before_buying_redundant_advances() {
    let mut t = Office::new();
    let score = t.put("offworld_office", "new");
    let tool = t.put("bass_ch1r180g4", "new");
    let bank = t.live("otto_campaign", "new");
    t.game.piece_mut(bank).unwrap().credits = 2;
    start(&mut t);
    assert!(!t.piece(tool).rezzed);
    assert_eq!(t.game.corp.clicks, 5);
    t.turn(5);
    assert!(t.scored(score));
    assert!(!t.piece(tool).rezzed);
}

#[test]
fn two_draw_contracts_leave_the_last_card_for_the_mandatory_draw() {
    let mut t = Office::new();
    let contracts = [
        t.put("anthill_excavation_contract", "new"),
        t.put("anthill_excavation_contract", "new"),
    ];
    t.game.corp.deck.truncate(2);
    start(&mut t);
    assert_eq!(
        contracts.iter().filter(|&&uid| t.piece(uid).rezzed).count(),
        1
    );
    assert_eq!(t.game.corp.hand.len(), 2);
}

#[test]
fn even_a_free_damage_source_stays_hidden_until_firing_would_be_worthwhile() {
    let mut t = beginning();
    let uid = t.put("clearinghouse", "new");
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    t.game.piece_mut(uid).unwrap().advancement = 2;
    assert_eq!(t.step().kind, "continue");
    assert!(!t.piece(uid).rezzed);
    t.game.phase = Phase::Response;
    t.game.side = Corp;
    t.game.piece_mut(uid).unwrap().advancement = 4;
    assert_eq!(t.step().kind, "continue");
    assert!(!t.piece(uid).rezzed);
    t.game.phase = Phase::Start;
    t.game.side = Corp;
    through(&mut t, in_actions);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == uid));
    assert!(t.game.runner.hand.is_empty());
}

#[test]
fn impose_the_smaller_hand_limit_when_the_last_runner_click_has_been_spent() {
    let mut t = Office::new();
    let uid = t.put("dr_vientiane_keeling", "new");
    for _ in 0..5 {
        t.add("sure_gamble");
    }
    t.game.side = Runner;
    t.game.active = Runner;
    for n in (0..4).rev() {
        assert!(!t.piece(uid).rezzed);
        t.apply(Action::Credit);
        through(&mut t, in_actions);
        assert_eq!(t.game.runner.clicks, n);
        if t.game.can_combine() {
            t.game.combine().unwrap();
        }
    }
    assert!(t.piece(uid).rezzed);
    t.apply(Action::EndTurn);
    through(&mut t, |t| t.game.active == Corp);
    assert_eq!(t.game.runner.hand.len(), 4);
}

#[test]
fn choose_the_last_rez_opportunity_for_action_and_end_of_turn_assets() {
    let mut t = Office::new();
    let quest = t.put("daily_quest", "new");
    let promo = t.put("phat_gioan_baotixita", "new");
    t.game.corp.clicks = 0;
    through(&mut t, |t| t.game.phase == Phase::End);
    assert!(t.piece(quest).rezzed);
    assert!(!t.piece(promo).rezzed);
    through(&mut t, |t| t.game.active == Runner);
    assert_eq!(t.piece(promo).power, 1);
}

#[test]
fn recurring_income_waits_for_the_payout_instead_of_giving_the_runner_a_free_target() {
    for (name, amount) in [
        ("pad_campaign", 1),
        ("refuge_campaign", 2),
        ("public_access_plaza", 1),
    ] {
        let mut t = Office::standard();
        let uid = t.put(name, "new");
        t.game.corp.clicks = 0;
        t.game.runner.clicks = 0;
        let before = t.game.corp.credits;
        through(&mut t, |t| t.game.active == Runner);
        through(&mut t, |t| t.game.active == Corp);
        assert!(!t.piece(uid).rezzed, "{name}");
        let price = t.piece(uid).id.card().cost.unwrap();
        through(&mut t, in_actions);
        assert!(t.piece(uid).rezzed, "{name}");
        assert_eq!(t.game.corp.credits, before - price + amount, "{name}");
    }
}

#[test]
fn the_first_payout_and_eligible_rez_accounts_must_cover_the_score_reserve() {
    for recurring in [false, true] {
        let mut t = beginning();
        let uid = t.put("pad_campaign", "new");
        t.put("off_the_books", "new");
        t.game.corp.credits = 3;
        if recurring {
            let temple = t.live("mumba_temple", "new");
            t.game.piece_mut(temple).unwrap().credits = 2;
        }
        let offer = t
            .observe()
            .offers
            .into_iter()
            .find(|a| a.card == t.handle(uid) && a.kind == "rez")
            .unwrap();
        assert_eq!(offer.rez_pool_cost(), if recurring { 0 } else { 2 });
        through(&mut t, in_actions);
        assert_eq!(t.piece(uid).rezzed, recurring);
        assert!(t.game.corp.credits >= 3);
    }
}

#[test]
fn early_runner_payouts_respect_the_remaining_opportunity_at_start() {
    for name in ["sundew", "cpc_generator"] {
        for used in [false, true] {
            let mut t = beginning();
            t.game.active = Runner;
            t.game.runner.clicks = 4;
            if used {
                t.game.spend(Runner, 1).unwrap();
            }
            let uid = t.put(name, "new");
            if used {
                let serial = t.game.serial;
                t.game.piece_mut(uid).unwrap().used = Some(serial);
            }
            let pick = t.pick();
            assert_eq!(pick.kind == "rez", !used, "{name} {used}");
            if !used {
                t.step();
                through(&mut t, in_actions);
                let before = t.game.corp.credits;
                if t.game.can_combine() {
                    t.game.combine().unwrap();
                }
                t.apply(Action::Credit);
                through(&mut t, in_actions);
                assert_eq!(
                    t.game.corp.credits - before,
                    if name == "sundew" { 2 } else { 1 }
                );
            }
        }
    }
}

#[test]
fn two_campaigns_can_pay_out_together_without_an_extra_click() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 6;
    let a = t.put("nico_campaign", "new");
    let b = t.add("nico_campaign");
    t.turn(1);
    assert!(!t.in_hq(a) && !t.in_hq(b));
    assert_ne!(t.site(a), t.site(b));
    start(&mut t);
    assert_eq!(t.game.corp.credits, 8);
}

#[test]
fn prepare_runner_income_before_smart_can_pass_the_start_window() {
    for name in ["sundew", "cpc_generator"] {
        let mut t = Office::new();
        let uid = t.put(name, "new");
        assert_ne!(t.pick().card, t.handle(uid), "{name}");
        t.game.corp.clicks = 0;
        assert!(t.game.actions().contains(&Action::EndTurn));
        assert_eq!(t.step().card, t.handle(uid), "{name}");
        assert!(t.piece(uid).rezzed);
        through(&mut t, |t| t.game.active == Runner && in_actions(t));
        if t.game.can_combine() {
            t.game.combine().unwrap();
        }
        let before = t.game.corp.credits;
        t.apply(Action::Credit);
        through(&mut t, in_actions);
        assert_eq!(
            t.game.corp.credits - before,
            if name == "sundew" { 2 } else { 1 }
        );
    }
}

#[test]
fn take_turn_start_credits_and_reserve_rd_for_the_mandatory_draw() {
    for available in [8, 1] {
        let mut t = Office::standard();
        let source = t.put("wall_to_wall", "new");
        t.game.corp.credits = 5;
        for _ in 0..8 {
            t.top("hedge_fund");
        }
        t.game.corp.deck.truncate(available);
        start(&mut t);
        assert!(t.piece(source).rezzed);
        assert_eq!(t.game.corp.credits, 5); // The first credit covers the rez.
        assert_eq!(t.game.corp.deck.len(), available.saturating_sub(2));
        assert!(t.game.winner.is_none());
    }
}

#[test]
fn a_sale_consumes_a_spare_asset_and_leaves_live_ice_in_play() {
    for spare in [true, false] {
        let mut t = Office::standard();
        t.game.corp.credits = 5;
        let wall = t.live("ice_wall", "rd");
        let income = t.live("sundew", "new");
        if spare {
            t.put("svyatogor_excavator", "new");
            t.put("project_junebug", "new");
        } else {
            t.live("svyatogor_excavator", "new");
        }
        start(&mut t);
        assert_eq!(t.game.corp.credits, if spare { 8 } else { 5 });
        assert_eq!(t.site(wall), "rd");
        assert!(t.piece(wall).rezzed);
        assert!(t.piece(income).rezzed);
    }
}

#[test]
fn keep_a_unique_refill_for_its_own_payout_when_selling_a_spare() {
    let mut t = Office::standard();
    t.game.corp.credits = 5;
    t.live("svyatogor_excavator", "new");
    t.live("rashida_jaheem", "new");
    t.put("project_junebug", "new");
    for _ in 0..9 {
        t.top("hedge_fund");
    }
    let size = t.game.corp.deck.len();
    start(&mut t);
    assert_eq!(t.game.corp.credits, 11);
    assert_eq!(t.game.corp.deck.len(), size - 4);
}

#[test]
fn take_an_optional_cash_refill_only_with_room_for_future_draws() {
    for available in [9, 3] {
        let mut t = Office::standard();
        let source = if available == 3 {
            t.live("rashida_jaheem", "new")
        } else {
            t.put("rashida_jaheem", "new")
        };
        t.game.corp.credits = 5;
        for _ in 0..available {
            t.top("hedge_fund");
        }
        t.game.corp.deck.truncate(available);
        start(&mut t);
        let collected = available > 3;
        assert_eq!(
            t.game.corp.discard.iter().any(|p| p.uid == source),
            collected
        );
        assert_eq!(t.game.corp.credits, if collected { 8 } else { 5 });
        assert_eq!(
            t.game.corp.deck.len(),
            available - if collected { 4 } else { 1 }
        );
        assert!(t.game.winner.is_none());
    }
}

#[test]
fn deploy_an_optional_refill_in_an_empty_remote() {
    let mut t = Office::standard();
    t.game.corp.credits = 6;
    for _ in 0..9 {
        t.top("hedge_fund");
    }
    let source = t.add("rashida_jaheem");
    t.turn(1);
    assert!(!t.in_hq(source));
    assert_eq!(t.site(source), "remote1");
}

#[test]
fn activate_only_the_unprotected_turn_bonus() {
    let mut t = Office::standard();
    let bare = t.put("commercial_bankers_group", "new");
    let protected = t.put("commercial_bankers_group", "new");
    t.put("ice_wall", &t.site(protected));
    start(&mut t);
    assert!(t.piece(bare).rezzed);
    assert!(!t.piece(protected).rezzed);
}

#[test]
fn buy_an_account_when_it_funds_a_payout_without_losing_the_score() {
    for (name, funded) in [("mumba_temple", true), ("dedicated_server", false)] {
        let mut t = beginning();
        let account = t.put(name, "new");
        let payout = t.put("pad_campaign", "new");
        t.put("off_the_books", "new");
        t.game.corp.credits = 3;
        through(&mut t, in_actions);
        assert_eq!(t.piece(account).rezzed, funded);
        assert_eq!(t.piece(payout).rezzed, funded);
        assert_eq!(t.game.corp.credits, 3);
    }
}

#[test]
fn cap_grip_recovery_before_runner_draws_under_active_pressure() {
    for pressure in [false, true] {
        let mut t = Office::new();
        if pressure {
            t.live("bio_ethics_association", "new");
        }
        let cap = t.put("genetics_pavilion", "new");
        t.game.corp.clicks = 0;
        t.step();
        assert_eq!(t.piece(cap).rezzed, pressure);
    }
}

#[test]
fn start_the_countdown_in_time_for_a_point_or_damage() {
    for (id, point) in [("public_support", true), ("urban_renewal", false)] {
        let mut t = Office::standard();
        let source = t.put(id, "new");
        for _ in 0..5 {
            t.add("sure_gamble");
        }
        start(&mut t);
        assert_eq!(t.piece(source).power, 2);
        for _ in 0..2 {
            t.next_turn();
            start(&mut t);
        }
        if point {
            assert!(t.scored(source));
            assert_eq!(t.game.corp.points, 1);
        } else {
            assert_eq!(t.game.runner.hand.len(), 1);
        }
    }
}

#[test]
fn reusable_prevention_changes_which_countdown_to_fund() {
    let mut t = Office::standard();
    let damage = t.put("urban_renewal", "new");
    let point = t.put("public_support", "new");
    t.rig("paparazzi");
    start(&mut t);
    assert!(t.piece(point).rezzed);
    assert!(!t.piece(damage).rezzed);
}

#[test]
fn fund_a_pair_of_counter_sources_only_for_an_eligible_scoring_recipient() {
    for (prize, live) in [("oaktown_renovation", true), ("project_atlas", false)] {
        let mut t = Office::standard();
        t.game.corp.credits = 18;
        let first = t.put("mumbad_construction_co", "new");
        let second = t.put("mumbad_construction_co", "new");
        let target = t.add(prize);
        start(&mut t);
        assert_eq!(t.piece(first).rezzed, live);
        assert_eq!(t.piece(second).rezzed, live);
        if live {
            t.turn(3);
            assert!(t.scored(target));
        }
    }
}

#[test]
fn sell_a_nearly_empty_bank_before_spending_a_click_on_the_withdrawal() {
    let mut t = Office::standard();
    t.game.corp.credits = 5;
    t.live("svyatogor_excavator", "new");
    let full = t.live("regolith_mining_license", "new");
    t.game.piece_mut(full).unwrap().credits = 12;
    let empty = t.live("regolith_mining_license", "new");
    t.game.piece_mut(empty).unwrap().credits = 2;
    start(&mut t);
    assert_eq!(t.game.corp.credits, 8);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == empty));
    assert_eq!(t.piece(full).credits, 12);
}

#[test]
fn install_local_support_with_its_campaign_and_rez_in_discount_order() {
    for bank in [3, 9] {
        let mut t = Office::standard();
        let asset = t.put("eve_campaign", "new");
        let support = t.add("breaker_bay_grid");
        t.game.corp.credits = bank;
        t.game.corp.clicks = 1;
        let handle = t.handle(support);
        assert_eq!(t.act().card, handle);
        assert_eq!(t.site(asset), t.site(support));
        start(&mut t);
        assert!(t.piece(asset).rezzed && t.piece(support).rezzed);
        assert!(t.game.corp.credits > bank);
    }

    let mut t = Office::standard();
    t.game.corp.credits = 3;
    let support = t.put("breaker_bay_grid", "new");
    t.put("eve_campaign", "new");
    start(&mut t);
    assert!(!t.piece(support).rezzed);
}

#[test]
fn the_first_launch_pays_before_the_rez_and_never_pays_twice() {
    let mut t = Office::standard();
    let asset = t.put("tiered_subscription", "new");
    t.game.corp.clicks = 0;
    through(&mut t, |t| t.game.active == Runner && in_actions(t));
    assert!(t.piece(asset).rezzed);
    let bank = t.game.corp.credits;
    for _ in 0..2 {
        if t.game.can_combine() {
            t.game.combine().unwrap();
        }
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        assert_eq!(s.opening_bank(), i64::from(bank + 1));
        t.apply(Action::Run("archives".to_owned()));
        through(&mut t, |t| t.game.run.is_none() && in_actions(t));
        assert_eq!(t.game.corp.credits, bank + 1);
    }
}

#[test]
fn impose_the_draw_limit_that_delays_recovery_after_a_paid_theft() {
    for (prize, cap) in [("obokata_protocol", true), ("priority_requisition", false)] {
        let mut t = Office::new();
        t.own = super::office::pool(&[(prize, 3), ("genetics_pavilion", 1)]);
        let asset = t.put("genetics_pavilion", "new");
        t.game.corp.clicks = 0;
        t.step();
        assert_eq!(t.piece(asset).rezzed, cap);
    }
}

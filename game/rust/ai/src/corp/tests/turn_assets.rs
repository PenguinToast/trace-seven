//! Test timing through the actual paid windows and bot's seat. Runner
//! clicks and passes are scripted to keep each Corp decision reproducible.
use super::office::Office;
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
        } else if t.observe().offers.iter().any(|a| a.access == Some("trash")) {
            t.choose(|a| a.access == Some("trash"));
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

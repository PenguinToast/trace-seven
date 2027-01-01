//! Costed score and refund decisions against actual paid windows.
use super::{office::Office, turn_assets::start};
use trace7_rules::{Action, Uid};

pub(super) fn scored(t: &mut Office, name: &str) -> Uid {
    let mut p = t.copy(name);
    p.faceup = true;
    let uid = p.uid;
    t.game.corp.points += p.id.card().points.unwrap_or(0);
    t.game.corp.scored.push(p);
    uid
}
fn board(name: &str) -> Office {
    let mut t = Office::new();
    t.identity(name);
    t
}
fn sacrifice() -> Office {
    board("jemison_astronautics_sacrifice_audacity_success")
}
fn return_credit() -> Office {
    board("blue_sun_powering_the_future")
}

#[test]
fn a_replacement_cannot_supply_the_agenda_reward_for_a_sacrifice_line() {
    let mut t = sacrifice();
    scored(&mut t, "word_on_the_street");
    t.game.corp.scored[0].score_value = Some(-1);
    t.game.corp.points = -1;
    t.live("reboot_bowstring", "rd");
    let tool = t.add("oberth_protocol");
    t.add("oaktown_renovation");
    t.game.corp.credits = 3;
    t.game.corp.clicks = 3;
    let plan = |t: &Office| {
        let view = t.observe();
        crate::Seat::new(&view, &t.memory, t.context())
            .identity_plan()
            .and_then(|i| view.offers[i].card.clone())
    };
    assert_eq!(plan(&t), None);
    scored(&mut t, "hostile_takeover");
    assert_eq!(plan(&t), t.handle(tool));
}

#[test]
fn a_condition_reduces_the_score_cost_of_a_sacrifice_line() {
    let mut t = sacrifice();
    let host = scored(&mut t, "glenn_station");
    let tool = t.add("oberth_protocol");
    let target = t.add("oaktown_renovation");
    t.game.corp.credits = 3;
    t.game.corp.clicks = 3;
    let plan = |t: &Office| {
        let view = t.observe();
        crate::Seat::new(&view, &t.memory, t.context())
            .identity_plan()
            .and_then(|i| view.offers[i].card.clone())
    };
    // Trading two points for two is not the same line as trading one.
    assert_eq!(plan(&t), None);
    let condition = t.copy("political_graffiti");
    t.game.attach_condition(condition, host).unwrap();
    assert_eq!(plan(&t), t.handle(tool));
    t.turn(3);
    assert!(t.scored(target));
    assert!(!t.scored(host));
}

#[test]
fn install_the_upgrade_before_the_agenda_then_sacrifice_the_lower_value_score() {
    let mut t = sacrifice();
    let large = scored(&mut t, "priority_requisition");
    scored(&mut t, "hostile_takeover");
    let tool = t.add("oberth_protocol");
    let target = t.add("oaktown_renovation");
    t.game.corp.credits = 3;
    t.turn(3);
    assert!(t.piece(tool).rezzed);
    assert_eq!(
        t.game.corp.scored.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [large, target]
    );
}

#[test]
fn keep_the_remote_hidden_until_an_agenda_can_take_its_counters() {
    let mut t = sacrifice();
    scored(&mut t, "hostile_takeover");
    let town = t.put("corporate_town", "new");
    start(&mut t);
    assert!(!t.piece(town).rezzed);
    let target = t.add("project_atlas");
    t.game.corp.credits = 2;
    t.turn(2);
    assert!(t.piece(town).rezzed);
    assert!(t.scored(target));
}

#[test]
fn install_an_unaffordable_wall_then_recoup_the_free_rez() {
    let mut t = return_credit();
    let wall = t.add("curtain_wall");
    t.add("oversight_ai");
    t.game.corp.credits = 1;
    t.turn(2);
    assert!(t.piece(wall).rezzed);
    start(&mut t);
    assert!(t.in_hq(wall));
    assert_eq!(t.game.corp.credits, 14);
}

#[test]
fn reclaim_only_the_free_rez_even_when_a_different_condition_guards_costlier_ice() {
    let mut t = return_credit();
    let free = t.live("ice_wall", "hq");
    let patched = t.live("curtain_wall", "rd");
    for (host, name) in [(free, "oversight_ai"), (patched, "patch")] {
        let condition = t.copy(name);
        t.game.attach_condition(condition, host).unwrap();
    }
    let credits = t.game.corp.credits;
    start(&mut t);
    assert!(t.in_hq(free));
    assert_eq!(t.site(patched), "rd");
    assert_eq!(t.game.corp.credits, credits + 1);
}

#[test]
fn reclaim_the_final_campaign_installment_while_leaving_ordinary_ice_installed() {
    let mut t = return_credit();
    let wall = t.live("ice_wall", "hq");
    let campaign = t.live("adonis_campaign", "new");
    t.game.piece_mut(campaign).unwrap().credits = 3;
    start(&mut t);
    assert!(t.in_hq(campaign));
    assert_eq!(t.site(wall), "hq");
}

#[test]
fn protect_the_remote_and_prevent_the_hq_unlock_with_the_same_budget() {
    let mut t = return_credit();
    t.game.corp.credits = 12;
    let grid = t.add("off_the_grid");
    let shield = t.add("crisium_grid");
    let target = t.add("project_atlas");
    t.game.corp.clicks = 3;
    for _ in 0..16 {
        if t.game.corp.clicks == 0
            && !t
                .game
                .actions()
                .iter()
                .any(|a| matches!(a, Action::Rez { .. }))
        {
            break;
        }
        if t.act().kind == "end-turn" {
            break;
        }
    }
    assert_eq!(t.site(shield), "hq");
    assert_eq!(t.site(grid), t.site(target));
    assert!(t.piece(grid).rezzed && t.piece(shield).rezzed);
    assert_eq!(t.game.corp.credits, 3);
}

//! tests/ai/leo.test.ts. The public seat forecast sees the known list,
//! the Runner's board and available public heap, never the grip.
use super::office::*;
use crate::{Seat, corp::defense::Layer};
use trace7_rules::{
    Action,
    Side::{Corp, Runner},
    Uid,
};

const LEO: &str = "leo_construction_labor_solutions";

fn attack(t: &mut Office, server: &str, budget: i16) {
    t.identity(LEO);
    t.rig("carmen");
    t.game.runner.credits = budget;
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = 4;
    t.apply(Action::Run(server.to_owned()));
    for _ in 0..80 {
        if t.game.run.is_none() {
            break;
        }
        if t.game.side == Corp {
            t.step();
            continue;
        }
        let v = t.observe();
        let pos = v
            .offers
            .iter()
            .position(|o| o.auto_break)
            .or_else(|| v.offers.iter().position(|o| o.kind == "continue"))
            .unwrap_or(0);
        let a = t.game.actions()[pos].clone();
        t.apply(a);
    }
    assert!(t.game.run.is_none());
}

#[test]
fn ordinary_rd_access_keeps_the_expensive_layer_after_collecting_its_toll() {
    let mut t = Office::new();
    let inner = t.live("ansel_2_0", "rd");
    attack(&mut t, "rd", 15);
    assert_eq!(t.site(inner), "rd");
    assert_eq!(t.game.runner.credits, 9);
    assert_eq!(t.game.this_turn.successful.servers(), ["rd"]);
}

#[test]
fn stop_only_after_both_layers_have_collected_and_spend_the_cheaper_defense() {
    let mut t = Office::new();
    let goal = t.put("project_ingatan", "new");
    let site = t.site(goal);
    let inner = t.live("ansel_2_0", &site);
    let outer = t.put("bumi_1_0", &site);
    attack(&mut t, &site, 10);
    assert_eq!(t.game.runner.credits, 0);
    assert_eq!(t.site(goal), site);
    assert_eq!(t.site(inner), site);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == outer));
}

fn scoring_position(ice: &str) -> (Office, Uid) {
    let mut t = Office::listed(&[("cleaver", 1), ("sure_gamble", 8)]);
    t.game.goal = 7;
    t.identity(LEO);
    t.add("melies_city_luxury_line");
    t.game.runner.points = 4;
    let first = t.live(ice, "new");
    (t, first)
}

fn can_stage(t: &Office, site: &str) -> bool {
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    let agenda = &v.hand[0];
    x.stage_agenda(agenda.id, agenda.id.unwrap().card(), x.server(site)) > 0
}

fn click_barrier(t: &Office, site: &str, budget: i64) -> bool {
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    x.stops_by_clicks(
        x.server(site),
        Layer::Current,
        v.hand[0].id.unwrap(),
        budget,
    )
}

#[test]
fn one_heap_reload_buys_one_pass_and_a_permanent_breaker_opens_the_retry() {
    let (mut t, first) = scoring_position("bran_1_0");
    let site = t.site(first);
    t.rig("simulchip");
    let tool = t.rig("propeller");
    t.game.piece_mut(tool).unwrap().power = 1;
    assert!(!can_stage(&t, &site));
    t.put("bumi_1_0", &site);
    assert!(click_barrier(&t, &site, 20));
    assert!(can_stage(&t, &site));
    let mut permanent = t.copy("cleaver");
    permanent.faceup = true;
    t.game.runner.discard.push(permanent);
    assert!(!click_barrier(&t, &site, 20));
    assert!(!can_stage(&t, &site));
}

#[test]
fn prefer_the_cheaper_click_barrier_until_a_public_stack_search_can_install_the_answer() {
    let (mut t, first) = scoring_position("bran_1_0");
    let room = t.site(first);
    t.live("ansel_2_0", &room);
    t.rig("carmen");
    t.put("offworld_office", &room);
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    let s = x.server(&room);
    assert!(x.sacrifice_cost(s, &s.ice[1]) < x.sacrifice_cost(s, &s.ice[0]));
    t.rig("self_modifying_code");
    assert!(!click_barrier(&t, &room, 20));
}

#[test]
fn the_retry_must_break_access_locks_even_when_the_first_pass_does_not() {
    let (mut t, first) = scoring_position("ansel_1_0");
    let room = t.site(first);
    t.live("ansel_1_0", &room);
    t.live("mercia_b4ll4rd", &room);
    assert!(click_barrier(&t, &room, 0));
    t.rig("malandragem");
    assert!(!click_barrier(&t, &room, 0));
}

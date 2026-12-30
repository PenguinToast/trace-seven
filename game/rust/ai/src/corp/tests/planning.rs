//! Multi-action plans are evaluated with the same private observation history
//! a player receives. The opposing side passes whenever possible.
use super::office::{Office, pool};
use crate::{Offer, tests::pilot::Pilot};
use trace7_rules::id;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
};

fn rig(others: &[(&str, u16)]) -> Office {
    let mut t = Office::prepared(Pilot::rig(Runner));
    t.opponent = pool(others);
    t
}

fn play(t: &mut Office, stop_on_action: bool) -> Vec<String> {
    let mut moves = vec![];
    for _ in 0..180 {
        if t.game.winner.is_some() || t.game.active != Runner {
            return moves;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap();
            continue;
        }
        if t.game.phase == Phase::Action && (stop_on_action || t.game.runner.clicks == 0) {
            return moves;
        }
        if t.game.side == Corp {
            let actions = t.game.actions();
            t.apply(
                actions
                    .iter()
                    .find(|a| matches!(a, Action::Continue))
                    .unwrap_or(&actions[0])
                    .clone(),
            );
        } else {
            let main = t.game.phase == Phase::Action;
            let a = t.step();
            if main {
                moves.push(name(&a))
            }
        }
    }
    panic!("never returned to the next decision: {moves:?}");
}
fn name(a: &Offer) -> String {
    a.id.map(|i| i.name())
        .or(a.server.as_deref())
        .unwrap_or(a.kind.key())
        .into()
}

#[test]
fn follow_both_known_rd_steals_after_trashing_the_ice_and_restoring() {
    let mut t = rig(&[
        ("hedge_fund", 8),
        ("palisade", 1),
        ("send_a_message", 1),
        ("offworld_office", 1),
    ]);
    t.rig("stargate");
    t.top("send_a_message");
    let ice = t.top("palisade");
    t.top("offworld_office");
    t.game.goal = 7;
    t.game.runner.points = 3;
    t.choose(|a| a.kind == "ability" && a.id == id("stargate").ok());
    play(&mut t, true);
    assert!(
        t.game.corp.discard.iter().any(|p| p.uid == ice),
        "{:?}",
        t.game.corp.discard.iter().map(|p| p.id).collect::<Vec<_>>()
    );
    t.memory = serde_json::from_slice(&serde_json::to_vec(&t.memory).unwrap()).unwrap();
    assert_eq!(play(&mut t, false), ["rd", "rd"]);
    assert_eq!(t.game.winner, Some(Runner));
    assert_eq!(t.game.runner.points, 8);
}

#[test]
fn order_a_winning_steal_then_breach_without_encountering_new_ice() {
    let mut t = rig(&[("hedge_fund", 9), ("offworld_office", 1), ("palisade", 1)]);
    let u = t.rig("cataloguer");
    t.game.piece_mut(u).unwrap().power = 2;
    let prize = t.top("offworld_office");
    t.top("hedge_fund");
    t.game.runner.points = t.game.goal - 2;
    // The source test starts a free run with one action remaining.
    t.game.runner.clicks = 2;
    t.apply(Action::Run("rd".into()));
    play(&mut t, true);
    assert_eq!(t.piece(u).power, 1);
    assert_eq!(t.game.corp.deck[0].uid, prize);
    t.live("palisade", "rd");
    assert_eq!(play(&mut t, false)[0], "cataloguer");
    assert_eq!(t.game.winner, Some(Runner));
}

#[test]
fn fund_a_tutor_and_pay_the_program_steal_cost_in_archives() {
    let mut t = rig(&[
        ("sds_drone_deployment", 1),
        ("maskirovka", 1),
        ("palisade", 1),
    ]);
    t.live("palisade", "archives");
    t.live("maskirovka", "archives");
    let mut prize = t.copy("sds_drone_deployment");
    prize.faceup = true;
    t.game.corp.discard.push(prize);
    t.top("begemot");
    t.top("unity");
    t.add("mutual_favor");
    t.add("stargate");
    t.game.goal = 7;
    t.game.runner.points = 4;
    t.game.runner.credits = 6;
    t.own = pool(&[
        ("sure_gamble", 8),
        ("begemot", 1),
        ("unity", 1),
        ("mutual_favor", 1),
        ("stargate", 1),
    ]);
    assert_eq!(
        play(&mut t, false),
        ["credit", "mutual_favor", "begemot", "archives"]
    );
    assert_eq!(t.game.winner, Some(Runner));
}

#[test]
fn exclude_known_prizes_below_the_access_window_from_the_remaining_pool() {
    let mut t = Office::standard();
    t.game.runner.points = 3;
    t.own = pool(&[("hedge_fund", 6), ("offworld_office", 2)]);
    let mut odds = |top: &[&str]| {
        t.memory.knowledge.remember_public(top, &[]);
        let v = t.observe();
        crate::Seat::new(&v, &t.memory, t.context())
            .rd_risk(2)
            .unwrap()
            .1
    };
    assert_eq!(odds(&["offworld_office", "", "offworld_office"]), 0.);
    assert_eq!(odds(&["offworld_office", "offworld_office"]), 1.);
    assert!((odds(&["offworld_office"]) - 1. / 7.).abs() < 1e-9);
}
#[test]
fn fund_the_barrier_answer_before_drawing_again() {
    let mut t = rig(&[("hedge_fund", 8), ("ice_wall", 1)]);
    t.live("ice_wall", "rd");
    t.game.runner.credits = 5;
    t.game.runner.clicks = 3;
    for print in ["femme_fatale", "corroder", "sure_gamble"] {
        t.add(print);
    }
    assert_eq!(t.pick().id, id("sure_gamble").ok());
}
#[test]
fn look_ahead_to_a_last_click_draw_from_an_overfull_hq() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.game.corp.credits = 5;
    for print in [
        "flyswatter",
        "tranquility_home_grid",
        "event_horizon",
        "event_horizon",
        "maskirovka",
        "afshar",
    ] {
        t.add(print);
    }
    let a = t.pick();
    assert_eq!(a.kind, "draw", "{:?}", a.id);
}
#[test]
fn install_the_draw_amplifier_before_the_first_basic_draw() {
    let mut t = rig(&[("hedge_fund", 8)]);
    for print in ["verbal_plasticity", "cleaver", "carmen"] {
        t.add(print);
    }
    assert_eq!(t.pick().id, id("verbal_plasticity").ok());
}
#[test]
fn clear_the_lethal_tag_before_banking_against_the_next_one() {
    let mut t = rig(&[
        ("hedge_fund", 8),
        ("end_of_the_line", 1),
        ("public_trail", 1),
    ]);
    t.game.runner.core = 3;
    t.game.runner.clicks = 1;
    t.game.runner.tags = 1;
    t.game.runner.credits = 7;
    t.game.corp.credits = 8;
    for print in ["end_of_the_line", "carmen", "begemot"] {
        t.add(print);
    }
    let turn = t.game.turn;
    t.memory.runs.prior_success(turn);
    assert_eq!(t.pick().kind, "remove-tag");
}
#[test]
fn clicks_needed_for_the_second_pass_and_the_steal_protect_the_agenda_until_a_breaker_arrives() {
    let mut t = Office::listed(&[("cleaver", 1), ("sure_gamble", 8)]);
    t.identity("leo_construction_labor_solutions");
    t.game.runner.points = t.game.goal - 3;
    let u = t.live("bran_1_0", "new");
    t.add("melies_city_luxury_line");
    let exposed = |t: &Office| {
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        let site = seat.server(&t.site(u));
        seat.exposes_score(
            id("melies_city_luxury_line").unwrap(),
            site,
            seat.guard(site, t.game.corp.credits.into()),
        )
    };
    assert!(!exposed(&t));
    t.rig("cleaver");
    assert!(exposed(&t));
}
#[test]
fn keep_damage_cover_against_a_damage_identity_instead_of_a_blind_trash() {
    let mut t = rig(&[("hedge_fund", 8), ("offworld_office", 1)]);
    t.identity("thule_subsea_safety_below");
    t.rig("carnivore");
    t.add("sure_gamble");
    t.add("sure_gamble");
    t.game.runner.clicks = 1;
    t.apply(Action::Run("rd".into()));
    play(&mut t, true);
    assert_eq!(t.game.runner.hand.len(), 2);
    assert_eq!(t.game.corp.deck.len(), 8);
}
mod observations;

#[test]
fn refill_while_there_are_clicks_left_and_keep_the_recycle_for_an_archives_run() {
    let mut t = Office::listed(&[("sure_gamble", 7), ("stargate", 1)]);
    t.game.corp.clicks = 2;
    let doctor = t.put("spin_doctor", "new");
    t.add("palisade");
    let prize = t.copy("offworld_office");
    let target = prize.uid;
    t.game.corp.discard.push(prize);
    let first = t.act();
    assert_eq!(first.kind, "rez");
    assert_eq!(first.card, t.handle(doctor));
    t.turn(2);
    let installed = t.piece(doctor);
    assert!(installed.rezzed);
    assert!(
        t.game
            .servers
            .iter()
            .any(|s| s.root.iter().any(|p| p.uid == doctor))
    );
    super::secure::run(&mut t, "archives");
    assert!(!t.game.corp.discard.iter().any(|p| p.uid == target));
    assert_eq!(t.game.runner.points, 0);
}

#[test]
fn draw_before_flexible_income_on_either_side_but_not_a_first_action_operation() {
    for print in ["hedge_fund", "sure_gamble", "petty_cash"] {
        let corp = id(print).unwrap().card().side == Corp;
        let mut t = if corp {
            Office::listed(&[("sure_gamble", 8)])
        } else {
            rig(&[("hedge_fund", 8)])
        };
        let uid = t.add(print);
        let p = if corp {
            &mut t.game.corp
        } else {
            &mut t.game.runner
        };
        p.credits = 5;
        p.clicks = 3;
        assert_eq!(p.hand.last().unwrap().uid, uid);
        assert_eq!(
            t.pick().kind,
            if print == "petty_cash" {
                "play"
            } else {
                "draw"
            },
            "{print}"
        );
    }
}

#[test]
fn pay_five_credits_at_the_gate_to_save_the_click_needed_for_a_winning_steal() {
    let mut t = rig(&[
        ("manegarm_skunkworks", 1),
        ("melies_city_luxury_line", 1),
        ("hedge_fund", 8),
    ]);
    let gate = t.live("manegarm_skunkworks", "new");
    let server = t.site(gate);
    let prize = t.put("melies_city_luxury_line", &server);
    t.game.piece_mut(prize).unwrap().faceup = true;
    t.game.runner.clicks = 3;
    t.game.runner.credits = 5;
    t.game.runner.points = t.game.goal - 3;
    let played = play(&mut t, false);
    assert_eq!(played.first(), Some(&server));
    assert_eq!(t.game.winner, Some(Runner), "{played:?}");
}

#[test]
fn draw_for_a_grip_sacrifice_with_no_program_installed() {
    let name = "reboot_mindmap_optimization";
    let mut t = rig(&[(name, 1), ("hedge_fund", 8)]);
    let mut agenda = t.copy(name);
    agenda.faceup = true;
    t.game.corp.discard.push(agenda);
    t.game.runner.hand.clear();
    t.game.goal = 7;
    t.game.runner.points = 6;
    t.game.runner.clicks = 2;
    t.top("sure_gamble");
    t.own = pool(&[("sure_gamble", 8)]);
    assert_eq!(play(&mut t, false), ["draw", "archives"]);
    assert_eq!(t.game.winner, Some(Runner));
}

use super::office::*;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
};

const TARGET: &str = "melies_city_luxury_line";

pub(super) fn corp_turn(t: &mut Office, draw: bool) {
    t.game.side = Corp;
    t.game.active = Corp;
    t.next_turn();
    t.game.phase = Phase::Response;
    t.game.combine().unwrap();
    if draw {
        t.game.draw(Corp, 1).unwrap();
        t.settle();
    }
    t.turn(3);
    if t.game.winner.is_none() && t.game.corp.hand.len() > 5 {
        t.game.phase = Phase::Discard;
        for _ in 0..12 {
            if t.game.phase != Phase::Discard {
                break;
            }
            t.step();
        }
        assert!(t.game.corp.hand.len() <= 5);
    }
}

// The Runner makes the probe and otherwise passes. The Corp must make
// the actual rez and fund the follow-up from the remaining pool.
pub(super) fn run(t: &mut Office, room: &str) {
    run_with(t, room, |t| {
        t.step();
    });
}

pub(super) fn run_with(t: &mut Office, room: &str, mut choose: impl FnMut(&mut Office)) {
    t.game.side = Runner;
    t.game.active = Runner;
    t.game.phase = Phase::Action;
    t.apply(Action::Run(room.into()));
    for _ in 0..64 {
        if t.game.run.is_none() && t.game.phase == Phase::Action {
            return;
        }
        if t.game.side == Corp {
            choose(t);
        } else {
            let menu = t.game.actions();
            t.apply(
                menu.iter()
                    .find(|a| **a == Action::Continue)
                    .unwrap_or(&menu[0])
                    .clone(),
            );
        }
    }
    panic!("defensive run did not resolve");
}

#[test]
fn build_before_installing_and_fund_the_entire_rez_before_attempting_the_win() {
    for wall in ["palisade", "logjam"] {
        let mut t = Office::listed(&[("carmen", 1), ("sure_gamble", 9)]);
        t.identity("mirrormorph_endless_iteration");
        t.game.turn = 10;
        t.game.corp.credits = 7;
        t.game.corp.points = 5;
        t.game.runner.points = 5;
        t.game.runner.credits = 20;
        t.rig("carmen");
        t.add("sure_gamble");
        t.live("palisade", "hq");
        t.live("palisade", "rd");
        t.own = pool(&[("palisade", 2), ("hedge_fund", 8)]);
        for name in [
            TARGET,
            "cerebral_overwriter",
            "anemone",
            "seamless_launch",
            "end_of_the_line",
            wall,
        ] {
            let uid = t.add(name);
            let id = t.piece(uid).id;
            *t.own.entry(id).or_default() += 1;
        }
        corp_turn(&mut t, false);
        let room = t
            .game
            .servers
            .iter()
            .find(|s| s.id.starts_with("remote") && s.ice.iter().any(|p| p.id.name() == wall))
            .expect(wall)
            .id
            .clone();
        if wall == "logjam" {
            assert!(t.game.server(&room).unwrap().root.is_empty());
            assert_eq!(t.game.corp.credits, 9);
            corp_turn(&mut t, true);
        }
        assert!(
            t.game
                .server(&room)
                .unwrap()
                .root
                .iter()
                .any(|p| p.id.name() == TARGET),
            "{wall}"
        );
        run(&mut t, &room);
        assert!(
            t.game
                .server(&room)
                .unwrap()
                .ice
                .iter()
                .any(|p| p.id.name() == wall && p.rezzed)
        );
        corp_turn(&mut t, true);
        assert_eq!(t.game.winner, Some(Corp), "{wall}");
    }
}

#[test]
fn optional_forfeit_discounts_elsewhere_do_not_block_a_secure_finish() {
    for optional in ["biawak", "tithonium"] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        t.game.corp.points = 5;
        t.live("palisade", "hq");
        t.live("palisade", "rd");
        let guard = t.live("palisade", "new");
        t.put(optional, "archives");
        let target = t.add(TARGET);
        t.own = pool(&[
            ("palisade", 3),
            (optional, 1),
            (TARGET, 1),
            ("hedge_fund", 8),
        ]);
        let view = t.observe();
        let index = crate::Seat::new(&view, &t.memory, t.context())
            .secure_finish()
            .expect(optional);
        assert_eq!(view.offers[index].card, t.handle(target));
        assert_eq!(
            view.offers[index].server.as_deref(),
            Some(t.site(guard).as_str())
        );
    }
}

#[test]
fn do_not_wait_behind_an_open_hq_or_a_rez_that_forfeits_winning_points() {
    for wall in ["logjam", "archer"] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        t.game.corp.clicks = 2;
        t.game.corp.credits = 7;
        t.game.corp.points = 5;
        t.game.runner.points = 5;
        let office = t.copy("offworld_office");
        t.game.corp.scored.push(office);
        t.put(wall, "new");
        if wall == "archer" {
            t.live("palisade", "hq");
        }
        t.live("palisade", "rd");
        t.add(TARGET);
        t.add("seamless_launch");
        t.own = pool(&[
            (wall, 1),
            ("offworld_office", 1),
            (TARGET, 1),
            ("seamless_launch", 1),
            ("palisade", if wall == "archer" { 2 } else { 1 }),
            ("hedge_fund", 8),
        ]);
        let view = t.observe();
        assert_eq!(
            crate::Seat::new(&view, &t.memory, t.context()).secure_finish(),
            None,
            "{wall}"
        );
    }
}

#[test]
fn the_final_click_can_buy_a_first_scoring_room_for_a_known_agenda() {
    let mut t = super::office::Office::standard();
    t.game.corp.credits = 10;
    t.game.runner.credits = 5;
    t.game.corp.clicks = 1;
    t.live("palisade", "hq");
    let guard = t.add("palisade");
    let agenda = t.add("send_a_message");
    t.add("nico_campaign");
    let chosen = t.act();
    assert_eq!(chosen.server.as_deref(), Some("new"), "{chosen:?}");
    let room = t.site(guard);
    t.next_turn();
    t.turn(3);
    assert_eq!(t.site(agenda), room);
    t.next_turn();
    t.turn(3);
    assert!(t.scored(agenda));
}

#[test]
fn defend_an_agenda_rich_rd_before_building_tomorrows_room() {
    let mut t = Office::standard();
    t.game.corp.credits = 10;
    t.game.runner.credits = 5;
    t.game.corp.clicks = 1;
    t.live("palisade", "hq");
    t.add("palisade");
    t.add("send_a_message");
    t.add("nico_campaign");
    t.top("send_a_message");
    t.top("send_a_message");
    t.own = pool(&[
        ("palisade", 2),
        ("nico_campaign", 1),
        ("send_a_message", 3),
        ("hedge_fund", 8),
    ]);
    let chosen = t.act();
    assert_eq!(chosen.server.as_deref(), Some("rd"), "{chosen:?}");
}

//! tests/ai/runSequence.test.ts. The planner gets a public opposing list,
//! then plays the entire line through the ordinary seat decision path.
use super::*;
use crate::runner::fixtures::{board, listed};
use trace7_rules::{Action, Game, Side::Runner, id};

struct Table {
    game: Game,
    list: List,
    memory: Memory,
}

impl Table {
    fn plan(&self) -> Option<(String, u8)> {
        let g = &self.game;
        let v = g.observe(Runner, &g.actions()).unwrap();
        let seat = Seat::new(&v, &self.memory, listed(&self.list));
        let line = seat.sequence(&seat.prize_runs(), v.runner.goal - v.runner.points)?;
        Some((line.target.into(), line.visits))
    }

    fn play(&mut self, guard: bool) -> Vec<(String, u8, i16)> {
        let g = &mut self.game;
        let mut launches = Vec::new();
        for _ in 0..160 {
            if g.winner.is_some() || g.active != Runner {
                break;
            }
            let menu = g.actions();
            let action = if g.side == Runner {
                let v = g.observe(Runner, &menu).unwrap();
                let d = decide(&v, &self.memory, listed(&self.list)).unwrap();
                self.memory = d.memory;
                menu[d.index].clone()
            } else {
                menu.iter()
                    .find(|a| guard && matches!(a, Action::Rez { .. }))
                    .cloned()
                    .unwrap_or(Action::Continue)
            };
            if let Action::Run(site) = &action {
                launches.push((site.clone(), g.runner.clicks, g.runner.credits));
            }
            g.apply(action).unwrap();
        }
        assert_eq!(g.winner, Some(Runner), "{launches:?}");
        launches
    }
}

fn passage(outer: &str, credits: i16, clicks: u8, taxed: bool, jack: usize) -> Table {
    let mut rig = vec!["kyuban"];
    if outer == "enigma" {
        rig.push("yog_0");
    }
    if taxed {
        rig.push("corroder");
    }
    rig.extend(std::iter::repeat_n("au_revoir", jack));
    let mut game = board(serde_json::json!({
        "id":"pass-income","side":"runner","clicks":clicks,
        "target":{"kind":"points"},
        "runner":{"identity":if outer == "enigma" {"kate_mac_mccaffrey_digital_tinker"} else {"quetzal_free_spirit"},
            "credits":credits,"scored":["offworld_office","send_a_message"]},
        "corp":{"identity":if taxed {"earth_station_sea_headquarters"} else {"weyland_consortium_building_a_better_world"},
            "credits":5,"deck":["hedge_fund"]},
        "rig":rig,
        "servers":[{"id":"hq","ice":["tollbooth", outer]},
            {"id":"remote1","root":["napd_contract"],"ice":if taxed {vec!["ice_wall"]} else {vec![]}}]
    }));
    game.rig[0].host = Some(game.server("hq").unwrap().ice[1].uid);
    game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    let mut list = List::from([
        (id("hedge_fund").unwrap(), 8),
        (id("tollbooth").unwrap(), 1),
        (id("napd_contract").unwrap(), 1),
        (id(outer).unwrap(), 1),
    ]);
    if taxed {
        list.insert(id("ice_wall").unwrap(), 1);
    }
    Table {
        game,
        list,
        memory: Memory::default(),
    }
}

#[test]
fn jack_out_before_the_toll_and_keep_passage_income_for_the_winning_steal() {
    let mut t = passage("enigma", 2, 2, false, 0);
    assert_eq!(t.plan(), Some(("remote1".into(), 2)));
    assert_eq!(
        t.play(true),
        [("hq".into(), 2, 2), ("remote1".into(), 1, 4)]
    );
}

#[test]
fn prefer_an_immediate_win_to_a_full_refund() {
    let mut t = passage("enigma", 4, 4, false, 2);
    assert_eq!(t.play(true), [("remote1".into(), 4, 4)]);
}

#[test]
fn repeated_passages_require_a_reusable_breaker() {
    let mut t = passage("enigma", 0, 3, false, 0);
    assert_eq!(t.plan(), Some(("remote1".into(), 3)));
    assert_eq!(
        t.play(true),
        [
            ("hq".into(), 3, 0),
            ("hq".into(), 2, 2),
            ("remote1".into(), 1, 4)
        ]
    );
    assert_eq!(passage("ice_wall", 0, 3, false, 0).plan(), None);
}

#[test]
fn charge_the_launch_fee_and_collect_jack_out_income_on_each_visit() {
    let mut t = passage("enigma", 1, 3, true, 1);
    assert_eq!(
        t.play(true),
        [
            ("hq".into(), 3, 1),
            ("hq".into(), 2, 3),
            ("remote1".into(), 1, 5)
        ]
    );
    assert_eq!(passage("enigma", 2, 3, true, 0).plan(), None);
}

fn prizes(corp: i16, damaging: bool, clicks: u8) -> Table {
    let second = if damaging {
        "fetal_ai"
    } else {
        "project_atlas"
    };
    let mut game = board(serde_json::json!({
        "id":"two-prizes","side":"runner","clicks":clicks,"target":{"kind":"points"},
        "runner":{"identity":"kate_mac_mccaffrey_digital_tinker","credits":if damaging {0} else {2},
            "scored":["offworld_office","send_a_message"],
            "hand":if damaging {vec!["sure_gamble"]} else {vec![]},
            "deck":if damaging {vec!["sure_gamble"]} else {vec![]}},
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":corp,"deck":["hedge_fund"]},
        "rig":if damaging {vec!["kyuban","yog_0"]} else {vec![]},
        "servers":[{"id":"remote1","root":["project_atlas"],
            "ice":if damaging {serde_json::json!([{"id":"ice_wall","rezzed":false},"enigma"])} else {serde_json::json!([{"id":"ice_wall","rezzed":false}])}},
            {"id":"remote2","root":[second],"ice":[{"id":"ice_wall","rezzed":false}]}]
    }));
    let mut list = List::from([
        (id("hedge_fund").unwrap(), 8),
        (id("ice_wall").unwrap(), 2),
        (id("project_atlas").unwrap(), 1),
    ]);
    *list.entry(id(second).unwrap()).or_default() += 1;
    if damaging {
        game.rig[0].host = Some(game.server("remote1").unwrap().ice[1].uid);
        list.insert(id("enigma").unwrap(), 1);
    }
    for site in ["remote1", "remote2"] {
        game.server_mut(site).unwrap().root[0].runner_seen = true;
    }
    Table {
        game,
        list,
        memory: Memory::default(),
    }
}

#[test]
fn force_the_rez_then_take_the_prize_behind_the_unfunded_wall() {
    for guard in [true, false] {
        let mut t = prizes(1, false, 2);
        assert!(t.plan().is_some());
        let runs = t.play(guard);
        assert!(matches!(runs[0].0.as_str(), "remote1" | "remote2"));
        if guard {
            assert_eq!(t.game.corp.credits, 0);
            assert_eq!(runs.len(), 2);
            assert_ne!(runs[0].0, runs[1].0);
        } else {
            assert_eq!(runs.len(), 1);
        }
    }
    assert_eq!(prizes(2, false, 2).plan(), None);
}

#[test]
fn reserve_the_draw_and_steal_fee_before_exposing_the_second_prize() {
    assert_eq!(prizes(1, true, 2).plan(), None);
    let mut t = prizes(1, true, 3);
    let runs = t.play(true);
    assert_eq!(
        runs.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
        ["remote1", "remote2"]
    );
    assert_eq!(t.game.runner.credits, 0);
    assert!(t.game.runner.hand.is_empty());
}

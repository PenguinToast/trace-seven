//! Actual signed menus for staged paid windows, trigger batches, and recovery.
use super::*;
use trace7_rules::{Game, Uid};

impl Movement {
    pub(super) fn position(mut config: Value, preferences: &[(Side, &str)]) -> Self {
        config["id"] = "quoted".into();
        config["target"] = json!({"kind":"points"});
        for (side, name) in [
            ("corp", "the_syndicate_profit_over_principle"),
            ("runner", "the_catalyst_convention_breaker"),
        ] {
            if config[side]["identity"].is_null() {
                config[side]["identity"] = name.into();
            }
            if config[side]["deck"].is_null() {
                config[side]["deck"] = json!(vec![
                    if side == "corp" {
                        "hedge_fund"
                    } else {
                        "sure_gamble"
                    };
                    8
                ]);
            }
            if config[side]["credits"].is_null() {
                config[side]["credits"] = 10.into();
            }
        }
        let mut game = ManualMatch::from_puzzle(&config).unwrap();
        let mut timing = Timing::smart();
        for &(side, key) in preferences {
            timing.update(side, key).unwrap();
        }
        timing.configure(&mut game);
        timing.settle(&mut game).unwrap();
        Self { game, timing }
    }
    pub(super) fn state(&self) -> &Game {
        self.game.trusted_game()
    }
    pub(super) fn save(&self) -> Vec<u8> {
        selective::binding(&self.game)
            .save_step(&self.game, &self.timing, None)
            .unwrap()
            .0
    }
    pub(super) fn by_name(&self, id: &str) -> Uid {
        self.state()
            .installed()
            .find(|p| p.id.name() == id)
            .unwrap()
            .uid
    }
    pub(super) fn preference(&mut self, side: Side, key: &str) {
        self.timing.update(side, key).unwrap();
        self.timing.reconfigure(&mut self.game, side, key).unwrap();
    }
    pub(super) fn advance_to(&mut self, at: impl Fn(&Game) -> bool) {
        for _ in 0..20 {
            let g = self.state();
            if at(g) {
                return;
            }
            let menu = self.game.menu(g.side);
            let pick = [Continue, Action::EndTurn]
                .into_iter()
                .find(|a| menu.contains(a))
                .unwrap_or_else(|| panic!("unexpected {:?} {:?} {menu:?}", g.side, g.window()));
            self.step(pick);
        }
        panic!(
            "settled at {:?} {:?}",
            self.state().side,
            self.state().actions()
        )
    }
}

// smartOrder:40
#[test]
fn a_signed_income_batch_skips_only_independent_payouts_across_recovery() {
    let mut t = Movement::position(
        json!({
            "side":"corp","active":"runner","clicks":0,
            "servers":[
                {"id":"remote1","root":[{"id":"ubiquitous_vig","rezzed":true,"counters":{"advancement":1}},{"id":"la_costa_grid","rezzed":true}]},
                {"id":"remote2","root":[{"id":"refuge_campaign","rezzed":true,"counters":{"credit":8}}]},
                {"id":"remote3","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":9}}]}
            ]
        }),
        &[],
    );
    t.advance_to(|g| !g.trigger_order().is_empty());
    let m = room();
    let vig = t.by_name("ubiquitous_vig");
    let grid = t.by_name("la_costa_grid");
    let before = t.state().corp.credits;
    let menu = board::menu(&m, &t.game, Corp);
    let income = menu
        .iter()
        .filter(|a| a["triggerIncome"].is_number())
        .collect::<Vec<_>>();
    assert_eq!(
        income
            .iter()
            .map(|a| a["triggerIncome"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [2, 3]
    );
    let [a, b] = [0, 1].map(|i| income[i]["key"].as_str().unwrap());
    let target = &menu
        .iter()
        .find(|row| row["card"] == t.state().uid(vig))
        .unwrap()["key"];
    let frame = |keys: Value| json!({"key":format!("pick/{a}"),"pickKeys":keys});
    assert!(
        plan::Request::parse(Corp, &frame(json!([a, b, target])))
            .unwrap()
            .resolve(&m, &t.game, Corp)
            .unwrap()
            .apply(&mut t.game, Corp)
            .is_err()
    );
    assert_eq!(before, t.state().corp.credits);
    let mut restored = t.resume();
    let request = frame(json!([a, b]));
    for game in [&mut t, &mut restored] {
        game.game.begin_recording();
        plan::Request::parse(Corp, &request)
            .unwrap()
            .resolve(&m, &game.game, Corp)
            .unwrap()
            .apply(&mut game.game, Corp)
            .unwrap();
        assert_eq!(game.state().corp.credits, before + 5);
        assert_eq!(game.state().trigger_order(), [vig, grid]);
    }
    assert_eq!(t.save(), restored.save());
    t.step(Action::Select(grid));
    t.step(Action::Select(vig));
    assert_eq!(t.state().corp.credits, before + 7);
}

// smartOrder:130
#[test]
fn returning_to_smart_does_not_cancel_a_committed_archives_order() {
    for manual in [false, true] {
        let mut t = Movement::position(
            json!({
                "side":"runner","clicks":4,"runner":{"credits":0},
                "corp":{"discard":["esca","mavirus"]}
            }),
            &[],
        );
        let action = Action::Run("archives".into());
        t.advance_to(|g| g.actions().contains(&action));
        t.step(action);
        if manual {
            t.preference(Runner, "windows");
            // This is the underlying access choice. The grouped quote is
            // available only after the Runner switches back to Smart.
            t.advance_to(|g| {
                g.actions()
                    .iter()
                    .any(|action| matches!(action, Action::Encounter(RunChoice::Archives(_))))
            });
            t.preference(Runner, "windows");
            t = t.resume();
            let view = t.view(Runner);
            let options = view["actions"].as_array().unwrap();
            assert_eq!(
                options
                    .iter()
                    .map(|a| a["id"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                ["esca", "mavirus"]
            );
            assert!(options.iter().all(|a| a["pickPurpose"] == "access"));
            t.step(t.game.menu(Runner)[1].clone());
        } else {
            t.step(Continue);
        }
        assert_eq!(t.view(Runner)["phase"], "action");
    }
}

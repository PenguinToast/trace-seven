//! tests/ai/heapPreparation.test.ts. Exercise physical program and host
//! selection, then re-evaluate the real action menu after setup.
use super::*;
use crate::runner::planning::heap::Stage;

fn opening(position: Value) -> Pilot {
    let mut p = access_position(position);
    p.game.phase = Phase::Start;
    p
}

#[test]
fn preserve_the_chosen_sacrifice_recovered_copy_and_host_through_all_three_menus() {
    let mut p = opening(json!({
        "rig":["simulchip","corroder","corroder"],
        "runner":{"discard":["kyuban","kyuban"]},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},
                   {"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    p.opponent = list(json!({"ice_wall":2}));
    let (chip, kept, spent) = (p.game.rig[0].uid, p.game.rig[1].uid, p.game.rig[2].uid);
    let (spare, target) = (p.game.runner.discard[0].uid, p.game.runner.discard[1].uid);
    let host = p.game.server("rd").unwrap().ice[0].uid;
    let view = p.observe();
    let mut m = p.memory.observed(&view);
    let seat = Seat::new(&view, &m, p.context());
    let physical = |uid| p.game.handle(p.game.piece(uid).unwrap());
    let guard = &seat.server("rd").ice[0];
    let binding = seat
        .heap_installs()
        .into_iter()
        .find(|b| {
            b.sacrifice.is_some_and(|s| s.uid == physical(spent))
                && b.target.uid == physical(target)
                && b.hosts.contains(&guard.uid)
        })
        .expect("the second copies and R&D must be a legal binding");
    let action = binding.action;
    assert_eq!(view.offers[action].card, Some(physical(chip)));
    assert_eq!(
        seat.heap_install(binding.target)
            .unwrap()
            .retiring(binding.sacrifice)
            .space(),
        2
    );
    assert_eq!(view.window, Some("start-window"));
    let mut intent = m.intent.clone();
    intent.choose_heap(&view, binding, guard);
    m.intent = intent;
    p.memory = m;
    p.apply(p.game.actions()[action].clone());
    for _ in 0..12 {
        if p.game.rig.iter().any(|p| p.uid == target) {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            p.pass();
        }
    }
    assert_eq!(p.game.window(), Some("start-window"));
    assert_eq!(i64::from(p.game.runner.clicks), view.runner.clicks);
    assert!(p.game.rig.iter().any(|q| q.uid == kept));
    assert!(p.game.runner.discard.iter().any(|q| q.uid == spent));
    assert!(p.game.runner.discard.iter().any(|q| q.uid == spare));
    assert!(!p.game.runner.discard.iter().any(|q| q.uid == target));
    assert!(
        p.game
            .rig
            .iter()
            .any(|q| q.uid == target && q.host == Some(host))
    );
    p.until_action();
    assert_eq!(p.game.phase, Phase::Action);
    let after = p.observe();
    assert_eq!(after.runner.memory, view.runner.memory);
    assert!(after.offers.iter().any(|a| a.kind == "draw"));
    assert!(
        !after
            .offers
            .iter()
            .any(|a| a.card == view.offers[action].card)
    );
}

#[test]
fn each_counter_and_basic_draw_reward_can_only_be_spent_once() {
    let mut p = access_position(json!({
        "runner":{"credits":0},"rig":["symmetrical_visage",{"id":"liberated_account","counters":{"credit":6}}]
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let (sources, mut bank) = seat.setup_actions();
    let account = p.game.rig[1].uid;
    let mut picks = vec![];
    for (income, expected) in [(false, 1), (true, 5), (false, 5), (true, 7)] {
        let (slot, source) = sources
            .iter()
            .enumerate()
            .find(|(_, s)| {
                let a = &v.offers[s.action];
                if income {
                    a.id == Some(print("liberated_account"))
                } else {
                    a.kind == "draw"
                }
            })
            .unwrap();
        bank.pay(&seat, source, slot).unwrap();
        assert_eq!(bank.credits, expected);
        picks.push((income, expected));
        if expected == 7 {
            assert_eq!(bank.remaining[slot], 0);
        }
    }
    assert_eq!(bank.clicks, 0);
    assert_eq!(bank.grip, 2);
    assert!(v.hand.is_empty());
    for (income, expected) in picks {
        p.choose(|a| {
            if income {
                a.id == Some(print("liberated_account"))
            } else {
                a.kind == "draw"
            }
        });
        settle(&mut p);
        assert_eq!(i64::from(p.game.runner.credits), expected);
    }
    assert!(!p.game.rig.iter().any(|p| p.uid == account));
}

#[test]
fn only_live_authorizations_are_executable_and_later_runs_owe_their_full_click_cost() {
    let p = access_position(json!({
        "corp":{"identity":"jinteki_replicating_perfection"},
        "runner":{"hand":["early_bird","diversion_of_funds","dirty_laundry"]},
        "servers":[{"id":"remote1","root":["napd_contract"]}]
    }));
    inspect(&p, |s| {
        let opening = s.attempts(Stage::Action);
        assert!(!opening.is_empty());
        assert!(
            opening
                .iter()
                .all(|a| a.action.is_some_and(|i| s.view.offers.get(i).is_some())
                    && a.server.id != "remote1")
        );
        let after = s.attempts(Stage::AfterCentral {
            clicks: 1,
            cash: s.credits,
        });
        assert!(
            after
                .iter()
                .any(|a| a.server.id == "remote1" && a.via == Some(print("dirty_laundry")))
        );
        assert!(after.iter().all(|a| a.action.is_none()
            && a.via != Some(print("early_bird"))
            && a.via != Some(print("diversion_of_funds"))));
    });
}

#[test]
fn host_the_income_on_the_passable_layer_and_jack_out_with_enough_for_the_steal() {
    for central in ["hq", "rd"] {
        let mut p = opening(json!({
            "corp":{"identity":"jinteki_replicating_perfection"},
            "runner":{"credits":2,"discard":["kyuban"]},"clicks":2,
            "rig":["yog_0","corroder","simulchip"],
            "servers":[{"id":"remote1","root":["napd_contract"]},
                 {"id":central,"ice":[{"id":"tollbooth","rezzed":true},{"id":"enigma","rezzed":true}]}]
        }));
        p.game.runner.deck.clear();
        p.game.runner.points = p.game.goal - 2;
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.opponent = list(json!({"napd_contract":1,"enigma":1,"tollbooth":1,"hedge_fund":8}));
        let keep = p.game.rig[0].uid;
        let spend = p.game.rig[1].uid;
        let host = p.game.server(central).unwrap().ice[1].uid;
        let program = p.game.runner.discard[0].uid;
        settle(&mut p);
        assert!(p.game.runner.discard.iter().any(|p| p.uid == spend));
        assert!(p.game.rig.iter().any(|p| p.uid == keep));
        assert!(
            p.game
                .rig
                .iter()
                .any(|p| p.uid == program && p.host == Some(host))
        );
        assert_eq!(step(&mut p).server.as_deref(), Some(central));
        assert_eq!(p.game.runner.credits, 4);
        assert_eq!(step(&mut p).server.as_deref(), Some("remote1"));
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn trade_an_exhausted_program_to_buy_the_defense_before_committing_the_run() {
    for power in [0, 2] {
        let mut p = access_position(json!({
            "corp":{"hand":["measured_response"]},
            "runner":{"credits":4,"hand":["cleaver"],"discard":["coalescence","buzzsaw"]},
            "rig":["simulchip","revolver"]
        }));
        p.opponent = list(json!({"measured_response":1}));
        p.game.corp.points = 5;
        p.game.rig[1].power = power;
        p.game.phase = Phase::Response;
        p.game.combine().unwrap();
        assert_eq!(inspect(&p, |s| s.reply_income().is_some()), power == 0);
        if power == 0 {
            let clicks = p.game.runner.clicks;
            assert_eq!(p.step().id, id("simulchip").ok());
            for _ in 0..16 {
                if p.game.runner.credits >= 8 {
                    break;
                }
                if p.game.side == Runner {
                    p.step();
                } else {
                    p.pass();
                }
            }
            assert_eq!(p.game.runner.credits, 8);
            assert_eq!(p.game.runner.clicks, clicks);
            assert!(inspect(&p, |s| s.reply_income().is_none()));
        }
    }
}

#[test]
fn a_spent_account_can_pay_for_its_own_recovery_without_losing_coverage() {
    let mut p = access_position(json!({
        "runner":{"credits":3, "discard":["fermenter"]},
        "rig":["simulchip","corroder","coalescence"]
    }));
    p.game.rig[2].power = 0;
    let account = p.game.rig[2].uid;
    let guard = p.game.rig[1].uid;
    p.game.runner.clicks = 0;
    p.game.phase = Phase::End;
    p.game.rig[0].installed = p.game.serial;
    assert_eq!(p.step().id, id("simulchip").ok());
    for _ in 0..16 {
        if p.game.runner.credits >= 7 {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            p.pass();
        }
    }
    assert_eq!(p.game.runner.credits, 7);
    assert_eq!(p.game.runner.clicks, 0);
    assert!(p.game.rig.iter().any(|q| q.uid == guard));
    assert!(p.game.rig.iter().any(|q| q.uid == account && q.power == 0));
}

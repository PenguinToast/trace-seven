use super::*;
use trace7_live::manual::observation::{AccessKind, OfferKind};

fn id(c: &trace7_live::manual::observation::Card) -> Option<&'static str> {
    c.id.map(|i| i.name())
}

impl Walk {
    fn opponent(&mut self, seat: &Observation) {
        assert_eq!(seat.side, Corp);
        let answer = trace7_ai::decide(
            seat,
            &self.memory,
            trace7_ai::Context {
                level: 0,
                ..Default::default()
            },
        )
        .unwrap();
        self.memory = answer.memory;
        self.play(self.pick(answer.index));
    }
}

#[test]
fn undefended_hq_steal_costs_one_click_and_no_credits() {
    let mut w = Walk::open("firstRun");
    assert_eq!(w.script.mission.as_deref(), Some("theft"));
    for n in 0..w.script.steps.len() {
        let (v, i) = w.cue(n);
        if v.offers[i].kind == "run" {
            assert_eq!(v.offers[i].server.as_deref(), Some("hq"));
            assert!(
                v.servers
                    .iter()
                    .find(|s| s.id == "hq")
                    .unwrap()
                    .ice
                    .is_empty()
            );
        }
        w.submit(w.pick(i)).unwrap();
    }
    let v = w.view(Runner);
    assert_eq!(v["winner"], "runner");
    assert_eq!(v["winCondition"], "missionComplete");
    assert_eq!(v["runner"]["scored"][0]["id"], "offworld_office");
    assert_eq!(v["runner"]["points"], 2);
    assert_eq!(v["runner"]["credits"], 5);
    assert_eq!(v["runner"]["clicks"], 3);
    assert_eq!(v["rig"], json!([]));
}

#[test]
fn failed_probe_reveals_the_barrier_before_drawing_cleaver_and_stealing_twice() {
    let mut w = Walk::open("runnerIntro");
    let mut points = vec![];
    for n in 0..w.script.steps.len() {
        let (v, i) = w.cue(n);
        let a = &v.offers[i];
        if v.phase == "access" {
            points.push(v.runner.points);
        }
        if v.side == Corp && a.kind == "play" {
            assert_eq!(print(a), Some("palisade"));
            let server = v
                .servers
                .iter()
                .find(|s| Some(&s.id) == a.server.as_ref())
                .unwrap();
            assert!(server.ice.is_empty());
            if server.id == "archives" {
                assert_eq!(v.turn, 2);
                assert_eq!(id(&v.corp.discard[0]), Some("superconducting_hub"));
            }
        }
        let draw = v.side == Runner && a.kind == "draw";
        if draw {
            assert!(!v.hand.iter().any(|c| id(c) == Some("cleaver")));
        }
        if v.side == Runner && a.kind == "play" && print(a) == Some("cleaver") {
            assert_eq!(
                id(&v.servers.iter().find(|s| s.id == "hq").unwrap().ice[0]),
                Some("palisade")
            );
            assert!(v.run.is_none());
            assert_eq!((v.runner.points, v.runner.clicks), (0, 2));
            assert_eq!(w.view(Runner)["mission"]["progress"], json!([0]));
        }
        let after = w.submit(w.pick(i)).unwrap();
        if draw {
            assert!(has(&after["runner"]["hand"], "cleaver"));
        }
    }
    assert_eq!(points, [0, 2]);
    let v = w.view(Runner);
    assert_eq!(v["winner"], "runner");
    assert_eq!(v["winCondition"], "missionComplete");
    let scored = v["runner"]["scored"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(scored, ["offworld_office", "superconducting_hub"]);
    assert_eq!(v["runner"]["points"], 3);
    assert_eq!(v["runner"]["credits"], 0);
    assert_eq!(v["corp"]["credits"], 2);
    assert_eq!(v["mission"]["progress"], json!([2]));
}

#[test]
fn the_hq_trace_lesson_spends_bad_publicity_and_leaves_two_clicks_to_clear_tags() {
    for accept in [true, false] {
        let mut w = Walk::open("runnerTrace");
        assert!(w.script.swap.is_some());
        let mut tags = vec![];
        for (n, step) in w.script.steps.iter().enumerate() {
            let (v, mut i) = w.cue(n);
            if !accept && v.focus.as_ref().and_then(id) == Some("zahya_sadeghi_versatile_smuggler")
            {
                i = v.offers.iter().position(|a| step.accepts(&v, a)).unwrap();
            }
            let a = &v.offers[i];
            let view = w.submit(w.pick(i)).unwrap();
            let runner = &view["runner"];
            let now = runner["tags"].as_i64().unwrap_or(0);
            if now != v.runner.tags {
                tags.push(now);
            }
            match a.kind {
                OfferKind::Run => {
                    assert_eq!(view["corp"]["badPub"], 1);
                    assert_eq!(view["run"]["credits"], 1);
                    assert_eq!(runner["credits"], 5);
                }
                OfferKind::DynamicAbility => {
                    assert_eq!(view["run"]["credits"], 0);
                    assert_eq!(runner["credits"], 4);
                    assert_eq!(runner["tags"], 1);
                }
                OfferKind::RemoveTag => {
                    assert_eq!(runner["clicks"], v.runner.clicks - 1);
                    assert_eq!(runner["credits"], v.runner.credits - 2);
                }
                _ if a.access == Some(AccessKind::Steal) => {
                    assert_eq!(runner["scored"][0]["id"], "tomorrows_headline");
                    assert_eq!(runner["tags"], 2);
                    assert_eq!(runner["clicks"], 2);
                }
                _ => {}
            }
        }
        assert_eq!(tags, [1, 2, 1, 0]);
        let v = w.view(Runner);
        assert_eq!(v["mission"]["progress"], json!([2, 1, 0]));
        assert_eq!(v["winner"], "runner");
        assert_eq!(v["winCondition"], "missionComplete");
        assert_eq!(v["runner"]["credits"], i32::from(accept));
    }
}

#[test]
fn guided_discards_protect_each_required_breaker_across_every_pair_of_copies() {
    let mut wins = 0;
    for first in 0..7 {
        'pair: for second in first + 1..7 {
            let mut w = Walk::open("runnerBreakers");
            assert_eq!(w.script.mission.as_deref(), Some("receipt"));
            let mut breaks = vec![];
            for (n, step) in w.script.steps.iter().enumerate() {
                let (v, i) = w.cue(n);
                let a = &v.offers[i];
                if !step.keep.is_empty() {
                    assert_eq!(
                        w.game.trusted_game().discard_count(&w.game.menu(v.side)[i]),
                        Some(2)
                    );
                    assert_eq!(v.hand.len(), 7);
                    let ids = [first, second].map(|j| v.hand[j].uid.clone());
                    let choice = Choice::planned(
                        &w.game,
                        w.game.trusted_game().side,
                        i,
                        crate::native::matches::plan::Plan::Discards(ids.into()),
                    )
                    .unwrap();
                    let both = id(&v.hand[first]) == id(&v.hand[second])
                        && matches!(id(&v.hand[first]), Some("carmen" | "unity"));
                    let before = w.game.revision();
                    let submitted = w.submit(choice);
                    if both {
                        assert!(submitted.is_err());
                        assert_eq!(w.game.revision(), before);
                        assert_eq!(w.seat().hand, v.hand);
                        continue 'pair;
                    }
                    submitted.unwrap();
                } else {
                    if a.auto_break {
                        let ice = v.run.as_ref().unwrap().ice.as_ref().unwrap();
                        breaks.push((print(a).unwrap(), id(ice).unwrap()));
                    }
                    w.submit(w.pick(i)).unwrap();
                }
            }
            assert_eq!(breaks, [("carmen", "tithe"), ("cleaver", "palisade")]);
            let v = w.view(Runner);
            assert_eq!(v["winner"], "runner");
            assert_eq!(v["runner"]["credits"], 0);
            let hand = &v["runner"]["hand"];
            assert_eq!(hand.as_array().unwrap().len(), 4);
            assert!(has(hand, "unity"));
            wins += 1;
        }
    }
    assert_eq!(wins, 19);
}

fn learn_terms(use_conduit: bool) -> Walk {
    let mut w = Walk::open("runnerTerms");
    let mut accesses = 0;
    for (n, step) in w.script.steps.iter().enumerate() {
        let (v, mut i) = w.cue(n);
        if v.phase == "access" {
            let run = v.run.as_ref().unwrap();
            assert_eq!(
                run.source.map(|p| p.name()),
                use_conduit.then_some("conduit")
            );
            accesses += 1;
        }
        if use_conduit && step.allow.is_some() {
            i = v.offers.iter().position(|a| step.accepts(&v, a)).unwrap();
        }
        w.submit(w.pick(i)).unwrap();
    }
    assert_eq!(accesses, 1);
    let v = w.seat();
    assert_eq!(v.turn, 2);
    assert_eq!(v.side, Runner);
    assert_eq!(v.phase, "action");
    assert_eq!((v.runner.clicks, v.runner.credits), (4, 0));
    assert!(v.run.is_none());
    assert_eq!(
        v.rig
            .iter()
            .find(|c| id(c) == Some("conduit"))
            .unwrap()
            .counters
            .virus,
        i64::from(!use_conduit)
    );
    let view = w.view(Runner);
    assert!(view.get("winner").is_none());
    assert_eq!(view["mission"]["progress"], json!([1, 0]));
    w
}

#[test]
fn funding_conduit_adds_an_access_each_round_until_the_third_breach() {
    let mut w = learn_terms(false);
    let mut accesses = [1, 0, 0];
    for _ in 0..60 {
        if w.game.trusted_game().winner.is_some() {
            break;
        }
        let v = w.seat();
        if v.side == Corp {
            w.opponent(&v);
            continue;
        }
        if v.phase == "access" {
            accesses[(v.turn - 1) as usize] += 1;
        }
        let done = w.view(Runner)["mission"]["progress"][1] == 1;
        let by = |kind: &str| v.offers.iter().position(|a| a.kind == kind);
        let run = v
            .offers
            .iter()
            .position(|a| a.kind == "ability" && print(a) == Some("conduit"));
        let index = by("credit")
            .filter(|_| done)
            .or_else(|| by("dynamic-ability"))
            .or_else(|| by("continue"))
            .or_else(|| {
                if v.runner.credits < 2 {
                    by("credit")
                } else {
                    run
                }
            })
            .or_else(|| by("end-turn"))
            .or_else(|| v.offers.iter().position(|a| a.answer == Some(true)))
            .unwrap_or(0);
        w.play(w.pick(index));
    }
    let v = w.view(Runner);
    assert_eq!(accesses, [1, 2, 3]);
    assert_eq!(v["turn"], 3);
    assert_eq!(v["winCondition"], "missionComplete");
    assert_eq!(v["runner"]["scored"][0]["id"], "offworld_office");
}

#[test]
fn declining_the_counter_leaves_one_access_on_the_next_basic_rd_run() {
    let mut w = learn_terms(true);
    let mut accessed = 0;
    let mut path = vec![];
    for _ in 0..20 {
        let v = w.seat();
        if v.phase == "access" {
            accessed += 1;
        }
        let recommendation = trace7_ai::decide(
            &v,
            &trace7_ai::Memory::default(),
            trace7_ai::Context {
                level: 2,
                practice: true,
                ..Default::default()
            },
        )
        .unwrap()
        .index;
        let action = &v.offers[recommendation];
        path.push((
            v.turn,
            v.phase,
            v.runner.credits,
            v.runner.clicks,
            action.kind,
            action.server.clone(),
            print(action),
        ));
        let mut i = recommendation;
        if v.phase == "action" {
            if w.view(Runner)["mission"]["progress"][1] == 1 {
                assert_eq!(accessed, 1);
                assert!(v.offers.iter().any(|a| a.kind == "credit"));
                return;
            }
            if action.kind == "ability" && print(action) == Some("conduit") {
                i = v
                    .offers
                    .iter()
                    .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
                    .unwrap();
            }
            if v.runner.credits == 2 {
                assert_eq!(v.offers[i].kind, "run");
                assert_eq!(v.offers[i].server.as_deref(), Some("rd"));
            }
        }
        w.play(w.pick(i));
    }
    panic!("No second R&D breach: {path:?}");
}

#[test]
fn starter_remote_attack_can_draw_to_safety_and_still_afford_a_steal() {
    let mut w = Walk::open("runnerGame");
    for n in 0..w.script.steps.len() {
        let (v, i) = w.cue(n);
        let a = &v.offers[i];
        if a.kind == "run" && v.turn == 1 {
            let remote = v.servers.iter().find(|s| s.id == "remote1").unwrap();
            assert_eq!(remote.root[0].id, None);
        }
        if v.phase == "access" {
            assert_eq!(
                (v.runner.clicks, v.runner.credits, v.corp.credits),
                (0, 3, 6)
            );
            assert_eq!(v.focus.as_ref().and_then(id), Some("nico_campaign"));
            assert_eq!(a.access, Some(AccessKind::Trash));
            assert_eq!(trace7_ai::choose(&v, 2).unwrap(), i);
        }
        w.submit(w.pick(i)).unwrap();
    }
    let v = w.seat();
    assert_eq!((v.side, v.turn), (Runner, 2));
    assert!(v.mission.is_none());
    assert!(w.game.trusted_game().winner.is_none());
    assert_eq!(
        (v.runner.hand_size, v.runner.credits, v.runner.clicks),
        (2, 3, 2)
    );
    let remote = v.servers.iter().find(|s| s.id == "remote1").unwrap();
    assert_eq!(remote.root[0].id, None);
    assert_eq!(remote.root[0].counters.advancement, 1);
    assert_eq!(id(&remote.ice[0]), Some("palisade"));
    assert!(
        v.servers
            .iter()
            .find(|s| s.id == "rd")
            .unwrap()
            .ice
            .is_empty()
    );
    assert!(
        v.corp
            .discard
            .iter()
            .any(|c| id(c) == Some("nico_campaign"))
    );
    for kind in ["draw", "run", "dynamic-ability", "continue", "choice"] {
        let mut here = w.seat();
        if here.side == Corp {
            w.opponent(&here);
            here = w.seat();
        }
        let i = here
            .offers
            .iter()
            .position(|a| {
                a.kind == kind
                    && (kind != "run" || a.server.as_deref() == Some("remote1"))
                    && (kind != "choice" || a.access == Some(AccessKind::Steal))
            })
            .unwrap_or_else(|| panic!("No {kind} at {}", here.phase));
        w.play(w.pick(i));
    }
    let after = w.seat();
    assert_eq!(
        (
            after.runner.hand_size,
            after.runner.credits,
            after.runner.points,
            after.runner.goal
        ),
        (3, 0, 2, 6)
    );
    assert!(w.game.trusted_game().winner.is_none());
}

#[test]
fn only_the_corp_can_distinguish_a_twice_advanced_trap_from_an_agenda() {
    for grip in [3, 4] {
        let mut hidden = None;
        for card in ["urtica_cipher", "offworld_office"] {
            let g=ManualMatch::from_puzzle(&json!({
                "id":"concealed","side":"runner","clicks":4,"target":{"kind":"points"},
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":vec!["sure_gamble";grip]},
                "servers":[{"id":"remote1","root":[{"id":card,"counters":{"advancement":2}}]}]
            })).unwrap();
            let own = board::view(&g, Corp);
            let remote = &site(&own, "remote1")["root"][0];
            assert_eq!(remote["id"], card);
            assert_eq!(remote["counters"]["advancement"], 2);
            let runner = board::view(&g, Runner);
            let root = &site(&runner, "remote1")["root"][0];
            assert!(root.get("id").is_none());
            assert_eq!(root["counters"]["advancement"], 2);
            assert_eq!(runner["runner"]["hand"].as_array().unwrap().len(), grip);
            let mut public = root.clone();
            public.as_object_mut().unwrap().remove("uid");
            if let Some(trap) = hidden {
                assert_eq!(trap, public);
            }
            hidden = Some(public);
        }
    }
}

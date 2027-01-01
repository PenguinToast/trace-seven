//! Real repeated encounters. The two private memories are advanced only
//! for their respective seats, even if the pilot changes within a window.
use super::*;
use crate::{ARCHITECT, Context, Memory, decide, tests::pilot::Pilot};
use serde_json::json;
use trace7_rules::observation::{OfferKind, PickPurpose};
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    id,
};

fn resolve(p: &mut Pilot, mut inspect: impl FnMut(&Observation, &Offer)) {
    let restored =
        serde_json::from_value(json!({"turn":p.game.turn,"optionalVisits":[42]})).unwrap();
    let mut memory = [restored, Memory::default()];
    for _ in 0..400 {
        if p.game.winner.is_some() || p.game.phase == Phase::Action && p.game.run.is_none() {
            return;
        }
        let v = p.observe();
        let slot = usize::from(v.side == Runner);
        let next = decide(
            &v,
            &memory[slot],
            Context {
                level: ARCHITECT,
                practice: true,
                ..Default::default()
            },
        )
        .unwrap();
        // Retain Project Atlas for the subsequent access. All other
        // decisions are chosen by the actual acting pilot.
        let wanted = if v.side == Runner && v.phase == "choice" {
            p.game
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .find(|c| c.id.name() == "ganked")
                .and_then(|c| {
                    let handle = p.game.handle(c);
                    v.offers
                        .iter()
                        .position(|o| o.card.as_ref() == Some(&handle))
                })
        } else {
            None
        };
        let i = wanted.unwrap_or(next.index);
        inspect(&v, &v.offers[i]);
        p.apply(p.game.actions()[i].clone());
        if wanted.is_none() {
            memory[slot] = if v.side == Corp {
                serde_json::from_slice(&serde_json::to_vec(&next.memory).unwrap()).unwrap()
            } else {
                next.memory
            };
        }
    }
    panic!("optional cycle did not terminate at {:?}", p.game.actions())
}

#[test]
fn repeating_a_free_reveal_can_pass_once_the_title_is_already_protected() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"hyoubu_institute_absolute_clarity","credits":1,
            "deck":vec!["hedge_fund";8],"hand":["domestic_sleepers"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":0,"deck":vec!["sure_gamble";8]},
        "servers":[{"id":"remote1","root":[{"id":"lakshmi_smartfabrics","rezzed":true}]}]
    }));
    p.until_action();
    p.apply(Action::Run("hq".into()));
    if p.game.side == Runner {
        p.pass();
    }
    let mut guard = LoopGuard::default();
    for visit in 0..=3 {
        let v = p.observe();
        assert_eq!(v.side, Corp);
        let ability = v
            .offers
            .iter()
            .position(|o| o.kind == OfferKind::Ability)
            .unwrap();
        let pass = v
            .offers
            .iter()
            .position(|o| o.kind == OfferKind::Continue)
            .unwrap();
        assert_eq!(v.corp.credits, if visit == 0 { 1 } else { 2 });
        let allowed = guard.allowed(&v);
        assert!(allowed[pass]);
        assert_eq!(allowed[ability], visit < 3);
        assert_eq!(guard.redirect(&v, ability), (visit == 3).then_some(pass));
        if visit == 3 {
            p.pass();
            let next = p.observe();
            assert_eq!(next.side, Runner);
            assert_eq!(
                next.runner.steal_limits.denied,
                [id("domestic_sleepers").unwrap()]
            );
            break;
        }
        guard.record(&v, ability);
        p.apply(p.game.actions()[ability].clone());
        let selection = p.observe();
        assert_eq!(selection.offers.len(), 1);
        assert_eq!(guard.redirect(&selection, 0), None);
        guard.record(&selection, 0);
        p.apply(p.game.actions()[0].clone());
        guard = serde_json::from_value(serde_json::to_value(guard).unwrap()).unwrap();
    }
}

#[test]
fn repeated_mind_game_redirects_end_when_herald_refunds_both_bids() {
    use trace7_rules::corp_extra::orders::Choice::MoveTo;

    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":1,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":0,"deck":vec!["sure_gamble";8]},
        "servers":[
            {"id":"rd","ice":[{"id":"mind_game","rezzed":true}]},
            {"id":"hq","ice":[{"id":"mind_game","rezzed":true},{"id":"herald","rezzed":true}]}
        ]
    }));
    p.until_action();
    p.apply(Action::Run("rd".into()));
    let mut guard = LoopGuard::default();
    let mut bids = 0;
    for _ in 0..120 {
        if p.game.run.is_none() {
            break;
        }
        let v = p.observe();
        let menu = p.game.actions();
        let index = |a| menu.iter().position(|o| *o == a).unwrap();
        let site = v.run.as_ref().unwrap().server.as_str();
        let destination = if site == "rd" { "hq" } else { "rd" };
        let redirect = Action::CorpChoice(MoveTo(destination.into()));
        let selected = if let Some(psi) = &v.psi {
            let zero = index(Action::Bid(0));
            if v.side == Runner {
                zero
            } else {
                // The first redirect makes jacking out unaffordable. Every
                // subsequent HQ visit offers the same two funded bids.
                assert_eq!(site, if bids % 2 == 0 { "rd" } else { "hq" });
                assert_eq!(psi.available, [if site == "rd" { 1 } else { 2 }, 0]);
                bids += 1;
                let repeated = bids == 6;
                let allowed = guard.allowed(&v);
                for (i, legal) in allowed.iter().enumerate() {
                    let avoid = repeated && i != zero;
                    assert_eq!(*legal, !avoid, "bid {bids}: {menu:?}");
                    assert_eq!(guard.redirect(&v, i), avoid.then_some(zero));
                }
                let one = index(Action::Bid(1));
                if repeated {
                    let mut funded = p.game.clone();
                    funded.runner.credits = 1;
                    let changed = funded.observe(Corp, &funded.actions()).unwrap();
                    assert_eq!(changed.psi.as_ref().unwrap().available, [2, 1]);
                    assert!(guard.allowed(&changed).into_iter().all(|ok| ok));
                    assert_eq!(guard.redirect(&changed, one), None);
                }
                guard.redirect(&v, one).unwrap_or(one)
            }
        } else if menu.contains(&redirect) {
            index(redirect)
        } else if menu.contains(&Action::Answer(false)) {
            index(Action::Answer(false))
        } else {
            index(Action::Continue)
        };
        if v.side == Corp {
            guard.record(&v, selected);
            guard = serde_json::from_slice(&serde_json::to_vec(&guard).unwrap()).unwrap();
        }
        p.apply(menu[selected].clone());
    }
    assert_eq!(bids, 6);
    assert!(p.game.run.is_none());
    assert!(
        p.game
            .this_turn
            .successful
            .servers()
            .iter()
            .any(|s| s == "hq")
    );
}

#[test]
fn repeated_inward_installs_decline_only_the_recycled_ice() {
    use Action::{Answer, Continue, Encounter, Select};
    use trace7_rules::run::Choice::{Decline, InstallIce};

    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":vec!["hedge_fund";8],
            "discard":[{"id":"loki","faceup":true},{"id":"eli_1_0","faceup":true}]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":3,"deck":vec!["sure_gamble";8]},
        "servers":[
            {"id":"rd","ice":[{"id":"loki","rezzed":true}]},
            {"id":"hq","ice":[{"id":"howler","rezzed":true}]}
        ]
    }));
    p.until_action();
    let howler = p.game.server("hq").unwrap().ice[0].uid;
    p.apply(Action::Run("rd".into()));
    let mut guard = LoopGuard::default();
    let mut visits = 0;
    let mut last = None;
    for _ in 0..120 {
        if p.game.run.is_none() {
            break;
        }
        let mut menu = p.game.actions();
        if visits == 3 {
            menu.reverse();
        }
        let v = p.game.observe(p.game.side, &menu).unwrap();
        let index = |a| menu.iter().position(|o| *o == a).unwrap();
        let selected = if menu.iter().any(|a| matches!(a, Encounter(InstallIce(_)))) {
            // Uniqueness trashes the old Loki when its successor rezzes.
            // Both the firing ice and the installation offer change handles.
            let ice = v.run.as_ref().unwrap().ice.as_ref().unwrap();
            assert!(ice.subs[0].fired);
            if let Some(previous) = last.replace(ice.uid.clone()) {
                assert_ne!(previous, ice.uid);
            }
            let archived = &p.game.corp.discard;
            let install = |print| {
                let uid = archived.iter().find(|c| c.id.name() == print).unwrap().uid;
                index(Encounter(InstallIce(uid)))
            };
            let again = install("loki");
            let other = install("eli_1_0");
            let decline = index(Encounter(Decline));
            visits += 1;
            let stop = visits == 4;
            let allowed = guard.allowed(&v);
            assert!(allowed[other] && allowed[decline]);
            assert_eq!(allowed[again], !stop, "visit {visits}");
            assert_eq!(guard.redirect(&v, again), stop.then_some(decline));
            if stop {
                let mut changed = p.game.clone();
                changed.runner.credits -= 1;
                let progress = changed.observe(Corp, &menu).unwrap();
                assert!(guard.allowed(&progress)[again]);
                assert_eq!(guard.redirect(&progress, again), None);
            }
            guard.redirect(&v, again).unwrap_or(again)
        } else {
            // Decline voluntary replacement. Once the install is declined
            // instead, the remaining printed row can end the run.
            let choice = [Select(howler), Answer(false), Continue]
                .into_iter()
                .find(|a| menu.contains(a))
                .unwrap_or_else(|| panic!("{menu:?}"));
            index(choice)
        };
        // Start tracking after the first install, with both copies now
        // cycling through the same zones under the same conditions.
        if v.side == Corp && visits > 1 {
            guard.record(&v, selected);
            guard = serde_json::from_slice(&serde_json::to_vec(&guard).unwrap()).unwrap();
        }
        p.apply(menu[selected].clone());
    }
    assert_eq!(visits, 4);
    assert!(p.game.run.is_none());
}

#[test]
fn portal_resets_recognize_the_same_facedown_install_on_another_server() {
    // Crick can replace an asset with a copy from Archives on every lap.
    // Errand Boy and Negotiator together pay for the next Cell Portal.
    // Either seat can be the only bot. Force the other seat to keep going.
    for bot in [Corp, Runner] {
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,
                "deck":vec!["hedge_fund";8],"discard":[{"id":"museum_of_history","faceup":false}]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":0,
                "deck":vec!["sure_gamble";8],"hand":["diesel"]},
            "servers":[
                {"id":"rd","ice":[{"id":"cell_portal"},{"id":"negotiator","rezzed":true},
                    {"id":"crick","rezzed":true},{"id":"errand_boy","rezzed":true}]},
                {"id":"remote1","root":["museum_of_history"]}
            ]
        }));
        p.until_action();
        p.apply(Action::Run("rd".into()));
        let mut guard = LoopGuard::default();
        let mut visits = 0;
        let mut previous = None;
        for _ in 0..200 {
            let v = p.observe();
            let index = |kind| v.offers.iter().position(|o| o.kind == kind);
            let reset = v.offers.iter().position(|o| {
                restarts(&v, o) && (o.kind == OfferKind::Rez || o.answer == Some(false))
            });
            let selected = if let Some(i) = reset {
                if v.side == bot {
                    visits += 1;
                    let root = &v.servers.iter().find(|s| s.id == "remote1").unwrap().root[0];
                    assert_eq!(root.id.is_some(), bot == Corp);
                    assert!(previous.replace(root.uid.clone()).as_ref() != Some(&root.uid));
                    let leave = guard.redirect(&v, i);
                    assert_eq!(leave.is_some(), visits == if bot == Corp { 3 } else { 2 });
                    assert_eq!(guard.allowed(&v)[i], leave.is_none());
                    if let Some(stop) = leave {
                        assert!(guard.allowed(&v)[stop]);
                        if bot == Corp {
                            assert_eq!(v.offers[stop].kind, "continue");
                        } else {
                            assert_eq!(v.offers[stop].answer, Some(true));
                        }
                        let mut spent = v.clone();
                        spent.runner.hand_size -= 1;
                        assert_eq!(guard.redirect(&spent, i), None);
                        break;
                    }
                }
                i
            } else {
                v.offers
                    .iter()
                    .position(|o| o.server.as_deref() == Some("remote1"))
                    .or_else(|| index("select"))
                    .or_else(|| index("continue"))
                    .unwrap_or(0)
            };
            if v.side == bot {
                guard.record(&v, selected);
                guard = serde_json::from_value(json!(guard)).unwrap();
            }
            p.apply(p.game.actions()[selected].clone());
        }
        assert_eq!(visits, if bot == Corp { 3 } else { 2 });
    }
}

#[test]
fn portal_repetitions_stop_on_sustainable_income_but_continue_for_a_funded_break() {
    for income in [None, Some("compromised_employee"), Some("ice_analyzer")] {
        for route in ["drain", "reset", "locked", "breaker", "tags"] {
            if route == "breaker" && income != Some("compromised_employee")
                || route == "tags" && income.is_some()
            {
                continue;
            }
            let mut ice = vec![json!({"id":"cell_portal","rezzed":false})];
            if route != "drain" {
                ice.push(json!({"id":"errand_boy","rezzed":true}));
            }
            if route == "tags" {
                ice.push(json!({"id":"virtual_service_agent","rezzed":true}));
            }
            if route == "locked" {
                ice.push(json!({"id":"whirlpool","rezzed":true}));
            }
            let mut rig: Vec<_> = income.into_iter().collect();
            if route == "breaker" {
                rig.push("gordian_blade");
            }
            let mut p = Pilot::open(json!({
                "side":"runner","clicks":4,"rig":rig,
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":15,"deck":vec!["hedge_fund";8]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":3,"deck":vec!["sure_gamble";8],"hand":vec!["diesel";4]},
                "servers":[{"id":"rd","ice":ice,"root":[{"id":"akitaro_watanabe","rezzed":true}]}]
            }));
            p.until_action();
            p.apply(Action::Run("rd".into()));
            let mut rezzes = 0;
            resolve(&mut p, |_, o| {
                if o.kind == OfferKind::Rez {
                    rezzes += 1;
                    assert!(rezzes <= 5, "{income:?} {route}");
                }
            });
            let g = &p.game;
            let want = match route {
                "drain" => 5,
                "tags" => {
                    assert_eq!(g.runner.credits, 0);
                    assert_eq!(g.runner.tags, 4);
                    4
                }
                _ if income == Some("compromised_employee") => 3,
                _ => 2,
            };
            assert_eq!(rezzes, want, "{route} {income:?}");
            if income == Some("ice_analyzer") {
                assert_eq!(g.rig[0].credits, rezzes);
            }
            assert_eq!(
                !g.this_turn.successful.is_empty(),
                !matches!(route, "reset" | "tags"),
                "{route} {income:?}"
            );
            if route == "drain" {
                assert_eq!(g.corp.credits, 0);
            }
            if route == "breaker" {
                assert_eq!(g.runner.credits, 0);
            }
        }
    }
}

#[test]
fn growing_power_and_virus_rewards_do_not_keep_reopening_the_same_access() {
    use Action::{Answer, Continue, Encounter, Select};
    use trace7_rules::run::Choice::{Central, Decline, Root, Steal};

    for advance in [false, true] {
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":4,"rig":["gravedigger"],
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "deck":vec!["hedge_fund";8],"hand":["project_atlas"],
                "discard":[{"id":"ipo","faceup":true}]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":1,
                "deck":vec!["sure_gamble";12],"hand":["raindrops_cut_stone"]},
            "servers":[{"id":"hq","root":["ganked"],"ice":[{"id":"drafter","rezzed":true}]}]
        }));
        p.until_action();
        let hq = p.game.server("hq").unwrap();
        let drafter = hq.ice[0].uid;
        let trap = hq.root[0].uid;
        let operation = p.game.corp.discard[0].uid;
        p.apply(Action::Play {
            uid: p.game.runner.hand[0].uid,
            cost: 1,
        });
        p.choose(|o| o.mode.as_deref() == Some("hq"));
        let mut guard = LoopGuard::default();
        let mut visits = 0;
        let mut last = None;
        for _ in 0..100 {
            let v = p.observe();
            let menu = p.game.actions();
            let index = |a| menu.iter().position(|o| *o == a).unwrap();
            let selected = if let Some(yes) = v.offers.iter().position(|o| {
                o.pick_purpose == Some(PickPurpose::IncludeInBreach) && o.answer == Some(true)
            }) {
                assert_eq!(v.side, Runner);
                let no = index(Answer(false));
                visits += 1;
                let root = &v.servers.iter().find(|s| s.id == "hq").unwrap().root[0];
                let event = v
                    .runner
                    .other
                    .iter()
                    .find(|p| p.id == id("raindrops_cut_stone").ok())
                    .unwrap();
                let power = event.counters.power;
                assert_eq!(v.rig[0].counters.virus, visits);
                if let Some((handle, prior)) = last.replace((root.uid.clone(), power)) {
                    assert_ne!(handle, root.uid);
                    assert_eq!(power, prior + 2);
                }
                let moved = advance && visits == 3;
                assert_eq!(v.corp.hand_size, 1 + usize::from(moved));
                let stop = visits == 3 && !moved;
                let allowed = guard.allowed(&v);
                assert!(allowed[no]);
                assert_eq!(guard.redirect(&v, no), None);
                assert_eq!(allowed[yes], !stop, "visit {visits}, moved {moved}");
                assert_eq!(guard.redirect(&v, yes), stop.then_some(no));
                if stop {
                    // A cost on one card still matters even if the event
                    // continues to gain power on every encounter.
                    let mut spent = v.clone();
                    spent.rig[0].counters.virus = 0;
                    assert_eq!(guard.redirect(&spent, yes), None);
                }
                if moved {
                    break;
                }
                guard.redirect(&v, yes).unwrap_or(yes)
            } else {
                // Drafter normally returns Ganked to HQ and reinstalls it.
                // It can also keep IPO and install Ganked from Archives.
                let recover = if advance && visits == 2 {
                    operation
                } else {
                    trap
                };
                let action = [
                    Encounter(Root(trap)),
                    Select(drafter),
                    Select(recover),
                    Select(trap),
                    Action::Install {
                        uid: trap,
                        server: Some("hq".into()),
                        cost: 0,
                    },
                    Encounter(Central),
                    Encounter(Steal),
                    Answer(false),
                    Encounter(Decline),
                    Continue,
                ]
                .into_iter()
                .find(|a| menu.contains(a))
                .unwrap_or_else(|| panic!("{menu:?}"));
                index(action)
            };
            if v.side == Runner {
                guard.record(&v, selected);
                guard = serde_json::from_slice(&serde_json::to_vec(&guard).unwrap()).unwrap();
            }
            p.apply(menu[selected].clone());
            if !p.game.runner.scored.is_empty() {
                break;
            }
        }
        assert_eq!(visits, 3);
        if !advance {
            assert_eq!(p.game.runner.scored[0].id.name(), "project_atlas");
        }
    }
}

#[test]
fn repeated_access_ignores_reinstalled_handles_and_rewards_but_still_pursues_lethal_damage() {
    for damage in [false, true] {
        for reward in [
            None,
            Some("yakov_erikovich_avdakov"),
            Some("alix_t4lb07"),
            Some("gravedigger"),
        ] {
            let yakov = reward == Some("yakov_erikovich_avdakov");
            let mut rig = vec![];
            let mut root = vec![json!("project_atlas")];
            let mut servers = vec![];
            if reward == Some("gravedigger") {
                rig.push("gravedigger");
            } else if let Some(name) = reward {
                let bonus = json!({"id":name,"rezzed":true});
                if yakov {
                    root.push(bonus);
                } else {
                    servers.push(json!({"id":"remote2","root":[bonus]}));
                }
            }
            root.push(json!("ganked"));
            servers.insert(
                0,
                json!({"id":"remote1","root":root,"ice":[{"id":"drafter","rezzed":true}]}),
            );
            let identity = if yakov {
                "cerebral_imaging_infinite_frontiers"
            } else {
                "haas_bioroid_precision_design"
            };
            let scored = if damage {
                vec![json!({"id":"project_kusanagi","counters":{"agenda":1}})]
            } else {
                vec![]
            };
            let mut p = Pilot::open(json!({
                "side":"runner","clicks":4,"servers":servers,"rig":rig,
                "corp":{"identity":identity,"credits":30,"deck":vec!["hedge_fund";8],"scored":scored},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":0,"deck":vec!["sure_gamble";8],"hand":vec!["diesel";4]}
            }));
            p.until_action();
            // Start the fixture already inside the protecting ice. Its
            // first forced encounter should be caused by the upgrade.
            let site = p
                .game
                .servers
                .iter()
                .position(|s| s.id == "remote1")
                .unwrap();
            // put() in the source registration installs this upgrade now.
            // Its first and all subsequent installations share that turn.
            p.game.servers[site].root.last_mut().unwrap().installed = p.game.serial;
            let ice = std::mem::take(&mut p.game.servers[site].ice);
            p.apply(Action::Run("remote1".into()));
            p.game.servers[site].ice = ice;
            if damage {
                for _ in 0..12 {
                    let v = p.observe();
                    if let Some(i) = v
                        .offers
                        .iter()
                        .position(|o| o.id == id("project_kusanagi").ok())
                    {
                        p.apply(p.game.actions()[i].clone());
                        // With one legal target the engine can commit
                        // it immediately, before returning to priority.
                        if p.observe()
                            .offers
                            .iter()
                            .any(|o| o.id == id("drafter").ok())
                        {
                            p.choose(|o| o.id == id("drafter").ok());
                        }
                        break;
                    }
                    p.pass();
                }
                assert_eq!(p.game.corp.scored[0].agenda, 0);
            }
            // Start the pilots at the breach, as the source case does.
            // Neither seat has a pre-breach action in that fixture.
            for _ in 0..16 {
                if p.observe()
                    .offers
                    .iter()
                    .any(|a| a.pick_purpose == Some(PickPurpose::Access))
                {
                    break;
                }
                p.pass();
            }
            let mut count = 0;
            resolve(&mut p, |v, o| {
                if v.side == Corp && o.id == id("drafter").ok() {
                    count += 1;
                    assert!(count <= 5);
                }
            });
            assert_eq!(
                count,
                if damage { 5 } else { 2 },
                "{reward:?} damage {damage}"
            );
            if yakov {
                assert_eq!(p.game.corp.credits - 30, 2 * count);
            }
            if reward == Some("alix_t4lb07") {
                assert_eq!(p.game.server("remote2").unwrap().root[0].power, count);
            }
            if reward == Some("gravedigger") {
                assert_eq!(p.game.rig[0].virus, count);
            }
            if damage {
                assert_eq!(p.game.winner, Some(Corp));
            } else {
                assert!(
                    p.game
                        .runner
                        .scored
                        .iter()
                        .any(|p| p.id.name() == "project_atlas")
                );
            }
        }
    }
}

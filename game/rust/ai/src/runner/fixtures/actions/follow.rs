//! Consecutive choices across public windows and interrupted resolutions.
use super::*;
use trace7_rules::Side::Corp;

#[test]
fn move_the_affordable_gate_to_rd_and_decline_reversing_on_the_next_score() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "runner":{"identity":"tao_salonga_telepresence_magician"},
            "rig":["unity","conduit"],
            "servers":[{"id":"rd","ice":["palisade"]},{"id":"hq","ice":["whitespace"]},
                {"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]},
                {"id":"remote2","root":[{"id":"offworld_office","counters":{"advancement":4}}]}]
        }),
    );
    let [wall, gate] = ["rd", "hq"].map(|s| {
        let ice = &p.game.server(s).unwrap().ice[0];
        assert!(ice.rezzed);
        ice.uid
    });
    assert_eq!(p.game.rig.len(), 2);
    p.game.side = Corp;
    p.game.active = Corp;
    for lane in ["remote1", "remote2"] {
        let agenda = p.game.server(lane).unwrap().root[0].uid;
        p.game.after_action().unwrap();
        p.apply(Action::Score(agenda));
        settle(&mut p);
        assert_eq!(p.game.server("rd").unwrap().ice[0].uid, gate);
        assert_eq!(p.game.server("hq").unwrap().ice[0].uid, wall);
    }
}

#[test]
fn reserve_a_second_breach_only_for_an_unchecked_root_with_a_payable_route() {
    let mut p = pilot(
        "sidechannel",
        json!({
            "corp":{"identity":"au_co_the_gold_standard_in_clones"},
            "runner":{"identity":"mercury_chrome_libertador","hand":vec!["capybara";3],"credits":10},
            "clicks":2,"rig":["sang_kancil"],
            "servers":[{"id":"remote1","ice":["diviner"],"root":[{"id":"regenesis","counters":{"advancement":1}},{"id":"adrian_seis","rezzed":true}]}]
        }),
    );
    let server = "remote1";
    let site = p.game.server(server).unwrap();
    assert!(site.ice[0].rezzed);
    assert!(site.root[1].rezzed);
    let agenda = site.root[0].uid;
    let handle = p.game.handle(&site.root[0]);
    let guard = site.root[1].uid;
    assert_eq!(p.step().server.as_deref(), Some(server));
    for _ in 0..100 {
        if p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else if p.game.actions().contains(&Action::Bid(1)) {
            p.apply(Action::Bid(1));
        } else {
            p.pass();
        }
    }
    assert!(p.game.corp.discard.iter().any(|p| p.uid == guard));
    assert_eq!(p.game.server(server).unwrap().root[0].uid, agenda);
    assert_eq!(p.game.runner.credits, 4);
    let memory = p.memory.clone();
    p.memory
        .runs
        .recalled_visits()
        .insert(server.to_string(), 2);
    assert_ne!(p.pick().server.as_deref(), Some(server));
    p.memory = memory.clone();
    p.memory
        .knowledge
        .observed_roots()
        .insert(handle, id("urtica_cipher").unwrap());
    assert_ne!(p.pick().server.as_deref(), Some(server));
    p.memory = memory;
    p.game.runner.credits = 3;
    assert_ne!(p.pick().server.as_deref(), Some(server));
    p.game.runner.credits = 4;
    p.level = 1;
    assert_eq!(p.pick().server.as_deref(), Some(server));
    p.level = ARCHITECT;
    assert_eq!(p.step().server.as_deref(), Some(server));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|p| p.uid == agenda));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn spend_two_clicks_to_secure_the_empty_remote_cache() {
    use trace7_heist::Job;
    // Edition 5 offered an extra remote after completing Warehouse.
    // Current routes close on completion. Sluice supplies the same legal
    // toll and a remote objective. Evaluate the old disclosed opportunity
    // at that boundary too, without adding an old rules path to live play.
    let mut p = super::heist::prep::prep(
        Job::Sluice,
        1,
        json!({
            "clicks":3,
            "runner":{"credits":0},
            "servers":[{"id":"remote1","root":[{"id":"manegarm_skunkworks","rezzed":true}]}]
        }),
        None,
    );
    assert!(p.game.server("remote1").unwrap().root[0].rezzed);
    p.apply(Action::Run("remote1".into()));
    let mut paid = false;
    for _ in 0..100 {
        if p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Corp {
            p.pass();
            continue;
        }
        let mut offered = p.observe();
        // Wait for the actual toll. An early, reversible answer is
        // optional until both players give up their priority.
        let spend =
            |a: &Offer| !a.early_answer && a.toll == Some(trace7_rules::observation::Toll::Spend);
        if offered.offers.iter().any(spend) {
            assert_eq!(offered.runner.clicks, 2);
            let job = offered.heist.as_mut().unwrap();
            assert_eq!(job.targets, vec!["remote1"]);
            job.job = Job::Warehouse;
            job.pushing = true;
            job.progress = 2;
            let prior = crate::decide(&offered, &p.memory, p.context()).unwrap();
            assert!(
                spend(&offered.offers[prior.index]),
                "{} chose {:?} from {:?}",
                offered.phase,
                prior.index,
                offered
                    .offers
                    .iter()
                    .map(|a| (a.kind, a.toll, a.early_answer))
                    .collect::<Vec<_>>()
            );
            assert!(spend(&p.step()));
            paid = true;
        } else {
            p.step();
        }
    }
    assert!(paid);
    assert_eq!(p.game.runner.clicks, 0);
    assert_eq!(p.game.heist_view(true).unwrap().progress, 1);
}

#[test]
fn the_opening_challenge_is_not_a_run_and_only_the_paid_event_is_remembered() {
    let mut p = pilot(
        "spar-criminal",
        json!({
            "rig":["climactic_showdown"],
            "runner":{"hand":["sure_gamble","sure_gamble","sure_gamble","sure_gamble","sure_gamble","overclock"]},
            "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":false}]},
                {"id":"rd","ice":[{"id":"whitespace","rezzed":false}]},
                {"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":2}}]}]
        }),
    );
    for lane in ["hq", "rd"] {
        assert!(!p.game.server(lane).unwrap().ice[0].rezzed);
    }
    let agenda = p.game.server("remote1").unwrap().root[0].uid;
    let event = p.game.handle(&p.game.runner.hand[5]);
    p.game.active = Corp;
    p.game.side = Corp;
    p.game.corp.clicks = 0;
    p.apply(Action::EndTurn);
    settle(&mut p);
    assert_eq!(p.game.active, Runner);
    assert!(
        !p.game
            .rig
            .iter()
            .any(|c| c.id.name() == "climactic_showdown")
    );
    assert!(p.memory.runs.recalled_visits().is_empty());
    p.choose(|a| a.card.as_ref() == Some(&event));
    settle(&mut p);
    assert_eq!(
        *p.memory.runs.recalled_visits(),
        std::collections::BTreeMap::from([("remote1".to_string(), 1)])
    );
    assert!(p.game.runner.scored.iter().any(|p| p.uid == agenda));
}

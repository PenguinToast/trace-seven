use super::*;
use crate::{
    Action::{Answer, Continue, Encounter, Select},
    Cause, Occurrence, Server, id,
    run::Choice::{BypassDecline, BypassPower, Order},
};
use serde_json::{Value, json};

fn own(g: &Game) -> Value {
    view(g, g.side, &g.actions())
}

#[test]
fn scoring_order_stays_private_across_a_reveal_and_grip_selection() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.phase = crate::Phase::Response;
    g.corp.clicks = 3;
    let vera = install(&mut g, "vera_ivanovna_shuyskaya");
    let agenda = install(&mut g, "offworld_office");
    let mut p = g.server_mut("hq").unwrap().root.pop().unwrap();
    p.rezzed = false;
    p.advancement = 4;
    let mut remote = Server::new("remote1".into());
    remote.root.push(p);
    g.servers.push(remote);
    g.apply(Action::Score(agenda)).unwrap();
    let credits = g.corp.credits;
    let resolve = |mut g: Game| {
        g.apply_order(&[Select(vera), Select(agenda)], TriggerPlan::Order)
            .unwrap();
        let before = own(&g);
        assert_eq!(
            before["reaction"]["queued"],
            json!([{"uid":g.uid(agenda), "id":"offworld_office"}])
        );
        assert!(
            before["runner"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["id"].is_null())
        );
        g.apply(Answer(true)).unwrap();
        let pick = own(&g);
        assert!(
            pick["actions"]
                .as_array()
                .unwrap()
                .iter()
                .all(|a| a["card"].is_null())
        );
        let other = view(&g, Runner, &[]);
        assert!(other["reaction"]["queued"].is_null());
        assert_eq!(other["actions"], json!([]));
        assert_eq!(g.corp.credits, credits);
        g.apply(g.actions().remove(0)).unwrap();
        assert_eq!(g.corp.credits, credits + 7);
        assert!(g.history(Corp).is_none());
        serde_json::to_value(g).unwrap()
    };
    assert_eq!(resolve(restore(&g)), resolve(g));
}

fn encounter(g: &mut Game, host_tool: Option<Uid>) {
    let ice = install(g, "palisade");
    let mut site = g.server_mut("hq").unwrap().ice.pop().unwrap();
    site.rezzed = true;
    let server = if let Some(uid) = host_tool {
        let mut remote = Server::new("remote1".into());
        remote.ice.push(site);
        g.servers.push(remote);
        g.piece_mut(uid).unwrap().host = Some(ice);
        "remote1"
    } else {
        g.server_mut("rd").unwrap().ice.push(site);
        "rd"
    };
    g.apply(Action::Run(server.into())).unwrap();
    for _ in 0..20 {
        if !g.actions().contains(&Continue) {
            return;
        }
        g.apply(Continue).unwrap();
    }
    panic!("did not reach the encounter order");
}

#[test]
fn a_full_bypass_order_cannot_spend_a_counter_or_include_a_joint_decline() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let first = install(&mut g, "malandragem");
    let alt = install(&mut g, "curupira");
    let last = install(&mut g, "malandragem");
    let dormant = install(&mut g, "curupira");
    g.piece_mut(dormant).unwrap().power = 2;
    let ids = [first, alt, last];
    for (uid, n) in ids.into_iter().zip([2, 3, 2]) {
        g.piece_mut(uid).unwrap().power = n;
    }
    encounter(&mut g, None);
    let before = own(&g);
    assert_eq!(
        before["reaction"]["order"]["cards"],
        json!(ids.map(|id| g.uid(id)))
    );
    let menu = g.actions();
    assert!(g.legal_actions().contains(&Encounter(Order(dormant))));
    assert!(!menu.contains(&Encounter(Order(dormant))));
    assert_eq!(menu[..3], ids.map(|uid| Encounter(Order(uid))));
    for indices in [vec![2, 0], vec![2, 0, 0], vec![2, 0, 3], vec![2, 0, 1, 3]] {
        let invalid = indices
            .into_iter()
            .map(|i: usize| menu[i].clone())
            .collect::<Vec<_>>();
        assert!(g.apply_order(&invalid, TriggerPlan::Order).is_err());
        assert_eq!(own(&g), before);
    }
    let plan = [last, first, alt].map(|uid| Encounter(Order(uid)));
    g.apply_order(&plan, TriggerPlan::Order).unwrap();
    let offered = own(&g);
    assert_eq!(offered["focus"]["uid"], g.uid(last));
    assert_eq!(
        offered["reaction"]["queued"],
        json!([
            {"uid":g.uid(first),"id":"malandragem"},
            {"uid":g.uid(alt),"id":"curupira"},
        ])
    );
    // A dormant instruction outside this order stays pending. It only
    // invalidates the remaining plan if it becomes available.
    let mut follow = restore(&g);
    follow.apply(Encounter(BypassDecline)).unwrap();
    assert_eq!(own(&follow)["focus"]["uid"], follow.uid(first));
    assert_eq!(
        own(&follow)["reaction"]["queued"][0]["uid"],
        follow.uid(alt)
    );
    let mut stop = restore(&g);
    stop.cancel_order(Runner).unwrap();
    stop.apply(Encounter(BypassDecline)).unwrap();
    assert_eq!(
        own(&stop)["reaction"]["order"]["cards"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    g.apply(Encounter(BypassPower)).unwrap();
    assert!(own(&g)["reaction"]["queued"].is_null());
    assert_eq!(ids.map(|uid| g.piece(uid).unwrap().power), [2, 3, 1]);
}

#[test]
fn a_newly_eligible_bypass_cancels_the_remaining_plan() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let cur = install(&mut g, "curupira");
    let mal = install(&mut g, "malandragem");
    let chisel = install(&mut g, "chisel");
    g.piece_mut(cur).unwrap().power = 3;
    g.piece_mut(mal).unwrap().power = 2;
    encounter(&mut g, Some(chisel));
    let order = |g: &Game| own(g)["reaction"]["order"]["cards"].clone();
    assert_eq!(order(&g), json!([g.uid(cur), g.uid(chisel)]));
    let plan = [chisel, cur].map(|uid| Encounter(Order(uid)));
    g.apply_order(&plan, TriggerPlan::Order).unwrap();
    assert_eq!(order(&g), json!([g.uid(cur), g.uid(mal)]));
    assert!(own(&g)["reaction"]["queued"].is_null());
}

#[test]
fn repeated_identity_reactions_keep_their_physical_trash_subjects_after_restore() {
    let mut g = table();
    let hiram = "hiram_0mission_svensson_shadow_of_the_past";
    g.runner.identity.id = id(hiram).unwrap();
    let actor = g.runner.identity.uid;
    g.runner.hand[0].id = id("the_price").unwrap();
    for (piece, name) in g.runner.deck.iter_mut().zip([
        "strike_fund",
        "airbladex_jsrf_ed",
        "sure_gamble",
        "carnivore",
    ]) {
        piece.id = id(name).unwrap();
    }
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid,..} if *uid==g.runner.hand[0].uid))
        .unwrap();
    g.apply(play).unwrap();
    let [strike, airblade, carnivore]: [Action; 3] = g.actions().try_into().unwrap();
    g.apply_order(&[strike, carnivore, airblade], TriggerPlan::Order)
        .unwrap();
    assert_eq!(
        own(&g)["reaction"]["queued"],
        json!([
            {"uid":g.uid(actor),"id":hiram,"subject":"carnivore"},
            {"uid":g.uid(actor),"id":hiram,"subject":"airbladex_jsrf_ed"},
        ])
    );
    assert!(view(&g, Corp, &[])["reaction"]["queued"].is_null());
    let restored = restore(&g);
    assert_eq!(own(&restored), own(&g));
    let resolve = |mut g: Game| {
        g.begin_recording();
        g.apply(Action::Runner(runner::Choice::Confirm(true)))
            .unwrap();
        assert_eq!(
            g.activity()
                .events
                .iter()
                .filter(|e| matches!(
                    e.fact,
                    Occurrence::Look {
                        side: Runner,
                        deck: Corp,
                        ..
                    }
                ) && matches!(e.origin.cause, Cause::Card(card) if card.uid == actor))
                .count(),
            2
        );
        assert!(own(&g)["reaction"]["queued"].is_null());
        serde_json::to_value(g).unwrap()
    };
    assert_eq!(resolve(restored), resolve(g));
}

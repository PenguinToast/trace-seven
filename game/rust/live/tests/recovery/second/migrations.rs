//! Restore payments, historical card marks and temporary install costs
//! before opening the interrupted decision. Check material deltas after
//! charging through native rules so a cost cannot be silently paid twice.
use super::super::{material, same};
use super::{Action, Aliases, Corp, CorpEffect, Effect, Game, Phase, Runner, Value, json};
pub(in super::super) fn migrate(g: &mut Game, m: &Value, aliases: &Aliases) {
    use trace7_rules::cards::ability::Cost;
    if let Some(held) = m.get("held") {
        let mut expected = material(g);
        let card = g
            .rig
            .iter()
            .find(|p| aliases[&g.uid(p.uid)] == held.as_str().unwrap())
            .unwrap();
        let source = card.uid;
        assert_eq!(card.id.name(), m["id"]);
        let [ability] = trace7_rules::definition(card.id).unwrap().abilities else {
            panic!("one ability")
        };
        g.hosted
            .extend(g.runner.resolving.extract_if(.., |c| c.host.is_some()));
        g.phase = Phase::Response;
        g.side = Runner;
        g.apply(Action::Ability {
            uid: source,
            index: ability.id,
        })
        .unwrap();
        assert_eq!(expected["rig"].as_array_mut().unwrap().remove(0), m["id"]);
        expected["runner.discard"]
            .as_array_mut()
            .unwrap()
            .push(m["id"].clone());
        for p in expected["runner.other"].as_array_mut().unwrap() {
            assert_eq!(p[7], m["id"]);
            *p = p[0].clone();
        }
        expected["runner.deck"] = m["deck"].clone();
        expected["runner.hand"]
            .as_array_mut()
            .unwrap()
            .push(m["draw"].clone());
        same(&expected, &material(g), "host payment");
        return;
    }
    if let Some(victim) = m.get("victim") {
        let mut expected = material(g);
        let index = g
            .runner
            .hand
            .iter()
            .position(|p| aliases[&g.uid(p.uid)] == victim.as_str().unwrap())
            .unwrap();
        assert_eq!(
            expected["runner.hand"]
                .as_array_mut()
                .unwrap()
                .remove(index),
            m["id"]
        );
        expected["runner.discard"]
            .as_array_mut()
            .unwrap()
            .push(m["id"].clone());
        g.trash(g.runner.hand[index].uid).unwrap();
        same(&expected, &material(g), "heap transfer");
        return;
    }
    if m["eventPlayed"] == true {
        let mut state = json!(g.runner_state);
        state["event_played"] = json!(true);
        g.runner_state = serde_json::from_value(state).unwrap();
        return;
    }
    if let Some(boundary) = m.get("directAccess") {
        assert_eq!(boundary, &json!(["rd", 1, 0]));
        assert!(g.run.is_none());
        return;
    }
    if let Some(target) = m.get("expiring") {
        let uid = g
            .rig
            .iter()
            .find(|p| aliases[&g.uid(p.uid)] == target.as_str().unwrap())
            .unwrap()
            .uid;
        let mut state = json!(g.runner_state);
        state["expiring_installs"] = json!([uid]);
        g.runner_state = serde_json::from_value(state).unwrap();
        return;
    }
    if let Some(event) = m.get("discount") {
        let source = g
            .rig
            .iter()
            .find(|p| aliases[&g.uid(p.uid)] == m["source"].as_str().unwrap())
            .unwrap()
            .uid;
        let index = g
            .runner
            .hand
            .iter()
            .position(|p| aliases[&g.uid(p.uid)] == event.as_str().unwrap())
            .unwrap();
        let mut expected = material(g);
        let incoming = g.runner.hand.remove(index);
        let p = json!({"DiscountCost": {
            "incoming": incoming, "source": source, "amount": 2, "optional": false,
            "resume": [Phase::Action, g.active],
            "destination": {"Event": {"basic": false, "from": trace7_rules::Location::Hand}}
        }});
        g.phase = Phase::Runner;
        g.side = Runner;
        g.runner_pending = Some(serde_json::from_value(p).unwrap());
        let card = expected["runner.hand"]
            .as_array_mut()
            .unwrap()
            .remove(index);
        let Some(trace7_rules::runner::Pending::DiscountCost(cost)) = &g.runner_pending else {
            panic!("expected reserved grip card");
        };
        assert_eq!(cost.incoming.id.name(), card);
        assert_eq!(aliases[&g.uid(cost.incoming.uid)], event.as_str().unwrap());
        same(&expected, &material(g), "discount reservation");
        return;
    }
    let lookup = |g: &Game, name: &Value| {
        g.servers
            .iter()
            .flat_map(|s| &s.ice)
            .find(|p| aliases[&g.uid(p.uid)] == name.as_str().unwrap())
            .unwrap()
            .uid
    };
    for field in ["last_passed", "ice_rezzed_this_turn"] {
        if let Some(ice) = m.get(field) {
            let ids: Vec<_> = ice
                .as_array()
                .unwrap()
                .iter()
                .map(|u| lookup(g, u))
                .collect();
            let mut state = json!(g.runner_state);
            state[field] = json!(ids);
            g.runner_state = serde_json::from_value(state).unwrap();
            return;
        }
    }
    if let Some(trash) = m.get("trash") {
        let mut expected = material(g);
        let source = g
            .corp
            .hand
            .iter()
            .find(|p| aliases[&g.uid(p.uid)] == m["source"].as_str().unwrap())
            .unwrap()
            .uid;
        let uids = trash
            .as_array()
            .unwrap()
            .iter()
            .map(|name| {
                g.corp
                    .deck
                    .iter()
                    .find(|p| aliases[&g.uid(p.uid)] == name.as_str().unwrap())
                    .unwrap()
                    .uid
            })
            .collect::<Vec<_>>();
        g.phase = Phase::Action;
        g.side = g.active;
        g.ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::Batch(
                trace7_rules::cards::orders::Batch::PartitionRd(6),
            )),
        )
        .unwrap();
        for uid in uids {
            g.apply(Action::Select(uid)).unwrap();
        }
        g.apply(Action::Answer(false)).unwrap();
        expected["corp.deck"] = m["deck"].clone();
        assert_eq!(expected, material(g));
        return;
    }
    if let Some(lock) = m.get("lock") {
        let source = g
            .corp
            .discard
            .iter()
            .find(|p| aliases[&g.uid(p.uid)] == lock["source"].as_str().unwrap())
            .unwrap();
        assert_eq!(source.id.name(), lock["id"]);
        let target = g
            .servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .find(|p| aliases[&g.uid(p.uid)] == lock["card"].as_str().unwrap())
            .unwrap();
        g.score_locks.push(trace7_rules::ScoreLock {
            target: Some(target.uid),
            declaration: Some(trace7_rules::Source::from(source)),
            scope: trace7_rules::ScoreScope::ScoreAndRezUntilCorp,
        });
    }
    let mut expected = material(g);
    let p = g
        .servers
        .iter()
        .flat_map(|s| &s.root)
        .find(|p| aliases[&g.uid(p.uid)] == m["source"].as_str().unwrap())
        .expect("source in a root");
    let id = p.id;
    let uid = p.uid;
    let [ability] = trace7_rules::definition(id).unwrap().abilities else {
        panic!("expected one ability")
    };
    match ability.cost {
        Cost::ClickPower(n) => {
            assert_eq!(m["power"], n);
            g.piece_mut(uid).unwrap().power = p.power.checked_sub(i16::from(n)).unwrap();
        }
        Cost::Pay(n) => {
            assert_eq!(m["pay"], n);
            g.pay(Corp, n).unwrap();
        }
        Cost::TrashAndAdvance(0) => {
            assert_eq!(m["advancements"], p.advancement);
            g.trash(uid).unwrap();
        }
        other => panic!("unexpected debit {other:?}"),
    }
    for (field, value) in m["delta"].as_object().unwrap() {
        expected[field] = value.clone();
    }
    same(&expected, &material(g), "reconstructed payment");
}

//! Before timing v6 a mandatory free install could skip its sole legal
//! program and immediately ask for a host or room. Only recover this
//! transition when authenticated physical evidence binds both decisions.
use super::{MAX_BINDINGS, ManualMatch, refs, single};
use serde_json::Value;
use trace7_archive::{Error, resolution::Resolution};
use trace7_rules::{
    Action,
    Side::Runner,
    runner::{self, Choice, Pending},
};

pub(super) fn candidates(
    game: &ManualMatch,
    played: &Value,
    version: u8,
    saved: &Resolution<'_>,
) -> Result<Option<Vec<ManualMatch>>, Error> {
    if !matches!(saved.choice.choose, "host-ice" | "trash-for-memory")
        || saved.choice.card.is_some()
        || played["kind"] != "ability"
        || game.trusted_game().side != Runner
        || version >= 6
        || !game.trusted_game().automation().smart(Runner)
    {
        return Ok(None);
    }
    let legal = single::candidates(game, played);
    if legal.len() > MAX_BINDINGS {
        return Err(Error::Unsupported);
    }
    Ok(Some(
        legal
            .into_iter()
            .filter_map(|i| {
                let mut next = game.clone();
                next.apply(Runner, game.revision(), i).ok()?;
                if matches!(next.game.runner_pending, Some(Pending::Discount { .. })) {
                    complete(&mut next, played, saved)?;
                }
                Some(next)
            })
            .collect(),
    ))
}

fn complete(game: &mut ManualMatch, played: &Value, saved: &Resolution<'_>) -> Option<()> {
    let g = game.trusted_game();
    let Pending::Discount {
        source,
        amount,
        review_target: true,
        ..
    } = g.runner_pending.as_ref()?
    else {
        return None;
    };
    let [Action::Runner(Choice::Pick(uid))] = game.menu(Runner) else {
        return None;
    };
    let uid = *uid;
    let card = g.runner.hand.iter().find(|p| p.uid == uid)?;
    let handle = g.handle(card);
    let origin = saved.resolve(saved.selection.get("origin")?).ok()?;
    if !refs::card(g, &played["source"], *source)
        || origin.get("source")?.as_str()? != g.piece(*source)?.id.name()
        || origin.get("zone")?.as_str()? != "hand"
        || origin.get("handUid")?.as_str()? != handle
        || saved.selection.get("p")?.get("$piece")?.as_str()? != handle
        || saved.selection.get("discount")?.as_i64()? != i64::from(*amount)
        || runner::cost(g, card) != 0
        || runner::conflicts(g, card).next().is_some()
    {
        return None;
    }
    // Recovering the skipped selection must never implicitly discard
    // another program or spend resources. The saved decision remains open.
    game.apply_automatic(Runner, game.revision(), 0).ok()?;
    let resumed = game.trusted_game();
    let menu = game.menu(Runner);
    match (saved.choice.choose, resumed.runner_pending.as_ref()?) {
        ("host-ice", Pending::Host { incoming }) => (incoming.uid == uid
            && saved.selection.get("hostIce")?.as_bool()?
            && menu
                .iter()
                .any(|a| matches!(a, Action::Runner(Choice::Host(_)))))
        .then_some(()),
        (
            "trash-for-memory",
            Pending::Memory {
                incoming,
                replacing,
                ..
            },
        ) => (incoming.uid == uid
            && replacing.is_empty()
            && saved.selection.get("replacing")?.as_array()?.is_empty()
            && saved.selection.get("hostIce").is_none()
            && runner::needs_memory(resumed, incoming, replacing)
            && menu
                .iter()
                .any(|a| matches!(a, Action::Runner(Choice::Replace(_)))))
        .then_some(()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::tests::starter;
    use serde_json::json;
    use trace7_archive::Node;
    use trace7_rules::{Phase, RecoveryStop, id};

    const SOURCE: &str = "arissana_rocha_nahu_street_artist";

    fn arissana(program: &str) -> (ManualMatch, Value) {
        let mut m = starter("legacy-host-choice");
        m.set_priority([false; 2], false, false);
        let g = &mut m.game;
        g.active = Runner;
        g.side = Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.identity.id = id(SOURCE).unwrap();
        g.runner.hand.truncate(1);
        g.runner.hand[0].id = id(program).unwrap();
        for _ in 0..2 {
            let mut ice = g.corp.deck.pop().unwrap();
            ice.id = id("whitespace").unwrap();
            g.server_mut("hq").unwrap().ice.push(ice);
        }
        let source = g.handle(&g.runner.identity);
        let ability = Action::Ability {
            uid: g.runner.identity.uid,
            index: 0,
        };
        m.menu = g.actions();
        let start = m
            .menu
            .iter()
            .position(|a| matches!(a,Action::Run(s) if s=="hq"))
            .unwrap();
        m.apply(Runner, m.revision(), start).unwrap();
        for _ in 0..6 {
            if m.menu.contains(&ability) {
                break;
            }
            let i = m.menu.iter().position(|a| *a == Action::Continue).unwrap();
            m.apply(m.game.side, m.revision(), i).unwrap();
        }
        assert!(m.menu.contains(&ability));
        let action = json!({"kind":"ability","actor":"runner","source":{"id":SOURCE,"uid":source}});
        (m, action)
    }

    #[test]
    fn timing_five_keeps_the_exact_free_program_when_it_skipped_only_the_grip_pick() {
        let (mut m, action) = arissana("physarum_entangler");
        let uid = m.game.runner.hand[0].uid;
        let handle = m.game.uid(uid);
        let image: Node =
            serde_json::from_value(json!({"schema":2,"root":{},"pieces":{(handle.clone()):{}},
                "resolution":{"choice":{"choose":"host-ice"},
                "selection":{"subject":{"$piece":handle},"hostIce":true,"discount":0,
                "origin":{"handUid":handle,"source":SOURCE,"zone":"hand"}}}}))
            .unwrap();
        let position = Resolution::load(&image).unwrap();
        let paths =
            |parent: &ManualMatch| candidates(parent, &action, 5, &position).unwrap().unwrap();
        let next = paths(&m);
        assert_eq!(next.len(), 1);
        let accepted = &next[0];
        assert!(
            matches!(accepted.game.runner_pending.as_ref(), Some(Pending::Host{incoming}) if incoming.uid==uid)
        );
        assert_eq!(accepted.menu(Runner).len(), 2);
        assert!(accepted.game.runner.hand.is_empty());
        assert_eq!(accepted.game.manual_windows, [false; 2]);

        assert!(candidates(&m, &action, 6, &position).unwrap().is_none());
        let mut held = m.clone();
        held.set_priority([false, true], false, false);
        assert!(candidates(&held, &action, 5, &position).unwrap().is_none());
        let mut changed = m.clone();
        changed.game.runner.hand[0].id = id("botulus").unwrap();
        changed.menu = changed.game.actions();
        assert!(paths(&changed).is_empty());
        let mut another = m.game.runner.deck.pop().unwrap();
        another.id = m.game.runner.hand[0].id;
        m.game.runner.hand.push(another);
        m.menu = m.game.actions();
        assert!(paths(&m).is_empty());
        m.game.runner.hand.remove(0);
        m.menu = m.game.actions();
        assert!(paths(&m).is_empty());
    }

    #[test]
    fn timing_five_stops_before_choosing_which_programs_to_trash() {
        use crate::manual::import::verify::choice::compare;
        let (mut m, action) = arissana("self_modifying_code");
        let uid = m.game.runner.hand[0].uid;
        let handle = m.game.uid(uid);
        for name in ["unity", "cleaver", "fermenter"] {
            let mut p = m.game.runner.deck.pop().unwrap();
            p.id = id(name).unwrap();
            p.faceup = true;
            m.game.rig.push(p);
        }
        m.menu = m.game.actions();
        let image = |replacing: Value| -> Node {
            serde_json::from_value(json!({"schema":2,"root":{},"pieces":{(handle.clone()):{}},
                "resolution":{"choice":{"choose":"trash-for-memory"},
                "selection":{"subject":{"$piece":handle},"discount":0,"replacing":replacing,
                "origin":{"handUid":handle,"source":SOURCE,"zone":"hand"}}}}))
            .unwrap()
        };
        let before = image(json!([]));
        let saved = Resolution::load(&before).unwrap();
        let mut paths = candidates(&m, &action, 5, &saved).unwrap().unwrap();
        assert_eq!(paths.len(), 1);
        let mut next = paths.pop().unwrap();
        assert_eq!(compare(&next.game, &saved), Ok(()));
        let stale = image(json!([{"$piece":handle}]));
        let stale = Resolution::load(&stale).unwrap();
        assert_eq!(compare(&next.game, &stale), Err("install-replacing"));
        assert!(
            candidates(&m, &action, 5, &stale)
                .unwrap()
                .unwrap()
                .is_empty()
        );
        assert_eq!(next.game.program_under_review().unwrap().uid, uid);
        assert_eq!(next.game.runner.credits, m.game.runner.credits);
        assert_eq!(next.game.rig.len(), 3);
        assert_eq!(next.menu(Runner).len(), 3);
        assert!(
            next.menu(Runner)
                .iter()
                .all(|a| matches!(a, Action::Runner(Choice::Replace(_))))
        );
        let target = m.game.rig[0].uid;
        let pick = next
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Runner(Choice::Replace(target)))
            .unwrap();
        let mut answer = json!({"kind":"select","actor":"runner","purpose":"replace",
            "source":{"id":"self_modifying_code","uid":handle},
            "targets":[{"id":"unity","uid":m.game.uid(target)}]});
        assert_eq!(single::candidates(&next, &answer), [pick]);
        answer["source"]["uid"] = "different-copy".into();
        assert!(single::candidates(&next, &answer).is_empty());
        next.apply(Runner, next.revision(), pick).unwrap();
        assert!(next.game.rig.iter().any(|p| p.uid == uid));
        assert!(next.game.runner.discard.iter().any(|p| p.uid == target));
        assert!(candidates(&m, &action, 6, &saved).unwrap().is_none());
    }

    #[test]
    fn a_saved_host_and_order_do_not_bypass_or_invent_a_memory_review() {
        let mut game = starter("saved-ice-host");
        game.set_priority([false; 2], false, false);
        let g = &mut game.game;
        g.side = Runner;
        g.active = Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.credits = 5;
        g.runner.hand[0].id = id("botulus").unwrap();
        let incoming = g.runner.hand[0].uid;
        let handle = g.uid(incoming);
        let mut ice = g.corp.deck.pop().unwrap();
        ice.id = id("whitespace").unwrap();
        let host = ice.uid;
        g.server_mut("hq").unwrap().ice.push(ice);
        for name in ["lilypad", "unity"] {
            let mut p = g.runner.deck.pop().unwrap();
            p.id = id(name).unwrap();
            p.faceup = true;
            g.rig.push(p);
        }
        let observer = g.rig[0].uid;
        let existing = g.rig[1].uid;
        g.set_recovery_stop(Some(RecoveryStop::Host));
        game.menu = g.actions();
        let saved = json!({"actor":"runner", "kind":"install", "credits":2,
            "card":{"id":"botulus","uid":handle}});
        let mut paths = super::super::decode(&game, &saved, Default::default())
            .unwrap()
            .unwrap();
        assert_eq!(paths.len(), 1);
        let mut implicit = paths.pop().unwrap();
        let mut requested = game;
        let bindings = single::candidates(&requested, &saved);
        let [index] = bindings.as_slice() else {
            panic!("expected a unique physical program");
        };
        requested
            .apply_review(Runner, requested.revision(), *index, None)
            .unwrap();
        for next in [&mut implicit, &mut requested] {
            assert_eq!(next.menu(Runner), [Action::Runner(Choice::Host(host))]);
            next.game
                .set_recovery_stop(Some(RecoveryStop::Order(Runner)));
            let host_action = json!({"kind":"select","actor":"runner","purpose":"hostOnIce",
                "source":{"id":"botulus","uid":handle},
                "targets":[{"zone":"ice","server":"hq","position":1}]});
            assert_eq!(single::candidates(next, &host_action), [0]);
            next.apply(Runner, next.revision(), 0).unwrap();
        }
        assert_eq!(implicit.game.piece(incoming).unwrap().host, Some(host));
        assert_eq!(implicit.menu(Runner).len(), 2);
        for source in [observer, incoming] {
            assert!(
                implicit
                    .menu(Runner)
                    .contains(&Action::Runner(Choice::Order(source)))
            );
        }
        assert_eq!(requested.game.program_under_review().unwrap().uid, incoming);
        assert!(
            requested
                .menu(Runner)
                .contains(&Action::Runner(Choice::Keep))
        );
        assert!(
            requested
                .menu(Runner)
                .contains(&Action::Runner(Choice::Replace(existing)))
        );
        assert!(requested.game.runner.discard.is_empty());
    }
}

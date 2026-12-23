//! Before timing v6 a mandatory free install could skip its sole legal
//! program and immediately ask for a host. Only recover that specific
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
    if saved.choice.choose != "host-ice"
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
        || !saved.selection.get("hostIce")?.as_bool()?
        || saved.selection.get("discount")?.as_i64()? != i64::from(*amount)
        || runner::cost(g, card) != 0
        || runner::conflicts(g, card).next().is_some()
    {
        return None;
    }
    // Stop at the retained host prompt even if a newer shortcut would
    // also select the host. No change to the live player's preferences.
    let windows = g.manual_windows;
    game.game.manual_windows[Runner as usize] = true;
    game.apply_automatic(Runner, game.revision(), 0).ok()?;
    game.game.manual_windows = windows;
    if !matches!(game.game.runner_pending.as_ref(), Some(Pending::Host{incoming}) if incoming.uid==uid)
        || !game
            .menu(Runner)
            .iter()
            .any(|a| matches!(a, Action::Runner(Choice::Host(_))))
    {
        return None;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::tests::starter;
    use serde_json::json;
    use trace7_archive::Node;
    use trace7_rules::{Phase, id};

    #[test]
    fn timing_five_keeps_the_exact_free_program_when_it_skipped_only_the_grip_pick() {
        const SOURCE: &str = "arissana_rocha_nahu_street_artist";
        let mut m = starter("legacy-host-choice");
        m.set_priority([false; 2], false, false);
        let g = &mut m.game;
        g.active = Runner;
        g.side = Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.identity.id = id(SOURCE).unwrap();
        g.runner.hand.truncate(1);
        g.runner.hand[0].id = id("physarum_entangler").unwrap();
        let uid = g.runner.hand[0].uid;
        let handle = g.uid(uid);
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
}

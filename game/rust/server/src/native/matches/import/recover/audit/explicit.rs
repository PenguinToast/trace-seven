//! A compacted recording can include an explicit pick where today's
//! shortcuts would consume the last legal option. These witnesses pause
//! settlement only. The recorded command is validated on its own step.
use super::{Action, Bindings, Boundary, ManualMatch};
use serde_json::Value;
use trace7_rules::{
    RecoveryStop, Side,
    run::{Choice, Window},
};

pub(super) fn selection(
    b: &Boundary,
    game: &ManualMatch,
    links: &Bindings,
    played: &Value,
) -> Option<RecoveryStop> {
    let next = &b.following;
    let actor = [Side::Corp, Side::Runner]
        .into_iter()
        .find(|side| b.actor() == Some(side.name()) && next["actor"] == side.name())?;
    if b.phase() != Some("choice") {
        return None;
    }
    let g = game.trusted_game();
    let source = links.bound_copy(g, &b.board["focus"])?;
    // A host, payment or other intervening question can separate an
    // install from the optional memory review. Identify the incoming
    // copy at this boundary. Never accept or preselect a removal here.
    if let Some(face) = trace7_live::manual::import::program_review_source(next)
        && links.bound_copy(g, face) == Some(source)
        && g.piece(source)?.id.card().kind == trace7_rules::Kind::Program
    {
        return Some(RecoveryStop::ProgramReview(source));
    }
    let target = match next["kind"].as_str()? {
        "install" if actor == Side::Runner => {
            let uid = links.bound_copy(g, &next["card"])?;
            g.hosted
                .iter()
                .find(|p| p.uid == uid && p.host == Some(source))?
                .uid
        }
        "select" if links.bound_copy(g, &next["source"]) == Some(source) => {
            let [card] = next["targets"].as_array()?.as_slice() else {
                return None;
            };
            links.bound_copy(g, card)?
        }
        "subroutine" if actor == Side::Runner && next["effect"] == "break" => {
            let r = g.run.as_ref()?;
            let ice = links.bound_copy(g, &next["ice"])?;
            let index = usize::try_from(next["index"].as_u64()?).ok()?;
            if r.phase != Window::Break
                || r.ice != Some(ice)
                || r.focus != Some(source)
                || b.board["run"]["ice"] != next["ice"]["uid"]
                || b.board["run"]["server"] != r.server
                || played["kind"] != "subroutine"
                || played["effect"] != "break"
                || played["index"] == index
                || !game
                    .menu(actor)
                    .contains(&Action::Encounter(Choice::Sub(index)))
            {
                return None;
            }
            return Some(RecoveryStop::BreakRow {
                source,
                ice,
                row: r.row_id(index)?,
            });
        }
        _ => return None,
    };
    Some(RecoveryStop::Selected {
        actor,
        source,
        target,
    })
}

#[cfg(test)]
mod tests {
    use super::super::bindings::{duplicate_deal, snapshot};
    use super::*;
    use serde_json::json;
    use trace7_live::manual::import::playback_stop;
    use trace7_rules::{Phase, id, runner};

    fn play(m: &mut ManualMatch, a: Action) {
        let actor = m.trusted_game().side;
        let i = m
            .menu(actor)
            .iter()
            .position(|x| x == &a)
            .unwrap_or_else(|| panic!("No {a:?} in {:?}", m.menu(actor)));
        m.apply(actor, m.revision(), i).unwrap();
    }

    #[test]
    fn a_recorded_hosted_pick_cannot_install_or_debit_before_its_answer() {
        let mut g = duplicate_deal();
        g.phase = Phase::Start;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.runner.credits = 2;
        let mut host = g.runner.hand.pop().unwrap();
        host.id = id("madani").unwrap();
        host.faceup = true;
        let source = host.uid;
        let mut program = g.runner.hand.pop().unwrap();
        program.id = id("propeller").unwrap();
        program.faceup = true;
        program.host = Some(source);
        let target = program.uid;
        let mut b = Boundary {
            board: json!({"phase":"choice","decision":"runner","focus":{
                "id":"madani","uid":g.handle(&host)}}),
            following: json!({"actor":"runner","kind":"install","credits":1,
                "card":{"id":"propeller","uid":g.handle(&program)}}),
        };
        g.rig.push(host);
        g.hosted.push(program);
        let mut links = Bindings::default();
        links.verify(&g, &snapshot(&g)).unwrap();
        let mut game = ManualMatch::opened(g);
        let stop = selection(&b, &game, &links, &Value::Null);
        assert_eq!(
            stop,
            Some(RecoveryStop::Selected {
                actor: Side::Runner,
                source,
                target
            })
        );
        b.following["card"]["uid"] = "unbound".into();
        assert!(selection(&b, &game, &links, &Value::Null).is_none());
        playback_stop(&mut game, stop);
        play(
            &mut game,
            Action::Ability {
                uid: source,
                index: 1,
            },
        );
        assert_eq!(game.trusted_game().runner.credits, 2);
        assert_eq!(game.trusted_game().hosted[0].uid, target);
        playback_stop(&mut game, None);
        play(&mut game, Action::Runner(runner::Choice::Pick(target)));
        let g = game.trusted_game();
        assert_eq!(g.runner.credits, 1);
        assert!(g.rig.iter().any(|p| p.uid == target));
    }

    #[test]
    fn a_host_answer_preserves_the_following_memory_review_without_trashing() {
        let mut g = duplicate_deal();
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Runner;
        g.runner.clicks = 4;
        g.runner.credits = 5;
        let mut ice = g.corp.hand.pop().unwrap();
        ice.id = id("pharos").unwrap();
        let host = ice.uid;
        g.server_mut("hq").unwrap().ice.push(ice);
        let mut program = g.runner.hand.pop().unwrap();
        program.id = id("propeller").unwrap();
        program.faceup = true;
        let target = program.uid;
        let mut incoming = g.runner.hand.pop().unwrap();
        incoming.id = id("pichacao").unwrap();
        incoming.faceup = true;
        let source = incoming.uid;
        let focus = json!({"id":"pichacao","uid":g.handle(&incoming)});
        let mut b = Boundary {
            board: json!({"phase":"choice","decision":"runner","focus":focus}),
            following: json!({"actor":"runner","kind":"select","purpose":"trash","source":focus,
                "targets":[{"id":"propeller","uid":g.handle(&program)}]}),
        };
        g.rig.push(program);
        g.runner_pending = Some(runner::Pending::Host { incoming });
        let mut links = Bindings::default();
        links.verify(&g, &snapshot(&g)).unwrap();
        let mut game = ManualMatch::opened(g);
        game.set_priority([false; 2], false, false);
        let stop = selection(&b, &game, &links, &Value::Null);
        assert_eq!(stop, Some(RecoveryStop::ProgramReview(source)));
        b.following["source"]["uid"] = "unbound".into();
        assert!(selection(&b, &game, &links, &Value::Null).is_none());
        let mut automatic = game.clone();
        play(&mut automatic, Action::Runner(runner::Choice::Host(host)));
        assert!(automatic.trusted_game().program_under_review().is_none());
        playback_stop(&mut game, stop);
        play(&mut game, Action::Runner(runner::Choice::Host(host)));
        assert_eq!(
            game.trusted_game().program_under_review().unwrap().uid,
            source
        );
        assert!(game.trusted_game().rig.iter().any(|p| p.uid == target));
        assert!(
            game.menu(Side::Runner)
                .contains(&Action::Runner(runner::Choice::Replace(target)))
        );
        playback_stop(&mut game, None);
        play(&mut game, Action::Runner(runner::Choice::Keep));
        assert_eq!(game.trusted_game().rig, automatic.trusted_game().rig);
    }

    #[test]
    fn an_explicit_final_row_preserves_the_exact_paid_selection() {
        use Action::Encounter;
        use Choice::Sub;
        let mut g = duplicate_deal();
        g.phase = Phase::Action;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.runner.clicks = 4;
        g.runner.credits = 30;
        let mut ice = g.corp.hand.pop().unwrap();
        ice.id = id("pharos").unwrap();
        ice.rezzed = true;
        let ice_handle = g.handle(&ice);
        g.server_mut("hq").unwrap().ice.push(ice);
        let mut card = g.runner.hand.pop().unwrap();
        card.id = id("lobisomem").unwrap();
        card.faceup = true;
        card.power = 1;
        let source = card.uid;
        let breaker = g.handle(&card);
        g.rig.push(card);
        let mut m = ManualMatch::opened(g);
        play(&mut m, Action::Run("hq".into()));
        for _ in 0..16 {
            let g = m.trusted_game();
            if g.side != Side::Runner || g.run.as_ref().unwrap().phase != Window::EncounterIce {
                play(&mut m, Action::Continue);
                continue;
            }
            let menu = m.menu(Side::Runner);
            if let Some(a) = menu
                .iter()
                .find(|a| matches!(a, Encounter(Choice::PerRow { count: 3, .. })))
                .cloned()
            {
                play(&mut m, a);
                break;
            }
            let a = menu
                .iter()
                .find(|a| matches!(a, Encounter(Choice::Pump { .. })))
                .cloned()
                .unwrap_or(Action::Continue);
            play(&mut m, a);
        }
        play(&mut m, Encounter(Sub(0)));
        let g = m.trusted_game();
        let credits = g.runner.credits;
        let mut links = Bindings::default();
        links.verify(g, &snapshot(g)).unwrap();
        let mut b = Boundary {
            board: json!({"phase":"choice", "decision":"runner", "focus":{"id":"lobisomem","uid":breaker},
                "run":{"ice":ice_handle,"server":"hq"}}),
            following: json!({"kind":"subroutine","actor":"runner","effect":"break","index":2,
                "ice":{"id":"pharos","uid":ice_handle}}),
        };
        let played = json!({"kind":"subroutine","actor":"runner","effect":"break","index":1});
        let stop = selection(&b, &m, &links, &played).unwrap();
        b.following["index"] = 0.into();
        assert!(selection(&b, &m, &links, &played).is_none());
        let mut normal = m.clone();
        play(&mut normal, Encounter(Sub(1)));
        assert_ne!(normal.menu(Side::Runner), [Encounter(Sub(2))]);
        playback_stop(&mut m, Some(stop));
        play(&mut m, Encounter(Sub(1)));
        assert_eq!(m.menu(Side::Runner), [Encounter(Sub(2))]);
        playback_stop(&mut m, None);
        play(&mut m, Encounter(Sub(2)));
        assert_eq!(m.menu(Side::Runner), normal.menu(Side::Runner));
        assert_eq!(m.trusted_game().runner.credits, credits);
        assert_eq!(m.trusted_game().piece(source).unwrap().power, 0);
    }
}

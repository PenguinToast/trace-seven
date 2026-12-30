//! A TS early answer passes priority now and conditionally answers a later
//! question. Its public PlaybackMove can be just a pass. Only an authenticated
//! successor with the private queue and the same offer can supply that answer.
//! Use the ordinary native command so an intervening play cancels consent.
//!
//! A saved question binds its source, window and complete set of priced
//! answers. A pass alone cannot establish consent. Movement has its own
//! state and does not identify a card question.
use super::{Checkpoint, Error, ManualMatch, Result};
use serde_json::{Value, json};
use trace7_archive::{
    Node, digest,
    pieces::{Orientation, Pieces},
};
use trace7_rules::{
    Action, Effect, Event,
    cards::{ApproachOffer, CorpEffect, Orders},
    corp_extra::orders::Choice as OrderChoice,
    definition,
    run::{Choice, Window, advanced_toll, early},
};

pub(super) fn queued_pass(
    game: &ManualMatch,
    played: &Value,
    next: &Checkpoint<'_>,
) -> Result<Option<usize>> {
    let Some(intent) = next.root.get("priorityIntent") else {
        return Ok(None);
    };
    if played["kind"] != "pass" || intent.get("state").and_then(Node::as_str) != Some("queued") {
        return Ok(None);
    }
    let window = intent
        .get("window")
        .and_then(Node::as_str)
        .ok_or(Error::Invalid)?;
    if window == "movement" {
        return Ok(None);
    }
    let resolution = &next.runtime.resolution;
    let state = resolution
        .resolve(resolution.selection.get("state").ok_or(Error::Invalid)?)
        .map_err(|_| Error::Invalid)?;
    // The other seat has not answered yet. A payment already reflected in
    // the recorded balances cannot also be pending a second debit.
    let g = game.trusted_game();
    let responder = g.side.other().name();
    if played["actor"] != g.side.name()
        || g.passed
        || g.window() != Some(window)
        || next.active_window() != Some(window)
        || next.decision.as_deref() != Some(responder)
        || state.get("side").and_then(Node::as_str) != Some(responder)
        || state.get("passes").and_then(Node::as_i64) != Some(1)
        || next.runner.clicks != i64::from(g.runner.clicks)
        || next.runner.credits != i64::from(g.runner.credits)
        || next.corp.credits != i64::from(g.corp.credits)
        || next.corp.piles.hand.len() != g.corp.hand.len()
    {
        return Err(Error::Unsupported);
    }
    let pieces = &next.runtime.pieces;
    match window {
        "approach-server" => resolve(
            game,
            intent,
            next.root.get("run").ok_or(Error::Invalid)?,
            pieces,
        ),
        "start-window" | "end-window" => turn(game, intent, pieces),
        _ => Err(Error::Unsupported),
    }
    .map(Some)
}

fn resolve(game: &ManualMatch, intent: &Node, run: &Node, pieces: &Pieces<'_>) -> Result<usize> {
    let g = game.trusted_game();
    let live = g.run.as_ref().ok_or(Error::Unsupported)?;
    let field = |name| intent.get(name).and_then(Node::as_str);
    if g.passed
        || live.phase != Window::ApproachServer
        || live.position != 0
        || live.ice.is_some()
        || field("side") != Some(g.side.name())
        || field("event") != Some("approachServer")
        || run.get("server").and_then(Node::as_str) != Some(live.server.as_str())
    {
        return Err(Error::Unsupported);
    }
    let source = early(g)
        .and_then(|uid| g.piece(uid))
        .ok_or(Error::Unsupported)?;
    let saved = field("source")
        .and_then(|key| pieces.piece(key))
        .ok_or(Error::Invalid)?;
    let offer = definition(source.id)
        .and_then(|card| card.approach_offer())
        .filter(|offer| offer.payer() == g.side)
        .ok_or(Error::Unsupported)?;
    // engine/publicQuestion.ts and engine/decisionIdentity.ts selectionKey.
    // The Corp's yes/no offer did not encode either price. Only accept that
    // historical contract when both live costs still agree with it.
    let (question, amount) = match offer {
        ApproachOffer::Runner { credits, .. } => ("spend-clicks-pay-or-end-run", Some(credits)),
        ApproachOffer::AdvancedIce(_) => (
            "pay-to-continue-run",
            Some(advanced_toll(g).ok_or(Error::Unsupported)?),
        ),
        ApproachOffer::Corp {
            credits: 2,
            cards: 2,
        } => ("pay-and-trash-to-end-run", None),
        ApproachOffer::Corp { .. } => return Err(Error::Unsupported),
    };
    let quoted_amount = intent
        .get("amount")
        .map(|n| n.as_i64().ok_or(Error::Invalid))
        .transpose()?;
    let key = format!("{}/{question}", source.id);
    if saved.uid != g.handle(source)
        || saved.id != source.id.name()
        || saved.orientation != Orientation::Rezzed
        || saved.zone != "installed"
        || saved.server != Some(live.server.as_str())
        || saved.installed != i64::from(source.installed)
        || field("key") != Some(key.as_str())
        || quoted_amount != amount.map(i64::from)
    {
        return Err(Error::Unsupported);
    }

    quoted(
        game,
        intent,
        saved.uid,
        Some((&live.server, live.position)),
        |action| {
            use Action::{Answer, Encounter};
            use ApproachOffer::{AdvancedIce, Corp, Runner};
            Ok(match (offer, action) {
                (Runner { .. }, Encounter(Choice::EndRun)) => ("end", None, None),
                (Runner { credits, .. }, Encounter(Choice::Pay(n))) if *n == credits => {
                    ("pay", Some(*n), None)
                }
                (Runner { clicks, .. }, Encounter(Choice::Spend(n))) if *n == clicks => {
                    ("click", None, Some(*n))
                }
                (AdvancedIce(_), Encounter(Choice::Pay(n))) if amount == Some(*n) => {
                    ("yes", None, None)
                }
                (AdvancedIce(_), Encounter(Choice::EndRun)) => ("no", None, None),
                (Corp { .. }, Answer(answer)) => (if *answer { "yes" } else { "no" }, None, None),
                _ => return Err(Error::Unsupported),
            })
        },
    )
}

fn turn(game: &ManualMatch, intent: &Node, pieces: &Pieces<'_>) -> Result<usize> {
    let g = game.trusted_game();
    let question = g.start_question().ok_or(Error::Unsupported)?;
    let field = |name| intent.get(name).and_then(Node::as_str);
    let event = match question.event {
        Event::TurnStarted => "turnStart",
        Event::TurnEnded => "turnEnd",
        _ => return Err(Error::Unsupported),
    };
    // The TS shared move-grid question permits any other legal server
    // or a decline. No printed card or numeric position identifies a move.
    if !matches!(
        question.instruction(),
        Effect::Corp(CorpEffect::Orders(Orders::Move { optional: true }))
    ) || field("key") != Some("/move-grid")
        || field("event") != Some(event)
        || field("window") != g.window()
        || field("side") != Some(g.side.name())
        || intent.get("amount").is_some()
        || g.run.is_some()
        || g.passed
    {
        return Err(Error::Unsupported);
    }
    let saved = field("source")
        .and_then(|s| pieces.piece(s))
        .ok_or(Error::Invalid)?;
    let site = g
        .servers
        .iter()
        .find(|s| Some(s.id.as_str()) == saved.server)
        .ok_or(Error::Invalid)?;
    let source = site
        .root
        .iter()
        .find(|p| p.uid == question.source)
        .ok_or(Error::Unsupported)?;
    if !source.rezzed
        || saved.uid != g.handle(source)
        || saved.id != source.id.name()
        || saved.orientation != Orientation::Rezzed
        || saved.zone != "installed"
        || saved.installed != i64::from(source.installed)
    {
        return Err(Error::Unsupported);
    }
    quoted(game, intent, saved.uid, None, |action| {
        let mode = match action {
            Action::CorpChoice(OrderChoice::MoveTo(server)) => server.as_str(),
            Action::Answer(false) => "decline",
            _ => return Err(Error::Unsupported),
        };
        Ok((mode, None, None))
    })
}

// TypeScript signs just the answers to the future question, excluding
// unrelated paid actions. Both versions of queuedChoice use pricedChoice
// for these scalar answers. Reject any changed option, even on a decline.
fn quoted<'a>(
    game: &'a ManualMatch,
    intent: &Node,
    uid: &str,
    run: Option<(&str, usize)>,
    terms: impl Fn(&'a Action) -> Result<(&'a str, Option<i16>, Option<u8>)>,
) -> Result<usize> {
    let g = game.trusted_game();
    let field = |name| intent.get(name).and_then(Node::as_str);
    let mut menu = Vec::new();
    let mut selected = None;
    for (index, action) in game.menu(g.side).iter().enumerate() {
        if !g.early_answer(action) {
            continue;
        }
        let (mode, price, count) = terms(action)?;
        if field("choice") == Some(mode) && selected.replace(index).is_some() {
            return Err(Error::Invalid);
        }
        let id = json!([
            g.side, "choice", null, uid, "choice", null, null, null, null, null, mode
        ]);
        menu.push(json!([id.to_string(), price, count]).to_string());
    }
    menu.sort_unstable();
    let offer = json!([
        g.side,
        "choice",
        null,
        run.map(|(server, _)| server),
        run.map(|(_, position)| position),
        null,
        null,
        menu
    ]);
    if field("quote") != Some(digest(offer.to_string().as_bytes()).as_str()) {
        return Err(Error::Unsupported);
    }
    selected.ok_or(Error::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::Binding;
    use trace7_rules::Side::{Corp, Runner};

    // From TS Match + engine/earlyChoice.ts queueEarlyAnswer on this puzzle
    // after run remote1, Continue, spend two clicks, before Corp priority.
    // Keep the hash independent of Rust's implementation of the wire tuple.
    fn recorded() -> Value {
        json!({
            "window":"approach-server","state":"queued","source":"UXQ5Qq6kdGS33u",
            "side":"runner","choice":"click","event":"approachServer","amount":5,
            "key":"manegarm_skunkworks/spend-clicks-pay-or-end-run",
            "quote":"9I-YEJkQS7HJa-CM5xpr1GaE_UX4xCcjimd-UetPR-4"
        })
    }

    fn pass(m: &mut ManualMatch) {
        let seat = m.trusted_game().side;
        let index = m
            .menu(seat)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        m.apply(seat, m.revision(), index).unwrap();
    }

    fn approach(credits: i16) -> ManualMatch {
        ready("manegarm_skunkworks", credits, &[], json!([]))
    }

    fn position(upgrade: &str, credits: i16, hq: &[&str], ice: Value) -> ManualMatch {
        let mut m = ManualMatch::from_puzzle(&json!({
            "id":"queued-approach","title":"queue","side":"runner","target":{"kind":"points"},"clicks":4,
            "runner":{"identity":"the_catalyst_convention_breaker","deck":["unity"],"credits":credits},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"],"hand":hq},
            "servers":[{"id":"remote1","ice":ice,"root":[
                {"id":upgrade,"rezzed":true},{"id":"pad_campaign","rezzed":false}
            ]}]
        })).unwrap();
        m.set_priority([false; 2], false, false);
        m.set_smart(true, [true; 2]);
        m.begin_recording();
        m
    }

    #[test]
    fn a_pass_defers_the_saved_grid_destination_until_priority_closes() {
        let mut m = position("the_holo_man", 8, &["hedge_fund"; 2], json!([]));
        m.set_start_smart([true; 2]);
        let trace7_rules::DecisionSnapshot { game: g, menu } = m.point.fixture_mut();
        g.phase = trace7_rules::Phase::Start;
        g.side = Corp;
        g.active = Corp;
        g.passed = false;
        g.manual_windows = [false, true];
        *menu = g.actions();
        let source = g.start_question().unwrap().source;
        let card = g.piece(source).unwrap();
        let uid = g.handle(card);
        let image: Node = serde_json::from_value(json!({"schema":2, "pieces":{
            (uid.clone()):{"owner":"corp","id":card.id,"zone":"installed","server":"remote1",
             "rezzed":true,"faceup":false,"installed":card.installed,"marks":{},"counters":{}}
        }}))
        .unwrap();
        let pieces = Pieces::load(&image).unwrap();
        // TypeScript offerKey for this physical upgrade and three centrals.
        let saved = json!({"window":"start-window","state":"queued","source":uid,
             "side":"corp","choice":"decline","event":"turnStart","key":"/move-grid",
             "quote":"I7ALsKlZg5khsPsUDHPv9wVVbxp4mlRSOUfQU8Tae5k"});
        let decode = |v| turn(&m, &serde_json::from_value(v).unwrap(), &pieces);
        for (key, changed) in [
            ("source", "missing"),
            ("choice", "remote1"),
            ("quote", "stale"),
            ("event", "turnEnd"),
        ] {
            let mut stale = saved.clone();
            stale[key] = changed.into();
            assert!(decode(stale).is_err(), "{key}");
        }
        for (mode, destination) in [("decline", "remote1"), ("rd", "rd")] {
            let mut value = saved.clone();
            value["choice"] = mode.into();
            let mut game = m.clone();
            game.apply(Corp, game.revision(), decode(value).unwrap())
                .unwrap();
            let binding = Binding {
                key: &[7; 32],
                id: "turn",
                seed: "puzzle/queued-approach",
                formats: ["puzzle"; 2],
                step: 1,
            };
            let (_, frame) = binding.save_step(&game, &(), None).unwrap();
            let (mut game, ()) = binding.resume_step(&frame).unwrap();
            assert_eq!(game.trusted_game().side, Runner);
            assert_eq!(game.trusted_game().queued_start().unwrap().0, source);
            assert_eq!(
                game.trusted_game().server("remote1").unwrap().root[0].uid,
                source
            );
            pass(&mut game);
            assert!(game.trusted_game().queued_start().is_none());
            assert!(
                game.trusted_game()
                    .server(destination)
                    .unwrap()
                    .root
                    .iter()
                    .any(|p| p.uid == source)
            );
            assert_eq!(
                game.trusted_game().corp.hand.len(),
                m.trusted_game().corp.hand.len() + 1
            );
        }
    }

    fn ready(upgrade: &str, credits: i16, hq: &[&str], ice: Value) -> ManualMatch {
        let mut m = position(upgrade, credits, hq, ice);
        for _ in 0..24 {
            if early(m.trusted_game()).is_some() {
                if m.trusted_game().passed {
                    // A prior Runner pass would close the window on a Corp
                    // answer. A rez gives Corp the first opportunity again.
                    let rez = m
                        .menu(Corp)
                        .iter()
                        .position(|a| matches!(a, Action::Rez { .. }))
                        .unwrap();
                    m.apply(Corp, m.revision(), rez).unwrap();
                    continue;
                }
                return m;
            }
            if let Some(i) = m
                .menu(Runner)
                .iter()
                .position(|a| *a == Action::Run("remote1".into()))
            {
                m.apply(Runner, m.revision(), i).unwrap();
            } else {
                pass(&mut m);
            }
        }
        panic!("Approach was not offered");
    }

    #[test]
    fn boolean_approach_answers_bind_the_correct_payer_and_dynamic_amount() {
        let hq = ["hedge_fund"; 2];
        let mut grid = ready(
            "cayambe_grid",
            8,
            &hq,
            json!([
                {"id":"ice_wall","rezzed":false,"counters":{"advancement":1}}
            ]),
        );
        let mut toll = json!({
            "side":"runner","source":"ThpP_3V9sVYYtF","choice":"yes","event":"approachServer",
            "key":"cayambe_grid/pay-to-continue-run","amount":2,
            "quote":"M0RNTnGT7pYpY6YDy9YCGa9lrlGutBTcYcqaFbq9RK8"
        });
        let i = decode(&grid, toll.clone()).unwrap();
        toll["amount"] = json!(4);
        assert!(decode(&grid, toll).is_err());
        grid.apply(Runner, grid.revision(), i).unwrap();
        assert_eq!(grid.trusted_game().runner.credits, 8);
        pass(&mut grid);
        assert_eq!(grid.trusted_game().runner.credits, 6);

        let mut void = ready("anoetic_void", 8, &hq, json!([]));
        let cost = json!({
            "side":"corp","source":"ThpP_3V9sVYYtF","choice":"yes","event":"approachServer",
            "key":"anoetic_void/pay-and-trash-to-end-run",
            "quote":"NB6_QsB6eA8xM-8hQj-2JXX3p6JuvZdPoL8k1naWvMo"
        });
        let i = decode(&void, cost).unwrap();
        let baseline = void.trusted_game().corp.credits;
        void.apply(Corp, void.revision(), i).unwrap();
        assert_eq!(void.trusted_game().corp.credits, baseline);
        assert_eq!(void.trusted_game().corp.hand.len(), 2);
        pass(&mut void);
        let g = void.trusted_game();
        assert_eq!(g.corp.credits, baseline - 2);
        assert_eq!(g.run.as_ref().unwrap().phase, Window::CostCards);
    }

    fn decode(m: &ManualMatch, intent: Value) -> Result<usize> {
        let g = m.trusted_game();
        let card = g.piece(early(g).unwrap()).unwrap();
        let image: Node = serde_json::from_value(json!({"schema":2,"pieces":{
            (g.handle(card)):{"owner":"corp","id":card.id,"zone":"installed","server":"remote1",
             "rezzed":true,"faceup":false,"installed":card.installed,"marks":{},"counters":{}}
        }}))
        .unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let run = serde_json::from_value(json!({"server":"remote1"})).unwrap();
        resolve(m, &serde_json::from_value(intent).unwrap(), &run, &pieces)
    }

    #[test]
    fn an_archived_pass_holds_the_quoted_answer_until_the_opponent_passes() {
        let mut m = approach(8);
        let i = decode(&m, recorded()).unwrap();
        m.apply(Runner, m.revision(), i).unwrap();
        let binding = Binding {
            key: &[4; 32],
            id: "legacy",
            seed: "puzzle/queued-approach",
            formats: ["puzzle"; 2],
            step: 1,
        };
        let (_, frame) = binding.save_step(&m, &(), None).unwrap();
        let (mut m, ()) = binding.resume_step(&frame).unwrap();
        let g = m.trusted_game();
        assert_eq!(g.side, Corp);
        assert_eq!(g.runner.clicks, 3);
        assert!(g.approach_answer(Corp).is_none());
        assert_eq!(
            g.approach_answer(Runner).unwrap().action(),
            Action::Encounter(Choice::Spend(2))
        );
        let mut interrupted = m.clone();
        pass(&mut m);
        let g = m.trusted_game();
        assert_eq!((g.runner.clicks, g.runner.credits), (1, 8));
        assert!(g.approach_answer(Runner).is_none());

        let rez = interrupted
            .menu(Corp)
            .iter()
            .position(|a| matches!(a, Action::Rez { .. }))
            .unwrap();
        interrupted
            .apply(Corp, interrupted.revision(), rez)
            .unwrap();
        assert!(
            interrupted
                .trusted_game()
                .approach_answer(Runner)
                .unwrap()
                .interrupted
        );
        pass(&mut interrupted);
        pass(&mut interrupted);
        let g = interrupted.trusted_game();
        assert_eq!(g.run.as_ref().unwrap().phase, Window::ApproachCost);
        assert_eq!((g.runner.clicks, g.runner.credits), (3, 8));
    }

    #[test]
    fn a_plain_pass_or_stale_offer_never_authorizes_a_debit() {
        let mut m = approach(8);
        for (field, invalid) in [
            ("side", json!("corp")),
            ("source", json!("not-that-copy")),
            ("choice", json!("other")),
            ("event", json!("beforeApproach")),
            ("amount", json!(4)),
            ("key", json!("unrelated")),
            ("quote", json!("stale")),
        ] {
            let mut bad = recorded();
            bad[field] = invalid;
            assert!(decode(&m, bad).is_err(), "{field}");
        }
        // Clicks are still affordable, but the credit branch has vanished.
        let less = approach(4);
        assert!(decode(&less, recorded()).is_err());
        let mut affordable = recorded();
        affordable["quote"] = json!("1uKjleuV-pYaEkDEuPNxY0NFxH0HjxA6pOaxrCbyhUs");
        assert!(decode(&less, affordable).is_ok());
        pass(&mut m);
        pass(&mut m);
        let g = m.trusted_game();
        assert_eq!(g.run.as_ref().unwrap().phase, Window::ApproachCost);
        assert_eq!((g.runner.clicks, g.runner.credits), (3, 8));
    }
}

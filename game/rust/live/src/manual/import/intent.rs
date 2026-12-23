//! A TS early answer passes priority now and conditionally answers a later
//! question. Its public PlaybackMove can be just a pass. Only an authenticated
//! successor with the private queue and the same offer can supply that answer.
//! Use the ordinary native command so an intervening play cancels consent.
//!
//! Covers the three public approach-server tolls. A pass with no surviving
//! private queue does not establish an early answer. Other windows (turn
//! previews, approaching ice and movement) have different consent rules.
use super::{Checkpoint, Error, ManualMatch, Result};
use serde_json::{Value, json};
use trace7_archive::{
    Node, digest,
    pieces::{Orientation, Pieces},
};
use trace7_rules::{
    Action,
    cards::ApproachOffer,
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
    if played["kind"] != "pass"
        || intent.get("window").and_then(Node::as_str) != Some("approach-server")
        || intent.get("state").and_then(Node::as_str) != Some("queued")
    {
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
        || next.active_window() != Some("approach-server")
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
    let run = next.root.get("run").ok_or(Error::Invalid)?;
    resolve(game, intent, run, &next.runtime.pieces).map(Some)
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
    let quoted = intent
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
        || quoted != amount.map(i64::from)
    {
        return Err(Error::Unsupported);
    }

    // engine/earlyChoice.ts queueEarlyAnswer records the menu of the future
    // trigger, without other paid abilities. For these scalar costs both
    // versions of engine/choices.ts queuedChoice reduce to pricedChoice.
    let mut menu = Vec::new();
    let mut selected = None;
    for (index, action) in game.menu(g.side).iter().enumerate() {
        if !g.early_answer(action) {
            continue;
        }
        use Action::{Answer, Encounter};
        use ApproachOffer::{AdvancedIce, Corp, Runner};
        let (mode, price, count) = match (offer, action) {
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
        };
        if field("choice") == Some(mode) && selected.replace(index).is_some() {
            return Err(Error::Invalid);
        }
        let id = json!([
            g.side, "choice", null, saved.uid, "choice", null, null, null, null, null, mode
        ]);
        menu.push(json!([id.to_string(), price, count]).to_string());
    }
    menu.sort_unstable();
    let offer = json!([
        g.side,
        "choice",
        null,
        live.server,
        live.position,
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

    fn ready(upgrade: &str, credits: i16, hq: &[&str], ice: Value) -> ManualMatch {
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

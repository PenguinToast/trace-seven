//! The archived draw veto called trash() without an actor, inheriting
//! the Runner effect's owner despite the Corp paying the cost. Only carry
//! that attribution across an authenticated, already resolved instruction.
//! Live answers, including answers to a restored prompt, pay as the Corp.
use super::{Checkpoint, Game, ManualMatch, Node, Pieces};
use trace7_archive::{
    Position,
    pieces::{Orientation, Side as Owner},
    resolution::Resolution,
};
use trace7_rules::{
    Action, Effect, Event, Phase, RecoveryStop,
    Side::{Corp, Runner},
};

pub(in crate::manual::import) fn recorded_trash(
    game: &ManualMatch,
    index: usize,
    parent: &Position,
    next: &Checkpoint<'_>,
) -> Option<RecoveryStop> {
    let g = game.trusted_game();
    if game.menu(Corp).get(index)? != &Action::Answer(true)
        || g.prompt?.effect != Effect::Resolve(Event::PaidInstalledViruses)
        || next.next_uid != g.next_handle().checked_add(1)?
        || next.corp.piles.deck.len() + 1 != g.corp.deck.len()
        || next.corp.discard.len() != g.corp.discard.len() + 1
    {
        return None;
    }
    let before = Checkpoint::load(parent).ok()?;
    let top = before.runtime.pieces.get(&g.handle(g.corp.deck.first()?))?;
    let paid = next.runtime.pieces.get(&g.public_handle(g.next_handle()))?;
    if !std::ptr::eq(top, *before.corp.piles.deck.first()?)
        || !std::ptr::eq(paid, *next.corp.discard.last()?)
    {
        return None;
    }
    attribution(
        g,
        &before.runtime.resolution,
        next.root,
        &next.runtime.pieces,
    )
}

fn attribution(
    g: &Game,
    decision: &Resolution<'_>,
    root: &Node,
    pieces: &Pieces<'_>,
) -> Option<RecoveryStop> {
    let prompt = g.prompt?;
    let source = g.piece(prompt.source)?;
    let subject = decision.resolve(decision.selection.get("p")?).ok()?;
    if g.side != Corp
        || g.phase != Phase::Choice
        || prompt.owner != Runner
        || prompt.effect != Effect::Resolve(Event::PaidInstalledViruses)
        || decision.choice.choose != "trash-from-rd-to-prevent-draw"
        || decision.choice.card != Some(source.id.name())
        || subject.get("$piece")?.as_str()? != g.handle(source)
        || g.stolen_this_turn
        || g.trashed_corp_this_turn
    {
        return None;
    }
    let top = g.corp.deck.first()?;
    let paid = pieces.piece(&g.public_handle(g.next_handle()))?;
    let marks = pieces.marks(paid)?;
    if paid.owner != Owner::Corp
        || paid.zone != "discard"
        || paid.orientation != Orientation::Facedown
        || paid.id != top.id.name()
        || marks.get("fromDeck")?.as_i64()? != 1
        || marks.get("byCorp")?.as_i64()? != 0
        || marks.get("byGame")?.as_i64()? != 0
        || marks.get("runnerTrash")?.as_i64()? != 1
        || root.get("flags")?.get("runnerTrash")?.as_i64()? != 1
    {
        return None;
    }
    // Require the printed interference reaction and its actual consequence.
    // The engine resolves that reaction normally. No counters are patched.
    let id = &g.corp.identity;
    let after = pieces.piece(&g.handle(id))?;
    if after.id != id.id.name()
        || pieces.counters(after)?.get("power")?.as_i64()? != i64::from(id.power) + 1
        || !trace7_rules::definition(id.id)?
            .triggers
            .iter()
            .any(|t| t.on == Event::FirstInterference)
    {
        return None;
    }
    Some(RecoveryStop::TrashActor {
        source: source.uid,
        target: top.uid,
        actor: Runner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::tests::starter;
    use serde_json::json;
    use trace7_rules::{Location, Occurrence, id};

    #[test]
    fn only_a_proved_historical_veto_credits_the_runner_with_the_trash() {
        let mut game = starter("archive-veto");
        let g = &mut game.game;
        g.active = Runner;
        g.side = Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.corp.identity.id = id("epiphany_analytica_nations_undivided").unwrap();
        let mut p = g.runner.hand.pop().unwrap();
        p.id = id("the_nihilist").unwrap();
        p.faceup = true;
        let source = p.uid;
        let owner = g.handle(&p);
        let identity = g.handle(&g.corp.identity);
        let paid = g.public_handle(g.next_handle());
        let target = g.corp.deck[0].uid;
        let top = g.corp.deck[0].id.name();
        g.rig.push(p);
        g.ask(
            Corp,
            Runner,
            source,
            Effect::Resolve(Event::PaidInstalledViruses),
        )
        .unwrap();
        g.begin_recording();
        game.menu = g.actions();
        let index = game
            .menu(Corp)
            .iter()
            .position(|a| *a == Action::Answer(true))
            .unwrap();
        let before: Node = serde_json::from_value(json!({"schema":2,"root":{},
            "pieces":{(owner.clone()):{}},
            "resolution":{"choice":{"card":"the_nihilist","choose":"trash-from-rd-to-prevent-draw"},
                "selection":{"subject":{"$piece":owner}}}}))
        .unwrap();
        let decision = Resolution::load(&before).unwrap();
        let recorded = |by_corp: i32, power: i32, print: &str| {
            let after: Node = serde_json::from_value(json!({"schema":2,
            "root":{"flags":{"runnerTrash":1}},
            "pieces":{
                (identity.clone()):{"id":"epiphany_analytica_nations_undivided",
                    "zone":"identity","owner":"corp","rezzed":false,"faceup":true,
                    "installed":0,"counters":{"power":power},"marks":{}},
                (paid.clone()):{"id":print,"zone":"discard","owner":"corp","rezzed":false,
                    "faceup":false,"installed":-1,"counters":{},
                    "marks":{"runnerTrash":1,"fromDeck":1,"byGame":0,"byCorp":by_corp}}
            }}))
            .unwrap();
            let pieces = Pieces::load(&after).unwrap();
            attribution(&game.game, &decision, after.get("root").unwrap(), &pieces)
        };
        assert!(recorded(1, 1, top).is_none());
        assert!(recorded(0, 0, top).is_none());
        assert!(recorded(0, 1, "different-print").is_none());
        let proved = recorded(0, 1, top).unwrap();
        for (record, actor, power) in [(None, Corp, 0), (Some(proved), Runner, 1)] {
            let mut next = game.clone();
            next.game.set_recovery_stop(record);
            next.apply(Corp, next.revision(), index).unwrap();
            let g = next.trusted_game();
            assert_eq!(g.corp.identity.power, power);
            assert_eq!(g.trashed_corp_this_turn, actor == Runner);
            assert_eq!(g.corp.discard.last().unwrap().uid, target);
            assert!(g.activity().events.iter().any(|e| matches!(
                &e.fact,
                Occurrence::Trash { card, by: Some(by), from: Location::Deck,
                    prevented_draw: true, faceup: false, .. } if card.uid == target && *by == actor
            )));
        }
        let mut stale = game.clone();
        stale.game.set_recovery_stop(Some(proved));
        stale.game.corp.deck.swap(0, 1);
        assert!(stale.apply(Corp, stale.revision(), index).is_err());
        assert!(stale.game.corp.discard.is_empty());
        assert_eq!(stale.game.corp.identity.power, 0);
    }
}

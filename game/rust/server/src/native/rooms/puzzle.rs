//! A puzzle attempt belongs to one solver. The published position supplies
//! both inventories, the side to play and the opponent's private plan.
use super::{Result, Seat, Side, SoloDeal, Style, Transaction, Update, database, flag, reply};
use crate::native::{
    commands::identifier,
    puzzles::{community, edition},
};
use serde_json::{Value, json};
use trace7_live::manual::puzzle;

const UNKNOWN: &str = "Unknown puzzle";

pub(super) async fn open(tx: &Transaction<'_>, player: Seat, p: &Value) -> Result<Update> {
    let id = identifier(&p["puzzle"]).ok_or(UNKNOWN)?;
    flag(p, "opponentSteps", false)?;

    if let Some(attempt) = edition::lock_attempt(tx, &player.owner, id).await?
        && (p["restartPuzzle"] != attempt.id || !attempt.closed)
    {
        // Validate preferences, but retain the original appearance and pace.
        if ["printings", "cardBack", "cardAnimations"]
            .iter()
            .any(|k| p.get(k).is_some())
        {
            let mut seat = player;
            seat.deck = Some(attempt.deck);
            Style::select(tx, &seat, p).await?;
        }
        return Ok(reply(attempt.id.into()));
    }

    let mut options = json!({"puzzle":id});
    let definition: Value = if community(&p["puzzle"]).is_some() {
        let (definition, author) = edition::grant(tx, &player.owner, id, p).await?;
        options["puzzleAuthor"] = author.into();
        definition
    } else {
        tx.query_opt(
            "SELECT definition FROM puzzle_catalog WHERE id=$1 AND definition->>'id'=id",
            &[&id],
        )
        .await
        .map_err(database)?
        .ok_or(UNKNOWN)?
        .try_get(0)
        .map_err(database)?
    };
    let side = match definition["side"].as_str() {
        Some("corp") => Side::Corp,
        Some("runner") => Side::Runner,
        _ => return Err(UNKNOWN.into()),
    };
    let mut lists = puzzle::decks(&definition)?;
    let title = definition["title"].as_str().ok_or(UNKNOWN)?.to_owned();
    options["puzzleDefinition"] = definition;
    let deal = SoloDeal {
        opening: crate::native::matches::Opening::Puzzle,
        side,
        deck: lists[side.name()].take(),
        enemy: lists[side.other().name()].take(),
        title: Some(title),
        options,
    };
    deal.start(tx, player, &Value::from(2), p).await
}

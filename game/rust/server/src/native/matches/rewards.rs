//! Achievement evidence belongs to one authenticated timeline. A rewind can
//! retract evidence, but cannot undo a reward already owned by the account.
use super::{ManualMatch, Match, Result, Side, store::database};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::Transaction;
use trace7_live::manual::{
    Cause, Finish, Game, JournalEntry, Location, Occurrence,
    Side::{Corp, Runner},
};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Progress {
    pending: Vec<Candidate>,
    hedge: Vec<(u32, i32)>,
    prevention: Vec<(u32, i32)>,
    dives: Vec<(u64, i32)>,
    earned: [Vec<String>; 2],
}

#[derive(Serialize, Deserialize)]
struct Candidate {
    side: Side,
    goal: String,
    revision: i32,
}

/// Input balances must be read before resolving the move. The card, owner
/// and payment below come from committed facts, never an attempted play.
pub(super) struct Before {
    active: Side,
    turn: u32,
    finished: bool,
    grip: usize,
    credits: [i16; 2],
    last_click: bool,
    all_centrals: bool,
    triple_lock: bool,
    palette: bool,
    deficit: i32,
    bad_pub: u8,
    tagged: bool,
}

impl Progress {
    /// Restore verified branch evidence. Owned awards are notifications
    /// only. The player_rewards ledger remains authoritative.
    pub(super) fn restored(
        candidates: impl IntoIterator<Item = (Side, String, i32)>,
        hedge: Vec<(u32, i32)>,
        prevention: Vec<(u32, i32)>,
        earned: [Vec<String>; 2],
    ) -> Self {
        let mut progress = Self {
            hedge,
            prevention,
            earned,
            ..Default::default()
        };
        for (side, goal, rev) in candidates {
            progress.qualify(side, &goal, rev);
        }
        progress
    }

    pub(super) fn empty(&self) -> bool {
        self.pending.is_empty()
            && self.hedge.is_empty()
            && self.prevention.is_empty()
            && self.dives.is_empty()
            && self.earned.iter().all(Vec::is_empty)
    }

    pub(super) fn finalize(&mut self) {
        self.pending.clear();
        self.hedge.clear();
        self.prevention.clear();
        self.dives.clear();
    }

    pub(super) fn rewind(&mut self, to: i32) {
        self.pending.retain(|p| p.revision <= to);
        self.hedge.retain(|&(_, rev)| rev <= to);
        self.prevention.retain(|&(_, rev)| rev <= to);
        self.dives.retain(|&(_, rev)| rev <= to);
    }

    pub(super) fn project(&self, snapshot: &mut Value, seat: Side, ended: bool) {
        let earned = &self.earned[seat as usize];
        if !earned.is_empty() {
            snapshot["rewards"] = json!(earned);
        }
        if !ended {
            let pending: Vec<_> = self
                .pending
                .iter()
                .filter(|p| p.side == seat)
                .map(|p| &p.goal)
                .collect();
            if !pending.is_empty() {
                snapshot["pendingAchievements"] = json!(pending);
            }
        }
    }

    pub(super) fn before(&self, game: &ManualMatch) -> Before {
        Self::capture(game.trusted_game())
    }

    fn capture(g: &Game) -> Before {
        let centrals = ["hq", "rd", "archives"];
        let last_click = g.active == Runner && g.runner.clicks == 1;
        let palette = last_click
            && g.rig.iter().filter(|p| p.faceup).fold(0u8, |mask, p| {
                mask | match p.id.card().faction.as_str() {
                    "anarch" => 1,
                    "criminal" => 2,
                    "shaper" => 4,
                    _ => 0,
                }
            }) == 7;
        Before {
            active: g.active,
            turn: g.turn,
            finished: g.is_finished(),
            grip: g.runner.hand.len(),
            credits: [g.corp.credits, g.runner.credits],
            last_click,
            palette,
            all_centrals: g.runner.scored.len() == 2
                && centrals
                    .iter()
                    .all(|id| g.successful.servers().iter().any(|site| site == id)),
            triple_lock: g.active == Corp
                && centrals
                    .iter()
                    .all(|id| g.server(id).is_some_and(|s| s.ice.iter().any(|p| p.rezzed))),
            deficit: i32::from(g.runner.points) - i32::from(g.corp.points),
            bad_pub: g.bad_pub,
            tagged: g.runner.tags > 0,
        }
    }

    fn qualify(&mut self, side: Side, goal: &str, revision: i32) {
        if !self
            .pending
            .iter()
            .any(|p| p.side == side && p.goal == goal)
        {
            self.pending.push(Candidate {
                side,
                goal: goal.to_owned(),
                revision,
            });
        }
    }

    /// A winning steal cannot be its own prerequisite. During conversion
    /// the verified event carries the new invocation, unlike a TS log index.
    pub(super) fn record_dive(&mut self, entry: &JournalEntry, rev: i32) {
        if matches!(entry.fact, Occurrence::Scored { side: Runner, .. })
            && matches!(entry.origin.cause,Cause::Play(source) if source.print.name()=="deep_dive")
        {
            self.dives.push((entry.origin.invocation, rev));
        }
    }

    fn record(&mut self, g: &Game, before: &Before, rev: i32, human: [bool; 2]) {
        self.record_events(&g.activity().events, before, rev, human, g.is_finished());
        if let Some(winner) = g.winner
            && human[winner as usize]
        {
            self.finish(g, winner, rev);
        }
    }

    fn record_events(
        &mut self,
        events: &[JournalEntry],
        before: &Before,
        rev: i32,
        human: [bool; 2],
        finished: bool,
    ) {
        for entry in events {
            match &entry.fact {
                Occurrence::Played {
                    card,
                    from,
                    click_cost,
                    ..
                } if human[card.print.card().side as usize] => {
                    let from_grip = matches!(from, Location::Hand) && before.grip == 1;
                    // A free play granted by another effect can leave the
                    // same one-click balance as a paid play starts with.
                    let last_click = before.last_click && *click_cost == 1;
                    match card.print.name() {
                        "sure_gamble" => {
                            if before.all_centrals {
                                self.qualify(Runner, "full_house", rev);
                            }
                            if last_click && from_grip && before.credits[Runner as usize] == 5 {
                                self.qualify(Runner, "all_in", rev);
                            }
                        }
                        "hedge_fund" => {
                            if self
                                .hedge
                                .last()
                                .is_some_and(|&(turn, _)| turn == before.turn)
                            {
                                if before.deficit >= 3 {
                                    self.qualify(Corp, "bull_run", rev);
                                }
                            } else {
                                self.hedge.push((before.turn, rev));
                            }
                            if before.triple_lock {
                                self.qualify(Corp, "triple_lock", rev);
                            }
                        }
                        "vulture_fund"
                            if before.bad_pub >= 2 && before.credits[Corp as usize] == 7 =>
                        {
                            self.qualify(Corp, "junk_bonds", rev)
                        }
                        "creative_commission" if last_click && before.palette => {
                            self.qualify(Runner, "full_palette", rev)
                        }
                        "wildcat_strike" if before.tagged && from_grip => {
                            self.qualify(Runner, "nothing_to_lose", rev)
                        }
                        _ => (),
                    }
                }
                Occurrence::Sabotage {
                    source: Some(source),
                    hq,
                    cards,
                } if human[Runner as usize]
                    && source.name() == "chastushka"
                    && cards.len() > *hq =>
                {
                    self.qualify(Runner, "burn_after_reading", rev)
                }
                // The paid branch emits a buyout only after all its costs
                // have settled. Split funding and unrelated debits cannot
                // stand in for prevention.
                Occurrence::DamagePrevented(prevented)
                    if human[Corp as usize]
                        && before.active == Corp
                        && prevented.buyout == Some(Runner)
                        && prevented.card.print.name() == "measured_response"
                        && self
                            .prevention
                            .last()
                            .is_none_or(|&(turn, _)| turn != before.turn) =>
                {
                    self.prevention.push((before.turn, rev));
                }
                Occurrence::Scored { .. } if human[Runner as usize] && !finished => {
                    self.record_dive(entry, rev);
                }
                _ => (),
            }
        }
    }

    fn eligible(&self, winner: Side, reason: Option<&str>) -> Vec<String> {
        self.pending
            .iter()
            .filter(|p| {
                p.side == winner && (p.goal != "burn_after_reading" || reason == Some("exhaustion"))
            })
            .map(|p| p.goal.clone())
            .collect()
    }

    fn finish(&mut self, g: &Game, winner: Side, rev: i32) {
        let result = g.outcome.as_deref();
        let origin = result.and_then(|r| r.origin);
        let goal = match (winner, g.reason.as_deref(), result.map(|r| &r.detail)) {
            (Corp, Some("superdeep_borehole"), _) => "rock_bottom",
            (Runner, Some("jeitinho"), _) => "hat_trick",
            (Runner, Some("points"), Some(Finish::Agenda { .. }))
                if origin.is_some_and(|o| {
                    matches!(o.cause,Cause::Play(p) if p.print.name()=="deep_dive")
                        && self.dives.iter().any(|&(id, _)| id == o.invocation)
                }) =>
            {
                "double_dip"
            }
            (Corp, Some("flatline"), Some(Finish::Damage { amount, grip, .. })) => match origin
                .and_then(|o| o.cause.source())
                .map(|s| s.print.name())
            {
                Some("end_of_the_line") if *amount == grip + 1 => "cold_calculation",
                Some("measured_response")
                    if g.active == Corp
                        && self
                            .prevention
                            .last()
                            .is_some_and(|&(turn, _)| turn == g.turn) =>
                {
                    "no_refunds"
                }
                Some("orbital_superiority") if g.goal_for(Runner) - g.runner.points == 1 => {
                    "ground_control"
                }
                _ => return,
            },
            _ => return,
        };
        self.qualify(winner, goal, rev);
    }
}

impl Match {
    pub(super) fn tracks_rewards(&self) -> bool {
        self.option("runId") != "lessons"
            && ["lesson", "chapter", "puzzle"]
                .iter()
                .all(|key| self.option(key).is_null())
    }

    /// Collect evidence in the current branch and return the eligible
    /// winner, if any. Practice chapters use numeric identifiers.
    fn collect_rewards(&mut self, g: &Game, before: &Before) -> Option<Side> {
        if before.finished || !self.tracks_rewards() {
            return None;
        }
        let human = [self.owner(Corp) != "AI", self.owner(Runner) != "AI"];
        if !self.is_heist() {
            self.reward_progress.record(g, before, self.revision, human);
        }
        g.winner.filter(|s| human[*s as usize])
    }

    pub(super) async fn record_rewards(
        &mut self,
        tx: &Transaction<'_>,
        game: &ManualMatch,
        before: Before,
    ) -> Result<()> {
        let g = game.trusted_game();
        let Some(side) = self.collect_rewards(g, &before) else {
            return Ok(());
        };
        let mut awards: Vec<String> = if self.is_heist() {
            g.heist
                .as_ref()
                .ok_or(super::ARCHIVE)?
                .attempt()
                .overdrive_rewards(side, self.abandoned())
                .into_iter()
                .map(|system| format!("overdrive_{}", system.key()))
                .collect()
        } else {
            self.reward_progress.eligible(side, g.reason.as_deref())
        };
        awards.retain(|id| !self.reward_progress.earned[side as usize].contains(id));
        if awards.is_empty() {
            return Ok(());
        }
        let earned = grant(tx, self.owner(side), &awards).await?;
        self.reward_progress.earned[side as usize].extend(earned);
        Ok(())
    }
}

async fn grant(tx: &Transaction<'_>, owner: &str, awards: &[String]) -> Result<Vec<String>> {
    let rows = tx
        .query(
            "INSERT INTO player_rewards (owner,id)
            SELECT $1,id FROM unnest($2::text[]) AS t(id) ORDER BY id
            ON CONFLICT DO NOTHING RETURNING id",
            &[&owner, &awards],
        )
        .await
        .map_err(database)?;
    Ok(rows.into_iter().map(|row| row.get(0)).collect())
}

#[cfg(test)]
mod tests;

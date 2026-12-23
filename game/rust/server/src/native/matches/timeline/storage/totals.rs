//! Only an authorized seat can request a completed branch's totals. Walk
//! authenticated frames once, retaining no boards or private card data.
use super::super::Recovered;
use super::{ARCHIVE, Activity, Command, Facts, Match, Result, Side, Transaction};
use serde::Serialize;
use serde_json::{Value, json};
use trace7_live::manual::{Action, Cause, Game, Occurrence, Pool, Rule};

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Seat {
    basic_draw: u64,
    basic_credit: u64,
    spent: u64,
    non_pool: u64,
    draws: u64,
    installs: u64,
    plays: u64,
    agendas: u64,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    seats: [Seat; 2],
    runs: usize,
    successful_runs: usize,
    fired: usize,
    broken: usize,
}

#[derive(Clone, Copy)]
struct Cursor {
    serial: u32,
    turn: u32,
}

impl Cursor {
    fn at(g: &Game) -> Self {
        Self {
            serial: g.serial,
            turn: g.turn,
        }
    }
}

impl Totals {
    fn advance(
        &mut self,
        prev: Cursor,
        current: Cursor,
        by: Side,
        command: &Command,
        activity: &Activity,
    ) -> Result<()> {
        if current.turn < prev.turn || current.serial < prev.serial {
            return Err(ARCHIVE.into());
        }
        let actor = by as usize;
        let click = match command {
            Command::Move(selected) => Some(&selected.action),
            Command::Recovered(Recovered::Credit) => Some(&Action::Credit),
            Command::Recovered(Recovered::Draw) => Some(&Action::Draw),
            Command::Preference(_) => return Ok(()),
            // Playback-only imports lack the native mutation journal. Never
            // represent a partial count as a complete scorecard.
            Command::Imported(_) => return Err(ARCHIVE.into()),
            _ => None,
        };
        match click {
            Some(Action::Credit) => self.seats[actor].basic_credit += 1,
            Some(Action::Draw) => self.seats[actor].basic_draw += 1,
            _ => {}
        }
        // A redraw, the first turn and the first compulsory draw can all
        // belong to the same action. Resolve their order as recorded.
        let mut turn = prev.turn;
        for entry in &activity.events {
            match entry.fact {
                Occurrence::Turn { turn: n, .. } => turn = n,
                Occurrence::Draw { side, ref cards }
                    if turn > 0
                        && !matches!(
                            entry.origin.cause,
                            Cause::Rule(Rule::Mulligan | Rule::Setup)
                        ) =>
                {
                    self.seats[side as usize].draws += cards.len() as u64
                }
                Occurrence::Credits(t) if t.is_payment() => {
                    let paid = u64::from(t.delta.unsigned_abs());
                    let seat = &mut self.seats[t.side as usize];
                    seat.spent += paid;
                    if t.pool != Pool::Credits {
                        seat.non_pool += paid;
                    }
                }
                Occurrence::RunStarted { .. } => self.runs += 1,
                Occurrence::SuccessfulRun(_) => self.successful_runs += 1,
                Occurrence::Scored { card, side, .. } if card.print.card().points.is_some() => {
                    self.seats[side as usize].agendas += 1
                }
                Occurrence::Installed { card, .. } => {
                    self.seats[card.print.card().side as usize].installs += 1
                }
                Occurrence::Played { card, .. } => {
                    self.seats[card.print.card().side as usize].plays += 1
                }
                Occurrence::Broken { ref indices, .. } => self.broken += indices.len(),
                Occurrence::Fired { .. } => self.fired += 1,
                _ => (),
            }
        }
        Ok(())
    }

    fn finish(self) -> Value {
        json!({
            "corp": self.seats[Side::Corp as usize],
            "runner": self.seats[Side::Runner as usize],
            "runs": self.runs, "successfulRuns": self.successful_runs,
            "broken": self.broken, "fired": self.fired
        })
    }
}

/// Running totals are a disposable companion to a verified head. A missing
/// prefix makes the total unavailable until we have read the whole branch.
#[derive(Clone, Copy)]
pub(in crate::native::matches) struct Progress {
    totals: Totals,
    cursor: Cursor,
}

impl Progress {
    pub(super) fn record(
        previous: Option<Self>,
        state: &Game,
        facts: &Facts<&Command, &Activity>,
    ) -> Option<Self> {
        let cursor = Cursor::at(state);
        let mut totals = Totals::default();
        if let Some(played) = &facts.decision {
            let prior = previous?;
            totals = prior.totals;
            let empty = Activity::default();
            totals
                .advance(
                    prior.cursor,
                    cursor,
                    played.by,
                    played.command,
                    facts.activity.unwrap_or(&empty),
                )
                .ok()?;
        }
        Some(Self { totals, cursor })
    }

    pub(in crate::native::matches::timeline) fn finish(self) -> Value {
        self.totals.finish()
    }
}

impl Match {
    pub(in crate::native::matches) async fn match_totals(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<Value> {
        let path = self.branch(tx).await?;
        let mut last = None;
        let mut totals = Totals::default();
        self.visit_branch(tx, &path, |_, frame, _| {
            let rev = frame.step() as i32;
            let (game, facts): (_, Facts) =
                self.binding(rev).read_step(&frame).map_err(|_| ARCHIVE)?;
            let state = game.trusted_game();
            if state.result() != (if rev == self.head { self.winner } else { None }) {
                return Err(ARCHIVE.into());
            }
            let here = Cursor::at(state);
            match (last, &facts.decision) {
                (None, None) if rev == 0 => (),
                (Some(prior), Some(played)) => {
                    totals.advance(
                        prior,
                        here,
                        played.by,
                        &played.command,
                        &facts.activity.unwrap_or_default(),
                    )?;
                }
                _ => return Err(ARCHIVE.into()),
            }
            last = Some(here);
            Ok(())
        })
        .await?;
        Ok(totals.finish())
    }
}

#[test]
fn verified_import_counts_basic_clicks_separately_from_their_effects() {
    use super::super::Decision;
    use crate::native::matches::fixed_game;
    use Side::Runner;
    use trace7_live::manual::{Phase, id};

    let mut game = fixed_game("import-totals", "boosted")
        .trusted_game()
        .clone();
    game.turn = 2;
    game.serial = 4;
    game.side = Runner;
    game.active = Runner;
    game.phase = Phase::Action;
    game.runner.clicks = 4;
    let mut bonus = game.runner.deck.pop().unwrap();
    bonus.id = id("verbal_plasticity").unwrap();
    bonus.faceup = true;
    game.rig.push(bonus);
    let cursor = Cursor::at(&game);
    game.begin_recording();
    game.apply(Action::Draw).unwrap();
    let mut totals = Totals::default();
    // The visible action is one basic draw even when it draws multiple
    // cards. The other draws only count toward the journal-derived total.
    let draw = Decision::recovered(Runner, 2, "action", "draw");
    let command: Command =
        serde_json::from_value(serde_json::to_value(draw.command).unwrap()).unwrap();
    totals
        .advance(cursor, Cursor::at(&game), Runner, &command, game.activity())
        .unwrap();
    assert_eq!(totals.seats[Runner as usize].draws, 2);
    assert_eq!(totals.seats[Runner as usize].basic_draw, 1);
    let earlier = Decision::imported(Runner, 2, "action", "draw");
    assert!(
        totals
            .advance(
                cursor,
                Cursor::at(&game),
                Runner,
                &earlier.command,
                game.activity()
            )
            .is_err()
    );
}

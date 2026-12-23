//! Only an authorized seat can request a completed branch's totals. Walk
//! authenticated frames once, retaining no boards or private card data.
use super::{ARCHIVE, Activity, Command, Facts, Match, Played, Result, Side, Transaction};
use serde::Serialize;
use serde_json::{Value, json};
use trace7_live::manual::{Action, Cause, Game, Occurrence, Pool, Rule};

#[derive(Default, Serialize)]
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

#[derive(Default)]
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
        played: &Played,
        activity: Activity,
    ) -> Result<()> {
        if current.turn < prev.turn || current.serial < prev.serial {
            return Err(ARCHIVE.into());
        }
        let actor = played.by as usize;
        match &played.command {
            Command::Move(selected) => match selected.action {
                Action::Credit => self.seats[actor].basic_credit += 1,
                Action::Draw => self.seats[actor].basic_draw += 1,
                _ => {}
            },
            Command::Preference(_) => return Ok(()),
            // Imported play lacks the native mutation journal. Never
            // represent a partial count as a complete scorecard.
            Command::Imported(_) => return Err(ARCHIVE.into()),
            _ => {}
        }
        // A redraw, the first turn and the first compulsory draw can all
        // belong to the same action. Resolve their order as recorded.
        let mut turn = prev.turn;
        for entry in activity.events {
            match entry.fact {
                Occurrence::Turn { turn: n, .. } => turn = n,
                Occurrence::Draw { side, cards }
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
                Occurrence::Broken { indices, .. } => self.broken += indices.len(),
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
            if state.winner != (if rev == self.head { self.winner } else { None }) {
                return Err(ARCHIVE.into());
            }
            let here = Cursor::at(state);
            match (last, &facts.decision) {
                (None, None) if rev == 0 => (),
                (Some(prior), Some(played)) => {
                    totals.advance(prior, here, played, facts.activity.unwrap_or_default())?;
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

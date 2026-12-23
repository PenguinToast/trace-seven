//! Only an authorized seat can request a completed branch's totals. Walk
//! authenticated frames once, retaining no boards or private card data.
use super::{ARCHIVE, Activity, Command, Facts, Match, Played, Result, Side, Transaction};
use serde::Serialize;
use serde_json::{Value, json};
use trace7_live::manual::{Action, Game, Occurrence, Pool};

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

/// Run visits persist until the next turn. Opening positions can include
/// activity predating the puzzle, so begin at their actual cursor.
#[derive(Clone, Copy)]
struct Cursor {
    serial: u32,
    turn: u32,
    runs: usize,
    successful: usize,
}

impl Cursor {
    fn at(g: &Game) -> Self {
        Self {
            serial: g.serial,
            turn: g.turn,
            runs: g.ran.len(),
            successful: g.successful.len(),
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
        let mut redraw = false;
        match &played.command {
            Command::Move(selected) => match selected.action {
                Action::Credit => self.seats[actor].basic_credit += 1,
                Action::Draw => self.seats[actor].basic_draw += 1,
                Action::Mulligan => redraw = true,
                _ => {}
            },
            Command::Preference(_) => return Ok(()),
            // Imported play lacks the native mutation journal. Never
            // represent a partial count as a complete scorecard.
            Command::Imported(_) => return Err(ARCHIVE.into()),
            _ => {}
        }
        let added = |n: usize, before| {
            n.checked_sub(if prev.serial == current.serial {
                before
            } else {
                0
            })
            .ok_or(ARCHIVE)
        };
        self.runs += added(current.runs, prev.runs)?;
        self.successful_runs += added(current.successful, prev.successful)?;
        // The last redraw can share a decision with the first compulsory
        // draw. Cards dealt during setup are not part of a turn's draws.
        if current.turn > 0 {
            for (i, count) in activity.drawn.into_iter().enumerate() {
                if !redraw || i != actor {
                    self.seats[i].draws += count;
                }
            }
        }
        for t in activity.transactions.into_iter().filter(|t| t.is_payment()) {
            let paid = u64::from(t.delta.unsigned_abs());
            let seat = &mut self.seats[t.side as usize];
            seat.spent += paid;
            if t.pool != Pool::Credits {
                seat.non_pool += paid;
            }
        }
        for event in activity.occurrences {
            match event {
                Occurrence::Agenda(side) => self.seats[side as usize].agendas += 1,
                Occurrence::Installed(side) => self.seats[side as usize].installs += 1,
                Occurrence::Played(side) => self.seats[side as usize].plays += 1,
                Occurrence::Broken(count) => self.broken += count,
                Occurrence::Fired => self.fired += 1,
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

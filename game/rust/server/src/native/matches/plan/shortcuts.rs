//! Each generated answer is a real decision. Settle timing and record a
//! checkpoint before considering any follow-up. The outer SQL transaction
//! publishes only the final state.
use super::super::{Input, Point, quota};
use super::{Action, Choice, INVALID, ManualMatch, Match, Plan, Result, Side};
use tokio_postgres::Transaction;
use trace7_live::manual::Occurrence;

impl Match {
    pub(in super::super) async fn advance(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
        side: Side,
        input: Input<'_>,
    ) -> Result<Point> {
        let preference = matches!(input, Input::Preference(_));
        let passed = matches!(&input, Input::Move(c)
            if game.trusted_game().window() == Some("response")
            && game.menu(side).get(c.index) == Some(&Action::Continue));
        let point = match input {
            Input::Move(Choice {
                plan: Plan::Archives(order),
                ..
            }) => order.play(self, tx, game, previous).await?,
            Input::Respond(action, Some((source, card))) => {
                quota::recording(self.revision, 1)?;
                let point = self
                    .advance_one(tx, game, previous, side, Input::Respond(action, None))
                    .await?;
                if let Some(i) = super::grip::payment_index(game, &source, &card) {
                    self.advance_one(tx, game, &point, side, Input::Move(i.into()))
                        .await?
                } else {
                    point
                }
            }
            Input::Move(Choice {
                index,
                plan: Plan::Grip(selection),
            }) => {
                if side != Side::Runner
                    || self.option("lesson").is_string() && self.option("unguided") != true
                {
                    return Err(INVALID.into());
                }
                selection.play(self, tx, game, previous, index).await?
            }
            Input::Move(choice) => self.play_target(tx, game, previous, side, choice).await?,
            _ => self.advance_one(tx, game, previous, side, input).await?,
        };
        if !preference
            && let Some((owner, click)) = self.after_pass(game, passed)
            && quota::recording(
                self.revision,
                u8::from(matches!(click.plan, Plan::Target(_))),
            )
            .is_ok()
        {
            return self.play_target(tx, game, &point, owner, click).await;
        }
        Ok(point)
    }

    async fn play_target(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
        side: Side,
        choice: Choice,
    ) -> Result<Point> {
        let Plan::Target(target) = choice.plan else {
            return self
                .advance_one(tx, game, previous, side, Input::Move(choice))
                .await;
        };
        if side != Side::Runner {
            return Err(INVALID.into());
        }
        let action = game.menu(side).get(choice.index).ok_or(INVALID)?;
        let bound = target.bind(game.trusted_game(), action).ok_or(INVALID)?;
        let first = Input::Move(choice.index.into());
        let point = self.advance_one(tx, game, previous, side, first).await?;
        if !game
            .trusted_game()
            .activity()
            .events
            .iter()
            .any(|entry| matches!(entry.fact, Occurrence::RunStarted { .. }))
            && let Some(index) = bound.follow(game.trusted_game(), game.menu(side))
        {
            return self
                .advance_one(tx, game, &point, side, Input::Move(index.into()))
                .await;
        }
        Ok(point)
    }
}

/// Resolve an authored action in the editor or a demonstration. Share the
/// live iterators so a fresh prompt always interrupts the remaining answers.
impl Choice {
    pub(in super::super) fn apply_scripted(
        self,
        game: &mut ManualMatch,
        side: Side,
        timing: &mut super::super::Timing,
    ) -> Result<()> {
        let mut step = |game: &mut ManualMatch, choice: Choice| {
            timing.configure(game);
            choice.apply(game, side)?;
            timing.settle(game)
        };
        match self.plan {
            Plan::Grip(selection) if side == Side::Runner => {
                let mut sequence = super::grip::Sequence::new(game, selection, self.index)?;
                step(game, self.index.into())?;
                while let Some(choice) = sequence.next(game) {
                    step(game, choice)?;
                }
            }
            Plan::Archives(order) if side == Side::Runner => {
                let mut sequence = super::archives::Sequence::new(game, order);
                let index = sequence.next(game).ok_or(INVALID)?;
                step(game, index.into())?;
                while let Some(index) = sequence.next(game) {
                    step(game, index.into())?;
                }
            }
            _ => step(game, self)?,
        }
        Ok(())
    }
}

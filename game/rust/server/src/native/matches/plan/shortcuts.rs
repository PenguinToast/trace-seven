//! Each generated answer is a real decision. Settle timing and record a
//! checkpoint before considering any follow-up. The outer SQL transaction
//! publishes only the final state.
use super::super::{Input, Point, Timing, quota};
use super::{Action, Choice, INVALID, ManualMatch, Match, Plan, Result, Side, Target};
use crate::native::spans::Span;
use tokio_postgres::Transaction;
use trace7_live::manual::BoundTarget;
use trace7_live::manual::priority::PaidWindow;

/// Only the first step is unconditional. Both callers must settle that
/// step before asking the bound destination for its ordinary menu index.
fn target_steps<'a>(
    game: &ManualMatch,
    side: Side,
    index: usize,
    target: &'a Target,
) -> Result<(Choice, BoundTarget<'a>)> {
    if side != Side::Runner {
        return Err(INVALID.into());
    }
    let action = game.menu(side).get(index).ok_or(INVALID)?;
    let bound = target.bind(game.trusted_game(), action).ok_or(INVALID)?;
    Ok((index.into(), bound))
}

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
            if game.trusted_game().paid_window() == Some(PaidWindow::Response)
            && game.menu(side).get(c.index) == Some(&Action::Continue));
        let point = match input {
            Input::Move(Choice {
                plan: Plan::Archives(order),
                ..
            }) => order.play(self, tx, game, previous).await?,
            Input::Respond(action, Some((first, card))) => {
                quota::recording(self.revision, 1)?;
                let point = self
                    .advance_one(tx, game, previous, side, Input::Respond(action, None))
                    .await?;
                if let Some(i) = super::grip::payment_index(game, &first, &card) {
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
        let (first, bound) = target_steps(game, side, choice.index, &target)?;
        let point = self
            .advance_one(tx, game, previous, side, Input::Move(first))
            .await?;
        if let Some(index) = bound.follow(game.trusted_game(), game.menu(side)) {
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
    /// Timing is part of an ordinary decision in both live play and the
    /// editor. The live caller additionally records a separate checkpoint.
    pub(in super::super) fn play_step(
        self,
        game: &mut ManualMatch,
        side: Side,
        timing: &mut Timing,
    ) -> Result<bool> {
        timing.configure(game);
        timing.before_choice(game, self.index)?;
        timing.plan_approach(game, self.index, self.pass_on_approach())?;
        let failure = self.invalid_selection();
        Span::APPLY
            .sync_result(|| self.apply(game, side))
            .map_err(|_| failure.message())?;
        timing.settle_move(game, Some(side))
    }

    pub(in super::super) fn apply_scripted(
        self,
        game: &mut ManualMatch,
        side: Side,
        timing: &mut Timing,
    ) -> Result<()> {
        let mut step =
            |game: &mut ManualMatch, choice: Choice| choice.play_step(game, side, timing).map(drop);
        match self.plan {
            Plan::Target(target) => {
                let (first, bound) = target_steps(game, side, self.index, &target)?;
                step(game, first)?;
                if let Some(index) = bound.follow(game.trusted_game(), game.menu(side)) {
                    step(game, index.into())?;
                }
            }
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

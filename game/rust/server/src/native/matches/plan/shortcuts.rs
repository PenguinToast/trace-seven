//! Live play, demonstrations and the editor consume the same sequence.
//! Only the first action is authorized now. Settle it fully before asking
//! whether the next ordinary decision still matches the private intent.
use super::super::{Input, Point, Timing, quota};
use super::{Action, Choice, INVALID, ManualMatch, Match, Plan, Result, Side, archives, grip};
use crate::native::spans::Span;
use tokio_postgres::Transaction;
use trace7_live::manual::BoundTarget;
use trace7_live::manual::priority::PaidWindow;

pub(in super::super) enum Follow<'a> {
    Done,
    Target(BoundTarget<'a>),
    Grip(Box<grip::Sequence>),
    Archives(Box<archives::Sequence>),
}

impl Follow<'_> {
    pub(in super::super) fn next(&mut self, game: &ManualMatch) -> Option<Choice> {
        let index = match self {
            Self::Done => return None,
            Self::Target(bound) => {
                let next = bound.follow(game.trusted_game(), game.menu(Side::Runner));
                *self = Self::Done;
                next?
            }
            Self::Grip(sequence) => return sequence.next(game),
            Self::Archives(sequence) => sequence.next(game)?,
        };
        Choice::single(game, Side::Runner, index).ok()
    }

    // A grip combo reserves the entire sequence. Archives can stop
    // between cards if there is no room for another checkpoint.
    fn reserve(&self) -> Result<u8> {
        match self {
            Self::Grip(sequence) => sequence.reserve(),
            _ => Ok(0),
        }
    }
}

impl Choice {
    pub(in super::super) fn steps(&self, game: &ManualMatch) -> Result<(Choice, Follow<'_>)> {
        let index = self.index(game)?;
        let follow = match &self.selected.plan {
            Plan::Target(target) => Follow::Target(
                target
                    .bind(game.trusted_game(), self.action())
                    .ok_or(INVALID)?,
            ),
            Plan::Grip(selection) => Follow::Grip(Box::new(grip::Sequence::new(
                game,
                selection.clone(),
                index,
            )?)),
            Plan::Archives(order) => {
                let mut sequence = archives::Sequence::new(game, order.clone());
                if sequence
                    .next(game)
                    .and_then(|i| game.menu(Side::Runner).get(i))
                    != Some(self.action())
                {
                    return Err(INVALID.into());
                }
                Follow::Archives(Box::new(sequence))
            }
            _ => return Ok((self.clone(), Follow::Done)),
        };
        if self.side != Side::Runner {
            return Err(INVALID.into());
        }
        Ok((Choice::single(game, self.side, index)?, follow))
    }

    pub(in super::super) fn play_step(
        self,
        game: &mut ManualMatch,
        side: Side,
        timing: &mut Timing,
    ) -> Result<bool> {
        timing.configure(game);
        let approach = self.pass_on_approach();
        let failure = self.invalid_selection();
        Span::APPLY
            .sync_result(|| {
                self.apply_checked(game, side, |current, index| {
                    timing.before_choice(current, index)?;
                    timing.plan_approach(current, index, approach)
                })
            })
            .map_err(|_| failure.message())?;
        timing.settle_move(game, Some(side))
    }

    pub(in super::super) fn apply_scripted(
        self,
        game: &mut ManualMatch,
        side: Side,
        timing: &mut Timing,
    ) -> Result<()> {
        let (first, mut follow) = self.steps(game)?;
        first.play_step(game, side, timing)?;
        while let Some(choice) = follow.next(game) {
            choice.play_step(game, side, timing)?;
        }
        Ok(())
    }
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
            && *c.action() == Action::Continue);
        let point = match input {
            Input::Respond(action, Some((first, card))) => {
                quota::recording(self.revision, 1)?;
                let point = self
                    .advance_one(tx, game, previous, side, Input::Respond(action, None))
                    .await?;
                if let Some(i) = grip::payment_index(game, &first, &card) {
                    let payment = Choice::single(game, side, i)?;
                    self.advance_one(tx, game, &point, side, Input::Move(payment))
                        .await?
                } else {
                    point
                }
            }
            Input::Move(choice) => self.play_steps(tx, game, previous, side, choice).await?,
            _ => self.advance_one(tx, game, previous, side, input).await?,
        };
        if !preference
            && let Some((owner, click)) = self.after_pass(game, passed)
            && quota::recording(
                self.revision,
                u8::from(matches!(click.selected.plan, Plan::Target(_))),
            )
            .is_ok()
        {
            return self.play_steps(tx, game, &point, owner, click).await;
        }
        Ok(point)
    }

    async fn play_steps(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
        side: Side,
        choice: Choice,
    ) -> Result<Point> {
        if choice.side != side
            || (matches!(choice.selected.plan, Plan::Grip(_))
                && self.option("lesson").is_string()
                && self.option("unguided") != true)
        {
            return Err(INVALID.into());
        }
        let (first, mut follow) = choice.steps(game)?;
        quota::recording(self.revision, follow.reserve()?)?;
        let mut point = self
            .advance_one(tx, game, previous, side, Input::Move(first))
            .await?;
        while let Some(next) = follow.next(game) {
            if matches!(follow, Follow::Archives(_)) && quota::recording(self.revision, 0).is_err()
            {
                break;
            }
            point = self
                .advance_one(tx, game, &point, side, Input::Move(next))
                .await?;
        }
        Ok(point)
    }
}

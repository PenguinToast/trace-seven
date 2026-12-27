//! A timer and the player's Next button use the same two-phase decision.
//! Capture a private position in one read snapshot, plan without a database
//! connection, then consume the offer once under the normal writer locks.
use super::{
    ARCHIVE, INVALID, Identity, ManualMatch, Match, Point, Result, STALE, UNAVAILABLE, Update, bot,
    store::{PuzzleProgress, database},
};
use serde_json::Value;
use tokio_postgres::Transaction;
use trace7_live::manual::Frame;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::native) enum Mode {
    Timer,
    Next,
}

struct Turn {
    saved: Match,
    seal: Vec<u8>,
    game: ManualMatch,
    point: Point,
    mode: Mode,
}

pub(in crate::native) struct Offer(Box<Turn>);

pub(in crate::native) struct Choice {
    turn: Box<Turn>,
    progress: Option<PuzzleProgress>,
    // A stale plan's error belongs to that obsolete offer, too.
    choice: Result<bot::Plan>,
}

impl Offer {
    pub(in crate::native) async fn read(
        tx: &Transaction<'_>,
        who: &Identity,
        id: &str,
        revision: Option<i32>,
        mode: Mode,
    ) -> Result<Option<Self>> {
        // Seal the entire stored document, including options, lesson state,
        // seats and branch. Revisions alone don't cover changes to settings.
        let Some(row) = tx
            .query_opt(
                "SELECT data,sha256(jsonb_send(data)) FROM native_matches
             WHERE id=$1 AND owners @> ARRAY[$2::text]",
                &[&id, &who.owner],
            )
            .await
            .map_err(database)?
        else {
            return if mode == Mode::Next {
                Err(UNAVAILABLE.into())
            } else {
                Ok(None)
            };
        };
        let saved = Match::owned(&row, id, &who.owner)?;
        saved.authorize_neural(tx, who).await?;
        let side = saved.player(&who.owner, who.user.is_some())?;
        if saved.winner.is_some()
            || saved.owner(side.other()) != "AI"
            || !saved.option("room").is_null()
        {
            return if mode == Mode::Next {
                Err(INVALID.into())
            } else {
                Ok(None)
            };
        }
        if revision != Some(saved.revision) || saved.paused_from().is_some() != (mode == Mode::Next)
        {
            return Ok(None);
        }
        let (game, point) = saved.position(tx, saved.head).await?;
        if !saved.bot_turn(&game) {
            return Ok(None);
        }
        Ok(Some(Self(Box::new(Turn {
            saved,
            seal: row.get(1),
            game,
            point,
            mode,
        }))))
    }

    pub(in crate::native) fn plan(mut self) -> Choice {
        let progress = self.0.saved.puzzle_progress();
        let choice = self.0.saved.plan_opponent(&self.0.game, &self.0.point);
        Choice {
            turn: self.0,
            progress,
            choice,
        }
    }
}

impl Choice {
    pub(in crate::native) fn match_id(&self) -> &str {
        &self.turn.saved.id
    }

    pub(in crate::native) async fn apply(
        self,
        tx: &Transaction<'_>,
        who: &Identity,
    ) -> Result<Option<Update>> {
        let mut turn = self.turn;
        let saved = &mut turn.saved;
        // Lock the current document only if this exact offer is still live.
        // An append, rewind, changed setting or reassigned seat invalidates
        // both the speculative decision and any memory produced by planning.
        let Some(row) = crate::native::spans::Span::LOCK
            .run(tx.query_opt(
                "SELECT s.parent,s.frame FROM native_matches m
             LEFT JOIN native_steps s ON s.id=m.id AND s.rev=$4 AND octet_length(s.frame)<=$5
             WHERE m.id=$1 AND m.owners @> ARRAY[$2::text] AND sha256(jsonb_send(m.data))=$3
             FOR UPDATE OF m",
                &[
                    &saved.id,
                    &who.owner,
                    &turn.seal,
                    &saved.head,
                    &(Frame::MAX_ENCODED_BYTES as i32),
                ],
            ))
            .await
            .map_err(database)?
        else {
            return Ok(None);
        };
        saved.check_recording()?;
        saved.authorize_neural(tx, who).await?;
        saved.player(&who.owner, who.user.is_some())?;
        if row.get::<_, Option<i32>>(0) != Some(turn.point.parent)
            || !row
                .get::<_, Option<&[u8]>>(1)
                .is_some_and(|bytes| turn.point.matches_wire(saved, bytes))
        {
            return Err(ARCHIVE.into());
        }
        if turn.mode == Mode::Next {
            saved.settings.remove("opponentMove");
        }
        let point = saved
            .apply_opponent(tx, &mut turn.game, turn.point, self.choice?)
            .await?;
        saved.persist(tx).await?;
        saved.save_puzzle_progress(tx, self.progress).await?;
        Ok(Some(saved.publish(
            &turn.game,
            &point,
            Value::Null,
            saved.winner.is_some(),
        )?))
    }

    pub(in crate::native) async fn step(
        choice: Option<Self>,
        tx: &Transaction<'_>,
        who: &Identity,
    ) -> Result<Update> {
        choice
            .ok_or(STALE)?
            .apply(tx, who)
            .await?
            .ok_or_else(|| STALE.into())
    }
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_changed_offer_discards_even_a_failed_plan_and_next_consumes_one_pause() {
    use super::{Timing, fixed_game, test_seats};
    use crate::native::{KEY, testdb};
    use serde_json::json;

    testdb::isolated(|mut db| async move {
        KEY.get_or_init(|| [42; 32]);
        let mut game = fixed_game("solo", "boosted");
        let timing = Timing::manual();
        timing.configure(&mut game);
        let bot = game.trusted_game().side;
        let mut seats = test_seats();
        seats[bot.name()]["owner"] = json!("AI");
        seats[bot.name()]["account"] = json!(false);
        let mut m: Match = serde_json::from_value(json!({
            "id":"offer", "title":"Solo", "seed":"solo", "at":1,
            "branch":0, "head":0, "revision":0, "score":{}, "seats":seats
        }))
        .unwrap();
        let who = Identity::fixture(m.owner(bot.other()).into(), Some("Player".into()), None);
        m.track(&game);
        let tx = db.transaction().await.unwrap();
        m.insert(&tx).await.unwrap();
        m.record(&tx, &game, -1, None, None, timing).await.unwrap();
        let mut timer = Offer::read(&tx, &who, &m.id, Some(0), Mode::Timer)
            .await
            .unwrap()
            .unwrap()
            .plan();
        tx.commit().await.unwrap();

        // A lesson setting can change while planning without a new branch,
        // board, owner, AI seat or revision. Its new offer must not pause.
        let tx = db.transaction().await.unwrap();
        m.settings.insert("unguided".into(), true.into());
        m.persist(&tx).await.unwrap();
        timer.choice = Err("obsolete error".into());
        assert!(timer.apply(&tx, &who).await.unwrap().is_none());
        m.settings.insert("opponentSteps".into(), true.into());
        m.settings
            .insert("opponentMove".into(), json!({"at":0,"from":0}));
        m.persist(&tx).await.unwrap();
        assert!(
            Offer::read(&tx, &who, &m.id, Some(0), Mode::Timer)
                .await
                .unwrap()
                .is_none()
        );
        let pending = Offer::read(&tx, &who, &m.id, Some(0), Mode::Next)
            .await
            .unwrap()
            .unwrap();
        m.branch += 1;
        m.persist(&tx).await.unwrap();
        assert_eq!(
            Choice::step(Some(pending.plan()), &tx, &who)
                .await
                .err()
                .as_deref(),
            Some(STALE)
        );
        let a = Offer::read(&tx, &who, &m.id, Some(0), Mode::Next)
            .await
            .unwrap()
            .unwrap();
        let b = Offer::read(&tx, &who, &m.id, Some(0), Mode::Next)
            .await
            .unwrap()
            .unwrap();
        tx.commit().await.unwrap();

        let (a, b) = (a.plan(), b.plan());
        let tx = db.transaction().await.unwrap();
        Choice::step(Some(a), &tx, &who).await.unwrap();
        tx.commit().await.unwrap();
        let tx = db.transaction().await.unwrap();
        assert_eq!(
            Choice::step(Some(b), &tx, &who).await.err().as_deref(),
            Some(STALE)
        );
        let current = Match::load(&tx, &m.id, &who.owner, false).await.unwrap();
        assert_eq!(current.revision, 1);
        assert_eq!(current.branch, 1);
        assert_eq!(current.option("unguided"), true);
    })
    .await;
}

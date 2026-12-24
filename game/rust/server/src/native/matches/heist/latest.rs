//! Only the latest stage across both stores can advance. The owner lock
//! makes that check and the new stage one transaction. Opening a different
//! raid never converts an active board just to check its status.
use super::{
    ARCHIVE, Attempt, Json, Match, Result, Side, Span, Transaction, Value, database, ended, now,
};
use crate::native::matches::{GameResult, import};
use serde::Deserialize;
use trace7_heist::opponent::Faction;

pub(super) struct Latest {
    pub id: String,
    pub at: u64,
    pub branch: i32,
    pub revision: i32,
    pub abandoned: bool,
    pub ended: bool,
    pub number: u64,
    pub corp: Option<Faction>,
    winner: Option<GameResult>,
    route: Route,
}

enum Route {
    Native(Box<Match>, Box<Attempt>),
    Recorded {
        heist: Value,
        package: Option<String>,
    },
}

impl Latest {
    pub(super) async fn abandon(
        self,
        tx: &Transaction<'_>,
        owner: &str,
    ) -> Result<Option<Box<Match>>> {
        match self.route {
            Route::Native(m, _) => Ok(Some(m)),
            Route::Recorded { heist, .. }
                if self.winner.is_some() || import::retired_heist(&heist) =>
            {
                abandon_recorded(tx, owner, &self.id).await?;
                Ok(None)
            }
            Route::Recorded { .. } => Err(ARCHIVE.into()),
        }
    }

    #[cfg(test)]
    pub(super) fn into_native(self) -> Option<Box<Match>> {
        match self.route {
            Route::Native(m, _) => Some(m),
            Route::Recorded { .. } => None,
        }
    }

    pub(super) fn continuation(self) -> Result<(bool, Attempt, String)> {
        let winner = self
            .winner
            .filter(|_| !self.abandoned && !self.ended)
            .ok_or("This job cannot advance.")?;
        let (previous, private) = match self.route {
            Route::Native(m, attempt) => (*attempt, m.private_deal()?.to_owned()),
            Route::Recorded { heist, package } => (
                import::restore_heist(&heist).map_err(|_| ARCHIVE)?,
                package.filter(|s| !s.is_empty()).ok_or(ARCHIVE)?,
            ),
        };
        Ok((winner == Side::Runner.into(), previous, private))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recorded {
    id: String,
    at: u64,
    branch: i32,
    revision: i32,
    winner: Option<GameResult>,
    win_condition: Option<String>,
    heist: Value,
    heist_seed: Option<String>,
    #[serde(default)]
    heist_abandoned: bool,
}

pub(super) async fn lock(
    tx: &Transaction<'_>,
    owner: &str,
    abandon: Option<&str>,
) -> Result<Option<Latest>> {
    Span::LOCK.run(tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':native-heist:' || $1,0))",&[&owner])).await.map_err(database)?;
    // A finished or expired job still determines the next attempt number.
    // Compare creation time, never the time its recording was imported.
    let sql = format!(
        "SELECT id,legacy,live FROM (
           SELECT id,false AS legacy,false AS live,(data->>'at')::bigint AS created
           FROM native_matches WHERE owners @> ARRAY[$2::text]
             AND (data ? 'heistSeed' OR data ? 'heistResult') AND data#>>'{{seats,runner,owner}}'=$2
             AND COALESCE((data->>'guestExpiresAt')::bigint > $1,true)
           UNION ALL
           SELECT m.id,true,({live}),(m.summary).at
           FROM matches m WHERE c='AI' AND r=$2 AND (m.summary).kind='solo'
             AND coalesce((m.summary).guest_expires > $1,true)
             AND data::json->>'heist' IS NOT NULL AND NOT {copied}
         ) jobs ORDER BY created DESC,id DESC LIMIT 1",
        live = import::LIVE,
        copied = import::COPIED,
    );
    let Some(row) = tx
        .query_opt(&sql, &[&(now() as i64), &owner])
        .await
        .map_err(database)?
    else {
        return Ok(None);
    };
    let id: &str = row.try_get(0).map_err(database)?;
    let legacy: bool = row.try_get(1).map_err(database)?;
    let live: bool = row.try_get(2).map_err(database)?;
    if legacy {
        let row = tx
            .query_one(
                "SELECT data FROM matches WHERE id=$1 AND c='AI' AND r=$2
                AND data::json#>>'{seats,runner,owner}'=$2
                AND data::json#>>'{seats,corp,owner}'='AI' AND data::json->>'room' IS NULL
                AND puzzle_id IS NULL AND coalesce((summary).guest_expires > $3,true)
                FOR UPDATE",
                &[&id, &owner, &(now() as i64)],
            )
            .await
            .map_err(database)?;
        let m: Recorded =
            serde_json::from_str(row.try_get(0).map_err(database)?).map_err(|_| ARCHIVE)?;
        if m.id != id || owner == "AI" {
            return Err(ARCHIVE.into());
        }
        if live && abandon == Some(id) && !import::retired_heist(&m.heist) {
            // An executable game must record an actual concession. Load the
            // native row below even if a racing watch won the transfer.
            import::resume_owned(tx, owner, id)
                .await
                .map_err(|_| ARCHIVE)?;
        } else {
            // An old deal cannot be regenerated with current decks. Leave its
            // board intact, but let the owner explicitly retire the route.
            return Ok(Some(Latest {
                id: m.id,
                at: m.at,
                branch: m.branch,
                revision: m.revision,
                ended: m.winner.is_some()
                    && ended(m.heist["job"] == "hq", m.win_condition.as_deref()),
                abandoned: m.heist_abandoned || (m.winner.is_none() && !live),
                winner: m.winner,
                number: m.heist["attempt"].as_u64().ok_or(ARCHIVE)?,
                corp: Option::deserialize(&m.heist["corp"]).map_err(|_| ARCHIVE)?,
                route: Route::Recorded {
                    heist: m.heist,
                    package: m.heist_seed,
                },
            }));
        }
    }
    let row = Span::LOCK
        .run(tx.query_one(
            "SELECT data FROM native_matches WHERE id=$1 AND owners @> ARRAY[$2::text] FOR UPDATE",
            &[&id, &owner],
        ))
        .await
        .map_err(database)?;
    let Json(m): Json<Match> = row.try_get(0).map_err(database)?;
    if m.id != id
        || m.owner(Side::Corp) != "AI"
        || !m.option("room").is_null()
        || m.seat(owner)? != Side::Runner
        || m.guest_expires_at.is_some_and(|t| t <= now())
    {
        return Err(ARCHIVE.into());
    }
    m.check_result()?;
    if abandon == Some(id) && m.open_expired(now()) {
        m.check_recording()?;
    }
    let attempt = m.attempt(tx).await?;
    Ok(Some(Latest {
        id: m.id.clone(),
        at: m.at,
        branch: m.branch,
        revision: m.revision,
        ended: m.ended(&attempt),
        abandoned: m.abandoned(),
        winner: m.winner,
        number: attempt.route.attempt,
        corp: Some(attempt.opponent.corp),
        route: Route::Native(Box::new(m), Box::new(attempt)),
    }))
}

// Finished and retired raids have no executable final move. Under the
// owner and row locks, change only the unshadowed progression flag.
async fn abandon_recorded(tx: &Transaction<'_>, owner: &str, id: &str) -> Result<()> {
    let changed = tx
        .execute(
            "UPDATE matches m SET data=jsonb_set(data::jsonb, '{heistAbandoned}', 'true')::text
           WHERE id=$1 AND c='AI' AND r=$2
             AND NOT EXISTS (SELECT FROM native_matches n WHERE n.id=m.id)",
            &[&id, &owner],
        )
        .await
        .map_err(database)?;
    if changed != 1 {
        return Err(ARCHIVE.into());
    }
    Ok(())
}

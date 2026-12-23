//! Resolve an archive view in one authorized snapshot. History counts and
//! ordering use the compact trigger-maintained summary. Only the page being
//! returned needs deck identities, votes and other fields of the full save.
use super::{Connection, Output, Player, Reply, brief};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_postgres::Error;

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum View {
    Open,
    History {
        status: i32,
        page: i64,
        as_of: Option<i64>,
        size: i64,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Page {
    counts: [i64; 4],
    page: i64,
    as_of: i64,
    games: Vec<Value>,
}

const OPEN: &str = "
    SELECT allowed, id, c, r, data, NULL::text AS link_key
    FROM viewer LEFT JOIN matches m
      ON allowed AND (c=$1 OR r=$1) AND ($3 IS NOT NULL OR (m.summary).kind='solo')
        AND NOT (m.summary).finished
        AND coalesce((m.summary).guest_expires>$4, true)
        AND coalesce((m.summary).open_expires>$4, true)
    ORDER BY (m.summary).at DESC, m.id COLLATE \"C\" DESC";

// A stable cutoff excludes later starts without freezing results or privacy.
// An expired unfinished puzzle still appears under Expired. All other puzzle
// attempts live in the puzzle library. Do not load recordings here.
const HISTORY: &str = ",
    owned AS (
      SELECT m.id, (m.summary).at AS started,
        CASE WHEN (m.summary).open_expires<=$4 THEN 3
             WHEN (m.summary).finished THEN 2 ELSE 1 END AS status
      FROM matches m
      WHERE (SELECT allowed FROM viewer) AND (c=$1 OR r=$1)
        AND ($3 IS NOT NULL OR (m.summary).kind='solo')
        AND coalesce((m.summary).guest_expires>$4,true)
        AND (m.puzzle_id IS NULL OR (m.summary).open_expires<=$4)
        AND (m.summary).at<=$5
    ),
    totals AS (
      SELECT count(*) AS total, count(*) FILTER (WHERE status=1) AS active,
        count(*) FILTER (WHERE status=2) AS finished, count(*) FILTER (WHERE status=3) AS expired,
        least($7::bigint, (count(*) FILTER (WHERE $6::int=0 OR status=$6) - 1) / $8::bigint) AS page
      FROM owned
    )
    SELECT allowed, totals.*, m.id, m.c, m.r, m.data, p.link_key
    FROM viewer CROSS JOIN totals
    LEFT JOIN LATERAL (
      SELECT id, started FROM owned WHERE $6=0 OR status=$6
      ORDER BY started DESC, id COLLATE \"C\" DESC
      LIMIT $8 OFFSET totals.page*$8
    ) hit ON true
    LEFT JOIN matches m ON m.id=hit.id
    LEFT JOIN player_cards p ON p.owner=CASE WHEN m.c=$1 THEN m.r ELSE m.c END
      AND p.privacy->>'audience'='public'
    ORDER BY hit.started DESC, hit.id COLLATE \"C\" DESC";

impl Connection {
    pub(super) async fn archive(
        &mut self,
        player: &Player,
        now: i64,
        rules: &brief::Rules,
        view: View,
    ) -> Result<Reply, Error> {
        let rows = match &view {
            View::Open => self.query(player, OPEN, &[&now]).await?,
            View::History {
                status,
                page,
                as_of,
                size,
            } => {
                let cutoff = as_of.unwrap_or(now).min(now);
                self.query(player, HISTORY, &[&now, &cutoff, status, page, size])
                    .await?
            }
        };
        let Some(first) = rows.first() else {
            return Ok(Reply::Session);
        };
        let mut games = Vec::with_capacity(rows.len());
        for row in &rows {
            let Some(data) = row.try_get::<_, Option<&str>>("data")? else {
                continue;
            };
            // Recheck the seat inside the document before emitting any fields
            // or a profile link. An older incompatible save can use the original
            // reader, which will authorize again and recompute the entire page.
            let keys = brief::Keys {
                id: row.try_get("id")?,
                corp: row.try_get("c")?,
                runner: row.try_get("r")?,
                profile: row.try_get("link_key")?,
            };
            let Some(game) = brief::project(data, keys, &player.owner, rules, now, &view) else {
                return Ok(Reply::Unsupported);
            };
            games.push(game);
        }
        let value = match view {
            View::Open => Output::Matches(games),
            View::History { as_of, .. } => Output::Page(Page {
                counts: [
                    first.try_get("total")?,
                    first.try_get("active")?,
                    first.try_get("finished")?,
                    first.try_get("expired")?,
                ],
                page: first.try_get("page")?,
                as_of: as_of.unwrap_or(now).min(now),
                games,
            }),
        };
        Ok(Reply::Ok { value })
    }
}

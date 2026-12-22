use super::{Connection, INVALID, Output, Player, Reply, UNAVAILABLE};
use serde::Serialize;
use std::collections::BTreeMap;
use tokio_postgres::Error;

// The same public edition policy applies to both operations. An old saved
// board or a private link grants no access to a withdrawn discussion.
macro_rules! editions {
    ($sql:literal) => {
        concat!(
            "
          , editions AS (
            SELECT edition AS id, owner AS author FROM puzzle_drafts
            WHERE edition=ANY($4::text[]) AND link_key IS NULL
            UNION ALL SELECT id, NULL FROM puzzle_catalog WHERE id=ANY($4::text[])
          ) ",
            $sql
        )
    };
}

// Aggregate separately so each player's result is counted just once
// regardless of the number of comments on that edition.
const STATS: &str = editions!(
    "
    SELECT allowed, e.id, s.*,
           (SELECT count(*) FROM puzzle_comments WHERE puzzle=e.id) AS comments
    FROM viewer LEFT JOIN editions e ON allowed
    CROSS JOIN LATERAL (
        SELECT count(*) AS players, count(*) FILTER (WHERE solved) AS solvers,
               coalesce(sum(rewinds),0)::bigint AS rewinds,
               coalesce(sum(restarts),0)::bigint AS restarts
        FROM puzzle_stats WHERE puzzle=e.id
    ) s"
);

// Return only the rendered attributes. Never pass an owner key to the app.
const COMMENTS: &str = editions!(
    "
    SELECT allowed, e.id IS NOT NULL AS available, c.*
    FROM viewer LEFT JOIN editions e ON allowed
    LEFT JOIN LATERAL (
        SELECT m.n, a.username, m.text, floor(extract(epoch FROM m.created_at)*1000)::bigint AS at,
               coalesce(m.owner=e.author,false) AS author,
               $3 IS NOT NULL AND (m.owner=$1 OR coalesce(e.author=$1,false)
                 OR EXISTS(SELECT FROM admin_accounts WHERE owner=$1)) AS can_delete
        FROM puzzle_comments m JOIN accounts a ON m.owner=a.owner
        WHERE m.puzzle=e.id AND m.n<$5 ORDER BY m.n DESC LIMIT $6
    ) c ON true ORDER BY c.n DESC"
);

const PAGE: usize = 25;
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

#[derive(Serialize)]
pub(super) struct Stats {
    players: i64,
    solvers: i64,
    rewinds: i64,
    restarts: i64,
    comments: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Comment {
    n: i64,
    name: String,
    text: String,
    at: i64,
    author: bool,
    can_delete: bool,
}

impl Connection {
    pub(super) async fn stats(&mut self, p: &Player, ids: &[String]) -> Result<Reply, Error> {
        let rows = self.query(p, STATS, &[&ids]).await?;
        if rows.is_empty() {
            return Ok(Reply::Session);
        }
        let mut stats = BTreeMap::new();
        for row in rows {
            if let Some(id) = row.try_get("id")? {
                stats.insert(
                    id,
                    Stats {
                        players: row.try_get("players")?,
                        solvers: row.try_get("solvers")?,
                        rewinds: row.try_get("rewinds")?,
                        restarts: row.try_get("restarts")?,
                        comments: row.try_get("comments")?,
                    },
                );
            }
        }
        Ok(Reply::Ok {
            value: Output::Stats(stats),
        })
    }

    pub(super) async fn comments(
        &mut self,
        p: &Player,
        puzzle: String,
        before: Option<i64>,
    ) -> Result<Reply, Error> {
        let before = before.unwrap_or(MAX_SAFE_INTEGER);
        let rows = self
            .query(p, COMMENTS, &[&vec![puzzle], &before, &(PAGE as i64 + 1)])
            .await?;
        let Some(first) = rows.first() else {
            return Ok(Reply::Session);
        };
        if !first.try_get::<_, bool>("available")? {
            return Ok(UNAVAILABLE);
        }
        if !(1..=MAX_SAFE_INTEGER).contains(&before) {
            return Ok(INVALID);
        }
        let more = rows.len() > PAGE;
        let mut comments = Vec::with_capacity(rows.len().min(PAGE));
        for row in rows.into_iter().take(PAGE) {
            if let Some(n) = row.try_get("n")? {
                comments.push(Comment {
                    n,
                    name: row.try_get("username")?,
                    text: row.try_get("text")?,
                    at: row.try_get("at")?,
                    author: row.try_get("author")?,
                    can_delete: row.try_get("can_delete")?,
                });
            }
        }
        Ok(Reply::Ok {
            value: Output::Discussion { comments, more },
        })
    }
}

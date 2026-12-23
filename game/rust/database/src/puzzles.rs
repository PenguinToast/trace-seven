use super::{Connection, INVALID, Output, Player, Reply, UNAVAILABLE};
pub use crate::catalog::Listing;
use crate::{catalog, comments};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use tokio_postgres::{
    Error, Row, Transaction,
    types::{ToSql, Type},
};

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

impl Reader<'_, '_> {
    pub(super) async fn stats(&mut self, p: &Player, ids: &[String]) -> Result<Reply, Error> {
        let rows = self.query(p, STATS, &[(&ids, Type::TEXT_ARRAY)]).await?;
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
            .query(
                p,
                COMMENTS,
                &[
                    (&[puzzle].as_slice(), Type::TEXT_ARRAY),
                    (&before, Type::INT8),
                    (&(PAGE as i64 + 1), Type::INT8),
                ],
            )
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

// The worker keeps prepared statements. Native commands already hold a
// transaction for the player's snapshot and receipt. Use the same SQL and
// row decoders in both paths, with explicit parameter types on the latter.
pub(super) enum Reader<'a, 'b> {
    Cached(&'a mut Connection),
    Transaction(&'a Transaction<'b>),
}

impl Reader<'_, '_> {
    pub(super) async fn query(
        &mut self,
        p: &Player,
        sql: &'static str,
        params: &[(&(dyn ToSql + Sync), Type)],
    ) -> Result<Vec<Row>, Error> {
        match self {
            Self::Cached(connection) => {
                connection
                    .query(p, sql, &params.iter().map(|(v, _)| *v).collect::<Vec<_>>())
                    .await
            }
            Self::Transaction(tx) => {
                let mut all: Vec<(&(dyn ToSql + Sync), Type)> =
                    Vec::with_capacity(3 + params.len());
                all.extend([
                    (&p.owner as &(dyn ToSql + Sync), Type::TEXT),
                    (&p.session, Type::TEXT),
                    (&p.user, Type::TEXT),
                ]);
                all.extend_from_slice(params);
                let mut rows = tx
                    .query_typed(&format!("{} {sql}", super::VIEWER), &all)
                    .await?;
                if let Some(row) = rows.first()
                    && !row.try_get::<_, bool>("allowed")?
                {
                    rows.clear();
                }
                Ok(rows)
            }
        }
    }
}

pub enum Query {
    Catalog,
    Community {
        before: Option<String>,
    },
    Edition {
        puzzle: String,
        key: Option<String>,
        now: i64,
    },
    Drafts,
    Draft(String),
    DraftSummary(String),
    Stats(Vec<String>),
    Discussion {
        puzzle: String,
        before: Option<i64>,
    },
    Post {
        puzzle: Option<String>,
        text: String,
    },
    Delete {
        puzzle: Option<String>,
        n: Option<i64>,
    },
    DeleteDraft {
        draft: Option<String>,
        revision: Option<i64>,
    },
}

/// A listing still contains private setup data. Project it to the selected
/// clues before sending it to a player. Never serialize this enum directly.
pub enum Data {
    Project(Vec<Listing>),
    Ready(Value),
}

const FAILED: &str = "Could not load this puzzle.";
const PRIVATE: [&str; 6] = [
    "moves",
    "replies",
    "preferWhen",
    "decisions",
    "defense",
    "alternatives",
];
fn omit() -> [String; 6] {
    PRIVATE.map(str::to_owned)
}

/// Runs inside the command transaction, after its shared owner lock and
/// session check. The caller commits comment changes with the receipt.
pub async fn execute(
    tx: &Transaction<'_>,
    owner: &str,
    user: Option<&str>,
    session: Option<&str>,
    query: Query,
) -> Result<Data, &'static str> {
    let p = &Player {
        owner: owner.into(),
        user: user.map(str::to_owned),
        session: session.map(str::to_owned),
    };
    let mut reader = Reader::Transaction(tx);
    let result = match query {
        Query::Catalog => reader.catalog(p, &omit()).await.map(Some),
        Query::Community { before } => reader.community(p, before, 54, &omit()).await.map(Some),
        Query::Edition { puzzle, key, now } => {
            reader.edition(p, puzzle, key, now, &omit()).await.map(Some)
        }
        Query::Stats(ids) => reader.stats(p, &ids).await.map(Some),
        Query::Discussion { puzzle, before } => reader.comments(p, puzzle, before).await.map(Some),
        _ if user.is_none() || session.is_none() => return Err("Sign in to use this feature."),
        Query::Drafts => reader.drafts(p, None).await.map(Some),
        Query::Draft(id) => reader.drafts(p, Some(id)).await.map(Some),
        Query::DraftSummary(id) => reader.draft_rows(p, Some(id), false).await.map(Some),
        Query::Post { puzzle, text } => {
            comments::Change::Post {
                puzzle,
                text: Some(text),
            }
            .apply(tx, owner)
            .await
        }
        Query::Delete { puzzle, n } => {
            comments::Change::Delete { puzzle, n }
                .apply(tx, owner)
                .await
        }
        Query::DeleteDraft { draft, revision } => {
            catalog::delete_draft(tx, owner, draft, revision).await
        }
    };
    match result.map_err(|_| FAILED)? {
        Some(Reply::Draft { value }) => serde_json::to_value(value)
            .map(Data::Ready)
            .map_err(|_| FAILED),
        Some(Reply::Ok { value }) => serde_json::to_value(value)
            .map(Data::Ready)
            .map_err(|_| FAILED),
        Some(Reply::Listing { items }) => Ok(Data::Project(items)),
        Some(Reply::Invalid { reason }) => Err(reason),
        Some(Reply::Session) => Err("Session changed. Reconnect to continue."),
        None => Ok(Data::Ready(Value::Null)),
        _ => Err(FAILED),
    }
}

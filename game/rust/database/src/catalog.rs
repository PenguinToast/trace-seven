use super::{Document, INVALID, Output, Player, Reply, UNAVAILABLE, puzzles::Reader};
use serde::Serialize;
use tokio_postgres::{Error, Row, Transaction, types::Type};

// Lock the owned draft first, like editable() in puzzleDrafts.ts. Public
// comment writes hold a conflicting SHARE lock on this same edition.
pub(super) async fn delete_draft(
    tx: &Transaction<'_>,
    owner: &str,
    draft: Option<String>,
    revision: Option<i64>,
) -> Result<Option<Reply>, Error> {
    let Some(id) = draft else {
        return Ok(Some(INVALID));
    };
    let Some(row) = tx
        .query_typed_opt(
            "SELECT revision, edition FROM puzzle_drafts WHERE id=$1 AND owner=$2 FOR UPDATE",
            &[(&id, Type::TEXT), (&owner, Type::TEXT)],
        )
        .await?
    else {
        return Ok(Some(UNAVAILABLE));
    };
    if revision != Some(i64::from(row.try_get::<_, i32>("revision")?)) {
        return Ok(Some(Reply::Invalid {
            reason: "This draft changed. Reopen it before saving.",
        }));
    }
    // The edition remains playable from pinned attempts, but its discussion
    // must be removed before the draft disappears.
    if let Some(edition) = row.try_get::<_, Option<&str>>("edition")? {
        tx.query_typed(
            "DELETE FROM puzzle_comments WHERE puzzle=$1",
            &[(&edition, Type::TEXT)],
        )
        .await?;
    }
    tx.query_typed(
        "DELETE FROM puzzle_drafts WHERE id=$1",
        &[(&id, Type::TEXT)],
    )
    .await?;
    Ok(None)
}

#[derive(Serialize)]
pub(super) struct Draft {
    id: String,
    revision: i32,
    updated: i64,
    title: String,
    side: String,
    art: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    publication: Option<Publication>,
    #[serde(skip_serializing_if = "Option::is_none")]
    puzzle: Option<Document>,
}

#[derive(Serialize)]
struct Publication {
    id: String,
    visibility: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    current: bool,
}

#[derive(Serialize)]
pub struct Listing {
    pub position: Document,
    pub alternatives: Option<i32>,
    pub edition: Option<String>,
    pub author: Option<String>,
    pub public: bool,
}

fn listings(rows: Vec<Row>, single: bool) -> Result<Reply, Error> {
    if rows.is_empty() {
        return Ok(Reply::Session);
    }
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        if let Some(position) = row.try_get("position")? {
            items.push(Listing {
                position,
                alternatives: row.try_get("alternatives")?,
                edition: row.try_get("edition")?,
                author: row.try_get("author")?,
                public: row.try_get("public")?,
            });
        }
    }
    if single && items.is_empty() {
        return Ok(UNAVAILABLE);
    }
    Ok(Reply::Listing { items })
}

impl Reader<'_, '_> {
    pub(super) async fn drafts(
        &mut self,
        p: &Player,
        draft: Option<String>,
    ) -> Result<Reply, Error> {
        let detail = draft.is_some();
        self.draft_rows(p, draft, detail).await
    }

    // Receipt confirmation must re-read publication status without pulling
    // the owner's entire recording into the server just to discard it.
    pub(super) async fn draft_rows(
        &mut self,
        p: &Player,
        draft: Option<String>,
        detail: bool,
    ) -> Result<Reply, Error> {
        const DRAFTS: &str = "
            SELECT allowed, id, revision, floor(extract(epoch FROM updated)*1000)::bigint AS updated,
                   definition->>'title' AS title, definition->>'side' AS side, definition->>'art' AS art,
                   edition, link_key, definition=published AS current,
                   CASE WHEN $5 AND $4::text IS NOT NULL THEN definition END AS puzzle
            FROM viewer LEFT JOIN puzzle_drafts d ON allowed AND $2 IS NOT NULL
              AND d.owner=$1 AND ($4::text IS NULL OR d.id=$4)
            ORDER BY d.updated DESC, id";
        let rows = self
            .query(p, DRAFTS, &[(&draft, Type::TEXT), (&detail, Type::BOOL)])
            .await?;
        if rows.is_empty() {
            return Ok(Reply::Session);
        }
        let mut drafts = Vec::with_capacity(rows.len());
        for row in rows {
            let Some(id) = row.try_get("id")? else {
                continue;
            };
            let publication = if let Some(edition) = row.try_get("edition")? {
                let key: Option<String> = row.try_get("link_key")?;
                Some(Publication {
                    id: edition,
                    visibility: if key.is_some() { "link" } else { "public" },
                    key,
                    current: row.try_get("current")?,
                })
            } else {
                None
            };
            let value = Draft {
                id,
                publication,
                revision: row.try_get("revision")?,
                updated: row.try_get("updated")?,
                title: row.try_get("title")?,
                side: row.try_get("side")?,
                art: row.try_get("art")?,
                puzzle: row.try_get("puzzle")?,
            };
            if draft.is_some() {
                return Ok(Reply::Draft { value });
            }
            drafts.push(value);
        }
        if draft.is_some() {
            return Ok(UNAVAILABLE);
        }
        Ok(Reply::Ok {
            value: Output::Drafts(drafts),
        })
    }

    // The omitted fields are the worker's privatePuzzleFields. PostgreSQL
    // filters them before transport. Keep authored intel in the engine.
    pub(super) async fn catalog(&mut self, p: &Player, omit: &[String]) -> Result<Reply, Error> {
        const CATALOG: &str = "
            SELECT allowed, definition - $4::text[] AS position,
                jsonb_array_length(definition->'alternatives') AS alternatives,
                NULL::text AS edition, NULL::text AS author, true AS public
            FROM viewer LEFT JOIN puzzle_catalog ON allowed ORDER BY ordinal";
        listings(
            self.query(p, CATALOG, &[(&omit, Type::TEXT_ARRAY)]).await?,
            false,
        )
    }

    pub(super) async fn community(
        &mut self,
        p: &Player,
        before: Option<String>,
        limit: i64,
        omit: &[String],
    ) -> Result<Reply, Error> {
        const COMMUNITY: &str = "
            SELECT allowed, d.published - $4::text[] AS position,
                jsonb_array_length(d.published->'alternatives') AS alternatives,
                d.edition, a.username AS author, true AS public
            FROM viewer LEFT JOIN puzzle_drafts d ON allowed AND d.edition IS NOT NULL AND d.link_key IS NULL
              AND ($5::text IS NULL OR (d.published_at,d.edition)<(
                SELECT published_at,edition FROM puzzle_drafts WHERE edition=$5 AND link_key IS NULL))
            LEFT JOIN accounts a ON a.owner=d.owner
            ORDER BY d.published_at DESC, d.edition DESC LIMIT $6";
        listings(
            self.query(
                p,
                COMMUNITY,
                &[
                    (&omit, Type::TEXT_ARRAY),
                    (&before, Type::TEXT),
                    (&limit, Type::INT8),
                ],
            )
            .await?,
            false,
        )
    }

    // A retained attempt grants the original, pinned edition. Never fall
    // through to the live edition if its snapshot is missing. Public status
    // always comes from current publication, independent of the saved copy.
    pub(super) async fn edition(
        &mut self,
        p: &Player,
        puzzle: String,
        key: Option<String>,
        now: i64,
        omit: &[String],
    ) -> Result<Reply, Error> {
        const EDITION: &str = "
            , attempt AS (
                SELECT m.id FROM archived_matches m WHERE m.puzzle_id=$5
                  AND ((m.c=$1 AND m.r='AI') OR (m.r=$1 AND m.c='AI'))
                  AND m.data::json->>'id'=m.id AND m.data::json->>'room' IS NULL
                  AND m.data::json#>>'{seats,corp,owner}'=m.c
                  AND m.data::json#>>'{seats,runner,owner}'=m.r
                  AND NOT EXISTS (SELECT FROM native_matches n WHERE n.id=m.id)
                  AND coalesce((m.summary).guest_expires > $7, true)
                  AND coalesce((m.summary).open_expires > $7, true)
                  AND NOT (m.summary).pruned AND coalesce((m.summary).replay_expires > $7, true)
                ORDER BY (m.summary).finished, (m.summary).at DESC, m.id DESC LIMIT 1
            ), source(definition,author) AS (
                SELECT (s.metadata#>>'{puzzle,definition}')::jsonb, s.metadata#>>'{puzzle,author}'
                FROM native_archives s JOIN attempt a ON s.id=a.id WHERE s.kind='match'
                  AND s.metadata#>>'{puzzle,definition}' IS NOT NULL
                UNION ALL
                SELECT d.published, a.username FROM puzzle_drafts d JOIN accounts a ON a.owner=d.owner
                WHERE NOT EXISTS (SELECT FROM attempt) AND d.edition=$5
                  AND $6::text IS DISTINCT FROM '' AND (d.owner=$1 OR d.link_key IS NULL OR d.link_key=$6)
            )
            SELECT allowed, definition - $4::text[] AS position,
                jsonb_array_length(definition->'alternatives') AS alternatives,
                $5::text AS edition, author,
                EXISTS(SELECT FROM puzzle_drafts WHERE edition=$5 AND link_key IS NULL) AS public
            FROM viewer LEFT JOIN source ON allowed";
        listings(
            self.query(
                p,
                EDITION,
                &[
                    (&omit, Type::TEXT_ARRAY),
                    (&puzzle, Type::TEXT),
                    (&key, Type::TEXT),
                    (&now, Type::INT8),
                ],
            )
            .await?,
            true,
        )
    }
}

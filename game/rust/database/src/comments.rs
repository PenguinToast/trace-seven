use super::{INVALID, Reply, UNAVAILABLE};
use serde::Deserialize;
use tokio_postgres::{Error, Transaction, types::Type};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(super) enum Change {
    Post {
        puzzle: Option<String>,
        text: Option<String>,
    },
    Delete {
        puzzle: Option<String>,
        n: Option<i64>,
    },
    Invalid,
}

// Hold publication steady until the mutation and its receipt have committed.
// A private link or a pinned attempt never grants access to the discussion.
const PUBLIC: &str = "
    WITH community AS (
        SELECT owner FROM puzzle_drafts WHERE edition=$1 AND link_key IS NULL FOR SHARE
    )
    SELECT owner FROM community
    UNION ALL SELECT NULL FROM puzzle_catalog WHERE id=$1";

const POST: &str = "
    INSERT INTO puzzle_comments(puzzle, owner, text)
    SELECT $1,$2,$3 WHERE (
        SELECT count(*) FROM puzzle_comments WHERE owner=$2 AND created_at > now() - interval '1 minute'
    ) < 5 RETURNING 1";

const DELETE: &str = "
    DELETE FROM puzzle_comments WHERE puzzle=$1 AND n=$2 AND
      (owner=$3 OR $4 OR EXISTS (SELECT FROM admin_accounts WHERE owner=$3))
    RETURNING 1";

impl Change {
    pub(super) async fn apply(
        self,
        tx: &Transaction<'_>,
        owner: &str,
    ) -> Result<Option<Reply>, Error> {
        let puzzle = match &self {
            Self::Post {
                puzzle,
                text: Some(text),
            } => {
                if !valid_message(text) {
                    return Ok(Some(Reply::Invalid {
                        reason: "Enter a message of 1 to 500 characters",
                    }));
                }
                puzzle
            }
            Self::Delete {
                puzzle,
                n: Some(1..=9_007_199_254_740_991),
            } => puzzle,
            _ => return Ok(Some(INVALID)),
        };
        let Some(puzzle) = puzzle else {
            return Ok(Some(INVALID));
        };
        let Some(edition) = tx.query_typed_opt(PUBLIC, &[(puzzle, Type::TEXT)]).await? else {
            return Ok(Some(UNAVAILABLE));
        };
        match &self {
            Self::Post {
                text: Some(text), ..
            } => {
                tx.query_typed_one(
                    "SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':puzzle-comment'), hashtext($1))",
                    &[(&owner, Type::TEXT)]
                ).await?;
                let posted = tx
                    .query_typed_opt(
                        POST,
                        &[
                            (puzzle, Type::TEXT),
                            (&owner, Type::TEXT),
                            (text, Type::TEXT),
                        ],
                    )
                    .await?;
                Ok(posted.is_none().then_some(Reply::Invalid {
                    reason: "Please wait before posting another comment.",
                }))
            }
            Self::Delete { n: Some(n), .. } => {
                let author: Option<&str> = edition.try_get(0)?;
                let removed = tx
                    .query_typed_opt(
                        DELETE,
                        &[
                            (puzzle, Type::TEXT),
                            (n, Type::INT8),
                            (&owner, Type::TEXT),
                            (&(author == Some(owner)), Type::BOOL),
                        ],
                    )
                    .await?;
                Ok(removed.is_none().then_some(Reply::Invalid {
                    reason: "This comment is no longer available.",
                }))
            }
            _ => Ok(Some(INVALID)),
        }
    }
}

// JS trims the message before putting it on the pipe. Match plain(..., true)
// in validation.ts, including its UTF-16 limit and Bidi_Control exclusions.
fn valid_message(text: &str) -> bool {
    !text.is_empty()
        && text.encode_utf16().count() <= 500
        && text.chars().all(|c| match c {
            '\n' | '\t' => true,
            '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => false,
            _ => !c.is_control(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_count_utf16_units_and_reject_invisible_overrides() {
        assert!(valid_message(&"🂡".repeat(250)));
        assert!(!valid_message(&"🂡".repeat(251)));
        assert!(valid_message("a\n\tb"));
        for message in ["", "a\rb", "a\0b", "a\u{202e}b", "a\u{061c}b", "a\u{2069}b"] {
            assert!(!valid_message(message));
        }
    }
}

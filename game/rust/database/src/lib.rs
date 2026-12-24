//! Native PostgreSQL access. The caller owns the connection, authorization
//! snapshot and transaction that commits each command with its receipt.
pub mod auth;
mod brief;
mod catalog;
mod comments;
mod config;
pub mod native;
pub mod puzzles;

pub use brief::{Recording, finished_brief, profile_brief, recording};
use serde::Serialize;
use serde_json::value::RawValue;
use tokio_postgres::types::Json;

type Document = Json<Box<RawValue>>;

struct Player {
    owner: String,
    user: Option<String>,
    session: Option<String>,
}

// Catalog listings require clue projection. Drafts are validated by the
// puzzle authoring service before any data goes to the browser.
enum Reply {
    Ok { value: Output },
    Listing { items: Vec<catalog::Listing> },
    Draft { value: catalog::Draft },
    Session,
    Invalid { reason: &'static str },
}

#[derive(Serialize)]
#[serde(untagged)]
enum Output {
    Stats(std::collections::BTreeMap<String, puzzles::Stats>),
    Discussion {
        comments: Vec<puzzles::Comment>,
        more: bool,
    },
    Drafts(Vec<catalog::Draft>),
}

const INVALID: Reply = Reply::Invalid {
    reason: "Invalid request",
};
const UNAVAILABLE: Reply = Reply::Invalid {
    reason: "This puzzle is no longer available.",
};

// Bind the session predicate to the same database snapshot as the read.
const VIEWER: &str = "
    WITH viewer AS (
        SELECT CASE WHEN $2::text IS NULL THEN
            $3::text IS NULL AND NOT EXISTS (SELECT FROM accounts WHERE owner=$1)
          ELSE EXISTS (SELECT FROM sessions JOIN accounts USING(owner)
                       WHERE owner=$1 AND token=$2 AND username=$3 AND expires>now())
        END AS allowed
    )";

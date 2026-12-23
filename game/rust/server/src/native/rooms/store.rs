//! Seat commands lock a room by its own ID. Viewer addresses can also be
//! watch invitations or opaque directory IDs. After lookup each endpoint
//! still checks its own permissions before projecting anything.
use super::{Result, Room, Transaction, UNAVAILABLE, database};
use crate::native::spans::Span;
use tokio_postgres::types::{Json, Type};

pub(super) enum Visit {
    Read,
    Post,
}

impl Room {
    async fn lookup(tx: &Transaction<'_>, address: &str, sql: &str) -> Result<Option<Self>> {
        let Some(row) = tx
            .query_typed_opt(sql, &[(&address, Type::TEXT)])
            .await
            .map_err(database)?
        else {
            return Ok(None);
        };
        let Json(room): Json<Self> = row.try_get("data").map_err(database)?;
        // A seat may have locked the room just before its deadline. The
        // sweeper serializes deletion with that command under the same lock.
        if room.id != row.try_get::<_, &str>("id").map_err(database)? {
            return Ok(None);
        }
        Ok(Some(room))
    }

    pub(super) async fn locked(tx: &Transaction<'_>, id: &str) -> Result<Self> {
        Span::LOCK
            .run(Self::lookup(
                tx,
                id,
                "SELECT id, data FROM native_rooms WHERE id=$1 FOR UPDATE",
            ))
            .await?
            .ok_or_else(|| UNAVAILABLE.into())
    }

    pub(super) async fn visit(
        tx: &Transaction<'_>,
        address: &str,
        mode: Visit,
    ) -> Result<Option<Self>> {
        let sql = if address.starts_with("private:") {
            "SELECT id, data FROM native_rooms WHERE 'private:' ||
             translate(rtrim(encode(sha256(convert_to(id,'UTF8')),'base64'),'='),'+/','-_')=$1"
        } else {
            "SELECT id, data FROM native_rooms WHERE id=$1 OR data->>'watchInvite'=$1"
        };
        match mode {
            Visit::Read => Self::lookup(tx, address, sql).await,
            Visit::Post => {
                Span::LOCK
                    .run(Self::lookup(tx, address, &format!("{sql} FOR UPDATE")))
                    .await
            }
        }
    }

    pub(super) async fn insert(&self, tx: &Transaction<'_>) -> Result<()> {
        tx.execute(
            "INSERT INTO native_rooms(id,data) VALUES($1,$2)",
            &[&self.id, &Json(self)],
        )
        .await
        .map_err(database)?;
        Ok(())
    }

    pub(super) async fn save(&self, tx: &Transaction<'_>) -> Result<()> {
        if self.seats.is_empty() {
            tx.execute("DELETE FROM native_rooms WHERE id=$1", &[&self.id])
                .await
                .map_err(database)?;
        } else {
            tx.execute(
                "UPDATE native_rooms SET data=$2 WHERE id=$1",
                &[&self.id, &Json(self)],
            )
            .await
            .map_err(database)?;
        }
        Ok(())
    }
}

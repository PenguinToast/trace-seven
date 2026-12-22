//! Change the human seat's opponent pace without opening a recording, changing
//! the board revision or renewing retention. The caller owns the account and
//! receipt locks and commits the new row together with its routing notice.
use super::{INVALID, Player, Reply};
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use std::{
    fmt,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio_postgres::{Error, Transaction, types::Type};

#[derive(Deserialize)]
pub(super) struct Pace {
    table: Option<String>,
    enabled: Option<bool>,
    publisher: i32,
    legacy: i32,
}

#[derive(Deserialize)]
struct Seat {
    owner: String,
}

#[derive(Deserialize)]
struct Seats {
    corp: Seat,
    runner: Seat,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    id: String,
    seats: Seats,
    room: Option<String>,
    winner: Option<String>,
    level: Option<i32>,
    guest_expires_at: Option<i64>,
    open_expires_at: Option<i64>,
    replay_expired: Option<bool>,
    replay_expires_at: Option<i64>,
    next_action: Option<IgnoredAny>,
    rewind: Option<IgnoredAny>,
}

pub(super) struct Saved {
    pub id: String,
    pub guest: bool,
    pub notice: String,
}

impl Pace {
    pub(super) async fn apply(
        self,
        tx: &Transaction<'_>,
        player: &Player,
    ) -> Result<Result<Saved, Reply>, Error> {
        let Some(id) = self.table else {
            return Ok(Err(INVALID));
        };
        let Some(row) = tx
            .query_typed_opt(
                "SELECT c,r,data FROM matches WHERE id=$1 FOR UPDATE",
                &[(&id, Type::TEXT)],
            )
            .await?
        else {
            return Ok(Err(Reply::MissingTable));
        };
        let data: &str = row.try_get("data")?;
        let Ok(m) = serde_json::from_str::<Header>(data) else {
            return Ok(Err(Reply::Unsupported));
        };
        let corp = &m.seats.corp.owner;
        let runner = &m.seats.runner.owner;
        if m.id != id
            || row.try_get::<_, &str>("c")? != corp
            || row.try_get::<_, &str>("r")? != runner
        {
            return Ok(Err(Reply::Unsupported));
        }
        let seated = corp == &player.owner || runner == &player.owner;
        let solo = m.room.is_none() && (corp == "AI" || runner == "AI");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        if m.winner.is_none() && m.open_expires_at.is_some_and(|at| at <= now) {
            return Ok(Err(if seated {
                Reply::ExpiredOpen
            } else {
                Reply::ExpiredHidden
            }));
        }
        if m.guest_expires_at.is_some_and(|at| at <= now) {
            return Ok(Err(Reply::ExpiredHidden));
        }
        if player.user.is_none() && !(solo && seated) {
            return Ok(Err(Reply::MissingTable));
        }
        if m.winner.is_some()
            && (m.replay_expired == Some(true) || m.replay_expires_at.is_some_and(|at| at <= now))
        {
            return Ok(Err(if seated {
                Reply::ExpiredReplay
            } else {
                Reply::ExpiredHidden
            }));
        }
        if !seated {
            return Ok(Err(Reply::MissingTable));
        }
        let Some(enabled) = self.enabled else {
            return Ok(Err(INVALID));
        };
        if !solo || player.owner == "AI" || m.winner.is_some() {
            return Ok(Err(INVALID));
        }
        // parseStoredMatch also migrates retired opponents and restores
        // pending action captions. Let that transaction own those saves.
        if m.level == Some(self.legacy) || m.next_action.is_some() || m.rewind.is_some() {
            return Ok(Err(Reply::Unsupported));
        }
        let Ok(updated) =
            serde_json::Deserializer::from_str(data).deserialize_map(SetPace(enabled))
        else {
            return Ok(Err(Reply::Unsupported));
        };
        tx.query_typed_one(
            "UPDATE matches SET data=$2 WHERE id=$1 RETURNING id",
            &[(&id, Type::TEXT), (&updated, Type::TEXT)],
        )
        .await?;
        Ok(Ok(Saved {
            guest: m.guest_expires_at.is_some(),
            notice: serde_json::json!({
                "match": id, "seats": [corp,runner], "publisher": self.publisher
            })
            .to_string(),
            id,
        }))
    }
}

// The ordering of card maps and exact numeric representations can affect
// deterministic restoration. Copy every other field as raw JSON, including
// fields from a newer replica, without materializing the board or AI memory.
struct SetPace(bool);
impl<'de> Visitor<'de> for SetPace {
    type Value = String;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a saved match")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<String, A::Error> {
        let mut out = String::from("{");
        while let Some((key, value)) = map.next_entry::<&str, &RawValue>()? {
            if key == "opponentSteps" {
                continue;
            }
            if out.len() > 1 {
                out.push(',');
            }
            // Borrowed keys are unescaped. Escaped keys require allocation
            // and take the compatibility path before any write.
            out.push('"');
            out.push_str(key);
            out.push_str("\":");
            out.push_str(value.get());
        }
        if self.0 {
            if out.len() > 1 {
                out.push(',');
            }
            out.push_str(r#""opponentSteps":true"#);
        }
        out.push('}');
        Ok(out)
    }
}

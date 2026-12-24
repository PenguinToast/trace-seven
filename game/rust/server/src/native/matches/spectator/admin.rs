//! Role-checked reads only. An admin watch receives no sharing keys, chat,
//! pointer grants or signed controls. A report is the only authority to
//! leave the current branch. A client-supplied step is never an authority.
use super::super::{ARCHIVE, legacy, playback};
use super::{Match, Result, Side, Transaction, Value, database, identifier, json, now};
use tokio_postgres::types::Json;

const EXPIRED: &str = "This recording expired.";
const INVALID: &str = "Invalid request";
const MISSING: &str = "This recording is unavailable.";
const ENDED: &str = "This game has ended. Open its replay instead.";
const STALE: &str = "The reported position is no longer available.";

fn index(v: &Value) -> Result<i32> {
    v.as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n >= 0)
        .ok_or_else(|| STALE.into())
}

struct Path {
    branch: i32,
    head: i32,
    side: Side,
    reported: Option<i32>,
    pinned: Option<Pinned>,
}

struct Pinned {
    version: String,
    expires: Option<i64>,
}

impl Path {
    async fn at_report(
        &mut self,
        tx: &Transaction<'_>,
        id: &str,
        report: &Value,
        native: bool,
    ) -> Result<()> {
        let report = identifier(report).ok_or(INVALID)?;
        let row=tx.query_opt("SELECT context->'position' FROM admin_reports WHERE id=$1 AND context#>>'{position,match}'=$2", &[&report,&id]).await.map_err(database)?.ok_or("This report has no position in this match.")?;
        let position: Value = row.try_get(0).map_err(database)?;
        let step = index(&position["step"])?;
        let revision = index(position.get("revision").unwrap_or(&position["step"]))?;
        let branch = index(&position["branch"])?;
        self.reported = Some(revision);
        self.side = match position["perspective"]
            .as_str()
            .filter(|p| matches!(*p, "corp" | "runner"))
            .or_else(|| position["side"].as_str())
        {
            Some("corp") => Side::Corp,
            Some("runner") => Side::Runner,
            _ => return Err(STALE.into()),
        };
        if self.branch != branch {
            let sql = if native {
                "SELECT FROM native_steps WHERE id=$1 AND rev=$2 AND octet_length(frame)>0"
            } else {
                "SELECT FROM archived_matches WHERE id=$1 AND $2=ANY(retained)"
            };
            let retained = tx
                .query_opt(sql, &[&id, &step])
                .await
                .map_err(database)?
                .is_some();
            self.head = if retained { step } else { revision };
            if native && !retained {
                // Only the stored report can select an imported fork. Never
                // retry a failed native decode against an older recording.
                let sql = format!(
                    "SELECT pin.* FROM native_matches n
                     CROSS JOIN (SELECT $2::int AS step,$3::int AS rev,$4::int AS branch,
                                        $5::bigint AS checked_at) d
                     CROSS JOIN LATERAL ({}) pin WHERE n.id=$1",
                    crate::native::reports::PINNED_FORK
                );
                if let Some(row) = tx
                    .query_opt(&sql, &[&id, &step, &revision, &branch, &(now() as i64)])
                    .await
                    .map_err(database)?
                {
                    self.head = row.try_get("head").map_err(database)?;
                    self.pinned = Some(Pinned {
                        version: row.try_get("version").map_err(database)?,
                        expires: row.try_get("expires").map_err(database)?,
                    });
                }
            }
            self.branch = branch;
        }
        Ok(())
    }
    fn stamp(&self, brief: &mut Value) {
        brief["head"] = self.head.into();
        brief["branch"] = self.branch.into();
        brief["side"] = self.side.name().into();
        if let Some(revision) = self.reported {
            brief["reportedRevision"] = revision.into();
        }
    }
}

fn validate(op: &str, winner: bool, expired: bool) -> Result<()> {
    if expired {
        return Err(EXPIRED.into());
    }
    if op == "adminSpectate" && winner {
        return Err(ENDED.into());
    }
    Ok(())
}

pub(in crate::native) async fn read(
    tx: &Transaction<'_>,
    op: &str,
    p: &Value,
    role: crate::native::admin::BoardAccess,
) -> Result<super::Update> {
    let id = identifier(&p["match"]).ok_or(INVALID)?;
    let Some(row) = tx
        .query_opt("SELECT data FROM native_matches WHERE id=$1", &[&id])
        .await
        .map_err(database)?
    else {
        return archived_board(role, tx, id, op, p)
            .await
            .map(super::super::reply);
    };
    let Json(m): Json<Match> = row.try_get(0).map_err(database)?;
    if m.id != id {
        return Err(MISSING.into());
    }
    let at = now();
    validate(
        op,
        m.winner.is_some(),
        !m.active(at) || m.recording_retired(at),
    )?;
    let watch = super::Watch {
        table: &m,
        grant: super::super::grants::View::Full,
    };
    match op {
        "adminSpectate" | "adminUpdate" => {
            let (game, point) = m.position(tx, m.head).await?;
            Ok(super::Update {
                board: Some(m.delivery(&game, &point, super::super::delivery::Audience::Admin)?),
                value: m.observer(&game, &point, "omni", None)?,
                ..Default::default()
            })
        }
        "adminLog" => watch.log(tx, p).await.map(super::super::reply),
        "adminReplay" => {
            let mut path = Path {
                branch: m.branch,
                head: m.head,
                side: if m.owner(Side::Runner) == "AI" {
                    Side::Corp
                } else {
                    Side::Runner
                },
                reported: None,
                pinned: None,
            };
            if let Some(report) = p.get("report") {
                path.at_report(tx, id, report, true).await?;
            }
            let mut brief = m.brief(path.side);
            m.designs(&mut brief);
            if m.branch != path.branch {
                brief["archivedBranch"] = true.into();
            }
            path.stamp(&mut brief);
            if let Some(pin) = path.pinned {
                let value = legacy::admin(role, tx, p, brief, path.head, op, &pin.version).await?;
                // Either deadline can pass during reconstruction.
                let at = now();
                if pin.expires.is_some_and(|end| end <= at as i64)
                    || !m.active(at)
                    || m.recording_retired(at)
                {
                    return Err(EXPIRED.into());
                }
                return Ok(super::super::reply(value));
            }
            watch
                .read_report(
                    tx,
                    path.side,
                    op,
                    p,
                    super::super::timeline::Recording {
                        head: path.head,
                        brief: &brief,
                    },
                )
                .await
                .map(super::super::reply)
        }
        _ => Err(INVALID.into()),
    }
}

async fn archived_board(
    role: crate::native::admin::BoardAccess,
    tx: &Transaction<'_>,
    id: &str,
    op: &str,
    p: &Value,
) -> Result<Value> {
    let at = now() as i64;
    let row = tx
        .query_opt(
            "SELECT data,coalesce((summary).guest_expires<=$2,false)
           OR coalesce((summary).open_expires<=$2,false)
           OR coalesce((summary).replay_expires<=$2,false)
           OR coalesce((summary).pruned,false) FROM archived_matches WHERE id=$1
           AND NOT EXISTS (SELECT FROM native_matches WHERE id=$1)",
            &[&id, &at],
        )
        .await
        .map_err(database)?
        .ok_or(MISSING)?;
    let m: Value =
        serde_json::from_str(row.try_get("data").map_err(database)?).map_err(|_| ARCHIVE)?;
    if m["id"] != id {
        return Err(MISSING.into());
    }
    validate(
        op,
        !m["winner"].is_null(),
        row.try_get(1).map_err(database)?,
    )?;
    let mut path = Path {
        branch: index(&m["branch"])?,
        head: index(&m["head"])?,
        side: if m["seats"]["runner"]["owner"] == "AI" {
            Side::Corp
        } else {
            Side::Runner
        },
        reported: None,
        pinned: None,
    };
    let mut brief = json!({"id":id,"title":m["title"],"at":m["at"],"revision":m["revision"],"winner":m["winner"],"shared":false,"share":false,"rematch":false});
    for side in ["corp", "runner"] {
        brief["deckFormats"][side] = m["seats"][side]["deck"]["format"].clone();
    }
    let mode = match op {
        "adminSpectate" | "adminUpdate" => "watch",
        "adminLog" => "log",
        "adminReplay" => {
            if let Some(report) = p.get("report") {
                path.at_report(tx, id, report, false).await?;
            }
            if m["branch"] != path.branch {
                brief["archivedBranch"] = true.into();
            }
            op
        }
        _ => return Err(INVALID.into()),
    };
    path.stamp(&mut brief);
    if mode == "log" {
        playback::log_through(p, &brief)?;
    }
    let mut value = legacy::admin(
        role,
        tx,
        p,
        brief,
        path.head,
        mode,
        m["version"].as_str().ok_or(ARCHIVE)?,
    )
    .await?;
    if mode == "watch" {
        value["admin"] = true.into();
        value["perspective"] = "omni".into();
        value["view"]["actions"] = json!([]);
        for side in ["corp", "runner"] {
            let seat = &m["seats"][side];
            let name = seat["name"].as_str().unwrap_or("Guest");
            value["spectator"][side] = if seat["account"] == true {
                format!("@{name}").into()
            } else {
                name.into()
            };
        }
    }
    Ok(value)
}

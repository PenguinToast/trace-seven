//! Backfill the original Overdrive rewards once when adopting a pre-rewards
//! database. Only settled, server-authored HQ results can earn these prints.
use serde_json::Value;
use tokio_postgres::{Error, Transaction};

pub fn overdrive_rewards(heist: &Value) -> Vec<String> {
    let Some(sites) = heist["sites"].as_array() else {
        return vec![];
    };
    if heist["security"] != 4 || heist["job"] != "hq" {
        return vec![];
    }
    let print = |s: &Value| s["system"].as_str().map(|id| format!("overdrive_{id}"));
    let stolen: Vec<_> = sites
        .iter()
        .filter(|s| s["result"] == "stolen" && s["audit"] != true)
        .filter_map(print)
        .collect();
    if !stolen.is_empty() {
        return stolen;
    }

    // Without hardware, award the single skipped feed to HQ. Older boards
    // have no route. The Floodplain connects the center and the chosen bank.
    let edition = heist["edition"].as_u64().unwrap_or_default();
    let flood = edition >= 19 && sites.iter().any(|s| s["job"] == "sluice");
    let count = if edition < 17 {
        sites.len()
    } else if flood {
        3
    } else {
        2
    };
    let feeds = &sites[sites.len().saturating_sub(count)..];
    let selected = if flood {
        sites
            .get(2..4)
            .and_then(|row| row.iter().position(|s| !s["result"].is_null()))
    } else {
        None
    };
    let mut skipped = feeds.iter().enumerate().filter(|(index, site)| {
        site["result"].is_null() && selected.is_none_or(|bank| *index == 1 || *index == bank * 2)
    });
    match (skipped.next(), skipped.next()) {
        (Some((_, site)), None) => print(site).into_iter().collect(),
        _ => vec![],
    }
}

pub(super) async fn seed(db: &Transaction<'_>) -> Result<(), Error> {
    let mut after = String::new();
    loop {
        let rows = db.query(r#"SELECT id,r,g.heist FROM matches
            CROSS JOIN LATERAL json_to_record(data::json) AS g(heist json,winner text,"heistAbandoned" boolean)
            WHERE id>$1 AND c='AI' AND r<>'AI' AND g.winner='runner' AND g."heistAbandoned" IS NOT TRUE
              AND g.heist->>'security'='4' AND g.heist->>'job'='hq'
            ORDER BY id LIMIT 128"#,&[&after]).await?;
        for row in &rows {
            let ids = overdrive_rewards(&row.try_get(2)?);
            if !ids.is_empty() {
                db.execute("INSERT INTO player_rewards (owner,id)
                      SELECT $1, id FROM unnest($2::text[]) AS t(id) ORDER BY id ON CONFLICT DO NOTHING",
                      &[&row.try_get::<_,&str>(1)?,&ids]).await?;
            }
        }
        if rows.len() < 128 {
            return Ok(());
        }
        after = rows.last().unwrap().try_get(0)?;
    }
}

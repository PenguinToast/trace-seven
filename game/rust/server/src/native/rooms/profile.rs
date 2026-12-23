//! Public profiles are opt-in. A visitor follows an unguessable link, never
//! an owner id. All queries use the authenticated repeatable-read transaction.
#[cfg(test)]
mod player_card;
mod progress;
mod records;

use super::super::account;
use super::{Identity, Result, Transaction, URL_SAFE_NO_PAD, Update, changed, database, reply};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::types::Json;

#[derive(Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Audience {
    #[default]
    Private,
    Link,
    Public,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Privacy {
    audience: Audience,
    multi: bool,
    skirmish: bool,
    solo: bool,
    created: bool,
    identities: bool,
    totals: bool,
    recent: bool,
}

fn policy(p: &Value) -> Result<Privacy> {
    if !p["privacy"].is_object() {
        return Err("Invalid request".into());
    }
    serde_json::from_value(p["privacy"].clone()).map_err(|_| "Invalid request".into())
}

pub(super) async fn save(tx: &Transaction<'_>, owner: &str, p: &Value) -> Result<Update> {
    let privacy = policy(p)?;
    let revision = p["revision"]
        .as_i64()
        .filter(|&n| (0..i64::from(i32::MAX)).contains(&n))
        .ok_or("Invalid request")? as i32;
    let rotate = super::flag(p, "rotate", false)?;
    let key = if privacy.audience == Audience::Private {
        None
    } else {
        let mut buf = [0; 24];
        getrandom::fill(&mut buf).map_err(database)?;
        Some(URL_SAFE_NO_PAD.encode(buf))
    };
    let written = if revision == 0 {
        tx.execute(
            "INSERT INTO player_cards(owner, privacy, revision, link_key)
             VALUES($1,$2,1,$3) ON CONFLICT (owner) DO NOTHING",
            &[&owner, &Json(&privacy), &key],
        )
        .await
    } else {
        tx.execute(
            "UPDATE player_cards SET privacy=$2, revision=revision+1,
             link_key=CASE WHEN $4 OR privacy->>'audience' <> $2::jsonb->>'audience'
                THEN $3 ELSE link_key END WHERE owner=$1 AND revision=$5",
            &[&owner, &Json(&privacy), &key, &rotate, &revision],
        )
        .await
    }
    .map_err(database)?;
    if written != 1 {
        return Err("Privacy settings changed. Reopen your profile and try again.".into());
    }
    // Retried commands must not recover a since-rotated capability.
    Ok(changed((revision + 1).into()))
}

pub(super) async fn read(
    tx: &Transaction<'_>,
    identity: &Identity,
    op: &str,
    p: &Value,
) -> Result<Update> {
    let mine = op == "playerCard";
    let visiting = op == "visitPlayerCard";
    let (lookup, where_clause) = if visiting {
        let Some(key) = p["key"].as_str().filter(|s| {
            s.len() == 32
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        }) else {
            return Ok(reply(Value::Null));
        };
        (
            key,
            "c.link_key=$1 AND c.privacy->>'audience' IN ('link','public')",
        )
    } else {
        if identity.user.is_none() {
            return Err("Sign in to use this feature.".into());
        }
        (identity.owner.as_str(), "a.owner=$1")
    };
    let sql = format!(
        "SELECT a.owner, username, profile::jsonb, privacy, c.revision, c.link_key
                     FROM accounts a LEFT JOIN player_cards c USING(owner) WHERE {where_clause}"
    );
    let Some(row) = tx.query_opt(&sql, &[&lookup]).await.map_err(database)? else {
        return Ok(reply(Value::Null));
    };
    let owner: &str = row.get(0);
    let profile: Value = row.try_get(2).map_err(database)?;
    let privacy = if op == "previewPlayerCard" {
        policy(p)?
    } else {
        row.get::<_, Option<Value>>(3)
            .filter(Value::is_object)
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    };
    if !mine && privacy.audience == Audience::Private {
        return Ok(reply(Value::Null));
    }
    let mut card = json!({"name":row.get::<_,&str>(1),"art":account::profile_art(&profile)});
    if mine || privacy.multi || privacy.skirmish || privacy.solo {
        let games = records::load(tx, owner, mine).await?;
        if mine || privacy.multi {
            card["multi"] = records::mode(&games, &privacy, mine, true);
        }
        if mine || privacy.skirmish {
            card["skirmish"] = records::mode(&games, &privacy, mine, false);
        }
        if mine || privacy.solo {
            card["solo"] = progress::milestones(tx, &games, &profile, mine).await?;
        }
    }
    if mine || privacy.created {
        card["created"] = progress::creations(tx, owner).await?;
    }
    if mine {
        card["privacy"] = json!(privacy);
        card["revision"] = row.get::<_, Option<i32>>(4).unwrap_or_default().into();
        if privacy.audience != Audience::Private
            && let Some(key) = row.get::<_, Option<&str>>(5)
        {
            card["key"] = key.into();
        }
    }
    Ok(reply(card))
}

/// A match stores the opponent's historical name. Only their current public
/// account may supply a link, after the caller has chosen the returned rows.
pub(in crate::native) async fn resolve_links(
    tx: &Transaction<'_>,
    seats: Vec<(&str, &mut Value)>,
) -> Result<()> {
    let mut targets = std::collections::HashMap::<&str, Vec<&mut Value>>::new();
    for (owner, seat) in seats {
        if seat["account"] == true {
            targets.entry(owner).or_default().push(seat);
        }
    }
    if targets.is_empty() {
        return Ok(());
    }
    let owners: Vec<_> = targets.keys().copied().collect();
    for row in tx.query(
        "SELECT owner,link_key FROM player_cards WHERE owner=ANY($1::text[]) AND privacy->>'audience'='public' AND link_key IS NOT NULL",
        &[&owners],
    ).await.map_err(database)?{
        if let Some(seats)=targets.remove(row.get::<_,&str>(0)) {
            for seat in seats {seat["profileKey"]=row.get::<_,&str>(1).into();}
        }
    }
    Ok(())
}

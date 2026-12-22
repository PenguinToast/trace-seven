use super::{Result, Transaction, Value, account, database, json, records::Game};
use crate::native::rooms::course;
use std::collections::HashSet;

const DAY: i64 = 86_400_000;
pub(super) async fn milestones(
    tx: &Transaction<'_>,
    games: &[Game],
    profile: &Value,
    mine: bool,
) -> Result<Value> {
    let lessons: HashSet<_> = games
        .iter()
        .filter_map(|g| course::completed(&g.brief))
        .collect();
    let (security, runners, roster) = account::heist_progress(profile);
    let day = super::super::now() / DAY;
    let mut done = HashSet::new();
    let mut today = HashSet::new();
    for g in games {
        let Some(id) = g.brief["puzzle"].as_str() else {
            continue;
        };
        if g.brief["solved"] == true {
            done.insert(id);
        }
        if g.brief["puzzleSolvedAt"]
            .as_i64()
            .is_some_and(|t| t / DAY == day)
        {
            today.insert(id);
        }
    }
    let entries = tx
        .query(
            "SELECT id,definition->>'side',(definition->>'difficulty')::int
                      FROM puzzle_catalog ORDER BY ordinal",
            &[],
        )
        .await
        .map_err(database)?;
    let solved = entries
        .iter()
        .filter(|p| done.contains(p.get::<_, &str>(0)))
        .count();
    let mut result = json!({"lessons":lessons.len(),"course":course::COUNT,"solved":solved,"official":entries.len(),
        "security":security,"runners":runners,"roster":roster});
    if mine {
        let first = if day % 2 == 1 { "corp" } else { "runner" };
        let mut buckets: [Vec<&str>; 3] = Default::default();
        for p in &entries {
            let side = p.get::<_, &str>(1);
            match p.get::<_, i32>(2) {
                1 if side == first => buckets[0].push(p.get(0)),
                2 if side != first => buckets[1].push(p.get(0)),
                n if n == 3 + (day % 2) as i32 => buckets[2].push(p.get(0)),
                _ => {}
            }
        }
        result["daily"] = buckets
            .iter()
            .filter(|pool| {
                !pool.is_empty() && today.contains(pool[(day as usize / 2) % pool.len()])
            })
            .count()
            .into();
    }
    let story = &profile["campaign"];
    if let Some(n) = story["number"].as_u64()
        && (n > 1 || story["line"] != 0 || story["phase"] != "opening")
    {
        result["chapter"] = n.into();
    }
    Ok(result)
}

// Never read draft contents, even for an owner's own profile. A link-only
// puzzle can have a live edition without being public.
pub(super) async fn creations(tx: &Transaction<'_>, owner: &str) -> Result<Value> {
    let rows=tx.query(
        "SELECT jsonb_build_object('id',edition,'title',published->>'title','art',published->>'art',
           'side',published->>'side','difficulty',(published->>'difficulty')::int,
           'stats',jsonb_build_object('players',s.players,'solvers',s.solvers,'rewinds',s.rewinds,'restarts',s.restarts))
         FROM puzzle_drafts d CROSS JOIN LATERAL (
           SELECT count(*) AS players, count(*) FILTER (WHERE solved) AS solvers,
                  coalesce(sum(rewinds),0) AS rewinds, coalesce(sum(restarts),0) AS restarts
           FROM puzzle_stats WHERE puzzle=d.edition
         ) s WHERE owner=$1 AND edition IS NOT NULL AND link_key IS NULL
         ORDER BY published_at DESC,edition",
        &[&owner],
    ).await.map_err(database)?;
    Ok(Value::Array(rows.iter().map(|row| row.get(0)).collect()))
}

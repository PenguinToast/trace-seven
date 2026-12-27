//! Keep account ids internal. Public results consist only of the requested
//! aggregate fields and (at most) three recent outcomes per enabled mode.
use super::{Privacy, Result, Transaction, Value, database, json};
pub(super) use crate::native::matches::profile::Record as Game;
use crate::native::matches::profile::{Mode, Outcome};
use std::collections::BTreeMap;

pub(super) async fn load(tx: &Transaction<'_>, owner: &str, mine: bool) -> Result<Vec<Game>> {
    let now = super::super::now();
    let mut games = Vec::new();
    // A migrated puzzle can be solved and subsequently reopened. Keep
    // that milestone on the current record even before the next finish.
    for row in tx
        .query(
            "SELECT id,data FROM native_matches WHERE owners @> ARRAY[$1::text]
             AND (data->>'winner' IS NOT NULL OR
                  (data->>'puzzle' IS NOT NULL AND data->>'solved'='true'))
             AND coalesce((data->>'guestExpiresAt')::bigint > $2,true)",
            &[&owner, &now],
        )
        .await
        .map_err(database)?
    {
        games.push(Game::native(row.get(1), row.get(0), owner)?);
    }
    for row in tx.query(
        "SELECT id,c,r,data FROM archived_matches m WHERE (c=$1 OR r=$1)
         AND NOT EXISTS (SELECT 1 FROM native_matches n WHERE n.id=m.id)
         AND coalesce((summary).guest_expires>$2,true) AND ((summary).finished OR puzzle_id IS NOT NULL)",
        &[&owner,&now],
    ).await.map_err(database)?{
        if let Some((brief,opponent))=trace7_database::profile_brief(row.get(3),row.get(0),row.get(1),row.get(2),owner,now)
            && let Some(record) = Game::archived(brief,opponent) {
            games.push(record);
        }
    }
    if games
        .iter()
        .any(|g| g.brief["level"] == crate::native::neural::LEVEL)
        && (!mine
            || !crate::native::reports::is_admin(tx, owner)
                .await
                .map_err(database)?)
    {
        games.retain(|g| g.brief["level"] != crate::native::neural::LEVEL);
    }
    if mine {
        let seats = games
            .iter_mut()
            .filter(|g| g.counts_for(Mode::Multiplayer))
            .map(|g| (g.opponent.as_str(), &mut g.brief["opponent"]))
            .collect();
        super::resolve_links(tx, seats).await?;
    }
    games.sort_unstable_by(|a, b| {
        b.brief["at"]
            .as_u64()
            .cmp(&a.brief["at"].as_u64())
            .then_with(|| b.brief["id"].as_str().cmp(&a.brief["id"].as_str()))
    });
    Ok(games)
}

#[derive(Default, serde::Serialize)]
struct Totals {
    games: usize,
    values: BTreeMap<&'static str, u64>,
    coverage: BTreeMap<&'static str, usize>,
}
impl Totals {
    fn add(&mut self, game: &Game) {
        for &(name, n) in &game.totals {
            *self.values.entry(name).or_default() += n;
            *self.coverage.entry(name).or_default() += 1;
        }
        self.games += usize::from(!game.totals.is_empty());
    }
}

fn counts(list: &[&Game]) -> Value {
    let mut v = json!({"games":list.len(),"wins":list.iter().filter(|g|g.won()).count()});
    let draws = list.iter().filter(|g| g.outcome == Outcome::Draw).count();
    if draws > 0 {
        v["draws"] = draws.into();
    }
    v
}

fn record(list: &[&Game], mine: bool, include_totals: bool) -> Value {
    let mut result = counts(list);
    let mut totals = Totals::default();
    let mut finishes = BTreeMap::new();
    for g in list {
        if g.won() {
            *finishes
                .entry(g.finish().unwrap_or("other"))
                .or_insert(0usize) += 1;
        }
        if include_totals {
            totals.add(g);
        }
    }
    result["finishes"] = json!(finishes);
    if include_totals {
        result["totals"] = json!(totals);
    }
    if mine {
        result["gamesRecent"] = Value::Array(
            list.iter()
                .take(3)
                .map(|g| {
                    let vs: Vec<_> = list
                        .iter()
                        .copied()
                        .filter(|r| r.opponent == g.opponent)
                        .collect();
                    json!({"brief":g.brief,"vs":counts(&vs)})
                })
                .collect(),
        );
    }
    result
}

pub(super) fn mode(games: &[Game], privacy: &Privacy, mine: bool, multi: bool) -> Value {
    let mode = if multi {
        Mode::Multiplayer
    } else {
        Mode::Skirmish
    };
    let games: Vec<_> = games.iter().filter(|g| g.counts_for(mode)).collect();
    let summarize = |list: &[&Game]| record(list, mine, mine || privacy.totals);
    let mut out = json!({"both":summarize(&games)});
    for side in ["corp", "runner"] {
        let by_side: Vec<_> = games
            .iter()
            .copied()
            .filter(|g| g.side.name() == side)
            .collect();
        out[side] = summarize(&by_side);
    }
    if mine || privacy.identities {
        let mut groups = BTreeMap::new();
        for g in &games {
            if let Some(id) = g.identity.as_deref() {
                groups.entry(id).or_insert_with(Vec::new).push(*g);
            }
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|(_, list)| std::cmp::Reverse(list.len()));
        out["identities"] = Value::Array(
            groups
                .into_iter()
                .map(|(id, list)| {
                    let mut rec = summarize(&list);
                    rec["id"] = id.into();
                    rec["side"] = json!(list[0].side);
                    rec
                })
                .collect(),
        );
    }
    if !mine && privacy.recent {
        out["recent"] = Value::Array(
            games
                .iter()
                .take(3)
                .map(|g| {
                    let mut v = json!({"side":g.side,"won":g.won()});
                    if let Some(finish) = g.finish() {
                        v["finish"] = finish.into();
                    }
                    v
                })
                .collect(),
        );
    }
    out
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_migrated_solved_puzzle_has_one_current_record_even_after_reopening() {
    crate::native::testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        let mut puzzle = json!({
            "id":"attempt","seed":"private","title":"Puzzle","revision":1,"branch":0,
            "head":1,"at":1,"puzzle":"proof","score":{},"solved":true,"puzzleSolvedAt":1,
            "votes":[],"shares":[],"seats":{
                "corp":{"owner":"AI","name":"Corp","account":false},
                "runner":{"owner":"player","name":"Runner","account":true}}
        });
        tx.execute(
            "INSERT INTO native_archives(kind,id,metadata,payload)
             VALUES ('match','attempt',jsonb_build_object('c','AI','r','player','data',$1::text,'puzzle',null),'')",
            &[&puzzle.to_string()],
        )
        .await
        .unwrap();
        let original = load(&tx, "player", false).await.unwrap();
        assert_eq!(original.len(), 1);
        assert_eq!(original[0].brief["branch"], 0);
        puzzle["branch"] = 1.into();
        puzzle["revision"] = 2.into();
        tx.execute(
            "INSERT INTO native_matches(id,data,owners,updated)
                 VALUES ('attempt',$1,ARRAY['AI','player'],2)",
            &[&puzzle],
        )
        .await
        .unwrap();
        let current = load(&tx, "player", false).await.unwrap();
        assert_eq!(current.len(), 1);
        assert_eq!(current[0].brief["branch"], 1);
        assert_eq!(current[0].brief["solved"], true);
        assert!(!current[0].counts_for(Mode::Skirmish));
        tx.rollback().await.unwrap();
    })
    .await;
}

#[test]
fn visitor_sees_only_allowed_aggregates_and_three_sanitized_results() {
    let games:Vec<_>=(0..5).map(|i|Game::archived(
        json!({"side":"runner","winner":"runner","id":i,"room":"private room", "reason":"private text",
            "opponent":{"name":"private name","profileKey":"private key"},"identities":{"runner":"private identity"},
            "totals":{"runner":{"spent":3},"corp":{"spent":50}}}), "private owner".into()).unwrap()
    ).collect();
    let p = Privacy {
        multi: true,
        recent: true,
        ..Default::default()
    };
    let visitor = mode(&games, &p, false, true);
    assert_eq!(
        visitor["recent"],
        json!([{"side":"runner","won":true},{"side":"runner","won":true},{"side":"runner","won":true}])
    );
    assert_eq!(
        visitor["both"],
        json!({"games":5,"wins":5,"finishes":{"other":5}})
    );
    assert!(visitor.get("identities").is_none());
    assert!(!visitor.to_string().contains("private"));
    let mine = mode(&games, &p, true, true);
    assert_eq!(mine["identities"][0]["id"], "private identity");
    assert_eq!(mine["both"]["totals"]["values"]["spent"], 15);
    assert_eq!(mine["both"]["gamesRecent"][0]["vs"]["games"], 5);
}

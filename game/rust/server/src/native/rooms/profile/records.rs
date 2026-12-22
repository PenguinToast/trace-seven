//! Keep account ids internal. Public results consist only of the requested
//! aggregate fields and (at most) three recent outcomes per enabled mode.
use super::{Privacy, Result, Transaction, Value, database, json};
use crate::native::matches;
use std::collections::BTreeMap;

pub(super) struct Game {
    pub brief: Value,
    opponent: String,
}

impl Game {
    fn new(brief: Value, mut opponent: String) -> Self {
        if opponent == "AI" {
            opponent = format!("AI:{}", brief["level"].as_u64().unwrap_or_default());
        }
        Self { brief, opponent }
    }
    fn kind(&self, multi: bool) -> bool {
        let g = &self.brief;
        if g["winner"].is_null() {
            return false;
        }
        if multi {
            return g["room"].is_string();
        }
        self.opponent.starts_with("AI:")
            && ["room", "heist", "puzzle", "chapter", "lesson", "runId"]
                .iter()
                .all(|k| g[*k].is_null())
    }
    fn won(&self) -> bool {
        self.brief["side"] == self.brief["winner"]
    }
    fn identity(&self) -> Option<&str> {
        self.brief["identities"][self.brief["side"].as_str()?].as_str()
    }
    // Unknown historical captions may contain private free text.
    pub(super) fn finish(&self) -> Option<&'static str> {
        let condition = self.brief["winCondition"]
            .as_str()
            .or_else(|| self.brief["reason"].as_str())?;
        Some(match condition {
            "points" | "Agenda points" => "points",
            "flatline" | "Flatline" => "flatline",
            "exhaustion" | "R&D exhausted" => "exhaustion",
            "concession" | "Concession" => "concession",
            "simultaneousPoints" | "Both players reached the agenda point goal" => {
                "simultaneousPoints"
            }
            "jeitinho" | "Three assassination agendas" => "jeitinho",
            "superdeep_borehole" | "Superdeep Borehole" => "superdeep_borehole",
            _ => return None,
        })
    }
}

pub(super) async fn load(tx: &Transaction<'_>, owner: &str, mine: bool) -> Result<Vec<Game>> {
    let now = super::super::now();
    let mut games = Vec::new();
    for row in tx.query(
        "SELECT id,data FROM native_matches WHERE owners @> ARRAY[$1::text]
             AND data->>'winner' IS NOT NULL AND coalesce((data->>'guestExpiresAt')::bigint > $2,true)",
        &[&owner,&now],
    ).await.map_err(database)?{
        let (brief,opponent)=matches::profile_game(row.get(1),row.get(0),owner)?;
        games.push(Game::new(brief,opponent));
    }
    for row in tx.query(
        "SELECT id,c,r,data FROM matches WHERE (c=$1 OR r=$1)
         AND coalesce((summary).guest_expires>$2,true) AND ((summary).finished OR puzzle_id IS NOT NULL)",
        &[&owner,&now],
    ).await.map_err(database)?{
        if let Some((brief,opponent))=trace7_database::profile_brief(row.get(3),row.get(0),row.get(1),row.get(2),owner,now){
            games.push(Game::new(brief,opponent));
        }
    }
    if mine {
        let seats = games
            .iter_mut()
            .filter(|g| g.kind(true))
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
    fn add(&mut self, brief: &Value) {
        let t = &brief["totals"];
        let Some(side) = brief["side"].as_str() else {
            return;
        };
        let mut counted = false;
        let mut add = |name, value: &Value| {
            if let Some(n) = value.as_u64() {
                *self.values.entry(name).or_default() += n;
                *self.coverage.entry(name).or_default() += 1;
                counted = true;
            }
        };
        for k in [
            "agendas",
            "spent",
            "nonPool",
            "draws",
            "installs",
            "plays",
            "basicCredit",
            "basicDraw",
        ] {
            add(k, &t[side][k]);
        }
        if t["runs"].is_number() && t["successfulRuns"].is_number() {
            add("runs", &t["runs"]);
            add("successfulRuns", &t["successfulRuns"]);
        }
        let metric = if side == "corp" { "fired" } else { "broken" };
        add(metric, &t[metric]);
        self.games += usize::from(counted);
    }
}

fn counts(list: &[&Game]) -> Value {
    let mut v = json!({"games":list.len(),"wins":list.iter().filter(|g|g.won()).count()});
    let draws = list.iter().filter(|g| g.brief["winner"] == "draw").count();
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
            totals.add(&g.brief);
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
    let games: Vec<_> = games.iter().filter(|g| g.kind(multi)).collect();
    let summarize = |list: &[&Game]| record(list, mine, mine || privacy.totals);
    let mut out = json!({"both":summarize(&games)});
    for side in ["corp", "runner"] {
        let by_side: Vec<_> = games
            .iter()
            .copied()
            .filter(|g| g.brief["side"] == side)
            .collect();
        out[side] = summarize(&by_side);
    }
    if mine || privacy.identities {
        let mut groups = BTreeMap::new();
        for g in &games {
            if let Some(id) = g.identity() {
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
                    rec["side"] = list[0].brief["side"].clone();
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
                    let mut v = json!({"side":g.brief["side"],"won":g.won()});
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

#[test]
fn visitor_sees_only_allowed_aggregates_and_three_sanitized_results() {
    let games:Vec<_>=(0..5).map(|i|Game::new(
        json!({"side":"runner","winner":"runner","id":i,"room":"private room", "reason":"private text",
            "opponent":{"name":"private name","profileKey":"private key"},"identities":{"runner":"private identity"},
            "totals":{"runner":{"spent":3},"corp":{"spent":50}}}), "private owner".into())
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

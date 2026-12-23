//! The owner lock serializes entering, advancing and abandoning a route.
//! A continuation reads the signed head of the latest game. No route,
//! scouting report, outcome or reward is accepted from the browser.
use super::{
    ARCHIVE, INVALID, Match, Result, STALE, Side, Transaction, Value, now, random, store::database,
};
use crate::native::account;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde::de::DeserializeOwned;
use sha2::Sha256;
use tokio_postgres::types::Json;
use trace7_heist::{Attempt, Job, setup::Deal};

pub(in crate::native) struct Opening {
    pub attempt: Attempt,
    pub deal: Deal,
    pub at: u64,
    pub private: String,
}

// Each match has independent entropy for its draws. Binding that entropy
// to the private Corp deal also catches a swapped deal key on recovery.
fn game_seed(private: &str, id: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(private.as_bytes()).expect("HMAC key");
    mac.update(b"trace7/heist/game/v1\0");
    mac.update(id.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

impl Match {
    pub(super) fn is_heist(&self) -> bool {
        self.option("heistSeed").is_string()
    }

    fn private_deal(&self) -> Result<&str> {
        let private = self.option("heistSeed").as_str().ok_or(ARCHIVE)?;
        if game_seed(private, &self.id) != self.seed {
            return Err(ARCHIVE.into());
        }
        Ok(private)
    }

    fn ended(&self, attempt: &Attempt) -> bool {
        self.winner.is_some()
            && (attempt.route.job == Job::Hq
                || matches!(
                    self.win_condition.as_deref(),
                    Some("flatline" | "concession")
                ))
    }

    pub(super) fn open_heist(&mut self, opening: Opening) -> Result<super::ManualMatch> {
        self.at = opening.at;
        self.seed = game_seed(&opening.private, &self.id);
        self.settings
            .insert("heistSeed".into(), opening.private.into());
        super::ManualMatch::from_heist(&self.seed, opening.attempt, opening.deal)
    }

    /// Derive the route for the Runner alone. Use the opening during live
    /// play for lobby listings and the settled head for debriefing.
    pub(super) fn add_heist(&self, brief: &mut Value, game: &super::ManualMatch) {
        if let Some(raid) = &game.trusted_game().heist {
            // The Corp's plan stays hidden throughout the prep raids.
            brief["shared"] = (raid.attempt().route.job == Job::Hq).into();
            let mut h = raid.attempt().brief();
            if self.winner.is_some() {
                h["bonus"] = raid.attempt().bonus.into();
            }
            brief["heist"] = h;
            if self.option("heistAbandoned") == true {
                brief["heistAbandoned"] = true.into();
            }
        }
    }
}

async fn latest(tx: &Transaction<'_>, owner: &str) -> Result<Option<Match>> {
    tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':native-heist:' || $1,0))",&[&owner]).await.map_err(database)?;
    let row = tx
        .query_opt(
            "SELECT data FROM native_matches WHERE owners @> ARRAY[$1::text]
         AND data ? 'heistSeed' AND data#>>'{seats,runner,owner}'=$1
         AND COALESCE((data->>'guestExpiresAt')::bigint > $2,true)
         ORDER BY (data->>'at')::bigint DESC,id DESC LIMIT 1 FOR UPDATE",
            &[&owner, &(now() as i64)],
        )
        .await
        .map_err(database)?;
    let Some(row) = row else { return Ok(None) };
    let Json(m): Json<Match> = row.try_get(0).map_err(database)?;
    if m.owner(Side::Corp) != "AI" || !m.option("room").is_null() || m.seat(owner)? != Side::Runner
    {
        return Err(INVALID.into());
    }
    m.private_deal()?;
    Ok(Some(m))
}

pub(super) async fn check_abandon(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
    p: &Value,
) -> Result<()> {
    let m = latest(tx, owner)
        .await?
        .filter(|m| m.id == id)
        .ok_or("This is no longer your current heist.")?;
    if p["branch"] != m.branch
        || !p["revision"]
            .as_i64()
            .is_some_and(|n| (0..=i64::from(m.revision)).contains(&n))
    {
        return Err(STALE.into());
    }
    if m.option("heistAbandoned") == true {
        return Err("This heist has already ended.".into());
    }
    if m.winner.is_some() {
        let (game, _) = m.position(tx, m.head).await?;
        if m.ended(game.trusted_game().heist.as_ref().ok_or(ARCHIVE)?.attempt()) {
            return Err("This heist has already ended.".into());
        }
    }
    Ok(())
}

fn optional<T: DeserializeOwned>(p: &Value, key: &str, message: &str) -> Result<Option<T>> {
    p.get(key)
        .map(|v| serde_json::from_value(v.clone()).map_err(|_| message.to_owned()))
        .transpose()
}

fn next(m: &Match, prev: Attempt, p: &Value) -> Result<Attempt> {
    if m.option("heistAbandoned") == true || m.winner.is_none() || m.ended(&prev) {
        return Err("This job cannot advance.".into());
    }
    if p.get("runner").is_some() || p.get("corp").is_some() {
        return Err("Identities stay fixed for a heist.".into());
    }
    if p.get("signature").is_some() {
        return Err("Your starting signature stays fixed for this heist.".into());
    }
    if ["contact", "lender", "collection"]
        .iter()
        .any(|key| p.get(key).is_some())
    {
        return Err("Choose your contact before the first raid.".into());
    }
    if p.get("focus").is_some() {
        return Err("Refit around your signature or a card you took on this heist.".into());
    }
    let reward = optional(p, "reward", "Choose a reward from this job.")?;
    let job = optional(p, "job", "Choose a reachable site.")?;
    let mut h = prev.advance(m.winner == Some(Side::Runner), job, reward)?;
    if let Some(id) = optional(
        p,
        "lead",
        "Choose your starting signature or a kit recovered on this heist as your lead.",
    )? {
        if h.loadout.signature != id && !h.loadout.loot.contains(&id) {
            return Err(
                "Choose your starting signature or a kit recovered on this heist as your lead."
                    .into(),
            );
        }
        h.loadout.lead = Some(id);
    }
    if h.route.job == Job::Hq {
        let message =
            "Choose two different slots. Pick a breaker and either a tool or another ice class.";
        let pair = optional(p, "gear", message)?.ok_or(message)?;
        h.loadout.gear = Some(h.loadout.gear_for(&h.route, pair)?);
    } else if p.get("gear").is_some() {
        return Err("Choose tools before headquarters.".into());
    }
    if let Some(six) = optional(
        p,
        "sideboard",
        "Choose six cards available on this heist within their copy limits.",
    )? {
        h.loadout.sideboard = Some(six);
    }
    Ok(h)
}

pub(in crate::native) async fn prepare(
    tx: &Transaction<'_>,
    owner: &str,
    p: &Value,
) -> Result<Opening> {
    if p.get("division").is_some() {
        return Err("The Corp identity is drawn at entry.".into());
    }
    if ["kitCount", "guests", "suppliers"]
        .iter()
        .any(|k| p.get(k).is_some())
    {
        return Err("Sideboard contacts and kits come from your collection.".into());
    }
    let last = latest(tx, owner).await?;
    let at = last
        .as_ref()
        .map_or_else(now, |m| now().max(m.at.saturating_add(1)));
    let previous = if let Some(m) = last.as_ref() {
        let (game, _) = m.position(tx, m.head).await?;
        let raid = game.trusted_game().heist.as_ref().ok_or(ARCHIVE)?;
        Some((m, raid.attempt().clone()))
    } else {
        None
    };
    let (attempt, private) = if let Some(id) = p.get("previous") {
        let (m, prev) = previous
            .filter(|(m, _)| m.id == *id)
            .ok_or("Open the latest job to continue this heist.")?;
        m.check_recording()?;
        (next(m, prev, p)?, m.private_deal()?.to_owned())
    } else {
        let private = random::<32>()?;
        let last_corp = previous.as_ref().map(|(_, h)| h.opponent.corp);
        let h = account::heist::entry(p, last_corp, &private)?;
        if let Some((m, prev)) = previous {
            let old = prev.route.attempt;
            let allowed = if m.option("heistAbandoned") == true {
                h.route.attempt >= old
            } else {
                m.ended(&prev) && h.route.attempt > old
            };
            if !allowed {
                return Err("Finish your current heist first.".into());
            }
        }
        (h, private)
    };
    let deal = attempt.briefing().deal(&private)?;
    Ok(Opening {
        attempt,
        deal,
        at,
        private,
    })
}

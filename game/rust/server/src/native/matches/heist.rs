//! The owner lock serializes entering, advancing and abandoning a route.
//! A continuation reads the signed head of the latest game. No route,
//! scouting report, outcome or reward is accepted from the browser.
use super::{
    ARCHIVE, INVALID, Match, Result, STALE, Side, Transaction, Value, now, random, store::database,
};
use crate::native::account;
use crate::native::spans::Span;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde::de::DeserializeOwned;
use serde_json::json;
use sha2::Sha256;
use tokio_postgres::{GenericClient, types::Json};
use trace7_heist::{Attempt, Job, setup::Deal};

pub(super) const RETIRED: &str = "This heist used earlier rules and cannot resume. To end it, open Match or Menu and choose Concede.";

mod brief;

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

impl super::delivery::Player<'_> {
    pub(super) fn paused_heist(
        self,
        game: &super::ManualMatch,
        point: &super::Point,
    ) -> Result<Value> {
        let side = self.seat();
        if side != Side::Runner {
            return Err(INVALID.into());
        }
        let table = self.table();
        // A retired game has no live choices. Apply the same seat and
        // unfinished-intent filtering as a read-only Runner replay.
        let mut view = point.read_only_player(self, game)?.into_value();
        let mut brief = table.brief(side);
        table.add_heist(&mut brief, game);
        super::playback::populate_log(&mut view);
        Ok(json!({
            "brief": brief, "view": view, "decklist": table.deck(side).cards,
            "step": table.head, "recordedAt": point.at, "undo": false, "botError": RETIRED,
        }))
    }
}

impl Match {
    pub(in crate::native) fn is_heist(&self) -> bool {
        self.option("heistSeed").is_string() || self.option("heistResult").is_object()
    }

    // TypeScript sampled the two seeds independently. Replacing the gameplay
    // seed would change draws, so authenticate their original pairing instead.
    fn imported_deal_mac(&self, private: &str) -> Result<Hmac<Sha256>> {
        let mut mac = Hmac::<Sha256>::new_from_slice(super::signing_key()).expect("HMAC key");
        mac.update(b"trace7/heist/transferred/v1\0");
        mac.update(
            &serde_json::to_vec(&(&self.id, self.owner(Side::Runner), &self.seed, private))
                .map_err(|_| ARCHIVE)?,
        );
        Ok(mac)
    }

    pub(super) fn bind_imported_heist(&mut self) -> Result<()> {
        let private = self.option("heistSeed").as_str().ok_or(ARCHIVE)?;
        let signature = self.imported_deal_mac(private)?.finalize().into_bytes();
        self.settings.insert(
            "importedDeal".into(),
            URL_SAFE_NO_PAD.encode(signature).into(),
        );
        Ok(())
    }

    fn private_deal(&self) -> Result<&str> {
        if self.option("heistResult").is_object() {
            self.verify_result()?;
            return self.option("heistResult")["package"]
                .as_str()
                .ok_or_else(|| ARCHIVE.into());
        }
        let private = self.option("heistSeed").as_str().ok_or(ARCHIVE)?;
        if game_seed(private, &self.id) != self.seed {
            let signature = URL_SAFE_NO_PAD
                .decode(self.option("importedDeal").as_str().ok_or(ARCHIVE)?)
                .map_err(|_| ARCHIVE)?;
            self.imported_deal_mac(private)?
                .verify_slice(&signature)
                .map_err(|_| ARCHIVE)?;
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
            self.project_heist(brief, raid.attempt());
        }
    }

    pub(super) fn abandoned(&self) -> bool {
        self.option("heistAbandoned") == true || self.open_expired(now())
    }

    pub(super) fn project_heist(&self, brief: &mut Value, attempt: &Attempt) {
        // The Corp's plan stays hidden throughout the prep raids.
        let access = self.replay_access(Side::Runner, Some(attempt.route.job), now());
        brief["shared"] = access.shared().into();
        brief["heist"] = brief::project(attempt, self.winner.is_some());
        if let Some(profile) = brief::reveal(self, attempt) {
            brief["heistReveal"] = json!(profile);
        }
        if self.abandoned() {
            brief["heistAbandoned"] = true.into();
        }
    }

    // A completed prep can still be redeemed after the replay expires.
    // Bind only the typed route and (when needed) its next-deal key. No
    // board, menu, private deck, or historical game frame survives.
    fn result_mac(&self, route: &Value, package: &Value) -> Result<Hmac<Sha256>> {
        let mut mac = Hmac::<Sha256>::new_from_slice(super::signing_key()).expect("HMAC key");
        mac.update(b"trace7/heist/result/v1\0");
        let scope = (
            &self.id,
            self.owner(Side::Runner),
            self.at,
            self.branch,
            self.winner,
            &self.win_condition,
            self.option("heistAbandoned") == true,
            route,
            package,
        );
        mac.update(&serde_json::to_vec(&scope).map_err(|_| ARCHIVE)?);
        Ok(mac)
    }

    fn verify_result(&self) -> Result<()> {
        let h = self.option("heistResult");
        let signature = URL_SAFE_NO_PAD
            .decode(h["signature"].as_str().ok_or(ARCHIVE)?)
            .map_err(|_| ARCHIVE)?;
        self.result_mac(&h["route"], &h["package"])?
            .verify_slice(&signature)
            .map_err(|_| ARCHIVE.into())
    }

    pub(super) async fn attempt(&self, db: &(impl GenericClient + Sync)) -> Result<Attempt> {
        if self.option("heistResult").is_object() {
            self.verify_result()?;
            return serde_json::from_value(self.option("heistResult")["route"].clone())
                .map_err(|_| ARCHIVE.into());
        }
        self.private_deal()?;
        let revision = if self.winner.is_some() { self.head } else { 0 };
        let (game, _) = self.position(db, revision).await?;
        Ok(game
            .trusted_game()
            .heist
            .as_ref()
            .ok_or(ARCHIVE)?
            .attempt()
            .clone())
    }

    pub(super) async fn retain_heist(&mut self, tx: &Transaction<'_>) -> Result<()> {
        let attempt = self.attempt(tx).await?;
        self.save_result(&attempt)
    }

    fn save_result(&mut self, attempt: &Attempt) -> Result<()> {
        let mut h = json!({"route":attempt});
        if self.winner.is_none() {
            self.settings.insert("heistAbandoned".into(), true.into());
        } else if !self.abandoned() && !self.ended(attempt) {
            h["package"] = self.private_deal()?.into();
        }
        self.sign_result(h)
    }

    fn sign_result(&mut self, mut h: Value) -> Result<()> {
        let signature = self
            .result_mac(&h["route"], &h["package"])?
            .finalize()
            .into_bytes();
        h["signature"] = URL_SAFE_NO_PAD.encode(signature).into();
        self.settings.insert("heistResult".into(), h);
        Ok(())
    }
}

async fn latest(tx: &Transaction<'_>, owner: &str) -> Result<Option<Match>> {
    Span::LOCK.run(tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':native-heist:' || $1,0))",&[&owner])).await.map_err(database)?;
    let row = Span::LOCK
        .run(tx.query_opt(
            "SELECT data FROM native_matches WHERE owners @> ARRAY[$1::text]
         AND (data ? 'heistSeed' OR data ? 'heistResult') AND data#>>'{seats,runner,owner}'=$1
         AND COALESCE((data->>'guestExpiresAt')::bigint > $2,true)
         ORDER BY (data->>'at')::bigint DESC,id DESC LIMIT 1 FOR UPDATE",
            &[&owner, &(now() as i64)],
        ))
        .await
        .map_err(database)?;
    let Some(row) = row else { return Ok(None) };
    let Json(m): Json<Match> = row.try_get(0).map_err(database)?;
    if m.owner(Side::Corp) != "AI" || !m.option("room").is_null() || m.seat(owner)? != Side::Runner
    {
        return Err(INVALID.into());
    }
    m.check_result()?;
    if m.option("heistResult").is_null() {
        m.private_deal()?;
    }
    Ok(Some(m))
}

pub(super) async fn abandon_expired(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
    p: &Value,
) -> Result<bool> {
    let mut m = latest(tx, owner)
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
    if m.open_expired(now()) {
        m.check_recording()?;
    }
    if m.abandoned() {
        return Err("This heist has already ended.".into());
    }
    if m.winner.is_some() && m.ended(&m.attempt(tx).await?) {
        return Err("This heist has already ended.".into());
    }
    if !m.replay_expired(now()) {
        return Ok(false);
    }
    // A final branch no longer grants access to its recording. Change
    // only the progression state under the same latest-attempt lock.
    m.settings.insert("heistAbandoned".into(), true.into());
    if let Some(mut h) = m.settings.remove("heistResult") {
        h.as_object_mut().ok_or(ARCHIVE)?.remove("package");
        m.sign_result(h)?;
    }
    m.persist(tx).await?;
    Ok(true)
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
    let mut h = prev.advance(m.winner == Some(Side::Runner.into()), job, reward)?;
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
        Some((m, m.attempt(tx).await?))
    } else {
        None
    };
    let (attempt, private) = if let Some(id) = p.get("previous") {
        let (m, prev) = previous
            .filter(|(m, _)| m.id == *id)
            .ok_or("Open the latest job to continue this heist.")?;
        (next(m, prev, p)?, m.private_deal()?.to_owned())
    } else {
        let private = random::<32>()?;
        let last_corp = previous.as_ref().map(|(_, h)| h.opponent.corp);
        let h = account::heist::entry(p, last_corp, &private)?;
        if let Some((m, prev)) = previous {
            let old = prev.route.attempt;
            let allowed = if m.abandoned() {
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

#[test]
fn imported_private_keys_are_bound_to_the_original_owner_game_and_seed() {
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut m: Match = serde_json::from_value(json!({
        "id":"active","seed":"separate-game-seed","title":"Heist","revision":2,"branch":0,
        "at":1,"head":2,"score":{},"heistSeed":"frozen-package",
        "seats":{"runner":{"owner":"player","name":"Player","account":true},
                 "corp":{"owner":"AI","name":"AI","account":false}}
    }))
    .unwrap();
    assert!(m.private_deal().is_err());
    m.bind_imported_heist().unwrap();
    let saved = json!(m);
    let restored: Match = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(restored.private_deal().unwrap(), "frozen-package");
    for pointer in ["/id", "/seed", "/seats/runner/owner", "/heistSeed"] {
        let mut edited = saved.clone();
        *edited.pointer_mut(pointer).unwrap() = "replacement".into();
        let changed: Match = serde_json::from_value(edited).unwrap();
        assert!(changed.private_deal().is_err());
    }
}

#[test]
fn expired_prep_remains_redeemable_only_with_original_owner_and_attempt() {
    use crate::native::KEY;
    KEY.get_or_init(|| [42; 32]);
    let key = "secret-deal";
    let request = json!({"edition":trace7_heist::EDITION,"job":"warehouse","attempt":1,
        "security":1,"signature":"docklands_pass"});
    let attempt = account::heist::entry(&request, None, key).unwrap();
    let mut m: Match = serde_json::from_value(json!({
        "id":"prep","seed":game_seed(key,"prep"),"title":"Heist","revision":10,"branch":0,
        "at":1,"head":10,"score":{},"winner":"runner","winCondition":"points",
        "seats":{"runner":{"owner":"player","name":"Player","account":true},"corp":{"owner":"AI","name":"AI","account":false}},
        "heistSeed":key,"replayExpiresAt":2
    }))
    .unwrap();
    m.save_result(&attempt).unwrap();
    m.settings.remove("heistSeed");
    m.seed.clear();
    // Simulate persistent JSONB key ordering and the lack of a board.
    let mut m: Match = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    assert!(m.check_recording().is_err());
    assert_eq!(m.private_deal().unwrap(), key);
    let mut b = m.brief(Side::Runner);
    m.project_heist(&mut b, &attempt);
    assert_eq!(b["heist"]["job"], "warehouse");
    assert!(!b.to_string().contains(key));
    assert_eq!(b["shared"], false);
    m.seats[Side::Runner].owner = "different".into();
    assert!(m.verify_result().is_err());
    m.seats[Side::Runner].owner = "player".into();
    m.settings.get_mut("heistResult").unwrap()["route"]["bonus"] = true.into();
    assert!(m.verify_result().is_err());
}

#[cfg(test)]
mod tests;

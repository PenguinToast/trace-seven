//! Profiles can be rendered on other devices. Validate only client-owned
//! fields, keeping server-owned rewards and prior tombstones authoritative.
mod decks;
pub(super) mod heist;
#[cfg(test)]
mod history;
pub(in crate::native) use heist::heist_progress;

use super::*;
use crate::native::rooms::deck;
use std::collections::{BTreeSet, HashSet};
use std::sync::{LazyLock, Mutex};
use trace7_formats::{known_format, profile_card};
use trace7_network::Budget;

const TOO_BIG: Failure = Failure(413, "Save is too large (maximum 1 MB).");
const ART: Failure = Failure(400, "Unknown profile artwork.");
const DECKS: Failure = Failure(400, "Invalid deck library.");
const STYLES: Failure = Failure(400, "Invalid card styles.");
pub(super) const MAX_INT: u64 = 9_007_199_254_740_991;

fn only(value: &Value, keys: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|fields| fields.keys().all(|k| keys.contains(&k.as_str())))
}

fn plain(value: &Value, limit: usize, multi: bool) -> bool {
    value.as_str().is_some_and(|s| s.encode_utf16().count() <= limit && s.chars().all(|c| {
        multi && matches!(c, '\n' | '\t') ||
            !c.is_control() && !matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }))
}

fn id(text: &str, limit: usize) -> bool {
    (1..=limit).contains(&text.len())
        && text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        && !matches!(
            text,
            "constructor"
                | "__proto__"
                | "__defineGetter__"
                | "__defineSetter__"
                | "__lookupGetter__"
                | "__lookupSetter__"
                | "valueOf"
                | "hasOwnProperty"
                | "isPrototypeOf"
                | "propertyIsEnumerable"
                | "toString"
                | "toLocaleString"
        )
}

fn valid_campaign(value: &Value) -> bool {
    let flags = |value: &Value| {
        value.as_object().is_some_and(|items| {
            items.len() <= 128
                && items
                    .iter()
                    .all(|(key, v)| id(key, 64) && plain(v, 1024, false))
        })
    };
    only(
        value,
        &[
            "edition", "id", "number", "line", "phase", "flags", "outcomes",
        ],
    ) && plain(&value["id"], 128, false)
        && value.get("edition").is_none_or(|v| plain(v, 128, false))
        && matches!(value["number"].as_u64(), Some(1..=10))
        && matches!(value["line"].as_u64(), Some(0..=MAX_INT))
        && matches!(
            value["phase"].as_str(),
            Some("opening" | "brief" | "closing" | "choice" | "response" | "end")
        )
        && flags(&value["flags"])
        && value.get("outcomes").is_none_or(flags)
}

fn tip(key: &str) -> bool {
    matches!(
        key,
        "opponent-moves"
            | "program-install"
            | "card-menu"
            | "board-jumps"
            | "run-drag"
            | "keyboard-hints"
            | "discord"
    )
}

fn tips(data: &Value) -> impl Iterator<Item = &str> {
    data["seenTips"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn selected(value: &Value, skirmish: bool) -> bool {
    skirmish && value.is_null() || deck::resolve_choice(value, skirmish).is_some()
}

fn portrait(value: &str) -> bool {
    matches!(
        value,
        "Koi"
            | "Orbit"
            | "Skyhook"
            | "Vault"
            | "Headquarters"
            | "Laboratory"
            | "Noise"
            | "Gabriel Santiago"
            | "Kate “Mac” McCaffrey"
            | "MaxX"
            | "Andromeda"
            | "Hayley Kaplan"
            | "Caprice Nisei"
            | "Ash 2X3ZB9CY"
            | "Elizabeth Mills"
            | "Director Haas"
            | "Jackson Howard"
            | "Chairman Hiro"
    ) || matches!(profile_card(value), Some((_, "identity")))
}

fn banner(value: &str) -> bool {
    matches!(
        value,
        "New Angeles"
            | "Heinlein"
            | "Mumbad"
            | "Station One"
            | "Dusk"
            | "Dawn"
            | "The Underway"
            | "The Beanstalk"
            | "Relay"
            | "Headquarters"
            | "Laboratory"
            | "Safehouse"
    )
}

fn style(id: &str) -> bool {
    matches!(
        id.strip_prefix("overdrive_"),
        Some(
            "switchboard"
                | "index"
                | "voltage"
                | "salvage"
                | "express"
                | "perimeter"
                | "backup"
                | "probe"
                | "slipstream"
                | "workbench"
                | "haven"
                | "capacitor"
                | "crosslink"
                | "afterimage"
        )
    )
}

fn card_styles(
    data: &mut Value,
    old: &Value,
    rewards: &HashSet<String>,
    claiming: bool,
) -> Result<()> {
    if !only(data, &["unlocked", "equipped"]) {
        return Err(STYLES);
    }
    let mut owned = Vec::new();
    let previous = old["unlocked"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| style(s))
        .collect::<Vec<_>>();
    for entry in data["unlocked"].as_array().ok_or(STYLES)? {
        let id = entry.as_str().filter(|id| style(id)).ok_or(STYLES)?;
        if owned.contains(&id) || !(claiming || rewards.contains(id) || previous.contains(&id)) {
            return Err(STYLES);
        }
        owned.push(id);
    }
    let mut slots = HashSet::new();
    for entry in data["equipped"].as_array().ok_or(STYLES)? {
        let id = entry.as_str().ok_or(STYLES)?;
        if !owned.contains(&id) || !slots.insert(id) {
            return Err(STYLES);
        }
    }
    for id in previous {
        if !owned.contains(&id) {
            owned.push(id);
        }
    }
    data["unlocked"] = json!(owned);
    Ok(())
}

pub(super) fn encode(data: &Value) -> Result<String> {
    let json = serde_json::to_string(data).map_err(|_| INTERNAL)?;
    if json.len() > 1024 * 1024 {
        return Err(TOO_BIG);
    }
    Ok(json)
}

pub(super) async fn validate(
    tx: &Transaction<'_>,
    owner: &str,
    submitted: &Value,
    prior: Option<(&Value, Option<bool>)>,
    claiming: bool,
) -> Result<(Value, Option<bool>)> {
    if !submitted.is_object() {
        return Err(Failure(400, "Missing save data."));
    }
    let (old, saved_share) = prior.unwrap_or((&Value::Null, None));
    let mut data = json!({});
    for key in [
        "cardBack",
        "cardAnimations",
        "portrait",
        "banner",
        "playmat",
        "heist",
        "cardStyles",
        "printings",
        "deckChoice",
        "skirmishChoice",
    ] {
        if let Some(v) = submitted.get(key).or_else(|| old.get(key)) {
            data[key] = v.clone();
        }
    }
    if data.get("deckChoice").is_some_and(|v| !selected(v, false))
        || data
            .get("skirmishChoice")
            .is_some_and(|v| !selected(v, true))
    {
        return Err(Failure(400, "Choose a known format."));
    }
    if let Some(pins) = data.get("printings") {
        for (card, code) in pins.as_object().ok_or(ART)? {
            if !code.as_str().is_some_and(|s| deck::is_printing(card, s)) {
                return Err(ART);
            }
        }
    }
    if data
        .get("portrait")
        .is_some_and(|v| !v.as_str().is_some_and(portrait))
        || data
            .get("banner")
            .is_some_and(|v| !v.as_str().is_some_and(banner))
        || data.get("playmat").is_some_and(|v| {
            !v.as_str()
                .is_some_and(|s| matches!(s, "Default" | "Plain") || banner(s))
        })
    {
        return Err(ART);
    }
    if data.get("heist").is_some_and(|v| !heist::valid(v)) {
        return Err(Failure(400, "Invalid heist progress."));
    }
    if data
        .get("cardBack")
        .is_some_and(|v| !v.as_str().is_some_and(deck::card_back))
    {
        return Err(Failure(400, "Unknown card back."));
    }
    let mut rewards = HashSet::new();
    if submitted.get("cardAnimations").is_some() || submitted.get("cardStyles").is_some() {
        for row in tx
            .query("SELECT id FROM player_rewards WHERE owner=$1", &[&owner])
            .await?
        {
            rewards.insert(row.try_get::<_, String>(0)?);
        }
    }
    if let Some(value) = data.get_mut("cardAnimations") {
        let invalid = Failure(400, "Unknown card animation.");
        let choices = value.as_object_mut().ok_or(invalid)?;
        let mut locked = Vec::new();
        for (id, design) in choices.iter() {
            let reward = design
                .as_str()
                .and_then(|s| deck::animation_reward(id, s))
                .ok_or(invalid)?;
            if !rewards.contains(reward) {
                if prior.is_none() {
                    locked.push(id.clone());
                } else if old["cardAnimations"][id] != *design {
                    return Err(Failure(400, "Card animation locked."));
                }
            }
        }
        for id in locked {
            choices.remove(&id);
        }
    }
    if let Some(styles) = data.get_mut("cardStyles") {
        card_styles(styles, &old["cardStyles"], &rewards, claiming)?;
    }
    decks::save(&mut data, submitted, old)?;
    if let Some(campaign) = submitted.get("campaign") {
        if !valid_campaign(campaign) {
            return Err(Failure(400, "Invalid campaign progress."));
        }
        data["campaign"] = campaign.clone();
    }
    if let Some(steps) = submitted["soloSteps"]
        .as_bool()
        .or_else(|| old["soloSteps"].as_bool())
    {
        data["soloSteps"] = json!(steps);
    }
    let seen = tips(old)
        .chain(tips(submitted).filter(|s| tip(s)))
        .collect::<BTreeSet<_>>();
    if !seen.is_empty() {
        data["seenTips"] = json!(seen);
    }
    let share = match submitted.get("autoShareReplay") {
        Some(v) => Some(
            v.as_bool()
                .ok_or(Failure(400, "Invalid replay sharing preference."))?,
        ),
        None => saved_share,
    };
    Ok((data, share))
}

async fn claim(
    tx: &Transaction<'_>,
    account: &Account,
    p: &Value,
    requested: &Value,
) -> Result<Option<Value>> {
    let key = requested.as_str().unwrap_or_default();
    if key == "discord" {
        if p.get("match").is_some() {
            return Ok(None);
        }
    } else {
        let Some(game) = crate::native::commands::identifier(&p["match"]) else {
            return Ok(None);
        };
        if tx
            .query_opt(
                "SELECT 1 FROM archived_matches WHERE id=$1 AND (c=$2 OR r=$2)
             AND data::json->>'id'=id AND data::json#>>'{seats,corp,owner}'=c
             AND data::json#>>'{seats,runner,owner}'=r
             AND coalesce((summary).guest_expires > extract(epoch FROM now())*1000,true)
             AND NOT EXISTS (SELECT 1 FROM native_matches WHERE id=$1)
             AND data::json->>'lesson' IS NULL AND (data::json->>'runId') IS DISTINCT FROM 'lessons'
             AND (NOT $3::boolean OR (c='AI' OR r='AI') AND data::json->>'room' IS NULL)
             UNION ALL SELECT 1 FROM native_matches WHERE id=$1 AND owners @> ARRAY[$2::text]
             AND data->>'id'=id AND coalesce((data->>'guestExpiresAt')::bigint > extract(epoch FROM now())*1000,true)
             AND (data #>> '{seats,corp,owner}'=$2 OR data #>> '{seats,runner,owner}'=$2)
             AND data->>'lesson' IS NULL AND (data->>'runId') IS DISTINCT FROM 'lessons'
             AND (NOT $3 OR 'AI' IN (data #>> '{seats,corp,owner}',data #>> '{seats,runner,owner}')
                            AND data->>'room' IS NULL) LIMIT 1",
                &[&game, &account.owner, &(key == "opponent-moves")],
            )
            .await?
            .is_none()
        {
            return Ok(None);
        }
    }
    if !tip(key) {
        return Err(Failure(400, "Unknown tip."));
    }
    let mut saved: Value = serde_json::from_str(&account.profile).map_err(|_| INTERNAL)?;
    if key == "opponent-moves" && saved["soloSteps"].is_boolean() {
        return Ok(None);
    }
    let mut seen = tips(&saved).collect::<BTreeSet<_>>();
    if !seen.insert(key) {
        return Ok(None);
    }
    let updated = json!(seen);
    saved.as_object_mut().ok_or(INTERNAL)?.remove("tipMatches");
    saved["seenTips"] = updated;
    Ok(Some(saved))
}

pub(super) async fn save(
    tx: &Transaction<'_>,
    account: &Account,
    p: &Value,
    public: bool,
) -> Result<Reply> {
    static BUDGET: LazyLock<Mutex<Budget>> =
        LazyLock::new(|| Mutex::new(Budget::new(4 * 1024 * 1024, 256 * 1024)));
    let claim_tip = p.get("claimTip");
    let (data, share, changed_save, changed_portrait) = if let Some(tip) = claim_tip {
        let Some(data) = claim(tx, account, p, tip).await? else {
            return Ok(reply(200, json!({"claimed":false})));
        };
        (data, account.auto_share, true, false)
    } else {
        if p["version"] != account.version {
            let mut current = account.present()?;
            current["error"] = json!("Your save changed on another device.");
            return Ok(reply(409, current));
        }
        // Compare trees instead of JSON bytes. An older writer may have
        // used a different field order for the otherwise identical save.
        let old: Value = serde_json::from_str(&account.profile).map_err(|_| INTERNAL)?;
        let (data, share) = validate(
            tx,
            &account.owner,
            &p["data"],
            Some((&old, account.auto_share)),
            false,
        )
        .await?;
        let changed = old != data || account.auto_share != share;
        let portrait = data["portrait"] != old["portrait"];
        (data, share, changed, portrait)
    };
    let mut version = account.version;
    let mut changed = None;
    if changed_save {
        let data = encode(&data)?;
        if public
            && !BUDGET
                .lock()
                .map_err(|_| INTERNAL)?
                .take(&account.owner, data.len() as u32)
        {
            return Err(Failure(
                429,
                "Large saves are arriving too quickly. Wait a few seconds and retry sync.",
            ));
        }
        version = version.checked_add(1).ok_or(INTERNAL)?;
        tx.execute(
            "UPDATE accounts SET profile=$2, version=$3, auto_share_replay=$4 WHERE owner=$1",
            &[&account.owner, &data, &version, &share],
        )
        .await?;
        notify(tx, "account", &format!("profile:{}", account.owner)).await?;
        changed = Some(account.owner.clone());
    }
    let mut response = if claim_tip.is_some() {
        reply(200, json!({"claimed":changed.is_some()}))
    } else {
        let mut body = json!({"version":version, "autoShareReplay":share});
        if p["confirmArtwork"] == true {
            body["artworkSaved"] = json!(true);
        }
        for key in ["deckPrefs", "printings", "cardAnimations"] {
            if p["data"].get(key).is_some() {
                body[format!("{key}Saved")] = json!(true);
            }
        }
        reply(200, body)
    };
    if changed_portrait {
        game_change(tx, &mut response, json!({"portraitOwner":account.owner})).await?;
    }
    response.changed = changed;
    Ok(response)
}

pub(in crate::native) fn visible_portrait(name: Option<&str>) -> &str {
    name.filter(|s| portrait(s)).unwrap_or("Koi")
}

pub(super) fn art(profile: &Value) -> Value {
    let portrait = visible_portrait(profile["portrait"].as_str());
    let banner = profile["banner"]
        .as_str()
        .filter(|s| banner(s))
        .unwrap_or("Dusk");
    json!({"portrait":portrait,"banner":banner})
}

#[cfg(test)]
mod overdrive;

#[cfg(test)]
mod opponent_pace;

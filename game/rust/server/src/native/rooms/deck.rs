//! Shared admission path for room selection, both ready votes and skirmishes.
use super::{Identity, Result, plain, rewards};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::LazyLock};
use tokio_postgres::Transaction;
use trace7_formats::{current_format, fixed_list, known_format};
use trace7_live::manual;

pub(super) use trace7_command::Side;

pub(super) fn select_side(p: &Value) -> Result<Side> {
    match p["side"].as_str() {
        Some("corp") => Ok(Side::Corp),
        Some("runner") => Ok(Side::Runner),
        _ => Err("Choose a side".into()),
    }
}

static LIBRARY: LazyLock<HashMap<String, Value>> = LazyLock::new(|| {
    let mut all = HashMap::new();
    for text in [
        include_str!("../../../../../data/decks.json"),
        include_str!("../../../../../data/sparringCorp.json"),
        include_str!("../../../../../data/sparringRunner.json"),
        include_str!("../../../../../data/advancedSparring.json"),
        include_str!("../../../../../data/startupSparring.json"),
        include_str!("../../../../../data/challengers.json"),
        include_str!("../../../../../data/archetypes.json"),
        include_str!("../../../../../data/worlds.json"),
        include_str!("../../../../../data/originalDecks.json"),
        include_str!("../../../../../data/eternalSparring.json"),
        include_str!("../../../../../data/rebootPreconstructed.json"),
    ] {
        all.extend(
            serde_json::from_str::<HashMap<String, Value>>(text).expect("published decklists"),
        );
    }
    let history: HashMap<String, Value> =
        serde_json::from_str(include_str!("../../../../../data/historicalStandard.json"))
            .expect("historical decklists");
    for (format, pair) in history {
        for side in ["corp", "runner"] {
            let mut d = pair[side].clone();
            d["format"] = json!(format);
            d["side"] = json!(side);
            all.insert(
                format!("nrdb{}", d["nrdb"].as_str().expect("published source")),
                d,
            );
        }
    }
    all
});

pub(crate) fn preset_side(id: &str) -> Option<&'static str> {
    LIBRARY.get(id)?["side"].as_str()
}

pub(super) fn preset_identity(id: &str) -> Option<&'static str> {
    LIBRARY.get(id)?["identity"].as_str()
}

// Resolve a preference once, when opening the room. Older clients can
// still supply Gateway and Core as deck formats without a ruleChoice.
pub(in crate::native) fn resolve_choice(value: &Value, allow_fixed: bool) -> Option<&str> {
    if value.as_object()?.len() != 1 {
        return None;
    }
    if let Some(family) = value["current"].as_str() {
        return current_format(family);
    }
    value["exact"].as_str().filter(|&id| match id {
        "system_gateway" | "core" => false,
        _ if fixed_list(id) => allow_fixed,
        _ => known_format(id),
    })
}

pub(in crate::native) struct Admitted {
    pub wire: Value,
    pub registration: manual::RegisteredDeck,
}

pub(super) fn clean(deck: &Value, side: Side, required: Option<&str>) -> Result<Value> {
    admit(deck, side, required).map(|list| list.wire)
}

// Whitelist public fields. Never store editing notes, a client-supplied owner
// or a preset's coaching metadata alongside a registration.
pub(super) fn admit(deck: &Value, side: Side, required: Option<&str>) -> Result<Admitted> {
    let error = "Choose a legal deck for this side and format.";
    let name = deck["name"].as_str().ok_or(error)?;
    let format = deck["format"].as_str().ok_or(error)?;
    if deck["side"] != side.name()
        || required.is_some_and(|f| f != format)
        || !plain(name, 120, false)
    {
        return Err(error.into());
    }
    let deck = json!({"name":name,"side":side,"format":format,"identity":deck["identity"],"cards":deck["cards"]});
    let seat = match side {
        Side::Corp => manual::Side::Corp,
        Side::Runner => manual::Side::Runner,
    };
    let registration = manual::RegisteredDeck::checked(&deck, seat)?;
    if super::hosted() && registration.size() > 120 {
        return Err("Hosted games allow up to 120 cards per deck.".into());
    }
    Ok(Admitted {
        wire: deck,
        registration,
    })
}

pub(in crate::native) fn preset(name: &str, side: Side) -> Result<Admitted> {
    let deck = LIBRARY
        .get(name)
        .ok_or("Choose an opponent deck for the other side")?;
    admit(deck, side, None)
}

#[cfg(test)]
pub(in crate::native) fn opponent(input: &Value, side: Side) -> Result<Value> {
    resolve(input, side).map(|deck| deck.wire)
}

pub(in crate::native) fn resolve(input: &Value, side: Side) -> Result<Admitted> {
    match input.as_str() {
        Some(name) => preset(name, side),
        None => admit(input, side, None),
    }
}

// A room may not have chosen a deck yet. A match has two frozen lists.
// Both records use the same seat fields and JSON shape.
pub(in crate::native) trait DeckSlot: Default {
    fn absent(&self) -> bool;
}

impl DeckSlot for Option<Value> {
    fn absent(&self) -> bool {
        self.is_none()
    }
}

#[derive(Debug, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(in crate::native) struct Seat<D: DeckSlot = Option<Value>> {
    pub owner: String,
    pub name: String,
    pub account: bool,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub names_table: bool,
    #[serde(default, skip_serializing_if = "DeckSlot::absent")]
    pub deck: D,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub viewing_consent: Option<String>,
    #[serde(flatten)]
    pub(in crate::native) style: Style,
}

impl Seat {
    /// Consent and cosmetics are bound to a particular deck and opponent.
    pub(super) fn unready(&mut self) {
        self.ready = false;
        self.viewing_consent = None;
        self.style = Style::default();
    }

    pub(super) fn player(identity: &Identity, frame: &Value) -> Result<Self> {
        let name = match frame.get("name") {
            None => "",
            Some(Value::String(name)) if plain(name, 24, false) => name.trim(),
            _ => return Err("Invalid player name".into()),
        };
        Ok(Self {
            owner: identity.owner.clone(),
            name: identity
                .user
                .as_deref()
                .unwrap_or(if name.is_empty() { "Guest" } else { name })
                .into(),
            account: identity.user.is_some(),
            ..Default::default()
        })
    }
    pub(super) fn at(mut self, side: Side, format: &str) -> Result<Self> {
        if fixed_list(format) {
            self.deck = Some(preset(&format!("{format}-{}", side.name()), side)?.wire);
        }
        Ok(self)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::native) struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_back: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printings: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_animations: Option<Value>,
}

static PRINTS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../data/poolPrintings.json"))
        .expect("printing catalog")
});

fn printing_pins(deck: &Value, input: Option<&Value>) -> Result<Option<Value>> {
    let Some(input) = input else { return Ok(None) };
    let mut pins = json!({});
    for (id, code) in input.as_object().ok_or("Unknown profile artwork.")? {
        if !code.as_str().is_some_and(|s| is_printing(id, s)) {
            return Err("Unknown profile artwork.".into());
        }
        if deck["identity"] == id.as_str() || deck["cards"].get(id).is_some() {
            pins[id] = code.clone();
        }
    }
    // A submitted empty map explicitly clears inherited art on rematch.
    Ok(Some(pins))
}

impl Style {
    pub(in crate::native) async fn select(
        db: &Transaction<'_>,
        seat: &Seat,
        p: &Value,
    ) -> Result<Self> {
        let deck = seat.deck.as_ref().ok_or("Choose a legal deck first")?;
        let mut style = Self {
            printings: printing_pins(deck, p.get("printings"))?,
            ..Default::default()
        };
        if !seat.account {
            return Ok(style);
        }
        if let Some(back) = p.get("cardBack") {
            let back = back.as_str().filter(|s| card_back(s));
            style.card_back = Some(back.ok_or("Unknown card back")?.into());
        }
        if let Some(animations) = p.get("cardAnimations") {
            let choices = animations.as_object().ok_or("Unknown card animation.")?;
            if !choices.is_empty() {
                let earned = rewards(db, &seat.owner).await?;
                let mut valid = json!({});
                for (id, name) in choices {
                    let unlock = animation_reward(id, name.as_str().unwrap_or_default())
                        .ok_or("Unknown card animation.")?;
                    if earned.iter().any(|reward| reward == unlock) {
                        valid[id] = name.clone();
                    }
                }
                style.card_animations = (valid != json!({})).then_some(valid);
            }
        }
        Ok(style)
    }
}

pub(crate) fn card_back(back: &str) -> bool {
    matches!(
        back,
        "Classic" | "Trace" | "Orbit" | "Koi" | "Skyhook" | "Vault" | "Headquarters" | "Laboratory"
    )
}
pub(crate) fn is_printing(id: &str, code: &str) -> bool {
    PRINTS[id]
        .as_array()
        .is_some_and(|editions| editions.iter().any(|e| e["code"] == code))
}
pub(crate) fn animation_reward(id: &str, name: &str) -> Option<&'static str> {
    Some(match (id, name) {
        ("sure_gamble", "High cards") => "full_house",
        ("sure_gamble", "Chip toss") => "all_in",
        ("hedge_fund", "Bull market") => "bull_run",
        ("hedge_fund", "Vault lock") => "triple_lock",
        ("superdeep_borehole", "Molten core") => "rock_bottom",
        ("vulture_fund", "Carrion wings") => "junk_bonds",
        ("creative_commission", "Spray paint") => "full_palette",
        ("wildcat_strike", "Picket line") => "nothing_to_lose",
        ("jeitinho", "Switchblade") => "hat_trick",
        ("end_of_the_line", "Polar night") => "cold_calculation",
        ("chastushka", "Shattered glass") => "burn_after_reading",
        ("measured_response", "Blast radius") => "no_refunds",
        ("deep_dive", "Undertow") => "double_dip",
        ("orbital_superiority", "Kinetic strike") => "ground_control",
        _ => return None,
    })
}

#[cfg(test)]
mod presets;

#[test]
fn a_pinned_draft_cannot_be_submitted_as_current_standard() {
    let edition = "history:standard-elevation:standard_ban_list_25_10";
    let mut saved = LIBRARY["docklands"].clone();
    saved["format"] = edition.into();
    assert_eq!(
        clean(&saved, Side::Runner, Some(edition)).unwrap()["format"],
        edition
    );
    assert!(clean(&saved, Side::Runner, Some("standard")).is_err());
}

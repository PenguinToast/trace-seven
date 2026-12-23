//! Fresh Heist entry. A collection describes the player's banked unlocks.
//! Only a checked collection can supply runners, contacts, and sideboard
//! stock. The server chooses the opposition and keeps the deal seed private.
use super::profile::{MAX_INT, heist as roster};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use trace7_heist::{
    Attempt, Contact, EDITION, Job, Route, SIGNATURES,
    loadout::{Loadout, Runner},
    opponent::{Division, Faction, Opponent},
};

#[cfg(test)]
mod tests;

const COLLECTION: &str = "Use the collection from your last heist.";
const SIGNATURE: &str = "Choose a signature from your collection for this faction.";
const JOB: &str = "Choose a site on the current route.";
const SIDEBOARD: &str = "Choose six cards available on this heist within their copy limits.";
const CONTACT: &str = "Invite an unlocked contact.";
const LOAN: &str = "Open an outpost to borrow on another route.";
type Result<T> = std::result::Result<T, String>;

fn parse<T: DeserializeOwned>(value: &Value, message: &str) -> Result<T> {
    let name = value.as_str().ok_or(message)?;
    T::deserialize(serde::de::value::StrDeserializer::<serde::de::value::Error>::new(name))
        .map_err(|_| message.to_owned())
}

fn name(runner: Runner) -> &'static str {
    roster::CURRENT[runner.faction()][runner as usize % 4]
}

struct Collection<'a> {
    saved: &'a Value,
    unlocked: &'a [Value],
    mastered: Vec<Runner>,
}

impl<'a> Collection<'a> {
    fn checked(saved: &'a Value) -> Result<Self> {
        if !roster::valid(saved) {
            return Err(COLLECTION.into());
        }
        let unlocked = saved["unlocked"].as_array().ok_or(COLLECTION)?;
        // Records are keyed by Runner/Corp. Higher security against an
        // already defeated faction is still a single win for mastery.
        let mastered = Runner::ALL
            .into_iter()
            .filter(|&runner| {
                saved["records"].as_object().is_some_and(|records| {
                    records
                        .keys()
                        .filter(|key| key.split_once('/').is_some_and(|(r, _)| r == name(runner)))
                        .nth(1)
                        .is_some()
                })
            })
            .collect();
        Ok(Self {
            saved,
            unlocked,
            mastered,
        })
    }

    fn has(&self, kit: &str) -> bool {
        self.unlocked.iter().any(|v| v == kit)
    }

    fn signature(&self, runner: Runner, id: &str) -> bool {
        SIGNATURES.contains(&id) && self.has(id)
            || self.mastered.iter().any(|&other| {
                other.faction() == runner.faction() && roster::mastery(name(other)) == Some(id)
            })
    }

    fn stock(&self) -> u8 {
        let inherited = if self.saved["edition"] != 3 && self.saved["attempts"] != 0 {
            roster::previous_stock(self.unlocked.len())
        } else {
            self.saved["legacy"]["stock"].as_u64().unwrap_or_default()
        };
        inherited.max((self.unlocked.len() + self.mastered.len()) as u64) as u8
    }

    fn suppliers(&self) -> Vec<Contact> {
        use Contact::*;
        let mut suppliers = Vec::new();
        for (contact, a, b) in [
            (Courier, "docklands_pass", "jeitinho"),
            (Technician, "tsakhia_bankhar_gantulga", "conduit"),
            (Dockworker, "wake_implant_v2a_jrj", "swift"),
            (Fence, "pichacao", "chisel"),
        ] {
            if self.has(a) && self.has(b) {
                suppliers.push(contact)
            }
        }
        if self.saved["favors"].get("journalist").is_some() {
            suppliers.push(Journalist)
        }
        suppliers
    }

    fn lender(
        &self,
        contact: Option<Contact>,
        requested: Option<&Value>,
        suppliers: &[Contact],
    ) -> Result<Option<Contact>> {
        let explicit = requested.map(|v| parse(v, LOAN)).transpose()?;
        let Some(candidate) = explicit.or(contact) else {
            return Ok(None);
        };
        let key = match candidate {
            Contact::Courier => "courier",
            Contact::Technician => "technician",
            Contact::Dockworker => "dockworker",
            Contact::Fence => "fence",
            Contact::Journalist => "journalist",
        };
        let outpost = self.saved["crews"][key]
            .as_array()
            .is_some_and(|members| members.len() >= 2);
        if suppliers.contains(&candidate)
            && self.saved["favors"].get(key).is_some()
            && (contact == Some(candidate) || outpost)
        {
            Ok(Some(candidate))
        } else if explicit.is_some() {
            Err(LOAN.into())
        } else {
            Ok(None)
        }
    }

    fn opposition(&self) -> Result<Vec<Division>> {
        self.saved["opposition"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.keys())
            .map(|id| parse(&json!(id), COLLECTION))
            .collect()
    }
}

pub(in crate::native) fn entry(
    request: &Value,
    last: Option<Faction>,
    private: &str,
) -> Result<Attempt> {
    let has = |key: &str| request.get(key).is_some();
    if !request.is_object() || has("previous") {
        return Err("Invalid request".into());
    }
    if has("division") {
        return Err("The Corp identity is drawn at entry.".into());
    }
    if has("suppliers") || has("kitCount") || has("guests") {
        return Err("Sideboard contacts and kits come from your collection.".into());
    }
    if request["edition"] != EDITION {
        return Err("Reload Trace Seven to use the updated heist decks.".into());
    }
    if has("lead") {
        return Err("Your starting signature leads the first raid.".into());
    }
    let signature = request["signature"]
        .as_str()
        .ok_or("Choose a heist signature.")?;
    let security = request["security"]
        .as_u64()
        .filter(|s| (1..=4).contains(s))
        .ok_or("Invalid request")? as u8;
    let attempt = request["attempt"]
        .as_u64()
        .filter(|n| (1..=MAX_INT).contains(n))
        .ok_or("Invalid request")?;
    let empty =
        json!({"edition":3,"attempts":0,"unlocked":[SIGNATURES[0]],"clears":{},"perfect":[]});
    let collection = if has("collection") || has("contact") || has("lender") {
        let c = Collection::checked(&request["collection"])?;
        if attempt == 1 || c.saved["attempts"] != attempt - 1 {
            return Err(COLLECTION.into());
        }
        c
    } else {
        Collection::checked(&empty)?
    };
    let suppliers = collection.suppliers();
    let invited = request
        .get("contact")
        .map(|v| parse(v, CONTACT))
        .transpose()?;
    if invited.is_some_and(|id| !suppliers.contains(&id)) {
        return Err(CONTACT.into());
    }
    let lender = collection.lender(invited, request.get("lender"), &suppliers)?;
    let locked = if attempt == 1 {
        "Zahya leads your first heist."
    } else {
        "Recruit this Runner at the Safehouse first."
    };
    let runner = request
        .get("runner")
        .map(|v| parse(v, locked))
        .transpose()?
        .unwrap_or(Runner::Criminal);
    if !roster::available(collection.saved, name(runner)) {
        return Err(locked.into());
    }
    if !collection.signature(runner, signature) {
        return Err(SIGNATURE.into());
    }
    if has("corp") {
        return Err("The Corp is drawn when you enter your first raid. Reload to start.".into());
    }
    if has("gear") {
        return Err("Choose tools before headquarters.".into());
    }

    let job: Job = parse(&request["job"], JOB)?;
    let signature = parse(&request["signature"], SIGNATURE)?;
    let city = collection.saved["citySeed"]
        .as_u64()
        .map(|seed| seed as u32);
    let route = Route::deal(attempt, city, signature, invited, job)?;
    let kit_count = collection.stock();
    let opponent = Opponent::choose(private, last, &collection.opposition()?);
    let mut loadout = Loadout {
        runner,
        signature,
        loot: Vec::new(),
        kit_count: Some(kit_count),
        guests: if kit_count >= 12 {
            collection.mastered
        } else {
            Vec::new()
        },
        suppliers,
        lender,
        gear: None,
        lead: None,
        sideboard: None,
    };
    if let Some(six) = request.get("sideboard") {
        let chosen = serde_json::from_value(six.clone()).map_err(|_| SIDEBOARD)?;
        if !loadout.choices(&route)?.legal(&chosen) {
            return Err(SIDEBOARD.into());
        }
        loadout.sideboard = Some(chosen);
    }
    Attempt::new(route, loadout, opponent, security).map_err(String::from)
}

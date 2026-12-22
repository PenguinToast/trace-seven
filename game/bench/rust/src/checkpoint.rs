//! Private, authenticated manual-engine checkpoints. Keep the keyed random
//! stream and the format's print registry out of the persisted state.
use crate::{
    deal::{CardId, Chance, Piles},
    game::Game,
    servers::{REMOTES, Site},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::collections::HashSet;
use std::sync::LazyLock;

impl Game {
    /// Call immediately after reading an authenticated checkpoint, before
    /// generating choices or drawing the next sample.
    pub fn bind_checkpoint(
        &mut self,
        seed: &str,
        corp: &str,
        runner: &str,
    ) -> Result<(), &'static str> {
        let fixed = |format: &str| matches!(format, "starter" | "boosted");
        if (fixed(corp) || fixed(runner)) && corp != runner {
            return Err("Starter decks must use the same format");
        }
        let names =
            crate::catalog::nameable(corp, runner).ok_or("Unsupported checkpoint format")?;
        crate::reactions::validate_sources().map_err(|_| "Invalid reaction registry")?;
        self.nameable = Some(names);
        self.deal.chance = Chance::resume(seed.as_bytes(), self.deal.chance.counter());
        Ok(())
    }
}

// Keep checkpoint dependencies out of the standalone chance crate.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Piles")]
pub(crate) struct PilesDef {
    deck: Vec<CardId>,
    hand: Vec<CardId>,
}

pub(crate) mod chance {
    use super::*;

    pub fn serialize<S: Serializer>(chance: &Chance, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(chance.counter())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Chance, D::Error> {
        let counter = u64::deserialize(d)?;
        if counter > 9_007_199_254_740_991 {
            return Err(D::Error::custom("Invalid chance counter"));
        }
        Ok(Chance::resume(b"", counter))
    }
}

// Never leak or intern checkpoint input. Names must resolve to engine
// constants, catalog prints or one of the 128 preallocated remote names.
fn server_name(s: &str) -> Option<&'static str> {
    match s {
        "hq" => Some("hq"),
        "rd" => Some("rd"),
        "archives" => Some("archives"),
        _ => {
            let n: usize = s.strip_prefix("remote")?.parse().ok()?;
            let id = REMOTES.get(n.checked_sub(1)?)?;
            (id == s).then_some(id.as_str())
        }
    }
}

static LABELS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    // Events, windows and terminal reasons.
    let events =
        "mulligan start-window response action choice end-window finished initiation movement
        approach-ice approach-server encounter-ice inward access success run-end runStart
        runEnd turnStart turnEnd actionEnd install rez score steal trash fireSub passIce
        encounter encounterEnd beforeEncounter beforeApproach beforeDamage beforeArchivesAccess
        spendInstalled spendOutside usedHardware empty approachIce approachServer accessCard accessTrash replaceBreach
        pay damage breach jackOut playOperation preventDamage selfTrash discard
        points exhaustion flatline jeitinho concession";
    // Public action kinds and the mode and purpose labels held by continuations.
    let modes = "ability advance amount auto-pump-and-break barrier bonus bottom break bypass
        charge charge-an-installed-card click confirm continue credit credits
        deal-net-damage-per-tag-up-to-3 decline derez discard-action done draw draw-1-card
        draw-2-cards draw-and-shuffle draw-gain dynamic-ability end end-turn expend extra-clicks
        fewer first forfeit fullBreak gain gain-1-click gain-1-credit gain-2-credits gain-4-credits
        gain-4-credits-draw-2-return-1-to-r-d gain-draw get-4-credits-for-trashing grip host
        hostOnIce install-a-non-agenda install-a-program install-a-program-from-the-stack
        install-a-resource install-at-a-1-credit-discount install-ice-for-free jack-out keep
        leave markIce mode moveUpgrade new offer-advance offer-clear offer-retry operation
        optional order other paid payment place-1-advancement-counter play power psi psiBid
        pump purge recover recoverAgenda recycle reinstall remote-confirm remote-run
        remove remove-1-tag remove-tag remove-tags remove-virus removeAdvancement removeTag
        removeTags replace replay resolve resource-action return return-resource returnToDeck
        reveal run runner-ability sabotage search second select semak sentry shuffle spend
        stay tag take take-tag target targetServer threat-pump trash-resource trigger type
        unmatched untag weaken agenda asset event hardware ice identity program resource upgrade
        corp runner hand deck root server rig connection virtual net tags accessLimit 0 1 2 3";
    events
        .split_ascii_whitespace()
        .chain(modes.split_ascii_whitespace())
        .collect()
});

fn label(s: &str) -> Result<&'static str, &'static str> {
    if let Some(&known) = LABELS.get(s) {
        return Ok(known);
    }
    if let Some(id) = server_name(s) {
        return Ok(id);
    }
    let print = crate::catalog::id(s).map_err(|_| "Unknown checkpoint label")?;
    Ok(&crate::catalog::card(print).id)
}

pub(crate) fn name<'de, D: Deserializer<'de>>(d: D) -> Result<&'static str, D::Error> {
    label(&String::deserialize(d)?).map_err(D::Error::custom)
}

pub(crate) fn optional_name<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<&'static str>, D::Error> {
    Option::<String>::deserialize(d)?
        .as_deref()
        .map(label)
        .transpose()
        .map_err(D::Error::custom)
}

pub(crate) fn server<'de, D: Deserializer<'de>>(d: D) -> Result<&'static str, D::Error> {
    server_name(&String::deserialize(d)?)
        .ok_or_else(|| D::Error::custom("Unknown checkpoint server"))
}

pub(crate) fn optional_server<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<&'static str>, D::Error> {
    Ok(Option::<Server>::deserialize(d)?.map(|server| server.0))
}

#[derive(Deserialize)]
struct Server(#[serde(deserialize_with = "server")] crate::StaticName);

#[derive(Deserialize)]
struct Place(Server, bool, usize);

impl Place {
    fn site(self) -> Site {
        let Self(Server(name), ice, slot) = self;
        (name, ice, slot)
    }
}

pub(crate) fn site<'de, D: Deserializer<'de>>(d: D) -> Result<Site, D::Error> {
    Ok(Place::deserialize(d)?.site())
}

pub(crate) fn optional_site<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Site>, D::Error> {
    Ok(Option::<Place>::deserialize(d)?.map(Place::site))
}

pub(crate) fn sites<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Site>, D::Error> {
    Ok(Vec::<Place>::deserialize(d)?
        .into_iter()
        .map(Place::site)
        .collect())
}

pub(crate) fn accounts<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(Site, i16)>, D::Error> {
    Ok(Vec::<(Place, i16)>::deserialize(d)?
        .into_iter()
        .map(|(place, n)| (place.site(), n))
        .collect())
}

pub(crate) fn visits<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Vec<(&'static str, u32)>, D::Error> {
    Ok(Vec::<(Server, u32)>::deserialize(d)?
        .into_iter()
        .map(|(Server(s), n)| (s, n))
        .collect())
}

pub(crate) fn bankhar<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<(u32, &'static str)>, D::Error> {
    Ok(Option::<(u32, Server)>::deserialize(d)?.map(|(n, Server(s))| (n, s)))
}

pub(crate) fn warm<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<(u32, CardId, &'static str)>, D::Error> {
    Ok(Option::<(u32, CardId, Server)>::deserialize(d)?.map(|(n, id, Server(s))| (n, id, s)))
}

pub(crate) fn lab<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Vec<(usize, Option<&'static str>)>, D::Error> {
    Ok(Vec::<(usize, Option<Server>)>::deserialize(d)?
        .into_iter()
        .map(|(i, s)| (i, s.map(|v| v.0)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{registered, registered_pair};
    use crate::game::Action;
    use serde_json::{from_value, json, to_value};

    #[test]
    fn restore_after_a_redraw_continues_the_same_stream_and_format() {
        let [corp, runner] =
            registered_pair(registered("built").unwrap(), registered("conduit").unwrap()).unwrap();
        let seed = "checkpoint-α";
        let initial = Game::new(seed, &corp, &runner).unwrap();
        let mut original = initial.clone();
        let redraw = Action {
            kind: "mulligan",
            ..Action::default()
        };
        original.apply(redraw).unwrap();
        let mut saved = to_value(&original).unwrap();
        assert_eq!(saved["deal"]["chance"], original.deal.chance.counter());
        assert!(saved.get("nameable").is_none());
        assert!(!saved.to_string().contains(seed));
        saved["future"] = json!({"optional": true});
        saved["rig"].as_object_mut().unwrap().remove("muted");
        saved.as_object_mut().unwrap().remove("reason");
        let mut bad_counter = saved.clone();
        bad_counter["deal"]["chance"] = json!(9_007_199_254_740_992u64);
        assert!(from_value::<Game>(bad_counter).is_err());
        let mut resumed: Game = from_value(saved).unwrap();
        assert!(
            resumed
                .bind_checkpoint(seed, "unavailable", "standard")
                .is_err()
        );
        assert!(resumed.bind_checkpoint(seed, "starter", "boosted").is_err());
        resumed.bind_checkpoint(seed, "starter", "starter").unwrap();
        resumed
            .bind_checkpoint(seed, "startup", "standard")
            .unwrap();
        assert_eq!(resumed.nameable, crate::catalog::nameable("open", "open"));
        resumed
            .bind_checkpoint(seed, &corp.format, &runner.format)
            .unwrap();
        assert_eq!(resumed.nameable, initial.nameable);
        for game in [&mut original, &mut resumed] {
            game.apply(redraw).unwrap();
        }
        assert_eq!(to_value(&resumed).unwrap(), to_value(&original).unwrap());
    }

    #[test]
    fn menus_bind_only_known_names_and_exact_remote_ids() {
        let action = Action {
            kind: "ability",
            site: Some(("remote128", true, 2)),
            trigger: Some("turnStart"),
            ..Action::default()
        };
        assert_eq!(
            from_value::<Action>(to_value(action).unwrap()).unwrap(),
            action
        );
        for name in ["remote0", "remote129", "remote01", "remote+1", "turnStart"] {
            assert!(from_value::<Action>(json!({"kind":"play", "site":[name,false,1]})).is_err());
        }
        assert!(from_value::<Action>(json!({"kind":"unknown-rule"})).is_err());
    }
}

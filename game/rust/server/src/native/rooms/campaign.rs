//! Second Shift chapter selection. The server chooses the seat, objective
//! and opposing list from prior story decisions. Clients can register the
//! player's own deck, but cannot supply a custom setup or mission.
use super::{Result, Side, SoloDeal, deck};
use crate::native::commands::identifier;
use serde_json::{Value, json};

pub(in crate::native) struct Chapter {
    pub title: &'static str,
    pub opponent: &'static str,
    pub side: Side,
    pub deck: &'static str,
    pub enemy: &'static str,
    pub mission: &'static str,
    pub full_game: bool,
}

fn prior(chapter: u64, input: &Value) -> Value {
    let mut saved = json!({});
    for (after, key, values) in [
        (1, "contact", ["beto", "iara"]),
        (2, "route", ["docklands", "conduit"]),
        (4, "custody", ["vault", "decoy"]),
        (7, "body", ["clinic", "studio"]),
        (9, "tape", ["erase", "commission"]),
    ] {
        if chapter > after && input[key].as_str().is_some_and(|v| values.contains(&v)) {
            saved[key] = input[key].clone();
        }
    }
    saved
}

/// Shared by search and deal creation, including the final chapter's
/// choice of seat and the ordinary full games in chapters eight and nine.
pub(in crate::native) fn chapter(number: u64, flags: &Value) -> Option<Chapter> {
    use Side::{Corp, Runner};
    let (route, custody) = (
        if flags["route"] == "conduit" {
            "conduit"
        } else {
            "docklands"
        },
        if flags["custody"] == "decoy" {
            "mirror"
        } else {
            "built"
        },
    );
    let (title, opponent, side, deck, enemy, mission) = match number {
        1 => (
            "Wrong medic",
            "Dispatch",
            Runner,
            "boosted-runner",
            "boosted-corp",
            "receipt",
        ),
        2 => (
            "A city in the dark",
            "Haas-Bioroid · research lab",
            Runner,
            "boosted-runner",
            "boosted-corp",
            "terms",
        ),
        3 => (
            "A private number",
            "NBN · network security",
            Runner,
            route,
            "blackout",
            "license",
        ),
        4 => (
            "The last window",
            "Haas · safety technician",
            Corp,
            "boosted-corp",
            "boosted-runner",
            "line",
        ),
        5 if custody == "mirror" => (
            "A room with a switch",
            "Runner · tape broker",
            Corp,
            custody,
            "depthsounder",
            "clinic",
        ),
        5 => (
            "A room with a switch",
            "Runner · tape broker",
            Corp,
            custody,
            "nightshift",
            "vault",
        ),
        6 => (
            "The seventh call",
            "Jinteki · neurological records",
            Runner,
            "snowmelt",
            "mirror",
            "photo",
        ),
        7 => ("A price per pair", "Iara", Corp, "blackout", route, "fraud"),
        8 if flags["body"] == "clinic" => (
            "Three things of my own",
            "Thule · Jinteki’s contractor",
            Runner,
            "sidechannel",
            "undertow",
            "envelopes",
        ),
        8 => (
            "Three things of my own",
            "NBN · studio support",
            Runner,
            "sidechannel",
            "nrdb92415",
            "envelopes",
        ),
        9 => (
            "I’ve got him",
            "Luz",
            Corp,
            "doubleblind",
            "snowmelt",
            "ballots",
        ),
        10 if flags["tape"] == "commission" => (
            "Second shift",
            "Runner · tape broker",
            Corp,
            custody,
            route,
            "seal",
        ),
        10 => (
            "Second shift",
            "Haas · factory security",
            Runner,
            route,
            custody,
            "renew",
        ),
        _ => return None,
    };
    Some(Chapter {
        title,
        opponent,
        side,
        deck,
        enemy,
        mission,
        full_game: matches!(number, 8 | 9),
    })
}

pub(super) fn select(p: &Value) -> Result<SoloDeal> {
    let number = p["chapter"].as_u64().ok_or("Unknown chapter")?;
    let flags = prior(number, &p["flags"]);
    let c = chapter(number, &flags).ok_or("Unknown chapter")?;
    let mut options = json!({
        "chapter":number, "campaign":"second-shift", "storyFlags":flags, "mission":c.mission
    });
    if let Some(id) = p.get("runId") {
        options["runId"] = identifier(id).ok_or("Invalid campaign id")?.into();
    }
    if c.full_game {
        options["fullGame"] = true.into();
    }
    let deck = match p.get("deck") {
        None | Some(Value::Null) => deck::preset(c.deck, c.side)?,
        Some(value) => deck::clean(value, c.side, None)?,
    };
    Ok(SoloDeal {
        side: c.side,
        deck,
        enemy: deck::preset(c.enemy, c.side.other())?,
        title: Some(c.title.to_owned()),
        options,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_journal_cannot_select_future_branches_or_replace_opponents() {
        let p = json!({"chapter":4,"flags":{"route":"conduit","contact":"invalid","tape":"commission","custody":"decoy"},
            "mission":"seal","enemy":"arbitrary","runId":"practice"});
        let SoloDeal {
            side,
            enemy,
            options,
            ..
        } = select(&p).unwrap();
        assert_eq!(side, Side::Corp);
        assert_eq!(options["storyFlags"], json!({"route":"conduit"}));
        assert_eq!(options["mission"], "line");
        assert_eq!(enemy["format"], "boosted");
        let finale = chapter(10, &prior(10, &p["flags"])).unwrap();
        assert_eq!(
            (finale.deck, finale.enemy, finale.mission),
            ("mirror", "conduit", "seal")
        );
        let other = chapter(10, &json!({})).unwrap();
        assert_eq!((other.side, other.mission), (Side::Runner, "renew"));
        assert!(chapter(11, &json!({})).is_none());
    }
}

//! Match search is restricted to the public fields of a seat's Brief.
//! Never index a save, a deck, chat contents or even the archive id.
use crate::native::rooms::course;
use serde_json::Value;
use std::fmt::Write;

use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

pub(super) fn normalize(s: &str) -> String {
    use GeneralCategoryGroup::{Letter, Mark, Number};
    let stripped: String = s
        .chars()
        .filter(|&c| c != '™')
        .nfkd()
        .filter(|c| c.general_category_group() != Mark && !matches!(c, '\'' | '’' | 'ʼ'))
        .collect();
    let mut result = String::with_capacity(stripped.len());
    let mut space = false;
    for c in stripped.to_lowercase().replace("r&d", "rd").chars() {
        if matches!(c.general_category_group(), Letter | Number) {
            if space {
                result.push(' ');
            }
            result.push(c);
            space = false;
        } else {
            space = !result.is_empty();
        }
    }
    result
}

fn chapter(g: &Value) -> Option<(&'static str, &'static str)> {
    if g["campaign"] != "second-shift" || g["runId"] == "lessons" {
        return None;
    }
    Some(match g["chapter"].as_u64()? {
        1 => ("Wrong medic", "Dispatch"),
        2 => ("A city in the dark", "Haas-Bioroid · research lab"),
        3 => ("A private number", "NBN · network security"),
        4 => ("The last window", "Haas · safety technician"),
        5 => ("A room with a switch", "Runner · tape broker"),
        6 => ("The seventh call", "Jinteki · neurological records"),
        7 => ("A price per pair", "Iara"),
        8 => (
            "Three things of my own",
            if g["storyFlags"]["body"] == "clinic" {
                "Thule · Jinteki’s contractor"
            } else {
                "NBN · studio support"
            },
        ),
        9 => ("I’ve got him", "Luz"),
        10 => (
            "Second shift",
            if g["storyFlags"]["tape"] == "commission" {
                "Runner · tape broker"
            } else {
                "Haas · factory security"
            },
        ),
        _ => return None,
    })
}

fn job(h: &Value) -> &str {
    if h["sites"].as_array().is_some_and(|sites| {
        sites
            .iter()
            .any(|site| site["job"] == h["job"] && site["audit"] == true)
    }) {
        return "Audit trail";
    }
    match h["job"].as_str().unwrap_or_default() {
        "hq" => "Headquarters",
        "lab" => "Test lab",
        "evidence" => "Evidence room",
        job => job,
    }
}

fn description(game: &Value) -> String {
    let title = game["title"].as_str().unwrap_or_default();
    let chapter = chapter(game);
    let mut text = if game["room"].is_string() {
        format!("Multiplayer {title}")
    } else if game["puzzle"].is_string() {
        format!("Puzzle {title}")
    } else if game["heist"].is_object() {
        format!("Heist {}", job(&game["heist"]))
    } else if game["runId"] == "lessons" {
        format!(
            "Lesson {}",
            course::exercise(game).map_or(title, |(_, name)| name)
        )
    } else if let Some(n) = game["chapter"].as_u64() {
        format!(
            "Campaign Chapter {n} {}",
            chapter.map_or(title, |(name, _)| name)
        )
    } else {
        "Skirmish".to_owned()
    };
    let opponent = if let Some(name) = game["opponent"]["name"]
        .as_str()
        .filter(|_| game["room"].is_string())
    {
        if game["opponent"]["account"] != true {
            text.push_str(" Guest");
        }
        name
    } else if game["runId"] == "lessons" {
        "Opponent"
    } else if let Some((_, opponent)) = chapter {
        opponent
    } else {
        match game["level"].as_u64() {
            Some(1) => "Operator",
            Some(2) => "Architect",
            Some(3) => "Adaptive",
            _ => "Apprentice",
        }
    };
    let status = if game["openExpired"] == true {
        "Expired"
    } else if game["heistAbandoned"] == true {
        "Abandoned"
    } else if game["winner"].is_null() {
        "In progress"
    } else if game["winner"] == "draw" {
        "Game drawn"
    } else if game["winner"] == game["side"] {
        "Victory"
    } else {
        "Defeat"
    };
    let side = game["side"].as_str().unwrap_or_default();
    let _ = write!(text, " {opponent} {side} {status}");
    if let Some(reason) = game["reason"].as_str() {
        let _ = write!(text, " {reason}");
    } else if game["winner"].is_null() && game["score"].is_object() {
        if let Some(turn) = game["score"]["turn"].as_u64().filter(|n| *n > 0) {
            let _ = write!(text, " Turn {turn}");
        } else {
            text.push_str(" Opening hands");
        }
    }
    for side in ["corp", "runner"] {
        if let Some(name) = game["identities"][side]
            .as_str()
            .and_then(trace7_formats::identity_title)
        {
            let _ = write!(text, " {name}");
        }
    }
    normalize(&text)
}

pub(super) fn matches(game: &Value, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let text = description(game);
    query
        .split_ascii_whitespace()
        .all(|term| text.contains(term))
}

#[test]
fn searches_across_visible_labels_but_never_private_fields() {
    let game = serde_json::json!({"room":"internal-room","side":"corp","winner":"runner","title":"Runner’s HQ™",
        "opponent":{"name":"Renée","account":true},"reason":"R&D exhausted",
        "identities":{"corp":"jinteki_personal_evolution"},"deck":{"hidden-card":2}});
    assert!(matches(
        &game,
        &normalize("renEe defeat JINTEKI Evolution R&D runners")
    ));
    for private in ["hidden", "internal", "victory"] {
        assert!(!matches(&game, private));
    }
}

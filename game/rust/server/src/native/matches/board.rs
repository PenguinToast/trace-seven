//! Adapt an already seat-filtered projection to the browser. Slot names are
//! public locations, never copy identifiers from a private pile. Only an
//! authenticated offer, scoped to this exact branch, can mutate the game.
use super::language;
use super::{INVALID, ManualMatch, Match, Result, SIDES, Side, signing_key};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use trace7_entropy::tag;
use trace7_live::manual::{self, card, id};

pub(super) fn omit_nulls(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|_, v| !v.is_null());
    }
}

pub(super) fn uid(path: &str) -> String {
    path.replace('.', "_")
}

fn face(v: &mut Value, path: &str, changes: manual::RowEffects) {
    if !v.is_object() {
        let print = v.take();
        *v = json!({"id":print});
    }
    v["uid"] = uid(path).into();
    omit_nulls(v);
    if v.get("subs").is_some() {
        language::subroutines(v, changes);
    }
    if let Some(children) = v.get_mut("hosted") {
        pile(children, &format!("{path}.hosted"));
    }
}

fn pile(v: &mut Value, base: &str) {
    if let Some(list) = v.as_array_mut() {
        for (i, f) in list.iter_mut().enumerate() {
            face(f, &format!("{base}.{i}"), Default::default());
        }
    }
}

pub(super) fn view(game: &ManualMatch, side: Side) -> Value {
    let state = game.trusted_game();
    let mut out = manual::board(game, side);
    out["decision"] = state.side.name().into();
    out["phase"] = if state.winner.is_some() {
        "finished"
    } else {
        state.phase.name()
    }
    .into();
    out["winner"] = json!(state.winner);
    out["winCondition"] = json!(state.reason);
    if state.winner.is_none() {
        out["window"] = json!(state.phase.window());
        language::prompt(state, side, &mut out);
    }
    out["actions"] = json!([]);
    out["log"] = json!([]);
    omit_nulls(&mut out);
    for seat in SIDES {
        let name = seat.name();
        face(
            &mut out[name]["identity"],
            &format!("{name}.identity"),
            Default::default(),
        );
        for zone in ["hand", "scored", "discard", "other"] {
            pile(&mut out[name][zone], &format!("{name}.{zone}"));
        }
    }
    pile(&mut out["rig"], "rig");
    if let Some(servers) = out["servers"].as_array_mut() {
        for server in servers {
            let name = server["id"].as_str().unwrap_or_default().to_owned();
            server["label"] = language::server_label(&name).into();
            pile(&mut server["root"], &format!("{name}.root"));
            if let Some(ice) = server["ice"].as_array_mut() {
                for (i, piece) in ice.iter_mut().enumerate() {
                    let path = format!("{name}.ice.{i}");
                    let changes = if piece["subs"].is_array() {
                        state.row_effects(&name, i)
                    } else {
                        Default::default()
                    };
                    face(piece, &path, changes);
                }
            }
        }
    }
    if let Some(focus) = out.get_mut("focus") {
        face(focus, "focus", Default::default());
    }
    if out["run"].is_object()
        && let Some((site, slot)) = language::current_ice(state)
        && let Some(face) = out["servers"]
            .as_array()
            .and_then(|sites| sites.iter().find(|s| s["id"] == site))
            .and_then(|s| s["ice"].get(slot))
    {
        out["run"]["ice"] = face["uid"].clone();
    }
    out
}

fn capability(m: &Match, game: &ManualMatch, side: Side, i: usize) -> String {
    let terms = serde_json::to_vec(&game.menu(side)[i]).expect("typed action terms");
    let sig = tag(
        signing_key(),
        b"choice",
        &[
            m.id.as_bytes(),
            &m.branch.to_be_bytes(),
            // Declined votes change the command revision, but leave the
            // offered position intact. A successful fork changes the branch.
            &m.head.to_be_bytes(),
            side.name().as_bytes(),
            &(i as u64).to_be_bytes(),
            &terms,
        ],
    );
    format!("{i}.{}", URL_SAFE_NO_PAD.encode(sig))
}

pub(super) fn authorize(m: &Match, game: &ManualMatch, side: Side, key: &str) -> Result<usize> {
    let (prefix, _) = key.split_once('.').ok_or(INVALID)?;
    let i = prefix.parse::<usize>().map_err(|_| INVALID)?;
    if key.len() > 64
        || i >= game.menu(side).len()
        || !bool::from(
            capability(m, game, side, i)
                .as_bytes()
                .ct_eq(key.as_bytes()),
        )
    {
        return Err(INVALID.into());
    }
    Ok(i)
}

fn human(s: &str) -> String {
    let mut words = s.replace(['-', '_'], " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

pub(super) fn caption(a: &Value) -> String {
    let verb = match a["kind"].as_str().unwrap_or_default() {
        "keep" => "Keep hand".into(),
        "mulligan" => "Take a mulligan".into(),
        "credit" => "Gain 1 credit".into(),
        "draw" => "Draw 1 card".into(),
        "end-turn" => "End turn".into(),
        "run" => "Run".into(),
        "select" | "choice" => human(a["pickPurpose"].as_str().unwrap_or("choose")),
        other => human(other),
    };
    let mut parts = vec![verb];
    if let Some(n) = a["id"].as_str().and_then(|s| id(s).ok()) {
        parts.push(card(n).title.clone());
    }
    if let Some(site) = a["server"].as_str() {
        parts.push(language::server_label(site));
    }
    for key in ["answer", "mode", "dynamic", "abilityMode", "trigger"] {
        if let Some(s) = a[key].as_str() {
            parts.push(human(s));
        }
        if a[key].is_number() {
            parts.push(a[key].to_string());
        }
    }
    for (key, word) in [
        ("abilityIndex", "ability"),
        ("subIndex", "subroutine"),
        ("deckPosition", "position"),
    ] {
        if let Some(n) = a[key].as_u64() {
            parts.push(format!("{word} {}", n + 1));
        }
    }
    if let Some(n) = a["creditCost"]
        .as_u64()
        .or_else(|| a["installCost"].as_u64())
        .filter(|&n| n != 0)
    {
        parts.push(format!("({n} credits)"));
    }
    parts.join(" ")
}

pub(super) fn menu(m: &Match, game: &ManualMatch, side: Side) -> Vec<Value> {
    let Some(mut projected) = game.acting_view(side) else {
        return vec![];
    };
    let Value::Array(mut actions) = projected["actions"].take() else {
        return vec![];
    };
    for (i, a) in actions.iter_mut().enumerate() {
        omit_nulls(a);
        a["key"] = capability(m, game, side, i).into();
        language::label(game, &projected, a);
        let object = a.as_object_mut().unwrap();
        object.remove("hand");
        for field in ["card", "target", "triggerSubject", "accessCard"] {
            if let Some(v) = object.get_mut(field)
                && let Some(s) = v.as_str()
            {
                *v = uid(s).into();
            }
        }
        if let Some(uid) = object.remove("accessCard") {
            object.insert("accessUid".into(), uid);
        }
    }
    actions
}

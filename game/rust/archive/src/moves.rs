//! Legacy PlaybackMove projections. The header is private to the acting
//! player. Filter by variant before copying any references into the reply.
use crate::{Error, MatchHistory, Node, Position, Viewer, seat};
use serde_json::{Value, json};

impl Position {
    /// The caller must authorize the seat first. Preference rows only exist
    /// so a playback writer can skip them without exposing timing settings.
    pub fn visible_move(&self, viewer: Viewer) -> Result<Value, Error> {
        project(&self.playback, viewer)
    }
}

impl MatchHistory {
    /// Opponent's basic draws and credits on this branch, in that order.
    /// A legacy caption alone cannot distinguish a basic click from a card.
    pub fn basic_clicks(&self, viewer: Viewer) -> Option<(usize, usize)> {
        let opponent = match viewer {
            Viewer::Corp => "runner",
            Viewer::Runner => "corp",
            Viewer::Spectator => return None,
        };
        let mut draws = 0;
        let mut credits = 0;
        for p in self.positions() {
            if p.playback.get("actor").and_then(Node::as_str) != Some(opponent) {
                continue;
            }
            match p.playback.get("kind")?.as_str()? {
                "legacy" | "private" => return None,
                "draw" => draws += 1,
                "credit" => credits += 1,
                _ => {}
            }
        }
        Some((draws, credits))
    }
}

fn project(move_: &Node, viewer: Viewer) -> Result<Value, Error> {
    let kind = move_
        .get("kind")
        .and_then(Node::as_str)
        .ok_or(Error::Invalid)?;
    if kind == "opening" {
        return Ok(json!({"kind":"opening"}));
    }
    let actor = move_
        .get("actor")
        .and_then(Node::as_str)
        .ok_or(Error::Invalid)?;
    let owner = match actor {
        "corp" => Viewer::Corp,
        "runner" => Viewer::Runner,
        _ => return Err(Error::Invalid),
    };
    if kind == "preference" {
        return Ok(json!({"kind":"preference","actor":actor}));
    }
    if viewer != owner {
        return Ok(json!({"kind":"private","actor":actor}));
    }
    let mut result = json!({"kind":kind,"actor":actor});
    for &key in fields(kind)? {
        let (name, optional) = match key.strip_suffix('?') {
            Some(name) => (name, true),
            None => (key, false),
        };
        let Some(field) = move_.get(name) else {
            if optional {
                continue;
            }
            return Err(Error::Invalid);
        };
        let mut value = field.to_json();
        if !validate(name, &mut value) {
            return Err(Error::Invalid);
        }
        result[name] = value;
    }
    if kind == "install" && result.get("server").is_some() && result.get("host").is_some()
        || kind == "timing"
            && ((actor == "corp" && result["window"] == "program-install")
                || (matches!(
                    result["window"].as_str(),
                    Some("program-install" | "payment")
                ) && !matches!(result["policy"].as_str(), Some("always" | "smart"))))
    {
        return Err(Error::Invalid);
    }
    Ok(result)
}

// Only fields belonging to the specific variant can leave this reader.
// Additive future fields and engine controls are deliberately ignored.
fn fields(kind: &str) -> Result<&'static [&'static str], Error> {
    Ok(match kind {
        "private" | "concede" | "respond" | "cancel-order" | "keep" | "mulligan" | "end-turn"
        | "pass" | "jack-out" | "credit" | "draw" | "purge" | "remove-tag" => &[],
        "legacy" => &["message"],
        "pause" => &["when", "enabled"],
        "timing" => &["window", "policy"],
        "run" => &["server", "credits?", "clicks?"],
        "approach" => &["server", "ice?"],
        "play" | "rez" | "score" | "advance" | "expend" | "steal" => {
            &["card", "credits?", "clicks?"]
        }
        "trash" => &["card", "source?", "credits?", "clicks?"],
        "leave" => &["card"],
        "install" => &[
            "card", "server?", "host?", "removed?", "credits?", "clicks?",
        ],
        "ability" => &[
            "source?", "target?", "mode?", "index?", "credits?", "clicks?",
        ],
        "subtypes" => &["source?", "types"],
        "stealth-pump" => &["source?", "change"],
        "counter-pump" => &["source?", "counter"],
        "break" => &[
            "breaker?",
            "ice",
            "subroutines",
            "counterBoost?",
            "breakCounter?",
            "credits?",
            "clicks?",
        ],
        "subroutine" => &["ice", "index", "effect"],
        "order" => &["targets", "deck"],
        "collect" => &["targets", "credits"],
        "discard" => &["targets", "endTurn"],
        "select" => &["targets", "purpose?", "source?"],
        "archives-pass" => &["tools", "targets?"],
        "bid" => &["contest", "credits", "source?"],
        "pay" => &["account", "source?", "credits", "remaining?"],
        "choice" => &[
            "purpose?", "source?", "server?", "mode?", "amount?", "answer?", "credits?", "clicks?",
        ],
        _ => return Err(Error::Unsupported),
    })
}

fn count(value: &Value) -> bool {
    matches!(value.as_u64(), Some(0..=1_000_000))
}

fn server(value: &Value) -> bool {
    value.as_str().is_some_and(|name| {
        matches!(name, "hq" | "rd" | "archives" | "new")
            || name.strip_prefix("remote").is_some_and(|n| {
                (1..=6).contains(&n.len())
                    && !n.starts_with('0')
                    && n.bytes().all(|b| b.is_ascii_digit())
            })
    })
}

fn identifier(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        && !matches!(
            s,
            "constructor"
                | "__proto__"
                | "toString"
                | "toLocaleString"
                | "valueOf"
                | "isPrototypeOf"
                | "propertyIsEnumerable"
                | "hasOwnProperty"
                | "__defineGetter__"
                | "__defineSetter__"
                | "__lookupGetter__"
                | "__lookupSetter__"
        )
}

fn reference(v: &mut Value) -> bool {
    let Some(fields) = v.as_object_mut() else {
        return false;
    };
    fields.retain(|key, _| {
        matches!(
            key.as_str(),
            "id" | "uid" | "face" | "server" | "zone" | "position" | "hidden"
        )
    });
    if fields.contains_key("hidden") {
        return fields.len() == 1 && v["hidden"] == true;
    }
    if fields.contains_key("server") {
        return fields.len() == 3
            && server(&v["server"])
            && matches!(v["zone"].as_str(), Some("root" | "ice"))
            && count(&v["position"]);
    }
    // Print membership is a catalog concern. Only identifiers and positive
    // face indices can be forwarded from a card reference.
    !fields.contains_key("zone")
        && !fields.contains_key("position")
        && v["id"].as_str().is_some_and(identifier)
        && v.get("uid")
            .is_none_or(|id| id.as_str().is_some_and(identifier))
        && v.get("face")
            .is_none_or(|n| matches!(n.as_u64(), Some(1..=1_000_000)))
}

fn list(v: &mut Value, check: impl FnMut(&mut Value) -> bool) -> bool {
    v.as_array_mut()
        .is_some_and(|list| (1..=512).contains(&list.len()) && list.iter_mut().all(check))
}

fn payment(v: &mut Value) -> bool {
    let Some(fields) = v.as_object_mut() else {
        return false;
    };
    fields.retain(|key, _| matches!(key.as_str(), "account" | "source" | "credits"));
    count(&v["credits"])
        && validate("account", &mut v["account"])
        && v.get_mut("source").is_none_or(reference)
}

fn validate(key: &str, v: &mut Value) -> bool {
    match key {
        "card" | "ice" | "host" | "source" | "target" | "breaker" => reference(v),
        "targets" | "removed" | "tools" => list(v, reference),
        "remaining" => list(v, payment),
        "account" => matches!(v.as_str(), Some("card" | "run" | "pool")),
        "subroutines" => list(v, |n| count(n)),
        "types" => list(v, |s| {
            matches!(
                s.as_str(),
                Some(
                    "barrier"
                        | "code gate"
                        | "sentry"
                        | "bioroid"
                        | "ap"
                        | "destroyer"
                        | "observer"
                        | "harmonic"
                        | "mythic"
                        | "trap"
                        | "tracer"
                        | "advertisement"
                        | "ambush"
                        | "deep net"
                        | "deflector"
                        | "expendable"
                        | "grail"
                        | "liability"
                        | "morph"
                        | "next"
                        | "psi"
                )
            )
        }),
        "counterBoost" | "breakCounter" => {
            let Some(fields) = v.as_object_mut() else {
                return false;
            };
            fields.retain(|key, _| matches!(key.as_str(), "count" | "type"));
            matches!(v["type"].as_str(), Some("power" | "virus"))
                && matches!(v["count"].as_u64(), Some(1..=1_000_000))
        }
        "counter" => matches!(v.as_str(), Some("power" | "virus")),
        "change" => matches!(v.as_i64(), Some(2 | 3 | -3 | 5 | 7)),
        "enabled" | "endTurn" | "answer" | "deck" => v.is_boolean(),
        "amount" | "index" | "credits" | "clicks" => count(v),
        "mode" => v.as_str().is_some_and(|s| {
            identifier(s)
                && s.len() <= 64
                && s.as_bytes()[0].is_ascii_lowercase()
                && s.bytes().all(|b| !b.is_ascii_uppercase() && b != b'.')
        }),
        "when" => matches!(v.as_str(), Some("next" | "all" | "program" | "funding")),
        "window" => matches!(
            v.as_str(),
            Some(
                "start-window"
                    | "response"
                    | "end-window"
                    | "initiation"
                    | "approach-ice"
                    | "encounter-ice"
                    | "movement"
                    | "inward"
                    | "approach-server"
                    | "payment"
                    | "program-install"
            )
        ),
        "policy" => matches!(v.as_str(), Some("smart" | "able" | "always" | "pass")),
        "purpose" => matches!(
            v.as_str(),
            Some(
                "access"
                    | "markIce"
                    | "hostOnIce"
                    | "host"
                    | "install"
                    | "replace"
                    | "trash"
                    | "discard"
                    | "recover"
                    | "order"
                    | "run"
                    | "targetServer"
                    | "mode"
                    | "jackOut"
                    | "fireSub"
                    | "playOperation"
                    | "moveUpgrade"
                    | "advance"
                    | "removeAdvancement"
                    | "derez"
                    | "recycle"
                    | "returnToDeck"
                    | "draw"
                    | "forfeit"
                    | "psiBid"
                    | "preventDamage"
                    | "removeTags"
                    | "recoverAgenda"
                    | "purge"
                    | "optional"
                    | "accessLimit"
            )
        ),
        "effect" => matches!(v.as_str(), Some("break" | "fire")),
        "contest" => matches!(v.as_str(), Some("psi" | "trace")),
        "server" => server(v),
        "message" => seat::message(v).is_ok(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_payment_preserves_card_references_only_for_the_acting_seat() {
        let saved: Node = serde_json::from_value(json!({
            "kind":"pay","actor":"corp","account":"card","credits":1,
            "source":{"id":"hedge_fund","uid":"i1","private":{"choice":"secret"}},
            "remaining":[{"account":"pool","credits":2,"key":"secret"}],
            "future":{"selection":"secret"}
        }))
        .unwrap();
        assert_eq!(
            project(&saved, Viewer::Corp).unwrap(),
            json!({
                "kind":"pay","actor":"corp","account":"card","credits":1,
                "source":{"id":"hedge_fund","uid":"i1"},
                "remaining":[{"account":"pool","credits":2}]
            })
        );
        for viewer in [Viewer::Runner, Viewer::Spectator] {
            assert_eq!(
                project(&saved, viewer).unwrap(),
                json!({"kind":"private","actor":"corp"})
            );
        }
    }

    #[test]
    fn hidden_references_and_legacy_captions_cannot_contain_hidden_metadata() {
        for move_ in [
            json!({"kind":"play","actor":"corp","card":{"hidden":true,"id":"secret"}}),
            json!({"kind":"legacy","actor":"corp","message":{"key":"@legacy","args":{"0":{"private":"secret"}}}}),
            json!({"kind":"install","actor":"corp","card":{"hidden":true},"host":{"hidden":true},"server":"hq"}),
        ] {
            let saved: Node = serde_json::from_value(move_).unwrap();
            assert_eq!(project(&saved, Viewer::Corp), Err(Error::Invalid));
        }
    }
}

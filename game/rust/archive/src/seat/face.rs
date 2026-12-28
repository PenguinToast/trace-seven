//! Wire fields for one already-authorized card. Both the archive reader
//! and live spectator projection traverse attachments with their own
//! audience checks and apply this policy to each physical face.
use super::{Error, Value, message};

fn rows(value: Option<&mut Value>) -> Result<&mut [Value], Error> {
    match value {
        None => Ok(&mut []),
        Some(Value::Array(items)) => Ok(items),
        _ => Err(Error::Invalid),
    }
}

/// A visible handle or a remembered print grants no access to an unrevealed
/// card's title, modifiers or abilities. Unknown controls never become public.
pub fn filter_face(value: &mut Value) -> Result<(), Error> {
    let face = value.as_object_mut().ok_or(Error::Invalid)?;
    let shown = face
        .get("id")
        .and_then(Value::as_str)
        .is_some_and(|id| !id.is_empty());
    let public = shown && face.get("facedown") != Some(&Value::Bool(true));
    let held = face.get("hostedState").is_some_and(|s| s == "held");
    let condition = public && held && face.get("hostedCondition") == Some(&Value::Bool(true));
    face.retain(|name, value| match name.as_str() {
        "uid" | "hostedSide" | "hostedState" | "otherZone" => value.is_string(),
        "seenId" => !shown && value.is_string(),
        "facedown" => value.is_boolean(),
        "counters" | "hosted" | "suppressed" => true,
        _ if !shown => false,
        "points" => public && value.is_i64(),
        "hostedCondition" => condition,
        "pointsModifier" => condition && value.is_i64(),
        "id" | "title" => value.is_string(),
        "recurringCredit" | "stealthCredit" => public && !held && value == &Value::Bool(true),
        "rezzed" | "installedThisTurn" | "suppressesHost" | "scoreEffect" => value.is_boolean(),
        "face" | "strength" | "advancement" => value.is_number(),
        "iceTypes" | "blockedServers" => value
            .as_array()
            .is_some_and(|items| items.iter().all(Value::is_string)),
        "turnLimits" | "runLimits" | "strengthSources" | "subs" => true,
        _ => false,
    });
    if let Some(counters) = face.get_mut("counters") {
        counters
            .as_object_mut()
            .ok_or(Error::Invalid)?
            .retain(|key, n| {
                n.is_number()
                    && matches!(
                        key.as_str(),
                        "advancement"
                            | "agenda"
                            | "hostedBadPub"
                            | "badPub"
                            | "credit"
                            | "power"
                            | "virus"
                    )
            });
    }
    if let Some(suppressed) = face.get_mut("suppressed") {
        suppressed
            .as_object_mut()
            .ok_or(Error::Invalid)?
            .retain(|key, v| v.is_string() && matches!(key.as_str(), "source" | "until"));
    }
    for key in ["turnLimits", "runLimits"] {
        for limit in rows(face.get_mut(key))? {
            limit
                .as_object_mut()
                .ok_or(Error::Invalid)?
                .retain(|k, v| match k.as_str() {
                    "label" => v.is_string(),
                    "used" => v.is_boolean(),
                    _ => false,
                });
        }
    }
    for source in rows(face.get_mut("strengthSources"))? {
        let source = source.as_object_mut().ok_or(Error::Invalid)?;
        source.retain(|k, v| match k.as_str() {
            "label" => true,
            "amount" => v.is_number(),
            "until" => v.as_str() == Some("run"),
            _ => false,
        });
        message(source.get_mut("label").ok_or(Error::Invalid)?)?;
    }
    for sub in rows(face.get_mut("subs"))? {
        let row = sub.as_object_mut().ok_or(Error::Invalid)?;
        row.retain(|k, v| match k.as_str() {
            "rowId" | "label" => v.is_string(),
            "broken" | "fired" | "granted" => v.is_boolean(),
            "labelMessage" | "subEffect" => true,
            _ => false,
        });
        if let Some(label) = row.get_mut("labelMessage") {
            message(label)?;
        }
        if let Some(effect) = row.get_mut("subEffect") {
            effect
                .as_object_mut()
                .ok_or(Error::Invalid)?
                .retain(|k, v| match k.as_str() {
                    "installFrom" | "iceOnly" | "replacement" | "end" => v.is_string(),
                    "damage" | "runnerGain" | "creditLoss" => v.is_number(),
                    "installRequired" | "copySub" | "noSteal" | "noSpend" | "endOnOddCost"
                    | "damagePerTag" | "core" | "tag" | "trash" | "returnToGrip" | "selfTrash"
                    | "safeToFire" | "credit" => v.is_boolean(),
                    _ => false,
                });
        }
    }
    Ok(())
}

/// The source has already been disclosed to this audience. Preserve its
/// public breach contribution without copying controls or private costs.
pub fn filter_run_source(source: &mut Value) -> Result<(), Error> {
    let source = source.as_object_mut().ok_or(Error::Invalid)?;
    for key in ["id", "uid"] {
        if !source.get(key).is_some_and(Value::is_string) {
            return Err(Error::Invalid);
        }
    }
    source.retain(|key, value| match key.as_str() {
        "id" | "uid" => true,
        "virusAccess" => value.as_u64().is_some(),
        _ => false,
    });
    Ok(())
}

/// Discard private control data before returning the encounter card to
/// the caller's normal face traversal. A run path can be explicitly absent.
pub fn filter_run(run: &mut Value) -> Result<Option<&mut Value>, Error> {
    let run = run.as_object_mut().ok_or(Error::Invalid)?;
    run.retain(|k, v| match k.as_str() {
        "server" | "phase" | "ice" => v.is_string(),
        "position" | "credits" => v.is_number(),
        "preventedStop" | "noSteal" | "noSpend" | "noAccess" => v.is_boolean(),
        "traversal" | "replacement" | "temporaryIce" => true,
        _ => false,
    });
    if let Some(path) = run.get_mut("traversal").filter(|p| !p.is_null()) {
        path.as_object_mut()
            .ok_or(Error::Invalid)?
            .retain(|k, v| match k.as_str() {
                "iceAhead" => v.is_number(),
                "reached" => v.is_boolean(),
                "bypassed" => v.is_string(),
                _ => false,
            });
    }
    if let Some(value) = run.get_mut("replacement") {
        replacement(value, CopyRef::Explicit)?;
    }
    Ok(run.get_mut("temporaryIce"))
}

/// A compact event can refer to its own disclosed cause. Neither an active
/// run nor a target has that context. The playback reader resolves links
/// later, against this audience's event or retained legacy caption.
pub(super) enum CopyRef {
    Explicit,
    EventSource,
}

impl CopyRef {
    pub(super) fn filter(self, source: &mut Value) -> Result<(), Error> {
        let fields = source.as_object_mut().ok_or(Error::Invalid)?;
        if let Some(via) = fields.get("via") {
            if !matches!(self, Self::EventSource)
                || via != "copy"
                || fields.contains_key("id")
                || fields.contains_key("uid")
            {
                return Err(Error::Invalid);
            }
            fields.retain(|key, _| key == "via");
        } else {
            fields.retain(|key, v| {
                matches!(key.as_str(), "uid" | "id") && v.as_str().is_some_and(|s| !s.is_empty())
            });
            if fields.len() != 2 {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
}

pub(super) fn replacement(value: &mut Value, source: CopyRef) -> Result<(), Error> {
    let fields = value.as_object_mut().ok_or(Error::Invalid)?;
    fields.retain(|k, v| match k.as_str() {
        "server" | "target" => v.is_string(),
        "total" => v.is_number(),
        "source" => true,
        _ => false,
    });
    source.filter(fields.get_mut("source").ok_or(Error::Invalid)?)
}

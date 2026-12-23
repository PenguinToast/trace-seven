//! Private deck drafts and organization. Unlike a match registration, a
//! draft may include zero copies and need not be a playable deck.
use super::*;
use unicode_normalization::UnicodeNormalization;

fn draft(deck: &Value) -> bool {
    only(
        deck,
        &["name", "plan", "identity", "side", "format", "cards"],
    ) && plain(&deck["name"], 256, false)
        && deck.get("plan").is_none_or(|s| plain(s, 8192, true))
        && deck["format"].as_str().is_some_and(known_format)
        && deck["identity"]
            .as_str()
            .and_then(profile_card)
            .is_some_and(|(side, kind)| kind == "identity" && deck["side"] == side)
        && deck["cards"].as_object().is_some_and(|items| {
            items
                .iter()
                .all(|(id, n)| matches!(n.as_u64(), Some(0..=99)) && profile_card(id).is_some())
        })
}

fn label_id(id: &str) -> bool {
    id.len() == 26
        && id.starts_with('n')
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn label_name(name: &Value) -> Result<String> {
    if !plain(name, 32, false) {
        return Err(DECKS);
    }
    let text = name.as_str().ok_or(DECKS)?;
    if text.trim() != text
        || !text.nfc().eq(text.chars())
        || text.contains(['\u{2028}', '\u{2029}'])
        || !text.chars().any(|c| {
            !c.is_whitespace()
                && !matches!(c,
            '\u{ad}'|'\u{034f}'|'\u{115f}'|'\u{1160}'|'\u{17b4}'|'\u{17b5}'|'\u{180b}'..='\u{180f}'|
            '\u{200b}'..='\u{200f}'|'\u{2060}'..='\u{206f}'|'\u{3164}'|'\u{fe00}'..='\u{fe0f}'|
            '\u{feff}'|'\u{ffa0}'|'\u{fff0}'..='\u{fff8}'|'\u{1bca0}'..='\u{1bca3}'|
            '\u{1d173}'..='\u{1d17a}'|'\u{e0000}'..='\u{e0fff}')
        })
    {
        return Err(DECKS);
    }
    Ok(text.nfkc().collect::<String>().to_lowercase())
}

fn preferences(prefs: &Value, old: &Value, custom: &Value) -> Result<Value> {
    if !only(prefs, &["decks", "labels", "deleted"]) {
        return Err(DECKS);
    }
    let mut output = json!({"decks":{}, "labels":{}});
    let labels = prefs["labels"]
        .as_object()
        .filter(|v| v.len() <= 12288)
        .ok_or(DECKS)?;
    let mut names = HashSet::new();
    for (key, label) in labels {
        if !label_id(key)
            || !only(label, &["name", "color"])
            || !names.insert(label_name(&label["name"])?)
            || !matches!(
                label["color"].as_str(),
                Some("mint" | "orange" | "purple" | "yellow" | "blue" | "pink")
            )
        {
            return Err(DECKS);
        }
    }
    // Once removed, a label ID cannot be restored by a stale device.
    let mut deleted = BTreeSet::new();
    if let Some(values) = prefs.get("deleted") {
        for v in values.as_array().ok_or(DECKS)? {
            let key = v.as_str().ok_or(DECKS)?;
            if !label_id(key) || labels.contains_key(key) || !deleted.insert(key) {
                return Err(DECKS);
            }
        }
    }
    deleted.extend(
        old["deleted"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str),
    );
    if deleted.len() > 32768 {
        return Err(DECKS);
    }
    if !deleted.is_empty() {
        output["deleted"] = json!(deleted);
    }
    let entries = prefs["decks"]
        .as_object()
        .filter(|v| v.len() <= 1024)
        .ok_or(DECKS)?;
    let mut recent = Vec::new();
    for (key, item) in entries {
        if !id(key, 80)
            || !only(item, &["favorite", "archived", "recent", "labels"])
            || item.get("favorite").is_some_and(|v| !v.is_boolean())
            || item
                .get("archived")
                .is_some_and(|v| !v.is_boolean() || v == true && !token(key))
            || item
                .get("recent")
                .is_some_and(|v| !matches!(v.as_u64(), Some(1..=MAX_INT)))
        {
            return Err(DECKS);
        }
        let mut assigned = Vec::new();
        if let Some(values) = item.get("labels") {
            let mut unique = HashSet::new();
            for v in values.as_array().filter(|v| v.len() <= 12).ok_or(DECKS)? {
                let k = v.as_str().ok_or(DECKS)?;
                if !labels.contains_key(k) || !unique.insert(k) {
                    return Err(DECKS);
                }
                if !deleted.contains(k) {
                    assigned.push(k);
                }
            }
        }
        let Some(side) = deck::preset_side(key).or_else(|| custom[key]["side"].as_str()) else {
            continue;
        };
        let mut saved = json!({});
        if item["favorite"] == true {
            saved["favorite"] = json!(true);
        }
        if item["archived"] == true {
            saved["archived"] = json!(true);
        }
        if let Some(n) = item["recent"].as_u64() {
            recent.push((std::cmp::Reverse(n), key, side));
        }
        if !assigned.is_empty() {
            for k in &assigned {
                output["labels"][*k] = labels[*k].clone();
            }
            saved["labels"] = json!(assigned);
        }
        if saved != json!({}) {
            output["decks"][key] = saved;
        }
    }
    recent.sort_unstable();
    let mut counts = [0, 0];
    for (std::cmp::Reverse(n), key, side) in recent {
        let count = &mut counts[usize::from(side == "runner")];
        if *count < 40 {
            output["decks"][key]["recent"] = json!(n);
            *count += 1;
        }
    }
    Ok(output)
}

pub(super) fn save(data: &mut Value, submitted: &Value, old: &Value) -> Result<()> {
    if let Some(custom) = submitted.get("custom") {
        for (id, deck) in custom.as_object().filter(|c| c.len() <= 500).ok_or(DECKS)? {
            if !token(id) || !draft(deck) {
                return Err(Failure(400, "A saved deck has invalid cards or format."));
            }
        }
        data["custom"] = custom.clone();
    }
    if let Some(prefs) = submitted.get("deckPrefs").or_else(|| old.get("deckPrefs")) {
        data["deckPrefs"] = preferences(prefs, &old["deckPrefs"], &data["custom"])?;
    }
    Ok(())
}

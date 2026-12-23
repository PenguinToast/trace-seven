//! A given journal fact has the same ordinal in both seats. A spectator
//! may see a payment, for instance, without either the payer's private
//! action or the opposing seat's knowledge of a particular card.
use super::super::playback;
use serde_json::{Map, Value, json};

fn pair<'a>(views: &'a [Value; 2], key: &str) -> Option<(&'a [Value], &'a [Value])> {
    let [a, b] = views.each_ref().map(|v| v[key].as_array());
    let (a, b) = (a?, b?);
    (a.len() == b.len()).then_some((a, b))
}

fn line(text: &Value, x: &Value, y: &Value, full: bool) -> Value {
    if x == y && x.get("raw") == Some(text) {
        return x.clone();
    }
    if full
        && let Some(row) = [x, y]
            .into_iter()
            .find(|row| row.get("raw") == Some(text) && row["cause"]["kind"] != "hidden")
    {
        return row.clone();
    }
    let mut row = json!({"kind":"other","message":playback::literal(text.as_str().unwrap_or("Decision")),"raw":text});
    if x["cause"] != y["cause"] {
        row["cause"] = json!({"kind":"hidden"});
    } else if let Some(cause) = x.get("cause") {
        row["cause"] = cause.clone();
    }
    row
}

// Only merge entire fields. In particular never build a named action from
// one seat's UID and the other seat's card or invocation. Omniscient views
// can retain a whole disclosed field where the other seat saw no value.
fn receipt(a: &Value, b: &Value, full: bool) -> Value {
    if a == b {
        return a.clone();
    }
    let mut out = Map::new();
    if let (Some(x), Some(y)) = (a.as_object(), b.as_object()) {
        for (k, v) in x {
            if y.get(k) == Some(v) || full && !y.contains_key(k) {
                out.insert(k.clone(), v.clone());
            }
        }
        if full {
            for (k, v) in y {
                if !x.contains_key(k) {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
    }
    let mut out = Value::Object(out);
    // A damage loss is public, but the handle from the grip belongs
    // exclusively to the Runner. Do not merge individual fields of cards.
    if a["kind"] == "damage" && a["lost"] != b["lost"] {
        out["lost"] = if full {
            b["lost"].clone()
        } else {
            a["lost"].clone()
        };
    }
    if a["cause"] != b["cause"] {
        out["cause"] = if full {
            if a["cause"]["kind"] == "hidden" {
                b["cause"].clone()
            } else {
                a["cause"].clone()
            }
        } else {
            json!({"kind":"hidden"})
        };
    }
    if a["start"] != b["start"]
        && a["start"]["server"].is_string()
        && a["start"]["server"] == b["start"]["server"]
    {
        out["start"] = if full && a["start"]["sourceId"].is_string() {
            a["start"].clone()
        } else if full && b["start"]["sourceId"].is_string() {
            b["start"].clone()
        } else {
            json!({"server":a["start"]["server"]})
        };
    }
    out
}

fn resource(a: &Value, b: &Value, full: bool) -> Value {
    if full {
        // The source and its message are a single disclosure. Keep the
        // named row wholesale instead of interpolating the other label.
        return if a["sourceId"].is_string()
            || !b["sourceId"].is_string() && a["bankUid"].is_string()
        {
            a.clone()
        } else {
            b.clone()
        };
    }
    let mut row = receipt(a, b, false);
    if a["sourceId"] != b["sourceId"]
        || a["sourceUid"] != b["sourceUid"]
        || a["source"] != b["source"]
    {
        for key in ["sourceId", "sourceUid", "identity", "action"] {
            row.as_object_mut().unwrap().remove(key);
        }
        row["source"] = "Card ability".into();
        row["sourceMessage"] = json!({"key":"Card ability"});
    }
    row
}

pub(super) fn project(out: &mut Value, views: &[Value; 2], full: bool) {
    let [corp, runner] = views;
    if let (Some(lines), Some((a, b))) = (out["log"].as_array(), pair(views, "logMessages"))
        && lines.len() == a.len()
    {
        let rows = lines
            .iter()
            .zip(a.iter().zip(b))
            .map(|(text, (x, y))| line(text, x, y, full))
            .collect();
        out["logMessages"] = Value::Array(rows);
    }
    // Dependent receipts use local positions. A private-only event would
    // invalidate that mapping and must not be paired with a later event.
    let Some((a, b)) = pair(views, "events") else {
        return;
    };
    if !corp["eventCount"].is_number()
        || corp["eventCount"] != runner["eventCount"]
        || corp["logCount"] != runner["logCount"]
        || a.iter().zip(b).any(|(x, y)| {
            x["at"] != y["at"] || x["kind"] != y["kind"] || x["offset"] != y["offset"]
        })
    {
        return;
    }
    out["events"] = Value::Array(a.iter().zip(b).map(|(x, y)| receipt(x, y, full)).collect());
    out["eventCount"] = corp["eventCount"].clone();
    let mut complete = corp["receipts"] == true && runner["receipts"] == true;
    for key in ["resources", "boardReceipts", "advancements"] {
        if corp[key] == runner[key] {
            if let Some(rows) = corp.get(key) {
                out[key] = rows.clone();
            }
            continue;
        }
        let Some((a, b)) = pair(views, key) else {
            complete = false;
            continue;
        };
        if a.iter().zip(b).any(|(x, y)| {
            ["at", "owner", "amount", "side", "uid", "kind", "event"]
                .iter()
                .any(|field| x[*field] != y[*field])
        }) {
            complete = false;
            continue;
        }
        out[key] = Value::Array(
            a.iter()
                .zip(b)
                .map(|(x, y)| {
                    if key == "resources" {
                        resource(x, y, full)
                    } else {
                        receipt(x, y, full)
                    }
                })
                .collect(),
        );
    }
    if complete {
        out["receipts"] = true.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grip_handles_from_damage_require_full_consent() {
        let public = json!({"kind":"damage","amount":1,"lost":[{"id":"cleaver"}]});
        let mut private = public.clone();
        private["lost"][0]["uid"] = "runner-only".into();
        assert_eq!(receipt(&public, &private, false), public);
        assert_eq!(receipt(&public, &private, true), private);
    }

    #[test]
    fn public_payout_has_its_owner_but_no_link_to_a_concealed_copy() {
        let mut public = json!({"log":["Decision"]});
        let mut full = public.clone();
        let concealed = json!({"kind":"hidden"});
        let hidden = json!({
            "logCount":14, "eventCount":12,
            "logMessages":[{"raw":"corp gains 1 credit","cause":concealed}],
            "events":[{"kind":"effect","type":"gain","at":14,"cause":concealed}],
            "resources":[{"kind":"credits","side":"corp","owner":14,"amount":1,"cause":{"kind":"event","event":12},
                "source":"Card ability","sourceMessage":{"key":"Card ability"}}]
        });
        let mut disclosed = hidden.clone();
        let action = json!({"kind":"ability","uid":"secret-copy","id":"secret-print","key":"secret-activation"});
        for k in ["events", "logMessages", "resources"] {
            disclosed[k][0]["action"] = action.clone();
        }
        for k in ["events", "logMessages"] {
            disclosed[k][0]["cause"] =
                json!({"kind":"card","uid":"secret-copy","id":"secret-print"});
        }
        disclosed["resources"][0]["source"] = "secret-card".into();
        disclosed["resources"][0]["sourceId"] = "secret-print".into();
        disclosed["resources"][0]["sourceUid"] = "secret-copy".into();
        disclosed["resources"][0]["sourceMessage"] =
            json!({"key":"@card","args":{"0":"secret-card"}});
        let views = [disclosed, hidden];
        project(&mut public, &views, false);
        project(&mut full, &views, true);
        assert_eq!(full["resources"][0]["action"], action);
        assert_eq!(public["resources"][0]["owner"], 14);
        assert_eq!(public["resources"][0]["cause"]["event"], 12);
        assert_eq!(public["events"][0]["cause"], concealed);
        assert_eq!(public["events"][0]["type"], "gain");
        assert!(!public.to_string().contains("secret"));
    }
}

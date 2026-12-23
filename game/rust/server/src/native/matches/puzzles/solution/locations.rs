//! One-based public positions in a portable puzzle command. Every lookup
//! is scoped to the caller's view at that decision.
use serde_json::Value;

pub(in super::super) fn location<'a>(view: &'a Value, path: &str) -> Option<&'a Value> {
    fn slot(s: &str) -> Option<usize> {
        if s.starts_with('0') || !s.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        s.parse::<usize>().ok()?.checked_sub(1)
    }
    let mut parts = path.split(".hosted.");
    let (name, position) = parts.next()?.rsplit_once('.')?;
    let index = slot(position)?;
    let mut face = match name {
        "rig" => &view["rig"][index],
        "grip" => &view["runner"]["hand"][index],
        "heap" => &view["runner"]["discard"][index],
        "hq" => &view["corp"]["hand"][index],
        "archives" => &view["corp"]["discard"][index],
        "encounter" if index == 0 => &view["run"]["temporaryIce"],
        _ => match name.split_once('.')? {
            (seat @ ("corp" | "runner"), "identity") if index == 0 => &view[seat]["identity"],
            (seat @ ("corp" | "runner"), zone @ ("scored" | "other")) => &view[seat][zone][index],
            (server, zone @ ("root" | "ice")) => {
                let site = view["servers"]
                    .as_array()?
                    .iter()
                    .find(|s| s["id"] == server)?;
                &site[zone][index]
            }
            _ => return None,
        },
    };
    for child in parts {
        face = &face["hosted"][slot(child)?];
    }
    face["uid"].is_string().then_some(face)
}

fn at(face: &Value, uid: &Value, path: String) -> Option<String> {
    if face["uid"] == *uid {
        return Some(path);
    }
    face["hosted"]
        .as_array()?
        .iter()
        .enumerate()
        .find_map(|(i, p)| at(p, uid, format!("{path}.hosted.{}", i + 1)))
}
pub(in super::super) fn slot_of(v: &Value, uid: &Value) -> Option<String> {
    uid.as_str()?;
    for seat in ["corp", "runner"] {
        if let Some(id) = at(&v[seat]["identity"], uid, format!("{seat}.identity.1")) {
            return Some(id);
        }
        for (name, zone) in [
            ("hand", if seat == "corp" { "hq" } else { "grip" }),
            ("discard", if seat == "corp" { "archives" } else { "heap" }),
            ("scored", "scored"),
            ("other", "other"),
        ] {
            let prefix = if zone == name {
                format!("{seat}.{zone}")
            } else {
                zone.into()
            };
            if let Some(id) = pile(&v[seat][name], uid, &prefix) {
                return Some(id);
            }
        }
    }
    if let Some(id) = pile(&v["rig"], uid, "rig") {
        return Some(id);
    }
    for server in v["servers"].as_array()? {
        for zone in ["root", "ice"] {
            if let Some(id) = pile(
                &server[zone],
                uid,
                &format!("{}.{zone}", server["id"].as_str()?),
            ) {
                return Some(id);
            }
        }
    }
    at(&v["run"]["temporaryIce"], uid, "encounter.1".into())
}
fn pile(zone: &Value, uid: &Value, path: &str) -> Option<String> {
    zone.as_array()?
        .iter()
        .enumerate()
        .find_map(|(i, p)| at(p, uid, format!("{path}.{}", i + 1)))
}

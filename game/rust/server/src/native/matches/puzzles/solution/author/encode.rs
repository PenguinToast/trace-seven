//! Encode only a choice that the existing demonstration reader will
//! resolve back to the same menu entry. A title alone can be ambiguous.
//! Add a one-based location only to distinguish matching physical copies.
use super::super::{Step, current_ice};
use super::{Value, json};
use serde::Deserialize;

use super::super::slot_of as location;

fn movement(v: &Value, a: &Value, distinguish: bool) -> Option<Value> {
    let card = |id: &Value, uid: &Value| {
        let mut p = json!({"id":id.as_str()?});
        if distinguish && let Some(path) = location(v, uid) {
            p["uid"] = path.into();
        }
        Some(p)
    };
    let face = |f: &Value| card(&f["id"], &f["uid"]);
    let target = || card(&a["id"], &a["card"]);
    let focus = || face(&v["focus"]);
    let visible = |uid: &Value| {
        let path = location(v, uid)?;
        let face = super::super::location(v, &path)?;
        Some(json!({"uid":path,"id":face["id"].as_str()?}))
    };
    let mut result = if let Some(kind @ ("steal" | "leave" | "trash")) = a["access"].as_str() {
        let mut take = json!({"kind":kind,"card":face(&v["access"]).or_else(focus)?});
        if kind == "trash"
            && let Some(source) = card(&a["accessSource"], &a["accessUid"])
        {
            take["source"] = source;
        }
        take
    } else if matches!(a["message"]["kind"].as_str(), Some("iceType" | "iceTypes")) {
        let message = &a["message"];
        let types = if message["kind"] == "iceType" {
            json!([message["type"].as_str()?])
        } else {
            message["types"].clone()
        };
        json!({"kind":"subtypes","source":focus(),"types":types})
    } else if a["dynamic"] == "auto-pump-and-break" {
        let ice = current_ice(v)?;
        let subs = ice["subs"]
            .as_array()?
            .iter()
            .enumerate()
            .filter_map(|(i, s)| (s["fired"] != true && s["broken"] != true).then_some(i))
            .collect::<Vec<_>>();
        json!({"kind":"break","breaker":target()?,"ice":face(ice)?,"subroutines":subs,
               "credits":0,"clicks":0,"breakCounter":a["breakCounter"],"counterBoost":a["counterBoost"]})
    } else if a["mode"].is_number() && (!v["traceBid"].is_null() || !v["psiBid"].is_null()) {
        json!({"kind":"bid","contest":if v["psiBid"].is_null(){"trace"}else{"psi"},"source":focus(),"credits":a["mode"]})
    } else if a["mode"].is_number() && !v["funding"].is_null() {
        let s = super::super::payment::unassigned(v).next()?;
        json!({"kind":"pay","account":s["kind"],"source":visible(&s["uid"]),"credits":a["mode"]})
    } else if a["pickPurpose"] == "run" && a["mode"].is_string() {
        json!({"kind":"run","server":a["mode"]})
    } else if !a["serverInstall"].is_null()
        || a["pickPurpose"] == "install"
        || (a["kind"] == "play"
            && a["id"]
                .as_str()
                .and_then(|id| trace7_live::manual::id(id).ok())
                .is_some_and(|id| {
                    !matches!(
                        id.card().kind,
                        trace7_live::manual::Kind::Event | trace7_live::manual::Kind::Operation
                    )
                }))
    {
        let dest = a
            .get("server")
            .or_else(|| a.get("fixedServer"))
            .unwrap_or(&a["serverInstall"]["server"]);
        json!({"kind":"install","card":target().or_else(focus)?,"server":dest})
    } else if a["subIndex"].is_number() || a["pickPurpose"] == "fireSub" {
        json!({"kind":"subroutine","ice":face(current_ice(v)?)?,
            "index":a.get("subIndex").unwrap_or(&a["mode"]),
            "effect":if a["pickPurpose"]=="fireSub"{"fire"}else{"break"}})
    } else {
        match a["kind"].as_str()? {
            kind @ ("credit" | "draw" | "end-turn" | "purge" | "remove-tag" | "jack-out") => {
                json!({"kind":kind})
            }
            "continue"
                if v["phase"] == "movement" && v["window"].is_null() && v["run"].is_object() =>
            {
                json!({"kind":"approach","server":v["run"]["server"],"ice":super::super::approaching(v).and_then(face)})
            }
            "continue" => json!({"kind":"pass"}),
            "trash-resource" => json!({"kind":"trash","card":target()?}),
            "run" => json!({"kind":"run","server":a["server"]}),
            kind @ ("score" | "advance" | "rez" | "play" | "expend") => {
                json!({"kind":kind,"card":target()?})
            }
            "ability" | "dynamic-ability" | "runner-ability" => {
                json!({"kind":"ability","source":target()?,"index":a["abilityIndex"],
                "target":a.get("target").or_else(||a.get("triggerSubject")).and_then(visible),
                "mode":a.get("abilityMode").cloned().or_else(||(a["dynamic"]=="pump").then(||json!("pump"))).or_else(||a["breakCount"].is_number().then(||json!("break")))})
            }
            "select" | "choice" if a["card"].is_string() => {
                let mut selected =
                    json!({"kind":"select","purpose":a["pickPurpose"],"source":focus()});
                let piece = target().or_else(|| {
                    for s in v["servers"].as_array()? {
                        for zone in ["root", "ice"] {
                            if let Some(index) = s[zone]
                                .as_array()?
                                .iter()
                                .position(|p| p["uid"] == a["card"])
                            {
                                return Some(
                                    json!({"server":s["id"],"zone":zone,"position":index+1}),
                                );
                            }
                        }
                    }
                    None
                })?;
                selected["targets"] = json!([piece]);
                selected
            }
            "choice" => {
                let source = if a["mode"] == "skip-faceup" {
                    Some(json!({"id":a["accessSource"].as_str()?}))
                } else {
                    focus()
                };
                let mut choice = json!({"kind":"choice","answer":a["answer"],"purpose":a["pickPurpose"],"source":source});
                if a["mode"].is_number() {
                    choice["amount"] = a["mode"].clone();
                } else if a["server"].is_string() {
                    choice["server"] = a["server"].clone();
                } else if !a["mode"].is_null() {
                    choice["mode"] = a["mode"].clone();
                }
                choice
            }
            _ => return None,
        }
    };
    result["actor"] = v["side"].clone();
    if matches!(
        result["kind"].as_str(),
        Some(
            "advance"
                | "rez"
                | "score"
                | "expend"
                | "play"
                | "install"
                | "run"
                | "ability"
                | "break"
                | "choice"
                | "trash"
                | "steal"
        )
    ) {
        if let Some(cost) = a.get("creditCost").or_else(|| a.get("installCost")) {
            result["credits"] = cost.clone();
        }
        if let Some(cost) = a.get("clickCost") {
            result["clicks"] = cost.clone();
        }
    }
    super::board::omit_nulls(&mut result);
    Some(result)
}

pub(in super::super) fn record(v: &Value, i: usize) -> Option<Value> {
    for distinguish in [false, true] {
        let m = movement(v, &v["actions"][i], distinguish)?;
        if Step::deserialize(&m).ok()?.resolve(v) == Some(i) {
            return Some(m);
        }
    }
    None
}

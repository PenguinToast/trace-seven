//! Reference browser contract tests only. Encode only a choice that the existing demonstration reader will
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
    let target = || {
        let mut p = card(&a["id"], &a["card"])?;
        if distinguish && let Some(path) = a.get("pickSlot") {
            p["uid"] = path.clone();
        }
        Some(p)
    };
    let focus = || face(&v["focus"]);
    let visible = |uid: &Value| {
        let path = location(v, uid)?;
        let face = super::super::location(v, &path)?;
        Some(json!({"uid":path,"id":face["id"].as_str()?}))
    };
    let mut result = if let Some(subject) = a.get("triggerSubject") {
        json!({"kind":"ability","source":target()?,"target":visible(subject)?})
    } else if let Some(id) = super::super::wire_tests::decline_source(a) {
        json!({"kind":"choice","mode":a["mode"],"source":{"id":id.as_str()?}})
    } else if a["access"] == "ability" && a["pickPurpose"] == "host" {
        let source = card(&a["accessSource"], &a["accessUid"])?;
        let target = face(&v["accessing"]).or_else(focus)?;
        json!({"kind":"ability","source":source,"target":target})
    } else if let Some(kind @ ("steal" | "leave" | "trash")) = a["access"].as_str() {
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
        let mut source = visible(&s["uid"]);
        if !distinguish && let Some(card) = source.as_mut().and_then(Value::as_object_mut) {
            card.remove("uid");
        }
        json!({"kind":"pay","account":s["kind"],"source":source,"credits":a["mode"]})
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
    } else if a["orderSub"].is_number() || a["exceptSub"].is_number() {
        let (field, effect) = if a["orderSub"].is_number() {
            ("orderSub", "order")
        } else if a["rowOperation"] == "keep-paid" {
            ("exceptSub", "keep-paid")
        } else {
            ("exceptSub", "keep")
        };
        let mut row = json!({"kind":"subroutine","ice":face(current_ice(v)?)?,"index":a[field],"effect":effect});
        if effect == "keep" {
            row["breaker"] = target()?;
        }
        row
    } else if a["subIndex"].is_number() || a["pickPurpose"] == "fireSub" && a["mode"].is_number() {
        let fire = a["pickPurpose"] == "fireSub";
        let effect = if a["rowOperation"] == "copy" {
            "copy"
        } else if fire {
            "fire"
        } else {
            "break"
        };
        let ice = if fire {
            super::super::focused_ice(v).or_else(|| current_ice(v))
        } else {
            current_ice(v)
        }?;
        json!({"kind":"subroutine","ice":face(ice)?,
            "index":a.get("subIndex").unwrap_or(&a["mode"]),
            "effect":effect})
    } else {
        match a["kind"].as_str()? {
            kind @ ("credit" | "draw" | "end-turn" | "purge" | "remove-tag" | "jack-out") => {
                json!({"kind":kind})
            }
            "continue"
                if v["phase"] == "movement" && v["window"].is_null() && v["run"].is_object() =>
            {
                let server = &v["run"]["server"];
                let ice = super::super::approaching(v).map(|(slot, c)| {
                    face(c).unwrap_or_else(|| json!({"server":server,"zone":"ice","position":slot}))
                });
                json!({"kind":"approach","server":server,"ice":ice})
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
            "select" | "choice"
                if a["card"].is_string() || a["cardPick"] == true || a["id"].is_string() =>
            {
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
                let source = focus();
                let mut choice = json!({"kind":"choice","answer":a["answer"],"purpose":a["pickPurpose"],"source":source});
                if a["mode"].is_number() {
                    choice["amount"] = a["mode"].clone();
                } else if a["server"].is_string() {
                    choice["server"] = a["server"].clone();
                } else if a["mode"]
                    .as_str()
                    .is_some_and(|s| s == "new" || crate::native::puzzles::valid_server(s))
                {
                    choice["server"] = a["mode"].clone();
                } else if !a["mode"].is_null() {
                    choice["mode"] = a["mode"].clone();
                } else if a["pickPurpose"] == "access" {
                    choice["server"] = v["run"]["server"].clone();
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

/// Some distinct decisions have exactly the same portable replay facts,
/// even after adding locations. Bind only those ties to the typed offers.
/// This board belongs to the private puzzle recorder and solver.
pub(in super::super) fn distinguish(game: &super::ManualMatch, side: super::Side, v: &mut Value) {
    let Some(rows) = v["actions"].as_array_mut() else {
        return;
    };
    let Some(menu) = super::super::menu::Menu::new(game, side) else {
        return;
    };
    assert_eq!(rows.len(), menu.seat.offers.len());
    for (i, row) in rows.iter_mut().enumerate() {
        if let Some(slot) = menu.pick_slot(i) {
            row["pickSlot"] = slot.into();
        }
        if let Some(step) = menu.record(i)
            && let Some(id) = &step.variant
        {
            // Only an originally unique choice can be resolved alone
            // in this test view. A truncated collision remains invalid.
            if menu.candidates(&step).eq([i]) {
                row["boundVariant"] = true.into();
            }
            row["variant"] = id.clone().into();
        }
    }
}

/// The CLI can suggest candidate syntax for an invalid script. It does
/// not authorize a move, and no resolution code consumes these diagnostics.
pub(in super::super::super) fn diagnostic(v: &Value, i: usize) -> Option<Value> {
    let mut m = movement(v, &v["actions"][i], true)?;
    if let Some(id) = v["actions"][i].get("variant") {
        m["variant"] = id.clone();
    }
    Some(m)
}

pub(in super::super::super) fn record(v: &Value, i: usize) -> Option<Value> {
    checked(v, i, |step| step.resolve(v))
}
fn checked(v: &Value, i: usize, resolve: impl Fn(&Step) -> Option<usize>) -> Option<Value> {
    let row = v["actions"].get(i)?;
    for distinguish in [false, true] {
        let m = if distinguish {
            diagnostic(v, i)?
        } else {
            movement(v, row, false)?
        };
        if resolve(&Step::deserialize(&m).ok()?) == Some(i) {
            return Some(m);
        }
    }
    None
}

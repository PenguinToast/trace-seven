//! Validate the shape of each path before running its moves. Legacy
//! action windows are a map, while recorded decision sequences are ordered.
//! Only publication requires a complete, reachable solution for every line.
use super::*;
use std::collections::BTreeMap;

pub(super) fn validate(def: &Value, solver: Side, publish: bool) -> Result<()> {
    let recorded = def.get("decisions").is_some();
    let alternate = lines(def).nth(1).is_some();
    let mut rules = vec![];
    let mut openings = vec![];
    let mut opening = None;
    let opponent = solver.other().name();
    let valid_turn = |turn: u64, active: &str| {
        if !publish {
            return turn <= 5;
        }
        let out_of_turn = active == opponent;
        let first = u64::from(!out_of_turn || def["active"] != opponent);
        let last = def["turns"]
            .as_u64()
            .unwrap_or(1)
            .saturating_sub(u64::from(out_of_turn));
        (first..=last).contains(&turn)
    };
    for line in lines(def) {
        if line.get("decisions").is_some() != recorded
            || line.get("defense").is_some_and(|d| d != true)
        {
            return Err(UNAVAILABLE.into());
        }
        if recorded {
            let Some(decisions) = line["decisions"].as_array() else {
                return Err(UNAVAILABLE.into());
            };
            let script = (decisions, &line["moves"]);
            if decisions.len() > 24
                || line.get("replies").is_some()
                || line.get("preferWhen").is_some()
                || (publish && rules.contains(&script))
            {
                return Err(UNAVAILABLE.into());
            }
            for decision in decisions {
                let at = &decision["at"];
                let approach = at["window"] == "approach-ice";
                if !at["turn"]
                    .as_u64()
                    .is_some_and(|turn| valid_turn(turn, at["active"].as_str().unwrap_or_default()))
                    || !matches!(at["occurrence"].as_u64(), Some(1..=400))
                    || at
                        .get("offer")
                        .is_some_and(|v| !approach || !matches!(v.as_u64(), Some(2..=400)))
                    || decision
                        .get("repeat")
                        .is_some_and(|v| v != true || !approach || !at["copy"].is_string())
                {
                    return Err(UNAVAILABLE.into());
                }
            }
            rules.push(script);
        } else {
            let replies = line
                .get("replies")
                .map(|v| v.as_array().ok_or(UNAVAILABLE))
                .transpose()?;
            let entries = replies.map_or(&[][..], Vec::as_slice);
            if entries.len() > 24
                || (publish
                    && (alternate && entries.is_empty()
                        || !alternate && line.get("preferWhen").is_some()))
            {
                return Err(UNAVAILABLE.into());
            }
            let mut windows = BTreeMap::new();
            for (i, reply) in entries.iter().enumerate() {
                let turn = reply["turn"].as_u64().ok_or(UNAVAILABLE)?;
                let clicks = reply["clicks"].as_u64().ok_or(UNAVAILABLE)?;
                let w = (turn, clicks);
                if !valid_turn(turn, opponent)
                    || !(1..=12).contains(&clicks)
                    || windows.insert(w, &reply["move"]).is_some()
                    || (publish && i == 0 && *opening.get_or_insert(w) != w)
                {
                    return Err(UNAVAILABLE.into());
                }
            }
            if publish && openings.contains(&windows) {
                return Err(UNAVAILABLE.into());
            }
            openings.push(windows);
        }
    }
    Ok(())
}

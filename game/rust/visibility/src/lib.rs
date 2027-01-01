//! View-local references for Runner access to HQ and R&D. The same
//! handle rewrite must follow controls attached after the board is built.
use serde_json::{Value, json};
use std::collections::HashMap;

#[cfg(test)]
mod access;

fn contains(card: &Value, uid: &str) -> bool {
    card["uid"] == uid
        || card["hosted"]
            .as_array()
            .is_some_and(|v| v.iter().any(|c| contains(c, uid)))
}

fn visible_location(board: &Value, uid: &str) -> bool {
    let in_pile = |cards: &Value| {
        cards
            .as_array()
            .is_some_and(|v| v.iter().any(|c| contains(c, uid)))
    };
    board["run"]["temporaryIce"]["uid"] == uid
        || contains(&board["corp"]["identity"], uid)
        || contains(&board["runner"]["identity"], uid)
        || ["discard", "other", "scored"]
            .iter()
            .any(|key| in_pile(&board["corp"][key]))
        || ["hand", "discard", "other", "scored"]
            .iter()
            .any(|key| in_pile(&board["runner"][key]))
        || in_pile(&board["rig"])
        || board["servers"].as_array().is_some_and(|sites| {
            sites
                .iter()
                .any(|s| in_pile(&s["root"]) || in_pile(&s["ice"]))
        })
}

/// A recorded board has only the focus as evidence for the active copy.
pub fn mask_central_access(
    view: &mut Value,
    runner_card: impl FnOnce(&str, &str) -> bool,
) -> CentralAliases {
    let active = hidden_focus(view, runner_card);
    mask(view, active.as_deref(), None)
}

/// A live board has an authoritative access even when another decision
/// covers it. Keep a separate private Corp focus masked as well.
pub fn mask_live_access(
    view: &mut Value,
    active: Option<&str>,
    runner_card: impl FnOnce(&str, &str) -> bool,
) -> CentralAliases {
    let focus = hidden_focus(view, runner_card);
    mask(view, active, focus)
}

fn hidden_focus(view: &Value, runner_card: impl FnOnce(&str, &str) -> bool) -> Option<String> {
    let focus = &view["focus"];
    focus["uid"]
        .as_str()
        .filter(|uid| {
            !focus["id"]
                .as_str()
                .is_some_and(|print| runner_card(uid, print))
                && !visible_location(view, uid)
        })
        .map(str::to_owned)
}

fn mask(view: &mut Value, active: Option<&str>, focus: Option<String>) -> CentralAliases {
    let mut aliases = if let Some(hand) = view
        .get_mut("corp")
        .and_then(|p| p.get_mut("hand"))
        .and_then(Value::as_array_mut)
        && hand.iter().any(|f| f["id"].is_string())
    {
        let len = hand.len();
        hand.retain(|f| f["id"].is_string());
        let aliases = trace7_aliases::assign(hand, active, face, set_uid);
        while hand.len() < len {
            hand.push(json!({"uid":format!("hidden-{}",hand.len())}));
        }
        aliases
    } else {
        trace7_aliases::assign(&mut [], active, face, set_uid)
    };
    if let Some(uid) = focus {
        aliases.entry(uid).or_insert_with(|| "access".into());
    }
    let aliases = CentralAliases(aliases);
    aliases.mask_controls(view);
    aliases
}

fn face(card: &Value) -> (&str, &str) {
    (
        card["id"].as_str().unwrap_or_default(),
        card["uid"].as_str().unwrap_or_default(),
    )
}

fn set_uid(card: &mut Value, uid: String) {
    card["uid"] = uid.into();
}

/// One Runner view's private-to-public handle mapping. Only the rewrite
/// is available to callers. It cannot be logged or serialized with a view.
#[derive(Default)]
pub struct CentralAliases(HashMap<String, String>);

impl CentralAliases {
    /// Project a handle already owned by the caller. There is no inverse
    /// lookup from a public alias to a hidden physical copy.
    pub fn project<'a>(&'a self, handle: &'a str) -> &'a str {
        self.0.get(handle).map_or(handle, String::as_str)
    }

    fn mask(&self, value: &mut Value) {
        if let Some(alias) = value.as_str().and_then(|uid| self.0.get(uid)) {
            *value = Value::String(alias.clone());
        }
    }

    fn field(&self, row: &mut Value, field: &str) {
        if let Some(value) = row.get_mut(field) {
            self.mask(value);
        }
    }

    fn handles(&self, list: &mut Value) {
        if let Some(values) = list.as_array_mut() {
            for value in values {
                self.mask(value);
            }
        }
    }

    fn action(&self, row: &mut Value) {
        for name in [
            "card",
            "target",
            "accessUid",
            "triggerSubject",
            "breakingCard",
        ] {
            self.field(row, name);
        }
        for name in ["replaces", "iceHosts", "programTargets"] {
            if let Some(list) = row.get_mut(name) {
                self.handles(list);
            }
        }
        for name in ["paidSub", "breakQuote", "gripBreak"] {
            if let Some(plan) = row.get_mut(name) {
                self.field(plan, "ice");
            }
        }
        if let Some(plan) = row.get_mut("serverInstall") {
            self.field(plan, "inwardFrom");
            if let Some(list) = plan.get_mut("required") {
                self.handles(list);
            }
        }
        if let Some(hosts) = row.get_mut("rigHosts").and_then(Value::as_array_mut) {
            for host in hosts {
                self.field(host, "uid");
            }
        }
        if let Some(tools) = row
            .get_mut("archives")
            .and_then(|a| a.get_mut("tools"))
            .and_then(Value::as_array_mut)
        {
            for tool in tools {
                self.field(tool, "uid");
            }
        }
    }

    fn menu(&self, board: &mut Value, key: &str) {
        if let Some(rows) = board.get_mut(key).and_then(Value::as_array_mut) {
            for row in rows {
                self.action(row);
            }
        }
    }

    /// A signed key, print identifier or caption is never a copy handle.
    /// Apply to current and delayed controls without changing their signatures.
    pub fn mask_controls(&self, view: &mut Value) {
        if self.0.is_empty() {
            return;
        }
        for key in ["focus", "traceBid", "psiBid"] {
            if let Some(card) = view.get_mut(key) {
                self.field(card, "uid");
            }
        }
        for key in ["actions", "nextActions", "responses"] {
            self.menu(view, key);
        }
        if let Some(next) = view.get_mut("nextAction") {
            self.action(next);
        }
        if let Some(prepare) = view.get_mut("prepare") {
            self.field(prepare, "ice");
            self.menu(prepare, "actions");
        }
        if let Some(install) = view.get_mut("programInstall") {
            self.field(install, "target");
            if let Some(programs) = install.get_mut("programs").and_then(Value::as_array_mut) {
                for program in programs {
                    self.field(program, "uid");
                    self.field(program, "host");
                }
            }
        }
        for (key, list) in [("reaction", "queued"), ("funding", "sources")] {
            if let Some(rows) = view
                .get_mut(key)
                .and_then(|v| v.get_mut(list))
                .and_then(Value::as_array_mut)
            {
                for row in rows {
                    self.field(row, "uid");
                }
            }
        }
        if let Some(order) = view.get_mut("reaction").and_then(|v| v.get_mut("order")) {
            for key in ["cards", "added", "changed"] {
                if let Some(list) = order.get_mut(key) {
                    self.handles(list);
                }
            }
        }
        if let Some(picked) = view
            .get_mut("pickProgress")
            .and_then(|v| v.get_mut("picked"))
        {
            self.handles(picked);
        }
        if let Some(groups) = view
            .get_mut("interchangeable")
            .and_then(Value::as_array_mut)
        {
            for group in groups {
                self.handles(group);
            }
        }
        for key in ["unavailable", "nextUnavailable"] {
            if let Some(reasons) = view.get_mut(key).and_then(Value::as_object_mut) {
                for (old, new) in &self.0 {
                    if let Some(rows) = reasons.remove(old) {
                        reasons.insert(new.clone(), rows);
                    }
                }
            }
        }
    }
}

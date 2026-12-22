//! Public message fragments for server-only price hints and log lines.
//! The game supplies the active player's localized prompt and menu.
use serde_json::{Value, json};

pub(super) fn msg(key: &str) -> Value {
    json!({"key":key})
}

pub(super) fn amount(key: &str, n: u64) -> Value {
    json!({"key":key,"args":{"0":n}})
}

pub(super) fn credits(n: u64) -> Value {
    amount("{0}₡", n)
}

pub(super) fn server_label(s: &str) -> String {
    match s {
        "hq" => "HQ".into(),
        "rd" => "R&D".into(),
        "archives" => "Archives".into(),
        "new" => "New remote".into(),
        _ => s
            .strip_prefix("remote")
            .map_or_else(|| s.into(), |n| format!("Server {n}")),
    }
}

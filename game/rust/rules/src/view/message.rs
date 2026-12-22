//! Render the legacy English label and the localized message in one place.
//! A print title is a card argument. It is never a translation key.
use super::*;

pub(super) struct Message {
    pub text: String,
    pub fields: Value,
}

pub(super) fn msg(key: &str) -> Message {
    Message {
        text: key.into(),
        fields: json!({"key":key}),
    }
}

pub(super) fn printed(id: PrintId) -> Message {
    let title = &card(id).title;
    Message {
        text: title.clone(),
        fields: json!({"key":"@card","args":{"0":title}}),
    }
}

pub(super) fn server(id: &str) -> Message {
    match id {
        "hq" => msg("HQ"),
        "rd" => msg("R&D"),
        "archives" => msg("Archives"),
        "new" => msg("New remote"),
        _ => {
            let number = id.strip_prefix("remote").unwrap_or(id);
            Message {
                text: format!("Server {number}"),
                fields: json!({"key":"Server {n}","args":{"n":number}}),
            }
        }
    }
}

pub(super) fn number(key: &str, n: impl Into<i64>) -> Message {
    let n = n.into();
    Message {
        text: key.replace("{0}", &n.to_string()),
        fields: json!({"key":key,"args":{"0":n}}),
    }
}

pub(super) fn nested(key: &str, arg: Message) -> Message {
    let mut wire = json!({"key":key});
    wire["args"]["0"] = arg.fields;
    Message {
        text: key.replace("{0}", &arg.text),
        fields: wire,
    }
}

impl Message {
    pub fn join(self, separator: &str, other: Self) -> Self {
        let mut wire = json!({"key":"@join","args":{"separator":separator}});
        wire["args"]["0"] = self.fields;
        wire["args"]["1"] = other.fields;
        Self {
            text: format!("{}{separator}{}", self.text, other.text),
            fields: wire,
        }
    }
    pub fn priced(self, cost: i16) -> Self {
        self.join(" · ", number("{0}₡", cost))
    }
    pub fn action(self, kind: &str) -> Value {
        let mut row = json!({"kind":kind});
        row["label"] = self.text.into();
        row["labelMessage"] = self.fields;
        row
    }
    pub fn prompt(self, v: &mut Value) {
        v["prompt"] = self.text.into();
        v["promptMessage"] = self.fields;
    }
}

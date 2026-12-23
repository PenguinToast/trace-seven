//! Render the legacy English label and the localized message in one place.
//! A print title is a card argument. It is never a translation key.
use super::*;

pub(super) fn draw_warning(g: &Game, n: u8) -> Option<Message> {
    (g.corp.deck.len() < usize::from(n)).then(|| {
        Message::from_text(
            trace7_cards::ability::Text::Numbers(
                "{0} left in R&D · drawing {1} risks defeat",
                g.corp.deck.len() as i32,
                i32::from(n),
            ),
            None,
        )
    })
}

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
    let mut message = title(&card(id).title);
    if id.requires_card_id() {
        message.fields["args"]["id"] = id.name().into();
    }
    message
}

pub(super) fn alias(id: PrintId) -> Message {
    definition(id)
        .and_then(|d| d.prompt_alias)
        .map_or_else(|| printed(id), title)
}

pub(super) fn title(title: &str) -> Message {
    Message {
        text: title.into(),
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
    pub fn from_text(text: trace7_cards::ability::Text, source: Option<PrintId>) -> Self {
        use trace7_cards::ability::Text;
        match text {
            Text::Credits(key, n) => {
                let unit = if n == 1 { "credit" } else { "credits" };
                Message {
                    text: key.replace("{credits}", &format!("{n} {unit}")),
                    fields: json!({"key":key,"args":{"credits":{"key":format!("{{n}} {unit}"),"args":{"n":n}}}}),
                }
            }
            Text::Opaque(key, arg) => Message {
                text: key.replace("{0}", arg),
                fields: json!({"key":key,"args":{"0":arg}}),
            },
            Text::Key(key) => msg(key),
            Text::Plus(first, second) => super::abilities::plus(
                Self::from_text(*first, source),
                Self::from_text(*second, source),
            ),
            Text::Series(parts) => {
                Self::series(parts.iter().map(|part| Self::from_text(*part, source)))
                    .unwrap_or_else(|| msg(""))
            }
            Text::Join(first, second) => {
                Self::from_text(*first, source).join(" · ", Self::from_text(*second, source))
            }
            Text::Separated(separator, first, second) => {
                Self::from_text(*first, source).join(separator, Self::from_text(*second, source))
            }
            Text::Spaced(first, second) => {
                Self::from_text(*first, source).join(" ", Self::from_text(*second, source))
            }
            Text::Wrapped(key, arg) if key.contains("{credits}") => {
                let credits = Self::from_text(*arg, source);
                Message {
                    text: key.replace("{credits}", &credits.text),
                    fields: json!({"key":key,"args":{"credits":credits.fields}}),
                }
            }
            Text::Wrapped(key, arg) => nested(key, Self::from_text(*arg, source)),
            Text::Nested(key, inner, arg) => {
                nested(key, arg.map_or_else(|| msg(inner), |n| number(inner, n)))
            }
            Text::Number(key, n) => number(key, n),
            Text::Count(key, n) => Message {
                text: key.replace("{n}", &n.to_string()),
                fields: json!({"key":key,"args":{"n":n}}),
            },
            Text::WithNumber(key, a, n) => {
                let a = Self::from_text(*a, source);
                Message {
                    text: key.replace("{0}", &a.text).replace("{1}", &n.to_string()),
                    fields: json!({"key":key,"args":{"0":a.fields,"1":n}}),
                }
            }
            Text::Numbers(key, a, b) => Message {
                text: key
                    .replace("{0}", &a.to_string())
                    .replace("{1}", &b.to_string()),
                fields: json!({"key":key,"args":{"0":a,"1":b}}),
            },
            Text::Alias(key) => nested(key, source.map_or_else(|| msg("this card"), alias)),
            Text::Card(key, id) => nested(key, printed(id)),
            Text::Source(key) => nested(key, source.map_or_else(|| msg("this card"), printed)),
            Text::Signed(key, n) => {
                let signed = format!("{n:+}");
                Message {
                    text: key.replace("{0}", &signed),
                    fields: json!({"key":key,"args":{"0":signed}}),
                }
            }
        }
    }
    pub fn from_parts(
        parts: impl IntoIterator<Item = trace7_cards::ability::Text>,
        source: PrintId,
    ) -> Option<Self> {
        Self::series(parts.into_iter().map(|p| Self::from_text(p, Some(source))))
    }

    pub fn series(parts: impl Iterator<Item = Self>) -> Option<Self> {
        Self::series_with(" · ", parts)
    }
    pub fn ice_types(mask: u8) -> Self {
        Self::series_with(" + ", trace7_cards::ice::declared_types(mask).map(msg))
            .unwrap_or_else(|| msg("Choose ice subtypes"))
    }
    fn series_with(separator: &str, mut parts: impl Iterator<Item = Self>) -> Option<Self> {
        let first = parts.next()?;
        let Some(second) = parts.next() else {
            return Some(first);
        };
        let mut joined = first.join(separator, second);
        for (i, part) in parts.enumerate() {
            joined.text.push_str(separator);
            joined.text.push_str(&part.text);
            joined.fields["args"][(i + 2).to_string()] = part.fields;
        }
        Some(joined)
    }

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

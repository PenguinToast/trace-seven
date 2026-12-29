//! Compose message keys and typed arguments. The client renders every locale.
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

#[derive(Clone)]
pub(super) struct Message {
    pub fields: Value,
}

pub(super) fn msg(key: &str) -> Message {
    Message {
        fields: json!({"key":key}),
    }
}

/// Shared localization key for a type prompt and the declared prediction.
pub fn kind_label(kind: trace7_catalog::Kind) -> &'static str {
    use trace7_catalog::Kind;
    match kind {
        Kind::Asset => "Asset",
        Kind::Ice => "Ice",
        Kind::Operation => "Operation",
        Kind::Upgrade => "Upgrade",
        Kind::Agenda => "Agenda",
        Kind::Event => "Event",
        Kind::Program => "Program",
        Kind::Hardware => "Hardware",
        Kind::Resource => "Resource",
        Kind::Identity => "Identity",
    }
}

/// Public card argument shared by board labels and journal messages.
pub fn printed_title(id: PrintId) -> Value {
    printed(id).fields
}

/// Localize the card's instruction with values from the original offer.
pub fn printed_instruction(text: trace7_cards::ability::Text, source: PrintId) -> Value {
    Message::from_text(text, Some(source)).fields
}

/// An identity can have an active face distinct from its registration.
pub fn identity_title(id: PrintId, face: u8) -> Value {
    let title = usize::from(face)
        .checked_sub(1)
        .and_then(|i| id.card().faces.get(i))
        .map_or(&id.card().title, |f| &f.title);
    self::title(title).fields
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
        fields: json!({"key":"@card","args":{"0":title}}),
    }
}

// A server's short name has no paired caption in the board schema.
pub fn server_label(id: &str) -> String {
    match id {
        "hq" => "HQ".into(),
        "rd" => "R&D".into(),
        "archives" => "Archives".into(),
        "new" => "New remote".into(),
        _ => id
            .strip_prefix("remote")
            .map_or_else(|| id.into(), |n| format!("Server {n}")),
    }
}

pub fn server_message(id: &str) -> Value {
    server(id).fields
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
                fields: json!({"key":"Server {n}","args":{"n":number}}),
            }
        }
    }
}

pub(super) fn credit_count(n: impl Into<i64>) -> Message {
    let n = n.into();
    let key = if n == 1 { "{n} credit" } else { "{n} credits" };
    Message {
        fields: json!({"key":key,"args":{"n":n}}),
    }
}

pub(super) fn number(key: &str, n: impl Into<i64>) -> Message {
    let n = n.into();
    Message {
        fields: json!({"key":key,"args":{"0":n}}),
    }
}

pub(super) fn nested(key: &str, arg: Message) -> Message {
    let mut wire = json!({"key":key});
    wire["args"]["0"] = arg.fields;
    Message { fields: wire }
}

impl Message {
    pub fn from_text(text: trace7_cards::ability::Text, source: Option<PrintId>) -> Self {
        use trace7_cards::ability::Text;
        match text {
            Text::Credits(key, n) => {
                let unit = if n == 1 { "credit" } else { "credits" };
                Message {
                    fields: json!({"key":key,"args":{"credits":{"key":format!("{{n}} {unit}"),"args":{"n":n}}}}),
                }
            }
            Text::Opaque(key, arg) if key.contains("{n}") => Message {
                fields: json!({"key":key,"args":{"n":arg}}),
            },
            Text::Opaque(key, arg) => Message {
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
                    fields: json!({"key":key,"args":{"credits":credits.fields}}),
                }
            }
            Text::Wrapped(key, arg) => nested(key, Self::from_text(*arg, source)),
            Text::Nested(key, inner, arg) => {
                nested(key, arg.map_or_else(|| msg(inner), |n| number(inner, n)))
            }
            Text::GainAndDraw { credits, cards } => {
                number("Gain {0} credits", credits).join(" · ", number("Draw {0} cards", cards))
            }
            Text::Number(key, n) => number(key, n),
            Text::Count(key, n) => Message {
                fields: json!({"key":key,"args":{"n":n}}),
            },
            Text::WithNumber(key, a, n) => {
                let a = Self::from_text(*a, source);
                Message {
                    fields: json!({"key":key,"args":{"0":a.fields,"1":n}}),
                }
            }
            Text::NumberAndSource(key, n) => {
                let name = source.map_or_else(|| msg("this card"), printed);
                Message {
                    fields: json!({"key":key,"args":{"0":n,"1":name.fields}}),
                }
            }
            Text::Numbers(key, a, b) => Message {
                fields: json!({"key":key,"args":{"0":a,"1":b}}),
            },
            Text::Alias(key) => nested(key, source.map_or_else(|| msg("this card"), alias)),
            Text::Card(key, id) => nested(key, printed(id)),
            Text::Source(key) => nested(key, source.map_or_else(|| msg("this card"), printed)),
            Text::Signed(key, n) => {
                let signed = format!("{n:+}");
                Message {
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
    pub(super) fn series_with(
        separator: &str,
        mut parts: impl Iterator<Item = Self>,
    ) -> Option<Self> {
        let first = parts.next()?;
        let Some(second) = parts.next() else {
            return Some(first);
        };
        let mut joined = first.join(separator, second);
        for (i, part) in parts.enumerate() {
            joined.fields["args"][(i + 2).to_string()] = part.fields;
        }
        Some(joined)
    }

    pub fn join(self, separator: &str, other: Self) -> Self {
        let mut wire = json!({"key":"@join","args":{"separator":separator}});
        wire["args"]["0"] = self.fields;
        wire["args"]["1"] = other.fields;
        Self { fields: wire }
    }
    pub fn priced(self, cost: i16) -> Self {
        self.join(" · ", number("{0}₡", cost))
    }
    pub fn action(self, kind: &str) -> Value {
        let mut row = json!({"kind":kind});
        row["labelMessage"] = self.fields;
        row
    }
    pub(super) fn prompt(self, v: &mut DecisionView) {
        v.prompt = Some(self);
    }
}

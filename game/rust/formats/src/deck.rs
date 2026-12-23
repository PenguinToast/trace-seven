//! A deck crosses the admission boundary as one JSON object. Borrow ordinary
//! strings and compare decoded names so escaped keys cannot hide duplicates.
use serde::{
    Deserialize,
    de::{Deserializer, Error, MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{borrow::Cow, collections::HashMap, fmt};

pub type Quantities<'a> = HashMap<Cow<'a, str>, u8>;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deck<'a> {
    #[serde(borrow)]
    pub name: Cow<'a, str>,
    #[serde(borrow)]
    pub format: Cow<'a, str>,
    #[serde(borrow)]
    pub side: Cow<'a, str>,
    #[serde(borrow)]
    pub identity: Cow<'a, str>,
    #[serde(borrow, deserialize_with = "quantities")]
    pub cards: Quantities<'a>,
    #[serde(borrow, default)]
    pub plan: Cow<'a, str>,
}

/// A single legal submitted deck. The wire adapter chooses the decoder.
/// The map visitor rejects positional arrays even when their fields match.
pub struct Registration<'a>(Deck<'a>);

impl<'a> Registration<'a> {
    pub fn into_deck(self) -> Deck<'a> {
        self.0
    }
}

impl<'de> Deserialize<'de> for Registration<'de> {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Submission;
        impl<'de> Visitor<'de> for Submission {
            type Value = Registration<'de>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a legal deck object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                let deck = Deck::deserialize(MapAccessDeserializer::new(map))?;
                if deck.named() && crate::CATALOG.accepts(&deck) {
                    Ok(Registration(deck))
                } else {
                    Err(M::Error::custom("illegal deck"))
                }
            }
        }
        input.deserialize_map(Submission)
    }
}

impl Deck<'_> {
    pub fn named(&self) -> bool {
        // JavaScript counts UTF-16 code units. Its trim includes the BOM
        // and excludes NEXT LINE, unlike Rust's Unicode whitespace set.
        self.name.encode_utf16().take(121).count() <= 120
            && self
                .name
                .chars()
                .any(|c| c == '\u{85}' || (c != '\u{feff}' && !c.is_whitespace()))
    }
}

#[derive(serde::Deserialize)]
#[serde(transparent)]
struct Design<'a>(#[serde(borrow)] Cow<'a, str>);

fn quantities<'de, D: Deserializer<'de>>(input: D) -> Result<Quantities<'de>, D::Error> {
    struct Counts;
    impl<'de> Visitor<'de> for Counts {
        type Value = Quantities<'de>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a dictionary of card quantities")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut cards = HashMap::new();
            while let Some(Design(id)) = map.next_key()? {
                // 2, 2.0 and 2e0 all denote the same quantity in JSON.parse.
                let n: f64 = map.next_value()?;
                if !(1.0..=u8::MAX as f64).contains(&n) || n.fract() != 0. {
                    return Err(M::Error::custom("invalid count"));
                }
                if cards.insert(id, n as u8).is_some() {
                    return Err(M::Error::custom("duplicate design"));
                }
            }
            Ok(cards)
        }
    }
    input.deserialize_map(Counts)
}

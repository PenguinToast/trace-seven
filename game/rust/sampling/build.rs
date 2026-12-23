//! The curated presets and Swiss registrations are data, not source code.
//! Preserve declaration order down to individual card slots. Both tie
//! breaking and deal generation depend on these orders.
#[path = "src/decks/data.rs"]
mod data;
use data::{Library, Template};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use std::{env, fmt, fs, marker::PhantomData, path::PathBuf};

struct Entries<T>(Vec<(String, T)>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Entries<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Ordered<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Ordered<T> {
            type Value = Entries<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a named collection")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut out = Vec::with_capacity(map.size_hint().unwrap_or_default());
                while let Some(entry) = map.next_entry()? {
                    out.push(entry);
                }
                Ok(Entries(out))
            }
        }
        d.deserialize_map(Ordered(PhantomData))
    }
}

#[derive(Deserialize)]
struct List {
    name: String,
    identity: String,
    #[serde(default)]
    format: String,
    cards: Entries<u8>,
    nrdb: Option<String>,
}

#[derive(Deserialize)]
struct Historical {
    corp: List,
    runner: List,
}

fn load<T: serde::de::DeserializeOwned>(path: &str) -> T {
    println!("cargo:rerun-if-changed={path}");
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap_or_else(|e| panic!("{path}: {e}"))
}

impl List {
    fn named(self, key: String) -> Template {
        Template {
            key,
            name: self.name,
            identity: self.identity,
            format: self.format,
            cards: self.cards.0,
        }
    }
}

#[derive(Deserialize)]
struct Weights {
    hidden: Vec<Vec<f64>>,
    out: Vec<f64>,
    bias: f64,
}

#[derive(Deserialize)]
struct Expert {
    version: u8,
    corp: Weights,
    runner: Weights,
    hq: Weights,
    remote: Weights,
}

fn expert() {
    use std::fmt::Write;
    let data: Expert = load("../../data/expert.json");
    assert_eq!(data.version, 1);
    let mut src = String::new();
    for (name, model, input, width) in [
        ("CORP", data.corp, 78, 24),
        ("RUNNER", data.runner, 78, 24),
        ("HQ", data.hq, 23, 12),
        ("REMOTE", data.remote, 45, 12),
    ] {
        // Array type checking rejects truncated exports and drift in the
        // trained layout before any rollout worker can start.
        writeln!(
            &mut src,
            "static {name}: Model<{input},{width}> = Model {{hidden:{:?},out:{:?},bias:{:?}}};",
            model.hidden, model.out, model.bias
        )
        .unwrap();
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("expert.rs"),
        src,
    )
    .unwrap();
}

fn main() {
    expert();
    let mut out = Library::default();
    for source in [
        "decks",
        "sparringCorp",
        "sparringRunner",
        "advancedSparring",
        "challengers",
        "archetypes",
        "worlds",
        "originalDecks",
        "historicalStandard",
        "eternalSparring",
        "rebootPreconstructed",
    ] {
        let path = format!("../../data/{source}.json");
        if source == "historicalStandard" {
            for (format, pair) in load::<Entries<Historical>>(&path).0 {
                for mut list in [pair.corp, pair.runner] {
                    let key = format!("nrdb{}", list.nrdb.take().expect("published list"));
                    list.format.clone_from(&format);
                    out.presets.push(list.named(key));
                }
            }
        } else {
            for (key, list) in load::<Entries<List>>(&path).0 {
                out.presets.push(list.named(key));
            }
        }
    }
    for (key, list) in load::<Entries<List>>("../../bench/worlds2026/swiss.json").0 {
        out.swiss.push(list.named(key));
    }
    let bytes = postcard::to_extend(&out, Vec::new()).unwrap();
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("lists.bin"),
        bytes,
    )
    .unwrap();
}

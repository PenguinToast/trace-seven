//! The deck lists are shared with the web client. Emit typed, exhaustive
//! lookups so the engine never parses JSON or uses a string to select a kit.
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Runner {
    name: String,
    identity: String,
    engine: String,
    breakers: [String; 3],
    personal: Vec<String>,
}

#[derive(Deserialize)]
struct Plan {
    prep: String,
    finale: String,
    cards: BTreeMap<String, u8>,
}

fn emit<T: DeserializeOwned>(file: &str, key: &str, value: &str, entry: impl Fn(T) -> String) {
    println!("cargo:rerun-if-changed={file}");
    let input = fs::read(file).expect("missing Heist deck data");
    let rows: BTreeMap<String, T> =
        serde_json::from_slice(&input).expect("invalid Heist deck data");
    let mut code = format!(
        "impl {key} {{ fn {}(self) -> &'static {value} {{ match self {{\n",
        value.to_ascii_lowercase()
    );
    for (mut name, row) in rows {
        assert!(!name.is_empty() && name.bytes().all(|c| c.is_ascii_lowercase()));
        name[..1].make_ascii_uppercase();
        // A single lazily linked set of PrintIds per variant, independent of
        // catalog indices and of the ordering of the source file.
        writeln!(
            code,
            "Self::{name} => {{ static DATA: LazyLock<{value}> = LazyLock::new(|| {}); &DATA }},",
            entry(row)
        )
        .unwrap();
    }
    code.push_str("} } }\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let output = out
        .join(Path::new(file).file_name().unwrap())
        .with_extension("rs");
    fs::write(output, code).unwrap();
}

fn main() {
    emit("../../heist/runners.json", "Runner", "Kit", |r: Runner| {
        assert!(
            !r.personal.is_empty(),
            "every Heist kit needs a personal card"
        );
        format!(
            "Kit {{ name: {:?}, identity: print({:?}), engine: print({:?}), breakers: {:?}.map(print), personal: {:?}.map(print).into() }}",
            r.name, r.identity, r.engine, r.breakers, r.personal
        )
    });
    emit("../../heist/corpLists.json", "Plan", "List", |p: Plan| {
        let cards: Vec<_> = p.cards.into_iter().collect();
        format!("List::new({:?}, {:?}, &{cards:?})", p.prep, p.finale)
    });
}

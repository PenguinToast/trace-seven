//! Share the TypeScript pilot's published weights without a JSON parser,
//! allocator, or dynamic dimensions in the per-decision calculation.
use serde::Deserialize;
use std::{env, fs, path::PathBuf};

#[derive(Deserialize)]
struct Model {
    format: u8,
    bias: f64,
    hidden: Vec<Vec<f64>>,
    out: Vec<f64>,
}

fn input(path: &str) -> Model {
    println!("cargo:rerun-if-changed={path}");
    let bytes = fs::read(path).unwrap_or_else(|err| panic!("{path}: {err}"));
    serde_json::from_slice(&bytes).unwrap_or_else(|err| panic!("{path}: {err}"))
}

fn main() {
    let models = [
        ("CLOSED", input("../../data/belief.json"), 1, 19),
        ("LISTED", input("../../data/openBelief.json"), 2, 25),
    ];
    let mut code = String::new();
    for (name, model, version, width) in models {
        assert_eq!(model.format, version, "unknown {name} feature order");
        code.push_str(&format!(
            "static {name}: Model<{width}> = Model {{ bias: {:?}, hidden: {:?}, out: {:?} }};\n",
            model.bias, model.hidden, model.out
        ));
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("belief.rs"), code).unwrap();
}

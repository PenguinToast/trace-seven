//! A declaration belongs inside the test that exercises the ruling. The
//! publisher only consumes the files after all three test binaries succeed.
use std::fs::File;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

macro_rules! ruling {
    ([$($row:literal),+], $label:literal $(,)?) => {
        $crate::rulings::record(&[$($row),+], $label, file!(), line!());
    };
}

pub(crate) fn record(rows: &[u32], label: &str, file: &str, line: u32) {
    static OUTPUT: OnceLock<Mutex<Option<File>>> = OnceLock::new();
    let output = OUTPUT.get_or_init(|| {
        Mutex::new(std::env::var_os("TRACE7_RULINGS_DIR").map(|dir| {
            let name = concat!(env!("CARGO_PKG_NAME"), ".jsonl");
            File::create_new(std::path::Path::new(&dir).join(name)).expect("fresh ruling report")
        }))
    });
    if let Some(report) = output.lock().unwrap().as_mut() {
        let path = file.replace('\\', "/");
        let entry = serde_json::json!({
            "rows": rows, "label": label, "file": format!("rust/{path}"), "line": line,
        });
        writeln!(report, "{entry}").expect("write ruling report");
    }
}

//! Emit the stable outcome ID from the test that exercises it. An outcome
//! split across tests needs each named part. The reviewed catalog supplies
//! the source rows and label after all the test binaries pass.
use std::fs::File;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

macro_rules! ruling {
    ($outcome:ident $(.$part:ident)?) => {
        $crate::rulings::record(
            concat!(stringify!($outcome) $(, ".", stringify!($part))?),
            file!(),
            line!(),
        );
    };
}

pub(crate) fn record(id: &str, file: &str, line: u32) {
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
            "id": id, "file": format!("rust/{path}"), "line": line,
        });
        writeln!(report, "{entry}").expect("write ruling report");
    }
}

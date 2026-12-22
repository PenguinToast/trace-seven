use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    for path in [
        "../asset-config.ts",
        "../../openingShell.ts",
        "../../routes.ts",
        "../../ui/i18n/messages.ts",
        "../../heist/overdrive.ts",
        "../../heist/physical.ts",
        "../../heist/systems.ts",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let output = Command::new("node")
        .args(["--experimental-strip-types", "../asset-config.ts"])
        .output()
        .expect("Node is required to read the browser's asset allowlist");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("browser.json"), output.stdout).unwrap();
}

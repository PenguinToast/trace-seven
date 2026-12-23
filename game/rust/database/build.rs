//! Embed the SQL shared with the existing PostgreSQL initializer. Its
//! checksums cover every byte, including whitespace between statements.
//! Accept only the existing static literals and named concatenations.
use std::{collections::HashMap, env, fmt::Write, fs, path::PathBuf};

fn source(file: &str) -> String {
    let path = format!("../../server/{file}.ts");
    println!("cargo:rerun-if-changed={path}");
    fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

fn literal(text: &str) -> &str {
    let sql = text.split('`').nth(1).unwrap();
    assert!(
        !sql.contains("\\") && !sql.contains("${"),
        "expected static SQL"
    );
    sql
}

fn main() {
    let mut ddl = HashMap::<String, String>::new();
    let mut out = String::new();
    for file in ["schema", "authClusterSchema"] {
        let input = source(file);
        for declaration in input.split("export const ").skip(1) {
            let (name, rhs) = declaration.split_once(" = ").unwrap();
            if name == "gameSchema" {
                continue;
            }
            let mut sql = String::new();
            for part in rhs.lines().next().unwrap().split(" + ") {
                if part.starts_with('`') {
                    sql.push_str(literal(rhs));
                } else {
                    sql.push_str(&ddl[part]);
                }
            }
            writeln!(out, "pub const {name}: &str = {sql:?};").unwrap();
            ddl.insert(name.to_owned(), sql);
        }
    }

    println!("cargo:rerun-if-changed=native.sql");
    let native = fs::read_to_string("native.sql")
        .unwrap()
        .replace("\r\n", "\n");
    writeln!(out, "pub const NATIVE: &str = {native:?};").unwrap();

    let init = source("initialize");
    let migrations = init
        .split_once("const migrations: Migration[] = [")
        .unwrap()
        .1
        .split_once("\n]")
        .unwrap()
        .0;
    out.push_str("pub const MIGRATIONS: &[(&[&str], i32)] = &[\n");
    let mut online = Vec::new();
    for step in migrations.split("{ sql: ").skip(1) {
        let (parts, clause) = step.split_once(',').unwrap();
        let minimum: i32 = clause
            .split_once("minimumRuntime: ")
            .unwrap()
            .1
            .split([',', ' '])
            .next()
            .unwrap()
            .parse()
            .unwrap();
        online.push(clause.contains("online: true"));
        // Seeds are implemented in Rust, not evaluated from source at runtime.
        // Fail the build if a new hook appears without a corresponding port.
        let version = online.len();
        assert_eq!(clause.contains("seed:"), matches!(version, 12 | 23 | 24));
        let names = parts.replace(" + ", ", ");
        writeln!(out, "(&[{names}], {minimum}),").unwrap();
    }
    assert_eq!(
        migrations.matches("minimumRuntime:").count(),
        migrations.matches("{ sql: ").count()
    );
    out.push_str("(&[NATIVE], 1),\n];\n");

    // The first Rust owner migration follows the frozen original ledger.
    assert_eq!(
        online.len(),
        25,
        "review new migration numbers before shipping"
    );
    online.push(true);
    writeln!(out, "pub const ONLINE: &[bool] = &{online:?};").unwrap();

    // Keep every inherited role / PUBLIC check from the owner initializer.
    // Only the runtime itself is allowed to be the session login.
    let input = source("runtimeRole");
    let role = literal(&input);
    let owner_check = "rolname IN (current_user, session_user)";
    assert_eq!(role.matches(owner_check).count(), 1);
    let role = role.replace(owner_check, &format!("($2::boolean AND {owner_check})"));
    writeln!(out, "pub const CHECK_ROLE: &str = {role:?};").unwrap();

    let grants = literal(init.split_once("async function runtimeGrants(").unwrap().1);
    writeln!(out, "pub const GRANTS: &str = {grants:?};").unwrap();
    for list in ["tables", "permissions"] {
        let begin = format!("const {list} = ");
        let values = init
            .split_once(&begin)
            .unwrap()
            .1
            .lines()
            .next()
            .unwrap()
            .replace('\'', "\"");
        writeln!(out, "pub const {list}: &[&str] = &{values};").unwrap();
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("schema.rs"),
        out,
    )
    .unwrap();
}

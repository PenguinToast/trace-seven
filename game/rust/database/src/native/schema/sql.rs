//! Empty stores use the current schema directly. The immutable ledger is
//! retained for verification of existing databases and rollback readers.
macro_rules! ddl {
    ($file:literal) => {
        include_str!(concat!("../../../sql/", $file, ".sql"))
    };
}

pub const BASELINE: &str = ddl!("baseline");
pub const NATIVE_SUMMARY: &str = ddl!("native_summary");
pub const LEDGER: &str = include_str!("../../../sql/ledger.tsv");
pub const VERIFY_STORAGE: &str = ddl!("retired_store");
pub const CHECK_ROLE: &str = ddl!("check_role");
pub const GRANTS: &str = ddl!("grants");

// All other tables have narrower, separately verified privileges.
pub const TABLES: &[&str] = &[
    "puzzle_drafts",
    "receipts",
    "accounts",
    "sessions",
    "account_attempts",
    "email_verifications",
    "join_push_devices",
    "join_push_deliveries",
    "native_matches",
    "native_steps",
    "native_rooms",
];
pub const PERMISSIONS: &[&str] = &["SELECT", "INSERT", "UPDATE", "DELETE"];

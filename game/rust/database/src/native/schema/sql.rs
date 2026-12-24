//! PostgreSQL fragments shared by standalone bootstrap and the owner ledger.
//! Whitespace, order and fragment boundaries are significant. Never modify a
//! published migration. Append a new one and its digest to sql/ledger.tsv.

macro_rules! ddl {
    ($file:literal) => {
        include_str!(concat!("../../../sql/", $file, ".sql"))
    };
}

pub const GAME: &str = ddl!("game");
pub const ACCOUNT: &str = ddl!("account");
pub const AUTH_CLUSTER: &str = ddl!("auth_cluster");
pub const LEGACY_BUNDLE: &str = ddl!("legacy_bundle");
pub const RELEASE: &str = ddl!("release");
pub const EMAIL: &str = ddl!("email");
pub const BUG_REPORT: &str = ddl!("bug_report");
pub const RELEASE_HISTORY: &str = ddl!("release_history");
pub const STORAGE_UPGRADE: &str = ddl!("storage_upgrade");
pub const ATTEMPT: &str = ddl!("attempt");
pub const LOBBY_CHAT: &str = ddl!("lobby_chat");
pub const REPLAY_SHARING: &str = ddl!("replay_sharing");
pub const REPORT_PATH: &str = ddl!("report_path");
pub const ADMIN: &str = ddl!("admin");
pub const RELEASE_CHANGES: &str = ddl!("release_changes");
pub const PUZZLE_CATALOG: &str = ddl!("puzzle_catalog");
pub const BUG_REPORT_MAIL: &str = ddl!("bug_report_mail");
pub const PUZZLE_AUTHOR: &str = ddl!("puzzle_author");
pub const TIMING_DEFAULTS: &str = ddl!("timing_defaults");
pub const SESSION_SIGN_IN: &str = ddl!("session_sign_in");
pub const PUZZLE_SOCIAL: &str = ddl!("puzzle_social");
pub const PUZZLE_STATS: &str = ddl!("puzzle_stats");
pub const PLAYER_CARD: &str = ddl!("player_card");
pub const ROOM_DEFAULTS: &str = ddl!("room_defaults");
pub const JOIN_PUSH: &str = ddl!("join_push");
pub const START_GUARD: &str = ddl!("start_guard");
pub const PLAYER_REWARDS: &str = ddl!("player_rewards");
pub const CHOICE_SIGNING: &str = ddl!("choice_signing");
pub const MATCH_SUMMARY: &str = concat!(
    ddl!("match_summary_functions"),
    ddl!("install_match_summary")
);
pub const NATIVE: &str = include_str!("../../../native.sql");
pub const NATIVE_BOOTSTRAP: &str = ddl!("native_bootstrap");
pub const NATIVE_ARCHIVES: &str = ddl!("native_archives");
pub const RETIRE_RECORDINGS: &str = ddl!("retire_recordings");
pub const RETIRED_STORE: &str = ddl!("retired_store");
pub const STANDALONE_SIGNING: &str = concat!(ddl!("choice_signing"), ddl!("standalone_signing"));
pub const MATCH_SUMMARY_FUNCTIONS: &str = ddl!("match_summary_functions");
pub const INSTALL_MATCH_SUMMARY: &str = ddl!("install_match_summary");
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

#[derive(Clone, Copy, Debug)]
pub enum Seed {
    Puzzles,
    Rewards,
    SigningKey,
}

pub struct Migration {
    pub parts: &'static [&'static str],
    pub minimum: i32,
    pub online: bool,
    pub seed: Option<Seed>,
}

impl Migration {
    const fn seed(self, seed: Seed) -> Self {
        Self {
            seed: Some(seed),
            ..self
        }
    }
}

const fn online(minimum: i32, parts: &'static [&'static str]) -> Migration {
    Migration {
        parts,
        minimum,
        online: true,
        seed: None,
    }
}

const fn offline(minimum: i32, parts: &'static [&'static str]) -> Migration {
    Migration {
        online: false,
        ..online(minimum, parts)
    }
}

// Index + 1 is the version stored in netrunner_migrations. SQL parts are
// executed separately and hashed as one byte stream without delimiters.
pub const MIGRATIONS: &[Migration] = &[
    offline(1, &[GAME, ACCOUNT]),
    online(1, &[AUTH_CLUSTER, LEGACY_BUNDLE]),
    online(1, &[RELEASE]),
    online(1, &[EMAIL]),
    online(1, &[BUG_REPORT]),
    online(1, &[RELEASE_HISTORY]),
    online(1, &[STORAGE_UPGRADE, ATTEMPT]),
    online(1, &[LOBBY_CHAT]),
    online(1, &[REPLAY_SHARING]),
    online(1, &[REPORT_PATH, ADMIN]),
    online(1, &[RELEASE_CHANGES]),
    online(1, &[PUZZLE_CATALOG]).seed(Seed::Puzzles),
    online(1, &[BUG_REPORT_MAIL]),
    online(1, &[PUZZLE_AUTHOR]),
    online(1, &[TIMING_DEFAULTS]),
    online(1, &[SESSION_SIGN_IN]),
    online(1, &[PUZZLE_SOCIAL]),
    online(1, &[PUZZLE_STATS]),
    online(1, &[PLAYER_CARD]),
    online(1, &[ROOM_DEFAULTS]),
    online(1, &[JOIN_PUSH]),
    online(1, &[START_GUARD]),
    online(1, &[PLAYER_REWARDS]).seed(Seed::Rewards),
    online(1, &[CHOICE_SIGNING]).seed(Seed::SigningKey),
    online(1, &[MATCH_SUMMARY]),
    online(1, &[NATIVE]),
    // Lazy import makes native state authoritative. Drain existing writers
    // once, then the runtime floor excludes legacy replicas on every restart.
    offline(27, &[NATIVE_BOOTSTRAP]),
    online(27, &[NATIVE_ARCHIVES]),
    // All serving processes must understand archived recordings before
    // the old writer tables can be retired.
    offline(29, &[RETIRE_RECORDINGS]),
];

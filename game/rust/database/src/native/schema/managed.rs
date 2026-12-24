//! Owner migrations and serving-role validation share a single ledger and policy.
//! All inputs except the login names are embedded in the executable at build time.
use super::{Client, GenericClient, Message, NativeStore, Setup, Transaction, sql};
use sha2::{Digest, Sha256};

const SIGNING: usize = 24;
const SUMMARIES: usize = 25;
const NATIVE_TABLES: usize = 26;
// Tables alone cannot authorize native writes. The owner must have fenced
// older writers under the exclusive schema lease and raised the runtime floor.
const NATIVE_WRITERS: usize = 27;
// Older native writers can continue serving while the owner adds archives.
const NATIVE_ARCHIVES: usize = 28;
const RETIRED: usize = 29;

// Standalone installs have already normalized release history. Verify the
// complete ledger before adoption. Running migration 6 twice would erase
// intentionally repeated highlights.
const RELEASE_COLUMNS: &str = "
    ('game_releases','number','bigint',1), ('game_releases','commit_sha','text',0),
    ('game_releases','notes','jsonb',0),
    ('game_releases','first_live','timestamp with time zone',0),
    ('game_release_changes','change_id','text',1), ('game_release_changes','number','bigint',0)";

fn checksum(parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
    }
    format!("{:x}", hash.finalize())
}

#[derive(Default)]
struct History {
    count: usize,
    minimum: i32,
}

impl History {
    fn accept(&mut self, version: i32, minimum: i32, digest: &str) -> Setup<()> {
        if version != self.count as i32 + 1 || minimum < self.minimum.max(1) || minimum > version {
            return Err(Message("Invalid Netrunner schema migration history."));
        }
        if let Some(migration) = sql::MIGRATIONS.get(self.count)
            && (migration.minimum != minimum || checksum(migration.parts) != digest)
        {
            return Err(Message(
                "Installed Netrunner migration differs from this release.",
            ));
        }
        if minimum as usize > sql::MIGRATIONS.len() {
            return Err(Message(
                "The installed Netrunner schema requires a newer game release.",
            ));
        }
        self.minimum = minimum;
        self.count += 1;
        Ok(())
    }

    fn validate_next(&self, minimum: i32, online: bool) -> Setup<()> {
        if minimum < self.minimum.max(1) || minimum as usize > self.count + 1 {
            return Err(Message("Invalid minimum compatible game runtime."));
        }
        if online && minimum > self.minimum {
            return Err(Message(
                "Online migrations must retain compatibility with a live writer.",
            ));
        }
        Ok(())
    }
}

async fn history(db: &impl GenericClient) -> Setup<History> {
    let mut history = History::default();
    if super::exists(db, "netrunner_migrations").await? {
        for row in db.query(
            "SELECT version,minimum_runtime,checksum FROM netrunner_migrations ORDER BY version",
            &[],
        ).await? {
            history.accept(row.try_get(0)?,row.try_get(1)?,row.try_get(2)?)?;
        }
    }
    Ok(history)
}

// pg_has_role(..., 'MEMBER') covers SET ROLE even for NOINHERIT logins.
// Run the owner check both before DDL and before committing new objects,
// since ALTER DEFAULT PRIVILEGES can grant otherwise forbidden access.
async fn check_role(db: &impl GenericClient, login: &str, from_owner: bool) -> Setup<()> {
    let row = db
        .query_one(sql::CHECK_ROLE, &[&login, &from_owner])
        .await?;
    if row.try_get::<_, bool>("admin")? || row.try_get::<_, bool>("ddl")? {
        return Err(Message(
            "Use a dedicated runtime login without administrative, ownership or CREATE privileges.",
        ));
    }
    if row.try_get::<_, Option<&str>>("excess")?.is_some() {
        return Err(Message(
            "Remove excessive runtime database privileges before continuing.",
        ));
    }
    Ok(())
}

pub(super) async fn granted(db: &impl GenericClient, login: &str) -> Setup<bool> {
    Ok(db
        .query_one(sql::GRANTS, &[&login, &sql::TABLES, &sql::PERMISSIONS])
        .await?
        .try_get(0)?)
}

/// Only an owner-published, synchronized projection can be used during the
/// rolling handoff. It never advances the ledger or authorizes a DROP.
pub(super) async fn online_transition(db: &impl GenericClient) -> Setup<bool> {
    if !super::exists(db, "trace7_archive_transition").await?
        || history(db).await?.count != NATIVE_ARCHIVES
    {
        return Ok(false);
    }
    let digest = checksum(sql::MIGRATIONS[RETIRED - 1].parts);
    Ok(db
        .query_one(
            include_str!("../../../sql/online_transition.sql"),
            &[&digest],
        )
        .await?
        .try_get(0)?)
}

async fn require_native_schema(db: &Client) -> Setup<()> {
    if history(db).await?.count < RETIRED && !online_transition(db).await? {
        return Err(Message(
            "Run trace7-init as the schema owner before starting the game.",
        ));
    }
    Ok(())
}

pub(super) async fn verify_runtime(db: &Client) -> Setup<()> {
    require_native_schema(db).await?;
    let row = db
        .query_opt(
            "SELECT current_user::text WHERE current_user=session_user",
            &[],
        )
        .await?
        .ok_or(Message("Use a dedicated runtime login without SET ROLE."))?;
    let login: &str = row.try_get(0)?;
    check_role(db, login, false).await?;
    if !granted(db, login).await? {
        return Err(Message("Netrunner runtime database grants are incomplete."));
    }
    Ok(())
}

// Always delimit a role, even when quote_ident would return a bare name.
// GRANT has special grantees such as PUBLIC and CURRENT_USER.
fn quote_role(login: &str) -> String {
    format!(r#""{}""#, login.replace('"', r#""""#))
}

// Only quoted names and the compile-time allowlist enter DDL.
// Reports and personal data require column-specific grants.
struct Identifiers {
    database: String,
    schema: String,
    role: String,
}

impl Identifiers {
    async fn lookup(db: &Transaction<'_>, login: &str) -> Setup<Self> {
        let row = db
            .query_opt(
                "SELECT quote_ident(current_database()), quote_ident(current_schema()),
                    rolname::text
               FROM pg_roles WHERE rolname::text=$1 AND rolcanlogin",
                &[&login],
            )
            .await?
            .ok_or(Message(
                "Create the game runtime login before initializing the database.",
            ))?;
        Ok(Self {
            database: row.try_get(0)?,
            schema: row.try_get(1)?,
            role: quote_role(row.try_get(2)?),
        })
    }

    fn grants(&self) -> String {
        let Self {
            database,
            schema,
            role,
        } = self;
        let permissions = sql::PERMISSIONS.join(", ");
        let tables = sql::TABLES.join(", ");
        format!("GRANT CONNECT ON DATABASE {database} TO {role};
            GRANT USAGE ON SCHEMA {schema} TO {role};
            GRANT SELECT, INSERT ON game_releases, game_release_changes TO {role};
            GRANT INSERT, SELECT(reporter,created_at) ON bug_reports TO {role};
            GRANT SELECT, INSERT, DELETE, UPDATE(attempts,next_attempt,uncertain_since) ON bug_report_mail TO {role};
            GRANT SELECT, UPDATE(resolved_at) ON admin_reports TO {role};
            GRANT SELECT ON admin_accounts TO {role};
            GRANT SELECT ON netrunner_migrations, puzzle_catalog, choice_signing TO {role};
            GRANT SELECT, INSERT ON join_push_keys, player_rewards, native_bootstrap TO {role};
            GRANT SELECT ON archived_matches TO {role};
            GRANT SELECT, UPDATE(claimed_name,abandoned,replay_links) ON native_archives TO {role};
            GRANT SELECT, INSERT, UPDATE(privacy,revision,link_key) ON player_cards TO {role};
            GRANT SELECT, INSERT, UPDATE(solved,rewinds,restarts) ON puzzle_stats TO {role};
            GRANT EXECUTE ON FUNCTION match_summary_for(text,text,text,text) TO {role};
            GRANT SELECT, INSERT, DELETE ON lobby_messages, puzzle_comments, game_start_guards TO {role};
            GRANT {permissions} ON {tables} TO {role};")
    }
}

async fn prepare(tx: &Transaction<'_>, version: usize, online: bool) -> Setup<()> {
    if !online {
        let locked = tx.query_one(
            "SELECT pg_try_advisory_xact_lock(hashtext('netrunner'), hashtext(current_schema()))",
            &[],
        ).await?.try_get::<_, bool>(0)?;
        if !locked {
            return Err(Message(
                "Stop the active Netrunner writer before applying this migration.",
            ));
        }
    }
    if version == 1 {
        tx.batch_execute(
            "CREATE TABLE netrunner_migrations (
                version integer PRIMARY KEY CHECK (version > 0),
                minimum_runtime integer NOT NULL CHECK (minimum_runtime BETWEEN 1 AND version),
                checksum text NOT NULL
            )",
        )
        .await?;
    }
    Ok(())
}

async fn seed(tx: &Transaction<'_>, seed: sql::Seed) -> Setup<()> {
    match seed {
        sql::Seed::Puzzles => super::seed_puzzles(tx).await?,
        sql::Seed::Rewards => crate::native::rewards::seed(tx).await?,
        sql::Seed::SigningKey => {
            let mut key = [0u8; 32];
            getrandom::fill(&mut key)
                .map_err(|_| Message("Cannot generate the choice signing key."))?;
            tx.execute(
                "INSERT INTO choice_signing(id, secret) VALUES (true,$1) ON CONFLICT DO NOTHING",
                &[&&key[..]],
            )
            .await?;
        }
    }
    Ok(())
}

// The initializer consumes the single owner connection. The session lock
// spans batch commits and is released on success, SQL error or cancellation.
pub(in crate::native) async fn initialize_owner(db: Client, login: &str) -> Setup<()> {
    db.batch_execute("SET search_path = public").await?;
    migrate(db, Runtime::Dedicated(login)).await
}

enum Runtime<'a> {
    Dedicated(&'a str),
    #[cfg(all(test, unix))]
    Isolated,
    #[cfg(all(test, unix))]
    BeforeRetirement,
}

#[cfg(all(test, unix))]
pub(super) async fn initialize_fixture(db: Client, owner_check: bool) -> Setup<()> {
    let runtime = if owner_check {
        Runtime::Dedicated("nr_game")
    } else {
        Runtime::Isolated
    };
    test_migration(db, runtime).await
}

#[cfg(all(test, unix))]
pub(super) async fn initialize_before_retirement(db: Client) -> Setup<()> {
    test_migration(db, Runtime::BeforeRetirement).await
}

#[cfg(all(test, unix))]
async fn test_migration(db: Client, runtime: Runtime<'_>) -> Setup<()> {
    assert!(
        db.query_one(
            "SELECT current_schema() ~ '^nr_test_[0-9a-f]{32}$' AND current_user='nr_game'",
            &[]
        )
        .await?
        .get::<_, bool>(0)
    );
    migrate(db, runtime).await
}

#[cfg(all(test, unix))]
pub(super) async fn verify_fixture(db: &Client) -> Setup<()> {
    require_native_schema(db).await?;
    if super::inspect(db, true).await? != NativeStore::Ready {
        return Err(Message(super::PERMISSIONS));
    }
    super::verify_storage(db).await
}

async fn migrate(mut db: Client, runtime: Runtime<'_>) -> Setup<()> {
    super::pin(&db).await?;
    let mut tx = db.transaction().await?;
    // The first catalog lookup can precede acquisition of the writer
    // lease. Evidence queries must see everything committed before the
    // source locks, even with a stricter database-wide isolation default.
    tx.batch_execute(
        "SET TRANSACTION ISOLATION LEVEL READ COMMITTED;
         SET LOCAL lock_timeout = '5s';
         SELECT pg_advisory_lock(hashtext('netrunner-schema'),hashtext(current_schema()))",
    )
    .await?;
    let migrations = match runtime {
        #[cfg(all(test, unix))]
        Runtime::BeforeRetirement => &sql::MIGRATIONS[..NATIVE_ARCHIVES],
        _ => sql::MIGRATIONS,
    };
    let serving = match runtime {
        Runtime::Dedicated(login) => {
            let names = Identifiers::lookup(&tx, login).await?;
            check_role(&tx, login, true).await?;
            Some((login, names))
        }
        #[cfg(all(test, unix))]
        Runtime::Isolated | Runtime::BeforeRetirement => None,
    };
    let mut state = history(&tx).await?;
    let native = super::inspect(&tx, state.count >= SIGNING).await?;
    if state.count >= NATIVE_TABLES && native == NativeStore::Absent {
        return Err(Message(
            "Restore missing native tables before upgrading the game.",
        ));
    }
    if state.count >= NATIVE_WRITERS && native == NativeStore::TablesOnly {
        return Err(Message("Restore the missing native bootstrap tasks."));
    }
    if state.count >= NATIVE_ARCHIVES
        && !matches!(native, NativeStore::WithArchives | NativeStore::Ready)
    {
        return Err(Message("Restore the missing native archives."));
    }
    if state.count == NATIVE_ARCHIVES
        && native == NativeStore::Ready
        && online_transition(&tx).await?
    {
        // No owner DDL in a replica initializer during the handoff. Require
        // the same complete projection and restricted grants as after it.
        super::verify_storage(&tx).await?;
        if let Some((login, _)) = serving
            && !granted(&tx, login).await?
        {
            return Err(Message(super::PERMISSIONS));
        }
        tx.commit().await?;
        return Ok(());
    }
    if state.count != 0 && (state.count >= RETIRED) != (native == NativeStore::Ready) {
        return Err(Message(
            "Restore the matching recording schema and migration history.",
        ));
    }
    if (1..RETIRED).contains(&state.count) && !super::exists(&tx, "matches").await? {
        return Err(Message(
            "Restore missing match tables before upgrading the game.",
        ));
    }

    // A complete standalone v29 store already retired the source under
    // the exclusive lease. Replaying historical DDL would recreate those
    // tables and could rewrite release notes. Check the entire baseline
    // under that lease before recording it in the owner ledger.
    let adopted = state.count == 0 && native == NativeStore::Ready;
    if adopted && super::exists(&tx, "netrunner_migrations").await? {
        return Err(Message(
            "Restore the original migration ledger before starting the game.",
        ));
    }
    let adopting_releases = native != NativeStore::Absent
        && state.count == 0
        && super::store_exists(&tx, RELEASE_COLUMNS).await?;
    if adopting_releases && !super::column(&tx, "game_releases", "notes_id").await? {
        return Err(Message(
            "Restore release history before adopting this standalone database.",
        ));
    }
    for (index, migration) in migrations.iter().enumerate().skip(state.count) {
        let version = index + 1;
        let sql::Migration {
            parts,
            minimum,
            online,
            seed: hook,
        } = *migration;
        state.validate_next(minimum, online)?;
        prepare(&tx, version, online).await?;
        if adopted && version <= RETIRED {
            if version == 1 {
                super::verify_storage(&tx).await?;
            }
        } else if version == SUMMARIES {
            let role = if let Some((login, names)) = &serving {
                check_role(&tx, login, true).await?;
                Some(names.role.as_str())
            } else {
                None
            };
            tx.commit().await?;
            super::upgrade_summaries(&db, role).await?;
            tx = db.transaction().await?;
            tx.batch_execute(
                "SET TRANSACTION ISOLATION LEVEL READ COMMITTED; SET LOCAL lock_timeout='5s'",
            )
            .await?;
        } else {
            if version == RETIRED {
                super::verify_legacy(&tx).await?;
                super::authorize_retirement(&tx).await?;
            }
            for &part in parts {
                if adopting_releases
                    && matches!(
                        part,
                        sql::RELEASE | sql::RELEASE_HISTORY | sql::RELEASE_CHANGES
                    )
                {
                    continue;
                }
                tx.batch_execute(part).await?;
            }
        }
        if version == RETIRED
            && let Some((_, names)) = &serving
        {
            tx.batch_execute(&format!(
                "REVOKE INSERT ON native_archives FROM {}",
                names.role
            ))
            .await?;
        }
        if let Some(hook) = hook
            && !(adopted && version <= RETIRED)
        {
            seed(&tx, hook).await?;
        }
        let digest = checksum(parts);
        tx.execute(
            "INSERT INTO netrunner_migrations(version, minimum_runtime, checksum) VALUES ($1,$2,$3)",
            &[&(version as i32), &minimum, &digest],
        ).await?;
        state.minimum = minimum;
        state.count = version;
    }
    #[cfg(all(test, unix))]
    if matches!(runtime, Runtime::BeforeRetirement) {
        if super::inspect(&tx, true).await? != NativeStore::WithArchives {
            return Err(Message(super::PERMISSIONS));
        }
        super::verify_legacy(&tx).await?;
        tx.commit().await?;
        return Ok(());
    }
    if super::inspect(&tx, true).await? != NativeStore::Ready {
        return Err(Message(super::PERMISSIONS));
    }
    super::verify_storage(&tx).await?;
    if let Some((login, names)) = serving {
        if !granted(&tx, login).await? {
            tx.batch_execute(&names.grants()).await?;
            if !granted(&tx, login).await? {
                return Err(Message("Could not prepare Netrunner runtime grants."));
            }
        }
        check_role(&tx, login, true).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ledger_preserves_published_sql_and_upgrade_policy() {
        use std::fmt::Write;
        let mut ledger = String::new();
        for (index, migration) in sql::MIGRATIONS.iter().enumerate() {
            let mode = if migration.online {
                "online"
            } else {
                "offline"
            };
            let seed = migration
                .seed
                .map_or_else(|| "-".to_owned(), |s| format!("{s:?}"));
            writeln!(
                ledger,
                "{}\t{}\t{mode}\t{seed}\t{}",
                index + 1,
                migration.minimum,
                checksum(migration.parts)
            )
            .unwrap();
        }
        assert_eq!(ledger, include_str!("../../../sql/ledger.tsv"));
    }

    #[test]
    fn adopt_verified_ledger_without_rewriting_historical_checksums() {
        let mut history = History::default();
        let original = "6cd2e72cc0c488893e96c31996bccd2fba12caeee404c473fd9a368bc3a8d174";
        assert!(history.accept(2, 1, original).is_err());
        assert!(history.accept(1, 1, "modified").is_err());
        history.accept(1, 1, original).unwrap();
        let second = checksum(sql::MIGRATIONS[1].parts);
        assert!(history.accept(2, 2, &second).is_err());
        for i in 1..SUMMARIES - 1 {
            history
                .accept(i as i32 + 1, 1, &checksum(sql::MIGRATIONS[i].parts))
                .unwrap();
        }
        history
            .accept(
                25,
                1,
                "553c05337deb9df0d657f9f3bbd5589dd804056d1f4b475b58641993d90b3738",
            )
            .unwrap();
        assert_eq!(history.count, SUMMARIES);
        assert!(history.accept(26, 1, "missing-native-tables").is_err());
        history
            .accept(
                26,
                1,
                "a007a15e8473a5c0621061872bc98d25ad7416cf917e5dc901b8c35cde3c96d0",
            )
            .unwrap();
        let gate = checksum(sql::MIGRATIONS[NATIVE_WRITERS - 1].parts);
        assert!(history.accept(27, 1, &gate).is_err());
        history.accept(27, 27, &gate).unwrap();
        let archives = checksum(sql::MIGRATIONS[NATIVE_ARCHIVES - 1].parts);
        assert!(history.accept(28, 28, &archives).is_err());
        assert!(history.accept(28, 27, "modified").is_err());
        history.accept(28, 27, &archives).unwrap();
        let retirement = checksum(sql::MIGRATIONS[RETIRED - 1].parts);
        assert!(history.accept(29, 27, &retirement).is_err());
        assert!(history.accept(29, 29, "modified").is_err());
        history.accept(29, 29, &retirement).unwrap();

        // A later additive migration need not block the current runtime.
        let future = sql::MIGRATIONS.len() as i32 + 1;
        assert!(history.accept(future, future, "future").is_err());
        history.accept(future, 29, "future").unwrap();
        assert!(
            history
                .accept(future + 1, 28, "decreasing minimum")
                .is_err()
        );
    }

    #[test]
    fn online_upgrade_cannot_invalidate_a_live_writer() {
        let mut history = History::default();
        for (i, migration) in sql::MIGRATIONS.iter().enumerate() {
            history
                .validate_next(migration.minimum, migration.online)
                .unwrap();
            history = History {
                count: i + 1,
                minimum: migration.minimum,
            };
        }
        assert_eq!(history.count, sql::MIGRATIONS.len());
        let next = history.count as i32 + 1;
        assert!(history.validate_next(next, true).is_err());
        history.validate_next(next, false).unwrap();
    }

    #[test]
    fn grants_are_to_one_literal_role_even_when_its_name_is_a_keyword() {
        assert_eq!(quote_role("public"), r#""public""#);
        assert_eq!(
            quote_role(r#"x"; GRANT ALL TO PUBLIC; --"#),
            r#""x""; GRANT ALL TO PUBLIC; --""#
        );
    }
}

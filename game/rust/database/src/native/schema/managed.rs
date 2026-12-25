//! Validate the published migration ledger without shipping old converters.
//! The owner can initialize empty schemas or adopt complete native stores.
use super::{Client, GenericClient, Message, Setup, Transaction, sql, summaries};

const BASELINE: i32 = 29;
const VERSION: i32 = 30;
pub(super) const PRE_BASELINE: &str = "Restore or upgrade to native schema 29 with a compatible archived release before starting the game.";

// Every prefix entry must match a previously published release, even when
// serving as a rollback reader on a newer, compatible database.
fn baseline() -> impl Iterator<Item = (i32, i32, &'static str)> {
    sql::LEDGER.lines().map(|line| {
        let mut fields = line.split('\t');
        let version = fields.next().unwrap().parse().unwrap();
        let minimum = fields.next().unwrap().parse().unwrap();
        let digest = fields.nth(2).unwrap();
        (version, minimum, digest)
    })
}

async fn ledger_version(db: &impl GenericClient) -> Setup<i32> {
    let rows = db
        .query(
            "SELECT version,minimum_runtime,checksum FROM netrunner_migrations ORDER BY version",
            &[],
        )
        .await?;
    let mut published = baseline();
    let mut floor = 1;
    for (index, row) in rows.iter().enumerate() {
        let version: i32 = row.try_get(0)?;
        let minimum: i32 = row.try_get(1)?;
        let digest: &str = row.try_get(2)?;
        if version != index as i32 + 1 || minimum < floor || minimum > version {
            return Err(Message("Invalid Netrunner schema migration history."));
        }
        if let Some(expected) = published.next()
            && (version, minimum, digest) != expected
        {
            return Err(Message(
                "Installed Netrunner migration differs from this release.",
            ));
        }
        if minimum > VERSION {
            return Err(Message(
                "The installed Netrunner schema requires a newer game release.",
            ));
        }
        floor = minimum;
    }
    if rows.len() < BASELINE as usize {
        return Err(Message(PRE_BASELINE));
    }
    Ok(rows.len() as i32)
}

async fn require_native_schema(db: &impl GenericClient) -> Setup<()> {
    if ledger_version(db).await? < VERSION {
        return Err(Message(
            "Run trace7-init to install native match summaries.",
        ));
    }
    Ok(())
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

async fn initialize_baseline(tx: &Transaction<'_>) -> Setup<()> {
    let locked: bool = tx
        .query_one(
            "SELECT pg_try_advisory_xact_lock(hashtext('netrunner'),hashtext(current_schema()))",
            &[],
        )
        .await?
        .try_get(0)?;
    if !locked {
        return Err(Message(
            "Stop the active Netrunner writer before adopting this database.",
        ));
    }
    super::install_or_verify(tx).await?;
    tx.batch_execute(
        "CREATE TABLE netrunner_migrations (
        version integer PRIMARY KEY CHECK (version > 0),
        minimum_runtime integer NOT NULL CHECK (minimum_runtime BETWEEN 1 AND version),
        checksum text NOT NULL
    )",
    )
    .await?;
    let stamp = tx
        .prepare(
            "INSERT INTO netrunner_migrations(version,minimum_runtime,checksum) VALUES ($1,$2,$3)",
        )
        .await?;
    for (version, minimum, checksum) in baseline() {
        tx.execute(&stamp, &[&version, &minimum, &checksum]).await?;
    }
    require_native_schema(tx).await
}

pub(in crate::native) async fn initialize_owner(db: Client, login: &str) -> Setup<()> {
    db.batch_execute("SET search_path = public").await?;
    initialize(db, Runtime::Dedicated(login)).await
}

enum Runtime<'a> {
    Dedicated(&'a str),
    #[cfg(all(test, unix))]
    Isolated,
}

#[cfg(all(test, unix))]
pub(super) async fn initialize_fixture(db: Client, owner_check: bool) -> Setup<()> {
    assert!(
        db.query_one(
            "SELECT current_schema() ~ '^nr_test_[0-9a-f]{32}$' AND current_user='nr_game'",
            &[]
        )
        .await?
        .get::<_, bool>(0)
    );
    let runtime = if owner_check {
        Runtime::Dedicated("nr_game")
    } else {
        Runtime::Isolated
    };
    initialize(db, runtime).await
}

#[cfg(all(test, unix))]
pub(super) async fn verify_fixture(db: &Client) -> Setup<()> {
    require_native_schema(db).await?;
    super::verify_storage(db).await?;
    summaries::verify(db).await?;
    summaries::complete(db).await
}

async fn initialize(mut db: Client, runtime: Runtime<'_>) -> Setup<()> {
    super::pin(&db).await?;
    let tx = db.transaction().await?;
    // A second owner must see the first owner's commit after the lock.
    tx.batch_execute(
        "SET TRANSACTION ISOLATION LEVEL READ COMMITTED;
         SET LOCAL lock_timeout = '5s';
         SELECT pg_advisory_xact_lock(hashtext('netrunner-schema'),hashtext(current_schema()))",
    )
    .await?;
    let installed = if super::exists(&tx, "netrunner_migrations").await? {
        Some(ledger_version(&tx).await?)
    } else {
        None
    };
    let serving = match runtime {
        Runtime::Dedicated(login) => {
            let names = Identifiers::lookup(&tx, login).await?;
            check_role(&tx, login, true).await?;
            Some((login, names))
        }
        #[cfg(all(test, unix))]
        Runtime::Isolated => None,
    };
    if installed.is_some() {
        super::verify_storage(&tx).await?;
    } else {
        initialize_baseline(&tx).await?;
    }
    if let Some((login, names)) = serving {
        if !granted(&tx, login).await? {
            tx.batch_execute(&names.grants()).await?;
            if !granted(&tx, login).await? {
                return Err(Message("Could not prepare Netrunner runtime grants."));
            }
        }
        check_role(&tx, login, true).await?;
    }
    // Finish all role and storage checks before taking the short DDL lock.
    // A schema 29 writer can keep serving throughout the upgrade.
    if installed == Some(BASELINE) {
        tx.batch_execute(sql::NATIVE_SUMMARY).await?;
        let (version, minimum, checksum) = baseline().last().unwrap();
        tx.execute(
            "INSERT INTO netrunner_migrations(version,minimum_runtime,checksum) VALUES ($1,$2,$3)",
            &[&version, &minimum, &checksum],
        )
        .await?;
    }
    summaries::verify(&tx).await?;
    tx.commit().await?;
    summaries::fill(&db).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn historical_stamps_match_the_published_ledger() {
        use sha2::{Digest, Sha256};
        let historic: String = sql::LEDGER
            .split_inclusive('\n')
            .take(BASELINE as usize)
            .collect();
        assert_eq!(
            format!("{:x}", Sha256::digest(historic)),
            "2bdb80598af880187d04b40662d5c1061ed9b4126c3b41904672a9fd92f54936"
        );
        let stamps: Vec<_> = baseline().collect();
        assert_eq!(
            stamps.last().unwrap().2,
            format!("{:x}", Sha256::digest(sql::NATIVE_SUMMARY))
        );
        assert_eq!(stamps.len(), VERSION as usize);
        for (index, (version, minimum, checksum)) in stamps.into_iter().enumerate() {
            assert_eq!(version, index as i32 + 1);
            assert_eq!(
                minimum,
                match version {
                    1..=26 => 1,
                    27..=28 => 27,
                    _ => 29,
                }
            );
            assert_eq!(checksum.len(), 64);
        }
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

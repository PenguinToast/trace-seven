//! Local credentials share scrypt parameters, durable attempt buckets and
//! storage namespaces with the original server. No provider assertions are
//! accepted from request bodies. Email proofs are consumed under owner lock.
use super::*;
use std::fmt::Write;
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

const DENIED: Failure = Failure(401, "Account or password is incorrect.");
const BAD_CODE: Failure = Failure(401, "Account or recovery key is incorrect.");

pub(super) async fn limit(db: &mut Client, key: &str, max: i32) -> Result<()> {
    #[cfg(feature = "native-metrics")]
    let rate = crate::native::metrics::capture::step("auth.rate_limit");
    #[cfg(feature = "native-metrics")]
    let transaction = rate.child("db.transaction");
    let tx = db.transaction().await?;
    #[cfg(feature = "native-metrics")]
    let probe = transaction.child("db.attempt");
    let allowed = attempt(&tx, key, max, false).await?;
    #[cfg(feature = "native-metrics")]
    drop(probe);
    #[cfg(feature = "native-metrics")]
    let _commit = transaction.child("db.commit");
    tx.commit().await?;
    if !allowed {
        return Err(Failure(429, "Too many attempts. Try again in ten minutes."));
    }
    Ok(())
}

// Keep guest starts and account operations in separate bounded pools. The
// guest quota is part of the game transaction, so retries only count once.
pub(super) async fn attempt(
    tx: &Transaction<'_>,
    key: &str,
    max: i32,
    guest: bool,
) -> Result<bool> {
    let (pool, minutes, offset) = if guest {
        ("guest", 60_i32, 4999_i64)
    } else {
        ("account", 10, 9999)
    };
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':account-attempts',0))",
        &[],
    )
    .await?;
    tx.execute("DELETE FROM account_attempts WHERE expires<=now()", &[])
        .await?;
    let allowed = tx
        .execute(
            "INSERT INTO account_attempts(bucket,expires,attempts,pool)
         SELECT $1, now()+$3::int*interval '1 minute', 1, $5
         WHERE EXISTS(SELECT 1 FROM account_attempts WHERE bucket=$1)
            OR NOT EXISTS(SELECT 1 FROM account_attempts WHERE pool=$5 OFFSET $4 LIMIT 1)
         ON CONFLICT (bucket) DO UPDATE SET attempts=account_attempts.attempts+1,pool=excluded.pool
         WHERE account_attempts.attempts < $2",
            &[&digest(key), &max, &minutes, &offset, &pool],
        )
        .await?;
    Ok(allowed != 0)
}

pub(super) fn username(value: &Value) -> Result<&str> {
    value
        .as_str()
        .filter(|s| {
            (3..=24).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        })
        .ok_or(Failure(
            400,
            "Use 3–24 letters, numbers or underscores for your display name.",
        ))
}

// ECMAScript String.trim includes the BOM but excludes NEXT LINE.
fn whitespace(c: char) -> bool {
    c == '\u{feff}' || c.is_whitespace() && c != '\u{85}'
}

pub(super) fn email(value: &Value) -> Result<String> {
    const INVALID: Failure = Failure(400, "Enter a valid email address.");
    let value = value
        .as_str()
        .ok_or(INVALID)?
        .trim_matches(whitespace)
        .to_lowercase();
    let (name, domain) = value.split_once('@').ok_or(INVALID)?;
    if value.len() > 254
        || name.len() > 64
        || !domain.contains('.')
        || name.split('.').any(|word| {
            word.is_empty()
                || !word
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+/=?^_`{|}~-".contains(&c))
        })
        || domain.split('.').any(|word| {
            !(1..=63).contains(&word.len())
                || word.starts_with('-')
                || word.ends_with('-')
                || !word.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return Err(INVALID);
    }
    Ok(value)
}

fn new_password(value: &Value, name: &str) -> Result<String> {
    const LENGTH: Failure = Failure(400, "Use a password of 8–128 characters.");
    let pass = value
        .as_str()
        .filter(|s| s.encode_utf16().count() <= 1024)
        .ok_or(LENGTH)?
        .nfc()
        .collect::<String>();
    if !(8..=128).contains(&pass.chars().count()) {
        return Err(LENGTH);
    }
    let text = pass.trim_matches(whitespace).to_lowercase();
    let chars = text.chars().collect::<Vec<_>>();
    let repeat = !text.chars().any(whitespace)
        && (1..=8.min(chars.len() / 2)).any(|n| {
            chars.len().is_multiple_of(n) && chars[n..].chunks_exact(n).all(|c| c == &chars[..n])
        });
    let common = [
        name.to_lowercase().as_str(),
        "password",
        "netrunner",
        "trace7",
        "letmein",
        "qwertyuiop",
        "correct horse battery staple",
    ]
    .iter()
    .any(|prefix| {
        text.strip_prefix(prefix).is_some_and(|rest| {
            rest.chars().all(|c| {
                whitespace(c)
                    || matches!(
                        c.general_category_group(),
                        GeneralCategoryGroup::Punctuation | GeneralCategoryGroup::Number
                    )
            })
        })
    });
    if text.is_empty()
        || repeat
        || common
        || [
            "0123456789",
            "9876543210",
            "abcdefghijklmnopqrstuvwxyz",
            "qwertyuiopasdfghjklzxcvbnm",
        ]
        .iter()
        .any(|pattern| pattern.repeat(14).contains(&text))
    {
        return Err(Failure(
            400,
            "This password is easy to guess. Try a longer, unique passphrase.",
        ));
    }
    Ok(pass)
}

async fn derive(password: String, salt: String, version: &'static str) -> Result<String> {
    // N=131072, r=8, p=1 uses 128 MiB per invocation. Keep the permit on the
    // blocking thread if the caller disconnects before derivation completes.
    static KDF: Semaphore = Semaphore::const_new(2);
    let permit = KDF
        .try_acquire()
        .map_err(|_| Failure(429, "Too many sign-in attempts. Try again shortly."))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let mut key = [0; 64];
        let params = scrypt::Params::new(17, 8, 1, 64).map_err(|_| INTERNAL)?;
        scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut key)
            .map_err(|_| INTERNAL)?;
        let mut hash = format!("{version}.{salt}.");
        for b in key {
            write!(hash, "{b:02x}").map_err(|_| INTERNAL)?;
        }
        Ok(hash)
    })
    .await
    .map_err(|_| INTERNAL)?
}

fn login_password(value: &Value) -> Result<&str> {
    value
        .as_str()
        .filter(|s| !s.is_empty() && s.encode_utf16().count() <= 1024)
        .ok_or(DENIED)
}

async fn verify_password(text: &str, stored: Option<&str>) -> Result<()> {
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("auth.verify_password");
    let (version, salt) = stored
        .and_then(|s| s.split_once('.'))
        .and_then(|(v, rest)| Some((v, rest.split_once('.')?.0)))
        .unwrap_or(("s2", ""));
    let (version, password) = if version == "s1" {
        ("s1", text.to_owned())
    } else {
        ("s2", text.nfc().collect())
    };
    // Missing accounts still pay the full derivation cost.
    let computed = derive(
        password,
        if salt.is_empty() {
            secret()?
        } else {
            salt.to_owned()
        },
        version,
    )
    .await?;
    if !stored.is_some_and(|s| bool::from(s.as_bytes().ct_eq(computed.as_bytes()))) {
        return Err(DENIED);
    }
    Ok(())
}

// Details are read-only and may prompt the user to sign in. A link
// submitted for a different authenticated subject must never be redeemed.
enum Verification<'a> {
    Registration,
    Details(Option<&'a google::Proof>),
    Link(&'a google::Proof),
}

async fn proof(
    db: &impl GenericClient,
    body: &Value,
    verification: Verification<'_>,
    consume: bool,
) -> Result<String> {
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("db.email_proof");
    let code = body["emailToken"]
        .as_str()
        .filter(|s| {
            s.len() == 43
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
        .ok_or(Failure(
            400,
            "Use the verification link sent to your email address.",
        ))?;
    let purpose = match verification {
        Verification::Registration => "verify",
        _ => "google-email",
    };
    let query = if consume {
        "DELETE FROM email_verifications WHERE token=$1 AND purpose=$2 AND expires>clock_timestamp() RETURNING email,google_subject"
    } else {
        "SELECT email,google_subject FROM email_verifications WHERE token=$1 AND purpose=$2 AND expires>clock_timestamp()"
    };
    let row = db
        .query_opt(query, &[&digest(code), &purpose])
        .await?
        .ok_or(Failure(
            400,
            "This verification link has expired or was already used. Request another.",
        ))?;
    let email: String = row.try_get("email")?;
    let subject: Option<String> = row.try_get("google_subject")?;
    let matches = |id: &google::Proof| subject.as_ref() == Some(&id.subject) && id.email == email;
    match verification {
        Verification::Details(provider) if !provider.is_some_and(matches) => Err(Failure(
            401,
            "Sign in with the Google account that requested this link.",
        )),
        Verification::Link(id) if !matches(id) => Err(Failure(
            403,
            "This verification link belongs to another account.",
        )),
        _ => Ok(email),
    }
}

async fn signup_email(
    db: &impl GenericClient,
    body: &Value,
    google: Option<&google::Proof>,
    consume: bool,
) -> Result<String> {
    match google {
        Some(id) if id.authoritative => Ok(id.email.clone()),
        Some(id) => proof(db, body, Verification::Link(id), consume).await,
        None => proof(db, body, Verification::Registration, consume).await,
    }
}

async fn issue(
    tx: &Transaction<'_>,
    req: &Request,
    account: Account,
    code: Option<String>,
) -> Result<Reply> {
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("db.issue_session");
    let token = secret()?;
    let id = if public(req) {
        digest(&format!("{}\0{token}", req.client.origin))
    } else {
        digest(&token)
    };
    tx.execute(
        "DELETE FROM sessions WHERE owner=$1 AND expires<=now()",
        &[&account.owner],
    )
    .await?;
    tx.execute(
        "DELETE FROM sessions WHERE token IN
          (SELECT token FROM sessions WHERE owner=$1 ORDER BY expires DESC, token OFFSET 7)",
        &[&account.owner],
    )
    .await?;
    tx.execute(
        "INSERT INTO sessions(token,owner,expires,signed_in_at) VALUES($1,$2,now()+interval '2160 hours',now())",
        &[&id, &account.owner],
    ).await?;
    sessions_changed(tx, &account.owner).await?;
    let mut response = reply(200, account.present()?);
    if let Some(code) = code {
        response.body["code"] = json!(code);
    }
    response.changed = Some(account.owner);
    set_cookie(req, &mut response, session_name(req), &token, SESSION_SECS);
    if google::identity(req).is_some() {
        google::clear(&mut response);
    }
    Ok(response)
}

async fn signed_out_only(db: &impl GenericClient, req: &Request) -> Result<()> {
    if signed(db, req).await?.is_some() {
        return Err(Failure(409, "Sign out before switching accounts."));
    }
    Ok(())
}

async fn register(
    db: &mut Client,
    req: &Request,
    p: &Value,
    google: Option<&google::Proof>,
) -> Result<Reply> {
    if public(req) {
        limit(db, &format!("register:{}", req.client.network), 5).await?;
    }
    let name = username(&p["username"])?;
    signed_out_only(db, req).await?;
    let verified = signup_email(db, p, google, false).await?;
    if let Some(submitted) = p.get("email")
        && email(submitted)? != verified
    {
        return Err(Failure(403, "Verify the address you want to register."));
    }
    let guest = guest_owner(req, p);
    let owner = match &guest {
        Some(id) => id.clone(),
        None if public(req) => digest(&secret()?),
        None => return Err(Failure(400, "Missing guest seat.")),
    };
    if db
        .query_opt(
            "SELECT 1 FROM accounts WHERE lower(username)=lower($1)",
            &[&name],
        )
        .await?
        .is_some()
    {
        return Err(Failure(409, "That display name is taken."));
    }
    let password = if google.is_none() {
        #[cfg(feature = "native-metrics")]
        let _timing = capture::step("auth.hash_password");
        Some(derive(new_password(&p["password"], name)?, secret()?, "s2").await?)
    } else {
        None
    };
    let code = secret()?;
    #[cfg(feature = "native-metrics")]
    let transaction = capture::step("db.transaction");
    let tx = db.transaction().await?;
    lock(&tx, &owner).await?;
    signed_out_only(&tx, req).await?;
    if let Some(id) = google {
        id.redeem(&tx).await?;
    }
    if signup_email(&tx, p, google, true).await? != verified {
        return Err(DENIED);
    }
    let empty = json!({});
    let data = p.get("data").filter(|v| !v.is_null()).unwrap_or(&empty);
    let (profile, share) = profile::validate(&tx, &owner, data, None, guest.is_some()).await?;
    let profile = profile::encode(&profile)?;
    let row = tx
        .query_opt(
            "INSERT INTO accounts(owner,username,password,recovery,profile,email,auto_share_replay,google_subject)
         VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING RETURNING *",
            &[
                &owner,
                &name,
                &password,
                &digest(&code),
                &profile,
                &verified,
                &share,
                &google.map(|id| id.subject.as_str()),
            ],
        )
        .await?
        .ok_or(Failure(
            409,
            "Email, display name or guest seat already in use.",
        ))?;
    if guest.is_some() {
        #[cfg(feature = "native-metrics")]
        let _timing = capture::step("db.claim_games");
        seats::claim(&tx, &owner, name).await?;
    }
    let cleared = [
        digest(&format!("login:{}:{verified}", req.client.network)),
        digest(&format!("recovery:{verified}")),
        digest(&format!("settings:{owner}")),
    ];
    tx.execute(
        "DELETE FROM account_attempts WHERE bucket=ANY($1::text[])",
        &[&cleared.as_slice()],
    )
    .await?;
    let mut response = issue(
        &tx,
        req,
        Account::read(&row)?,
        google.is_none().then_some(code),
    )
    .await?;
    if guest.is_some() && public(req) {
        set_cookie(req, &mut response, GUEST, "", 0);
    }
    #[cfg(feature = "native-metrics")]
    let commit = transaction.child("db.commit");
    tx.commit().await?;
    #[cfg(feature = "native-metrics")]
    drop((commit, transaction));
    Ok(response)
}

async fn lookup(
    db: &impl GenericClient,
    req: &Request,
    p: &Value,
    login: Option<&str>,
) -> Result<Option<Account>> {
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("auth.lookup");
    if let Some(email) = login {
        signed_out_only(db, req).await?;
        db.query_opt("SELECT * FROM accounts WHERE email=$1", &[&email])
            .await?
            .as_ref()
            .map(Account::read)
            .transpose()
    } else {
        let account = require(db, req, p).await?;
        if account.password.is_none() && !(google::enabled() && account.google_subject.is_some() && account.email.is_some()
            && db.query_typed_opt(
            "SELECT 1 FROM sessions WHERE token=$1 AND owner=$2 AND expires>statement_timestamp()
            AND coalesce(signed_in_at, expires-interval '720 hours') BETWEEN statement_timestamp()-interval '5 minutes' AND statement_timestamp()",
            &[(&req.client.access.session,Type::TEXT),(&account.owner,Type::TEXT)]).await?.is_some()) {
            return Err(Failure(403, "Sign out, sign back in with the same account, then try again within five minutes."));
        }
        Ok(Some(account))
    }
}

pub(super) async fn provider_login(
    db: &mut Client,
    req: &Request,
    p: &Value,
    id: &google::Proof,
) -> Result<Reply> {
    signed_out_only(db, req).await?;
    let found = id.lookup(db).await?;
    let needs_mail = !id.authoritative
        && found.as_ref().and_then(|(a, _)| a.google_subject.as_ref()) != Some(&id.subject);
    if needs_mail {
        proof(db, p, Verification::Link(id), false).await?;
    }
    let (prior, challenge) = found.ok_or(Failure(
        404,
        "Choose a display name to create your account.",
    ))?;
    let attempt = format!("login:{}:{}", req.client.network, id.email);
    match challenge {
        Some("password") => {
            let password = login_password(&p["password"])?;
            limit(db, &attempt, 12).await?;
            verify_password(password, prior.password.as_deref()).await?;
        }
        Some(_) => {
            return Err(Failure(
                403,
                "Use your recovery key to set a password, or contact the server operator.",
            ));
        }
        None => {}
    }
    #[cfg(feature = "native-metrics")]
    let transaction = capture::step("db.transaction");
    let tx = db.transaction().await?;
    lock(&tx, &prior.owner).await?;
    signed_out_only(&tx, req).await?;
    let (account, checked) = id.lookup(&tx).await?.ok_or(DENIED)?;
    if !account.same_credentials(&prior) || checked != challenge {
        return Err(DENIED);
    }
    if needs_mail {
        proof(&tx, p, Verification::Link(id), true).await?;
    }
    id.redeem(&tx).await?;
    match &account.google_subject {
        Some(subject) if subject != &id.subject => {
            return Err(Failure(
                409,
                "This email belongs to a different Google identity.",
            ));
        }
        Some(_) => {}
        None => {
            tx.execute(
                "UPDATE accounts SET google_subject=$1 WHERE owner=$2",
                &[&id.subject, &account.owner],
            )
            .await
            .map_err(|e| {
                if e.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) {
                    Failure(409, "This Google identity is already linked.")
                } else {
                    INTERNAL
                }
            })?;
        }
    }
    if challenge.is_some() {
        tx.execute(
            "DELETE FROM account_attempts WHERE bucket=$1",
            &[&digest(&attempt)],
        )
        .await?;
    }
    let response = issue(&tx, req, account, None).await?;
    #[cfg(feature = "native-metrics")]
    let commit = transaction.child("db.commit");
    tx.commit().await?;
    #[cfg(feature = "native-metrics")]
    drop((commit, transaction));
    Ok(response)
}

pub(super) async fn handle(db: &mut Client, req: &Request, op: &str, p: &Value) -> Result<Reply> {
    let address = &req.client.network;
    match op {
        "email" => {
            let provider =
                google::identity(req).ok_or(Failure(401, "Sign in with Google first."))?;
            if p.get("username").is_some() && !registration(req) {
                return Err(Failure(403, "Account creation is closed on this server."));
            }
            limit(db, &format!("provider-ip:{address}"), 60).await?;
            return if p.get("username").is_some() {
                register(db, req, p, Some(&provider)).await
            } else {
                provider_login(db, req, p, &provider).await
            };
        }
        "verification-details" => {
            let provider = google::identity(req);
            let verification = match p["purpose"].as_str() {
                Some("google-email") => Verification::Details(provider.as_ref()),
                Some("verify") => Verification::Registration,
                _ => return Err(Failure(400, "Unknown verification purpose.")),
            };
            limit(db, &format!("verify-ip:{address}"), 60).await?;
            return Ok(reply(
                200,
                json!({"email": proof(db,p,verification,false).await?}),
            ));
        }
        "register" | "login" | "recover" | "password" | "code" => (),
        _ => return Err(Failure(404, "Unknown operation.")),
    }
    if op == "register" && !registration(req) {
        return Err(Failure(403, "Account creation is closed on this server."));
    }
    limit(db, &format!("ip:{address}"), 60).await?;
    if op == "register" {
        return register(db, req, p, None).await;
    }
    let login = if matches!(op, "recover" | "login") {
        Some(email(
            p.get("email")
                .ok_or(Failure(401, "Enter your account email."))?,
        )?)
    } else {
        None
    };
    let prior = lookup(db, req, p, login.as_deref()).await?;
    // Account discovery and empty login probes consume the network budget,
    // but must not block a real password attempt for that account.
    let submitted = if op == "login" {
        Some(login_password(&p["password"])?)
    } else {
        None
    };
    let attempt = match (op, &login) {
        ("recover", Some(id)) => format!("recovery:{id}"),
        (_, Some(id)) => format!("login:{address}:{id}"),
        _ => format!("settings:{}", prior.as_ref().ok_or(SIGN_IN)?.owner),
    };
    limit(db, &attempt, 12).await?;
    if op == "recover" {
        let code = p["code"].as_str().ok_or(BAD_CODE)?.trim_matches(whitespace);
        let hash = digest(code);
        if !bool::from(
            hash.as_bytes()
                .ct_eq(prior.as_ref().ok_or(BAD_CODE)?.recovery.as_bytes()),
        ) {
            return Err(BAD_CODE);
        }
    } else {
        let stored = prior.as_ref().and_then(|a| a.password.as_deref());
        if let Some(password) = submitted {
            verify_password(password, stored).await?;
        } else if stored.is_some() {
            verify_password(login_password(&p["password"])?, stored).await?;
        }
    }
    let prior = prior.ok_or(DENIED)?;
    let password = if matches!(op, "password" | "recover") {
        #[cfg(feature = "native-metrics")]
        let _timing = capture::step("auth.hash_password");
        Some(
            derive(
                new_password(&p["newPassword"], login.as_deref().unwrap_or(&prior.name))?,
                secret()?,
                "s2",
            )
            .await?,
        )
    } else {
        None
    };
    #[cfg(feature = "native-metrics")]
    let transaction = capture::step("db.transaction");
    let tx = db.transaction().await?;
    lock(&tx, &prior.owner).await?;
    let mut account = lookup(&tx, req, p, login.as_deref()).await?.ok_or(DENIED)?;
    if !account.same_credentials(&prior) {
        return Err(DENIED);
    }
    let id = account
        .email
        .as_ref()
        .unwrap_or(&account.name)
        .to_lowercase();
    let mut clear = vec![digest(&attempt)];
    let mut code = None;
    if let Some(password) = password {
        let key = secret()?;
        tx.execute(
            "UPDATE accounts SET password=$1,recovery=$2,google_subject=CASE WHEN $4 THEN NULL ELSE google_subject END WHERE owner=$3",
            &[&password, &digest(&key), &account.owner, &(op == "recover")],
        ).await?;
        tx.execute("DELETE FROM sessions WHERE owner=$1", &[&account.owner])
            .await?;
        clear.extend([
            digest(&format!("login:{address}:{id}")),
            digest(&format!("settings:{}", account.owner)),
            digest(&format!("recovery:{id}")),
        ]);
        account.password = Some(password);
        code = Some(key);
    }
    let response = if op == "code" {
        let key = secret()?;
        tx.execute(
            "UPDATE accounts SET recovery=$1 WHERE owner=$2",
            &[&digest(&key), &account.owner],
        )
        .await?;
        clear.push(digest(&format!("recovery:{id}")));
        let mut response = reply(200, account.present()?);
        response.body["code"] = json!(key);
        response
    } else {
        issue(&tx, req, account, code).await?
    };
    tx.execute(
        "DELETE FROM account_attempts WHERE bucket=ANY($1::text[])",
        &[&clear],
    )
    .await?;
    #[cfg(feature = "native-metrics")]
    let commit = transaction.child("db.commit");
    tx.commit().await?;
    #[cfg(feature = "native-metrics")]
    drop((commit, transaction));
    Ok(response)
}

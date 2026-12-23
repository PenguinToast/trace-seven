//! Google OpenID Connect. The proof cookie, flow cookie and pinned subject
//! are distinct. Never use an unverified JWT claim to select a destination.
use super::*;
use hmac::{Hmac, Mac};
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde::Deserialize;
use std::sync::OnceLock;
use std::time::Instant;
use tokio::sync::Mutex;
use url::Url;
type HmacSha256 = Hmac<Sha256>;
const FLOW: &str = "__Host-trace7-google-flow";
const PROOF: &str = "__Host-trace7-google-proof";
const CALLBACK: &str = "/api/account/google/callback";
const ERROR: &str = "/?signin=google-error";
const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const KEYS: &str = "https://www.googleapis.com/oauth2/v3/certs";
static GOOGLE: OnceLock<Provider> = OnceLock::new();

struct Provider {
    origins: Box<[String]>,
    id: String,
    secret: String,
    key: HmacSha256,
    client: reqwest::Client,
    keys: Mutex<Option<(Instant, Vec<Key>)>>,
}

#[derive(Deserialize)]
struct Key {
    kid: String,
    kty: String,
    alg: Option<String>,
    #[serde(rename = "use")]
    usage: Option<String>,
    e: String,
    n: String,
}

#[derive(Deserialize)]
struct Keys {
    keys: Vec<Key>,
}

#[derive(Deserialize, PartialEq, Eq)]
pub(super) struct Proof {
    #[serde(rename = "sub")]
    pub subject: String,
    pub email: String,
    pub authoritative: bool,
    jti: String,
    exp: u64,
}

fn now() -> u64 {
    crate::native::now() / 1000
}
fn random_value(s: &str) -> bool {
    s.len() == 43
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

fn jwt_parts<'a>(token: &'a str, algorithm: &str) -> Option<(&'a str, &'a str, Vec<u8>)> {
    let (message, signature) = token.rsplit_once('.')?;
    let (header, payload) = message.split_once('.')?;
    let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header).ok()?).ok()?;
    if header["alg"] != algorithm || header.get("crit").is_some() || header.get("b64").is_some() {
        return None;
    }
    Some((message, payload, URL_SAFE_NO_PAD.decode(signature).ok()?))
}

fn claims(payload: &str) -> Option<Value> {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()
}

fn cookie(response: &mut Reply, name: &str, value: &str, seconds: u32) {
    let same_site = if name == FLOW { "Lax" } else { "Strict" };
    response.headers.push((
        "set-cookie".into(),
        format!(
            "{name}={value}; Path=/; HttpOnly; Secure; SameSite={same_site}; Max-Age={seconds}"
        ),
    ));
}
pub(super) fn clear(response: &mut Reply) {
    cookie(response, PROOF, "", 0);
}

fn redirect(location: &str) -> Reply {
    let mut response = reply(303, Value::Null);
    response
        .headers
        .push(("location".into(), location.to_owned()));
    response
        .headers
        .push(("referrer-policy".into(), "no-referrer".into()));
    response
}

impl Provider {
    fn new(origins: &[String], id: String, secret: String, key: &str) -> std::io::Result<Self> {
        let cookie = URL_SAFE_NO_PAD
            .decode(key)
            .ok()
            .filter(|v| v.len() == 32 && key != secret)
            .ok_or_else(|| {
                crate::diagnostic::configuration(
                    "GOOGLE_COOKIE_SECRET must be a separate random 32-byte base64url key.",
                )
            })?;
        if id.is_empty()
            || secret.is_empty()
            || id.len() > 1024
            || secret.len() > 4096
            || !id
                .bytes()
                .chain(secret.bytes())
                .all(|b| b.is_ascii_graphic())
        {
            return Err(crate::diagnostic::configuration(
                "Google sign-in requires GOOGLE_CLIENT_ID and GOOGLE_CLIENT_SECRET.",
            ));
        }
        let mut context = HmacSha256::new_from_slice(&cookie).map_err(std::io::Error::other)?;
        context.update(b"Trace Seven Google login cookies v1\0");
        context.update(id.as_bytes());
        let key = HmacSha256::new_from_slice(&context.finalize().into_bytes())
            .map_err(std::io::Error::other)?;
        Ok(Self {
            origins: origins.into(),
            id,
            secret,
            key,
            client: outbound::https(Duration::from_secs(8))?,
            keys: Mutex::new(None),
        })
    }

    fn seal(&self, origin: &str, name: &str, mut data: Value, seconds: u32) -> String {
        let time = now();
        data["iss"] = json!(origin);
        data["aud"] = json!(name);
        data["iat"] = json!(time);
        data["exp"] = json!(time + u64::from(seconds));
        let jwt = format!(
            "eyJhbGciOiJIUzI1NiJ9.{}",
            URL_SAFE_NO_PAD.encode(data.to_string())
        );
        let mut mac = self.key.clone();
        mac.update(jwt.as_bytes());
        format!(
            "{jwt}.{}",
            URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
        )
    }

    fn open(&self, req: &Request, name: &str) -> Option<Value> {
        if !self.origins.contains(&req.client.origin) {
            return None;
        }
        let token = raw_cookie(req, name).filter(|s| s.len() + name.len() + 1 < 4096)?;
        let (message, payload, sig) = jwt_parts(token, "HS256")?;
        let mut mac = self.key.clone();
        mac.update(message.as_bytes());
        mac.verify_slice(&sig).ok()?;
        let data = claims(payload)?;
        let time = now();
        if data["iss"] != req.client.origin
            || data["aud"] != name
            || data["iat"].as_u64()? > time
            || data
                .get("nbf")
                .is_some_and(|v| v.as_u64().is_none_or(|nbf| nbf > time))
            || data["exp"].as_u64()? <= time
        {
            return None;
        }
        Some(data)
    }

    fn proof(&self, req: &Request) -> Option<Proof> {
        let value = self.open(req, PROOF)?;
        let proof: Proof = serde_json::from_value(value).ok()?;
        (random_value(&proof.jti)
            && valid_subject(&proof.subject)
            && credentials::email(&json!(proof.email)).ok()? == proof.email)
            .then_some(proof)
    }

    fn start(&self, origin: &str) -> Result<Reply> {
        if !self.origins.iter().any(|allowed| allowed == origin) {
            return Err(Failure(404, "Unknown operation."));
        }
        let state = secret()?;
        let nonce = secret()?;
        let verifier = secret()?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = Url::parse(AUTHORIZE).map_err(|_| INTERNAL)?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", self.id.as_str()),
            ("redirect_uri", &format!("{origin}{CALLBACK}")),
            ("response_type", "code"),
            ("scope", "openid email"),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ]);
        let mut response = redirect(url.as_ref());
        clear(&mut response);
        let sealed = self.seal(
            origin,
            FLOW,
            json!({"state":state,"nonce":nonce,"verifier":verifier}),
            600,
        );
        cookie(&mut response, FLOW, &sealed, 600);
        Ok(response)
    }

    async fn callback(&self, req: &Request) -> Reply {
        self.callback_with(req, async |request| self.exchange(request).await)
            .await
    }

    async fn callback_with(
        &self,
        req: &Request,
        exchange: impl AsyncFnOnce(reqwest::Request) -> Option<Value>,
    ) -> Reply {
        let Some(flow) = self.open(req, FLOW) else {
            return redirect(ERROR);
        };
        let Some(state) = flow["state"].as_str().filter(|s| random_value(s)) else {
            return redirect(ERROR);
        };
        let query = req.url.split_once('?').map_or("", |(_, q)| q);
        let values = url::form_urlencoded::parse(query.as_bytes()).collect::<Vec<_>>();
        let unique = |key: &str| {
            let mut v = values.iter().filter(|(name, _)| name == key);
            let value = v.next()?.1.as_ref();
            v.next().is_none().then_some(value)
        };
        if unique("state") != Some(state) {
            return redirect(ERROR);
        }
        let mut response = if values.iter().any(|(key, _)| key == "error") {
            redirect(if unique("error") == Some("access_denied") {
                "/?signin=google-cancelled"
            } else {
                ERROR
            })
        } else if let Some(code) = unique("code").filter(|s| !s.is_empty() && s.len() <= 2048)
            && let Some(nonce) = flow["nonce"].as_str().filter(|s| random_value(s))
            && let Some(request) = self.redemption(&req.client.origin, &flow, code)
            && let Some(claims) = exchange(request).await
            && let Some(identity) = self.verify_claims(claims, nonce)
        {
            let token = self.seal(&req.client.origin, PROOF, identity, 300);
            let mut response = redirect("/?signin=google");
            cookie(&mut response, PROOF, &token, 300);
            response
        } else {
            redirect(ERROR)
        };
        cookie(&mut response, FLOW, "", 0);
        response
    }

    fn redemption(&self, origin: &str, flow: &Value, code: &str) -> Option<reqwest::Request> {
        let verifier = flow["verifier"].as_str().filter(|s| random_value(s))?;
        self.client
            .post(TOKEN)
            .timeout(Duration::from_secs(6))
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("client_id", &self.id),
                ("client_secret", &self.secret),
                ("redirect_uri", &format!("{origin}{CALLBACK}")),
                ("code_verifier", verifier),
            ])
            .build()
            .ok()
    }

    async fn exchange(&self, request: reqwest::Request) -> Option<Value> {
        #[cfg(feature = "native-metrics")]
        let exchange = capture::step("auth.google_exchange");
        let reply = self.client.execute(request).await.ok()?;
        let tokens: Value = read_json(reply, 65536).await?;
        #[cfg(feature = "native-metrics")]
        drop(exchange);
        let token = tokens["id_token"].as_str().filter(|s| s.len() <= 16384)?;
        let (message, payload, signature) = jwt_parts(token, "RS256")?;
        let header: Value = claims(message.split_once('.')?.0)?;
        let kid = header["kid"].as_str()?;
        self.verify(kid, message.as_bytes(), &signature).await?;
        claims(payload)
    }

    async fn verify(&self, kid: &str, message: &[u8], signature: &[u8]) -> Option<()> {
        #[cfg(feature = "native-metrics")]
        let _timing = capture::step("auth.google_verify");
        let mut cached = self.keys.lock().await;
        if cached.as_ref().is_none_or(|(time, keys)| {
            time.elapsed() >= Duration::from_secs(600)
                || time.elapsed() >= Duration::from_secs(30) && !keys.iter().any(|k| k.kid == kid)
        }) {
            let reply = self
                .client
                .get(KEYS)
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .ok()?;
            let keys: Keys = read_json(reply, 128 * 1024).await?;
            *cached = Some((Instant::now(), keys.keys));
        }
        let mut matches = cached.as_ref()?.1.iter().filter(|key| {
            key.kid == kid
                && key.kty == "RSA"
                && key.alg.as_deref().is_none_or(|v| v == "RS256")
                && key.usage.as_deref().is_none_or(|v| v == "sig")
        });
        let key = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        let public = RsaPublicKeyComponents {
            n: URL_SAFE_NO_PAD.decode(&key.n).ok()?,
            e: URL_SAFE_NO_PAD.decode(&key.e).ok()?,
        };
        drop(cached);
        public
            .verify(&RSA_PKCS1_2048_8192_SHA256, message, signature)
            .ok()
    }

    fn verify_claims(&self, data: Value, nonce: &str) -> Option<Value> {
        let time = now();
        let issued = data["iat"].as_u64()?;
        let subject = data["sub"].as_str().filter(|s| valid_subject(s))?;
        if !matches!(
            data["iss"].as_str(),
            Some("https://accounts.google.com" | "accounts.google.com")
        ) || data["aud"] != self.id
            || data.get("azp").is_some_and(|v| v != &self.id)
            || time.checked_sub(issued)? > 600
            || data
                .get("nbf")
                .is_some_and(|v| v.as_u64().is_none_or(|nbf| nbf > time))
            || data["exp"].as_u64()? <= time
            || data["nonce"] != nonce
            || data["email_verified"] != true
        {
            return None;
        }
        let email = credentials::email(&data["email"]).ok()?;
        let authoritative =
            email.ends_with("@gmail.com") || data["hd"].as_str().is_some_and(|s| !s.is_empty());
        Some(
            json!({"sub":subject,"email":email,"authoritative":authoritative,"jti":secret().ok()?}),
        )
    }
}

fn valid_subject(value: &str) -> bool {
    (1..=255).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic())
}

async fn read_json<T: serde::de::DeserializeOwned>(
    mut response: reqwest::Response,
    limit: usize,
) -> Option<T> {
    if !response.status().is_success() {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > limit - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
tokio::task_local! { static PROOF_ISSUER: Provider; }

#[cfg(test)]
pub(super) async fn authenticated<T>(f: impl Future<Output = T>) -> T {
    PROOF_ISSUER.scope(tests::provider(), f).await
}

#[cfg(test)]
pub(super) fn test_proof(
    origin: &str,
    subject: &str,
    email: &str,
    domain_verified: bool,
) -> String {
    let token = tests::provider().seal(
        origin,
        PROOF,
        json!({
            "sub":subject, "email":email, "authoritative":domain_verified || email.ends_with("@gmail.com"),
            "jti": secret().unwrap()
        }),
        300,
    );
    format!("{PROOF}={token}")
}

pub(super) fn enabled() -> bool {
    #[cfg(test)]
    if PROOF_ISSUER.try_with(|_| ()).is_ok() {
        return true;
    }
    GOOGLE.get().is_some()
}
pub(super) fn identity(req: &Request) -> Option<Proof> {
    #[cfg(test)]
    if let Ok(proof) = PROOF_ISSUER.try_with(|issuer| issuer.proof(req)) {
        return proof;
    }
    GOOGLE.get()?.proof(req)
}

pub(super) async fn route(
    mut lease: impl DerefMut<Target = Client>,
    req: &Request,
    operation: &str,
) -> Result<Reply> {
    let provider = GOOGLE
        .get()
        .filter(|_| public(req))
        .ok_or(Failure(404, "Unknown operation."))?;
    credentials::limit(&mut lease, &format!("oauth:{}", req.client.network), 40).await?;
    // A provider exchange and signing key fetch may each take seconds.
    drop(lease);
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("auth.google");
    if operation == "google_start" {
        provider.start(&req.client.origin)
    } else {
        Ok(provider.callback(req).await)
    }
}

fn parse(
    origins: &[String],
    setting: impl Fn(&str) -> std::io::Result<Option<String>>,
) -> std::io::Result<Option<Provider>> {
    let id = setting("GOOGLE_CLIENT_ID")?.unwrap_or_default();
    let secret = setting("GOOGLE_CLIENT_SECRET")?.unwrap_or_default();
    let cookie = setting("GOOGLE_COOKIE_SECRET")?.unwrap_or_default();
    if id.is_empty() && secret.is_empty() && cookie.is_empty() {
        return Ok(None);
    }
    // Require the same validated origin list used by HTTP admission. No
    // request-supplied redirect URL or unconfigured alias is accepted.
    if origins.is_empty()
        || origins.iter().any(|origin| {
            !Url::parse(origin)
                .is_ok_and(|s| s.scheme() == "https" && s.origin().ascii_serialization() == *origin)
        })
    {
        return Err(crate::diagnostic::configuration(
            "Google sign-in requires a configured HTTPS origin.",
        ));
    }
    Provider::new(origins, id, secret, &cookie).map(Some)
}

pub(super) fn configure(origins: &[String]) -> std::io::Result<()> {
    if let Some(provider) = parse(origins, outbound::setting)? {
        GOOGLE
            .set(provider)
            .map_err(|_| crate::diagnostic::configuration("Google sign-in already configured."))?;
    }
    Ok(())
}

impl Proof {
    /// A linked subject takes precedence, even after its email changes.
    /// First links to reassigned domains and admin accounts require a password.
    pub(super) async fn lookup(
        &self,
        db: &impl GenericClient,
    ) -> Result<Option<(Account, Option<&'static str>)>> {
        #[cfg(feature = "native-metrics")]
        let _timing = capture::step("auth.lookup");
        let Some(row) = db
            .query_typed_opt(
                "SELECT a.*, EXISTS(SELECT FROM admin_accounts WHERE owner=a.owner) AS admin
             FROM accounts a WHERE google_subject=$1 OR email=$2
             ORDER BY (google_subject=$1) DESC NULLS LAST LIMIT 1",
                &[(&self.subject, Type::TEXT), (&self.email, Type::TEXT)],
            )
            .await?
        else {
            return Ok(None);
        };
        let account = Account::read(&row)?;
        let challenge = if account.google_subject.is_some()
            || (!row.try_get::<_, bool>("admin")?
                && self.authoritative
                && self.email.ends_with("@gmail.com")
                && account.email.as_ref() == Some(&self.email))
        {
            None
        } else if account.password.is_some() {
            Some("password")
        } else {
            Some("unavailable")
        };
        Ok(Some((account, challenge)))
    }

    pub(super) async fn present(&self, db: &Client, body: &mut Value) -> Result<()> {
        let found = self.lookup(db).await?;
        body["verifiedEmail"] = json!(self.email);
        body["emailRegistered"] = json!(found.is_some());
        if let Some((_, Some(challenge))) = &found {
            body["needsGoogleLink"] = json!(challenge);
        }
        if !self.authoritative
            && found
                .as_ref()
                .and_then(|(account, _)| account.google_subject.as_ref())
                != Some(&self.subject)
        {
            body["needsGoogleEmailVerification"] = json!(true);
        }
        Ok(())
    }

    pub(super) async fn redeem(&self, tx: &Transaction<'_>) -> Result<()> {
        // Roll back single-use redemption with any failed account mutation.
        if self.exp <= now()
            || tx
                .execute(
                    "INSERT INTO account_attempts(bucket,expires,attempts)
             VALUES($1,now()+interval '10 minutes',1) ON CONFLICT DO NOTHING",
                    &[&digest(&format!("oauth-proof:{}", self.jti))],
                )
                .await?
                != 1
        {
            return Err(Failure(401, "Sign in with Google again."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

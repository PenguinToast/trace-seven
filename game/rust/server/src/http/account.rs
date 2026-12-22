//! Route account requests only after transport admission has bound the
//! Host, proxy address and any Origin to an exact configured origin.
use super::{Body, full};
use crate::bridge::App;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bytes::Bytes;
use http::{HeaderMap, Method, Request, Response, header::*};
use percent_encoding::percent_decode_str;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{borrow::Cow, env};
use trace7_database::auth::{Probe, Snapshot};

#[cfg(test)]
mod tests;

const GUEST: &str = "__Host-trace7-guest";
const FLOW: &str = "__Host-trace7-google-flow";
const PROOF: &str = "__Host-trace7-google-proof";

pub(super) struct Policy {
    public: bool,
    google: bool,
    signed_out: Bytes,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SignedOut {
    user: (),
    #[serde(skip_serializing_if = "Option::is_none")]
    registration: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email_verification: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    google_login: Option<bool>,
}

pub(super) enum Dispatch {
    Reply(Response<Body>),
    Forward(Access),
}

// This record is created only from trusted transport state. No values from
// request JSON, forwarded headers or URL parameters are copied into it.
#[derive(Serialize)]
pub(super) struct Access {
    #[serde(skip_serializing_if = "Option::is_none")]
    operation: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    guest: Option<String>,
    #[serde(skip)]
    pub(super) cookie: String,
}

fn json(status: u16, body: impl Into<Bytes>) -> Response<Body> {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "application/json")
        .body(full(body))
        .unwrap()
}

fn error(status: u16, message: &str) -> Dispatch {
    Dispatch::Reply(json(
        status,
        serde_json::json!({"error":message}).to_string(),
    ))
}

fn cookie_header(headers: &HeaderMap) -> Cow<'_, str> {
    let mut values = headers.get_all(COOKIE).iter();
    let Some(first) = values.next() else {
        return Cow::Borrowed("");
    };
    let mut raw = String::from_utf8_lossy(first.as_bytes());
    for next in values {
        raw.to_mut().push_str("; ");
        raw.to_mut()
            .push_str(&String::from_utf8_lossy(next.as_bytes()));
    }
    raw
}

// Match String.trim() and count duplicates before checking the value. A
// second malformed cookie with the same name also invalidates the first.
fn unique<'a>(raw: &'a str, name: &str) -> Option<&'a str> {
    let mut found = None;
    for item in raw.split(';') {
        let item =
            item.trim_matches(|c: char| c == '\u{feff}' || c.is_whitespace() && c != '\u{85}');
        if let Some(value) = item.strip_prefix(name).and_then(|s| s.strip_prefix('='))
            && found.replace(value).is_some()
        {
            return None;
        }
    }
    found
}

fn token<'a>(raw: &'a str, name: &str) -> Option<&'a str> {
    unique(raw, name).filter(|s| {
        s.len() == 43
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

fn hash(origin: Option<&str>, guest: bool, token: &str) -> String {
    let mut hash = Sha256::new();
    if guest {
        hash.update(b"guest\0");
    }
    if let Some(origin) = origin {
        hash.update(origin);
        hash.update([0]);
    }
    hash.update(token);
    format!("{:x}", hash.finalize())
}

// Keep equivalent to server/accounts/operations.ts. Return only constants,
// including for POSTs, so an unknown path cannot become an operation name.
fn operation(method: &Method, path: &str) -> Option<&'static str> {
    match (method, path) {
        (&Method::GET, "/api/account") => Some("account"),
        (&Method::GET, "/api/account/google/start") => Some("google_start"),
        (&Method::GET, "/api/account/google/callback") => Some("google_callback"),
        (&Method::POST, path) => {
            let name = path.strip_prefix("/api/")?;
            [
                "register",
                "login",
                "email",
                "request-verification",
                "verification-details",
                "display-name",
                "password",
                "logout",
                "logout-all",
                "profile",
                "code",
                "recover",
            ]
            .into_iter()
            .find(|op| *op == name)
        }
        _ => None,
    }
}

fn same_origin_fetch(headers: &HeaderMap) -> bool {
    let mut sites = headers.get_all("sec-fetch-site").iter();
    let Some(site) = sites.next() else {
        return true;
    };
    sites.next().is_none() && matches!(site.as_bytes(), b"" | b"none" | b"same-origin")
}

fn query_has(query: &str, key: &[u8]) -> bool {
    // Only the presence of a key matters, even when it has no value. The
    // worker reads URLSearchParams(req.url.split('?')[1]).
    query
        .split('?')
        .next()
        .unwrap_or_default()
        .split('&')
        .any(|pair| {
            let name = pair.split_once('=').map_or(pair, |(k, _)| k);
            percent_decode_str(name).eq(key.iter().copied())
        })
}

impl Policy {
    pub(super) fn new(public: bool) -> Self {
        // Startup waits for the worker to validate the complete Google and
        // mail provider configuration. Only availability is needed here.
        let enabled = |name| env::var_os(name).is_some_and(|v| !v.is_empty());
        let registration = env::var("PUBLIC_REGISTRATION").as_deref() == Ok("1");
        Self::configured(
            public,
            registration,
            enabled("EMAIL_FROM"),
            enabled("GOOGLE_CLIENT_ID"),
        )
    }

    fn configured(public: bool, registration: bool, email: bool, google: bool) -> Self {
        let signed_out = SignedOut {
            user: (),
            registration: public.then_some(registration),
            email_verification: email.then_some(true),
            google_login: google.then_some(true),
        };
        Self {
            public,
            google,
            signed_out: serde_json::to_vec(&signed_out).unwrap().into(),
        }
    }

    fn credentials(&self, raw: &str, origin: &str, operation: Option<&'static str>) -> Access {
        let name = if self.public {
            "__Host-netrunner"
        } else {
            "netrunner"
        };
        let session = token(raw, name);
        let guest = if self.public { token(raw, GUEST) } else { None };
        let mut cookie = String::new();
        let mut keep = |name: &str, value: Option<&str>| {
            if let Some(value) = value {
                if !cookie.is_empty() {
                    cookie.push_str("; ");
                }
                cookie.push_str(name);
                cookie.push('=');
                cookie.push_str(value);
            }
        };
        // Only account renewal and sign-out need to reissue existing raw
        // cookies. A socket, even for a signed-in user, gets only digests.
        if operation == Some("account") {
            keep(name, session);
        }
        if matches!(operation, Some("account" | "logout" | "logout-all")) {
            keep(GUEST, guest);
        }
        if self.google && !matches!(operation, None | Some("google_start")) {
            let key = if operation == Some("google_callback") {
                FLOW
            } else {
                PROOF
            };
            keep(key, unique(raw, key));
        }
        Access {
            operation,
            session: session.map(|s| hash(self.public.then_some(origin), false, s)),
            guest: guest.map(|s| hash(Some(origin), true, s)),
            cookie,
        }
    }

    pub(super) fn socket(&self, headers: &HeaderMap, origin: &str) -> Access {
        self.credentials(&cookie_header(headers), origin, None)
    }

    fn bootstrap(&self, existing: Option<&str>) -> Response<Body> {
        let mut response = json(200, self.signed_out.clone());
        if self.public {
            let token = match existing {
                Some(value) => Cow::Borrowed(value),
                None => {
                    let mut value = [0; 32];
                    if getrandom::fill(&mut value).is_err() {
                        return json(
                            500,
                            r#"{"error":"Unable to update the account. Please retry."}"#,
                        );
                    }
                    Cow::Owned(URL_SAFE_NO_PAD.encode(value))
                }
            };
            let header = format!(
                "{GUEST}={token}; Path=/; SameSite=Strict; HttpOnly; Max-Age=31536000; Secure"
            );
            response
                .headers_mut()
                .insert(SET_COOKIE, header.parse().unwrap());
        }
        response
    }

    pub(super) async fn lookup(
        &self,
        app: &App,
        access: &Access,
        query: &str,
    ) -> Option<Response<Body>> {
        if access.operation != Some("account") {
            return None;
        }
        let probe = match access.session.as_deref() {
            Some(session) if query_has(query, b"refresh") => Probe::Identity {
                session,
                passive: query_has(query, b"passive"),
            },
            // An OAuth proof may add email and account-link details.
            None if unique(&access.cookie, PROOF).is_none() => {
                Probe::Guest(access.guest.as_deref()?)
            }
            _ => return None,
        };
        match app.account_snapshot(probe).await? {
            Snapshot::Guest { claimed } => {
                let current = if claimed {
                    None
                } else {
                    token(&access.cookie, GUEST)
                };
                Some(self.bootstrap(current))
            }
            Snapshot::SignedOut => Some(json(200, r#"{"user":null}"#)),
            Snapshot::SignedIn { user, account_id } => {
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Identity {
                    user: String,
                    account_id: String,
                }
                let body = serde_json::to_vec(&Identity { user, account_id }).ok()?;
                Some(json(200, body))
            }
            Snapshot::Renew => None,
        }
    }

    pub(super) fn dispatch<T>(&self, req: &Request<T>, origin: &str) -> Dispatch {
        let op = operation(req.method(), req.uri().path());
        let callback = self.google && op == Some("google_callback");
        if !callback && !same_origin_fetch(req.headers()) {
            return error(403, "Use the same origin to access your account.");
        }
        let Some(op) = op else {
            return error(404, "Unknown operation.");
        };
        if !self.google && matches!(op, "google_callback" | "google_start") {
            return error(404, "Unknown operation.");
        }
        if req.method() == Method::POST && !req.headers().contains_key(ORIGIN) {
            return error(
                403,
                "Accounts require a local connection or the configured HTTPS origin.",
            );
        }
        let raw = cookie_header(req.headers());
        let access = self.credentials(&raw, origin, Some(op));
        match op {
            "account" if access.session.is_none() => {
                if query_has(req.uri().query().unwrap_or_default(), b"refresh") {
                    return Dispatch::Reply(json(200, r#"{"user":null}"#));
                }
                // An existing guest may have been claimed on another replica.
                // Never renew that seat without checking the primary.
                if access.guest.is_none() && !(self.google && unique(&raw, PROOF).is_some()) {
                    return Dispatch::Reply(self.bootstrap(None));
                }
            }
            "profile" | "logout" | "logout-all" | "password" | "code" | "display-name"
                if access.session.is_none() =>
            {
                return error(401, "Your session changed. Sign in again.");
            }
            "email" if !self.google || unique(&raw, PROOF).is_none() => {
                return error(401, "Sign in with Google first.");
            }
            _ => {}
        }
        Dispatch::Forward(access)
    }
}

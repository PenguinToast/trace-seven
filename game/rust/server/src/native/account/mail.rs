//! The signed-in account flow owns verification. The report inbox has
//! its own database queue and may only use the dedicated support address.
//! Transport failures never expose provider errors, URLs or credentials.
pub(in crate::native) mod reports;
mod ses;
#[cfg(test)]
mod tests;

use super::*;
use crate::native::plain;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::OnceLock;

static MAIL: OnceLock<Mailbox> = OnceLock::new();
const UNAVAILABLE: Failure = Failure(503, "Email verification is unavailable on this server.");
const FAILED: Failure = Failure(
    503,
    "Unable to send the verification email. Try again shortly.",
);

const SUBJECT: &str = "Your Trace Seven account";
const SUPPORT: &str = "support@traceseven.net";
const RESEND: &str = "https://api.resend.com/emails";

enum Endpoint {
    Capture(SocketAddrV4),
    Resend(HeaderValue),
    Ses(ses::Signer),
}

pub(super) struct Mailbox {
    client: reqwest::Client,
    endpoint: Endpoint,
    reports: bool,
    sender: String,
}

pub(super) fn enabled() -> bool {
    MAIL.get().is_some()
}

impl Mailbox {
    pub(super) fn new(url: &str, sender: &str) -> std::io::Result<Self> {
        let text = url.strip_suffix('/').unwrap_or(url);
        let address = text
            .strip_prefix("http://")
            .and_then(|s| s.parse::<SocketAddrV4>().ok())
            .filter(|s| {
                *s.ip() == Ipv4Addr::LOCALHOST && s.port() != 0 && text == format!("http://{s}")
            })
            .ok_or_else(|| crate::diagnostic::configuration("Expected a local test mailbox."))?;
        if sender.is_empty() || sender.len() > 320 || sender.chars().any(char::is_control) {
            return Err(crate::diagnostic::configuration(
                "Configure a valid EMAIL_FROM for the test mailbox.",
            ));
        }
        Ok(Self {
            client: outbound::local_capture(Duration::from_secs(8))?,
            endpoint: Endpoint::Capture(address),
            reports: false,
            sender: sender.to_owned(),
        })
    }

    pub(super) async fn request(
        &self,
        mut lease: impl DerefMut<Target = Client>,
        req: &Request,
        body: &Value,
    ) -> Result<Reply> {
        let db = &mut *lease;
        let email = credentials::email(&body["email"])?;
        credentials::limit(db, &format!("send-ip:{}", req.client.network), 10).await?;
        credentials::limit(db, &format!("send-email:{email}"), 3).await?;
        credentials::limit(db, "send-email-global", 100).await?;
        #[cfg(feature = "native-metrics")]
        let transaction = capture::step("db.transaction");
        let tx = db.transaction().await?;
        if signed(&tx, req).await?.is_some() || body.get("user").is_some() {
            return Err(Failure(
                409,
                "Sign out before requesting verification for another account.",
            ));
        }
        let provider = google::identity(req);
        if !registration(req) && provider.is_none() {
            return Err(Failure(403, "Account creation is closed on this server."));
        }
        let subject = provider
            .as_ref()
            .filter(|proof| !proof.authoritative && proof.email == email)
            .map(|proof| proof.subject.as_str());
        let host = &req.client.origin;
        let text = if subject.is_none()
            && tx
                .query_typed_opt(
                    "SELECT 1 FROM accounts WHERE email=$1",
                    &[(&email, Type::TEXT)],
                )
                .await?
                .is_some()
        {
            format!(
                "This email address already belongs to a Trace Seven account. To sign in, visit {host}/."
            )
        } else {
            let token = secret()?;
            let (purpose, action) = if subject.is_some() {
                ("google-email", "continue signing in with Google")
            } else {
                ("verify", "finish creating your account")
            };
            tx.execute("DELETE FROM email_verifications WHERE expires<=now()", &[])
                .await?;
            tx.execute(
                "INSERT INTO email_verifications(token,email,purpose,owner,google_subject,expires)
                 VALUES($1,$2,$3,NULL,$4,now()+interval '30 minutes')",
                &[&digest(&token), &email, &purpose, &subject],
            )
            .await?;
            format!("To {action}, open this link within 30 minutes.\n\n{host}/#{purpose}={token}")
        };
        // Use the same UTC clock as the proof expiry. No external service
        // is contacted while the account transaction is open.
        let timestamp = if matches!(self.endpoint, Endpoint::Ses(_)) {
            Some(tx.query_one(r#"SELECT to_char(clock_timestamp() AT TIME ZONE 'UTC', 'YYYYMMDD"T"HH24MISS"Z"')"#, &[]).await?.try_get::<_,String>(0)?)
        } else {
            None
        };
        #[cfg(feature = "native-metrics")]
        let commit = transaction.child("db.commit");
        tx.commit().await?;
        #[cfg(feature = "native-metrics")]
        drop((commit, transaction));
        // Do not tie up a pooled connection while waiting for mail delivery.
        drop(lease);
        let text = format!("{text}\n\nIf you did not request this message, you can ignore it.");
        #[cfg(feature = "native-metrics")]
        let _timing = capture::step("auth.send_email");
        self.verify_once(&email, &text, timestamp.as_deref(), async |request| {
            self.client.execute(request).await.ok()
        })
        .await
        .map_err(|_| FAILED)?;
        Ok(reply(200, json!({"verificationSent":true})))
    }

    async fn verify_once(
        &self,
        email: &str,
        text: &str,
        timestamp: Option<&str>,
        transmit: impl AsyncFnOnce(reqwest::Request) -> Option<reqwest::Response>,
    ) -> std::result::Result<(), DeliveryError> {
        let receipt = matches!(self.endpoint, Endpoint::Ses(_)).then_some("MessageId");
        deliver(self.verification(email, text, timestamp), receipt, transmit).await
    }

    fn verification(
        &self,
        email: &str,
        text: &str,
        timestamp: Option<&str>,
    ) -> Option<reqwest::Request> {
        match &self.endpoint {
            Endpoint::Ses(signer) => {
                signer.request(&self.client, &self.sender, email, text, timestamp?)
            }
            _ => self.resend(
                &json!({"from":self.sender,"to":[email],"subject":SUBJECT,"text":text}),
                None,
            ),
        }
    }

    fn resend(&self, body: &Value, idempotency: Option<&str>) -> Option<reqwest::Request> {
        let mut request = match &self.endpoint {
            Endpoint::Capture(address) => self.client.post(format!("http://{address}/")),
            Endpoint::Resend(auth) => self.client.post(RESEND).header(AUTHORIZATION, auth.clone()),
            Endpoint::Ses(_) => return None,
        };
        if let Some(id) = idempotency {
            request = request.header("Idempotency-Key", id);
        }
        request.json(body).build().ok()
    }
}

/// A provider's reply can contain a private message, URL or credential.
/// Preserve the HTTP status for the durable retry policy and nothing else.
#[derive(Debug, PartialEq, Eq)]
enum DeliveryError {
    Invalid,
    Status(u16),
    Uncertain,
}

async fn deliver(
    request: Option<reqwest::Request>,
    expected: Option<&str>,
    transmit: impl AsyncFnOnce(reqwest::Request) -> Option<reqwest::Response>,
) -> std::result::Result<(), DeliveryError> {
    let request = request.ok_or(DeliveryError::Invalid)?;
    let response = transmit(request).await.ok_or(DeliveryError::Uncertain)?;
    if !response.status().is_success() {
        return Err(DeliveryError::Status(response.status().as_u16()));
    }
    if let Some(field) = expected
        && !receipt(response, field).await
    {
        return Err(DeliveryError::Uncertain);
    }
    Ok(())
}

// Bound provider-controlled success responses. A malformed receipt must
// not be logged, treated as success or trigger an account-mail retry.
async fn receipt(mut response: reqwest::Response, field: &str) -> bool {
    let mut data = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(bytes)) if data.len() + bytes.len() <= 16 * 1024 => {
                data.extend_from_slice(&bytes)
            }
            Ok(None) => {
                return serde_json::from_slice::<Value>(&data)
                    .is_ok_and(|v| v[field].as_str().is_some_and(|s| !s.is_empty()));
            }
            _ => return false,
        }
    }
}

pub(super) async fn request(
    db: impl DerefMut<Target = Client>,
    req: &Request,
    body: &Value,
) -> Result<Reply> {
    MAIL.get().ok_or(UNAVAILABLE)?.request(db, req, body).await
}

fn valid_sender(sender: &str) -> bool {
    let address = if let Some((display, mailbox)) = sender.split_once(" <") {
        if display.is_empty() || display.contains(['<', '>']) {
            return false;
        }
        let Some(address) = mailbox.strip_suffix('>') else {
            return false;
        };
        address
    } else {
        sender
    };
    plain(sender, 320, false) && credentials::email(&json!(address)).is_ok()
}

fn parse(get: impl Fn(&str) -> io::Result<Option<String>>) -> io::Result<Option<Mailbox>> {
    let provider = get("EMAIL_PROVIDER")?;
    let sender = get("EMAIL_FROM")?.unwrap_or_default();
    let support = get("BUG_REPORT_EMAIL")?.unwrap_or_default();
    let capture = get("TEST_MAIL_CAPTURE")?;
    let reports = !support.is_empty();
    if reports && support != SUPPORT {
        return Err(crate::diagnostic::configuration(
            "BUG_REPORT_EMAIL must be support@traceseven.net when set.",
        ));
    }
    let endpoint = match provider.as_deref().unwrap_or("resend") {
        "resend" => {
            let key = get("RESEND_API_KEY")?.unwrap_or_default();
            if capture.is_none()
                && provider.is_none()
                && !reports
                && key.is_empty()
                && sender.is_empty()
            {
                return Ok(None);
            }
            if reports {
                let base = key.trim_end_matches('=');
                if base.is_empty()
                    || !base
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_.~+/-".contains(&c))
                    || !valid_sender(&sender)
                {
                    return Err(crate::diagnostic::configuration(
                        "Bug report email requires a Resend sender and API key.",
                    ));
                }
            }
            // Capture never inherits a production bearer token, receives
            // redirects, or accepts requests from an externally hosted game.
            if let Some(url) = capture {
                if get("PUBLIC_ORIGIN")?.is_some_and(|s| !s.is_empty()) {
                    return Err(crate::diagnostic::configuration(
                        "TEST_MAIL_CAPTURE requires local hosting.",
                    ));
                }
                let mut mail = Mailbox::new(&url, &sender)?;
                mail.reports = reports;
                return Ok(Some(mail));
            }
            if sender.is_empty() || !plain(&sender, 320, false) || key.is_empty() {
                return Err(crate::diagnostic::configuration(
                    "Configure RESEND_API_KEY and EMAIL_FROM together.",
                ));
            }
            let mut auth = HeaderValue::from_str(&format!("Bearer {key}"))
                .map_err(|_| crate::diagnostic::configuration("Invalid Resend credentials."))?;
            auth.set_sensitive(true);
            Endpoint::Resend(auth)
        }
        "ses" => {
            if reports || capture.is_some() {
                return Err(crate::diagnostic::configuration(
                    "Support and test mail require the Resend format.",
                ));
            }
            Endpoint::Ses(ses::Signer::new(&sender, get)?)
        }
        _ => {
            return Err(crate::diagnostic::configuration(
                "Unsupported EMAIL_PROVIDER.",
            ));
        }
    };
    Ok(Some(Mailbox {
        client: outbound::https(Duration::from_secs(8))?,
        endpoint,
        reports,
        sender,
    }))
}

pub(super) fn configure() -> io::Result<()> {
    if let Some(mail) = parse(outbound::setting)? {
        MAIL.set(mail)
            .map_err(|_| crate::diagnostic::configuration("Mailbox already configured."))?;
    }
    Ok(())
}

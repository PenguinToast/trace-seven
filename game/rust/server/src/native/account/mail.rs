//! Development mailbox, matching the explicit TEST_MAIL_CAPTURE transport.
//! Only a literal IPv4 loopback endpoint is permitted. No production API
//! credentials, proxy discovery, redirects or retries cross this boundary.
use super::*;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::OnceLock;

static MAIL: OnceLock<Mailbox> = OnceLock::new();
const UNAVAILABLE: Failure = Failure(503, "Email verification is unavailable on this server.");
const FAILED: Failure = Failure(
    503,
    "Unable to send the verification email. Try again shortly.",
);

pub(super) struct Mailbox {
    client: reqwest::Client,
    address: SocketAddrV4,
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
            .ok_or_else(|| std::io::Error::other("Expected a local test mailbox."))?;
        if sender.is_empty() || sender.len() > 320 || sender.chars().any(char::is_control) {
            return Err(std::io::Error::other(
                "Configure a valid EMAIL_FROM for the test mailbox.",
            ));
        }
        Ok(Self {
            client: provider_client(false)?,
            address,
            sender: sender.to_owned(),
        })
    }

    pub(super) async fn request(
        &self,
        db: &mut Client,
        req: &Request,
        body: &Value,
    ) -> Result<Reply> {
        let email = credentials::email(&body["email"])?;
        credentials::limit(db, &format!("send-ip:{}", req.client.network), 10).await?;
        credentials::limit(db, &format!("send-email:{email}"), 3).await?;
        credentials::limit(db, "send-email-global", 100).await?;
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
        tx.commit().await?;
        let response = self
            .client
            .post(format!("http://{}/", self.address))
            .timeout(Duration::from_secs(8))
            .json(&json!({
                "from":self.sender,"to":[email],"subject":"Your Trace Seven account",
                "text":format!("{text}\n\nIf you did not request this message, you can ignore it.")
            }))
            .send()
            .await
            .map_err(|_| FAILED)?;
        if !response.status().is_success() {
            return Err(FAILED);
        }
        Ok(reply(200, json!({"verificationSent":true})))
    }
}

pub(super) async fn request(db: &mut Client, req: &Request, body: &Value) -> Result<Reply> {
    MAIL.get().ok_or(UNAVAILABLE)?.request(db, req, body).await
}

pub(super) fn configure() -> std::io::Result<()> {
    let Some(url) = std::env::var_os("TEST_MAIL_CAPTURE") else {
        if ["EMAIL_FROM", "RESEND_API_KEY", "EMAIL_PROVIDER"]
            .iter()
            .any(|key| std::env::var_os(key).is_some_and(|v| !v.is_empty()))
        {
            return Err(std::io::Error::other(
                "Native development mail requires a loopback TEST_MAIL_CAPTURE.",
            ));
        }
        return Ok(());
    };
    let mail = Mailbox::new(
        url.to_str().unwrap_or_default(),
        &std::env::var("EMAIL_FROM").unwrap_or_default(),
    )?;
    MAIL.set(mail)
        .map_err(|_| std::io::Error::other("Mailbox already configured."))
}

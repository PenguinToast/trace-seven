//! The only AWS request this transport can sign is an SES v2 SendEmail
//! POST to the configured region. Use only explicit SES credentials and
//! sign the exact bytes that reqwest will transmit.
use super::{SUBJECT, plain};
use hmac::{Hmac, Mac};
use reqwest::{
    Client, Request,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io;

const HOST: &str = "email.us-west-2.amazonaws.com";
const PATH: &str = "/v2/email/outbound-emails";
const REGION: &str = "us-west-2";
const SERVICE: &str = "ses";
const SIGNATURE: &str = "AWS4-HMAC-SHA256";

pub(super) struct Signer {
    access: String,
    secret: String,
    session: Option<String>,
    configuration: Option<String>,
}

fn hmac(key: &[u8], text: &str) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC key");
    mac.update(text.as_bytes());
    mac.finalize().into_bytes().into()
}

fn credential(value: &str) -> Option<HeaderValue> {
    let mut header = HeaderValue::from_str(value).ok()?;
    header.set_sensitive(true);
    Some(header)
}

impl Signer {
    pub(super) fn new(
        sender: &str,
        get: impl Fn(&str) -> io::Result<Option<String>>,
    ) -> io::Result<Self> {
        let access = get("SES_ACCESS_KEY_ID")?.unwrap_or_default();
        let secret = get("SES_SECRET_ACCESS_KEY")?.unwrap_or_default();
        if get("SES_REGION")?.as_deref() != Some(REGION)
            || sender.is_empty()
            || !plain(sender, 320, false)
            || access.is_empty()
            || !access.bytes().all(|c| c.is_ascii_alphanumeric())
            || secret.is_empty()
        {
            return Err(crate::diagnostic::configuration(
                "SES requires SES_REGION=us-west-2, SES_ACCESS_KEY_ID, SES_SECRET_ACCESS_KEY and EMAIL_FROM.",
            ));
        }
        let session = get("SES_SESSION_TOKEN")?.filter(|s| !s.is_empty());
        if session
            .as_ref()
            .is_some_and(|token| !token.bytes().all(|b| b.is_ascii_graphic()))
        {
            return Err(crate::diagnostic::configuration(
                "Invalid SES_SESSION_TOKEN.",
            ));
        }
        let configuration = get("SES_CONFIGURATION_SET")?;
        if configuration.as_ref().is_some_and(|name| {
            !(1..=64).contains(&name.len())
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        }) {
            return Err(crate::diagnostic::configuration(
                "Invalid SES_CONFIGURATION_SET.",
            ));
        }
        Ok(Self {
            access,
            secret,
            session,
            configuration,
        })
    }

    pub(super) fn request(
        &self,
        client: &Client,
        from: &str,
        email: &str,
        text: &str,
        timestamp: &str,
    ) -> Option<Request> {
        let mut body = json!({
            "FromEmailAddress":from,"Destination":{"ToAddresses":[email]},
            "Content":{"Simple":{"Subject":{"Data":SUBJECT,"Charset":"UTF-8"},
                                "Body":{"Text":{"Data":text,"Charset":"UTF-8"}}}}
        });
        if let Some(set) = &self.configuration {
            body["ConfigurationSetName"] = set.as_str().into();
        }
        let body = serde_json::to_vec(&body).ok()?;
        let mut req = client
            .post(format!("https://{HOST}{PATH}"))
            .header(CONTENT_TYPE, "application/json")
            .header("x-amz-date", timestamp);
        let mut headers =
            format!("content-type:application/json\nhost:{HOST}\nx-amz-date:{timestamp}\n");
        let mut names = "content-type;host;x-amz-date".to_string();
        if let Some(token) = &self.session {
            req = req.header("x-amz-security-token", credential(token)?);
            headers.push_str(&format!("x-amz-security-token:{token}\n"));
            names.push_str(";x-amz-security-token");
        }
        let date = timestamp.get(..8)?;
        let scope = format!("{date}/{REGION}/{SERVICE}/aws4_request");
        let canonical = format!(
            "POST\n{PATH}\n\n{headers}\n{names}\n{:x}",
            Sha256::digest(&body)
        );
        let sign = format!(
            "{SIGNATURE}\n{timestamp}\n{scope}\n{:x}",
            Sha256::digest(canonical)
        );
        let mut key = hmac(format!("AWS4{}", self.secret).as_bytes(), date);
        for field in [REGION, SERVICE, "aws4_request"] {
            key = hmac(&key, field);
        }
        let mut mac = Hmac::<Sha256>::new_from_slice(&key).ok()?;
        mac.update(sign.as_bytes());
        let authorization = credential(&format!(
            "{SIGNATURE} Credential={}/{scope}, SignedHeaders={names}, Signature={:x}",
            self.access,
            mac.finalize().into_bytes()
        ))?;
        req.header(AUTHORIZATION, authorization)
            .body(body)
            .build()
            .ok()
    }
}

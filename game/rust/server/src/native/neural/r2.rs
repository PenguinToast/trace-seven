//! The only allowed origin is this account's private serving bucket.
//! No user, manifest or redirect can choose an origin or an arbitrary key.
use super::super::outbound;
use hmac::{Hmac, Mac};
use reqwest::{Client, StatusCode, header::HeaderValue};
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime};

pub(super) struct Bucket {
    client: Client,
    host: String,
    key: String,
    secret: String,
}

fn host(endpoint: &str) -> Option<String> {
    let host = endpoint
        .strip_prefix("https://")?
        .strip_suffix("/trace7-neural")?;
    let account = host.strip_suffix(".r2.cloudflarestorage.com")?;
    (account.len() == 32 && account.bytes().all(|b| b.is_ascii_hexdigit())).then(|| host.to_owned())
}

fn sign(key: &[u8], text: &str) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC key");
    mac.update(text.as_bytes());
    mac.finalize().into_bytes().into()
}

fn timestamp(now: SystemTime) -> String {
    // httpdate always formats two-digit days and a four-digit year in UTC.
    let utc = httpdate::fmt_http_date(now);
    let month = "JanFebMarAprMayJunJulAugSepOctNovDec"
        .find(&utc[8..11])
        .unwrap()
        / 3
        + 1;
    format!(
        "{}{:02}{}T{}{}{}Z",
        &utc[12..16],
        month,
        &utc[5..7],
        &utc[17..19],
        &utc[20..22],
        &utc[23..25]
    )
}

const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

impl Bucket {
    pub(super) fn configured(endpoint: &str) -> Option<Self> {
        let key = outbound::setting("TRACE7_NEURAL_R2_ACCESS_KEY_ID").ok()??;
        let secret = outbound::setting("TRACE7_NEURAL_R2_SECRET_ACCESS_KEY").ok()??;
        if key.is_empty() || secret.is_empty() {
            return None;
        }
        Some(Self {
            client: outbound::https(Duration::from_secs(45)).ok()?,
            host: host(endpoint)?,
            key,
            secret,
        })
    }

    fn authorization(&self, path: &str, date: &str) -> Option<HeaderValue> {
        let day = &date[..8];
        let scope = format!("{day}/auto/s3/aws4_request");
        let signed = "host;x-amz-content-sha256;x-amz-date";
        let request = format!(
            "GET\n{path}\n\nhost:{}\nx-amz-content-sha256:{EMPTY}\nx-amz-date:{date}\n\n{signed}\n{EMPTY}",
            self.host
        );
        let text = format!(
            "AWS4-HMAC-SHA256\n{date}\n{scope}\n{:x}",
            Sha256::digest(request)
        );
        let mut key = sign(format!("AWS4{}", self.secret).as_bytes(), day);
        for part in ["auto", "s3", "aws4_request"] {
            key = sign(&key, part);
        }
        let signature: String = sign(&key, &text)
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect();
        let mut value = HeaderValue::from_str(&format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed}, Signature={signature}",
            self.key
        ))
        .ok()?;
        value.set_sensitive(true);
        Some(value)
    }

    pub(super) async fn read(&self, file: &str, limit: usize) -> Option<Vec<u8>> {
        let path = format!("/trace7-neural/v1/{file}");
        let date = timestamp(SystemTime::now());
        let mut response = self
            .client
            .get(format!("https://{}{path}", self.host))
            .header("authorization", self.authorization(&path, &date)?)
            .header("x-amz-date", date)
            .header("x-amz-content-sha256", EMPTY)
            .send()
            .await
            .ok()?;
        if response.status() != StatusCode::OK || response.content_length()? > limit as u64 {
            return None;
        }
        let mut bytes = Vec::with_capacity(response.content_length()? as usize);
        while let Some(chunk) = response.chunk().await.ok()? {
            if chunk.len() > limit - bytes.len() {
                return None;
            }
            bytes.extend_from_slice(&chunk);
        }
        Some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signs_the_same_path_style_request_as_the_publisher() {
        // Reference from botocore S3SigV4Auth, with synthetic credentials.
        let bucket = Bucket {
            host: "11111111111111111111111111111111.r2.cloudflarestorage.com".to_owned(),
            key: "fixture".to_owned(),
            secret: "test-case".to_owned(),
            client: Client::new(),
        };
        let auth = bucket
            .authorization("/trace7-neural/v1/latest.json", "20261227T052143Z")
            .unwrap();
        assert!(auth.is_sensitive());
        assert!(auth.to_str().unwrap().ends_with(
            "Signature=a711afd7b76b2557b3dcf6bc2171f226d90902eefcc5930fdafe2993ce135304"
        ));
    }
    #[test]
    fn accepts_only_serving_bucket_and_formats_utc() {
        let root =
            "https://11111111111111111111111111111111.r2.cloudflarestorage.com/trace7-neural";
        assert!(host(root).is_some());
        for invalid in [
            root.replace("https:", "http:"),
            root.replace("1111", "user@"),
            root.replace("r2.", "r2.invalid."),
            format!("{root}/../other"),
            format!("{root}?key=evil"),
        ] {
            assert!(host(&invalid).is_none());
        }
        assert_eq!(timestamp(SystemTime::UNIX_EPOCH), "19700101T000000Z");
    }
}

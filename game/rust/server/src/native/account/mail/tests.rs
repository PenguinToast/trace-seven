//! Offline request fixtures only. Never inspect process credentials, submit
//! a message, or resolve the production hosts during these tests.
use super::*;

pub(super) fn options(pairs: &[(&str, &str)]) -> io::Result<Option<Mailbox>> {
    parse(|key| {
        Ok(pairs
            .iter()
            .rev()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string()))
    })
}

const FROM: &str = "Trace Seven <accounts@example.org>";
const SESSION: &str = "test-session";

#[tokio::test]
async fn ses_signs_the_exact_post_body_and_selected_headers() {
    // Independent HMAC fixtures for the UTC instant below using the
    // canonical request in tests/server/mailTransport.test.ts.
    for (temporary, expected) in [
        (
            true,
            "e72a55fdfe111db15d37fdb2cbc52a3d520cf121610d38f769d42812cde23890",
        ),
        (
            false,
            "5c796bb22a8874c4f86c829f0f759ed350e21a3dad6fa4b63783d4812adef4c7",
        ),
    ] {
        let mut settings = vec![
            ("EMAIL_FROM", FROM),
            ("EMAIL_PROVIDER", "ses"),
            ("SES_REGION", "us-west-2"),
            ("SES_ACCESS_KEY_ID", "EXAMPLE"),
            ("SES_SECRET_ACCESS_KEY", "test-only-signing-key"),
            ("RESEND_API_KEY", "unused"),
        ];
        if temporary {
            settings.extend([
                ("SES_SESSION_TOKEN", SESSION),
                ("SES_CONFIGURATION_SET", "trace7-transactional"),
            ]);
        }
        let mail = options(&settings).unwrap().unwrap();
        let request = mail
            .verification(
                "player@example.org",
                "Open https://game.example/#verify=token",
                Some("20261222T011733Z"),
            )
            .unwrap();
        assert_eq!(
            request.url().as_str(),
            "https://email.us-west-2.amazonaws.com/v2/email/outbound-emails"
        );
        assert_eq!(request.method(), "POST");
        let headers = request.headers();
        assert_eq!(headers["x-amz-date"], "20261222T011733Z");
        assert_eq!(headers["content-type"], "application/json");
        let mut names = "content-type;host;x-amz-date".to_string();
        if temporary {
            names.push_str(";x-amz-security-token");
            assert_eq!(headers["x-amz-security-token"], SESSION);
            assert!(headers["x-amz-security-token"].is_sensitive());
        } else {
            assert!(headers.get("x-amz-security-token").is_none());
        }
        assert_eq!(
            headers["authorization"].to_str().unwrap(),
            format!(
                "AWS4-HMAC-SHA256 Credential=EXAMPLE/20261222/us-west-2/ses/aws4_request, SignedHeaders={names}, Signature={expected}"
            )
        );
        assert!(headers["authorization"].is_sensitive());
        let data: Value =
            serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
        let mut expected = json!({
            "FromEmailAddress":FROM,
            "Destination":{"ToAddresses":["player@example.org"]},
            "Content":{"Simple":{
                "Subject":{"Data":"Your Trace Seven account","Charset":"UTF-8"},
                "Body":{"Text":{"Data":"Open https://game.example/#verify=token","Charset":"UTF-8"}}
            }}
        });
        if temporary {
            expected["ConfigurationSetName"] = "trace7-transactional".into();
        }
        assert_eq!(data, expected);
    }
}

#[tokio::test]
async fn support_requires_fixed_resend_routing_and_capture_never_receives_secrets() {
    assert!(
        !options(&[("EMAIL_FROM", FROM), ("RESEND_API_KEY", "test-only")])
            .unwrap()
            .unwrap()
            .reports
    );
    let mut settings = vec![
        ("EMAIL_FROM", FROM),
        ("BUG_REPORT_EMAIL", SUPPORT),
        ("RESEND_API_KEY", "test-only"),
    ];
    let mail = options(&settings).unwrap().unwrap();
    assert!(mail.reports);
    let req = mail
        .verification("player@example.org", "test only", None)
        .unwrap();
    assert_eq!(req.url().as_str(), RESEND);
    assert_eq!(req.headers()["authorization"], "Bearer test-only");
    assert!(req.headers()["authorization"].is_sensitive());
    assert!(req.headers().get("idempotency-key").is_none());
    for invalid in [
        ("RESEND_API_KEY", "bad\r\nheader"),
        ("BUG_REPORT_EMAIL", "private@example.org"),
        ("EMAIL_PROVIDER", "ses"),
        ("EMAIL_FROM", "untrusted\r\nheader <bad@example.org>"),
    ] {
        settings.push(invalid);
        assert!(options(&settings).is_err());
        settings.pop();
    }
    settings.push(("TEST_MAIL_CAPTURE", "http://127.0.0.1:8080"));
    let mail = options(&settings).unwrap().unwrap();
    let req = mail
        .verification("player@example.org", "test only", None)
        .unwrap();
    assert_eq!(req.url().as_str(), "http://127.0.0.1:8080/");
    assert!(req.headers().get("authorization").is_none());
    settings.push(("PUBLIC_ORIGIN", "https://example.org"));
    assert!(options(&settings).is_err());
}

#[test]
fn no_implicit_aws_credentials_region_or_fallback() {
    assert!(options(&[]).unwrap().is_none());
    let mut settings = vec![
        ("AWS_ACCESS_KEY_ID", "ambient"),
        ("AWS_SECRET_ACCESS_KEY", "ambient"),
    ];
    assert!(options(&settings).unwrap().is_none());
    settings.extend([
        ("EMAIL_PROVIDER", "ses"),
        ("EMAIL_FROM", FROM),
        ("SES_REGION", "us-west-2"),
        ("RESEND_API_KEY", "unused"),
    ]);
    assert!(options(&settings).is_err());
    settings.extend([
        ("SES_ACCESS_KEY_ID", "EXAMPLE"),
        ("SES_SECRET_ACCESS_KEY", "test-only"),
    ]);
    for invalid in [
        ("EMAIL_PROVIDER", "typo"),
        ("SES_REGION", "us-west-2.example.org"),
        ("SES_CONFIGURATION_SET", "example/subpath"),
    ] {
        settings.push(invalid);
        assert!(options(&settings).is_err());
        settings.pop();
    }
}

#[tokio::test]
async fn only_an_explicit_ses_selection_can_use_the_regional_endpoint() {
    let mut settings = vec![
        ("EMAIL_FROM", FROM),
        ("SES_REGION", "us-west-2"),
        ("SES_ACCESS_KEY_ID", "EXAMPLE"),
        ("SES_SECRET_ACCESS_KEY", "test-only-signing-key"),
        ("RESEND_API_KEY", "test-resend"),
    ];
    let mail = options(&settings).unwrap().unwrap();
    mail.verify_once("player@example.org", "message", None, async |r| {
        assert_eq!(r.url().as_str(), "https://api.resend.com/emails");
        assert_eq!(r.headers()["authorization"], "Bearer test-resend");
        Some(hyper::Response::new(br#"{"id":"accepted"}"#.to_vec()).into())
    })
    .await
    .unwrap();
    settings.push(("EMAIL_PROVIDER", "ses"));
    let mail = options(&settings).unwrap().unwrap();
    for (status, body) in [
        (429, "busy"),
        (200, "{}"),
        (0, "timeout"),
        (307, "redirect"),
    ] {
        let mut attempts = 0;
        let result = mail
            .verify_once(
                "player@example.org",
                "message",
                Some("20261222T011733Z"),
                async |r| {
                    attempts += 1;
                    assert_eq!(
                        r.url().as_str(),
                        "https://email.us-west-2.amazonaws.com/v2/email/outbound-emails"
                    );
                    (status != 0).then(|| {
                        hyper::Response::builder()
                            .status(status as u16)
                            .body(body.as_bytes().to_vec())
                            .unwrap()
                            .into()
                    })
                },
            )
            .await;
        assert!(result.is_err());
        assert_eq!(attempts, 1);
    }
}

#[tokio::test]
async fn accepting_delivery_requires_a_short_valid_receipt() {
    for bytes in [
        b"{}".to_vec(),
        b"{invalid".to_vec(),
        br#"{"id":""}"#.to_vec(),
        vec![b' '; 16385],
    ] {
        let response = hyper::Response::new(bytes);
        assert!(!receipt(response.into(), "id").await);
    }
    let response = hyper::Response::new(br#"{"MessageId":"accepted"}"#.to_vec());
    assert!(receipt(response.into(), "MessageId").await);
}

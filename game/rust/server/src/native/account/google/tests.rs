use super::super::tests::request;
use super::*;

const ORIGIN: &str = "https://example.test";

fn provider() -> Provider {
    Provider::new(
        "client".to_owned(),
        "secret".to_owned(),
        &URL_SAFE_NO_PAD.encode([17; 32]),
    )
    .unwrap()
}

fn header<'a>(reply: &'a Reply, name: &str) -> &'a str {
    reply
        .headers
        .iter()
        .find_map(|(k, v)| (k == name).then_some(v.as_str()))
        .unwrap()
}

#[tokio::test]
async fn flow_binds_pkce_origin_and_state_before_exchange() {
    let provider = provider();
    let start = provider.start(ORIGIN).unwrap();
    let url = Url::parse(header(&start, "location")).unwrap();
    assert_eq!(
        url.origin().ascii_serialization(),
        "https://accounts.google.com"
    );
    let params = url
        .query_pairs()
        .collect::<std::collections::HashMap<_, _>>();
    let mut req = request("account");
    req.client.origin = ORIGIN.to_owned();
    let cookie = start
        .headers
        .iter()
        .find_map(|(_, v)| v.starts_with(FLOW).then_some(v))
        .unwrap();
    req.headers.insert(
        "cookie".into(),
        cookie.split(';').next().unwrap().to_owned(),
    );
    let flow = provider.open(&req, FLOW).unwrap();
    assert_eq!(params["state"], flow["state"].as_str().unwrap());
    assert_eq!(params["nonce"], flow["nonce"].as_str().unwrap());
    assert_eq!(
        params["code_challenge"],
        URL_SAFE_NO_PAD.encode(Sha256::digest(
            flow["verifier"].as_str().unwrap().as_bytes()
        ))
    );
    assert!(!params.contains_key("client_secret"));
    req.url = format!("{CALLBACK}?state={}&error=access_denied", params["state"]);
    assert_eq!(
        header(&provider.callback(&req).await, "location"),
        "/?signin=google-cancelled"
    );
    req.url.push_str("&state=duplicate");
    assert_eq!(header(&provider.callback(&req).await, "location"), ERROR);
}

#[test]
fn proof_is_signed_for_one_short_lived_purpose() {
    let provider = provider();
    let raw = json!({"sub":"synthetic","email":"mail@example.org","authoritative":false,"jti":secret().unwrap()});
    let mut req = request("account");
    req.client.origin = ORIGIN.to_owned();
    let valid = provider.seal(ORIGIN, PROOF, raw.clone(), 300);
    req.headers
        .insert("cookie".into(), format!("{PROOF}={valid}"));
    assert_eq!(provider.proof(&req).unwrap().subject, "synthetic");
    for bad in [
        format!("{valid}a"),
        provider.seal("https://another.example.test", PROOF, raw.clone(), 300),
        provider.seal(ORIGIN, FLOW, raw.clone(), 300),
        provider.seal(ORIGIN, PROOF, raw, 0),
    ] {
        req.headers
            .insert("cookie".into(), format!("{PROOF}={bad}"));
        assert!(provider.proof(&req).is_none());
    }
    let key = secret().unwrap();
    assert!(Provider::new("client".into(), key.clone(), &key).is_err());
    assert!(Provider::new("client".into(), "secret".into(), "short").is_err());
}

#[test]
fn id_token_claims_distinguish_verified_mail_from_authority() {
    let provider = provider();
    let mut raw = json!({"sub":"synthetic","email":"mail@example.org","aud":"client","azp":"client",
        "nonce":"check","iat":now(),"exp":now()+300,"email_verified":true,"iss":"accounts.google.com"});
    assert_eq!(
        provider.verify_claims(raw.clone(), "check").unwrap()["authoritative"],
        false
    );
    for (field, wrong) in [
        ("aud", json!(["client"])),
        ("azp", json!("other")),
        ("iss", json!("https://example.test")),
        ("nonce", json!("other")),
        ("exp", json!(now())),
        ("iat", json!(now() - 601)),
        ("email_verified", json!("true")),
    ] {
        let mut bad = raw.clone();
        bad[field] = wrong;
        assert!(provider.verify_claims(bad, "check").is_none());
    }
    raw["hd"] = json!("example.org");
    assert_eq!(
        provider.verify_claims(raw, "check").unwrap()["authoritative"],
        true
    );
}

#[tokio::test]
async fn signature_must_match_pinned_key_and_exact_message() {
    // One local test vector. No private key or live provider is needed.
    let provider = provider();
    let key: Key=serde_json::from_value(json!({"kid":"offline","alg":"RS256","kty":"RSA",
        "e":"AQAB","n":"vi20UXOKcVcDhCsSN2EdGRozadwUEwP-7bxBAUQLiljG5LYazCNrEbBrD_BqoGq7yba2etIOzfYdysVojtVcwm_PfB4mIR3i82kDpfLl057NldaqLZ03seT0JW5-yOZdIgpjXHuREFTXNsJbKarf85Qc3s4ZwOlAwlM4rHglL0wDwH83ODB7vq4qyM0IrdX68OnItQjWyIVKt7mWPAn6GOdN9NEabe0VgDwlE4hasuxIbJwjqqw6qTtzHGbb10PZpuOwrdytMk5zzguoEGYdZupn48JX7_zAVi1Uz4ssDsvZzDC5TzKscNMSQKt3EwzPgwKyUpK99RVDUkPEVIJSpw"})).unwrap();
    *provider.keys.lock().await = Some((Instant::now(), vec![key]));
    let signature=URL_SAFE_NO_PAD.decode("K-U3R52xbPUkfNMKDv5HUzElia6uxF3SjwVDPXwK4Wytud6s5vkTSlnpd5hDdnFNDW7rnRvaJarfSD1i68kUdDghY1DYra2EUookakH0depfzhJ1VZgaiWtwjUppZhPfRLSuCr_hOeHG11FiI4hLRYJV5xHK16X9ug-fganRB4UGQ9hYd4w3hFwx3dF7Ee4A1WblBebmZfuR_UTUP6FDiiFmw-2H-_h4uZK7IyoX4vz-Rx0kJTJz3-j6pIYbCra6woFYS9ZVr6JjL8lIjpA-Y0v2l9VvhSsUrQATmPT2PN5-Pp0s3dWenSqaajvxaAieDr5yGYw6pYod-aS1r4Poyg").unwrap();
    let message = b"Trace Seven offline provider signature test";
    assert!(
        provider
            .verify("offline", message, &signature)
            .await
            .is_some()
    );
    assert!(
        provider
            .verify("offline", &message[1..], &signature)
            .await
            .is_none()
    );
}

#[test]
fn provider_setup_requires_a_complete_key_set_and_all_redirect_hosts() {
    let cookie = URL_SAFE_NO_PAD.encode([21; 32]);
    let keys = [
        ("GOOGLE_CLIENT_ID", "sample-app"),
        ("GOOGLE_CLIENT_SECRET", "test-only"),
        ("GOOGLE_COOKIE_SECRET", cookie.as_str()),
    ];
    let provider = |hosts: &[String], skip: Option<usize>| {
        parse(hosts, |name| {
            Ok(keys
                .iter()
                .enumerate()
                .find(|(i, (k, _))| Some(*i) != skip && name == *k)
                .map(|(_, (_, v))| (*v).to_owned()))
        })
    };
    let origins = [ORIGIN.to_owned(), "https://alias.example".to_owned()];
    assert!(parse(&[], |_| Ok(None)).unwrap().is_none());
    assert!(provider(&[], None).is_err());
    assert!(provider(&[ORIGIN.to_owned(), "http://bad.example".into()], None).is_err());
    for i in 0..keys.len() {
        assert!(provider(&origins, Some(i)).is_err());
    }
    let google = provider(&origins, None).unwrap().unwrap();
    for origin in origins {
        let auth = google.start(&origin).unwrap();
        let url = Url::parse(header(&auth, "location")).unwrap();
        assert!(url.query_pairs().any(|(key, value)| key == "redirect_uri" && value == format!("{origin}{CALLBACK}")));
    }
}

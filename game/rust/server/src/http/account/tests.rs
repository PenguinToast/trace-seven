use super::*;
use http_body_util::BodyExt;

const ORIGIN: &str = "https://table.test";

fn public() -> Policy {
    Policy::configured(true, false, true, true)
}

#[test]
fn sessions_keep_the_legacy_hash_while_public_credentials_bind_the_origin_and_purpose() {
    let local = Policy::configured(false, false, false, false);
    let token = "A".repeat(43);
    let mut headers = HeaderMap::new();
    headers.insert(
        COOKIE,
        format!("ignored=private; netrunner={token}; __Host-netrunner={token}; {GUEST}={token}")
            .parse()
            .unwrap(),
    );
    let access = public().socket(&headers, ORIGIN);
    assert_eq!(
        access.session.as_deref(),
        Some("529871d4babb58d46ff1865af0e0f3891aae60cbcda9e2379fc3950bec678c10")
    );
    assert_eq!(
        access.guest.as_deref(),
        Some("0fed91b717925023e8568213e98725719f94b77c7f088c96d91a2439e5696622")
    );
    assert!(access.cookie.is_empty());
    let alias = public().socket(&headers, "https://alias.test");
    assert_ne!(access.session, alias.session);
    assert_ne!(access.guest, alias.guest);
    let access = local.socket(&headers, "http://localhost:4310");
    assert_eq!(
        access.session.as_deref(),
        Some("0f007385b6f9d4b7eeb2748605afe1a984a0a3bfa3f014d09e2a784ce9e5cd1a")
    );
    assert!(access.guest.is_none());
}

#[test]
fn duplicates_and_untrusted_digest_lookalikes_do_not_grant_a_session() {
    let cookie = format!(
        "__Host-netrunner={}; {GUEST}={}",
        "A".repeat(43),
        "B".repeat(43)
    );
    let req = Request::get("/api/account?session=forged")
        .header(COOKIE, cookie)
        .header(COOKIE, format!("__Host-netrunner=bad; {GUEST}=bad"))
        .header("session", "forged")
        .header("guest", "forged")
        .header("client", r#"{"access":{"session":"forged"}}"#)
        .body(())
        .unwrap();
    let access = public().socket(req.headers(), ORIGIN);
    assert!(access.session.is_none() && access.guest.is_none() && access.cookie.is_empty());
    assert_eq!(serde_json::to_string(&access).unwrap(), "{}");
    for name in ["__Host-netrunner", GUEST] {
        assert!(token(&format!("{name}={}", "a".repeat(64)), name).is_none());
        assert!(token(&format!("{name}={}=", "a".repeat(42)), name).is_none());
    }
}

#[test]
fn only_a_configured_callback_can_cross_the_fetch_metadata_boundary() {
    let callback = "/api/account/google/callback";
    let request = |path| {
        Request::get(path)
            .header("sec-fetch-site", "cross-site")
            .body(())
            .unwrap()
    };
    let status = |policy: Policy, req| match policy.dispatch(&req, ORIGIN) {
        Dispatch::Reply(response) => response.status().as_u16(),
        Dispatch::Forward(_) => 0,
    };
    assert_eq!(status(public(), request(callback)), 0);
    assert_eq!(
        status(
            Policy::configured(true, false, false, false),
            request(callback)
        ),
        403
    );
    for path in [
        "/api/account",
        "/api/account/google/start",
        "/api/account/google/callback/",
    ] {
        assert_eq!(status(public(), request(path)), 403);
    }
    assert_eq!(
        status(public(), Request::post("/api/login").body(()).unwrap()),
        403
    );
    assert_eq!(
        status(public(), Request::get("/api/login").body(()).unwrap()),
        404
    );
    assert_eq!(
        status(
            public(),
            Request::post("/api/password")
                .header("origin", ORIGIN)
                .body(())
                .unwrap()
        ),
        401
    );
}

#[tokio::test]
async fn anonymous_refresh_never_sets_a_cookie_and_existing_guests_require_a_claim_check() {
    let fresh = Request::get("/api/account?other=refresh").body(()).unwrap();
    let Dispatch::Reply(first) = public().dispatch(&fresh, ORIGIN) else {
        panic!()
    };
    let header = first.headers()[SET_COOKIE].to_str().unwrap();
    assert!(token(header, GUEST).is_some());
    assert!(header.ends_with("; Path=/; SameSite=Strict; HttpOnly; Max-Age=31536000; Secure"));
    let cookie = header.split(';').next().unwrap().to_string();
    let body = first.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        body,
        r#"{"user":null,"registration":false,"emailVerification":true,"googleLogin":true}"#
    );
    let returning = Request::get("/api/account")
        .header(COOKIE, &cookie)
        .body(())
        .unwrap();
    assert!(matches!(
        public().dispatch(&returning, ORIGIN),
        Dispatch::Forward(_)
    ));
    let refresh = Request::get("/api/account?%72efresh=1")
        .header(COOKIE, &cookie)
        .body(())
        .unwrap();
    let Dispatch::Reply(reply) = public().dispatch(&refresh, ORIGIN) else {
        panic!()
    };
    assert!(!reply.headers().contains_key(SET_COOKIE));
    assert_eq!(
        reply.into_body().collect().await.unwrap().to_bytes(),
        r#"{"user":null}"#
    );
}

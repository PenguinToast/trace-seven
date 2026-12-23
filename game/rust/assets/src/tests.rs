mod release;
use super::*;
use http::Request;
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::fs;
use tempfile::{TempDir, tempdir};

const SITE: &str = "https://table.example";
const ALIAS: &str = "https://play.example";

async fn get(store: &Assets, url: &str, headers: &[(&str, &str)]) -> Response<Body> {
    let mut req = Request::get(url);
    for (key, value) in headers {
        req = req.header(*key, *value);
    }
    store
        .serve(&req.body(()).unwrap().into_parts().0, ALIAS)
        .await
}

async fn bytes(response: Response<Body>) -> Bytes {
    response.into_body().collect().await.unwrap().to_bytes()
}

fn offline() -> (TempDir, String) {
    let dir = tempdir().unwrap();
    let hash = format!("{:x}", Sha256::digest(b"abcdef"));
    let manifest = serde_json::json!({
        "version": 1,
        "assets": [{ "path": "/voice/probe.mp3", "size": 6, "sha256": hash }]
    });
    fs::write(dir.path().join("media-manifest.json"), manifest.to_string()).unwrap();
    (dir, hash)
}

#[tokio::test]
async fn private_routes_have_no_canonical_links_or_indexing_and_connect_only_to_their_origin() {
    let (dir, _) = offline();
    let root = dir.path();
    fs::create_dir_all(root.join("public/pages")).unwrap();
    fs::write(root.join("public/pages/game.html"), "game").unwrap();
    let assets = Assets::open(root, "local", Some(SITE.to_owned())).unwrap();
    for path in [
        "/match/a1/replay/",
        "/multiplayer/rm_4/decks",
        "/puzzles/edit/p",
        "/profile/achievements/heist",
    ] {
        let response = get(&assets, path, &[]).await;
        assert_eq!(response.status(), 200);
        let headers = response.headers();
        assert_eq!(headers["x-robots-tag"], "noindex");
        assert!(!headers.contains_key("link"));
        let csp = headers["content-security-policy"].to_str().unwrap();
        assert!(csp.contains("connect-src 'self' wss://play.example "));
        assert!(!csp.contains(SITE));
    }
    for path in [
        "/match/a1/replay/x",
        "/replay/a%2Fb",
        "/multiplayer//decks",
        "/pages/game.html",
    ] {
        let response = get(&assets, path, &[]).await;
        assert_eq!(response.status(), 404);
        assert_eq!(response.headers()["content-security-policy"], LOCKED);
    }
    let map = bytes(get(&assets, "/sitemap.xml", &[]).await).await;
    let xml = std::str::from_utf8(&map).unwrap();
    assert!(xml.contains("<loc>https://table.example/guides/learn</loc>"));
    assert!(!xml.contains(ALIAS));
}

#[tokio::test]
async fn replacing_the_html_cannot_grant_trust_to_new_inline_content() {
    let (dir, _) = offline();
    let root = dir.path();
    fs::create_dir_all(root.join("public")).unwrap();
    let injected = "unexpected()";
    let file = root.join("public/index.html");
    fs::write(&file, format!("<script>{injected}</script>")).unwrap();
    let assets = Assets::open(root, "local", None).unwrap();
    let response = get(&assets, "/", &[]).await;
    assert_eq!(response.status(), 200);
    let csp = response.headers()["content-security-policy"]
        .to_str()
        .unwrap();
    let trusted = Browser::load();
    assert!(csp.contains(&format!("script-src 'self' 'sha256-{}';", trusted.script)));
    assert!(csp.contains(&format!("style-src 'self' 'sha256-{}';", trusted.style)));
    assert!(!csp.contains("unsafe-inline"));
    assert!(!csp.contains(&base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        Sha256::digest(injected.as_bytes()),
    )));
}

#[tokio::test]
async fn stale_module_never_reuses_immutable_cache_even_with_conditional_retry() {
    let (dir, hash) = offline();
    let root = dir.path();
    fs::create_dir_all(root.join("public/packs")).unwrap();
    let file = root.join("public/packs/pages.js");
    fs::write(&file, "abcdef").unwrap();
    let assets = Assets::open(root, "local", None).unwrap();
    let url = format!("/modules/pages/{hash}.js?retry=1");
    let first = get(&assets, &url, &[]).await;
    assert_eq!(first.headers()["cache-control"], IMMUTABLE);
    assert_eq!(bytes(first).await, b"abcdef"[..]);
    let conditional = [("if-none-match", "*")];
    assert_eq!(get(&assets, &url, &conditional).await.status(), 304);
    assert_eq!(
        get(&assets, &url.replace("retry=1", "retry=01"), &conditional)
            .await
            .status(),
        404
    );
    fs::write(root.join("replacement"), "ghijkl").unwrap();
    fs::rename(root.join("replacement"), &file).unwrap();
    let stale = get(&assets, &url, &conditional).await;
    assert_eq!(stale.status(), 404);
    assert_eq!(stale.headers()["cache-control"], "no-store");
    #[cfg(unix)]
    {
        fs::rename(&file, root.join("secret")).unwrap();
        fs::write(root.join("secret"), "abcdef").unwrap();
        std::os::unix::fs::symlink(root.join("secret"), &file).unwrap();
        assert_eq!(get(&assets, &url, &[]).await.status(), 404);
    }
}

#[tokio::test]
async fn packed_voice_probes_share_validators_but_if_range_requires_a_strong_match() {
    let (dir, hash) = offline();
    let root = dir.path();
    fs::create_dir(root.join("media-objects")).unwrap();
    fs::write(root.join(format!("media-objects/{hash}.mp3")), "abcdef").unwrap();
    let assets = Assets::open(root, "packed", None).unwrap();
    let url = format!("/static/{hash}.mp3");
    let probe = get(&assets, &url, &[("range", "bytes=0-1")]).await;
    assert_eq!(probe.status(), 206);
    assert_eq!(probe.headers()["content-range"], "bytes 0-1/6");
    let etag = probe.headers()["etag"].to_str().unwrap().to_owned();
    assert_eq!(bytes(probe).await, b"ab"[..]);
    let suffix = get(&assets, "/voice/probe.mp3", &[("range", "bytes=-2")]).await;
    assert_eq!(suffix.headers()["etag"], etag);
    assert_eq!(bytes(suffix).await, b"ef"[..]);
    let whole = get(
        &assets,
        &url,
        &[("range", "bytes=0-1"), ("if-range", &etag)],
    )
    .await;
    assert_eq!(bytes(whole).await, b"abcdef"[..]);
    let miss = get(&assets, &url, &[("range", "bytes=6-")]).await;
    assert_eq!(miss.status(), 416);
    assert_eq!(miss.headers()["cache-control"], "no-store");
}

#[tokio::test]
async fn cdn_redirects_require_a_known_digest_and_never_redirect_objects_back_to_themselves() {
    let dir = tempdir().unwrap();
    let db = Connection::open(dir.path().join("media-redirects.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE redirects(path TEXT PRIMARY KEY, digest BLOB NOT NULL);
        INSERT INTO redirects VALUES ('/card.svg', zeroblob(32)), ('/invalid.svg', zeroblob(31));",
    )
    .unwrap();
    drop(db);
    let assets = Assets::open(dir.path(), "r2", Some(SITE.to_owned())).unwrap();
    let redirect = get(&assets, "/card.svg", &[]).await;
    let object = format!("/static/{}.svg", "0".repeat(64));
    assert_eq!(redirect.status(), 307);
    assert_eq!(redirect.headers()["cache-control"], "no-store");
    assert_eq!(redirect.headers()["location"], object);
    assert_eq!(get(&assets, &object, &[]).await.status(), 404);
    assert_eq!(get(&assets, "/unknown.svg", &[]).await.status(), 404);
    assert_eq!(get(&assets, "/invalid.svg", &[]).await.status(), 503);
}

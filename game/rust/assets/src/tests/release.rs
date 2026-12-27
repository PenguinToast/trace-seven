//! tests/media/files.test.ts, run against the same generated browser
//! release and checked-in media served by the native backend.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use regex_lite::Regex;
use std::path::Path;

// Fixed small and full faces from the same physical printing.
const THUMB: &str =
    "/art/objects/76/76e660b1cf1c3c7a0386fbc3d2b7fdc834776768f43e0228dd319ecef2a31fb5.jpg";
const FULL: &str =
    "/art/objects/fa/fab25332bb286e92a2a26b65982d76ad6a343528714b782eaa24add98b39efa1.webp";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}
fn assets() -> Assets {
    Assets::open(root(), "local", Some(SITE.to_string())).unwrap()
}

async fn fetch(
    store: &Assets,
    method: Method,
    url: &str,
    headers: &[(&str, &str)],
) -> Response<Body> {
    let mut req = Request::builder().method(method).uri(url);
    for (key, val) in headers {
        req = req.header(*key, *val);
    }
    store
        .serve(&req.body(()).unwrap().into_parts().0, SITE)
        .await
}
async fn read(store: &Assets, url: &str) -> Response<Body> {
    fetch(store, Method::GET, url, &[]).await
}
async fn text(response: Response<Body>) -> String {
    assert_eq!(response.status(), 200);
    String::from_utf8(bytes(response).await.to_vec()).unwrap()
}
fn header<'a>(r: &'a Response<Body>, key: &str) -> &'a str {
    r.headers()
        .get(key)
        .unwrap_or_else(|| panic!("{key} missing from {:?}", r.headers()))
        .to_str()
        .unwrap()
}
fn csp(r: &Response<Body>) -> &str {
    header(r, "content-security-policy")
}
async fn miss(store: &Assets, url: &str) {
    let r = fetch(store, Method::GET, url, &[("if-none-match", "*")]).await;
    assert_eq!(r.status(), 404, "{url}");
    assert_eq!(header(&r, "cache-control"), "no-store");
    assert!(!r.headers().contains_key("location"));
    assert!(!csp(&r).contains("script-src"));
}
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn allowlisted_routes_never_grant_script_privileges_to_private_or_missing_files() {
    let store = assets();
    for path in [
        "/rules",
        "/voice-auditions.html",
        "/voice/preview.mp3",
        "/game.js.map",
        "/pages/game.html",
        "/guides/unknown",
    ] {
        let r = read(&store, path).await;
        assert_eq!(r.status(), 404, "{path}");
        assert_eq!(header(&r, "cache-control"), "no-store");
        assert_eq!(header(&r, "x-content-type-options"), "nosniff");
        assert!(csp(&r).contains("default-src 'none'"));
    }
    assert_eq!(fetch(&store, Method::POST, "/", &[]).await.status(), 405);
    for path in ["/", "/index.html", "/privacy"] {
        let r = fetch(&store, Method::HEAD, path, &[]).await;
        assert_eq!(r.status(), 200);
        assert_eq!(header(&r, "cross-origin-resource-policy"), "same-origin");
        assert!(csp(&r).contains("frame-ancestors 'none'"));
        if path == "/privacy" {
            assert!(csp(&r).contains("default-src 'none'"));
            assert!(!csp(&r).contains("script-src"));
        } else {
            assert!(csp(&r).contains("script-src 'self'"));
            assert!(!csp(&r).contains("unsafe-inline") && !csp(&r).contains("unsafe-eval"));
            assert_eq!(
                csp(&r)
                    .split_once("connect-src ")
                    .unwrap()
                    .1
                    .split(';')
                    .next()
                    .unwrap(),
                "'self' wss://table.example https://netrunnerdb.com/api/2.0/public/decklist/ https://netrunnerdb.com/api/2.0/public/deck/ https://nrdb.reteki.fun/api/2.0/public/decklist/"
            );
        }
    }
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn only_home_and_distinct_public_guides_are_discoverable_before_connecting() {
    let store = assets();
    let robots = text(read(&store, "/robots.txt").await).await;
    assert!(
        robots
            .lines()
            .any(|s| s == format!("Sitemap: {SITE}/sitemap.xml"))
    );
    let xml = read(&store, "/sitemap.xml").await;
    assert!(header(&xml, "content-type").starts_with("application/xml"));
    let contents = text(xml).await;
    let mut urls: Vec<_> = Regex::new("<loc>([^<]+)</loc>")
        .unwrap()
        .captures_iter(&contents)
        .map(|c| c[1].to_owned())
        .collect();
    urls.sort();
    assert_eq!(
        urls,
        [
            "/",
            "/guides/learn",
            "/guides/multiplayer",
            "/guides/skirmish"
        ]
        .map(|path| format!("{SITE}{path}"))
    );
    let guide = [
        ("/guides/learn", "/#learn"),
        ("/guides/skirmish", "/skirmish"),
        ("/guides/multiplayer", "/multiplayer"),
    ];
    let anchors = Regex::new(r#"<a href="([^"]+)""#).unwrap();
    let script = Regex::new(r#"<script[^>]*src="/static/"#).unwrap();
    let h1 = Regex::new("<h1>([^<]+)</h1>").unwrap();
    let titles = Regex::new("<title>([^<]+)</title>").unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for path in ["/", "/index.html"]
        .into_iter()
        .chain(guide.map(|(p, _)| p))
    {
        let r = read(&store, &format!("{path}?ref=example")).await;
        let canonical = if path == "/index.html" { "/" } else { path };
        assert_eq!(
            header(&r, "link"),
            format!("<{SITE}{canonical}>; rel=\"canonical\"")
        );
        let policy = csp(&r).to_owned();
        let body = text(r).await;
        let title = titles.captures(&body).unwrap()[1].to_string();
        let heading = h1.captures(&body).unwrap()[1].to_string();
        assert!(heading.contains("Netrunner"));
        let links: Vec<_> = anchors
            .captures_iter(&body)
            .map(|c| c[1].to_string())
            .collect();
        if let Some((_, target)) = guide.iter().find(|(p, _)| *p == path) {
            assert_eq!(title, format!("{heading} · Trace Seven"));
            assert!(seen.insert(title));
            assert!(
                body.contains("<meta name=\"description\" content=\"")
                    && !body.contains("description\" content=\"\"")
            );
            assert!(body.contains("href=\"/guides/guide.css?v="));
            assert!(!policy.contains("connect-src"));
            assert!(!script.is_match(&body));
            assert_eq!(links, ["/", target]);
        } else {
            assert_eq!(title, "Trace Seven");
            assert_eq!(links, guide.map(|(p, _)| p));
        }
    }
    for path in [
        "/match/a1",
        "/match/a1/replay",
        "/replay/a1",
        "/multiplayer/room",
        "/multiplayer/room/decks",
        "/profile",
        "/profile/personalize",
        "/profile/achievements",
        "/admin",
        "/history",
        "/puzzles/edit/a1",
        "/puzzles/mine",
    ] {
        let r = read(&store, path).await;
        assert_eq!(r.status(), 200, "{path}");
        assert_eq!(header(&r, "x-robots-tag"), "noindex");
        assert!(!r.headers().contains_key("link"));
    }
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn all_game_deep_links_reload_the_same_pinned_app_shell() {
    let store = assets();
    let home = read(&store, "/").await;
    let shell = text(read(&store, "/skirmish").await).await;
    assert!(shell.contains(r#"<div id="root"><main class="openingGame" role="status">"#));
    for tag in ["style", "script"] {
        let body = shell
            .split_once(&format!("<{tag}>"))
            .unwrap()
            .1
            .split_once(&format!("</{tag}>"))
            .unwrap()
            .0;
        let policy = csp(&home)
            .split_once(&format!("{tag}-src "))
            .unwrap()
            .1
            .split(';')
            .next()
            .unwrap();
        assert!(policy.contains(&format!(
            "'sha256-{}'",
            STANDARD.encode(Sha256::digest(body.as_bytes()))
        )));
    }
    for p in [
        "/campaign",
        "/skirmish",
        "/heist",
        "/heist/safehouse",
        "/puzzles",
        "/multiplayer",
        "/decks",
        "/history",
        "/multiplayer/rm_A-b",
        "/multiplayer/rm_A-b/decks",
        "/profile/personalize",
        "/match/a1",
        "/match/a1/replay",
        "/match/a1/replay/",
        "/replay/a1",
    ] {
        let r = read(&store, &format!("{p}?move=9")).await;
        assert_eq!(r.status(), 200, "{p}");
        assert_eq!(csp(&r), csp(&home));
        assert_eq!(header(&r, "cache-control"), "no-cache");
        assert_eq!(text(r).await, shell);
    }
    for p in [
        "/replay/",
        "/match/a1/decks",
        "/multiplayer//decks",
        "/multiplayer/a1/replay",
        "/match/a1/replay/extra",
        "/replay/a%2Fb",
        &format!("/replay/{}", "a".repeat(81)),
        "/decks/nope",
        "/unknown",
    ] {
        miss(&store, p).await
    }
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn mutable_and_content_addressed_media_preserve_validators_and_security_on_revalidation() {
    let store = assets();
    for path in ["/", "/back-orbit.webp", "/back-koi.webp", THUMB, FULL] {
        let r = read(&store, path).await;
        assert_eq!(r.status(), 200, "{path}");
        let etag = header(&r, "etag").to_owned();
        let policy = csp(&r).to_owned();
        let data = bytes(r).await;
        let hash = digest(&data);
        if path != "/" {
            verify(path, &data, &hash);
        }
        assert_eq!(etag, format!("W/\"{hash}\""));
        let cached = fetch(&store, Method::GET, path, &[("if-none-match", &etag)]).await;
        assert_eq!(cached.status(), 304);
        assert_eq!(
            header(&cached, "cache-control"),
            if path.starts_with("/art/") {
                IMMUTABLE
            } else {
                "no-cache"
            }
        );
        assert_eq!(csp(&cached), policy);
    }
}

fn manifest() -> &'static serde_json::Value {
    use std::sync::OnceLock;
    static ENTRIES: OnceLock<serde_json::Value> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        serde_json::from_slice(&fs::read(root().join("media-manifest.json")).unwrap()).unwrap()
    })
}

fn verify(path: &str, content: &[u8], hash: &str) {
    let entry = manifest()["assets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == path)
        .unwrap_or_else(|| panic!("missing {path}"));
    assert_eq!(entry["size"], content.len(), "{path}");
    assert_eq!(entry["sha256"], hash, "{path}");
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn the_app_shell_binds_the_catalog_before_the_game_and_pins_each_file() {
    let store = assets();
    let body = text(read(&store, "/").await).await;
    let scripts = Regex::new(r#"<script[^>]* src="([^"]+)"[^>]*>"#).unwrap();
    let sheets = Regex::new(r#"<link[^>]* rel="stylesheet"[^>]* href="([^"]+)"[^>]*>"#).unwrap();
    for (name, ext, tags, index) in [
        ("catalog", "js", &scripts, 0),
        ("game", "js", &scripts, 1),
        ("game", "css", &sheets, 0),
    ] {
        let content = fs::read(root().join(format!("public/{name}.{ext}"))).unwrap();
        if name == "game" {
            let r = read(&store, &format!("/game.{ext}")).await;
            assert_eq!(header(&r, "cache-control"), "no-cache");
            assert_eq!(bytes(r).await, content);
        }
        let hash = digest(&content);
        let addr = format!("/static/{hash}.{ext}");
        miss(&store, &format!("{addr}?v=other")).await;
        let links = tags.captures_iter(&body).collect::<Vec<_>>();
        assert_eq!(links.len(), if ext == "js" { 2 } else { 1 });
        assert_eq!(&links[index][1], addr.as_str());
        assert!(links[index][0].contains(&format!(
            "integrity=\"sha256-{}\"",
            STANDARD.encode(Sha256::digest(&content))
        )));
        let current = fetch(
            &store,
            Method::GET,
            &addr,
            &[("if-none-match", "\"old-build\"")],
        )
        .await;
        assert_eq!(current.status(), 200);
        assert_eq!(header(&current, "cache-control"), IMMUTABLE);
        assert_eq!(bytes(current).await, content);
        let head = fetch(&store, Method::HEAD, &addr, &[]).await;
        assert_eq!(head.status(), 200);
        assert_eq!(header(&head, "content-length"), content.len().to_string());
        let etag = format!("W/\"{hash}\"");
        assert_eq!(header(&head, "etag"), etag);
        assert!(bytes(head).await.is_empty());
        let cached = fetch(&store, Method::GET, &addr, &[("if-none-match", &etag)]).await;
        assert_eq!(cached.status(), 304);
        assert_eq!(header(&cached, "cache-control"), IMMUTABLE);
        miss(&store, &format!("/static/{}.{ext}", "0".repeat(64))).await;
    }
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn a_pinned_pack_cannot_be_reused_for_another_locale_or_release() {
    let store = assets();
    let notes = fs::read(root().join("public/packs/notes-zh-Hant.json")).unwrap();
    let url = format!("/static/{}.json", digest(&notes));
    let response = read(&store, &url).await;
    assert_eq!(header(&response, "cache-control"), IMMUTABLE);
    assert_eq!(bytes(response).await, notes);
    miss(&store, &format!("{url}?v=old")).await;
    miss(&store, &format!("/static/{}.json", "0".repeat(64))).await;
    for key in [
        "locale-zh-Hant",
        "art-zh-Hant",
        "historical-en",
        "rules-en",
        "rulings-zh-Hant",
    ] {
        let expected = fs::read(root().join(format!("public/packs/{key}.json"))).unwrap();
        let hash = digest(&expected);
        let path = format!("/packs/{key}/{hash}.json");
        let r = read(&store, &path).await;
        assert_eq!(r.status(), 200);
        assert_eq!(header(&r, "content-type"), "application/json");
        assert_eq!(header(&r, "cache-control"), IMMUTABLE);
        assert_eq!(bytes(r).await, expected);
        miss(&store, &path.replace(&hash, &"0".repeat(64))).await;
        miss(
            &store,
            &path.replace("-zh-Hant/", "-fr/").replace("-en/", "-fr/"),
        )
        .await;
        miss(&store, &format!("{path}?v=old")).await;
    }
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn optional_modules_reference_the_released_game_and_allow_an_identical_retry() {
    let store = assets();
    let shell = text(read(&store, "/match/example").await).await;
    let game = Regex::new(r#"src="(/static/[a-f0-9]{64}\.js)""#)
        .unwrap()
        .captures_iter(&shell)
        .nth(1)
        .unwrap()[1]
        .to_owned();
    let pattern = Regex::new(r#"name="module-(\w+)" content="([a-f0-9]{64})""#).unwrap();
    let mut names = Vec::new();
    for module in pattern.captures_iter(&shell) {
        let (name, hash) = (&module[1], &module[2]);
        names.push(name.to_string());
        let url = format!("/modules/{name}/{hash}.js");
        let r = read(&store, &url).await;
        assert_eq!(header(&r, "content-type"), "text/javascript");
        assert_eq!(header(&r, "cache-control"), IMMUTABLE);
        let b = bytes(r).await;
        assert_eq!(digest(&b), hash);
        assert!(std::str::from_utf8(&b).unwrap().contains(&game));
        assert_eq!(
            bytes(read(&store, &format!("{url}?retry=1")).await).await,
            b
        );
        miss(
            &store,
            &format!("{}?retry=1", url.replace(hash, &"0".repeat(64))),
        )
        .await;
        miss(&store, &format!("{url}?v=old")).await;
    }
    names.sort();
    assert_eq!(names, ["ai", "importReplay", "pages"]);
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn a_campaign_recording_supports_canonical_and_mutable_byte_ranges() {
    let store = assets();
    let path = "/voice/r1-467b1e76.mp3";
    let whole = read(&store, path).await;
    assert_eq!(whole.status(), 200);
    assert_eq!(header(&whole, "cache-control"), "no-cache");
    assert_eq!(header(&whole, "content-type"), "audio/mpeg");
    let b = bytes(whole).await;
    let hash = digest(&b);
    verify(path, &b, &hash);
    let url = format!("/static/{hash}.mp3");
    let probe = fetch(&store, Method::GET, &url, &[("range", "bytes=0-1")]).await;
    assert_eq!(probe.status(), 206);
    assert_eq!(header(&probe, "cache-control"), IMMUTABLE);
    assert_eq!(header(&probe, "etag"), format!("W/\"{hash}\""));
    assert_eq!(bytes(probe).await, b[..2]);
    for (range, from) in [("bytes=0-1", 0), ("bytes=-2", b.len() - 2)] {
        let r = fetch(&store, Method::GET, path, &[("range", range)]).await;
        assert_eq!(r.status(), 206);
        assert_eq!(
            header(&r, "content-range"),
            format!("bytes {from}-{}/{}", from + 1, b.len())
        );
        assert_eq!(bytes(r).await, b[from..from + 2]);
    }
    let invalid = fetch(
        &store,
        Method::GET,
        path,
        &[("range", &format!("bytes={}-", b.len()))],
    )
    .await;
    assert_eq!(invalid.status(), 416);
    assert_eq!(header(&invalid, "cache-control"), "no-store");
}

#[tokio::test]
#[ignore = "requires built browser and checkout media"]
async fn only_published_media_redirect_and_storage_misses_never_loop() {
    let store = assets();
    let dir = tempdir().unwrap();
    let db = Connection::open(dir.path().join("media-redirects.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE redirects(path TEXT PRIMARY KEY,digest BLOB NOT NULL)")
        .unwrap();
    let origin = Assets::open(dir.path(), "r2", Some(SITE.to_owned())).unwrap();
    for path in [
        "/back-koi.webp",
        "/home-art/welcome.webp",
        "/home-art/campaign-tile.webp",
        "/heist-art/river-dusk-empty.webp",
        "/heist-art/heist_agenda_workbench.svg",
        THUMB,
        "/historical/ca/01001.svg",
        "/historical/hd/ca/01001.svg",
    ] {
        let alias = read(&store, path).await;
        assert_eq!(alias.status(), 200, "{path}");
        let policy = csp(&alias).to_string();
        let body = bytes(alias).await;
        let hash = digest(&body);
        verify(path, &body, &hash);
        let canonical = format!("/static/{hash}.{}", path.rsplit_once('.').unwrap().1);
        let asset = read(&store, &canonical).await;
        assert_eq!(header(&asset, "cache-control"), IMMUTABLE);
        if path.ends_with(".svg") {
            assert!(csp(&asset).contains("img-src data:"));
            assert_eq!(csp(&asset), policy);
        }
        assert_eq!(bytes(asset).await, body);
        db.execute(
            "INSERT INTO redirects(path,digest) VALUES(?1,?2)",
            rusqlite::params![path, Sha256::digest(&body).to_vec()],
        )
        .unwrap();
        let r = fetch(&origin, Method::HEAD, path, &[]).await;
        assert_eq!(r.status(), 307);
        assert_eq!(header(&r, "location"), canonical);
        assert_eq!(header(&r, "cache-control"), "no-store");
        miss(&origin, &canonical).await;
    }
    miss(&origin, "/heist-art/workbench.webp").await;
    assert_eq!(
        fetch(&origin, Method::POST, "/back-koi.webp", &[])
            .await
            .status(),
        405
    );
}
mod expanded;

//! Offline and CDN asset serving for Trace Seven. No user-provided URL is
//! joined directly to a filesystem path.
mod delivery;
mod faces;
mod files;
mod media;
mod routes;

use bytes::Bytes;
use delivery::Selection;
use files::Digests;
use http::request::Parts;
use http::response::Builder;
use http::{HeaderMap, HeaderValue, Method, Response, StatusCode, Uri};
use http_body_util::combinators::UnsyncBoxBody;
use http_body_util::{BodyExt, Full};
use media::{Media, Source};
use routes::{Browser, Bundle, Page};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type Body = UnsyncBoxBody<Bytes, io::Error>;

const LOCKED: &str =
    "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";
const IMMUTABLE: &str = "public,max-age=31536000,immutable";

/// Apply defaults to every response, preserving route-specific cache and CSP headers.
pub fn security_headers(headers: &mut HeaderMap, https: bool) {
    for (name, value) in [
        ("cache-control", "no-store"),
        ("content-security-policy", LOCKED),
        ("cross-origin-opener-policy", "same-origin"),
        ("cross-origin-resource-policy", "same-origin"),
        ("referrer-policy", "no-referrer"),
        ("x-frame-options", "DENY"),
        ("x-content-type-options", "nosniff"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=(), payment=(), usb=()",
        ),
    ] {
        headers
            .entry(name)
            .or_insert(HeaderValue::from_static(value));
    }
    if https {
        headers.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000"),
        );
    }
}

fn full(bytes: impl Into<Bytes>) -> Body {
    Full::new(bytes.into())
        .map_err(|never| match never {})
        .boxed_unsync()
}

fn empty(status: StatusCode) -> Response<Body> {
    let mut response = Response::new(full(Bytes::new()));
    *response.status_mut() = status;
    response
}

#[derive(Clone)]
pub struct Assets(Arc<Store>);

struct Store {
    root: PathBuf,
    browser: Browser,
    files: HashMap<String, String>,
    media: Media,
    site: Option<String>,
    digests: Digests,
}

impl Assets {
    pub fn load(root: &Path) -> io::Result<Self> {
        let mode = std::env::var("TRACE7_MEDIA_MODE").unwrap_or_else(|_| "local".into());
        let site = std::env::var("PUBLIC_ORIGIN")
            .ok()
            .filter(|v| !v.is_empty());
        Self::open(root, &mode, site)
    }

    fn open(root: &Path, mode: &str, site: Option<String>) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let browser = Browser::load();
        Ok(Self(Arc::new(Store {
            media: Media::load(&root, mode)?,
            files: browser.files(&root)?,
            root,
            browser,
            site,
            digests: Digests::default(),
        })))
    }

    pub fn is_asset(&self, path: &str) -> bool {
        matches!(path, "/robots.txt" | "/sitemap.xml")
            || self.0.files.contains_key(path)
            || self.0.media.contains(path)
            || Bundle::parse(path).is_some()
            || self.0.browser.page(path).is_some()
    }

    /// Call only after validating the request origin and applying rate limits.
    pub async fn serve(&self, request: &Parts, origin: &str) -> Response<Body> {
        let mut response = if !matches!(request.method, Method::GET | Method::HEAD) {
            let mut response = empty(StatusCode::METHOD_NOT_ALLOWED);
            response
                .headers_mut()
                .insert("allow", HeaderValue::from_static("GET, HEAD"));
            response
        } else {
            let store = self.0.clone();
            let origin = origin.to_owned();
            let head = request.method == Method::HEAD;
            let uri = request.uri.clone();
            let headers = request.headers.clone();
            // Metadata, hashing, SQLite and Brotli must not stall the reactor.
            tokio::task::spawn_blocking(move || store.serve(&uri, &headers, head, &origin))
                .await
                .unwrap_or(Err(StatusCode::INTERNAL_SERVER_ERROR))
                .unwrap_or_else(empty)
        };
        security_headers(response.headers_mut(), self.0.site.is_some());
        response
    }
}

type Reply = Result<Response<Body>, StatusCode>;

fn finish(response: Builder, body: Body) -> Reply {
    response
        .body(body)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

impl Store {
    fn serve(&self, uri: &Uri, headers: &HeaderMap, head: bool, origin: &str) -> Reply {
        let path = uri.path();
        let site = self.site.as_deref().unwrap_or(origin);
        let reply = Response::builder();
        if let Some(body) = self.browser.discovery(path, site) {
            return finish(
                reply
                    .header("content-type", files::mime(path))
                    .header("content-length", body.len())
                    .header("cache-control", "public,max-age=3600"),
                full(if head { String::new() } else { body }),
            );
        }

        let bundle = Bundle::parse(path);
        if path.starts_with("/static/") && matches!(self.media, Media::Redirects(_))
            || uri.query().is_some_and(|q| {
                path.starts_with("/static/") || bundle.as_ref().is_some_and(|b| !b.accepts_query(q))
            })
        {
            return Err(StatusCode::NOT_FOUND);
        }
        if let Some(location) = self
            .media
            .redirect(path)
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        {
            return finish(
                reply
                    .status(StatusCode::TEMPORARY_REDIRECT)
                    .header("location", location),
                full(Bytes::new()),
            );
        }

        self.select(uri, bundle, site, origin)?
            .respond(self, headers, head)
    }

    // Resolve every path through an allowlist before opening anything.
    fn select<'a>(
        &'a self,
        uri: &'a Uri,
        bundle: Option<Bundle<'a>>,
        site: &str,
        origin: &str,
    ) -> Result<Selection<'a>, StatusCode> {
        let path = uri.path();
        let mut reply = Response::builder();
        let mut logical = path;
        let mut expected = None;
        let mut immutable = false;
        let source = if let Some(asset) = self.media.get(&self.root, path) {
            logical = asset.logical;
            let face = self.browser.faces.contains(logical) || logical.starts_with("/historical/");
            if face {
                reply = reply.header(
                    "content-security-policy",
                    format!("{LOCKED}; img-src data:"),
                );
            }
            immutable = asset.canonical || logical.starts_with("/art/");
            if immutable || face {
                expected = Some(asset.hash);
            }
            asset.source
        } else if let Some(bundle) = bundle {
            immutable = true;
            expected = Some(bundle.hash);
            Source::File(self.root.join(bundle.file))
        } else if let Some(relative) = self.files.get(path) {
            if let Some(key) = path.strip_prefix("/static/") {
                immutable = true;
                expected = Some(key.rsplit_once('.').ok_or(StatusCode::NOT_FOUND)?.0);
            } else if matches!(path, "/game.js" | "/game.css") {
                expected = uri.query().and_then(|query| query.strip_prefix("v="));
            }
            if path == "/join-alerts.js" {
                reply = reply.header(
                    "content-security-policy",
                    format!("{LOCKED}; img-src 'self'"),
                );
            } else if self.browser.guides.iter().any(|(_, url)| path == url) {
                reply = reply.header("link", format!("<{site}{path}>; rel=\"canonical\""))
                    .header("content-security-policy", format!("{LOCKED}; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; manifest-src 'self'"));
            }
            Source::File(self.root.join(relative))
        } else if let Some(page) = self.browser.page(path) {
            reply = reply.header("content-security-policy", self.shell_policy(origin));
            let file = match page {
                Page::Home => {
                    reply = reply.header("link", format!("<{site}/>; rel=\"canonical\""));
                    "public/index.html"
                }
                Page::Private | Page::Public => {
                    if page == Page::Private {
                        reply = reply.header("x-robots-tag", "noindex");
                    }
                    "public/pages/game.html"
                }
            };
            Source::File(self.root.join(file))
        } else {
            return Err(StatusCode::NOT_FOUND);
        };

        Ok(Selection {
            source,
            logical,
            expected,
            immutable,
            reply,
        })
    }

    fn shell_policy(&self, origin: &str) -> String {
        // Safari needs the explicit WebSocket origin. CSP cannot express IPv6 literals.
        let (ws, worker) = if origin.contains('[') {
            (String::new(), "'self'".to_owned())
        } else {
            (
                format!(" {}", origin.replacen("http", "ws", 1)),
                format!("{origin}/join-alerts.js"),
            )
        };
        format!(
            "{LOCKED}; script-src 'self' 'sha256-{}'; style-src 'self' 'sha256-{}'; \
            img-src 'self'; font-src 'self'; media-src 'self'; manifest-src 'self'; \
            worker-src {worker}; connect-src 'self'{ws} \
            https://netrunnerdb.com/api/2.0/public/decklist/ https://netrunnerdb.com/api/2.0/public/deck/ \
            https://nrdb.reteki.fun/api/2.0/public/decklist/",
            self.browser.script, self.browser.style
        )
    }
}

#[cfg(test)]
mod tests;

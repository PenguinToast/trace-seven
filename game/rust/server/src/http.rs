//! HTTP/1 admission, bounded account bodies, and immutable asset delivery.
mod account;
#[cfg(test)]
pub(crate) mod fixture;

use crate::{
    app::{self, App},
    ws::Sockets,
};
use account::{Access, Dispatch, Policy};
use bytes::{Bytes, BytesMut};
use http::{HeaderMap, HeaderValue, Method, Request, Response, header::*};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Body as HttpBody, Frame, Incoming, SizeHint};
use std::{
    collections::HashMap,
    io,
    net::IpAddr,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Duration,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use trace7_assets::{Assets, Body, security_headers};
use trace7_network::{Budget, Client, Network};

struct AccountUpload {
    save: bool,
    limit: usize,
}

impl AccountUpload {
    fn for_path(path: &str) -> Self {
        let save = matches!(path, "/api/register" | "/api/profile" | "/api/email");
        Self {
            save,
            limit: if save { 1024 * 1024 } else { 8192 },
        }
    }

    fn oversized(&self) -> Response<Body> {
        let message = if self.save {
            "Save is too large (maximum 1 MB)."
        } else {
            "Request is too large."
        };
        reject(413, message)
    }
}

fn full(bytes: impl Into<Bytes>) -> Body {
    Full::new(bytes.into())
        .map_err(|never| match never {})
        .boxed_unsync()
}

pub fn empty(status: u16) -> Response<Body> {
    Response::builder()
        .status(status)
        .body(full(Bytes::new()))
        .unwrap()
}

fn reject(status: u16, error: &str) -> Response<Body> {
    let mut response = empty(status);
    let headers = response.headers_mut();
    headers.insert(CONNECTION, HeaderValue::from_static("close"));
    if matches!(status, 503 | 429) {
        headers.insert(RETRY_AFTER, HeaderValue::from_static("1"));
    }
    if !error.is_empty() {
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        *response.body_mut() = full(serde_json::json!({"error":error}).to_string());
    }
    response
}

// An open file continues to count against admission while a slow client
// is receiving it, including if Hyper drops the body on a broken socket.
struct Stream {
    body: Body,
    _slot: OwnedSemaphorePermit,
}

impl HttpBody for Stream {
    type Data = Bytes;
    type Error = io::Error;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        Pin::new(&mut self.body).poll_frame(cx)
    }
    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }
    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

// Route and credentials belong to trusted admission. They are never part
// of the browser-controlled body, including for WebSocket handshakes.
fn metadata<T>(req: &Request<T>, client: &Client, access: Access) -> app::Request {
    let mut headers = HashMap::new();
    if !access.cookie.is_empty() {
        headers.insert("cookie".into(), access.cookie);
    }
    for name in ["content-type", "content-length", "origin"] {
        let values: Vec<_> = req
            .headers()
            .get_all(name)
            .iter()
            .map(|v| String::from_utf8_lossy(v.as_bytes()))
            .collect();
        if !values.is_empty() {
            headers.insert(name.into(), values.join(", "));
        }
    }
    app::Request {
        url: req
            .uri()
            .path_and_query()
            .map_or("/", |p| p.as_str())
            .to_owned(),
        method: req.method().as_str().to_owned(),
        headers,
        client: app::ClientInfo {
            origin: client.origin.clone(),
            network: client.network.clone(),
            access: app::Access {
                session: access.session,
                guest: access.guest,
                operation: access.operation.map(str::to_owned),
            },
        },
    }
}

fn account_reply(data: app::AccountResponse) -> Option<Response<Body>> {
    let mut response = Response::builder().status(data.status);
    for (name, value) in data.headers {
        response = response.header(name, value);
    }
    response
        .body(full(serde_json::to_vec(&data.body).ok()?))
        .ok()
}

fn is_upgrade(headers: &HeaderMap) -> bool {
    headers.contains_key(UPGRADE)
        || headers.get_all(CONNECTION).iter().any(|v| {
            v.to_str().is_ok_and(|s| {
                s.split(',')
                    .any(|t| t.trim().eq_ignore_ascii_case("upgrade"))
            })
        })
}

pub struct Router {
    app: App,
    assets: Assets,
    sockets: Arc<Sockets>,
    network: Network,
    policy: Policy,
    port: u16,
    files: Arc<Semaphore>,
    accounts: Arc<Semaphore>,
    saves: Arc<Semaphore>,
    asset_rate: Mutex<Budget>,
    api_rate: Mutex<Budget>,
}

impl Router {
    pub fn new(
        app: App,
        assets: Assets,
        sockets: Arc<Sockets>,
        network: Network,
        port: u16,
    ) -> Self {
        Self {
            app,
            assets,
            sockets,
            policy: Policy::new(network.public()),
            network,
            port,
            files: Arc::new(Semaphore::new(128)),
            accounts: Arc::new(Semaphore::new(32)),
            saves: Arc::new(Semaphore::new(8)),
            asset_rate: Mutex::new(Budget::new(600, 70)),
            api_rate: Mutex::new(Budget::new(60, 5)),
        }
    }

    pub async fn serve(
        &self,
        req: Request<Incoming>,
        remote: IpAddr,
        last: bool,
    ) -> Response<Body> {
        let method = req.method().clone();
        let path = req.uri().path();
        let route = if path.starts_with("/api/") {
            "api"
        } else if path == "/healthz" {
            "health"
        } else if self.assets.is_asset(path) {
            "asset"
        } else {
            "other"
        };
        #[cfg(feature = "native-metrics")]
        let operation = if route == "api" && self.app.telemetry.is_some() {
            account::operation(&method, path)
        } else {
            None
        };
        let upgrade = is_upgrade(req.headers());
        let client = self
            .network
            .admit(req.headers(), remote, self.port)
            .filter(|_| req.uri().scheme().is_none() && req.uri().authority().is_none());
        #[cfg(feature = "native-metrics")]
        let observation = self
            .app
            .telemetry
            .as_ref()
            .filter(|_| !upgrade && path != "/browser-error")
            .map(|metrics| {
                crate::native::metrics::capture::Http::new(
                    metrics,
                    method.as_str(),
                    route,
                    operation,
                )
            });
        let mut response = if upgrade {
            if let Some(client) =
                client.filter(|_| req.uri() == "/" && req.headers().contains_key(ORIGIN))
            {
                let access = self.policy.socket(req.headers(), &client.origin);
                let meta = metadata(&req, &client, access);
                return self
                    .sockets
                    .upgrade(req, &client.address, meta, self.app.clone());
            }
            self.app.upgrade("origin");
            return reject(403, "");
        } else if path == "/browser-error" {
            #[cfg(feature = "native-metrics")]
            if let Some(client) = client {
                self.browser_error(req, &client).await
            } else {
                reject(403, "")
            }
            #[cfg(not(feature = "native-metrics"))]
            reject(404, "")
        } else if let Some(client) = client {
            let bucket = if route == "api" {
                &self.api_rate
            } else {
                &self.asset_rate
            };
            let allowed = bucket.lock().unwrap().take(&client.address, 1);
            if !allowed {
                reject(429, "Too many requests. Please wait.")
            } else if route == "api" {
                let account = self.account(req, &client);
                #[cfg(feature = "native-metrics")]
                let account = observation
                    .as_ref()
                    .map(|obs| obs.capture())
                    .unwrap_or_default()
                    .scope(account);
                account.await
            } else if route == "health" && matches!(method, Method::GET | Method::HEAD) {
                Response::builder()
                    .header(CONTENT_TYPE, "text/plain")
                    .body(full("ok"))
                    .unwrap()
            } else if let Ok(slot) = self.files.clone().try_acquire_owned() {
                self.assets
                    .serve(&req.into_parts().0, &client.origin)
                    .await
                    .map(|body| Stream { body, _slot: slot }.boxed_unsync())
            } else {
                reject(503, "")
            }
        } else {
            reject(403, "Invalid request origin.")
        };
        if last {
            response
                .headers_mut()
                .insert(CONNECTION, HeaderValue::from_static("close"));
        }
        security_headers(response.headers_mut(), self.network.public());
        #[cfg(feature = "native-metrics")]
        if let Some(obs) = observation {
            obs.finish(response.status().as_u16());
        }
        response
    }

    #[cfg(feature = "native-metrics")]
    async fn browser_error(&self, req: Request<Incoming>, client: &Client) -> Response<Body> {
        use crate::native::browser;
        // Network::admit already checked the origin against this host.
        let Some(metrics) = self
            .app
            .telemetry
            .as_ref()
            .filter(|m| m.browser_reports_enabled())
        else {
            return reject(404, "");
        };
        if req.method() != Method::POST
            || req.uri().query().is_some()
            || !req.headers().contains_key(ORIGIN)
            || req
                .headers()
                .get(CONTENT_TYPE)
                .is_none_or(|t| t != "application/json")
        {
            return reject(400, "");
        }
        if !self.sockets.admit_browser(&client.address) {
            return reject(429, "");
        }
        let read = Limited::new(req.into_body(), browser::MAX_BYTES).collect();
        let Ok(Ok(body)) = tokio::time::timeout(Duration::from_secs(2), read).await else {
            return reject(400, "");
        };
        let Some(report) = browser::standalone(&body.to_bytes()) else {
            return reject(400, "");
        };
        metrics.browser_error(report, None);
        empty(204)
    }

    async fn account(&self, req: Request<Incoming>, client: &Client) -> Response<Body> {
        let upload = AccountUpload::for_path(req.uri().path());
        let limit = upload.limit;
        let busy = || reject(429, "The account service is busy. Try again shortly.");
        let Ok(account_slot) = self.accounts.clone().try_acquire_owned() else {
            return busy();
        };
        let save_slot = if upload.save {
            let Ok(slot) = self.saves.clone().try_acquire_owned() else {
                return busy();
            };
            Some(slot)
        } else {
            None
        };
        let declared = req.body().size_hint().lower();
        if declared > limit as u64 {
            if !req.headers().contains_key(EXPECT) {
                discard_upload(req.into_body(), limit).await;
            }
            return upload.oversized();
        }
        let meta = match self.policy.dispatch(&req, &client.origin) {
            Dispatch::Forward(access) => Ok(metadata(&req, client, access)),
            Dispatch::Reply(response) if req.body().is_end_stream() => return response,
            Dispatch::Reply(response) => Err(response),
        };
        let retain_body = meta.is_ok();
        let mut data = BytesMut::with_capacity(if retain_body { declared as usize } else { 0 });
        let mut body = req.into_body();
        let read = async {
            let mut bounded = Limited::new(&mut body, limit);
            while let Some(frame) = bounded.frame().await {
                if let Ok(chunk) = frame?.into_data()
                    && retain_body
                {
                    data.extend_from_slice(&chunk);
                }
            }
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        };
        #[cfg(feature = "native-metrics")]
        let reading = crate::native::metrics::capture::step("http.read_body");
        match tokio::time::timeout(Duration::from_secs(30), read).await {
            Err(_) => return reject(408, "Request timed out."),
            Ok(Err(error)) if error.is::<http_body_util::LengthLimitError>() => {
                discard_upload(body, 0).await;
                return upload.oversized();
            }
            Ok(Err(_)) => return reject(400, "Invalid JSON."),
            Ok(Ok(())) => {}
        }
        #[cfg(feature = "native-metrics")]
        drop(reading);
        let request = match meta {
            Ok(request) => request,
            Err(response) => return response,
        };
        let Some(reply) = self
            .app
            .account(request, data.freeze(), account_slot, save_slot)
            .await
        else {
            return busy();
        };
        #[cfg(feature = "native-metrics")]
        let _encode = crate::native::metrics::capture::step("http.encode");
        account_reply(reply)
            .unwrap_or_else(|| reject(500, "Unable to update the account. Please retry."))
    }
}

// Closing TCP with an unread upload can reset the connection before the
// browser sees 413. Discard a modest overrun without buffering it. Neither a
// large declared length nor an endless chunked sender can pin the slot.
async fn discard_upload(body: Incoming, unread: usize) {
    let cap = unread + 64 * 1024;
    if body.size_hint().lower() <= cap as u64 {
        let mut bounded = Limited::new(body, cap);
        let _ = tokio::time::timeout(Duration::from_secs(1), async {
            while let Some(Ok(_)) = bounded.frame().await {}
        })
        .await;
    }
}

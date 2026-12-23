//! HTTP/1 admission, bounded account bodies, and immutable asset delivery.
mod account;

use crate::{bridge::App, ws::Sockets};
use account::{Access, Dispatch, Policy};
use bytes::{Bytes, BytesMut};
use http::{HeaderMap, HeaderValue, Method, Request, Response, header::*};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Body as HttpBody, Frame, Incoming, SizeHint};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    io,
    net::IpAddr,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::{Duration, Instant},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use trace7_assets::{Assets, Body, security_headers};
use trace7_network::{Budget, Client, Network};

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

#[derive(Serialize)]
struct Admission<'a> {
    origin: &'a str,
    network: &'a str,
    access: &'a Access,
}

#[derive(Serialize)]
struct Metadata<'a> {
    url: &'a str,
    method: &'a str,
    headers: BTreeMap<&'a str, String>,
    client: Admission<'a>,
}

// The worker needs a handful of application headers only. The peer cannot
// supply trusted client fields or route a request by forwarded headers.
fn metadata<T>(req: &Request<T>, client: &Client, mut access: Access) -> BytesMut {
    let mut headers = BTreeMap::new();
    if !access.cookie.is_empty() {
        headers.insert("cookie", std::mem::take(&mut access.cookie));
    }
    for name in ["content-type", "content-length", "origin"] {
        let values: Vec<_> = req
            .headers()
            .get_all(name)
            .iter()
            .map(|v| String::from_utf8_lossy(v.as_bytes()))
            .collect();
        if !values.is_empty() {
            headers.insert(name, values.join(", "));
        }
    }
    let meta = Metadata {
        url: req.uri().path_and_query().map_or("/", |p| p.as_str()),
        method: req.method().as_str(),
        headers,
        client: Admission {
            origin: &client.origin,
            network: &client.network,
            access: &access,
        },
    };
    let json = serde_json::to_vec(&meta).unwrap();
    let mut data = BytesMut::with_capacity(json.len() + 4);
    data.extend_from_slice(&(json.len() as u32).to_le_bytes());
    data.extend_from_slice(&json);
    data
}

fn account_reply(data: Bytes) -> Option<Response<Body>> {
    let end = data.iter().position(|v| *v == b'\n')?;
    let (status, headers): (u16, Vec<(&str, String)>) =
        serde_json::from_slice(&data[..end]).ok()?;
    let mut response = Response::builder().status(status);
    for (name, value) in headers {
        response = response.header(name, value);
    }
    response.body(full(data.slice(end + 1..))).ok()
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
        let start = Instant::now();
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
        let upgrade = is_upgrade(req.headers());
        let mut sampled = false;
        let client = self
            .network
            .admit(req.headers(), remote, self.port)
            .filter(|_| req.uri().scheme().is_none() && req.uri().authority().is_none());
        let mut response = if upgrade {
            if let Some(client) =
                client.filter(|_| req.uri() == "/" && req.headers().contains_key(ORIGIN))
            {
                let access = self.policy.socket(req.headers(), &client.origin);
                let meta = metadata(&req, &client, access).freeze();
                return self
                    .sockets
                    .upgrade(req, &client.address, meta, self.app.clone());
            }
            self.app.upgrade("origin");
            return reject(403, "");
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
                self.account(req, &client, &mut sampled).await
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
        if !sampled {
            self.app.sample(
                method.as_str(),
                route,
                response.status().as_u16(),
                start.elapsed().as_secs_f64() * 1e3,
            );
        }
        response
    }

    async fn account(
        &self,
        req: Request<Incoming>,
        client: &Client,
        sampled: &mut bool,
    ) -> Response<Body> {
        let save = matches!(
            req.uri().path(),
            "/api/register" | "/api/profile" | "/api/email"
        );
        let busy = || reject(429, "The account service is busy. Try again shortly.");
        let Ok(account_slot) = self.accounts.clone().try_acquire_owned() else {
            return busy();
        };
        let save_slot = if save {
            let Ok(slot) = self.saves.clone().try_acquire_owned() else {
                return busy();
            };
            Some(slot)
        } else {
            None
        };
        let limit = if save { 1024 * 1024 } else { 8192 };
        let oversized = || {
            reject(
                413,
                if save {
                    "Save is too large (maximum 1 MB)."
                } else {
                    "Request is too large."
                },
            )
        };
        let declared = req.body().size_hint().lower();
        if declared > limit as u64 {
            if !req.headers().contains_key(EXPECT) {
                discard_upload(req.into_body(), limit).await;
            }
            return oversized();
        }
        let mut data = match self.policy.dispatch(&req, &client.origin) {
            Dispatch::Forward(access) => {
                if req.body().is_end_stream()
                    && let Some(response) = self
                        .policy
                        .lookup(&self.app, &access, req.uri().query().unwrap_or_default())
                        .await
                {
                    return response;
                }
                let mut data = metadata(&req, client, access);
                data.reserve(declared as usize);
                Ok(data)
            }
            Dispatch::Reply(response) if req.body().is_end_stream() => return response,
            Dispatch::Reply(response) => Err(response),
        };
        let mut body = req.into_body();
        let read = async {
            let mut bounded = Limited::new(&mut body, limit);
            while let Some(frame) = bounded.frame().await {
                if let Ok(chunk) = frame?.into_data()
                    && let Ok(data) = &mut data
                {
                    data.extend_from_slice(&chunk);
                }
            }
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        };
        match tokio::time::timeout(Duration::from_secs(30), read).await {
            Err(_) => return reject(408, "Request timed out."),
            Ok(Err(error)) if error.is::<http_body_util::LengthLimitError>() => {
                discard_upload(body, 0).await;
                return oversized();
            }
            Ok(Err(_)) => return reject(400, "Invalid JSON."),
            Ok(Ok(())) => {}
        }
        let data = match data {
            Ok(data) => data,
            Err(response) => return response,
        };
        let Some(reply) = self
            .app
            .account(data.freeze(), account_slot, save_slot)
            .await
        else {
            return busy();
        };
        *sampled = true; // The account handler owns its OTLP trace and duration.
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

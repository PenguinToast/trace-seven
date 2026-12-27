//! Separate loopback listener, never registered with the public game router.
use super::{POLICY, Source};
use http_body_util::Full;
use hyper::{Method, Request, Response, body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{convert::Infallible, time::Duration};

pub(super) const HOST: &str = "127.0.0.1:4311";

fn authorize<B>(request: &Request<B>) -> Option<bool> {
    if request.headers().get("host")?.to_str().ok()? != HOST
        || request.headers().contains_key("origin")
        || request.uri().query().is_some()
    {
        return None;
    }
    match (request.method(), request.uri().path()) {
        (&Method::GET, "/status") => Some(false),
        (&Method::POST, "/reload") if request.headers().get("x-trace7-reload")? == "1" => {
            Some(true)
        }
        _ => None,
    }
}

pub(super) async fn serve(socket: tokio::net::TcpStream, source: &Source) {
    let serve = service_fn(|request: Request<Incoming>| async move {
        let (code, body) = if let Some(reload) = authorize(&request) {
            let ok = !reload || source.refresh(&POLICY).await;
            let live = POLICY.read().unwrap();
            let current = live.current.as_ref();
            let body = serde_json::json!({
                "current": current.map(|(m,_)| m),
                "checked": live.checked, "loads": live.loads, "failures": live.failures,
            });
            (
                if ok && current.is_some() { 200 } else { 503 },
                body.to_string(),
            )
        } else {
            (404, "{}".to_owned())
        };
        Ok::<_, Infallible>(
            Response::builder()
                .status(code)
                .header("content-type", "application/json")
                .header("cache-control", "no-store")
                .body(Full::new(bytes::Bytes::from(body)))
                .unwrap(),
        )
    });
    let _ = http1::Builder::new()
        .keep_alive(false)
        .max_buf_size(8192)
        .timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(2))
        .serve_connection(TokioIo::new(socket), serve)
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_local_host_and_explicit_non_browser_post() {
        let req = |host, method, header| {
            Request::builder()
                .uri("/reload")
                .method(method)
                .header("Host", host)
                .header("X-Trace7-Reload", header)
                .body(())
                .unwrap()
        };
        assert_eq!(authorize(&req(HOST, "POST", "1")), Some(true));
        for r in [
            req("traceseven.net", "POST", "1"),
            req(HOST, "GET", "1"),
            req(HOST, "POST", "0"),
        ] {
            assert_eq!(authorize(&r), None);
        }
        let mut r = req(HOST, "POST", "1");
        r.headers_mut()
            .insert("origin", "https://traceseven.net".parse().unwrap());
        assert_eq!(authorize(&r), None);
    }
}

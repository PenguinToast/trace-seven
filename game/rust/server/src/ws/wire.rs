use super::{App, Body, Bytes, Sockets, empty};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use http::{HeaderName, Request, Response, header::*};
use hyper::upgrade::Upgraded;
use hyper_util::rt::TokioIo;
use std::{collections::HashSet, time::Duration};
use tokio::sync::{OwnedSemaphorePermit, mpsc};
use tokio::time::{Instant, sleep, sleep_until, timeout};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        Error, Message,
        error::ProtocolError,
        handshake::server::create_response_with_body,
        protocol::{
            CloseFrame, Role, WebSocketConfig,
            frame::{
                Frame,
                coding::{Data, OpCode},
            },
        },
    },
};

pub(super) fn reject(status: u16) -> Response<Body> {
    let mut res = empty(status);
    res.headers_mut()
        .insert(CONNECTION, HeaderValue::from_static("close"));
    res
}

pub(super) fn handshake<T>(req: &Request<T>) -> Option<Response<Body>> {
    let headers = req.headers();
    // Tungstenite checks the method, protocol version and Upgrade headers,
    // but will derive an accept key for *any* nonce, even an empty one.
    let mut keys = headers.get_all(SEC_WEBSOCKET_KEY).iter();
    let nonce = keys.next()?.as_bytes();
    if keys.next().is_some()
        || nonce.len() != 24
        || STANDARD.decode_slice(nonce, &mut [0u8; 16]).ok()? != 16
        || headers.get_all(SEC_WEBSOCKET_VERSION).iter().count() != 1
    {
        return None;
    }
    let mut response = create_response_with_body(req, || empty(101).into_body()).ok()?;
    // Match ws's default selection of the first offered subprotocol.
    let mut seen = HashSet::new();
    for value in headers.get_all(SEC_WEBSOCKET_PROTOCOL) {
        for name in value.to_str().ok()?.split(',').map(str::trim) {
            HeaderName::from_bytes(name.as_bytes()).ok()?;
            if !seen.insert(name) {
                return None;
            }
            if seen.len() == 1 {
                response
                    .headers_mut()
                    .insert(SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_str(name).ok()?);
            }
        }
    }
    Some(response)
}

pub(super) enum Outbound {
    Resumed,
    Text(Bytes, OwnedSemaphorePermit, OwnedSemaphorePermit),
    Close(CloseFrame),
}

// Keep the reason for metrics separate from arbitrary client-supplied data.
fn classify(code: u16) -> &'static str {
    match code {
        1000 | 1001 | 1005 => "normal",
        1006 => "abnormal",
        1008 => "policy",
        1012 => "restart",
        1013 => "retry",
        4001 => "session",
        1002 | 1003 | 1007 | 1009 => "protocol",
        _ => "other",
    }
}

pub(super) struct End {
    reason: &'static str,
    frame: Option<CloseFrame>,
}

impl End {
    pub fn abort(reason: &'static str) -> Self {
        Self {
            reason,
            frame: None,
        }
    }

    pub fn close(reason: &'static str, code: u16, text: &'static str) -> Self {
        Self {
            reason,
            frame: Some(CloseFrame {
                code: code.into(),
                reason: text.into(),
            }),
        }
    }

    pub fn policy(reason: &'static str) -> Self {
        Self::close(reason, 1008, "Invalid or excessive requests")
    }

    fn error(error: Error) -> Self {
        match error {
            Error::Capacity(_) => Self::close("protocol", 1009, ""),
            Error::Utf8(_) => Self::close("protocol", 1007, ""),
            Error::Protocol(ProtocolError::ResetWithoutClosingHandshake) => Self::abort("abnormal"),
            Error::Protocol(_) => Self::close("protocol", 1002, ""),
            _ => Self::abort("abnormal"),
        }
    }
}

const HEARTBEAT: Duration = Duration::from_secs(30);
const RESUMED_IDLE: Duration = Duration::from_secs(6);

// A replacement socket may be behind a short idle timeout. Probe it earlier
// during quiet periods, but keep the normal upper bound between probes and
// give every browser a full heartbeat to respond after a successful write.
struct Heartbeat {
    probe_by: Instant,
    deadline: Instant,
    resumed: bool,
    awaiting: bool,
}

impl Heartbeat {
    fn new(now: Instant) -> Self {
        Self {
            probe_by: now + HEARTBEAT,
            deadline: now + HEARTBEAT,
            resumed: false,
            awaiting: false,
        }
    }

    fn resume(&mut self, now: Instant) {
        self.resumed = true;
        self.activity(now);
    }

    fn activity(&mut self, now: Instant) {
        if self.resumed && !self.awaiting {
            self.deadline = self.probe_by.min(now + RESUMED_IDLE);
        }
    }

    fn ping_sent(&mut self, now: Instant) {
        self.awaiting = true;
        self.probe_by = now + HEARTBEAT;
        self.deadline = self.probe_by;
    }

    fn pong(&mut self, now: Instant) -> bool {
        if !self.awaiting {
            return false;
        }
        self.awaiting = false;
        self.activity(now);
        true
    }
}

// Tungstenite copies each outgoing frame into a socket-local Vec and keeps
// the allocation after flushing. Fragment replays to cap the retained space
// and avoid repeatedly shifting megabytes on partial writes.
async fn send_text(
    ws: &mut WebSocketStream<TokioIo<Upgraded>>,
    mut data: Bytes,
) -> Result<(), Error> {
    const FRAGMENT: usize = 65535;
    std::str::from_utf8(&data)?;
    let mut kind = Data::Text;
    while data.len() > FRAGMENT {
        let frame = Frame::message(data.split_to(FRAGMENT), OpCode::Data(kind), false);
        ws.send(Message::Frame(frame)).await?;
        kind = Data::Continue;
    }
    ws.send(Message::Frame(Frame::message(
        data,
        OpCode::Data(kind),
        true,
    )))
    .await
}

pub(super) async fn run(
    stream: Upgraded,
    mut rx: mpsc::UnboundedReceiver<Outbound>,
    sockets: &Sockets,
    id: u32,
    address: &str,
    app: &App,
) -> &'static str {
    let config = WebSocketConfig::default()
        .max_message_size(Some(65536))
        .max_frame_size(Some(65536))
        .read_buffer_size(4096)
        .write_buffer_size(0);
    let mut ws =
        WebSocketStream::from_raw_socket(TokioIo::new(stream), Role::Server, Some(config)).await;
    let mut heartbeat = Heartbeat::new(Instant::now());
    let hello = sleep(Duration::from_secs(10));
    tokio::pin!(hello);
    let mut check_hello = true;
    let control = || sockets.state.lock().unwrap().messages.take(address, 1);

    let end = loop {
        tokio::select! {
            _ = &mut hello, if check_hello => {
                if sockets.state.lock().unwrap().peers[&id].hello.is_some() {
                    break End::abort("hello_timeout");
                }
                check_hello = false;
            }
            _ = sleep_until(heartbeat.deadline) => {
                if heartbeat.awaiting { break End::abort("heartbeat_timeout") }
                if !matches!(timeout(HEARTBEAT, ws.send(Message::Ping(Bytes::new()))).await, Ok(Ok(()))) {
                    break End::abort("abnormal");
                }
                heartbeat.ping_sent(Instant::now());
            }
            outgoing = rx.recv() => match outgoing {
                Some(Outbound::Resumed) => heartbeat.resume(Instant::now()),
                Some(Outbound::Text(data, _local, _global)) => {
                    match timeout(HEARTBEAT, send_text(&mut ws, data)).await {
                        Ok(Ok(())) => heartbeat.activity(Instant::now()),
                        Ok(Err(err)) => break End::error(err),
                        Err(_) => break End::abort("backpressure"),
                    }
                }
                Some(Outbound::Close(frame)) => break End {
                    // Only the server uses Going Away for a planned handoff.
                    // The same code from a departing browser is normal.
                    reason: if u16::from(frame.code) == 1001 { "restart" } else { classify(frame.code.into()) },
                    frame: Some(frame),
                },
                None => break End::abort("abnormal"),
            },
            incoming = ws.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    if let Err(end) = sockets.input(app, id, address, text) { break end }
                    heartbeat.activity(Instant::now());
                }
                Some(Ok(Message::Binary(_))) => break End::policy("protocol"),
                Some(Ok(Message::Ping(_))) => {
                    // Tungstenite queues the pong. The next read flushes it.
                    if !control() { break End::abort("rate_limit") }
                }
                Some(Ok(Message::Pong(_))) => {
                    if !heartbeat.pong(Instant::now()) && !control() { break End::abort("rate_limit") }
                }
                Some(Ok(Message::Close(frame))) => {
                    // Echo the peer's close without passing its text to telemetry.
                    let _ = timeout(Duration::from_secs(1), ws.flush()).await;
                    return frame.map_or("normal", |f| classify(f.code.into()));
                }
                Some(Err(err)) => break End::error(err),
                Some(Ok(Message::Frame(_))) | None => break End::abort("abnormal"),
            },
        }
    };
    if let Some(frame) = end.frame {
        let restart = end.reason == "restart";
        let _ = timeout(Duration::from_secs(1), async {
            if ws.send(Message::Close(Some(frame))).await.is_ok() && restart {
                // Finish the closing handshake before dropping TCP.
                // No more application commands can enter this socket.
                while let Some(Ok(message)) = ws.next().await {
                    if message.is_close() {
                        break;
                    }
                }
            }
        })
        .await;
    }
    end.reason
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_resumed_sockets_probe_early_and_traffic_cannot_defer_probes_forever() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut hb = Heartbeat::new(start);
        hb.activity(at(1));
        assert_eq!(hb.deadline, at(30));
        hb.resume(at(2));
        assert_eq!(hb.deadline, at(8));
        for s in (5..30).step_by(5) {
            hb.activity(at(s));
            assert_eq!(hb.deadline, at((s + 6).min(30)));
        }
    }

    #[test]
    fn early_probes_keep_the_full_pong_grace_even_after_a_slow_write() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut hb = Heartbeat::new(start);
        hb.resume(start);
        assert_eq!(hb.deadline, at(6));
        hb.ping_sent(at(8));
        hb.activity(at(10));
        hb.activity(at(36));
        assert!(hb.awaiting);
        assert_eq!(hb.deadline, at(38));
        assert!(hb.pong(at(37)));
        assert_eq!(hb.deadline, at(38));
        hb.ping_sent(at(38));
        assert!(hb.pong(at(39)));
        assert!(!hb.pong(at(40)));
        assert_eq!(hb.deadline, at(45));
    }

    #[test]
    fn upgrade_requires_one_nonce_and_advertises_only_the_first_protocol() {
        let mut request = Request::get("/")
            .header(CONNECTION, "keep-alive, Upgrade")
            .header(UPGRADE, "websocket")
            .header(SEC_WEBSOCKET_VERSION, "13")
            .header(SEC_WEBSOCKET_PROTOCOL, "trace7, other")
            .header(SEC_WEBSOCKET_KEY, "short")
            .body(())
            .unwrap();
        assert!(handshake(&request).is_none());
        let key = HeaderValue::from_static("dGhlIHNhbXBsZSBub25jZQ==");
        request.headers_mut().insert(SEC_WEBSOCKET_KEY, key.clone());
        let response = handshake(&request).unwrap();
        assert_eq!(
            response.headers()[SEC_WEBSOCKET_ACCEPT],
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
        assert_eq!(response.headers()[SEC_WEBSOCKET_PROTOCOL], "trace7");
        request.headers_mut().append(SEC_WEBSOCKET_KEY, key);
        assert!(handshake(&request).is_none());
    }
}

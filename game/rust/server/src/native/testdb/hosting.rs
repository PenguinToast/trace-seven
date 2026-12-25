//! The ordinary Hyper upgrade path on in-memory duplex streams. All
//! PostgreSQL activity stays on the per-case schema supplied by testdb.
use super::{HOSTED, Node, Socket, replicas};
use crate::{http::Router, ws::Sockets};
use futures_util::{SinkExt, StreamExt};
use hyper::{server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use std::{convert::Infallible, path::Path, sync::Arc, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{Message, protocol::Role},
};
use trace7_assets::Assets;
use trace7_network::Network;

const HOST: &str = "table.example.org";
const ALIAS: &str = "table.second.example";
const IP: &str = "192.0.2.1";
const UPGRADE: &str = "connection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\nsec-websocket-version: 13\r\n";

struct Local(Arc<Router>);
mod shutdown;

struct Running {
    app: crate::app::App,
    task: tokio::task::JoinHandle<()>,
    sockets: Arc<Sockets>,
}
type Wire = WebSocketStream<DuplexStream>;

fn proxy(host: &str, address: &str) -> String {
    format!("host: {host}\r\nx-forwarded-proto: https\r\nx-real-ip: {address}\r\n")
}
fn site(host: &str) -> String {
    format!("{}origin: https://{host}\r\n", proxy(host, IP))
}

impl Local {
    fn new(node: Node, public: bool) -> Self {
        let (api, worker) = Self::start(node, public);
        // The dispatcher joins every upgraded peer after the last sender closes.
        super::track_socket(worker.task);
        api
    }

    fn start(mut node: Node, public: bool) -> (Self, Running) {
        let network = if public {
            Network::parse(
                "",
                "https://table.example.org",
                "https://table.second.example",
            )
        } else {
            Network::parse("", "", "")
        }
        .unwrap();
        let assets = Assets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let state = Arc::get_mut(&mut node.0).unwrap();
        state.public = public;
        state.public_origins = network.public_origins().to_vec();
        state.sockets = Arc::new(Sockets::listener(public));
        let (app, task) = node.running();
        let sockets = node.0.sockets.clone();
        (
            Self(Arc::new(Router::new(
                app.clone(),
                assets,
                sockets.clone(),
                network,
                4310,
            ))),
            Running { app, task, sockets },
        )
    }

    async fn exchange(&self, path: &str, headers: &str, expected: u16) -> (DuplexStream, String) {
        self.http(&format!("GET {path} HTTP/1.1\r\n{headers}\r\n"), expected)
            .await
    }
    async fn http(&self, request: &str, expected: u16) -> (DuplexStream, String) {
        let (mut browser, server) = duplex(32_768);
        let router = self.0.clone();
        tokio::spawn(async move {
            let service = service_fn(move |req| {
                let router = router.clone();
                async move {
                    Ok::<_, Infallible>(
                        router.serve(req, "127.0.0.1".parse().unwrap(), false).await,
                    )
                }
            });
            // Closing immediately after receipt of headers is allowed.
            let _ = http1::Builder::new()
                .serve_connection(TokioIo::new(server), service)
                .with_upgrades()
                .await;
        });
        browser.write_all(request.as_bytes()).await.unwrap();
        let mut result = vec![];
        tokio::time::timeout(Duration::from_secs(5), async {
            while !result.ends_with(b"\r\n\r\n") {
                assert!(result.len() < 32768);
                result.push(browser.read_u8().await.unwrap());
            }
        })
        .await
        .unwrap();
        let response = String::from_utf8(result).unwrap();
        assert!(
            response.starts_with(&format!("HTTP/1.1 {expected} ")),
            "{response}"
        );
        (browser, response)
    }

    async fn ws(&self, headers: &str) -> Wire {
        let (wire, _) = self
            .exchange("/", &format!("{headers}{UPGRADE}"), 101)
            .await;
        WebSocketStream::from_raw_socket(wire, Role::Client, None).await
    }

    async fn guest(&self, address: &str) -> Wire {
        let headers = format!("{}origin: https://{HOST}\r\n", proxy(HOST, address));
        let (_, account) = self.exchange("/api/account", &headers, 200).await;
        let cookie = account
            .lines()
            .find_map(|line| line.strip_prefix("set-cookie: __Host-trace7-guest="))
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        let mut client = self
            .ws(&format!(
                "{headers}cookie: __Host-trace7-guest={cookie}\r\n"
            ))
            .await;
        send(&mut client, json!({"op":"hello","protocol":1})).await;
        assert!(recv(&mut client).await["connectionId"].is_string());
        client
    }
}

async fn send(client: &mut Wire, value: Value) {
    client
        .send(Message::Text(value.to_string().into()))
        .await
        .unwrap();
}
async fn recv(client: &mut Wire) -> Value {
    let incoming = tokio::time::timeout(Duration::from_secs(5), client.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str(incoming.to_text().unwrap()).unwrap()
}
async fn request(client: &mut Wire, op: &str, id: &str, mut args: Value) -> Value {
    args["id"] = id.into();
    args["op"] = op.into();
    send(client, args).await;
    loop {
        let reply = recv(client).await;
        if reply["id"] == id {
            return reply;
        }
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn registration_rejects_declared_and_streamed_oversize_saves() {
    replicas(async |_, left, _| {
        let api = Local::new(left, true);
        let headers = format!(
            "POST /api/register HTTP/1.1\r\n{}content-type: application/json\r\n",
            site(HOST)
        );
        let limit = 1024 * 1024;
        let body = json!({
            "username":"medic", "password":"station nineteen", "data":{"draft":"a".repeat(limit)}
        })
        .to_string();
        // Withhold the declared body entirely. For the stream, only the
        // second chunk crosses the limit, so checking each chunk isn't enough.
        let (first, last) = body.split_at(limit);
        for upload in [
            format!("content-length: {}\r\n\r\n", body.len()),
            format!(
                "transfer-encoding: chunked\r\n\r\n{limit:x}\r\n{first}\r\n{:x}\r\n{last}\r\n0\r\n\r\n",
                last.len()
            ),
        ] {
            let (mut response, _) = api.http(&format!("{headers}{upload}"), 413).await;
            let mut bytes = Vec::new();
            tokio::time::timeout(Duration::from_secs(5), response.read_to_end(&mut bytes))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&bytes).unwrap()["error"],
                "Save is too large (maximum 1 MB)."
            );
        }
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn established_players_on_six_shared_networks_release_all_hello_permits() {
    replicas(|_, left, _| {
        Box::pin(async move {
            let api = Local::new(left, true);
            let mut clients = Vec::with_capacity(102);
            for i in 0..102 {
                clients.push(api.guest(&format!("192.0.2.{}", 1 + i % 6)).await);
            }
            for ws in &mut clients {
                let response = request(ws, "openMatches", "probe", json!({})).await;
                assert!(response["error"].is_null(), "{response}");
            }
            for client in &mut clients {
                client.close(None).await.unwrap();
            }
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn leaving_an_unfinished_websocket_releases_the_sixteenth_slot_before_timeout() {
    replicas(async |_, left, _| {
        let api = Local::new(left, true);
        let mut pending = vec![];
        let headers = site(HOST);
        for _ in 0..16 {
            pending.push(api.ws(&headers).await);
        }
        api.exchange("/", &format!("{headers}{UPGRADE}"), 429).await;
        let mut leaving = pending.pop().unwrap();
        leaving.close(None).await.unwrap();
        let _ = leaving.next().await;
        let replacement = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if leaving.next().await.is_none() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            api.ws(&headers).await
        })
        .await
        .unwrap();
        pending.push(replacement);
        assert_eq!(pending.len(), 16);
        for ws in &mut pending {
            ws.close(None).await.unwrap();
        }
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn tls_proxy_origin_and_csp_are_scoped_to_the_requested_hostname_on_both_transports() {
    replicas(async |_, left, _| {
        let api = Local::new(left, true);
        let admitted = proxy(HOST, IP);
        api.exchange("/healthz", &admitted, 200).await;
        for bad in [
            proxy("other.example.org", IP),
            admitted.replace("https", "http"),
            proxy(HOST, ""),
        ] {
            api.exchange("/healthz", &bad, 403).await;
        }
        for origin in ["", "origin: https://other.example.org\r\n"] {
            api.exchange("/", &format!("{admitted}{origin}{UPGRADE}"), 403)
                .await;
        }
        for (host, other) in [(HOST, ALIAS), (ALIAS, HOST)] {
            let (_, response) = api.exchange("/", &site(host), 200).await;
            let csp = response
                .lines()
                .find_map(|line| line.strip_prefix("content-security-policy: "))
                .unwrap();
            assert!(csp.contains(&format!("wss://{host}")));
            assert!(!csp.contains(&format!("wss://{other}")));
            let cross = format!("{}origin: https://{other}\r\n", proxy(host, IP));
            api.exchange("/api/account", &cross, 403).await;
            api.ws(&site(host)).await.close(None).await.unwrap();
            api.exchange("/", &format!("{cross}{UPGRADE}"), 403).await;
        }
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn local_listener_rejects_non_loopback_authorities_and_forwarded_requests() {
    replicas(async |_, left, _| {
        let api = Local::new(left, false);
        api.exchange("/healthz", "host: localhost:4310\r\n", 200)
            .await;
        api.exchange("/healthz", "host: table.example.org\r\n", 403)
            .await;
        api.exchange(
            "/healthz",
            "host: localhost:4310\r\nx-forwarded-proto: https\r\n",
            403,
        )
        .await;
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn public_table_quota_follows_owner_across_sockets_and_preserves_existing_receipts() {
    replicas(async |db, left, _| {
        let pilot = left.member("tester").await;
        let mut a = HOSTED.scope(true, pilot.socket()).await;
        let mut b = HOSTED.scope(true, pilot.socket()).await;
        let table = json!({"side":"runner","format":"starter"});
        let first = a.request_id("room", table.clone(), "first-room").await["value"].clone();
        assert!(first.is_string());
        for _ in 0..3 {
            b.send("room", table.clone()).await;
        }
        a.reject("room", table.clone(), "leave an open table").await;
        assert_eq!(
            b.request_id("room", table.clone(), "first-room").await["value"],
            first
        );
        assert_eq!(
            a.send("inspect", json!({"room":first})).await["private"],
            true
        );
        b.send("leave", json!({"room":first})).await;
        a.send("room", table).await;
        assert_eq!(
            db.query("SELECT 1 FROM native_rooms", &[])
                .await
                .unwrap()
                .len(),
            4
        );
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn two_pods_share_an_ipv6_guest_budget_but_resumes_and_retries_do_not_spend_it() {
    replicas(|db, left, right| {
        Box::pin(async move {
            let (a, b) = (Local::new(left, true), Local::new(right, true));
            let mut first = a.guest("2001:db8::1").await;
            let mut second = b.guest("2001:db8:0:0:1:2:3:4").await;
            let puzzle = json!({"puzzle":"third-from-the-top"});
            let game = request(&mut first, "solo", "puzzle", puzzle.clone()).await["value"].clone();
            assert!(game.is_string());
            let bucket: String = db
                .query_one(
                    "UPDATE account_attempts SET attempts=59
                WHERE expires>now()+interval '55 minutes' RETURNING bucket",
                    &[],
                )
                .await
                .unwrap()
                .get(0);
            let lesson = json!({"side":"corp","runId":"lessons","level":0});
            let board =
                request(&mut second, "solo", "last-lesson", lesson.clone()).await["value"].clone();
            assert!(board.is_string());
            assert_eq!(
                request(&mut second, "solo", "last-lesson", lesson.clone()).await["value"],
                board
            );
            assert_eq!(
                request(&mut first, "solo", "resume", puzzle).await["value"],
                game
            );
            let table = json!({"match":board});
            let opening =
                request(&mut second, "watch", "watch", table.clone()).await["value"].clone();
            let mut concede = Socket::stamp(&opening);
            concede["key"] = "concede".into();
            assert!(request(&mut second, "move", "exit", concede).await["error"].is_null());
            for denied in [
                request(&mut second, "rematch", "retry", table.clone()).await,
                request(&mut first, "solo", "extra", lesson).await,
            ] {
                assert!(
                    denied["error"]
                        .as_str()
                        .is_some_and(|e| e.contains("Guest game limit")),
                    "{denied}"
                );
            }
            assert_eq!(
                db.query("SELECT 1 FROM native_matches", &[])
                    .await
                    .unwrap()
                    .len(),
                2
            );
            db.execute(
                "UPDATE account_attempts SET expires=now() WHERE bucket=$1",
                &[&bucket],
            )
            .await
            .unwrap();
            let renewed = request(&mut second, "rematch", "renew", table).await;
            assert!(
                renewed["value"].is_string() && renewed["value"] != board,
                "{renewed}"
            );
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn public_recording_slots_span_both_seats_and_reopen_before_retention_sweeps() {
    replicas(|db, left, _| {
        Box::pin(async move {
            let seat = left.member("tester").await;
            let mut player = HOSTED.scope(true, seat.socket()).await;
            let setup = json!({"side":"corp","chapter":4,"level":0});
            let id = player.send("solo", setup.clone()).await;
            player.play(&id, "concede").await;
            let result = player.watch(&id).await;
            let until = result["brief"]["replayExpiresAt"].as_i64().unwrap();
            db.execute(r#"INSERT INTO native_archives(kind,id,metadata,payload)
            SELECT 'match','old-' || n, jsonb_build_object('c',corp,'r',runner,'puzzle',null,
              'data',json_strip_nulls(json_build_object(
              'id','old-' || n, 'at',n, 'title','Game', 'revision',1, 'branch',0, 'winner','corp', 'shares',ARRAY[]::text[], 'votes',ARRAY[]::text[],
              'seats',json_build_object('corp',json_build_object('owner',corp,'name','Corp'), 'runner',json_build_object('owner',runner,'name','Runner')),
              'replayExpired',n=2000, 'replayExpiresAt',CASE WHEN n<=1998 THEN $2::bigint END))::text),''
            FROM (SELECT n, CASE WHEN n % 2 = 0 THEN $1::text ELSE 'AI' END AS corp,
                     CASE WHEN n % 2 = 0 THEN 'AI' ELSE $1::text END AS runner
                  FROM generate_series(1,2000) n) AS seats"#,&[&seat.identity.owner,&until]).await.unwrap();
            db.batch_execute(
                "INSERT INTO native_archives(kind,id,metadata,payload)
            SELECT 'match','guest-' || n,jsonb_build_object('c',c,'r',r,'puzzle',null,
              'data',((data::jsonb - 'winner') ||
              jsonb_build_object('id','guest-' || n,'guestExpiresAt',1))::text),''
            FROM archived_matches CROSS JOIN generate_series(1,16) n WHERE id='old-1'",
            )
            .await
            .unwrap();
            let mut undo = Socket::stamp(&result);
            undo["to"] = 0.into();
            player.send("rewind", undo).await;
            player
                .next(|e| {
                    e["games"]
                        .as_array()
                        .is_some_and(|rows| rows.iter().any(|v| v["id"] == "old-2000"))
                })
                .await;
            db.batch_execute("UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',
                to_jsonb(jsonb_set((metadata->>'data')::jsonb,'{replayExpiresAt}','1')::text))
                WHERE kind='match' AND id='old-1'").await.unwrap();
            player.send("solo", setup.clone()).await;
            db.batch_execute(
                r#"UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',
                to_jsonb(((metadata->>'data')::jsonb - 'winner' || '{"replayExpiresAt":1}')::text))
            WHERE kind='match' AND id IN (SELECT 'old-' || n FROM generate_series(2,15) n)"#,
            )
            .await
            .unwrap();
            player
                .reject("solo", setup.clone(), "2,000 unexpired")
                .await;
            db.batch_execute("UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',
                to_jsonb(jsonb_set((metadata->>'data')::jsonb,'{replayExpiresAt}','1')::text))
                WHERE kind='match' AND id='old-16'").await.unwrap();
            player.reject("solo", setup, "16 open matches").await;
        })
    })
    .await
}
#[cfg(feature = "native-metrics")]
mod telemetry;

//! Account fixtures use the HTTP listener's cookie admission and a real
//! socket on the same replica. Provider configuration is scoped to the
//! calling task, so unrelated tests retain their normal origin policy.
use super::*;
use crate::app::AccountResponse;
use crate::http::fixture::Browser;
use crate::native::testdb::{Node, Socket};

pub(super) const ORIGIN: &str = "https://example.test";
pub(super) const PASSWORD: &str = "station nineteen";

#[derive(Clone, Copy)]
pub(super) struct Api<'a> {
    pub(super) node: &'a Node,
    pub(super) registration: bool,
    pub(super) google: bool,
    pub(super) origin: &'static str,
    pub(super) address: &'static str,
    pub(super) sent_origin: Option<&'static str>,
}

pub(super) fn public_site(node: &Node) -> Api<'_> {
    Api {
        node,
        registration: true,
        google: false,
        origin: ORIGIN,
        address: "127.0.0.1",
        sent_origin: None,
    }
}

pub(super) fn local(node: &Node) -> Api<'_> {
    Api {
        origin: "http://localhost:4310",
        ..public_site(node)
    }
}

pub(super) fn provider(node: &Node) -> Api<'_> {
    Api {
        google: true,
        ..public_site(node)
    }
}

pub(super) fn proof(subject: &str, email: &str) -> String {
    google::test_proof(ORIGIN, subject, &email.to_ascii_lowercase(), false)
}

pub(super) async fn link(db: &Client, email: &str, subject: Option<&str>) -> String {
    let token = secret().unwrap();
    let purpose = if subject.is_some() {
        "google-email"
    } else {
        "verify"
    };
    db.execute("INSERT INTO email_verifications(token,email,purpose,google_subject,expires) VALUES($1,$2,$3,$4,now()+interval '15 minutes')",
       &[&digest(&token),&email,&purpose,&subject]).await.unwrap();
    token
}

pub(super) async fn signup(db: &Client, name: &str) -> Value {
    json!({"username":name,"password":PASSWORD,"emailToken":link(db,&format!("{}@example.org",name.to_lowercase()),None).await})
}

pub(super) trait BrowserResponse {
    fn cookie(&self, name: &str) -> String;
    fn login(&self) -> String;
    fn guest(&self) -> String;
}

impl BrowserResponse for AccountResponse {
    fn cookie(&self, name: &str) -> String {
        self.headers
            .iter()
            .filter(|(k, _)| k == "set-cookie")
            .find_map(|(_, v)| {
                let pair = v.split(';').next()?;
                (pair.split_once('=')?.0 == name).then(|| pair.to_owned())
            })
            .unwrap_or_default()
    }
    fn login(&self) -> String {
        assert_eq!(self.status, 200, "{}", self.body);
        let login = self.cookie("__Host-netrunner");
        let token = if login.is_empty() {
            self.cookie("netrunner")
        } else {
            login
        };
        assert!(token.len() > 43, "no session cookie for {}", self.body);
        token
    }
    fn guest(&self) -> String {
        self.cookie(GUEST)
    }
}

impl Api<'_> {
    pub(super) async fn message(self, db: &mut Client, data: Value, cookie: &str) -> Value {
        let req = self
            .policy()
            .admit("/api/request-verification", cookie, data.to_string().len())
            .await
            .ok()
            .unwrap();
        let execute = REGISTRATION.scope(self.registration, capture_message(db, &req, &data));
        if self.google {
            google::authenticated(execute).await
        } else {
            execute.await
        }
    }

    fn policy(self) -> Browser {
        Browser::new(self.origin, self.registration, self.google)
    }

    pub(super) async fn call(self, op: &str, data: Value, cookie: &str) -> AccountResponse {
        let encoded = data.to_string();
        let mut req = match self
            .policy()
            .admit(&format!("/api/{op}"), cookie, encoded.len())
            .await
        {
            Err(response) => return response,
            Ok(req) => req,
        };
        req.client.network = self.address.into();
        if let Some(origin) = self.sent_origin {
            req.headers.insert("origin".into(), origin.into());
        }
        let execute = async {
            let lease = self.node.0.accounts.acquire().await.unwrap();
            let reply = http(lease, &req, encoded.as_bytes()).await;
            AccountResponse {
                status: reply.status,
                headers: reply.headers,
                body: reply.body,
            }
        };
        let scoped = REGISTRATION.scope(self.registration, Box::pin(execute));
        if self.google {
            google::authenticated(scoped).await
        } else {
            scoped.await
        }
    }
    pub(super) async fn account(self, cookie: &str) -> AccountResponse {
        self.call("account", Value::Null, cookie).await
    }
    pub(super) async fn open(self, cookie: &str, data: Value) -> (Socket, Value) {
        let req = self.policy().admit("/ws", cookie, 0).await.ok().unwrap();
        Socket::open(self.node.0.clone(), req, data).await
    }
    pub(super) async fn socket(self, name: &str, cookie: &str) -> Socket {
        let (socket, hello) = self.open(cookie, json!({"user":name})).await;
        assert!(hello["connectionId"].is_string(), "{hello}");
        socket
    }
    pub(super) async fn guest(self, cookie: &str, digit: char) -> Socket {
        let (socket, hello) = self
            .open(cookie, json!({"token":digit.to_string().repeat(64)}))
            .await;
        assert!(hello["connectionId"].is_string(), "{hello}");
        socket
    }
}

pub(super) async fn historical_room(
    db: &Client,
    node: &Node,
    name: &str,
) -> (Socket, Value, Value, String, String) {
    let mut north = node.peer(&format!("North{name}")).await.socket().await;
    let mut south = node.peer(&format!("South{name}")).await.socket().await;
    let (room, game) = north.deal(&mut south, true).await;
    let api = public_site(node);
    let guest = api.account("").await.guest();
    let owner = digest(&format!(
        "guest\0https://example.test\0{}",
        guest.split_once('=').unwrap().1
    ));
    // Only an old deal can bind a guest to a multiplayer room.
    for table in ["native_matches", "native_rooms"] {
        let query = format!(
            "UPDATE {table} SET data=jsonb_set(data,'{{seats,runner}}',data#>'{{seats,runner}}' || jsonb_build_object('owner',$1::text,'name','Guest','account',false)) WHERE id=$2"
        );
        let id = if table == "native_matches" {
            &game
        } else {
            &room
        };
        assert_eq!(
            db.execute(&query, &[&owner, &id.as_str().unwrap()])
                .await
                .unwrap(),
            1
        );
    }
    db.execute(
        "UPDATE native_matches SET owners=array_replace(owners,$3,$1) WHERE id=$2",
        &[&owner, &game.as_str().unwrap(), &format!("South{name}")],
    )
    .await
    .unwrap();
    (north, room, game, guest, owner)
}

use super::{
    browser::*,
    kdf::{clustered, replicas},
    *,
};
use crate::app::AccountResponse;
use crate::native::{
    rooms::deck::opponent,
    testdb::{Socket, isolated},
};
use trace7_command::Side;

mod profiles;
mod sessions;

const USER: &str = "medic";
const EMAIL: &str = "medic@example.org";

fn data() -> Value {
    let mut draft = opponent(&json!("starter-runner"), Side::Runner).unwrap();
    draft["cards"] = json!({"cleaver":1});
    json!({"custom":{("d".repeat(64)):draft},
        "campaign":{"id":"shift","number":3,"phase":"opening","line":1,"flags":{"contact":"iara"}}})
}

async fn register(api: Api<'_>, db: &Client, saved: Value) -> AccountResponse {
    let mut create = signup(db, USER).await;
    create["token"] = "a".repeat(64).into();
    create["data"] = saved;
    let reply = api.call("register", create, "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply
}

async fn sign_in(api: Api<'_>, password: &str) -> AccountResponse {
    api.call("login", json!({"email":EMAIL,"password":password}), "")
        .await
}

async fn save(api: Api<'_>, cookie: &str, version: i64, profile: Value) -> AccountResponse {
    api.call(
        "profile",
        json!({"user":USER,"version":version,"data":profile}),
        cookie,
    )
    .await
}

fn outcomes(first: &AccountResponse, second: &AccountResponse) -> [u16; 2] {
    let mut codes = [first.status, second.status];
    codes.sort();
    codes
}

async fn closed(socket: &mut Socket) -> Value {
    let closed = socket.next(|f| f.get("close").is_some()).await;
    assert_eq!(closed["close"], 4001);
    closed
}

async fn inspect(socket: &mut Socket, room: &Value) -> Value {
    socket.send("inspect", json!({"room":room})).await
}

async fn version(socket: &mut Socket) -> Value {
    socket.next(|f| f.get("profileVersion").is_some()).await["profileVersion"].clone()
}

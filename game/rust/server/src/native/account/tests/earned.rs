//! Enter via the HTTP cookie boundary on both nodes. Browser-only tokens
//! and claimed perks in signup data cannot authorize a personalization.
use super::{browser::*, *};
use crate::native::testdb::{Node, Socket};

pub(in crate::native) struct GuestAward {
    cookie: String,
    pub(in crate::native) socket: Socket,
}

impl GuestAward {
    pub(in crate::native) async fn begin(node: &Node) -> Self {
        let api = public_site(node);
        let cookie = api.account("").await.guest();
        let socket = api.guest(&cookie, 'a').await;
        Self { cookie, socket }
    }

    pub(in crate::native) async fn reconnect(&self, node: &Node) -> Socket {
        public_site(node).guest(&self.cookie, 'b').await
    }

    pub(in crate::native) async fn claim(
        self,
        db: &Client,
        left: &Node,
        right: &Node,
        options: &Value,
        old: &Value,
        next: &Value,
    ) {
        let a = public_site(left);
        let b = public_site(right);
        let name = "NewPlayer";
        let mut create = signup(db, name).await;
        let claimed =
            json!({"cardAnimations":options["cardAnimations"],"rewards":options["rewards"]});
        create["data"] = claimed.clone();
        let result = {
            let _guard = kdf::FIXTURE.lock().await;
            b.call("register", create, &self.cookie).await
        };
        assert_eq!(result.status, 200, "{}", result.body);
        let owned = json!({"hedge_fund":"Bull market"});
        assert_eq!(result.body["data"], json!({"cardAnimations":owned}));
        let token = result.login();
        let mut player = a.socket(name, &token).await;
        assert_eq!(player.watch(next).await["view"]["side"], "corp");
        assert_eq!(
            player.next(|v| v["lobby"].is_object()).await["lobby"]["rewards"],
            json!(["bull_run"])
        );
        let mut options = options.clone();
        options["match"] = old.clone();
        let rematch = player.send("rematch", options).await;
        let personal = player.watch(&rematch).await;
        assert_eq!(personal["cardBacks"]["corp"], "Koi");
        assert_eq!(personal["cardAnimations"], json!({"corp":owned}));
        for (data, status) in [
            (claimed, 400),
            (
                json!({"cardStyles":{"unlocked":["overdrive_probe"],"equipped":[]}}),
                400,
            ),
            (json!({"cardAnimations":{}}), 200),
        ] {
            let result = a
                .call(
                    "profile",
                    json!({"user":name,"version":1,"data":data}),
                    &token,
                )
                .await;
            assert_eq!(result.status, status, "{}", result.body);
        }
    }
}

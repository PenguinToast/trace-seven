//! A subscription carries capabilities, never a cached permission. Recheck
//! against current settings for every delivery, including chat and rewinds.
use super::{
    Identity, Match, Point, Result, SIDES, Side, UNAVAILABLE, Update, board, now, perspective,
    store::database,
};
use crate::native::commands::identifier;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use tokio_postgres::{Transaction, types::Json};

mod admin;
pub(in crate::native) use admin::read as admin;

const CHAT_CLOSED: &str = "Spectator chat is unavailable.";

impl Match {
    fn public_board(&self) -> bool {
        self.option("listed") == true || self.option("publicSpectators") == true
    }

    fn public_full(&self) -> bool {
        self.public_board()
            && self.option("publicFullInfo") == true
            && identifier(self.option("fullKey")).is_some()
    }

    fn spectator_chat(&self) -> bool {
        self.option("spectators") == true && self.option("allowSpectatorChat") != false
    }

    fn cosmetics(&self, out: &mut Value) {
        out["printings"] = perspective::printings(&self.seats, out);
        for side in SIDES {
            let key = side.name();
            let seat = &self.seats[key];
            out["cardBacks"][key] = seat["cardBack"]
                .as_str()
                .filter(|s| crate::native::rooms::deck::card_back(s))
                .unwrap_or("Classic")
                .into();
            if let Some(animations) = seat.get("cardAnimations") {
                out["cardAnimations"][key] = animations.clone();
            }
        }
    }
    fn viewing(&self, out: &mut Value) {
        self.cosmetics(out);
        if !self.option("room").is_string() {
            return;
        }
        let enabled = self.option("spectators") == true;
        out["private"] =
            (self.option("listed") != true && self.option("publicSeats") != true).into();
        if enabled {
            out["viewing"] = if self.public_board() {
                "public"
            } else {
                "invite"
            }
            .into();
        }
        out["fullInfo"] = (enabled && identifier(self.option("fullKey")).is_some()).into();
        out["publicFullInfo"] = (enabled && self.public_full()).into();
        out["allowSpectatorChat"] = self.spectator_chat().into();
        out["livePointers"] = self.option("livePointers").clone();
    }

    fn authorize_viewer<'a>(&self, owner: &str, frame: &'a Value) -> Result<&'a str> {
        let time = now();
        if frame["match"] != self.id
            || !self.active(time)
            || self.option("replayExpired") == true
            || self
                .option("replayExpiresAt")
                .as_u64()
                .is_some_and(|t| t <= time)
            || !self.option("room").is_string()
            || self.option("spectators") != true
        {
            return Err(UNAVAILABLE.into());
        }
        if self.seat(owner).is_ok() {
            return Err("You have a seat at this table. Select Resume to play.".into());
        }
        let perspective = match frame.get("perspective") {
            None | Some(Value::Null) => "public",
            Some(v) => v
                .as_str()
                .filter(|s| matches!(*s, "public" | "omni" | "corp" | "runner"))
                .ok_or("Invalid perspective")?,
        };
        for name in ["watchKey", "fullKey"] {
            if frame.get(name).is_some() && identifier(&frame[name]).is_none() {
                return Err("Invalid watch key".into());
            }
        }
        let has_key = |name: &str| {
            let (Some(a), Some(b)) = (identifier(self.option(name)), identifier(&frame[name]))
            else {
                return false;
            };
            bool::from(a.as_bytes().ct_eq(b.as_bytes()))
        };
        if (perspective == "public" && (self.public_board() || has_key("watchKey")))
            || self.public_full()
            || has_key("fullKey")
        {
            return Ok(perspective);
        }
        Err("This watch link is unavailable.".into())
    }

    fn observer(
        &self,
        game: &super::ManualMatch,
        point: &Point,
        perspective: &str,
        viewer: Option<&str>,
    ) -> Result<Value> {
        let mut view = perspective::project(&point.views, perspective)?;
        if perspective == "omni" {
            perspective::reveal_decks(game, &mut view);
        }
        let mut brief = json!({
            "id":self.id,"title":self.title,"at":self.at,"revision":self.revision,"branch":self.branch,
            "deckFormats":{"corp":self.deck(Side::Corp)["format"],"runner":self.deck(Side::Runner)["format"]},
            "side":view["side"],"winner":view["winner"],"winCondition":view["winCondition"],"reason":view["reason"],
            "shared":false,"share":false,"rematch":false
        });
        board::omit_nulls(&mut brief);
        let mut out = json!({"brief":brief,"perspective":perspective,"step":self.head,"recordedAt":point.at,"undo":false});
        out["view"] = view;
        for side in SIDES {
            let seat = &self.seats[side.name()];
            let name = seat["name"].as_str().unwrap_or("Guest");
            out["spectator"][side.name()] =
                if self.owner(side) == "AI" || (seat["account"] != true && name == "Guest") {
                    name.to_owned()
                } else if seat["account"] == true {
                    format!("@{name}")
                } else {
                    format!("Guest · {name}")
                }
                .into();
            if perspective == side.name() {
                out["decklist"] = self.deck(side)["cards"].clone();
            }
        }
        if let Some(owner) = viewer {
            self.viewing(&mut out);
            if self.spectator_chat() {
                self.chat_lines(&mut out, owner);
            }
        } else {
            self.cosmetics(&mut out);
            out["admin"] = true.into();
        }
        board::omit_nulls(&mut out);
        Ok(out)
    }
}

// Only seated players receive shareable viewing capabilities.
pub(super) fn player_settings(m: &Match, out: &mut Value) {
    m.viewing(out);
    if m.option("room").is_string() && m.option("spectators") == true {
        out["canCloseViewing"] =
            (m.option("listed") != true || m.option("publicSeats") == true).into();
        for key in ["watchKey", "fullKey"] {
            if let Some(code) = identifier(m.option(key)) {
                out[key] = code.into();
            }
        }
    }
}

async fn load(
    tx: &Transaction<'_>,
    identity: &Identity,
    frame: &Value,
    write: bool,
) -> Result<Match> {
    let id = identifier(&frame["match"]).ok_or(UNAVAILABLE)?;
    if identity.user.is_none() {
        return Err(UNAVAILABLE.into());
    }
    let sql = if write {
        "SELECT data FROM native_matches WHERE id=$1 FOR UPDATE"
    } else {
        "SELECT data FROM native_matches WHERE id=$1"
    };
    let row = tx
        .query_opt(sql, &[&id])
        .await
        .map_err(database)?
        .ok_or(UNAVAILABLE)?;
    let Json(m): Json<Match> = row.try_get(0).map_err(database)?;
    Ok(m)
}

pub(in crate::native) async fn watch(
    tx: &Transaction<'_>,
    identity: &Identity,
    frame: &Value,
) -> Result<Value> {
    let m = load(tx, identity, frame, false).await?;
    let perspective = m.authorize_viewer(&identity.owner, frame)?;
    let (game, point) = m.position(tx, m.head).await?;
    m.observer(&game, &point, perspective, Some(&identity.owner))
}

pub(in crate::native) async fn chat(
    tx: &Transaction<'_>,
    identity: &Identity,
    frame: &Value,
    subscription: &Value,
) -> Result<Update> {
    let mut m = load(tx, identity, frame, true).await?;
    if m.id != frame["match"] || !m.spectator_chat() {
        return Err(CHAT_CLOSED.into());
    }
    m.authorize_viewer(&identity.owner, subscription)?;
    let n = m.chat(identity, None, frame)?;
    m.persist(tx).await?;
    let (game, point) = m.position(tx, m.head).await?;
    Ok(m.publish(&game, &point, n, false))
}

pub(in crate::native) async fn log(
    tx: &Transaction<'_>,
    identity: &Identity,
    frame: &Value,
    subscription: &Value,
) -> Result<Value> {
    let m = load(tx, identity, frame, false).await?;
    let missing = "Open the live board first";
    let perspective = m
        .authorize_viewer(&identity.owner, subscription)
        .map_err(|_| missing)?;
    if frame["match"] != m.id || frame["perspective"] != perspective {
        return Err(missing.into());
    }
    m.spectator_log(tx, perspective, frame).await
}

pub(in crate::native) async fn close(
    tx: &Transaction<'_>,
    identity: &Identity,
    frame: &Value,
) -> Result<Update> {
    let id = identifier(&frame["match"]).ok_or(UNAVAILABLE)?;
    let mut m = Match::load(tx, id, &identity.owner, true).await?;
    let room = m.option("room").as_str().ok_or(UNAVAILABLE)?.to_owned();
    if m.option("spectators") != true {
        return Err("Spectating is already closed".into());
    }
    let row = tx
        .query_opt(
            "SELECT data FROM native_rooms WHERE id=$1 FOR UPDATE",
            &[&room],
        )
        .await
        .map_err(database)?
        .ok_or(UNAVAILABLE)?;
    let Json(mut saved): Json<Value> = row.try_get(0).map_err(database)?;
    if saved["match"] != id || saved["id"] != room {
        return Err("This room has moved on".into());
    }
    match frame["scope"].as_str() {
        Some("all") => {
            if saved["private"] != true && saved["publicSeats"] != true {
                return Err("Public games always allow public-card viewing.".into());
            }
            saved["private"] = true.into();
            saved["spectators"] = false.into();
            saved["publicSpectators"] = false.into();
            saved.as_object_mut().unwrap().remove("watchInvite");
            m.settings.insert("spectators".into(), false.into());
            m.settings.remove("publicSpectators");
            m.settings.remove("watchKey");
        }
        Some("full") if m.option("fullKey").is_string() => {}
        _ => return Err("Invalid viewing scope".into()),
    }
    saved["fullInfo"] = false.into();
    saved["publicFullInfo"] = false.into();
    m.settings.remove("fullKey");
    m.settings.remove("publicFullInfo");
    tx.execute(
        "UPDATE native_rooms SET data=$2 WHERE id=$1",
        &[&room, &Json(saved)],
    )
    .await
    .map_err(database)?;
    m.persist(tx).await?;
    let (game, point) = m.position(tx, m.head).await?;
    Ok(m.publish(&game, &point, Value::Null, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Match {
        serde_json::from_value(json!({
            "id":"game", "room":"table", "title":"Title", "at":100, "seed":"not-for-viewers",
            "revision":0, "branch":0, "head":0, "score":null, "spectators":true,
            "seats":{"corp":{"name":"C","owner":"player1","account":true,"deck":{"format":"system_gateway","cards":{"private-list":1}}},
                "runner":{"name":"R","owner":"player2","account":true,"deck":{"format":"system_gateway","cards":{"second-list":1}}}},
            "watchKey":"board_grant", "fullKey":"full_grant", "livePointers":true
        })).unwrap()
    }

    #[tokio::test]
    #[ignore = "requires checkout-local PostgreSQL"]
    async fn admin_watch_rechecks_membership_and_never_acquires_the_table() {
        use crate::native::{KEY, admin::board, commands::Error};
        crate::native::testdb::isolated(|mut db|async move{
            KEY.get_or_init(||[42;32]);
            let tx=db.transaction().await.unwrap();
            tx.batch_execute("INSERT INTO accounts(owner,username,recovery,profile) VALUES('staff','Staff','abc','{}')").await.unwrap();
            let who=Identity{owner:"staff".into(),user:Some("Staff".into()),session:None};
            let mut m=table();
            m.settings.insert("spectators".into(),false.into());
            for side in ["corp","runner"]{m.seats[side]["deck"]["format"]="starter".into();}
            let game=super::super::fixed_game(&m.seed,"starter");
            tx.execute("INSERT INTO native_matches(id,data,owners,updated) VALUES('game',$1,ARRAY['player1','player2'],100)",&[&Json(&m)]).await.unwrap();
            m.record(&tx,&game,-1,None,None,super::super::Timing::manual()).await.unwrap();
            let p=json!({"admin":true,"match":"game","revision":0,"branch":0,"formatVersion":3});
            assert!(matches!(board(&tx,&who,None,"adminSpectate",&p).await,Err(Error::Message(e)) if e=="Admin access required."));
            tx.batch_execute("INSERT INTO admin_accounts(owner) VALUES('staff')").await.unwrap();
            assert!(board(&tx,&who,None,"adminLog",&p).await.is_err());
            let elevated=board(&tx,&who,None,"adminSpectate",&p).await.unwrap().value;
            assert_eq!(elevated["admin"],true);
            assert_eq!(elevated["view"]["actions"],json!([]));
            for key in ["chat","allowSpectatorChat","fullKey","watchKey","livePointers","decklist","canCloseViewing"]{
                assert!(elevated.get(key).is_none());
            }
            let log=board(&tx,&who,Some(&p),"adminLog",&p).await.unwrap().value;
            assert_eq!(log,elevated["view"]["log"]);
            let tape=board(&tx,&who,None,"adminReplay",&p).await.unwrap().value;
            assert_eq!(tape["perspective"],"omni");
            for side in ["corp","runner"]{assert!(elevated["view"][side]["deckOrder"].is_array());}
            for private in ["player1","player2","_grant","not-for-viewers","private-list","second-list"]{
                assert!(!elevated.to_string().contains(private)&&!tape.to_string().contains(private));
            }
            tx.batch_execute("DELETE FROM admin_accounts").await.unwrap();
            for op in ["adminReplay","adminUpdate","adminLog"]{
                assert!(matches!(board(&tx,&who,Some(&p),op,&p).await,Err(Error::Message(e)) if e=="Admin access required."));
            }
        }).await;
    }
    #[test]
    fn board_invitation_cannot_escalate_and_revoked_grants_stop_working() {
        let mut m = table();
        let mut frame = json!({"match":"game","watchKey":"board_grant"});
        assert_eq!(m.authorize_viewer("viewer", &frame).unwrap(), "public");
        assert!(m.authorize_viewer("player1", &frame).is_err());
        for perspective in ["corp", "runner", "omni"] {
            frame["perspective"] = perspective.into();
            assert!(m.authorize_viewer("viewer", &frame).is_err());
        }
        frame["fullKey"] = "full_grant".into();
        assert_eq!(m.authorize_viewer("viewer", &frame).unwrap(), "omni");
        m.settings.insert("listed".into(), true.into());
        m.settings.insert("publicFullInfo".into(), true.into());
        assert!(
            m.authorize_viewer("other", &json!({"match":"game","perspective":"runner"}))
                .is_ok()
        );
        m.settings.remove("fullKey");
        assert!(m.authorize_viewer("viewer", &frame).is_err());
        frame["perspective"] = "public".into();
        assert!(m.authorize_viewer("viewer", &frame).is_ok());
        m.settings.insert("spectators".into(), false.into());
        assert!(m.authorize_viewer("viewer", &frame).is_err());
    }

    #[test]
    fn live_opening_is_read_only_and_has_no_keys_or_hidden_hands() {
        let m = table();
        let game = super::super::fixed_game("spectator", "starter");
        let point = Point {
            anchors: Default::default(),
            frame: trace7_live::manual::Binding {
                id: &m.id,
                key: &[37; 32],
                seed: "spectator",
                formats: ["starter"; 2],
                step: 0,
            }
            .save_step(&game, &(), None)
            .unwrap()
            .1,
            timing: super::super::Timing::manual(),
            parent: -1,
            at: 100,
            decision: None,
            views: SIDES.map(|s| board::view(&game, s)),
        };
        let out = m.observer(&game, &point, "public", Some("viewer")).unwrap();
        assert_eq!(out["view"]["actions"], json!([]));
        assert_eq!(out["livePointers"], true);
        assert_eq!(out["undo"], false);
        for hidden in [
            "player1",
            "player2",
            "_grant",
            "not-for-viewers",
            "private-list",
            "second-list",
        ] {
            assert!(!out.to_string().contains(hidden));
        }
        for side in ["corp", "runner"] {
            let hand = out["view"][side]["hand"].as_array().unwrap();
            assert!(hand.len() >= 4 && hand.iter().all(|face| face.get("id").is_none()));
            let private = m.observer(&game, &point, side, Some("viewer")).unwrap();
            assert!(out["view"][side].get("deckOrder").is_none());
            assert!(private["view"][side].get("deckOrder").is_none());
            assert_eq!(private["decklist"], m.seats[side]["deck"]["cards"]);
            assert!(private["view"][side]["hand"][0]["id"].is_string());
            assert!(!private.to_string().contains("_grant"));
        }
        let omni = m.observer(&game, &point, "omni", Some("viewer")).unwrap();
        assert!(omni.get("decklist").is_none());
        for side in ["corp", "runner"] {
            assert!(omni["view"][side]["hand"][0]["id"].is_string());
            let player = &omni["view"][side];
            assert_eq!(
                player["deckOrder"].as_array().unwrap().len(),
                player["deck"]
            );
        }
    }

    #[test]
    fn spectator_chat_has_a_separate_budget_and_stops_on_rematch() {
        let mut m = table();
        let listener = Identity {
            user: Some("Observer".into()),
            owner: "viewer".into(),
            session: None,
        };
        let player = Identity {
            user: Some("C".into()),
            owner: "player1".into(),
            session: None,
        };
        let frame = json!({"text":"hello","owner":"player1","name":"forged","side":"corp"});
        for i in 1..=6 {
            assert_eq!(m.chat(&listener, None, &frame).unwrap(), i);
        }
        assert!(m.chat(&listener, None, &frame).is_err());
        assert_eq!(m.chat(&player, Some(Side::Corp), &frame).unwrap(), 7);
        let mut out = json!({});
        m.chat_lines(&mut out, "viewer");
        assert_eq!(out["chat"][0]["name"], "Observer");
        assert_eq!(out["chat"][0]["mine"], true);
        assert!(out["chat"][0].get("side").is_none());
        assert!(out["chat"][0].get("owner").is_none());
        assert_eq!(out["chat"][6]["side"], "corp");
        m.settings.insert("votes".into(), json!(["corp", "runner"]));
        assert!(m.chat(&player, Some(Side::Corp), &frame).is_err());
    }
}

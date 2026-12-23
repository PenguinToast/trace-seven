//! Transactional reward history. Run the original turn and branch scripts
//! on separate authenticated sessions, including a database rollback.
use super::*;
use crate::native::{
    matches,
    rooms::deck::{Seat, Style},
};
use tokio_postgres::{Client, GenericClient};

async fn earned(db: &(impl GenericClient + Sync), owner: &str) -> Vec<String> {
    db.query(
        "SELECT id FROM player_rewards WHERE owner=$1 ORDER BY id",
        &[&owner],
    )
    .await
    .unwrap()
    .iter()
    .map(|r| r.get(0))
    .collect()
}

async fn animation(db: &mut Client, p: &Peer, card: &str, name: &str, unlocked: bool) {
    let tx = db.transaction().await.unwrap();
    let seat: Seat = serde_json::from_value(
        json!({"owner":p.identity.owner,"account":true,"name":"Player","deck":{}}),
    )
    .unwrap();
    let pins = json!({(card):name});
    let selection = Style::select(&tx, &seat, &json!({"cardAnimations":pins}))
        .await
        .unwrap();
    assert_eq!(selection.card_animations, unlocked.then_some(pins));
}

struct Pair<'a> {
    c: &'a Peer,
    r: &'a Peer,
}
impl<'a> Pair<'a> {
    async fn current(&self, s: &Session) -> (&'a Peer, Value) {
        let snap = s.watch(self.c).await;
        if snap["view"]["decision"] == "runner" {
            (self.r, s.watch(self.r).await)
        } else {
            (self.c, snap)
        }
    }
    async fn script(&self, s: &Session, steps: &[&str]) {
        for &command in steps {
            let (peer, state) = self.current(s).await;
            let menu = actions(&state);
            let row = menu
                .iter()
                .find(|a| match command {
                    "pay" => a["answer"] == true,
                    "decline-pay" => a["answer"] == false,
                    "run" => a["kind"] == "run" && a["server"] == "archives",
                    "discard-pal" => a["kind"] == "select" && a["id"] == "palisade",
                    _ => ["kind", "id", "server", "access", "mode"]
                        .iter()
                        .any(|k| a[*k] == command),
                })
                .unwrap_or_else(|| {
                    panic!(
                        "missing {command} on {} in {}: {}",
                        state["view"]["decision"], state["view"]["phase"], state["view"]["actions"]
                    )
                });
            peer.send("move", s.stamp(&state, json!({"key":row["key"]})))
                .await;
        }
    }
    async fn lead(&self, s: &Session) {
        self.script(
            s,
            &[
                "keep",
                "keep",
                "credit",
                "credit",
                "credit",
                "end-turn",
                "discard-pal",
                "run",
                "continue",
                "choice",
                "choice",
                "choice",
                "credit",
                "credit",
                "credit",
                "end-turn",
            ],
        )
        .await;
        let view = s.watch(self.c).await;
        assert_eq!(view["view"]["runner"]["points"], 4);
        assert_eq!(view["view"]["corp"]["points"], 0);
    }
    async fn rewind(&self, s: &Session, by_runner: bool, to: &Value) {
        let (requester, other) = if by_runner {
            (self.r, self.c)
        } else {
            (self.c, self.r)
        };
        let args = s.stamp(&s.watch(requester).await, json!({"to":to}));
        requester.send("rewind", args).await;
        let state = s.watch(other).await;
        if let Some(vote) = state.get("rewind") {
            other
                .send(
                    "answer",
                    s.stamp(&state, json!({"proposal":vote["proposal"],"agree":true})),
                )
                .await;
        }
        assert_eq!(&s.watch(other).await["step"], to);
    }
}

fn archives() -> Value {
    json!({"corp":{"hand":["hedge_fund","hedge_fund","palisade"],"discard":["offworld_office","offworld_office"]}})
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn qualifying_progress_is_private_and_only_a_committed_win_unlocks_bull_run() {
    testdb::replicas(|mut db, left, _| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[])
            .await
            .unwrap();
        let pair = Pair { c: &c, r: &r };
        let s = placed(&mut db, "rewards", archives(), |_| {}).await;
        pair.lead(&s).await;
        let target = s.watch(&c).await["step"].clone();
        let twice = ["hedge_fund", "hedge_fund"];
        pair.script(&s, &twice).await;
        let guest = left.peer("Observer").await;
        assert_eq!(
            s.watch(&c).await["pendingAchievements"],
            json!(["bull_run"])
        );
        assert!(s.watch(&r).await.get("pendingAchievements").is_none());
        assert!(
            guest
                .send("spectate", json!({"match":s.0}))
                .await
                .get("pendingAchievements")
                .is_none()
        );
        assert!(earned(&db, "first").await.is_empty());
        pair.rewind(&s, false, &target).await;
        assert!(s.watch(&c).await.get("pendingAchievements").is_none());
        pair.script(&s, &twice[..1]).await;
        assert!(s.watch(&c).await.get("pendingAchievements").is_none());
        s.act(&r, "concede").await;
        assert!(earned(&db, "first").await.is_empty());
        pair.rewind(&s, false, &target).await;
        pair.script(&s, &twice).await;
        s.act(&c, "concede").await;
        assert!(earned(&db, "first").await.is_empty());
        pair.rewind(&s, false, &target).await;
        pair.script(&s, &twice).await;
        let args = s.stamp(&s.watch(&r).await, json!({"key":"concede"}));
        let tx = db.transaction().await.unwrap();
        matches::handle(&tx, &r.identity, "move", &args)
            .await
            .unwrap();
        assert_eq!(earned(&tx, "first").await, ["bull_run"]);
        tx.rollback().await.unwrap();
        assert!(earned(&db, "first").await.is_empty());
        let mut owner = c.socket().await;
        let mut opponent = r.socket().await;
        let mut public = guest.socket().await;
        let before = owner.send("watch", json!({"match":s.0})).await;
        opponent.send("watch", json!({"match":s.0})).await;
        public.send("spectate", json!({"match":s.0})).await;
        opponent.send("move", args).await;
        let rev = revision(&before) as i32 + 1;
        let own = owner.revision(&s.0, rev).await;
        assert_eq!(own["rewards"], json!(["bull_run"]));
        for field in ["pendingAchievements", "cardAnimations"] {
            assert!(own.get(field).is_none());
        }
        for other in [
            opponent.revision(&s.0, rev).await,
            public.revision(&s.0, rev).await,
        ] {
            assert!(!other.to_string().contains("bull_run"));
        }
        assert!(earned(&db, "second").await.is_empty());
        let tape = c
            .send("replay", json!({"match":s.0,"perspective":"corp"}))
            .await;
        assert!(!tape.to_string().contains("bull_run"));
        pair.rewind(&s, false, &target).await;
        assert_eq!(earned(&db, "first").await, ["bull_run"]);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn rock_bottom_needs_the_borehole_win_and_not_a_concession() {
    testdb::replicas(|mut db, left, _| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[]).await.unwrap();
        let pair = Pair { c: &c, r: &r };
        for concede in [true, false] {
            let s = placed(
                &mut db,
                "borehole",
                json!({"corp":{"credits":7},"servers":[{"id":"remote1","root":["superdeep_borehole"]}]}),
                |seats| seats["corp"]["deck"]["cards"]["superdeep_borehole"] = 1.into(),
            )
            .await;
            for _ in 0..160 {
                let (p, snap) = pair.current(&s).await;
                if snap["brief"].get("winner").is_some() {
                    break;
                }
                let v = &snap["view"];
                assert!(v["turn"].as_i64().unwrap() <= 7);
                if concede && v["corp"]["badPub"] == 1 {
                    s.act(&r, "concede").await;
                    break;
                }
                let rows = actions(&snap);
                let choice = rows
                    .iter()
                    .find(|a| a["kind"] == "rez" && a["id"] == "superdeep_borehole")
                    .or_else(|| {
                        rows.iter()
                            .find(|a| matches!(a["kind"].as_str(), Some("keep" | "end-turn" | "select" | "continue" | "credit")))
                    })
                    .unwrap_or_else(|| panic!("{}: {rows:?}", v["phase"]));
                p.send("move", s.stamp(&snap, json!({"key":choice["key"]}))).await;
            }
            let v = s.watch(&c).await;
            assert_eq!(v["brief"]["winner"], "corp");
            assert_eq!(
                v["brief"]["winCondition"],
                if concede { "concession" } else { "superdeep_borehole" }
            );
            assert_eq!(v.get("rewards").cloned(), (!concede).then(|| json!(["rock_bottom"])));
            animation(&mut db, &c, "superdeep_borehole", "Molten core", !concede).await;
            animation(&mut db, &r, "superdeep_borehole", "Molten core", false).await;
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_sabotage_needs_a_failed_draw_after_the_same_branch_is_committed() {
    testdb::replicas(|mut db, left, _| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[])
            .await
            .unwrap();
        let pair = Pair { c: &c, r: &r };
        let s = placed(
            &mut db,
            "Chastushka",
            json!({"runner":{"hand":["chastushka"]}}),
            |seats| {
                seats["corp"]["deck"]["cards"] = json!({"hedge_fund":10});
                seats["runner"]["deck"]["cards"]["chastushka"] = 1.into();
            },
        )
        .await;
        pair.script(
            &s,
            &[
                "keep",
                "keep",
                "credit",
                "credit",
                "credit",
                "end-turn",
                "select",
                "chastushka",
                "continue",
            ],
        )
        .await;
        let target = s.watch(&c).await["step"].clone();
        pair.script(&s, &["choice"]).await;
        assert_eq!(s.watch(&c).await["view"]["corp"]["deck"], 0);
        animation(&mut db, &r, "chastushka", "Shattered glass", false).await;
        s.act(&c, "concede").await;
        assert_eq!(s.watch(&r).await["brief"]["winner"], "runner");
        animation(&mut db, &r, "chastushka", "Shattered glass", false).await;
        pair.rewind(&s, false, &target).await;
        assert!(s.watch(&r).await.get("pendingAchievements").is_none());
        pair.script(&s, &["choice", "credit", "credit", "credit", "end-turn"])
            .await;
        let end = s.watch(&r).await;
        assert_eq!(end["brief"]["winCondition"], "exhaustion");
        assert_eq!(end["rewards"], json!(["burn_after_reading"]));
        animation(&mut db, &r, "chastushka", "Shattered glass", true).await;
        animation(&mut db, &c, "chastushka", "Shattered glass", false).await;
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn measured_response_needs_the_paid_and_lethal_branch_across_a_restart() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[])
            .await
            .unwrap();
        let pair = Pair { c: &c, r: &r };
        let mut setup = archives();
        let card = "measured_response";
        setup["corp"]["hand"] = json!([card, card, card, "palisade"]);
        setup["corp"]["credits"] = 12.into();
        let s = placed(&mut db, "response", setup, |seats| {
            seats["corp"]["deck"]["cards"][card] = 3.into()
        })
        .await;
        pair.lead(&s).await;
        pair.script(&s, &[card]).await;
        let target = s.watch(&c).await["step"].clone();
        pair.script(&s, &["pay"]).await;
        assert_eq!(s.watch(&r).await["view"]["runner"]["credits"], 0);
        pair.rewind(&s, true, &target).await;
        pair.script(&s, &["decline-pay", card, "decline-pay"]).await;
        assert_eq!(s.watch(&c).await["brief"]["winCondition"], "flatline");
        animation(&mut db, &c, card, "Blast radius", false).await;
        pair.rewind(&s, true, &target).await;
        pair.script(&s, &["pay"]).await;
        animation(&mut db, &c, card, "Blast radius", false).await;
        let c = right.resume(&c);
        let r = right.resume(&r);
        let pair = Pair { c: &c, r: &r };
        pair.script(&s, &[card]).await;
        let state = s.watch(&r).await;
        assert_eq!(state["view"]["runner"]["hand"].as_array().unwrap().len(), 1);
        pair.script(
            &s,
            &[
                "credit", "end-turn", "run", "continue", "credit", "credit", "credit", "end-turn",
                card,
            ],
        )
        .await;
        assert_eq!(s.watch(&c).await["brief"]["winCondition"], "flatline");
        animation(&mut db, &c, card, "Blast radius", false).await;
        pair.rewind(&s, false, &state["step"]).await;
        pair.script(&s, &[card]).await;
        let end = s.watch(&c).await;
        assert_eq!(end["brief"]["winCondition"], "flatline");
        assert_eq!(end["rewards"], json!(["no_refunds"]));
        animation(&mut db, &c, card, "Blast radius", true).await;
        animation(&mut db, &r, card, "Blast radius", false).await;
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn deep_dive_needs_two_steals_on_one_activation_across_cold_branches() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[]).await.unwrap();
        let pair = Pair { c: &c, r: &r };
        let dive = "deep_dive";
        let office = "offworld_office";
        let message = "send_a_message";
        let s = placed(
            &mut db,
            "dive",
            json!({
                "corp":{"hand":["hedge_fund","hedge_fund","hedge_fund","government_subsidy","government_subsidy","government_subsidy","palisade"],"discard":[office,office]},
                "runner":{"hand":["running_hot",dive,dive,dive]}
            }),
            |seats| {
                for side in ["corp", "runner"] {
                    seats[side]["deck"]["format"] = "standard".into();
                }
                seats["corp"]["deck"]["cards"] = json!({"hedge_fund":3,"government_subsidy":3,"palisade":2,(office):3,(message):1});
                seats["runner"]["deck"]["cards"]["running_hot"] = 1.into();
                seats["runner"]["deck"]["cards"][dive] = 3.into();
            },
        )
        .await;
        pair.script(
            &s,
            &[
                "keep",
                "keep",
                "credit",
                "credit",
                "credit",
                "end-turn",
                "select",
                "running_hot",
                "hq",
                "continue",
                "leave",
                "rd",
                "continue",
                "leave",
                "archives",
                "continue",
                "choice",
                "steal",
                "steal",
                dive,
            ],
        )
        .await;
        let target = s.watch(&r).await["step"].clone();
        for line in [&[office, "steal", "decline", "rd", "continue", "steal"][..], &["palisade", "leave", message, "steal"]] {
            pair.script(&s, line).await;
            assert_eq!(s.watch(&r).await["brief"]["winCondition"], "points");
            animation(&mut db, &r, dive, "Undertow", false).await;
            pair.rewind(&s, true, &target).await;
            let saved = solo::saved(&db, &s).await;
            assert!(!saved["rewardProgress"]["dives"].as_array().is_some_and(|a| !a.is_empty()));
        }
        pair.script(&s, &[office, "steal"]).await;
        let second = s.watch(&r).await["step"].clone();
        pair.script(&s, &["decline", dive, message, "steal"]).await;
        assert_eq!(s.watch(&r).await["brief"]["winCondition"], "points");
        animation(&mut db, &r, dive, "Undertow", false).await;
        pair.rewind(&s, true, &second).await;
        pair.script(&s, &[message]).await;
        animation(&mut db, &r, dive, "Undertow", false).await;
        let c = right.resume(&c);
        let r = right.resume(&r);
        let pair = Pair { c: &c, r: &r };
        let saved = solo::saved(&db, &s).await;
        let dives = &saved["rewardProgress"]["dives"];
        assert_eq!(dives.as_array().unwrap().len(), 1);
        assert!(dives[0][0].is_u64());
        let prior_action = {
            let tx = db.transaction().await.unwrap();
            let m=matches::Match::load(&tx, &s.0,"second",false).await.unwrap();
            let (game,_) = Box::pin(m.position(&tx,m.head)).await.unwrap();
            game.trusted_game().journal_action(dives[0][0].as_u64().unwrap())
        };
        assert!(dives[0].get("playAt").is_none());
        pair.script(&s, &["steal"]).await;
        assert_eq!(&solo::saved(&db, &s).await["rewardProgress"]["dives"], dives);
        assert_eq!(s.watch(&r).await["rewards"], json!(["double_dip"]));
        animation(&mut db, &r, dive, "Undertow", true).await;
        animation(&mut db, &c, dive, "Undertow", false).await;
        for (p, side) in [(&c, "corp"), (&r, "runner")] {
            let tape = p.send("replay", json!({"match":s.0,"perspective":side})).await;
            let views = tape["views"].as_array().unwrap();
            let end = views.last().unwrap();
            let play = &end["resultAction"];
            assert_eq!(play["kind"], "play");
            assert_eq!(play["id"], dive);
            assert_eq!(play["key"], prior_action);
            assert_eq!(end["agendaWin"]["previous"], 6);
            assert_eq!(end["agendaWin"]["source"], message);
            for print in [message, office] {
                let steal = views
                    .iter()
                    .rev()
                    .flat_map(|v| v["events"].as_array().into_iter().flatten().rev())
                    .find(|e| e["kind"] == "steal" && e["id"] == print)
                    .unwrap();
                assert_eq!(&steal["action"], play);
            }
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_guest_keeps_an_earned_animation_after_expiry_but_needs_signup_to_use_it() {
    use crate::native::{account::GuestAward, rooms::deck::opponent};
    use trace7_command::Side;
    testdb::clustered(|mut db, left, right| {
        Box::pin(async move {
            let mut guest = GuestAward::begin(&left).await;
            let options = json!({
                "side":"corp","level":0,"deck":opponent(&json!("starter-corp"),Side::Corp).unwrap(),
                "enemy":opponent(&json!("starter-runner"),Side::Runner).unwrap(),
                "cardAnimations":{"hedge_fund":"Bull market","sure_gamble":"Chip toss"},
                "cardBack":"Koi","account":true,"rewards":["bull_run","all_in"]
            });
            let first = guest.socket.send("solo", options.clone()).await;
            assert!(
                guest
                    .socket
                    .watch(&first)
                    .await
                    .get("cardAnimations")
                    .is_none()
            );
            let old = Session(first.as_str().unwrap().into());
            let mut baseline = solo::saved(&db, &old).await;
            let owner = baseline["seats"]["corp"]["owner"]
                .as_str()
                .unwrap()
                .to_owned();
            let c = left.peer("first").await;
            let r = left.peer("second").await;
            let s = placed(&mut db, "rewards", archives(), |_| {}).await;
            Pair { c: &c, r: &r }.lead(&s).await;
            // Use the guest's authenticated deal for both actual operations,
            // the winning commit, expiry and subsequent account creation.
            let mut saved = solo::saved(&db, &s).await;
            saved["seats"] = baseline["seats"].clone();
            saved["level"] = 0.into();
            saved["guestExpiresAt"] = baseline["guestExpiresAt"].clone();
            for field in ["room", "listed", "spectators", "watchKey", "fullKey"] {
                saved.as_object_mut().unwrap().remove(field);
            }
            db.execute(
                "UPDATE native_matches SET data=$2,owners=ARRAY[$3::text] WHERE id=$1",
                &[&s.0, &saved, &owner],
            )
            .await
            .unwrap();
            let id = json!(s.0);
            for _ in 0..2 {
                let snap = guest.socket.watch(&id).await;
                let fund = offer(&snap, |a| a["id"] == "hedge_fund");
                guest
                    .socket
                    .send("move", s.stamp(&snap, json!({"key":fund["key"]})))
                    .await;
            }
            let tx = db.transaction().await.unwrap();
            let mut m = matches::Match::load(&tx, &s.0, &owner, true).await.unwrap();
            let (mut game, point) = Box::pin(m.position(&tx, m.head)).await.unwrap();
            Box::pin(m.advance(
                &tx,
                &mut game,
                &point,
                trace7_rules::Side::Runner,
                matches::timeline::Input::Concede,
            ))
            .await
            .unwrap();
            m.persist(&tx).await.unwrap();
            tx.commit().await.unwrap();
            assert_eq!(
                guest.socket.watch(&id).await["rewards"],
                json!(["bull_run"])
            );
            let mut expired = solo::saved(&db, &s).await;
            expired["guestExpiresAt"] = 1.into();
            solo::replace(&db, &s, &expired).await;
            matches::retention::maintain_at(&mut db, &s.0, crate::native::now())
                .await
                .unwrap();
            assert!(guest.socket.request("watch", json!({"match":s.0})).await["error"].is_string());
            let mut returning = guest.reconnect(&right).await;
            let next = returning.send("solo", options.clone()).await;
            assert_eq!(
                returning.next(|v| v["lobby"].is_object()).await["lobby"]["rewards"],
                json!(["bull_run"])
            );
            let fresh = returning.watch(&next).await;
            assert!(fresh.get("cardAnimations").is_none());
            assert_eq!(fresh["cardBacks"]["corp"], "Classic");
            let owned = json!({"hedge_fund":"Bull market"});
            baseline["seats"]["corp"]["cardBack"] = "Orbit".into();
            baseline["seats"]["corp"]["cardAnimations"] = owned.clone();
            solo::replace(&db, &old, &baseline).await;
            returning.play(&first, "concede").await;
            for mut args in [json!({}), options.clone()] {
                args["match"] = first.clone();
                let again = returning.send("rematch", args).await;
                let deal = returning.watch(&again).await;
                assert_eq!(deal["cardBacks"]["corp"], "Classic");
                assert!(deal.get("cardAnimations").is_none());
            }
            let tape = returning
                .send("replay", json!({"match":first,"perspective":"corp"}))
                .await;
            assert_eq!(tape["cardBacks"]["corp"], "Orbit");
            assert_eq!(tape["cardAnimations"], json!({"corp":owned}));
            guest
                .claim(&db, &left, &right, &options, &first, &next)
                .await;
            assert_eq!(earned(&db, &owner).await, ["bull_run"]);
        })
    })
    .await;
}

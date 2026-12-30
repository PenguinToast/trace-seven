//! Exercise job transitions and signed head recovery in an isolated
//! database. Each command opens a new transaction and reloads the match.
use super::super::{Input, ManualMatch, Point};
use super::*;
use crate::native::{Identity, KEY, rooms, testdb};
use tokio_postgres::Client;
use trace7_heist::EDITION;
use trace7_live::manual::{Action, Side::Runner};

mod campaign;
mod lifecycle;
mod overdrive;
mod recovery;
mod roster;

fn who(owner: &str) -> Identity {
    KEY.get_or_init(|| [42; 32]);
    Identity::fixture(
        owner.to_string(),
        (owner == "member").then(|| "Member".into()),
        None,
    )
}
fn intro() -> Value {
    json!({"edition":EDITION,"runner":"criminal","signature":"docklands_pass","security":1,"job":"warehouse","attempt":1})
}
fn with(mut p: Value, fields: Value) -> Value {
    p.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    p
}
async fn start(db: &mut Client, owner: &str, p: Value) -> Result<String> {
    let tx = db.transaction().await.unwrap();
    let reply = Box::pin(rooms::handle(
        &tx,
        &who(owner),
        "solo",
        &json!({"heist":p}),
        false,
    ))
    .await?;
    tx.commit().await.unwrap();
    Ok(reply.value.as_str().unwrap().into())
}
async fn reject(db: &mut Client, owner: &str, base: &Value, patch: Value, want: &str) {
    let request = with(base.clone(), patch);
    let err = start(db, owner, request.clone()).await.unwrap_err();
    assert!(
        err.contains(want),
        "{request} returned {err}, expected {want}"
    );
}

struct Stage {
    m: Match,
    game: Box<ManualMatch>,
    point: Point,
}
impl Stage {
    async fn load(tx: &Transaction<'_>, owner: &str, id: &str) -> Self {
        let m = Match::load(tx, id, owner, true).await.unwrap();
        let (game, point) = Box::pin(m.position(tx, m.head)).await.unwrap();
        Self {
            m,
            game: Box::new(game),
            point,
        }
    }
    async fn read(db: &mut Client, owner: &str, id: &str) -> Self {
        let tx = db.transaction().await.unwrap();
        let stage = Self::load(&tx, owner, id).await;
        tx.commit().await.unwrap();
        stage
    }
    fn brief(&self) -> Value {
        let mut v = self.m.brief(Runner);
        self.m.add_heist(&mut v, &self.game);
        v
    }
    fn attempt(&self) -> &Attempt {
        self.game.trusted_game().heist.as_ref().unwrap().attempt()
    }
    fn view(&self) -> Value {
        self.game.view(Runner).unwrap()
    }
    fn pins(&self) -> [String; 2] {
        let v = self.view();
        [0, 1].map(|i| v["runner"]["hand"][i]["id"].as_str().unwrap().to_owned())
    }
    async fn commit(&mut self, tx: &Transaction<'_>, side: Side, input: Input<'_>) {
        self.point = Box::pin(self.m.advance(tx, &mut self.game, &self.point, side, input))
            .await
            .unwrap();
        self.m.persist(tx).await.unwrap();
    }
    async fn play(&mut self, tx: &Transaction<'_>, choice: Action) {
        let side = self.game.trusted_game().side;
        let menu = self.game.menu(side);
        let i = menu
            .iter()
            .position(|a| *a == choice)
            .unwrap_or_else(|| panic!("{choice:?} in {menu:?}"));
        self.commit(
            tx,
            side,
            Input::Move(super::super::plan::Choice::single(&self.game, side, i).unwrap()),
        )
        .await;
    }
    async fn step(db: &mut Client, owner: &str, id: &str, choice: Action) -> Self {
        let tx = db.transaction().await.unwrap();
        let mut s = Self::load(&tx, owner, id).await;
        s.play(&tx, choice).await;
        tx.commit().await.unwrap();
        s
    }
    async fn concede(db: &mut Client, owner: &str, id: &str) -> Self {
        let tx = db.transaction().await.unwrap();
        let mut s = Self::load(&tx, owner, id).await;
        s.commit(&tx, Runner, Input::Concede).await;
        tx.commit().await.unwrap();
        s
    }
    async fn clear(db: &mut Client, owner: &str, id: &str, wait_for_lab: bool) -> Self {
        let mut recovered = false;
        for _ in 0..300 {
            let tx = db.transaction().await.unwrap();
            let mut s = Self::load(&tx, owner, id).await;
            let g = s.game.trusted_game();
            let h = g.heist_view(true).unwrap();
            if g.winner.is_some() {
                assert_eq!(g.winner, Some(Runner));
                if wait_for_lab {
                    assert!(recovered);
                    assert_eq!(g.reason.as_deref(), Some("jobComplete"));
                }
                tx.commit().await.unwrap();
                return s;
            }
            if wait_for_lab && h.progress == 1 && !recovered {
                let v = s.view();
                assert_eq!(v["heist"]["progress"], 1);
                assert_eq!(v["heist"]["systemTarget"]["status"], "installed");
                assert!(v["heist"].get("pushDeadline").is_none());
                recovered = true;
            }
            let menu = s.game.menu(g.side);
            let v = s.game.acting_view(g.side).unwrap();
            assert!(
                v["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|a| a["mode"] != "push" && a["mode"] != "extract")
            );
            let raid = |a: &&Action| match a {
                Action::Run(lane) if !wait_for_lab || g.turn >= 5 => {
                    h.targets.first().copied() == Some(lane.as_str())
                }
                _ => false,
            };
            let a = menu
                .iter()
                .find(raid)
                .or_else(|| {
                    menu.iter()
                        .find(|a| matches!(a, Action::Keep | Action::Continue))
                })
                .or_else(|| {
                    menu.iter()
                        .find(|a| matches!(a, Action::Credit | Action::EndTurn))
                })
                .or_else(|| menu.iter().find(|a| !matches!(a, Action::Rez { .. })))
                .unwrap()
                .clone();
            s.play(&tx, a).await;
            tx.commit().await.unwrap();
        }
        panic!("raid {id} did not finish")
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn both_warehouse_traversals_and_every_district_retain_only_the_original_trial_and_destination()
 {
    testdb::isolated(|mut db| async move {
        for (attempt, entry, blocked_middle, blocked_last, destination) in [
            (17, "relay", "vault", "vault", "exchange"),
            (8, "relay", "exchange", "switchyard", "lab"),
            (8, "switchyard", "lab", "lab", "evidence"),
            (132, "relay", "evidence", "vault", "exchange"),
            (42, "relay", "sluice", "lab", "sluice"),
        ] {
            let owner = &format!("{entry}{attempt}");
            let p = with(intro(), json!({"attempt":attempt,"job":entry}));
            reject(
                &mut db,
                owner,
                &p,
                json!({"job":"warehouse"}),
                "current route",
            )
            .await;
            let id = start(&mut db, owner, p).await.unwrap();
            let opening = Stage::read(&mut db, owner, &id).await;
            assert!(opening.attempt().route.current().unwrap().trial.is_none());
            let cleared = Stage::clear(&mut db, owner, &id, false).await;
            let site = cleared.attempt().route.current().unwrap();
            let trial = site.trial.unwrap();
            let recovered = Stage::read(&mut db, owner, &id).await;
            assert_eq!(recovered.attempt().route.current().unwrap(), site);
            let second = json!({"previous":id,"reward":trial,"lead":trial,"job":"warehouse"});
            let forged = if trial.name() == "pan_weave" {
                "stargate"
            } else {
                "pan_weave"
            };
            reject(
                &mut db,
                owner,
                &second,
                json!({"reward":forged}),
                "Choose a reward",
            )
            .await;
            reject(
                &mut db,
                owner,
                &second,
                json!({"lead":site.loot}),
                "kit recovered",
            )
            .await;
            reject(
                &mut db,
                owner,
                &second,
                json!({"job":blocked_middle}),
                "reachable site",
            )
            .await;
            let id = start(&mut db, owner, second).await.unwrap();
            let warehouse = Stage::read(&mut db, owner, &id).await;
            let h = warehouse.attempt();
            assert_eq!(h.loadout.loot, [trial]);
            assert_eq!(
                h.route
                    .sites
                    .iter()
                    .find(|s| s.job == site.job)
                    .unwrap()
                    .loot,
                trial
            );
            assert_eq!(warehouse.pins()[0], trial.name());
            let cleared = Stage::clear(&mut db, owner, &id, false).await;
            let site = cleared.attempt().route.current().unwrap();
            assert_ne!(site.loot, trial);
            assert_ne!(site.trial, Some(trial));
            let last = json!({"previous":id,"reward":site.loot,"job":destination});
            reject(
                &mut db,
                owner,
                &last,
                json!({"job":blocked_last}),
                "reachable site",
            )
            .await;
            let id = start(&mut db, owner, last).await.unwrap();
            let third = Stage::read(&mut db, owner, &id).await;
            assert_eq!(json!(third.attempt().route.job), destination);
        }
    })
    .await;
}

async fn command(db: &mut Client, owner: &str, op: &str, p: Value) -> Result<Value> {
    let tx = db.transaction().await.unwrap();
    let v = Box::pin(super::super::handle(&tx, &who(owner), op, &p))
        .await?
        .value;
    tx.commit().await.unwrap();
    Ok(v)
}
async fn watch(db: &mut Client, owner: &str, id: &str) -> Value {
    command(db, owner, "watch", json!({"match":id}))
        .await
        .unwrap()
}
fn stamp(snapshot: &Value) -> Value {
    let b = &snapshot["brief"];
    json!({"match":b["id"],"revision":b["revision"],"branch":b["branch"]})
}
async fn denied(db: &mut Client, owner: &str, op: &str, p: Value, message: &str) {
    let error = command(db, owner, op, p.clone()).await.unwrap_err();
    assert!(
        error.contains(message),
        "{op} {p} gave {error}, expected {message}"
    );
}
async fn prep(db: &mut Client, owner: &str) -> (Stage, Value) {
    let id = start(db, owner, intro()).await.unwrap();
    let first = Stage::clear(db, owner, &id, false).await;
    let reward = first.attempt().route.current().unwrap().loot.name();
    (first, json!({"previous":id,"reward":reward,"job":"lab"}))
}

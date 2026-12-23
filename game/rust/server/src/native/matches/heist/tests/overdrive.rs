//! The original upgrade and the live transaction must agree on the actual
//! hardware retained at HQ. A rematch cannot grant the same print twice.
use super::*;
use crate::native::{matches, rooms::Seats};

fn finale(private: &str) -> Attempt {
    let mut raid = ["relay", "warehouse", "lab", "exchange", "evidence", "vault"]
        .into_iter()
        .find_map(|job| {
            account::heist::entry(
                &with(intro(), json!({"job":job,"attempt":4,"security":4})),
                None,
                private,
            )
            .ok()
        })
        .unwrap();
    raid.bonus = true;
    while raid.route.job != Job::Hq {
        let destination = raid.route.next().first().map(|s| s.job);
        let loot = raid.route.current().unwrap().loot;
        raid = raid.advance(true, destination, Some(loot)).unwrap();
    }
    let choices = raid.loadout.equipment(&raid.route);
    raid.loadout.gear = Some(
        choices
            .iter()
            .find_map(|&a| {
                choices
                    .iter()
                    .find_map(|&b| raid.loadout.gear_for(&raid.route, [a, b]).ok())
            })
            .unwrap(),
    );
    raid
}

async fn grants(db: &Client, owner: &str) -> Vec<String> {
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

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_security_four_hq_win_grants_the_same_print_once_for_legacy_and_live() {
    testdb::isolated(|mut db| async move {
        KEY.get_or_init(|| [42; 32]);
        let private = random::<32>().unwrap();
        let raid = finale(&private);
        let h = brief::project(&raid, true);
        let expected: Vec<_> = h["sites"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|site| site["result"] == "stolen" && site["audit"] != true)
            .map(|site| format!("overdrive_{}", site["system"].as_str().unwrap()))
            .collect();
        assert_eq!(expected.len(), 1);
        // Reopen a pre-rewards revision on this test's private schema.
        db.batch_execute("ALTER TABLE player_rewards RENAME TO empty_reward_fixture")
            .await
            .unwrap();
        for (name, winner) in [("old", "runner"), ("other", "corp")] {
            let data = json!({"heist":h,"winner":winner,"at":1}).to_string();
            db.execute("INSERT INTO matches(id,c,r,data) VALUES ($1,'AI',$1,$2)", &[&name, &data])
                .await
                .unwrap();
        }
        trace7_database::native::initialize_test(&mut db).await.unwrap();
        assert_eq!(grants(&db, "old").await, expected);
        assert!(grants(&db, "other").await.is_empty());

        for n in 0..2 {
            let deal = raid.briefing().deal(&private).unwrap();
            let seats: Seats = serde_json::from_value(json!({
                "corp":{"owner":"AI","name":"Corp","account":false,"ready":true,"deck":deal.corp},
                "runner":{"owner":"new","name":"Runner","account":true,"ready":true,"deck":deal.runner}
            }))
            .unwrap();
            let opening = Opening {
                attempt: raid.clone(),
                deal,
                at: now(),
                private: private.clone(),
            };
            let tx = db.transaction().await.unwrap();
            let (m, _, _) = Box::pin(matches::deal(
                &tx,
                &seats,
                "Heist",
                &json!({"level":2}),
                matches::Opening::Heist(Box::new(opening)),
                None,
            ))
            .await
            .unwrap();
            tx.commit().await.unwrap();
            let tx = db.transaction().await.unwrap();
            let mut stage = Stage::load(&tx, "new", &m.id).await;
            stage.commit(&tx, Side::Corp, Input::Concede).await;
            tx.commit().await.unwrap();
            let stage = Stage::read(&mut db, "new", &m.id).await;
            assert_eq!(stage.m.winner, Some(Runner.into()));
            assert_eq!(grants(&db, "new").await, expected);
            let mut snapshot = json!({});
            stage.m.reward_progress.project(&mut snapshot, Runner, true);
            if n == 0 {
                assert_eq!(snapshot["rewards"], json!(expected));
            } else {
                assert!(snapshot.get("rewards").is_none());
            }
        }
    })
    .await;
}

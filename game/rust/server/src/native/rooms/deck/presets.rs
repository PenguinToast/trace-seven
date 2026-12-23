//! Frozen requests for both seat selections in the pre-port Skirmish
//! matrix. Resolve the original lists by identity and submit a full opponent
//! deck when revalidating it under a different edition.
use super::*;
use crate::native::{rooms::solo, testdb};
use std::collections::HashSet;
use tokio_postgres::types::Json;

#[derive(Deserialize)]
struct Pair<'a> {
    corp: &'a str,
    runner: &'a str,
    formats: Vec<&'a str>,
}

fn submitted(id: &str, format: &str, side: Side) -> Value {
    let mut deck = LIBRARY
        .get(id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .clone();
    if format != "own" {
        deck["format"] = format.into();
    }
    admit(&deck, side, None).unwrap_or_else(|e| panic!("{id} under {format}: {e}"));
    deck
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn both_guest_seats_can_deal_the_registered_presets_for_every_skirmish_edition() {
    testdb::isolated(|mut db| async move {
        crate::native::KEY.get_or_init(|| [42; 32]);
        let matrix: Vec<Pair> = serde_json::from_str(include_str!("presets.json")).unwrap();
        let mut formats = HashSet::new();
        for Pair {
            corp,
            runner,
            formats: editions,
        } in matrix
        {
            for format in editions {
                assert!(formats.insert(format), "duplicate edition {format}");
                for (side, key, against) in
                    [(Side::Corp, corp, runner), (Side::Runner, runner, corp)]
                {
                    let deck = submitted(key, format, side);
                    let bot = submitted(against, format, side.other());
                    let enemy = if bot == LIBRARY[against] {
                        json!(against)
                    } else {
                        bot.clone()
                    };
                    let request = json!({"side":side.name(),"level":1,"deck":deck,"enemy":enemy});
                    let owner = format!("{format}-{}", side.name());
                    let guest = Seat {
                        owner: owner.clone(),
                        name: "Guest".into(),
                        ready: true,
                        ..Default::default()
                    };
                    let tx = db.transaction().await.unwrap();
                    let deal = solo(&tx, guest, &request)
                        .await
                        .unwrap_or_else(|e| panic!("{owner}: {e}"));
                    let key = deal.value.as_str().unwrap();
                    let Json(saved): Json<Value> = tx
                        .query_one("SELECT data FROM native_matches WHERE id=$1", &[&key])
                        .await
                        .unwrap()
                        .get(0);
                    assert_eq!(saved["head"], 0, "{owner}");
                    assert_eq!(saved["seats"][side.name()]["owner"], owner);
                    for (role, list) in [(side, deck), (side.other(), bot)] {
                        let actual = &saved["seats"][role.name()]["deck"];
                        for field in ["format", "identity", "cards"] {
                            assert_eq!(actual[field], list[field], "{owner} {role:?}");
                        }
                    }
                    tx.commit().await.unwrap();
                }
            }
        }
        assert_eq!(formats.len(), 194);
    })
    .await;
}

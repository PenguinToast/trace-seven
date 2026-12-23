//! Live artwork is attached after the board's audience has been established.
//! The owner routing keys stay off the wire and out of recorded match facts.
use super::{Update, account, delivery::Notice};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio_postgres::{Error, GenericClient};

#[derive(Clone)]
pub(super) struct Seats {
    pub game: Arc<str>,
    owners: [Option<Arc<str>>; 2],
    version: u64,
}

impl Seats {
    pub fn new(game: &str, owners: [Option<&str>; 2]) -> Option<Self> {
        owners.iter().any(Option::is_some).then(|| Self {
            game: game.into(),
            owners: owners.map(|o| o.map(Arc::from)),
            version: 0,
        })
    }

    pub fn includes(&self, owner: &str) -> bool {
        self.owners.iter().flatten().any(|o| o.as_ref() == owner)
    }

    fn render(&self, cache: &Cache) -> Option<Value> {
        let mut values = serde_json::Map::with_capacity(2);
        for (side, owner) in ["corp", "runner"].into_iter().zip(&self.owners) {
            if let Some(owner) = owner {
                values.insert(
                    side.into(),
                    cache.players.get(owner.as_ref())?.clone().into(),
                );
            }
        }
        Some(Value::Object(values))
    }
}

#[derive(Default)]
struct Cache {
    version: u64,
    players: HashMap<String, String>,
}

#[derive(Default)]
pub(super) struct Portraits(Mutex<Cache>);

impl Portraits {
    pub fn invalidate(&self, owner: &str) {
        let mut c = self.0.lock().unwrap();
        c.players.remove(owner);
        c.version = c.version.wrapping_add(1);
    }
    pub fn changed(&self, seats: &Seats) -> bool {
        seats.version != self.0.lock().unwrap().version
    }

    async fn get(
        &self,
        db: &(impl GenericClient + Sync),
        seats: &mut Seats,
    ) -> Result<Value, Error> {
        loop {
            {
                let c = self.0.lock().unwrap();
                seats.version = c.version;
                if let Some(value) = seats.render(&c) {
                    return Ok(value);
                }
            }
            // Both seats share a single narrow query on cold start. No locks
            // span the read, and a racing invalidation wins over its result.
            let owners: Vec<&str> = seats.owners.iter().flatten().map(AsRef::as_ref).collect();
            let rows=db.query("SELECT owner, profile::json->>'portrait' FROM accounts WHERE owner=ANY($1::text[])", &[&owners]).await?;
            let mut c = self.0.lock().unwrap();
            if seats.version != c.version {
                continue;
            }
            if c.players.len() + owners.len() > 1024 {
                c.players.clear();
            }
            for owner in owners {
                let name = rows
                    .iter()
                    .find(|r| r.get::<_, &str>(0) == owner)
                    .and_then(|r| r.get(1));
                c.players
                    .insert(owner.into(), account::visible_portrait(name).into());
            }
            return Ok(seats.render(&c).expect("loaded both seats"));
        }
    }

    pub async fn attach(
        &self,
        db: &(impl GenericClient + Sync),
        update: &mut Update,
    ) -> Result<(), Error> {
        if let Some(seats) = update.board.as_mut().and_then(|b| b.portraits.as_mut()) {
            update.value["portraits"] = self.get(db, seats).await?;
        }
        for event in &mut update.notifications {
            if let Notice::Seat { snapshot, .. } = event
                && let Some(seats) = &mut snapshot.board.portraits
            {
                snapshot.wire["snapshot"]["portraits"] = self.get(db, seats).await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    #[ignore = "requires checkout-local PostgreSQL"]
    async fn portrait_invalidation_refreshes_both_views_without_publishing_profile_data() {
        super::super::testdb::isolated(|db| async move {
            db.batch_execute(
                r#"INSERT INTO accounts(owner,username,recovery,profile) VALUES
                ('one','Alice','abc','{"portrait":"Noise","private":"hidden"}'),
                ('two','Bob','def','{"portrait":"invalid"}')"#,
            )
            .await
            .unwrap();
            let cache = Portraits::default();
            let mut seats = Seats::new("table", [Some("one"), Some("two")]).unwrap();
            assert_eq!(
                cache.get(&db, &mut seats).await.unwrap(),
                json!({"corp":"Noise","runner":"Koi"})
            );
            let mut observer = seats.clone();
            db.batch_execute(
                r#"UPDATE accounts SET profile='{"portrait":"Director Haas"}' WHERE owner='one'"#,
            )
            .await
            .unwrap();
            cache.invalidate("one");
            assert!(cache.changed(&observer));
            for view in [&mut seats, &mut observer] {
                assert_eq!(
                    cache.get(&db, view).await.unwrap(),
                    json!({"corp":"Director Haas","runner":"Koi"})
                );
                assert!(!cache.changed(view));
            }
            let mut guest = Seats::new("table", [None, Some("two")]).unwrap();
            assert!(!guest.includes("one"));
            assert_eq!(
                cache.get(&db, &mut guest).await.unwrap(),
                json!({"runner":"Koi"})
            );
        })
        .await;
    }
}

//! The two sessions are subscribed to a disposable schema's real PostgreSQL
//! channels. Do not call the process-wide production listener constructor.
use super::*;
use crate::native::testdb::{clustered, schema, subscriber};
use tokio::{
    task::JoinSet,
    time::{Duration, timeout},
};

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn closing_a_listener_releases_all_tab_leases_except_the_other_replica() {
    schema(|db, config| async move {
        let mut tasks = JoinSet::new();
        let (a, _left) = subscriber(&db, &config, &mut tasks).await;
        let (b, _right) = subscriber(&db, &config, &mut tasks).await;
        for _ in 0..13 {
            assert!(a.presence("pilot", true).await.unwrap());
        }
        for _ in 0..14 {
            assert!(b.presence("pilot", true).await.unwrap());
        }
        assert!(a.presence("only-on-a", true).await.unwrap());
        let seats = ["pilot", "only-on-a"];
        assert_eq!(
            b.present(&db, &seats).await,
            HashSet::from(["AI", "pilot", "only-on-a"])
        );
        drop(a);
        timeout(Duration::from_secs(5), tasks.join_next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        for _ in 0..13 {
            assert!(b.presence("pilot", false).await.unwrap());
        }
        assert_eq!(b.present(&db, &seats).await, HashSet::from(["AI", "pilot"]));
        assert!(b.presence("pilot", false).await.unwrap());
        assert_eq!(b.present(&db, &seats).await, HashSet::from(["AI"]));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn socket_drop_and_transport_cleanup_cannot_release_a_sibling_tab() {
    // The socket and the transport both clean up a closed connection. The
    // peer loop is solely responsible for releasing that tab's shared lock.
    clustered(|db, left, right| async move {
        let user = left.member("Pilot").await;
        let owner = user.identity.owner.as_str();
        let a = user.socket().await;
        let mut b = user.socket().await;
        let observer = right.0.cluster.as_ref().unwrap();
        drop(a);
        b.send("matchHistory", json!({"query":"","page":0,"status":0}))
            .await;
        assert_eq!(
            observer.present(&db, &[owner]).await,
            HashSet::from(["AI", owner])
        );
        drop(b);
        timeout(Duration::from_secs(5), async {
            while observer.present(&db, &[owner]).await.contains(owner) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("last tab releases the lease");
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn legacy_shared_lease_and_new_session_use_identical_owner_lock_keys() {
    schema(|db, config| async move {
        let mut tasks = JoinSet::new();
        let (next, _rx) = subscriber(&db, &config, &mut tasks).await;
        let owner = "guest:pilot";
        let digest = Sha256::digest(format!("{}\0presence\0{owner}\x000", next.game));
        let key = i64::from_be_bytes(digest[..8].try_into().unwrap());
        db.query_one("SELECT pg_advisory_lock_shared($1)", &[&key])
            .await
            .unwrap();
        assert!(next.present(&db, &[owner]).await.contains(owner));
        assert!(next.presence(owner, true).await.unwrap());
        db.query_one("SELECT pg_advisory_unlock_shared($1)", &[&key])
            .await
            .unwrap();
        let exclusive: bool = db
            .query_one("SELECT pg_try_advisory_lock($1)", &[&key])
            .await
            .unwrap()
            .get(0);
        assert!(!exclusive);
        assert!(next.presence(owner, false).await.unwrap());
        assert_eq!(next.present(&db, &[owner]).await, HashSet::from(["AI"]));
    })
    .await;
}

async fn next_game(cluster: &Cluster, rx: &mut mpsc::Receiver<Notification>) -> String {
    timeout(Duration::from_secs(5), async {
        loop {
            let notice = rx.recv().await.expect("listener subscribed");
            if notice.channel() == cluster.game {
                return notice.payload().to_owned();
            }
        }
    })
    .await
    .expect("game publication")
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn notifications_wait_for_commit_and_only_the_remote_listener_routes_them() {
    schema(|mut db, config| async move {
        let mut tasks = JoinSet::new();
        let (a, mut local) = subscriber(&db, &config, &mut tasks).await;
        let (b, mut remote) = subscriber(&db, &config, &mut tasks).await;
        let tx = db.transaction().await.unwrap();
        a.publish_change(
            &tx,
            &Change {
                publisher: Some(a.pid),
                lobby_chat: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        tx.rollback().await.unwrap();
        let tx = db.transaction().await.unwrap();
        a.publish_change(
            &tx,
            &Change {
                publisher: Some(a.pid),
                rooms: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        // Channel order makes the committed notification a barrier for the
        // previous rolled back transaction without a timer-based absence check.
        let committed = next_game(&b, &mut remote).await;
        let observed = Change::parse(&committed, b.pid).unwrap();
        assert!(observed.rooms);
        assert!(!observed.lobby_chat);
        let own = next_game(&a, &mut local).await;
        assert_eq!(own, committed);
        assert!(Change::parse(&own, a.pid).is_none());
    })
    .await;
}

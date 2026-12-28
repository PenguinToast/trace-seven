//! One validated policy per process. A turn keeps its Arc through the entire
//! decision. Publication never holds the reader lock over I/O or inference.
mod control;
mod r2;
mod worker;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::PathBuf,
    sync::{Arc, RwLock},
    time::Duration,
};
use worker::Worker;
const MAX_BYTES: usize = 128 * 1024 * 1024;

pub(super) const LEVEL: u64 = 4;
pub(super) const UNAVAILABLE: &str = "Neural is unavailable. Try again later.";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u8,
    revision: u64,
    bytes: usize,
    sha256: String,
}

#[derive(Default)]
struct Registry {
    current: Option<(Manifest, Arc<Worker>)>,
    checked: u64,
    failures: i64,
    loads: i64,
}
static POLICY: RwLock<Registry> = RwLock::new(Registry {
    current: None,
    checked: 0,
    failures: 0,
    loads: 0,
});

pub(super) fn ready() -> bool {
    weights().is_ok()
}

pub(super) fn weights() -> Result<Arc<Worker>, String> {
    POLICY
        .read()
        .unwrap()
        .current
        .as_ref()
        .map(|(_, w)| w.clone())
        .ok_or_else(|| UNAVAILABLE.into())
}

#[cfg(feature = "native-metrics")]
pub(super) fn metrics() -> (i64, i64, i64, i64) {
    let registry = POLICY.read().unwrap();
    (
        registry
            .current
            .as_ref()
            .map_or(0, |(m, _)| m.revision as i64),
        registry.checked as i64,
        registry.loads,
        registry.failures,
    )
}

enum Source {
    R2(r2::Bucket),
    Local(PathBuf),
}

impl Source {
    fn configured() -> Option<Self> {
        if !super::hosted()
            && let Some(dir) = std::env::var_os("TRACE7_NEURAL_DIR")
        {
            return Some(Self::Local(dir.into()));
        }
        let endpoint = super::outbound::setting("TRACE7_NEURAL_R2_ENDPOINT").ok()??;
        r2::Bucket::configured(&endpoint).map(Self::R2)
    }

    async fn read(&self, file: &str, limit: usize) -> Option<Vec<u8>> {
        match self {
            Self::R2(bucket) => bucket.read(file, limit).await,
            Self::Local(dir) => {
                let path = dir.join(file);
                tokio::task::spawn_blocking(move || {
                    let mut bytes = Vec::new();
                    std::fs::File::open(path)
                        .ok()?
                        .take((limit + 1) as u64)
                        .read_to_end(&mut bytes)
                        .ok()?;
                    (bytes.len() <= limit).then_some(bytes)
                })
                .await
                .ok()?
            }
        }
    }

    async fn candidate(
        &self,
        current: Option<(Manifest, Arc<Worker>)>,
    ) -> Result<Option<(Manifest, Arc<Worker>)>, &'static str> {
        let raw = self
            .read("latest.json", 2048)
            .await
            .ok_or("manifest download")?;
        let next: Manifest = serde_json::from_slice(&raw).map_err(|_| "manifest format")?;
        if !next.changed(current.as_ref().map(|(m, _)| m), super::now() / 1000)? {
            return Ok(None);
        }
        let bytes = self
            .read(&format!("{}.bin", next.sha256), next.bytes)
            .await
            .ok_or("weights download")?;
        tokio::task::spawn_blocking(move || {
            if bytes.len() != next.bytes || format!("{:x}", Sha256::digest(&bytes)) != next.sha256 {
                return Err("weights digest");
            }
            let weights = Worker::start(&bytes).map_err(|_| "worker startup")?;
            weights.check_opening().map_err(|_| "worker decision")?;
            Ok(Some((next, Arc::new(weights))))
        })
        .await
        .map_err(|_| "weights validation")?
    }

    // One actor owns both the timer and the operator endpoint, so two
    // downloads cannot race and a failed update always leaves the old pair.
    async fn refresh(&self, registry: &RwLock<Registry>) -> bool {
        let previous = registry.read().unwrap().current.clone();
        let result = self.candidate(previous).await;
        let mut live = registry.write().unwrap();
        match result {
            Ok(new) => {
                live.checked = super::now() / 1000;
                if let Some(pair) = new {
                    eprintln!("Neural loaded revision {}", pair.0.revision);
                    live.current = Some(pair);
                    live.loads += 1;
                }
                true
            }
            Err(stage) => {
                live.failures += 1;
                eprintln!("Neural refresh failed at {stage}");
                false
            }
        }
    }
}

impl Manifest {
    fn changed(&self, current: Option<&Self>, now: u64) -> Result<bool, &'static str> {
        if self.schema != 1
            || !(1..=MAX_BYTES).contains(&self.bytes)
            || self.revision == 0
            || self.revision > now + 300
            || self.sha256.len() != 64
            || !self
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err("manifest fields");
        }
        if let Some(old) = current {
            if self == old {
                return Ok(false);
            }
            if self.revision <= old.revision {
                return Err("revision order");
            }
        }
        Ok(true)
    }
}

pub(super) fn start() -> Option<tokio::task::JoinHandle<()>> {
    if !worker::configured() {
        return None;
    }
    let source = Source::configured()?;
    Some(tokio::spawn(async move {
        let listener = tokio::net::TcpListener::bind(control::HOST).await.ok();
        if listener.is_none() {
            eprintln!("Neural manual reload port unavailable");
        }
        // Retry cold start failures without blocking other games.
        let mut delay = 0;
        let mut deadline = tokio::time::Instant::now();
        loop {
            tokio::select! {
                _ = tokio::time::sleep_until(deadline) => {
                    delay = if source.refresh(&POLICY).await { 300 } else if ready() { 60 } else {
                        (delay * 2).clamp(5, 60)
                    };
                    deadline = tokio::time::Instant::now() + Duration::from_secs(delay);
                }
                socket = async { listener.as_ref().unwrap().accept().await }, if listener.is_some() => {
                    match socket {
                        Ok((socket, _)) => control::serve(socket, &source).await,
                        Err(_) => tokio::time::sleep(Duration::from_secs(1)).await,
                    }
                }
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::{matches, rooms::deck, testdb};
    use serde_json::json;

    #[tokio::test]
    #[ignore = "requires checkout-local PostgreSQL"]
    async fn neural_requires_current_admin_for_deal_resume_and_opponent_timer() {
        testdb::replicas(|mut db, left, right| Box::pin(async move {
            let player = left.peer("pilot").await;
            let list = deck::opponent(&json!("starter-runner"), trace7_command::Side::Runner).unwrap();
            let mut args = json!({"side":"runner","deck":list,"enemy":"starter-corp","level":LEVEL,
                "neural":true,"role":"admin"});
            left.guest("guest").reject("solo", args.clone(), "Choose a difficulty").await;
            player.reject("solo", args.clone(), "Choose a difficulty").await;
            db.execute("INSERT INTO admin_accounts(owner) VALUES('pilot')", &[]).await.unwrap();
            let id = if let Some(dir) = std::env::var_os("TRACE7_NEURAL_TEST_DIR") {
                // Optional operator smoke with the real private bundle.
                let source = Source::Local(dir.into());
                assert!(source.refresh(&POLICY).await);
                let first = weights().unwrap();
                assert!(source.refresh(&POLICY).await);
                assert!(Arc::ptr_eq(&first, &weights().unwrap()));
                let missing = Source::Local(std::path::PathBuf::from("unavailable-test-directory"));
                assert!(!missing.refresh(&POLICY).await);
                assert!(Arc::ptr_eq(&first, &weights().unwrap()));
                let (_admin, hello) = player.greeting().await;
                assert_eq!(hello["role"], "admin");
                assert_eq!(hello["neural"], true);
                let ordinary = right.peer("other").await;
                let (_other, hello) = ordinary.greeting().await;
                assert!(hello["connectionId"].is_string() && hello.get("neural").is_none());
                ordinary.reject("solo",args.clone(),"Choose a difficulty").await;
                player.send("solo",args.clone()).await
            } else {
                let (_admin, hello) = player.greeting().await;
                assert_eq!(hello["role"], "admin");
                assert!(hello.get("neural").is_none());
                player.reject("solo",args.clone(),UNAVAILABLE).await;
                // Simulate an existing game while the optional bundle is offline.
                args["level"] = 2.into();
                let id = player.send("solo",args).await;
                db.execute("UPDATE native_matches SET data=jsonb_set(data,'{level}','4') WHERE id=$1",
                    &[&id.as_str().unwrap()]).await.unwrap();
                id
            };
            let key = id.as_str().unwrap();
            let watch = json!({"match":id});
            let peer = right.resume(&player);
            assert_eq!(peer.send("watch",watch.clone()).await["brief"]["level"],LEVEL);
            let tx = db.transaction().await.unwrap();
            let offer = matches::opponent::Offer::read(&tx,&peer.identity,key,Some(0),matches::opponent::Mode::Timer)
                .await.unwrap().unwrap();
            tx.commit().await.unwrap();
            let choice = offer.plan();
            if ready() {
                let tx = db.transaction().await.unwrap();
                assert!(choice.apply(&tx,&peer.identity).await.unwrap().is_some());
                tx.rollback().await.unwrap();
            }
            let (mut connected, _) = peer.greeting().await;
            db.execute("DELETE FROM admin_accounts WHERE owner='pilot'",&[]).await.unwrap();
            if ready() {
                assert_eq!(connected.request("watch", watch.clone()).await["error"], "Table unavailable");
                connected.next(|msg| msg["role"] == "player").await;
            }
            peer.reject("watch",watch.clone(),"Table unavailable").await;
            assert!(matches::lobby(&db,"pilot").await.unwrap().is_empty());
            let tx = db.transaction().await.unwrap();
            assert!(matches::opponent::Offer::read(&tx,&peer.identity,key,Some(0),matches::opponent::Mode::Timer)
                .await.is_err());
        })).await;
    }

    #[test]
    fn refresh_is_idempotent_and_rejects_stale_or_misdirected_manifests() {
        let first = Manifest {
            schema: 1,
            revision: 1000,
            bytes: 512,
            sha256: "a".repeat(64),
        };
        assert_eq!(first.changed(None, 1000), Ok(true));
        assert_eq!(first.changed(Some(&first), 1000), Ok(false));
        let mut next = Manifest {
            sha256: "b".repeat(64),
            ..first.clone()
        };
        for rev in [0, 999, 1000, 1301] {
            next.revision = rev;
            assert!(next.changed(Some(&first), 1000).is_err());
        }
        next.revision = 1001;
        for size in [0, MAX_BYTES + 1] {
            next.bytes = size;
            assert!(next.changed(Some(&first), 1000).is_err());
        }
        next.bytes = MAX_BYTES;
        assert_eq!(next.changed(Some(&first), 1000), Ok(true));
        next.sha256.replace_range(..3, "../");
        assert!(next.changed(Some(&first), 1000).is_err());
    }
}

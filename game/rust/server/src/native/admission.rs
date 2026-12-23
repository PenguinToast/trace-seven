//! Hold waiting writers outside the game pool. This only schedules local work.
//! The transaction still revalidates the session, locks the receipt owner and
//! locks the authorized match across replicas.
use super::{Identity, State, commands::Client, matches::opponent::Choice, spans::Span};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::{Mutex as Fifo, OwnedMutexGuard};

#[derive(Default)]
pub(super) struct Admission {
    owners: Lanes,
    games: Lanes,
}

#[derive(Default)]
struct Lanes(Mutex<HashMap<Arc<str>, Lane>>);

#[derive(Default)]
struct Lane {
    lock: Arc<Fifo<()>>,
    users: usize,
}

// Register before awaiting so cancellation removes the last waiter too.
// Entries are bounded by active dispatches and timers. No key survives idle.
struct Position<'a> {
    lanes: &'a Lanes,
    key: Arc<str>,
}

impl Drop for Position<'_> {
    fn drop(&mut self) {
        let mut lanes = self.lanes.0.lock().unwrap();
        let lane = lanes.get_mut(&self.key).expect("registered writer");
        lane.users -= 1;
        if lane.users == 0 {
            lanes.remove(&self.key);
        }
    }
}

struct Turn<'a> {
    _lock: OwnedMutexGuard<()>,
    _position: Position<'a>,
}

impl Lanes {
    async fn enter(&self, key: &str) -> Turn<'_> {
        let key: Arc<str> = key.into();
        let lock = {
            let mut lanes = self.0.lock().unwrap();
            let lane = lanes.entry(key.clone()).or_default();
            lane.users += 1;
            lane.lock.clone()
        };
        let position = Position { lanes: self, key };
        Turn {
            _lock: lock.lock_owned().await,
            _position: position,
        }
    }
}

struct Held<'a> {
    _game: Option<Turn<'a>>,
    _owner: Option<Turn<'a>>,
}

impl Admission {
    async fn enter(&self, who: Option<&Identity>, game: Option<&str>) -> Held<'_> {
        // One socket owner's backlog can occupy at most one table queue.
        let owner = match who {
            Some(who) => Some(self.owners.enter(&who.owner).await),
            None => None,
        };
        let game = match game {
            Some(id) => Some(self.games.enter(id).await),
            None => None,
        };
        Held {
            _game: game,
            _owner: owner,
        }
    }
}

#[must_use]
pub(super) struct Permit<'a> {
    #[cfg(feature = "native-metrics")]
    _active: super::metrics::Active,
    _held: Held<'a>,
}

// Never let an arbitrary match field reserve somebody else's table. A first
// command without a successful watch still queues by the authenticated owner.
fn watched<'a>(client: &Client<'a>, op: &str, p: &Value) -> Option<&'a str> {
    let id = p["match"].as_str()?;
    match op {
        "move" | "rewind" | "answer" | "chat" | "closeViewing" | "abandonHeist"
        | "opponentNext" | "opponentSteps" | "setReplayLink" | "share" | "rematch"
        | "swapRematch" | "dismissOffer" => client.watching.filter(|game| *game == id),
        "spectatorChat" if p.get("room").is_none() => client.spectator(p)?["match"].as_str(),
        _ => None,
    }
}

impl State {
    async fn admit(&self, owner: Option<&Identity>, game: Option<&str>) -> Permit<'_> {
        #[cfg(feature = "native-metrics")]
        let waiting = super::metrics::Waiting::admission(self.telemetry.as_ref());
        let held = Span::ADMISSION
            .wait(self.admission.enter(owner, game))
            .await;
        Permit {
            _held: held,
            #[cfg(feature = "native-metrics")]
            _active: waiting.acquired(),
        }
    }

    pub(super) async fn admit_write(
        &self,
        client: &Client<'_>,
        op: &str,
        p: &Value,
        plan: Option<&Choice>,
    ) -> Permit<'_> {
        let game = plan
            .map(Choice::match_id)
            .or_else(|| watched(client, op, p));
        self.admit(Some(client.identity), game).await
    }

    pub(super) async fn admit_opponent(&self, choice: &Choice) -> Permit<'_> {
        self.admit(None, Some(choice.match_id())).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        pin::Pin,
        sync::atomic::AtomicBool,
        task::{Context, Poll, Waker},
    };

    fn owner(name: &str) -> Identity {
        Identity::fixture(name.into(), None, None)
    }

    // Poll each request exactly once per assertion. A scheduler race or
    // time-based assertion would not establish the order of the waiters.
    fn poll<F: Future>(request: &mut Pin<Box<F>>) -> Option<F::Output> {
        match request
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(held) => Some(held),
            Poll::Pending => None,
        }
    }

    fn enter<F: Future>(request: F) -> F::Output {
        poll(&mut Box::pin(request)).expect("independent writer should be admitted immediately")
    }

    #[test]
    fn same_receipt_owner_queues_across_sessions_without_reserving_other_matches() {
        let admission = Admission::default();
        let guest = owner("one");
        let claimed = Identity::fixture(
            guest.owner.clone(),
            Some("claimed".into()),
            Some("new-session".into()),
        );
        let other = owner("first");
        let active = enter(admission.enter(Some(&guest), Some("first")));
        let mut next = Box::pin(admission.enter(Some(&claimed), Some("second")));
        let mut last = Box::pin(admission.enter(Some(&guest), None));
        assert!(poll(&mut next).is_none());
        assert!(poll(&mut last).is_none());

        // Even an owner whose name equals the first table identifier can proceed.
        drop(enter(admission.enter(Some(&other), Some("second"))));
        drop(active);
        assert!(poll(&mut last).is_none());
        let second = poll(&mut next).expect("oldest owner request");
        assert!(poll(&mut last).is_none());
        drop(second);
        drop(poll(&mut last).expect("owner-only writer"));
        assert!(admission.owners.0.lock().unwrap().is_empty());
        assert!(admission.games.0.lock().unwrap().is_empty());
    }

    #[test]
    fn queued_seats_and_opponent_timers_share_the_match_and_release_on_cancellation() {
        let admission = Admission::default();
        let corp = owner("a");
        let runner = owner("b");
        let held = enter(admission.enter(Some(&corp), Some("table")));
        let mut seat = Box::pin(admission.enter(Some(&runner), Some("table")));
        let mut timer = Box::pin(admission.enter(None, Some("table")));
        assert!(poll(&mut seat).is_none());
        assert!(poll(&mut timer).is_none());
        drop(held);
        assert!(poll(&mut timer).is_none());
        // Cancel the first waiter after it was woken but before it resumed.
        drop(seat);
        let bot = poll(&mut timer).expect("cancelled seat hands off to timer");
        drop(enter(admission.enter(Some(&runner), Some("other"))));
        let mut cancelled = Box::pin(admission.enter(Some(&runner), Some("table")));
        assert!(poll(&mut cancelled).is_none());
        drop(cancelled);
        assert!(admission.owners.0.lock().unwrap().is_empty());
        drop(bot);
        assert!(admission.games.0.lock().unwrap().is_empty());
    }

    #[test]
    fn only_a_confirmed_watch_can_reserve_the_requested_match_for_its_role() {
        let who = owner("a");
        let mut client = Client {
            identity: &who,
            watching: None,
            following: None,
            waiting: None,
            in_lobby: false,
            hello: &Value::Null,
            connection: "",
            network: "",
            disconnected: &AtomicBool::new(false),
        };
        let request = json!({"match":"game"});
        assert_eq!(watched(&client, "move", &request), None);
        client.watching = Some("other");
        assert_eq!(watched(&client, "move", &request), None);
        client.watching = Some("game");
        assert_eq!(watched(&client, "move", &request), Some("game"));
        assert_eq!(watched(&client, "solo", &request), None);
        assert_eq!(watched(&client, "spectatorChat", &request), None);
        client.watching = None;
        let admin = json!({"match":"game","admin":true});
        client.following = Some(&admin);
        assert_eq!(watched(&client, "spectatorChat", &request), None);
        client.following = Some(&request);
        assert_eq!(watched(&client, "move", &request), None);
        assert_eq!(watched(&client, "spectatorChat", &request), Some("game"));
        assert_eq!(
            watched(
                &client,
                "spectatorChat",
                &json!({"room":"lobby","match":"game"})
            ),
            None
        );
    }
}

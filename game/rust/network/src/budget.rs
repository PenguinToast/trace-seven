use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_CLIENTS: usize = 8192;
const UNIT: u64 = 1_000_000_000;

struct Bucket {
    at: Instant,
    remaining: u64,
}

/// Address budgets persist across tabs and reconnects. Each bucket has
/// one expiry entry even when a single client is continuously active.
pub struct Budget {
    burst: u64,
    rate: u64,
    refill: Duration,
    clients: HashMap<Arc<str>, Bucket>,
    oldest: BTreeSet<(Instant, Arc<str>)>,
}

impl Budget {
    pub fn new(burst: u32, per_second: u32) -> Self {
        assert!(burst > 0 && per_second > 0);
        let burst = u64::from(burst) * UNIT;
        let rate = u64::from(per_second);
        Self {
            burst,
            rate,
            refill: Duration::from_nanos(burst.div_ceil(rate)),
            clients: HashMap::new(),
            oldest: BTreeSet::new(),
        }
    }

    pub fn take(&mut self, key: &str, cost: u32) -> bool {
        self.take_at(key, cost, Instant::now())
    }

    fn take_at(&mut self, key: &str, cost: u32, now: Instant) -> bool {
        while let Some((at, key)) = self.oldest.first() {
            if now.duration_since(*at) < self.refill {
                break;
            }
            self.clients.remove(key);
            self.oldest.pop_first();
        }

        let cost = u64::from(cost) * UNIT;
        let (key, available) = if let Some((key, bucket)) = self.clients.get_key_value(key) {
            // All remaining ages are shorter than a full refill. Integer
            // nanoseconds retain partial tokens across repeated requests.
            let elapsed = now.duration_since(bucket.at).as_nanos() as u64;
            let tokens = self.burst.min(bucket.remaining + elapsed * self.rate);
            if tokens < cost {
                return false;
            }
            self.oldest.remove(&(bucket.at, key.clone()));
            (key.clone(), tokens)
        } else {
            if self.clients.len() >= MAX_CLIENTS || cost > self.burst {
                return false;
            }
            (Arc::from(key), self.burst)
        };
        self.oldest.insert((now, key.clone()));
        self.clients.insert(
            key,
            Bucket {
                at: now,
                remaining: available - cost,
            },
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_attempts_do_not_delay_refills_or_consume_fractional_tokens() {
        let mut b = Budget::new(4, 3);
        let now = Instant::now();
        let take =
            |b: &mut Budget, ms, cost| b.take_at("address", cost, now + Duration::from_millis(ms));
        assert!(take(&mut b, 0, 4));
        assert!(!take(&mut b, 333, 1));
        assert!(take(&mut b, 400, 1));
        assert!(!take(&mut b, 666, 1));
        assert!(take(&mut b, 667, 1));
        assert!(take(&mut b, 1000, 1));
        assert!(!take(&mut b, 2000, 4));
        assert!(take(&mut b, 2334, 4));
    }

    #[test]
    fn full_budgets_keep_active_clients_and_expire_idle_ones() {
        let mut b = Budget::new(2, 1);
        let now = Instant::now();
        for i in 0..MAX_CLIENTS {
            assert!(b.take_at(&i.to_string(), 1, now));
        }
        assert!(!b.take_at("new", 1, now));
        assert!(b.take_at("3", 2, now + Duration::from_secs(1)));
        assert!(!b.take_at("new", 1, now + Duration::from_millis(1999)));
        let refill = now + Duration::from_secs(2);
        assert!(b.take_at("new", 2, refill));
        assert!(!b.take_at("3", 2, refill));
        assert_eq!(b.clients.len(), 2);
        assert_eq!(b.oldest.len(), 2);
    }
}

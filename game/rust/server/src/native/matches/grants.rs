//! Decide playback rights before opening a branch. The seat comes from an
//! authenticated owner (or the owner of a verified branch-specific link).
use super::{Match, Result, Side, Transaction, now};
use serde_json::Value;
use trace7_heist::Job;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum View {
    Seat(Side),
    Full,
    Public,
}

impl View {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Seat(side) => side.name(),
            Self::Full => "omni",
            Self::Public => "public",
        }
    }

    pub(super) fn replay(value: &Value) -> Result<Self> {
        match value.as_str() {
            Some("corp") => Ok(Self::Seat(Side::Corp)),
            Some("runner") => Ok(Self::Seat(Side::Runner)),
            Some("omni") => Ok(Self::Full),
            _ => Err("Invalid request".into()),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Access {
    seat: Side,
    complete: bool,
    pub expired: bool,
    pub shared: bool,
    pub granted: Option<Side>,
    solo: bool,
}

impl Match {
    /// Heist remains private until the authenticated route is available.
    pub(super) fn replay_access(&self, seat: Side, job: Option<Job>, time: u64) -> Access {
        let expired = !self.active(time) || self.replay_expired(time);
        let solo = self.option("room").is_null();
        let shared = if self.is_heist() {
            seat == Side::Runner && job == Some(Job::Hq)
        } else {
            solo || self.shares.both()
        };
        Access {
            seat,
            complete: self.winner.is_some(),
            expired,
            shared: !expired && shared,
            granted: self.granted().filter(|_| !expired && !self.is_heist()),
            solo: solo && self.owner(seat.other()) == "AI",
        }
    }

    /// A report may attach the reporter's own position or a replay view
    /// they are currently entitled to open. Don't infer grants from a brief.
    pub(in crate::native) async fn report_seat(
        &self,
        tx: &Transaction<'_>,
        owner: &str,
        perspective: &Value,
        replay: bool,
    ) -> Result<Side> {
        let side = self.seat(owner)?;
        let access = self.recording_access(tx, side).await?;
        if perspective != side.name() {
            if !replay {
                return Err(super::UNAVAILABLE.into());
            }
            access.authorize(perspective)?;
        }
        Ok(side)
    }

    pub(super) async fn recording_access(
        &self,
        tx: &Transaction<'_>,
        seat: Side,
    ) -> Result<Access> {
        self.check_recording()?;
        let job = if self.is_heist() && seat == Side::Runner && self.winner.is_some() {
            Some(self.attempt(tx).await?.route.job)
        } else {
            None
        };
        Ok(self.replay_access(seat, job, now()))
    }
}

impl Access {
    /// The read-only archive and built-in puzzle tapes supply a trusted
    /// server-side header instead of a native Match.
    pub(super) fn archived(brief: &Value) -> Result<Self> {
        let seat = |v: &Value| match v.as_str() {
            Some("runner") => Some(Side::Runner),
            Some("corp") => Some(Side::Corp),
            _ => None,
        };
        Ok(Self {
            seat: seat(&brief["side"]).ok_or("This recording is incomplete.")?,
            complete: !brief["winner"].is_null(),
            expired: super::playback::available(brief).is_err(),
            shared: brief["shared"] == true,
            granted: seat(&brief["grantedView"]),
            solo: false,
        })
    }

    pub(super) fn authorize(self, requested: &Value) -> Result<View> {
        let view = View::replay(requested)?;
        if !self.complete {
            return Err("Complete the match first".into());
        }
        if self.expired {
            return Err(super::playback::EXPIRED.into());
        }
        match view {
            View::Seat(seat) if seat == self.seat || self.granted == Some(seat) => Ok(view),
            _ if self.shared => Ok(view),
            View::Full => Err("Both seats must share first".into()),
            _ => Err("Your opponent hasn’t shared that view.".into()),
        }
    }

    pub(super) fn link(self, requested: &Value) -> Result<View> {
        let view = self.authorize(requested)?;
        if view == View::Seat(self.seat) || self.solo && self.shared {
            Ok(view)
        } else {
            Err("You can only link your own view of this match.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn finished() -> Match {
        serde_json::from_value(json!({
            "id":"recording", "seed":"test", "title":"table", "at":1,
            "seats":{"corp":{"owner":"AI","name":"AI","account":false},"runner":{"owner":"player","name":"Player","account":true}},
            "revision":2,"branch":0,"head":2,"score":{},"winner":"runner",
            "replayExpiresAt":200
        })).unwrap()
    }

    #[test]
    fn granting_a_seat_never_grants_omni_or_redistribution() {
        let mut m = finished();
        m.settings.insert("room".into(), "table".into());
        m.granted_view = Some(Side::Corp);
        assert!(
            m.replay_access(Side::Runner, None, 100)
                .authorize(&json!("corp"))
                .is_err()
        );
        m.shares = serde_json::from_value(json!(["corp"])).unwrap();
        let grant = m.replay_access(Side::Runner, None, 100);
        assert_eq!(
            grant.authorize(&json!("corp")).unwrap(),
            View::Seat(Side::Corp)
        );
        assert!(grant.authorize(&json!("omni")).is_err());
        assert!(grant.link(&json!("corp")).is_err());
        assert!(grant.link(&json!("runner")).is_ok());
        let expired = m.replay_access(Side::Runner, None, 200);
        assert!(expired.granted.is_none());
        assert!(expired.link(&json!("runner")).is_err());
    }

    #[test]
    fn only_a_verified_final_raid_releases_the_plan_and_guest_expiry_wins() {
        let mut m = finished();
        m.settings.insert("heistSeed".into(), "secret".into());
        m.guest_expires_at = Some(150);
        let opening = m.replay_access(Side::Runner, None, 100);
        assert!(!opening.shared);
        assert!(opening.link(&json!("corp")).is_err());
        let final_raid = m.replay_access(Side::Runner, Some(Job::Hq), 100);
        assert!(final_raid.link(&json!("omni")).is_ok());
        assert!(!m.replay_access(Side::Runner, Some(Job::Hq), 150).shared);
        assert!(!m.replay_access(Side::Corp, Some(Job::Hq), 100).shared);
        m.winner = None;
        assert!(
            m.replay_access(Side::Runner, Some(Job::Hq), 100)
                .authorize(&json!("runner"))
                .is_err()
        );
    }
}

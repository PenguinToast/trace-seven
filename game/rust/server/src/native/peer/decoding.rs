//! A client can reject a board after a successful write. Keep a small window
//! for frames already in flight, including background games and observers.
//! A match confirms a delivery attempt. Only the browser can report a decode failure.
use serde_json::Value;

#[derive(Default)]
pub(super) struct Deliveries {
    recent: [Option<([u8; 24], i32)>; 4],
    reported: bool,
}

impl Deliveries {
    // Use the authorized outgoing snapshot, never the requested match. A
    // recording or retired raid can be viewed without a live board grant.
    pub(super) fn watch_reply(&mut self, snapshot: &Value) {
        let brief = &snapshot["brief"];
        if let Some(id) = brief["id"].as_str()
            && let Some(revision) = brief["revision"].as_u64()
            && let Ok(revision) = i32::try_from(revision)
        {
            self.sent(id, revision);
        }
    }

    pub(super) fn sent(&mut self, id: &str, revision: i32) {
        if !self.reported
            && let Ok(key) = id.as_bytes().try_into()
        {
            let stamp = Some((key, revision));
            if self.recent[0] != stamp {
                self.recent.rotate_right(1);
                self.recent[0] = stamp;
            }
        }
    }

    // At most one notice per socket. Ignore duplicates and guesses identically.
    pub(super) fn rejected<'a>(&mut self, frame: &'a Value) -> Option<&'a str> {
        let id = frame["match"].as_str()?;
        let revision = i32::try_from(frame["revision"].as_u64()?).ok()?;
        if self.reported
            || !self
                .recent
                .contains(&Some((id.as_bytes().try_into().ok()?, revision)))
        {
            return None;
        }
        self.reported = true;
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_read_only_watch_is_a_delivery_without_a_live_subscription() {
        let mut delivery = Deliveries::default();
        let id = "abcdeABCDE12345abcdeABCD";
        delivery.watch_reply(&json!({
            "brief":{"id":id,"revision":41}, "step":37, "readOnly":true, "view":{}
        }));
        let notice = |revision| json!({"match":id,"revision":revision});
        assert_eq!(delivery.rejected(&notice(37)), None);
        assert_eq!(delivery.rejected(&notice(41)), Some(id));
    }

    #[test]
    fn only_a_recent_board_on_this_socket_can_signal_a_decode_failure_once() {
        let mut delivery = Deliveries::default();
        let id = "abcdeABCDE12345abcdeABCD";
        let frame = |revision| json!({"match":id,"revision":revision});
        assert_eq!(delivery.rejected(&frame(37)), None);
        for i in 36..=40 {
            delivery.sent(id, i);
        }
        delivery.sent(id, 40);
        for rev in [-1, 36, 41] {
            assert_eq!(delivery.rejected(&frame(rev)), None);
        }
        assert_eq!(
            delivery.rejected(&json!({"match":"different0123456789ABCDE","revision":37})),
            None
        );
        assert_eq!(delivery.rejected(&frame(37)), Some(id));
        delivery.sent(id, 41);
        assert_eq!(delivery.rejected(&frame(37)), None);
        assert_eq!(delivery.rejected(&frame(41)), None);
    }
}

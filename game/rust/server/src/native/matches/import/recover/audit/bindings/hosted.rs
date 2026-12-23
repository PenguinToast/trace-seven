//! A facedown move abandons its original hand handle. Check both sides
//! of an explicit hand-to-host receipt against the same journal entry.
use super::*;
use trace7_rules::Occurrence;

impl Frame<'_> {
    pub(super) fn verify_hosted_moves(&self, omni: &Value) -> Check {
        let moves = omni["boardReceipts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| {
                row["kind"] == "move"
                    && row.get("fromHand").is_some()
                    && self.previous.fresh_line(omni, &row["at"]).is_some()
            });
        let mut used = HashSet::new();
        for row in moves {
            let old = &row["fromHand"];
            let prior = old["uid"]
                .as_str()
                .and_then(|uid| self.previous.issued.get(uid))
                .filter(|t| self.previous.active.contains(&t.handle))
                .ok_or("hosted hand")?;
            let slot = row["uid"]
                .as_str()
                .and_then(|uid| self.new.get(uid))
                .ok_or("hosted slot")?;
            let host = row["host"]
                .as_str()
                .and_then(|uid| self.previous.issued.get(uid).or_else(|| self.new.get(uid)))
                .filter(|t| self.active.contains(&t.handle))
                .ok_or("hosted parent")?;
            if old["side"] != prior.print.card().side.name()
                || !used.insert(prior.handle)
                || !self.board.g.activity().events.iter().any(|e| matches!(e.fact,
                    Occurrence::HostedFacedown { card, host: parent, hand: Some(hand) }
                    // TS can use host() as the first step of a facedown
                    // install. The install itself owns both handles in Rust.
                    | Occurrence::Installed {
                        card, host: Some(parent), hand: Some(hand), public: false, ..
                    }
                    if prior.matches_source(hand) && slot.matches_source(card) && host.matches_source(parent)
                ))
            {
                return Err("hosted move");
            }
        }
        Ok(())
    }
}

#[test]
fn hosted_install_binds_the_hand_receipt_before_an_immediate_rez() {
    use serde_json::json;
    use trace7_rules::{Action, Phase, Server, id};
    let mut g = duplicate_deal();
    g.phase = Phase::Action;
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.corp.clicks = 3;
    let mut host = g.corp.deck.pop().unwrap();
    host.id = id("worlds_plaza").unwrap();
    host.rezzed = true;
    let uid = host.uid;
    let server = g.servers.len();
    g.servers.push(Server {
        id: "remote1".into(),
        root: vec![host],
        ice: vec![],
    });
    g.next_remote = 2;
    for p in &mut g.corp.hand[..2] {
        p.id = id("pad_campaign").unwrap();
    }
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let mut before = snapshot(&g);
    before["logCount"] = 3.into();
    let mut links = Bindings::default();
    links.verify(&g, &before).unwrap();
    let selected = g.corp.hand[1].uid;
    g.begin_recording();
    g.apply(Action::Select(selected)).unwrap();
    assert!(g.piece(selected).unwrap().rezzed);
    let mut after = snapshot(&g);
    after["logCount"] = 5.into();
    after["boardReceipts"] = json!([{"kind":"move","at":4,
        "uid":after["servers"][server]["root"][0]["hosted"][0]["uid"],
        "host":g.uid(uid),"fromHand":{"side":"corp","uid":before["corp"]["hand"][1]["uid"]}}]);
    links.clone().verify(&g, &after).unwrap();
    after["boardReceipts"][0]["fromHand"]["uid"] = before["corp"]["hand"][0]["uid"].clone();
    assert_eq!(links.verify(&g, &after), Err("hosted move"));
}

#[test]
fn scored_host_audit_binds_both_handles_even_with_identical_hq_prints() {
    use serde_json::json;
    use trace7_rules::{Action, Phase, id};
    let mut g = duplicate_deal();
    g.phase = Phase::Action;
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.corp.clicks = 3;
    let mut host = g.corp.deck.pop().unwrap();
    host.id = id("glenn_station").unwrap();
    host.faceup = true;
    let uid = host.uid;
    g.corp.scored.push(host);
    g.corp.points = 2;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let mut before = snapshot(&g);
    before["logCount"] = 3.into();
    let mut links = Bindings::default();
    links.verify(&g, &before).unwrap();
    let selected = g.corp.hand[1].uid;
    g.begin_recording();
    g.apply(Action::Select(selected)).unwrap();
    let mut after = snapshot(&g);
    after["logCount"] = 4.into();
    after["boardReceipts"] = json!([{"kind":"move","at":4,"uid":"new-slot",
        "host":g.uid(uid),"fromHand":{"side":"corp","uid":before["corp"]["hand"][1]["uid"]}}]);
    after["corp"]["scored"][0]["hosted"][0]["uid"] = "new-slot".into();
    links.clone().verify(&g, &after).unwrap();
    let mut wrong = after.clone();
    wrong["boardReceipts"][0]["fromHand"]["uid"] = before["corp"]["hand"][0]["uid"].clone();
    assert_eq!(links.clone().verify(&g, &wrong), Err("hosted move"));
    let mut wrong = after.clone();
    wrong["boardReceipts"][0]["host"] = before["corp"]["identity"]["uid"].clone();
    assert_eq!(links.clone().verify(&g, &wrong), Err("hosted move"));
    after["boardReceipts"][0]
        .as_object_mut()
        .unwrap()
        .remove("fromHand");
    links.verify(&g, &after).unwrap();
}

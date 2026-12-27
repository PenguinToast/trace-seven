//! NRDB 418. Only public evidence of the required subtype permits a swap
//! into Awakening Center. Its installed bioroid is an exchange partner,
//! never a protecting piece of ice that can be picked first.
use super::*;
use crate::{Uid, view};

struct Slot {
    center: Uid,
    hosted: Uid,
    defender: Uid,
    partner: Option<Uid>,
}

fn attack(ice: Value, seen: bool, extra: bool, shared: bool) -> (Board, Slot) {
    let mut rig = json!([{"id":"cordyceps","counters":{"virus":2}}]);
    if shared {
        rig.as_array_mut()
            .unwrap()
            .push(json!({"id":"hivemind","counters":{"virus":1}}));
    }
    let rezzed = ice.is_string();
    let mut p = position(rig, &["inside_job"], json!([ice]), &[]);
    p["corp"]["deck"] = json!(vec!["hedge_fund"; 8]);
    p["runner"]["deck"] = json!(vec!["sure_gamble"; 8]);
    p["corp"]["hand"] = json!(["hedge_fund", "bran_1_0"]);
    let sites = p["servers"].as_array_mut().unwrap();
    sites.push(json!({"id":"remote1","root":[{"id":"awakening_center","rezzed":true}]}));
    if extra {
        sites.push(json!({"id":"rd","ice":[hidden("ice_wall")]}));
    }
    let mut b = Board::open(p);
    let g = &mut b.game;
    let center = g.server("remote1").unwrap().root[0].uid;
    let hosted = g
        .corp
        .hand
        .iter()
        .find(|p| p.id.name() == "bran_1_0")
        .unwrap()
        .uid;
    let slot = Slot {
        center,
        hosted,
        defender: g.server("hq").unwrap().ice[0].uid,
        partner: extra.then(|| g.server("rd").unwrap().ice[0].uid),
    };
    let destination = format!("host/{}", g.uid(center));
    g.install_corp(hosted, destination, 0).unwrap();
    g.settle().unwrap();
    g.piece_mut(slot.defender).unwrap().runner_seen = seen;
    assert!(g.piece(center).unwrap().rezzed);
    assert_eq!(g.piece(slot.defender).unwrap().rezzed, rezzed);
    assert!(g.installed().any(|p| p.uid == hosted));
    assert_eq!(g.piece(hosted).unwrap().host, Some(center));
    assert!(!g.piece(hosted).unwrap().rezzed);
    b.until_action();
    b.card("inside_job");
    b.choose(|a| a["mode"] == "hq" || a["server"] == "hq");
    for _ in 0..12 {
        if !b.accesses.is_empty() || !b.offers().iter().any(|a| a["kind"] == "continue") {
            break;
        }
        b.pass();
    }
    assert!(b.game.successful.servers().iter().any(|id| id == "hq"));
    (b, slot)
}

fn select(b: &mut Board, uid: Uid) {
    let handle = b.game.uid(uid);
    b.choose(|a| a["card"] == handle);
}

// Stop before Smart accepts a lone mandatory partner. The rules must
// still offer precisely that partner to a manual player after a restart.
fn first(b: &mut Board, uid: Uid) {
    b.game.manual_windows[Side::Runner as usize] = true;
    select(b, uid);
    b.game.manual_windows[Side::Runner as usize] = false;
}

fn targets(b: &Board, ids: &[Uid], optional: bool) {
    assert_eq!(b.game.side, Side::Runner);
    assert!(b.accesses.is_empty());
    let offers = b.offers();
    assert_eq!(
        offers.len(),
        ids.len() + usize::from(optional),
        "{offers:?}"
    );
    assert_eq!(offers.iter().any(|a| a["mode"] == "decline"), optional);
    for &uid in ids {
        let p = b.game.piece(uid).unwrap();
        let row = offers
            .iter()
            .find(|a| a["card"] == b.game.uid(uid))
            .unwrap_or_else(|| panic!("{uid} missing from {offers:?}"));
        if p.rezzed {
            assert_eq!(row["id"], p.id.name());
        } else {
            assert!(row.get("id").is_none(), "{row}");
            assert!(!row.to_string().contains(p.id.name()));
        }
    }
    let runner = view::view(&b.game, Side::Runner, &b.game.actions());
    assert!(!runner.to_string().contains("bran_1_0"));
}

fn unchanged(b: &Board, slot: &Slot) {
    assert_eq!(b.game.server("hq").unwrap().ice[0].uid, slot.defender);
    assert_eq!(b.game.piece(slot.hosted).unwrap().host, Some(slot.center));
    assert_eq!(installed(b, "cordyceps").unwrap().virus, 2);
}

fn exchanged(b: &Board, slot: &Slot) {
    let outgoing = b.game.piece(slot.defender).unwrap();
    assert!(outgoing.rezzed);
    assert_eq!(outgoing.host, Some(slot.center));
    assert!(
        b.game
            .server("remote1")
            .unwrap()
            .root
            .iter()
            .any(|p| p.uid == slot.defender)
    );
    let incoming = &b.game.server("hq").unwrap().ice[0];
    assert_eq!(incoming.uid, slot.hosted);
    assert!(incoming.host.is_none());
    assert!(!incoming.rezzed);
    assert_eq!(b.accesses, ["hq"]);
}

#[test]
fn only_a_rezzed_bioroid_can_replace_brans_copy_in_awakening_center() {
    ruling!(
        [418],
        "Cordyceps can swap into a restricted bioroid slot only with a currently rezzed bioroid (fixture)"
    );
    for (ice, seen, legal) in [
        (hidden("ansel_1_0"), false, false),
        (hidden("ansel_1_0"), true, false),
        (json!("palisade"), false, false),
        (json!("ansel_1_0"), false, true),
    ] {
        let (start, slot) = attack(ice, seen, false, false);
        let mut b = start.reopen();
        if !legal {
            assert_eq!(b.accesses, ["hq"]);
            unchanged(&b, &slot);
            continue;
        }
        targets(&b, &[slot.defender], true);
        let mut declined = b.reopen();
        declined.decline();
        unchanged(&declined, &slot);
        assert_eq!(declined.accesses, ["hq"]);

        let mut smart = b.reopen();
        select(&mut smart, slot.defender);
        exchanged(&smart, &slot);
        assert_eq!(installed(&smart, "cordyceps").unwrap().virus, 1);

        first(&mut b, slot.defender);
        let mut second = b.reopen();
        targets(&second, &[slot.hosted], false);
        unchanged(&second, &slot);
        select(&mut second, slot.hosted);
        exchanged(&second, &slot);
        assert_eq!(installed(&second, "cordyceps").unwrap().virus, 1);
    }
}

#[test]
fn an_ordinary_hidden_partner_keeps_the_first_pick_legal_without_opening_a_restricted_slot() {
    for (ice, legal) in [
        (hidden("ansel_1_0"), false),
        (json!("palisade"), false),
        (json!("ansel_1_0"), true),
    ] {
        let (mut b, slot) = attack(ice, false, true, false);
        let other = slot.partner.unwrap();
        targets(&b, &[slot.defender], true);
        first(&mut b, slot.defender);
        let mut second = b.reopen();
        let mut choices = vec![other];
        if legal {
            choices.push(slot.hosted);
        }
        targets(&second, &choices, false);
        if !second.game.piece(slot.defender).unwrap().rezzed {
            let view = view::view(&second.game, Side::Runner, &second.game.actions());
            assert!(!view["promptMessage"].to_string().contains("ansel_1_0"));
        }
        select(&mut second, other);
        assert_eq!(second.game.server("hq").unwrap().ice[0].uid, other);
        assert_eq!(second.game.server("rd").unwrap().ice[0].uid, slot.defender);
        assert_eq!(
            second.game.piece(slot.hosted).unwrap().host,
            Some(slot.center)
        );
        assert_eq!(installed(&second, "cordyceps").unwrap().virus, 1);
    }
}

#[test]
fn a_hosted_exchange_waits_for_the_selected_virus_holder_and_survives_reopening() {
    let (mut b, slot) = attack(json!("ansel_1_0"), false, false, true);
    targets(&b, &[slot.defender], true);
    first(&mut b, slot.defender);
    targets(&b, &[slot.hosted], false);
    select(&mut b, slot.hosted);
    unchanged(&b, &slot);
    assert!(b.accesses.is_empty());
    for (holder, expected) in [("cordyceps", (1, 1)), ("hivemind", (2, 0))] {
        let mut branch = b.reopen();
        branch.card(holder);
        exchanged(&branch, &slot);
        assert_eq!(
            (
                installed(&branch, "cordyceps").unwrap().virus,
                installed(&branch, "hivemind").unwrap().virus
            ),
            expected
        );
    }
}

#[test]
fn neither_virus_holder_can_pay_after_an_exchange_target_becomes_ineligible() {
    let (mut start, slot) = attack(json!("ansel_1_0"), false, true, true);
    first(&mut start, slot.defender);
    select(&mut start, slot.hosted);
    let payments = start.game.actions();
    assert_eq!(payments.len(), 2);
    for uid in [slot.defender, slot.center] {
        let mut branch = start.reopen();
        branch.game.piece_mut(uid).unwrap().rezzed = false;
        reject_payments(&branch, &payments);
    }
    let mut branch = start.reopen();
    let defender = branch.game.server_mut("hq").unwrap().ice.pop().unwrap();
    branch.game.server_mut("rd").unwrap().ice.push(defender);
    reject_payments(&branch, &payments);
}

fn reject_payments(b: &Board, payments: &[Action]) {
    let mut branch = b.reopen();
    let before = serde_json::to_vec(&branch.game).unwrap();
    assert!(branch.game.actions().is_empty());
    assert!(branch.offers().is_empty());
    for action in payments {
        assert!(branch.game.apply(action.clone()).is_err());
        assert_eq!(serde_json::to_vec(&branch.game).unwrap(), before);
    }
}

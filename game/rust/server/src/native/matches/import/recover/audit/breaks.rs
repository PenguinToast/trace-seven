//! Compact recordings from before per-activation counter prices still
//! retain the public counter receipt. Recover an omitted term only when
//! both the receipt and the same installation's balance prove it. Normal
//! offer matching still checks the price, target and selected rows.
use super::{Bindings, Value, json};
use trace7_rules::{Game, Piece};

/// The rules keep installed programs in the rig even when the archive
/// nests them under a host. Follow the previously verified host chain,
/// requiring a unique match for every copy, independent of display order.
fn installation<'a>(
    g: &Game,
    links: &Bindings,
    board: &'a Value,
    piece: &Piece,
) -> Option<&'a Value> {
    let matches = |face: &&Value| links.bound_copy(g, face) == Some(piece.uid);
    if let Some(host) = piece.host {
        let parent = installation(g, links, board, g.piece(host)?)?;
        let mut faces = parent["hosted"].as_array()?.iter().filter(matches);
        let face = faces.next()?;
        return (faces.next().is_none() && face["hostedState"] == "installed").then_some(face);
    }
    let sites = board["servers"].as_array()?.iter().flat_map(|server| {
        ["ice", "root"]
            .into_iter()
            .flat_map(move |zone| server[zone].as_array().into_iter().flatten())
    });
    let mut faces = board["rig"]
        .as_array()?
        .iter()
        .chain(sites)
        .chain(board["run"].get("temporaryIce"))
        .filter(matches);
    let face = faces.next()?;
    faces.next().is_none().then_some(face)
}

pub(super) fn counter(g: &Game, links: &Bindings, played: &Value, board: &Value) -> Option<Value> {
    if played["kind"] != "break"
        || played.get("breakCounter").is_some()
        || played.get("counterBoost").is_some()
    {
        return None;
    }
    let breaker = &played["breaker"];
    let uid = breaker["uid"].as_str()?;
    let copy = links.bound_copy(g, breaker)?;
    let prior = g.rig.iter().find(|p| p.uid == copy)?;
    let after = installation(g, links, board, prior)?;
    let mut rows = board["boardReceipts"]
        .as_array()?
        .iter()
        .filter(|r| r["kind"] == "counter" && r["uid"] == uid);
    let row = rows.next()?;
    if rows.next().is_some() {
        return None;
    }
    let kind = row["counter"].as_str()?;
    let before = match kind {
        "power" => prior.power,
        "virus" => prior.virus,
        _ => return None,
    };
    let count =
        i64::from(before) - i64::from(u16::try_from(after["counters"][kind].as_u64()?).ok()?);
    (count > 0 && row["amount"] == -count).then(|| json!({"type":kind,"count":count}))
}

#[test]
fn a_counter_debit_follows_the_same_installed_copy_on_the_same_ice() {
    use super::bindings::{duplicate_deal, snapshot};
    use trace7_rules::id;

    let mut g = duplicate_deal();
    for _ in 0..2 {
        let mut ice = g.corp.hand.pop().unwrap();
        ice.id = id("palisade").unwrap();
        ice.rezzed = true;
        let mut breaker = g.runner.hand.pop().unwrap();
        breaker.id = id("botulus").unwrap();
        breaker.faceup = true;
        breaker.virus = 2;
        breaker.host = Some(ice.uid);
        g.rig.push(breaker);
        g.servers[0].ice.push(ice);
    }
    let mut links = Bindings::default();
    let mut board = snapshot(&g);
    links.verify(&g, &board).unwrap();
    let uid = board["servers"][0]["ice"][0]["hosted"][0]["uid"].clone();
    let played = json!({"kind":"break","breaker":{"uid":uid,"id":"botulus"}});
    board["boardReceipts"] = json!([{"kind":"counter","counter":"virus","uid":uid,"amount":-1}]);
    board["servers"][0]["ice"][1]["hosted"][0]["counters"]["virus"] = 1.into();
    assert_eq!(counter(&g, &links, &played, &board), None);
    board["servers"][0]["ice"][1]["hosted"][0]["counters"]["virus"] = 2.into();
    board["servers"][0]["ice"][0]["hosted"][0]["counters"]["virus"] = 1.into();
    assert_eq!(
        counter(&g, &links, &played, &board),
        Some(json!({"type":"virus","count":1}))
    );
    board["servers"][0]["ice"][0]["hosted"][0]["hostedState"] = "held".into();
    assert_eq!(counter(&g, &links, &played, &board), None);
    let moved = board["servers"][0]["ice"][0]["hosted"].take();
    board["servers"][0]["ice"][1]["hosted"] = moved;
    board["servers"][0]["ice"][1]["hosted"][0]["hostedState"] = "installed".into();
    assert_eq!(counter(&g, &links, &played, &board), None);
}

/// Early TS plans could report a zero price for a paid break. TS
/// singleBreak (engine/breakers.ts) also quotes only the surcharge when
/// its payment callback itself spends credits. Never trust a balance delta,
/// the print alone or a receipt from a different invocation.
pub(super) fn callback(links: &Bindings, played: &Value, board: &Value) -> Option<i16> {
    if played["kind"] != "break" || played["credits"] != 0 || played["clicks"] != 0 {
        return None;
    }
    links.account(played["breaker"]["uid"].as_str()?)?;
    paid_break(played, board, links.fresh(board)?)
}

fn paid_break(played: &Value, board: &Value, fresh: &[Value]) -> Option<i16> {
    let [debit] = board["resources"].as_array()?.as_slice() else {
        return None;
    };
    let mut breaks = fresh
        .iter()
        .filter(|e| e["kind"] == "run" && e["break"].is_object());
    let row = breaks.next()?;
    if breaks.next().is_some()
        || debit["side"] != "runner"
        || debit["kind"] != "credits"
        || debit["reason"] != "paid"
        || row["break"]["ice"] != played["ice"]
        || row["break"]["indices"] != played["subroutines"]
    {
        return None;
    }
    let source = &played["breaker"];
    if let Some(count) = board.get("eventCount") {
        let action = &debit["action"];
        if action["kind"] != "ability"
            || action["uid"] != source["uid"]
            || action["id"] != source["id"]
            || row["action"] != *action
            || debit["cause"]["kind"] != "event"
        {
            return None;
        }
        let offset = count
            .as_u64()?
            .checked_sub(debit["cause"]["event"].as_u64()?)?;
        let payment = fresh.iter().rev().nth(usize::try_from(offset).ok()?)?;
        if payment["type"] != "payment" || payment["action"] != *action {
            return None;
        }
    } else {
        // Before event handles, owner pointed to the log entry. Only
        // accept the sole fresh event for that owner and physical source.
        if fresh.len() != 1
            || debit.get("cause").is_some()
            || debit.get("action").is_some()
            || debit["owner"].as_u64()? != row["at"].as_u64()?
            || debit["sourceId"] != source["id"]
            || row["break"]["source"] != *source
        {
            return None;
        }
    }
    let amount = i16::try_from(debit["amount"].as_i64()?.checked_neg()?).ok()?;
    (amount > 0).then_some(amount)
}

#[test]
fn a_zero_price_needs_the_debit_for_this_exact_activation_and_rows() {
    let played = json!({"breaker":{"id":"cleaver","uid":"one"},
        "ice":{"id":"palisade","uid":"wall"},"subroutines":[0]});
    let mut board = json!({"resources":[
        {"kind":"credits","side":"runner","reason":"paid","sourceId":"cleaver","amount":-1,"owner":8}
    ]});
    let mut row = json!({"kind":"run","at":8,"break":{
        "source":played["breaker"],"ice":played["ice"],"indices":[0]
    }});
    assert_eq!(paid_break(&played, &board, &[row.clone()]), Some(1));
    row["break"]["source"]["uid"] = "another".into();
    assert_eq!(paid_break(&played, &board, &[row.clone()]), None);
    row["break"]["source"] = played["breaker"].clone();
    board["resources"][0]["owner"] = 7.into();
    assert_eq!(paid_break(&played, &board, &[row.clone()]), None);
    board["resources"][0]["owner"] = 8.into();
    board["eventCount"] = 5.into();
    assert_eq!(paid_break(&played, &board, &[row.clone()]), None);

    let action = json!({"kind":"ability","id":"cleaver","uid":"one","playAt":8});
    board["resources"][0]["action"] = action.clone();
    board["resources"][0]["cause"] = json!({"kind":"event","event":4});
    row["action"] = action.clone();
    let mut fresh = [
        json!({"kind":"effect","type":"payment","action":action}),
        row,
    ];
    assert_eq!(paid_break(&played, &board, &fresh), Some(1));
    fresh[1]["break"]["indices"] = json!([1]);
    assert_eq!(paid_break(&played, &board, &fresh), None);
    fresh[1]["break"]["indices"] = json!([0]);
    fresh[0]["action"]["playAt"] = 7.into();
    assert_eq!(paid_break(&played, &board, &fresh), None);
}

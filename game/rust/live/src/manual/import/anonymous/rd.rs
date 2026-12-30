//! A Runner's recorded R&D order lists prints. Only a deferred return
//! retires all of the inspected addresses. In-place orders and retained
//! references must keep their exact physical targets.
use super::super::verify::choice::deferred_prefix;
use super::{Action, ManualMatch, Node, Ordering, Side, anonymous_pair, mentions, same_position};
use serde_json::Value;
use trace7_archive::resolution::Resolution;

pub(super) fn compare<'a>(
    prefix: impl Iterator<Item = &'a ManualMatch>,
    before: &Node,
    after: &Node,
    order: &Value,
    left: &ManualMatch,
    right: &ManualMatch,
) -> Option<Ordering> {
    let targets = order["targets"].as_array()?;
    let n = targets.len();
    if order["actor"] != "runner" || order["kind"] != "order" || order["deck"] != true {
        return None;
    }
    let a = left.game.corp.deck.get(..n)?;
    let b = right.game.corp.deck.get(..n)?;
    let mut changed = (0..n).filter(|&i| a[i].uid != b[i].uid);
    let first = changed.next()?;
    let second = changed.next()?;
    let x = a[first].uid;
    let y = a[second].uid;
    if changed.next().is_some() || x != b[second].uid || y != b[first].uid {
        return None;
    }
    let (parent, i, j) = anonymous_pair(prefix, Side::Corp, x, y, a[first].id.name())?;
    let prior = &parent.game;
    let saved = Resolution::load(before).ok()?;
    let original = deferred_prefix(prior, &saved).ok()?;
    // For retirement the links must be direct. A shared reference would
    // make the count below insufficient to rule out other owners.
    let selection = before.get("resolution")?.get("selection")?;
    let top = selection.get("top")?.as_array()?;
    if prior.side != Side::Runner
        || original.len() != n
        || selection.get("source")?.get("$piece")?.as_str()? != prior.uid(prior.prompt?.source)
        || !selection.get("order")?.as_array()?.is_empty()
        || top.len() != n
        || i >= n
        || j >= n
    {
        return None;
    }

    let deck = before.get("root")?.get("corp")?.get("deck")?.as_array()?;
    let returned = after.get("root")?.get("corp")?.get("deck")?.as_array()?;
    let table = before.get("pieces")?;
    let last = prior.next_handle().checked_add(u64::try_from(n).ok()?)?;
    if left.game.next_handle() != last
        || table.get(&prior.handle(&original[i]))?.to_json()
            != table.get(&prior.handle(&original[j]))?.to_json()
    {
        return None;
    }
    for (slot, card) in original.iter().enumerate() {
        let key = prior.handle(card);
        let out = a.iter().position(|p| p.uid == card.uid)?;
        let fresh = left.game.handle(&a[out]);
        // Exactly one live row, one deck address and one link in the
        // inspected prefix. The new address belongs only to the pile.
        if !parent
            .menu(Side::Runner)
            .contains(&Action::Select(card.uid))
            || deck.get(slot)?.as_str()? != key
            || top[slot].get("$piece")?.as_str()? != key
            || mentions(before, &key) != 3
            || mentions(after, &key) != 0
            || targets[out].as_object()?.len() != 1
            || targets[out]["id"] != card.id.name()
            || a[out].handle != last - 1 - out as u64
            || returned.get(out)?.as_str()? != fresh
            || mentions(after, &fresh) != 2
            || table.get(&key)?.to_json() != after.get("pieces")?.get(&fresh)?.to_json()
        {
            return None;
        }
    }
    let mut aligned = left.clone();
    aligned.game.corp.deck[first].uid = y;
    aligned.game.corp.deck[second].uid = x;
    (same_position(&aligned, right)
        && left.game.activity() == right.game.activity()
        && left.menu == right.menu
        && left.game.actions() == left.menu
        && right.game.actions() == right.menu)
        .then(|| x.cmp(&y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::{id, tests::starter};
    use serde_json::json;
    use trace7_rules::{Effect, Phase, Side::Runner};

    fn image(g: &super::super::Game) -> Value {
        let mut table = json!({});
        let mut keys = Vec::new();
        for p in &g.corp.deck[..4] {
            let handle = g.handle(p);
            table[&handle] = json!({"id":p.id.name(),"zone":"deck","marks":{}});
            keys.push(handle);
        }
        json!({"schema":2,"pieces":table,"root":{"corp":{"deck":keys}}})
    }

    fn inspected() -> (ManualMatch, Value) {
        let mut parent = starter("anonymous-rd-return");
        parent.begin_revision(1);
        let trace7_rules::DecisionSnapshot { game: g, menu } = parent.point.fixture_mut();
        g.active = Runner;
        g.side = Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 3;
        let mut card = g.runner.hand.pop().unwrap();
        card.id = id("cataloguer").unwrap();
        card.faceup = true;
        let source = card.uid;
        g.rig.push(card);
        for (c, name) in
            g.corp
                .deck
                .iter_mut()
                .zip(["hedge_fund", "enigma", "hedge_fund", "ice_wall"])
        {
            c.id = id(name).unwrap();
        }
        g.ask(
            Runner,
            Runner,
            source,
            Effect::OrderRd {
                side: Runner,
                count: 4,
            },
        )
        .unwrap();
        *menu = g.actions();
        let top: Vec<_> = g.corp.deck[..4]
            .iter()
            .map(|c| json!({"$piece":g.handle(c)}))
            .collect();
        let mut before = image(g);
        before["pieces"][g.uid(source)] = json!({"id":"cataloguer","zone":"installed"});
        before["resolution"] = json!({"choice":{"choose":"arrange-rd","card":"cataloguer"},
            "selection":{"order":[],"source":{"$piece":g.uid(source)},"top":top}
        });
        (parent, before)
    }

    #[test]
    fn a_sift_binds_the_completed_movements_and_remaining_physical_order() {
        use super::super::super::verify::choice;
        use trace7_rules::{Side::Corp, cards::selection::Sift};
        let mut m = starter("sift-return");
        let g = &mut m.game;
        g.active = Corp;
        g.side = Corp;
        g.phase = Phase::Action;
        g.corp.hand[0].id = id("cultivate").unwrap();
        let source = g.corp.hand[0].uid;
        let trashed = id("ice_wall").unwrap();
        let added = id("enigma").unwrap();
        g.ask(
            Corp,
            Corp,
            source,
            Effect::SiftRd {
                count: 3,
                step: Sift::Arrange { trashed, added },
            },
        )
        .unwrap();
        g.selected.push(g.corp.deck[1].uid);
        let top: Vec<_> = g.corp.deck[..3]
            .iter()
            .map(|p| json!({"$piece":g.handle(p)}))
            .collect();
        let mut saved = image(g);
        saved["resolution"] = json!({
            "choice":{"choose":"arrange-rd","card":"cultivate"},
            "selection":{"top":top,"order":[top[1]],"trashed":trashed.name(),"added":added.name()}
        });
        let check = |image: &Value| {
            let node: Node = serde_json::from_value(image.clone()).unwrap();
            choice::compare(g, &Resolution::load(&node).unwrap())
        };
        check(&saved).unwrap();
        for (role, value) in [
            ("trashed", json!(added.name())),
            ("added", json!(trashed.name())),
            ("order", json!([top[2]])),
            ("source", top[0].clone()),
        ] {
            let mut invalid = saved.clone();
            invalid["resolution"]["selection"][role] = value;
            assert!(check(&invalid).is_err(), "{role}");
        }
    }

    #[test]
    fn a_partial_order_still_identifies_the_exact_copy_before_handle_retirement() {
        use super::super::super::verify::choice;
        let (parent, mut before) = inspected();
        let choose = |index: usize| {
            let mut next = parent.clone();
            next.begin_revision(2);
            // This was one position, not a submitted order. An incomplete
            // batch would require a decline which this prompt never offers.
            let uid = parent.game.corp.deck[index].uid;
            let option = next
                .menu(Runner)
                .iter()
                .position(|a| *a == Action::Select(uid))
                .unwrap();
            next.apply(Runner, next.revision(), option).unwrap();
            assert_eq!(next.game.selected, [uid]);
            next
        };
        let first = choose(0);
        let other = choose(2);
        assert_eq!(first.game.corp.deck, other.game.corp.deck);
        let links = &mut before["resolution"]["selection"];
        links["order"] = json!([links["top"][2]]);
        let check = |m: &ManualMatch, saved: &Value| {
            let node: Node = serde_json::from_value(saved.clone()).unwrap();
            choice::compare(&m.game, &Resolution::load(&node).unwrap())
        };
        assert!(check(&other, &before).is_ok());
        assert!(check(&first, &before).is_err());
        assert!(check(&parent, &before).is_err());
        let mut stale = before.clone();
        stale["resolution"]["selection"]["top"]
            .as_array_mut()
            .unwrap()
            .swap(0, 2);
        assert!(check(&other, &stale).is_err());
        before["resolution"]["selection"]["source"] =
            json!({"$piece":parent.game.handle(&parent.game.corp.deck[1])});
        assert!(check(&other, &before).is_err());
    }

    #[test]
    fn a_returned_rd_order_can_retire_only_the_two_indistinguishable_labels() {
        let (parent, before) = inspected();
        let old = parent.game.handle(&parent.game.corp.deck[0]);
        let run = |slots: [usize; 4]| {
            let mut next = parent.clone();
            let picks = slots.map(|i| next.game.corp.deck[i].uid);
            next.begin_revision(2);
            next.apply_picks(Runner, next.revision(), picks.to_vec())
                .unwrap();
            next
        };
        let a = run([1, 0, 3, 2]);
        let b = run([1, 2, 3, 0]);
        let after = image(&a.game);
        let targets: Vec<_> = a.game.corp.deck[..4]
            .iter()
            .map(|p| json!({"id":p.id.name()}))
            .collect();
        let order = json!({"kind":"order","actor":"runner","deck":true,"targets":targets});
        let check = |parent: &ManualMatch,
                     before: &Value,
                     after: &Value,
                     order: &Value,
                     a: &ManualMatch,
                     b: &ManualMatch| {
            let first = serde_json::from_value(before.clone()).unwrap();
            let last = serde_json::from_value(after.clone()).unwrap();
            compare([parent].into_iter(), &first, &last, order, a, b)
        };
        let canonical = check(&parent, &before, &after, &order, &a, &b).unwrap();
        assert_ne!(canonical, Ordering::Equal);
        assert_eq!(
            check(&parent, &before, &after, &order, &b, &a),
            Some(canonical.reverse())
        );

        let mut forged = before.clone();
        forged["pieces"][&old]["marks"]["extra"] = 1.into();
        assert!(check(&parent, &forged, &after, &order, &a, &b).is_none());
        let mut held = after.clone();
        held["resume"] = json!({"$piece":old});
        assert!(check(&parent, &before, &held, &order, &a, &b).is_none());
        let mut addressed = order.clone();
        addressed["targets"][1]["uid"] = json!(old);
        assert!(check(&parent, &before, &after, &addressed, &a, &b).is_none());
        let mut known = parent.clone();
        known.game.corp.deck[0].runner_seen = true;
        assert!(check(&known, &before, &after, &order, &a, &b).is_none());
        let mut changed = b.clone();
        changed.game.runner.credits += 1;
        assert!(check(&parent, &before, &after, &order, &a, &changed).is_none());
    }
}

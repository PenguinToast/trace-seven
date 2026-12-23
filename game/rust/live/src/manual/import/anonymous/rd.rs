//! A Runner's recorded R&D order lists prints. Only a deferred return
//! retires all of the inspected addresses. In-place orders and retained
//! references must keep their exact physical targets.
use super::{
    Action, Effect, ManualMatch, Node, Ordering, Phase, Side, anonymous_pair, mentions,
    same_position,
};
use serde_json::Value;
use trace7_rules::{cards::orders::Rule, definition};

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
    let prompt = prior.prompt?;
    let source = prior.piece(prompt.source)?;
    let saved = before.get("resolution")?;
    let selection = saved.get("selection")?;
    let top = selection.get("top")?.as_array()?;
    if prior.side != Side::Runner
        || prior.phase != Phase::Choice
        || saved.get("choice")?.get("choose")?.as_str()? != "arrange-rd"
        || !matches!(prompt.effect, Effect::OrderRd { side: Side::Runner, count } if usize::from(count) == n)
        || !matches!(definition(source.id)?.order_rule, Some(Rule::DeferredOrder))
        || saved.get("choice")?.get("card")?.as_str()? != source.id.name()
        || selection.get("source")?.get("$piece")?.as_str()? != prior.handle(source)
        || !selection.get("order")?.as_array()?.is_empty()
        || !prior.selected.is_empty()
        || top.len() != n
        || i >= n
        || j >= n
    {
        return None;
    }

    let original = prior.corp.deck.get(..n)?;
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
    use trace7_rules::Side::Runner;

    fn image(g: &super::super::Game) -> Value {
        let mut table = json!({});
        let mut keys = Vec::new();
        for p in &g.corp.deck[..4] {
            let handle = g.handle(p);
            table[&handle] = json!({"id":p.id.name(),"zone":"deck","marks":{}});
            keys.push(handle);
        }
        json!({"pieces":table,"root":{"corp":{"deck":keys}}})
    }

    #[test]
    fn a_returned_rd_order_can_retire_only_the_two_indistinguishable_labels() {
        let mut parent = starter("anonymous-rd-return");
        parent.begin_revision(1);
        let g = &mut parent.game;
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
        parent.menu = g.actions();
        let old = g.handle(&g.corp.deck[0]);
        let top: Vec<_> = g.corp.deck[..4]
            .iter()
            .map(|c| json!({"$piece":g.handle(c)}))
            .collect();
        let mut before = image(g);
        before["resolution"] = json!({"choice":{"choose":"arrange-rd","card":"cataloguer"},
            "selection":{"order":[],"source":{"$piece":g.uid(source)},"top":top}
        });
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

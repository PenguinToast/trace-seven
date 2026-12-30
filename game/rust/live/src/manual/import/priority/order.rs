//! The saved reaction list retains dormant instructions. Smart timing
//! can offer a smaller group without discarding those instructions.
use super::{Game, ManualMatch, Node, Pieces, same_copy};
use trace7_archive::resolution::Resolution;
use trace7_rules::{Action, Uid};

type Check<T> = Result<T, &'static str>;

fn occurrences<'a>(saved: &Resolution<'a>, field: &'a Node) -> Check<Vec<&'a Node>> {
    let group = saved.resolve(field).map_err(|_| "order-list")?;
    let rows = group
        .get("$array")
        .unwrap_or(group)
        .as_array()
        .ok_or("order-list")?;
    let mut found: Vec<&Node> = Vec::with_capacity(rows.len());
    for row in rows {
        let entry = saved.resolve(row).map_err(|_| "order-list")?;
        if found.iter().any(|&p| std::ptr::eq(p, entry)) {
            return Err("order-duplicate");
        }
        found.push(entry);
    }
    Ok(found)
}

fn sources<'a, 'm>(
    game: &Game,
    actions: impl Iterator<Item = &'m Action>,
    saved: &Resolution<'a>,
    pieces: &Pieces<'_>,
    rows: &[&'a Node],
) -> Check<Vec<(&'a Node, Uid)>> {
    // Compare a multiset of physical copies. Repeated triggers on one
    // source remain separate occurrences, independent of menu ordering.
    let mut sources = actions
        .filter_map(|choice| game.ordered_source(choice))
        .collect::<Vec<_>>();
    if sources.is_empty() || sources.len() != rows.len() {
        return Err("order-count");
    }
    let mut matched = Vec::with_capacity(rows.len());
    for &row in rows {
        let card = row
            .get("card")
            .and_then(|n| saved.resolve(n).ok())
            .and_then(|n| n.get("$piece"));
        let at = sources
            .iter()
            .position(|&uid| same_copy(game, pieces, card, Some(uid)))
            .ok_or("order-source")?;
        matched.push((row, sources.swap_remove(at)));
    }
    Ok(matched)
}

fn ready_subset(pending: &[(&Node, Uid)], offered: &[&Node]) -> Check<()> {
    // TS stores shared object references. A new instruction on the
    // same piece is not a member of the archived pending set.
    let mut seen = std::collections::BTreeMap::new();
    let mut matched = 0;
    for &(row, uid) in pending {
        let ready = offered.iter().any(|&q| std::ptr::eq(row, q));
        matched += usize::from(ready);
        // A physical source alone cannot tell us which of its repeated
        // instructions is dormant. Never guess based on list order.
        if seen
            .insert(uid, ready)
            .is_some_and(|before| before != ready)
        {
            return Err("order-ambiguous");
        }
    }
    if matched != offered.len() {
        return Err("order-subset");
    }
    Ok(())
}

pub(super) fn verify(
    game: &ManualMatch,
    saved: &Resolution<'_>,
    pieces: &Pieces<'_>,
    held: bool,
) -> Check<()> {
    let g = game.trusted_game();
    let list = saved
        .selection
        .get("reactions")
        .and_then(|n| saved.resolve(n).ok())
        .and_then(|n| n.get("list"))
        .ok_or("order-list")?;
    let pending = occurrences(saved, list)?;
    let matched = sources(g, g.legal_actions().iter(), saved, pieces, &pending)?;
    let menu = game.menu(g.side).iter();
    let Some(ready) = saved.selection.get("ready") else {
        return sources(g, menu, saved, pieces, &pending).map(drop);
    };
    let offered = occurrences(saved, ready)?;
    ready_subset(&matched, &offered)?;
    // Run choices can already be filtered in the interactive menu. Corp
    // orders use the player-facing policy later. TS readyReactions and the
    // native player menu both leave all sources available on Manual or Hold.
    let policy = g.automation();
    let all = held || !policy.smart(g.side);
    sources(
        g,
        menu.filter(|a| all || policy.useful_offer(a)),
        saved,
        pieces,
        &offered,
    )
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::tests::starter;
    use serde_json::{Value, json};
    use trace7_rules::{
        Phase, RecoveryStop, Server,
        Side::{Corp, Runner},
        id,
    };

    #[test]
    fn a_repeated_source_must_be_entirely_ready_or_entirely_dormant() {
        let entries: [Node; 4] = std::array::from_fn(|i| {
            serde_json::from_value(json!({"$id":i+1, "trigger":"trash"})).unwrap()
        });
        let [a, b, c, d] = entries.each_ref();
        let pending = [(a, 31), (b, 9), (c, 31), (d, 14)];
        assert_eq!(ready_subset(&pending, &[c, b, a]), Ok(()));
        assert_eq!(ready_subset(&pending, &[d, b]), Ok(()));
        for split in [[a, b], [b, c]] {
            assert_eq!(ready_subset(&pending, &split), Err("order-ambiguous"));
        }
    }

    fn archived(game: &ManualMatch, pieces: &Value, pending: &[Value], ready: Value) -> Check<()> {
        archived_order(game, pieces, pending, ready, false)
    }

    fn archived_order(
        game: &ManualMatch,
        pieces: &Value,
        pending: &[Value],
        ready: Value,
        held: bool,
    ) -> Check<()> {
        let image: Node = serde_json::from_value(json!({
            "schema":2,"root":{},"pieces":pieces,
            "resolution":{"choice":{"choose":"trigger-order"},
                "selection":{"reactions":{"list":pending},"ready":ready}}
        }))
        .unwrap();
        verify(
            game,
            &Resolution::load(&image).unwrap(),
            &Pieces::load(&image).unwrap(),
            held,
        )
    }

    #[test]
    fn turn_start_keeps_dormant_sources_out_of_the_smart_order_only() {
        for charlotte in [false, true] {
            let mut game = starter("turn order subset");
            game.set_priority([false; 2], false, false);
            let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
            g.phase = Phase::Start;
            g.side = Corp;
            g.active = Corp;
            g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
            g.corp.identity.power = if charlotte { 2 } else { 0 };
            let mut assets = vec!["cohort_guidance_program", "bladderwort"];
            if charlotte {
                assets.push("charlotte_cacador");
            }
            for name in assets {
                let mut asset = g.corp.hand.pop().unwrap();
                asset.id = id(name).unwrap();
                asset.rezzed = true;
                let mut site = Server::new(format!("remote{}", g.servers.len()));
                site.root.push(asset);
                g.servers.push(site);
            }
            g.set_recovery_stop(Some(RecoveryStop::Order(Corp)));
            g.apply(Action::Continue).unwrap();
            *menu = g.apply_and_offer(Action::Continue).unwrap();
            let mut list = vec![];
            let mut pieces = json!({});
            let mut ready = vec![];
            let mut dormant = None;
            for uid in g.trigger_order() {
                let p = g.piece(uid).unwrap();
                let handle = g.handle(p);
                let identity = uid == g.corp.identity.uid;
                pieces[&handle] = json!({
                    "owner":"corp", "zone":if identity { "identity" } else { "root" },
                    "id":p.id.name(), "installed":0, "faceup":identity,"rezzed":!identity,
                    "marks":{},"counters":{}
                });
                let occurrence = list.len() + 1;
                list.push(json!({"$id":occurrence, "card":{"$piece":handle}}));
                let reference = json!({"$ref":occurrence});
                if !charlotte && identity || p.id.name() == "charlotte_cacador" {
                    dormant = Some(reference);
                } else {
                    ready.push(reference);
                }
            }
            assert_eq!(list.len(), if charlotte { 4 } else { 3 });
            assert_eq!(game.menu.len(), list.len());
            assert_eq!(archived(&game, &pieces, &list, json!(ready)), Ok(()));
            let mut full = ready.clone();
            full.push(dormant.clone().unwrap());
            assert_eq!(
                archived(&game, &pieces, &list, json!(full)),
                Err("order-count")
            );
            assert_eq!(
                archived_order(&game, &pieces, &list, json!(full), true),
                Ok(())
            );
            let mut manual = game.clone();
            manual.set_priority([true; 2], false, false);
            assert_eq!(archived(&manual, &pieces, &list, json!(full)), Ok(()));
            assert_eq!(
                archived(&manual, &pieces, &list, json!(ready)),
                Err("order-count")
            );
            ready[0] = dormant.unwrap();
            assert_eq!(
                archived(&game, &pieces, &list, json!(ready)),
                Err("order-source")
            );
        }
    }

    #[test]
    fn smart_order_checks_the_full_queue_and_the_exact_ready_occurrences() {
        let mut game = starter("smart order subset");
        game.set_priority([false; 2], false, false);
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.phase = Phase::Action;
        g.active = Runner;
        g.side = Runner;
        g.runner.clicks = 4;
        let mut pieces = json!({});
        let mut list = Vec::new();
        for print in ["pennyshaver", "mu_safecracker", "hemorrhage"] {
            let mut card = g.runner.hand.pop().unwrap();
            card.id = id(print).unwrap();
            card.faceup = true;
            let handle = g.handle(&card);
            pieces[&handle] = json!({
                "owner":"runner","zone":"rig","id":print,"installed":0,
                "faceup":true,"rezzed":false,"marks":{},"counters":{}
            });
            list.push(json!({"$id": list.len()+1,"card":{"$piece":handle}}));
            g.rig.push(card);
        }
        g.set_recovery_stop(Some(RecoveryStop::Order(Runner)));
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if menu.iter().any(|a| g.ordered_source(a).is_some()) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.legal_actions().len(), 3);
        assert_eq!(game.menu.len(), 2);
        let check = |pending: &[Value], ready: Value| archived(&game, &pieces, pending, ready);
        let ready = json!([{"$ref":3},{"$ref":1}]);
        assert_eq!(check(&list, ready.clone()), Ok(()));
        // An unusable reaction must remain pending even though it cannot be ordered now.
        assert_eq!(
            check(&[list[0].clone(), list[2].clone()], ready),
            Err("order-count")
        );
        assert_eq!(
            check(&list, json!([{"$ref":2},{"$ref":1}])),
            Err("order-source")
        );
        assert_eq!(
            check(&list, json!([{"$ref":1},{"$ref":1}])),
            Err("order-duplicate")
        );
        let other = json!({"card":list[0]["card"]});
        assert_eq!(check(&list, json!([{"$ref":3},other])), Err("order-subset"));
    }
}

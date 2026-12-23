//! Pinned, installed and shuffled cards must account for the original
//! thirty physical copies at every opening, including after a mulligan.
use super::*;

fn supply(b: &Board) -> Vec<PrintId> {
    let mut cards = b
        .game
        .runner
        .deck
        .iter()
        .chain(&b.game.runner.hand)
        .chain(&b.game.rig)
        .filter(|p| p.id.card().set != "heist")
        .map(|p| p.id)
        .collect::<Vec<_>>();
    cards.sort_unstable();
    cards
}

fn rig(b: &Board) -> Vec<PrintId> {
    b.game
        .rig
        .iter()
        .filter(|p| p.id.card().set != "heist")
        .map(|p| p.id)
        .collect()
}

fn hand(b: &Board) -> Vec<PrintId> {
    b.game.runner.hand.iter().map(|p| p.id).collect()
}

#[test]
fn a_paid_spare_and_an_installed_breaker_keep_distinct_copies_even_after_a_refit() {
    for runner in Pilot::ALL {
        let mut h = first(15, "swift", 2);
        h.loadout.runner = runner;
        let [wall, gate, killer] = kit(runner).breakers;
        let mut list = presets(&h)[3];
        list[0] = gate;
        assert!(legal(&h, &list));
        let mut two = next(h, Outcome::Off, None);
        assert!(legal(&two, &list));
        for other in [wall, gate] {
            let mut invalid = list;
            invalid[1] = other;
            assert!(!legal(&two, &invalid));
        }
        let mut wrong = list;
        wrong[0] = id(if runner.faction() == 1 {
            "makler"
        } else {
            "buzzsaw"
        })
        .unwrap();
        assert!(!legal(&two, &wrong));
        assert_eq!(approved(&two, list).runner.cards[&gate], 3);
        two.loadout.sideboard = Some(list);
        let mut finale = hq(next(two, Outcome::Off, None));
        let tool = id("cacophony").unwrap();
        finale.loadout.gear = Some([wall, tool]);
        assert_eq!(finale.loadout.sideboard, Some(list));
        let d = approved(&finale, list);
        assert_eq!(d.runner.cards[&gate], 1);
        assert!(!d.runner.cards.contains_key(&killer));
        let b = board("outpost-finale/hq", finale.clone(), d);
        assert!(hand(&b).contains(&gate));
        assert!(!rig(&b).contains(&gate));
        assert!(rig(&b).contains(&wall));
        let mut changed = list;
        changed[0] = killer;
        assert_eq!(approved(&finale, changed).setup.runner.hand[1], killer);
        finale.loadout.gear = Some([gate, tool]);
        let d = deal(&finale, "changed-gear");
        assert_eq!(d.runner.cards[&gate], 2);
        assert!(d.setup.runner.hand.contains(&gate));
        let overlap = board("changed-gear", finale, d);
        let in_hand = overlap
            .game
            .runner
            .hand
            .iter()
            .find(|p| p.id == gate)
            .unwrap();
        let installed = overlap.game.rig.iter().find(|p| p.id == gate).unwrap();
        assert_ne!(installed.uid, in_hand.uid);
    }
}

#[test]
fn a_contract_and_loot_still_guarantee_exactly_two_cards() {
    let mut a = at(4, "swift", 2, Job::Warehouse, Some(Contact::Courier));
    assert_eq!(a.route.job, Job::Warehouse);
    assert_eq!(a.route.stage, 2);
    let previous = a
        .route
        .sites
        .iter_mut()
        .find(|s| s.result.is_some())
        .unwrap();
    previous.result = Some(Outcome::Off);
    a.loadout.loot.push(previous.loot);
    let gate = kit(a.loadout.runner).breakers[1];
    let mut six = presets(&a)[0];
    six[0] = gate;
    let d = approved(&a, six);
    assert_eq!(d.setup.runner.hand, [a.loadout.signature, gate]);
}

#[test]
fn changing_the_lead_does_not_modify_the_signature_kit_or_balances() {
    let one = first(3, STARTER, 3);
    let mut invalid = one.clone();
    invalid.loadout.lead = Some(one.route.current().unwrap().loot);
    assert!(invalid.briefing().deal("unearned").is_err());
    let two = next(one.clone(), Outcome::Off, None);
    let three = next(two, Outcome::Off, None);
    let mut end = next(three, Outcome::Off, None);
    let saved = deal(&end, "switching").runner.cards;
    let basis = presets(&end)[0];
    for lead in std::iter::once(one.loadout.signature).chain(end.loadout.loot.clone()) {
        end.loadout.lead = Some(lead);
        assert_eq!(end.loadout.signature, one.loadout.signature);
        assert_eq!(presets(&end)[0], basis);
        let d = deal(&end, "switching");
        assert_eq!(d.runner.cards, saved);
        assert_eq!(d.setup.runner.hand, [lead, basis[0]]);
    }
    end.loadout.lead = Some(id("hedge_fund").unwrap());
    assert!(end.briefing().deal("unearned").is_err());
}

#[test]
fn all_four_mulligans_preserve_the_two_physical_anchors_and_change_only_the_three_shuffled_cards() {
    for runner in [Pilot::Criminal, Pilot::Anarch, Pilot::Shaper] {
        let mut one = first(1, STARTER, 1);
        one.loadout.runner = runner;
        let mut six = presets(&one)[0];
        six[0] = kit(runner).breakers[0];
        one.loadout.sideboard = Some(six);
        let mut two = next(one.clone(), Outcome::Off, Some(Job::Lab));
        two.loadout.lead = Some(two.loadout.loot[0]);
        let three = next(two.clone(), Outcome::Off, None);
        assert_eq!(three.loadout.lead, two.loadout.lead);
        let mut end = next(three.clone(), Outcome::Off, None);
        end.loadout.lead = end.loadout.loot.last().copied();
        for h in [one, two, three, end] {
            let mut seen = BTreeSet::new();
            for i in 0..8 {
                let seed = format!("grip/{i}");
                let finale = h.route.job == Job::Hq;
                let make = || {
                    let game_seed = format!("{seed}/{}", json!(h.route.job).as_str().unwrap());
                    let mut b = board(&game_seed, h.clone(), deal(&h, &seed));
                    if finale {
                        assert_eq!(b.game.side, Corp);
                        b.kind("keep");
                    }
                    b
                };
                let mut b = make();
                assert_eq!(b.game.side, Runner);
                assert_eq!(b.game.serial, if finale { 0 } else { 1 });
                let v = frame(&b, Runner);
                assert_eq!(v["phase"], "mulligan");
                let before = hand(&b);
                assert_eq!(before.len(), 5);
                assert_eq!(
                    before[..2],
                    [h.loadout.lead.unwrap_or(h.loadout.signature), six[0]]
                );
                seen.insert(before[2..].to_vec());
                let inventory = supply(&b);
                assert_eq!(inventory.len(), 30);
                let anchors: Vec<_> = b.game.runner.hand.iter().take(2).map(|p| p.uid).collect();
                let handles = |v: &Value| {
                    v["rig"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| p["uid"].clone())
                        .collect::<Vec<_>>()
                };
                b.kind("mulligan");
                let after = frame(&b, Runner);
                assert_eq!(
                    b.game
                        .runner
                        .hand
                        .iter()
                        .take(2)
                        .map(|p| p.uid)
                        .collect::<Vec<_>>(),
                    anchors
                );
                assert_eq!(
                    after["runner"]["hand"].as_array().unwrap()[..2],
                    v["runner"]["hand"].as_array().unwrap()[..2]
                );
                assert_eq!(hand(&b).len(), 5);
                assert_eq!(after["runner"]["credits"], v["runner"]["credits"]);
                assert_eq!(after["turn"], 1);
                assert_eq!(after["active"], if finale { "corp" } else { "runner" });
                assert_eq!(b.game.serial, if finale { 1 } else { 2 });
                if !finale {
                    assert_eq!(after["runner"]["clicks"], 4)
                }
                assert!(
                    !after["actions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|a| a["kind"] == "mulligan")
                );
                assert_eq!(handles(&v), handles(&after));
                assert_eq!(inventory, supply(&b));
                let mut kept = make().reopen();
                kept.kind("keep");
                assert_eq!(kept.game.serial, b.game.serial);
                assert_eq!(kept.game.turn, b.game.turn);
                assert_eq!(hand(&kept), before);
            }
            assert!(seen.len() > 1);
        }
    }
}

#[test]
fn jeitinho_adds_deep_dive_but_a_bypass_pin_survives_the_finale() {
    let h = first(2, "jeitinho", 3);
    let end = hq(h.clone());
    let pinned = presets(&h)[0];
    assert_eq!(pinned[0].name(), "s_dobrado");
    assert_eq!(presets(&end)[0][0].name(), "deep_dive");
    let has = |h: &Attempt, name: &str| {
        h.loadout
            .choices(&h.route)
            .unwrap()
            .cards
            .contains(&id(name).unwrap())
    };
    let mut other = first(2, "swift", 3);
    assert!(!has(&other, "deep_dive"));
    other.loadout.loot.push(h.loadout.signature);
    assert!(has(&other, "deep_dive"));
    assert!(has(&h, "deep_dive"));
    assert!(!has(&h, "dreamnet"));
    let d = approved(&end, pinned);
    assert!(d.setup.runner.hand.contains(&id("s_dobrado").unwrap()));
    assert_eq!(d.runner.cards[&id("deep_dive").unwrap()], 2);
}

#[test]
fn matching_gear_pairs_place_only_the_two_free_cards_and_keep_the_paid_program_pool() {
    let base = hq(first(2, STARTER, 2));
    let options = base.loadout.equipment(&base.route);
    let mut checked = 0;
    for (i, &a) in options.iter().enumerate() {
        for &b in options.iter().skip(i + 1) {
            let gear = [a, b];
            if base.loadout.gear_for(&base.route, gear).is_err() {
                continue;
            }
            let signature = if i % 2 == 1 { "swift" } else { "jeitinho" };
            let mut h = hq(first(2, signature, 2));
            h.loadout.gear = Some(gear);
            h.loadout.loot = prints(["chisel", "conduit"]).to_vec();
            let d = deal(&h, "tools");
            let expected = d.setup.runner.hand;
            let g = board("tools", h, d);
            assert_eq!(rig(&g), gear);
            assert_eq!(hand(&g)[..2], expected);
            let spare: Vec<_> = g
                .game
                .runner
                .hand
                .iter()
                .chain(&g.game.runner.deck)
                .map(|p| p.id)
                .collect();
            assert_eq!(spare.len(), 28);
            for p in prints(["carmen", "makler", "sang_kancil", "mutual_favor"]) {
                assert!(!spare.contains(&p))
            }
            for (name, n) in [
                ("boomerang", 3),
                ("mayfly", 2),
                (signature, if signature == "jeitinho" { 3 } else { 2 }),
            ] {
                assert_eq!(spare.iter().filter(|p| p.name() == name).count(), n)
            }
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn changing_the_pickup_keeps_the_signature_and_refits_both_support_cards() {
    let mut h = hq(first(2, STARTER, 2));
    h.loadout.loot = prints(["chisel", "conduit"]).to_vec();
    let mut focus = h.loadout.clone();
    focus.signature = id("chisel").unwrap();
    let sideboard = focus.preset(Job::Hq).unwrap();
    h.loadout.lead = Some(focus.signature);
    let d = approved(&h, sideboard);
    for p in presets(&h)[0][..4].iter() {
        assert!(!d.runner.cards.contains_key(p))
    }
    for p in [
        h.loadout.signature,
        focus.signature,
        id("conduit").unwrap(),
        sideboard[0],
        sideboard[2],
    ] {
        assert_eq!(d.runner.cards[&p], 2)
    }
    let b = board("refit", h, d);
    assert_eq!(hand(&b)[..2], [focus.signature, sideboard[0]]);
}

#[test]
fn jeitinho_takes_the_third_agenda_slot_from_daily_casts_and_keeps_the_signature_support() {
    for signature in SIGNATURES {
        let mut h = first(2, signature, 1);
        h.loadout.loot = if signature == "jeitinho" {
            prints(["wake_implant_v2a_jrj", "chisel"]).to_vec()
        } else {
            prints(["jeitinho"]).to_vec()
        };
        let six = presets(&h)[0];
        let cards = approved(&h, six).runner.cards;
        assert_eq!(cards[&id("jeitinho").unwrap()], 3);
        assert_eq!(cards[&id("daily_casts").unwrap()], 1);
        for p in &six[..4] {
            assert_eq!(cards[p], 2)
        }
        for p in &h.loadout.loot {
            assert_eq!(cards[p], if p.name() == "jeitinho" { 3 } else { 2 });
        }
        assert!(!cards.contains_key(&id("side_hustle").unwrap()));
        assert_eq!(
            cards.get(&id("verbal_plasticity").unwrap()).copied(),
            (h.loadout.loot.len() == 1).then_some(2)
        );
    }
    let mut h = first(2, STARTER, 1);
    h.loadout.loot = vec![id("bravado").unwrap()];
    assert!(h.briefing().deal("invalid-loot").is_err());
}

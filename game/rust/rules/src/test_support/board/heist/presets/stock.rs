//! The first banked attempt only moves the pin. Later attempts permit a
//! full edit subject to the stock and copy limits of the saved collection.
use super::*;
use trace7_heist::System;

fn pool(h: &Attempt) -> Vec<PrintId> {
    h.loadout.choices(&h.route).unwrap().cards
}

fn opener(h: &Attempt, p: PrintId) -> Six {
    let mut six = presets(h)[0];
    if let Some(i) = six.iter().position(|&c| c == p) {
        six[..=i].rotate_right(1)
    } else {
        six[0] = p
    }
    six
}

fn gained(before: &Attempt, after: &Attempt) -> Vec<PrintId> {
    let known = pool(before);
    pool(after)
        .into_iter()
        .filter(|p| !known.contains(p))
        .collect()
}

#[test]
fn the_first_career_route_allows_a_pin_and_releases_the_editor_even_after_a_loss() {
    let mut one = first(1, STARTER, 1);
    one.loadout.kit_count = Some(1);
    let breakers = kit(Pilot::Criminal).breakers;
    assert_eq!(
        pool(&one),
        prints(["tailgate", "tread_lightly", "vrcation"])
    );
    assert!(!legal(&one, &opener(&one, breakers[0])));
    let edited = prints([
        "tailgate",
        "tailgate",
        "tailgate",
        "tread_lightly",
        "vrcation",
        "vrcation",
    ]);
    assert!(!legal(&one, &edited));
    let two = next(one.clone(), Outcome::Off, None);
    let three = next(two.clone(), Outcome::Off, None);
    let end = next(three.clone(), Outcome::Off, None);
    assert_eq!(two.loadout.loot[0].name(), "swift");
    assert_eq!(
        gained(&one, &two),
        [prints(["bravado", "concerto"]).as_slice(), &breakers].concat()
    );
    assert_eq!(
        gained(&one, &next(one.clone(), Outcome::Lost, None)),
        breakers
    );
    assert!(gained(&two, &next(two.clone(), Outcome::Lost, None)).is_empty());
    for (prev, after) in [(&two, &three), (&three, &end)] {
        let mut focus = after.loadout.clone();
        focus.signature = *after.loadout.loot.last().unwrap();
        let cards = focus.preset(Job::Hq).unwrap();
        let expected: Vec<_> = [cards[0], cards[2]]
            .into_iter()
            .filter(|p| !pool(prev).contains(p))
            .collect();
        assert_eq!(gained(prev, after), expected);
    }
    for (h, n) in [
        (&one, 3),
        (&two, 8),
        (&three, 10),
        (&end, 10 + gained(&three, &end).len()),
    ] {
        assert_eq!(pool(h).len(), n);
        for p in pool(h) {
            let d = approved(h, opener(h, p));
            assert_eq!(d.setup.runner.hand, [one.loadout.signature, p]);
            assert!(d.runner.cards.values().all(|&n| n <= 3));
        }
    }
    let mut moved = two.clone();
    let bravado = id("bravado").unwrap();
    moved.loadout.sideboard = Some(opener(&two, bravado));
    assert_eq!(opener(&moved, breakers[0]), opener(&two, breakers[0]));
    let mut illegal = presets(&two)[0];
    illegal[0] = bravado;
    illegal[1] = breakers[0];
    assert!(!legal(&two, &illegal));
    assert!(!pool(&two).contains(&id("gourmand").unwrap()));
    assert_eq!(end.loadout.equipment(&end.route).len(), 4);
    let mut after_loss = first(2, STARTER, 1);
    after_loss.loadout.kit_count = Some(1);
    assert!(legal(&after_loss, &edited));
    assert!(!pool(&after_loss).contains(&id("gourmand").unwrap()));
}

#[test]
fn raid_rewards_unlock_only_one_new_support_and_alternate_breakers_once() {
    let mut one = first(8, STARTER, 1);
    one.loadout.kit_count = Some(8);
    one.route.sites[0].loot = id("tsakhia_bankhar_gantulga").unwrap();
    let two = next(one.clone(), Outcome::Off, None);
    assert!(pool(&one).contains(&id("airbladex_jsrf_ed").unwrap()));
    assert_eq!(
        gained(&one, &two),
        prints(["no_free_lunch", "curupira", "cats_cradle"])
    );
}

#[test]
fn banked_kit_thresholds_control_loadout_and_equipment_but_loans_never_open_locked_tactics() {
    for runner in Pilot::ALL {
        let mut previous: Vec<PrintId> = vec![];
        for n in 1..=10 {
            let mut opening = first(n + 4, STARTER, 1);
            opening.loadout.runner = runner;
            opening.loadout.kit_count = Some(n as u8);
            let h = hq(opening.clone());
            let choices = pool(&h);
            assert!(previous.iter().all(|p| choices.contains(p)));
            for (name, threshold) in [
                ("overclock", 2),
                ("airbladex_jsrf_ed", 6),
                ("azimat", 4),
                ("creative_commission", 2),
            ] {
                assert_eq!(choices.contains(&id(name).unwrap()), n >= threshold)
            }
            previous = choices;
            let gear = h.loadout.equipment(&h.route);
            for (name, threshold) in [("cacophony", 4), ("k2cp_turbine", 6)] {
                assert_eq!(gear.contains(&id(name).unwrap()), n >= threshold)
            }
            let has_alternate = |h: &Attempt| {
                h.loadout.equipment(&h.route).iter().any(|p| {
                    p.card().has_subtype("icebreaker") && !kit(runner).breakers.contains(p)
                })
            };
            assert_eq!(has_alternate(&h), n >= 8);
            assert!(!has_alternate(&opening));
            assert_eq!(
                presets(&h).iter().filter(|list| legal(&h, list)).count(),
                [1, 2, 2, 3, 3, 4, 4, 4, 4, 5][n as usize - 1]
            );
            if n == 2 {
                opening.loadout.lender = Some(Contact::Fence);
                assert!(!legal(&opening, &loan(&opening, Contact::Fence)));
                let pin = id("eye_for_an_eye").unwrap();
                let fallback = opener(&opening, pin);
                assert_eq!(fallback[0], pin);
                assert!(!fallback.contains(&id("lie_low").unwrap()));
                approved(&opening, fallback);
            }
        }
    }
}

#[test]
fn keeping_a_contact_after_a_loss_grants_one_stock_card_instead_of_the_loan() {
    let mut one = first(3, STARTER, 1);
    let job = one
        .route
        .sites
        .iter()
        .find(|s| s.loot.name() == "jeitinho")
        .unwrap()
        .job;
    one = at(3, STARTER, 1, job, None);
    let end = hq(next(one.clone(), Outcome::Off, None));
    assert_eq!(end.loadout.loot, [id("jeitinho").unwrap()]);
    let mut after = first(4, STARTER, 1);
    after.loadout.kit_count = Some(2);
    after.loadout.suppliers = vec![Contact::Courier];
    let [stock, loan] = prints(["always_have_a_backup_plan", "virtuoso"]);
    assert!(!pool(&one).contains(&stock));
    assert!(pool(&after).contains(&stock));
    assert!(!pool(&after).contains(&loan));
    let list = opener(&after, stock);
    assert!(legal(&after, &list));
    assert!(!legal(&one, &list));
    let mut duplicate = list;
    duplicate[1] = stock;
    assert!(!legal(&after, &duplicate));
    after.loadout.sideboard = Some(list);
    let finale = hq(after);
    assert_eq!(finale.loadout.suppliers, [Contact::Courier]);
    let d = approved(&finale, list);
    assert_eq!(d.setup.runner.hand, [id(STARTER).unwrap(), stock]);
}

#[test]
fn the_third_pickup_keeps_six_sideboard_slots_and_adds_three_jeitinho() {
    for runner in Pilot::ALL {
        let mut h = first(2, STARTER, 1);
        h.loadout.runner = runner;
        let second = next(h, Outcome::Off, None);
        let mut third = next(second, Outcome::Off, Some(Job::Exchange));
        third
            .route
            .sites
            .iter_mut()
            .find(|s| s.job == third.route.job)
            .unwrap()
            .loot = id("jeitinho").unwrap();
        let base = next(third.clone(), Outcome::Lost, None);
        let all = next(third, Outcome::Off, None);
        let six = presets(&base)[0];
        let two = approved(&base, six).runner.cards;
        let three = approved(&all, six).runner.cards;
        assert_eq!(three[&id("jeitinho").unwrap()], 3);
        for p in prints(["sure_gamble", "clean_getaway", "daily_casts"]) {
            assert_eq!(three[&p], two[&p] - 1);
        }
        for p in std::iter::once(&base.loadout.signature)
            .chain(&base.loadout.loot)
            .chain(&six)
        {
            assert_eq!(three[p], two[p]);
        }
    }
}

#[test]
fn alternate_breakers_use_their_own_class_and_the_probe_follows_the_patched_copy() {
    for runner in Pilot::ALL {
        let mut one = first(6, STARTER, 2);
        one.loadout.runner = runner;
        let two = next(one.clone(), Outcome::Lost, None);
        let slots = kit(runner).breakers;
        let mut tested = 0;
        for base in slots {
            let alt = match base.name() {
                "marjanah" | "makler" => "curupira",
                "shibboleth" | "sang_kancil" => "cats_cradle",
                "odore" | "boi_tata" => "num",
                "gauss" => "pressure_spike",
                "echelon" => "orca",
                "orca" => "echelon",
                _ => continue,
            };
            let alt = id(alt).unwrap();
            let other = slots.into_iter().find(|&p| p != base).unwrap();
            assert!(!pool(&one).contains(&alt));
            let list = opener(&two, alt);
            assert!(!legal(&one, &list));
            assert_eq!(list[0], alt);
            assert!(legal(&two, &list));
            let mut overlap = list;
            overlap[1] = base;
            assert!(!legal(&two, &overlap));
            let mut patched = two.clone();
            patched.loadout.sideboard = Some(list);
            let site = patched
                .route
                .sites
                .iter_mut()
                .find(|s| s.result.is_some())
                .unwrap();
            site.system = System::Probe;
            site.result = Some(Outcome::Stolen);
            assert_eq!(patched.probe_host(), Some(alt));
            let d = approved(&patched, list);
            assert_eq!(d.setup.runner.hand, [one.loadout.signature, alt]);
            assert!(!d.setup.rig.contains(&alt));
            assert_eq!(d.runner.cards[&base], 2);
            assert_eq!(d.runner.cards[&alt], 1);
            let mut end = hq(patched);
            end.loadout.sideboard = None;
            let gear = [alt, id("dreamnet").unwrap()];
            end.loadout.gear = Some(gear);
            for (pick, valid) in [
                (gear, true),
                ([alt, other], true),
                ([base, alt], false),
                ([alt, alt], false),
            ] {
                assert_eq!(end.loadout.gear_for(&end.route, pick).is_ok(), valid);
            }
            assert_eq!(end.probe_host(), Some(alt));
            let d = approved(&end, presets(&end)[0]);
            assert!(!d.runner.cards.contains_key(&base));
            assert_eq!(d.runner.cards[&alt], 1);
            let b = board("breaker-free", end, d);
            assert!(b.game.rig.iter().any(|p| p.id == alt));
            let seen = b.game.observe(Corp, &[]).unwrap();
            let visible = trace7_heist::loadout::PublicGear::observe(
                seen.runner.identity.unwrap(),
                seen.rig.iter().filter_map(|p| p.id),
            )
            .unwrap();
            assert_eq!(visible.cards(), gear);
            assert!(
                visible
                    .candidate_lists()
                    .any(|list| list.get(&alt) == Some(&1))
            );
            tested += 1;
        }
        assert!(tested > 0);
    }
}

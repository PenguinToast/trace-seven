//! Exercise the sideboards supplied by the client through native loadout
//! validation, then deal the approved cards. No browser helper runs here.
use super::*;
use crate::PrintId;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};
use trace7_heist::SIGNATURES;

mod opening;
mod stock;

type Six = [PrintId; 6];

#[derive(Deserialize)]
struct Kit {
    identity: PrintId,
    engine: PrintId,
    breakers: [PrintId; 3],
    personal: Vec<PrintId>,
}
fn kit(runner: Pilot) -> &'static Kit {
    static ROSTER: LazyLock<BTreeMap<String, Kit>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../../../../heist/runners.json")).unwrap()
    });
    &ROSTER[json!(runner).as_str().unwrap()]
}
fn prints<const N: usize>(ids: [&str; N]) -> [PrintId; N] {
    ids.map(|s| id(s).unwrap())
}

fn presets(h: &Attempt) -> [Six; 5] {
    h.loadout.presets(h.route.job).unwrap()
}

fn legal(h: &Attempt, six: &Six) -> bool {
    h.loadout.choices(&h.route).unwrap().legal(six)
}

fn approved(h: &Attempt, six: Six) -> Deal {
    assert!(
        legal(h, &six),
        "{:?} {} {:?}: {six:?}",
        h.loadout.runner,
        h.loadout.signature,
        h.route.job
    );
    let mut job = h.clone();
    job.loadout.sideboard = Some(six);
    let d = deal(&job, "presets");
    assert_eq!(d.runner.identity, kit(job.loadout.runner).identity);
    assert_eq!(d.runner.cards.values().sum::<u8>(), 30);
    let mut remaining = d.runner.cards.clone();
    for (&p, &n) in &remaining {
        assert!(trace7_cards::definition(p).is_some(), "missing {p}");
        assert!((1..=p.card().copies).contains(&n), "{p} has {n} copies");
    }
    for p in d.setup.rig.iter().chain(&d.setup.runner.hand) {
        let count = remaining.get_mut(p).unwrap();
        *count = count.checked_sub(1).expect("placed a copy the deck lacks");
    }
    assert_eq!(d.setup.runner.hand.last(), Some(&six[0]));
    assert!(d.setup.runner.hand.len() <= 5);
    d
}

#[test]
fn every_faction_refits_its_signature_mastery_and_all_five_presets_after_each_reward() {
    let mastery = [
        [
            "pan_weave",
            "masterwork_v37",
            "prognostic_q_loop",
            "malandragem",
        ],
        ["carnivore", "the_twinning", "stargate", "bling"],
        ["endurance", "world_tree", "sipa", "muse"],
    ];
    for runner in Pilot::ALL {
        let k = kit(runner);
        for signature in SIGNATURES.into_iter().chain(mastery[runner.faction()]) {
            let mut trials = vec![first(2, signature, 3)];
            if matches!(runner, Pilot::Criminal | Pilot::Anarch | Pilot::Shaper)
                && SIGNATURES.contains(&signature)
            {
                trials.push(at(2, signature, 3, Job::Warehouse, None));
            }
            for mut h in trials {
                h.loadout.runner = runner;
                let faction = ["criminal", "anarch", "shaper"][runner.faction()];
                for p in std::iter::once(&k.identity)
                    .chain(&k.breakers)
                    .chain(&k.personal)
                {
                    assert_eq!(p.card().faction, faction)
                }
                loop {
                    if h.route.job == Job::Hq {
                        h.loadout.gear = Some([k.breakers[1], id("dreamnet").unwrap()])
                    }
                    for six in presets(&h) {
                        approved(&h, six);
                    }
                    if h.route.job == Job::Hq {
                        break;
                    }
                    let reward = h.route.current().unwrap().loot;
                    h = next(h, Outcome::Off, None);
                    let choices = h.loadout.choices(&h.route).unwrap();
                    let mut kit = h.loadout.clone();
                    kit.signature = reward;
                    let support = kit.preset(Job::Hq).unwrap();
                    for p in [support[0], support[2]] {
                        assert!(choices.cards.contains(&p))
                    }
                }
            }
        }
    }
    let h = first(1, STARTER, 1);
    assert!(!legal(&h, &prints(["tailgate"; 6])));
    assert!(legal(&h, &presets(&h)[0]));
}

#[test]
fn shared_kit_support_depends_on_faction_and_a_personal_engine_gets_only_one_extra_copy() {
    for signature in SIGNATURES {
        let mut h = first(2, signature, 1);
        let mut common = BTreeSet::new();
        let mut variants = BTreeSet::new();
        for runner in [Pilot::Criminal, Pilot::Anarch, Pilot::Shaper] {
            h.loadout.runner = runner;
            let support = h.loadout.preset(Job::Hq).unwrap();
            common.insert(support[0]);
            variants.insert(support[2]);
        }
        assert_eq!((common.len(), variants.len()), (1, 3))
    }
    let mut personal = BTreeSet::new();
    for pilot in Pilot::ALL {
        let mut h = first(5, "swift", 1);
        h.loadout.runner = pilot;
        h.loadout.kit_count = Some(2);
        let engine = kit(pilot).engine;
        assert!(trace7_cards::definition(engine).is_some());
        personal.insert(engine);
        let mut six = presets(&h)[0];
        six[0] = engine;
        let d = approved(&h, six);
        assert_eq!(d.runner.cards[&engine], 3);
        assert_eq!(d.setup.runner.hand, [h.loadout.signature, engine]);
        six[1] = engine;
        assert!(!legal(&h, &six));
    }
    assert_eq!(personal.len(), Pilot::ALL.len());
}

#[test]
fn existing_supply_levels_retain_unlocked_cards_and_denial_loadouts() {
    // tests/heist/rules.test.ts:955. Captured poolFor, equipmentFor and
    // availablePresets at HQ with edition 22 and 2–5 kits. The stock and
    // suppliers come from supplyFor on the corresponding edition 2 bank.
    // Today's two-kit menu already omits the old Gourmand and Cacophony.
    #[derive(Deserialize)]
    struct Saved {
        cards: Vec<PrintId>,
        equipment: Vec<PrintId>,
        presets: BTreeMap<String, Six>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Upgrade {
        kit_count: u8,
        suppliers: Vec<Contact>,
        runners: BTreeMap<Pilot, Saved>,
    }
    let levels: [Upgrade; 4] =
        serde_json::from_str(include_str!("presets/edition22.json")).unwrap();
    let mut checked = 0;
    for (kits, upgrade) in (2..=5).zip(levels) {
        assert_eq!(upgrade.kit_count, 2 * kits);
        for runner in Pilot::ALL {
            let saved = &upgrade.runners[&runner];
            let mut h = hq(first(7, STARTER, 1));
            h.loadout.runner = runner;
            h.loadout.kit_count = Some(upgrade.kit_count);
            h.loadout.suppliers.clone_from(&upgrade.suppliers);
            let pool = h.loadout.choices(&h.route).unwrap();
            let gear = h.loadout.equipment(&h.route);
            for card in &saved.cards {
                assert!(pool.cards.contains(card), "{runner:?} {kits}: {card}");
            }
            for tool in &saved.equipment {
                assert!(gear.contains(tool), "{runner:?} {kits}: {tool}");
            }
            assert!(saved.presets.contains_key("denial"));
            for list in saved.presets.values() {
                assert!(list.iter().all(|p| saved.cards.contains(p)));
                approved(&h, *list);
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 156);
}

#[test]
fn guests_unlock_by_team_then_across_factions_and_two_guests_can_reach_headquarters() {
    use Pilot::*;
    let trainees = [Criminal, Shaper, Loup, Anarch, Lat, Sable, Mercury, Hoshiko];
    let plan = |n: usize| {
        let mut h = first(29, "swift", 1);
        h.loadout.runner = Sable;
        h.loadout.kit_count = Some(8 + n as u8);
        h.loadout.guests = trainees[..n].to_vec();
        h
    };
    let [guest, other] = prints(["penumbral_toolkit", "devadatta_drone"]);
    let choices = |h: &Attempt| h.loadout.choices(&h.route).unwrap().cards;
    let guests = |h: &Attempt| {
        let available = choices(h);
        let mut local = h.clone();
        local.loadout.guests.clear();
        let native = choices(&local);
        available
            .into_iter()
            .filter(|c| !native.contains(c))
            .collect::<Vec<_>>()
    };
    assert_eq!(plan(0).loadout.kit_count, Some(8));
    assert!(guests(&plan(0)).is_empty());
    assert!(guests(&plan(3)).is_empty());
    assert_eq!(guests(&plan(4)), [guest]);
    assert!(!choices(&plan(5)).contains(&other));
    let remote = plan(6);
    let mut both = presets(&remote)[0];
    both[0] = other;
    approved(&remote, both);
    both[0] = guest;
    both[1] = other;
    assert!(!legal(&plan(7), &both));
    let mut full = plan(8);
    approved(&full, both);
    let mut duplicate = both;
    duplicate[1] = guest;
    assert!(!legal(&full, &duplicate));
    let mut third = both;
    third[2] = id("running_hot").unwrap();
    assert!(!legal(&full, &third));
    let end = hq(full.clone());
    assert_eq!(
        approved(&end, both).setup.runner.hand,
        [id("swift").unwrap(), guest]
    );
    for runner in Pilot::ALL {
        full.loadout.runner = runner;
        let all = presets(&full);
        assert_eq!(all.iter().filter(|six| legal(&full, six)).count(), 5);
        for g in guests(&full) {
            assert_ne!(g, kit(runner).engine);
            let mut list = all[0];
            list[0] = g;
            let d = approved(&full, list);
            assert!(d.runner.cards.values().all(|&n| n <= 3));
        }
    }
}

// The browser proposes a recipe. These are test inputs only: in the native
// API the player submits the six physical prints, never a recipe name.
fn loan(h: &Attempt, contact: Contact) -> Six {
    let zahya = h.loadout.runner == Pilot::Criminal;
    let finale = h.route.job == Job::Hq;
    match contact {
        Contact::Technician => {
            let pichacao = h.loadout.signature == id("pichacao").unwrap()
                || h.loadout.loot.contains(&id("pichacao").unwrap());
            prints([
                "window_of_opportunity",
                "window_of_opportunity",
                "overclock",
                if pichacao {
                    "into_the_depths"
                } else {
                    "creative_commission"
                },
                if pichacao {
                    "into_the_depths"
                } else {
                    "overclock"
                },
                "vrcation",
            ])
        }
        Contact::Journalist => {
            let extra = if zahya {
                "transfer_of_wealth"
            } else {
                "azimat"
            };
            if finale {
                prints([
                    "solidarity_badge",
                    "azimat",
                    "gourmand",
                    "gourmand",
                    extra,
                    "overclock",
                ])
            } else {
                prints([
                    "overclock",
                    "solidarity_badge",
                    "azimat",
                    "gourmand",
                    extra,
                    "overclock",
                ])
            }
        }
        Contact::Courier => prints([
            "virtuoso",
            if zahya {
                "carpe_diem"
            } else {
                "creative_commission"
            },
            "overclock",
            "overclock",
            "creative_commission",
            "vrcation",
        ]),
        Contact::Dockworker => {
            if h.route.job != Job::Relay {
                return prints([
                    "pennyshaver",
                    "overclock",
                    "overclock",
                    "creative_commission",
                    "gourmand",
                    "vrcation",
                ]);
            }
            let pool = h.loadout.choices(&h.route).unwrap();
            let event = [
                "s_dobrado",
                "into_the_depths",
                "bravado",
                "tread_lightly",
                "jailbreak",
            ]
            .into_iter()
            .find(|s| pool.cards.contains(&id(s).unwrap()))
            .unwrap_or("overclock");
            prints([
                event,
                "pennyshaver",
                "overclock",
                "creative_commission",
                "gourmand",
                "vrcation",
            ])
        }
        Contact::Fence => prints([
            "eye_for_an_eye",
            "eye_for_an_eye",
            "lie_low",
            "steelskin_scarring",
            "steelskin_scarring",
            "overclock",
        ]),
    }
}

#[test]
fn each_contact_recipe_needs_its_own_lender_and_all_five_deal_exactly_thirty_cards() {
    use Contact::*;
    for (contact, card) in [
        (Technician, "window_of_opportunity"),
        (Courier, "virtuoso"),
        (Journalist, "solidarity_badge"),
        (Dockworker, "pennyshaver"),
        (Fence, "eye_for_an_eye"),
    ] {
        let lender = id(card).unwrap();
        for runner in Pilot::ALL {
            for signature in SIGNATURES {
                let mut first = at(6, signature, 1, contact.job(), Some(contact));
                first.loadout.runner = runner;
                for mut h in [first.clone(), hq(first)] {
                    let locked = h.clone();
                    assert!(
                        !locked
                            .loadout
                            .choices(&locked.route)
                            .unwrap()
                            .cards
                            .contains(&lender)
                    );
                    h.loadout.lender = Some(contact);
                    let six = loan(&h, contact);
                    assert!(six.contains(&lender));
                    let d = approved(&h, six);
                    assert!(d.runner.cards.values().all(|&n| n <= 3));
                    assert!(!legal(&locked, &six));
                    let mut spare = presets(&h)[0].to_vec();
                    for card in six {
                        if let Some(index) = spare.iter().position(|p| *p == card) {
                            spare.remove(index);
                        }
                    }
                    let mut available = spare.into_iter();
                    let released = six.map(|p| {
                        if p == lender {
                            available.next().unwrap()
                        } else {
                            p
                        }
                    });
                    assert!(legal(&locked, &released));
                }
            }
        }
    }
}

#[test]
fn a_journalist_opening_stays_pinned_until_the_player_changes_it() {
    let mut h = first(6, STARTER, 2);
    h.loadout.lender = Some(Contact::Journalist);
    let selected = loan(&h, Contact::Journalist);
    assert_eq!(selected[0].name(), "overclock");
    h.loadout.sideboard = Some(selected);
    let end = hq(h);
    assert_eq!(end.loadout.sideboard, Some(selected));
    assert_eq!(deal(&end, "journalist").setup.runner.hand[1], selected[0]);
    let refit = loan(&end, Contact::Journalist);
    assert_eq!(refit[0].name(), "solidarity_badge");
    approved(&end, refit);
}

#[test]
fn dockworker_relay_can_pin_an_available_run_event_and_the_console_at_headquarters() {
    let mut h = at(6, STARTER, 2, Job::Relay, Some(Contact::Dockworker));
    h.loadout.lender = Some(Contact::Dockworker);
    let opener = |h: &Attempt| {
        let selected = loan(h, Contact::Dockworker);
        approved(h, selected).setup.runner.hand[1].name()
    };
    assert_eq!(opener(&h), "tread_lightly");
    let mut after = h.clone();
    after.loadout.loot = vec![id("jeitinho").unwrap()];
    assert_eq!(opener(&after), "s_dobrado");
    after.loadout.loot.clear();
    after.loadout.signature = id("chisel").unwrap();
    assert_eq!(opener(&after), "overclock");
    assert_eq!(opener(&hq(h)), "pennyshaver");
}

#[test]
fn dropping_a_lender_rejects_unavailable_copies_and_keeps_other_selected_cards_legal() {
    let mut h = first(6, STARTER, 2);
    h.loadout.lender = Some(Contact::Courier);
    let six = prints([
        "overclock",
        "virtuoso",
        "tailgate",
        "tailgate",
        "virtuoso",
        "vrcation",
    ]);
    approved(&h, six);
    h.loadout.lender = Some(Contact::Fence);
    assert!(!legal(&h, &six));
    let mut changed = prints([
        "overclock",
        "tread_lightly",
        "tailgate",
        "tailgate",
        "tread_lightly",
        "vrcation",
    ]);
    approved(&h, changed);
    h.loadout.lender = None;
    changed[0] = id("tread_lightly").unwrap();
    assert_eq!(
        approved(&h, changed).setup.runner.hand[1].name(),
        "tread_lightly"
    );
}

mod contacts;

use super::*;
pub(super) const OB: &str = "ob_superheavy_logistics_extract_export_excel";

fn pay_cost(b: &mut Board, source: Uid) {
    b.game.begin_recording();
    b.game.trash_corp_cost(source).unwrap();
    settle(b);
}

pub(super) fn destination(b: &Board, server: &str) -> Option<usize> {
    b.game
        .actions()
        .iter()
        .position(|v| {
            matches!(v,Action::Install{server:Some(s),..} if s==server)
                || matches!(v,Action::CorpChoice(Choice::MoveTo(s)) if s==server)
        })
        .or_else(|| {
            b.offers()
                .iter()
                .position(|v| v["server"] == server || v["mode"] == server)
        })
}

fn find(b: &Board, a: &[Value], uid: Uid, server: &str) -> Option<usize> {
    if b.game.phase == Phase::Replace {
        return pass(a);
    }
    card(b, a, uid)
        .or_else(|| destination(b, server))
        .or_else(|| accept(b))
}

#[test]
fn removing_inner_ice_shifts_the_approach_before_the_interrupted_search() {
    for same_server in [true, false] {
        let mut b = setup(Runner);
        let ob = identity(&mut b, OB);
        let inner = live(&mut b, "afshar", "hq");
        let other = live(&mut b, "tithe", "rd");
        let outer = install(&mut b, "stavka", "hq");
        b.game.corp.credits = 20;
        start_run(&mut b, "hq");
        let handle = b.game.uid(outer);
        roots::during(&mut b, |a| a["kind"] == "rez" && a["card"] == handle);
        assert_eq!(b.game.run.as_ref().unwrap().position, 2);
        let removed = if same_server { inner } else { other };
        roots::select(&mut b, outer, removed);
        roots::question(&mut b, ob);
        let mut b = b.reopen();
        assert!(has(&b.game.corp.discard, removed));
        let expected = if same_server { 1 } else { 2 };
        let seat = b.game.observe(Corp, &b.game.actions()).unwrap();
        assert_eq!(seat.run.unwrap().position, expected);
        assert_eq!(b.game.server("hq").unwrap().ice[expected - 1].uid, outer);
        explicit(&mut b, Action::Answer(false));
        let run = b.game.run.as_ref().unwrap();
        assert_eq!(run.ice, Some(outer));
        assert_eq!(run.position, expected);
    }
}

#[test]
fn obs_install_survives_a_declined_or_unpayable_hacktivist_rez_during_a_run() {
    for payment in [None, Some(false), Some(true)] {
        let mut b = setup(Runner);
        let ob = identity(&mut b, OB);
        let old = live(&mut b, "regolith_mining_license", "new");
        let remote = site(&b, old);
        install(&mut b, "ice_wall", &remote);
        let ice = install(&mut b, "stavka", "hq");
        let target = top(&mut b, "the_powers_that_be");
        b.game.corp.hand.truncate(usize::from(payment.is_some()));
        play(&mut b, "hacktivist_meeting");
        start_run(&mut b, "hq");
        let handle = b.game.uid(ice);
        roots::during(&mut b, |a| a["kind"] == "rez" && a["card"] == handle);
        roots::select(&mut b, ice, old);
        roots::answer(&mut b, ob, true);
        exact(&mut b, Action::Select(target));
        let credits = b.game.corp.credits;
        explicit(
            &mut b,
            Action::Install {
                uid: target,
                server: Some(remote),
                cost: 0,
            },
        );

        if let Some(accept) = payment {
            assert_eq!(b.game.side, Corp);
            assert_eq!(b.game.corp.hand.len(), 1);
            assert!(!piece(&b, target).rezzed);
            explicit(&mut b, Action::Answer(accept));
        }
        let paid = payment == Some(true);
        let b = b.reopen();
        assert_eq!(b.game.run.as_ref().unwrap().ice, Some(ice));
        assert_eq!(b.game.corp.credits, credits);
        assert_eq!(b.game.corp.hand.len(), usize::from(payment == Some(false)));
        let runner = frame(&b, Runner);
        let card = runner["servers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["root"].as_array().unwrap())
            .find(|p| p["uid"] == b.game.uid(target))
            .unwrap();
        let print = piece(&b, target).id.name();
        assert_eq!(piece(&b, target).rezzed, paid);
        assert_eq!(card["id"].as_str(), paid.then_some(print));
        assert_eq!(card["seenId"].as_str(), (!paid).then_some(print));
    }
}

#[test]
fn a_click_trash_cost_opens_ob_before_the_gain_draw_and_install() {
    let mut b = setup(Corp);
    let ob = identity(&mut b, OB);
    let source = live(&mut b, "humanoid_resources", "new");
    b.game.corp.hand.clear();
    let drawn = top(&mut b, "ice_wall");
    roots::finish(&mut b);
    let cash = b.game.corp.credits;
    let deck = ids(&b.game.corp.deck);
    roots::activate(&mut b, source);
    assert_eq!(b.game.corp.clicks, 0);
    assert!(has(&b.game.corp.discard, source));
    roots::question(&mut b, ob);
    assert_eq!(b.game.corp.credits, cash);
    assert!(b.game.corp.hand.is_empty());
    assert_eq!(ids(&b.game.corp.deck), deck);

    // Declining the interruption resumes the original activation exactly once.
    exact(&mut b, Action::Answer(false));
    assert_ne!(piece(&b, ob).used, Some(b.game.serial));
    assert_eq!(b.game.corp.credits, cash + 4);
    assert_eq!(ids(&b.game.corp.hand), deck[..3]);
    roots::question(&mut b, source);
    assert!(b.game.actions().contains(&Action::Select(drawn)));
    exact(&mut b, Action::Select(drawn));
    b.choose_index(destination(&b, "rd").unwrap(), None);
    assert_eq!(site(&b, drawn), "rd");
    assert_eq!(b.game.corp.credits, cash + 4);
    assert_eq!(b.game.corp.hand.len(), 2);
}

#[test]
fn anemone_completes_its_rez_before_the_run_can_end_without_install_or_rez_taxes() {
    ruling!(
        [699, 705, 706],
        "Ob resolves an Anemone rez before ending the run and skips all install and rez taxes (fixture)"
    );
    let mut b = setup(Runner);
    identity(&mut b, OB);
    let source = live(&mut b, "f2p", "rd");
    install(&mut b, "tithe", "rd");
    let target = top(&mut b, "anemone");
    b.game.corp.credits = 0;
    let event = discard(&mut b, "tread_lightly");
    b.game.begin_recording();
    run::start(
        &mut b.game,
        "rd",
        Some(event),
        crate::cards::Run {
            rez_tax: 3,
            ..crate::cards::Run::ANY
        },
    )
    .unwrap();
    pay_cost(&mut b, source);
    for _ in 0..16 {
        if piece(&b, target).rezzed && b.game.runner.hand.len() == 3 {
            break;
        }
        let a = b.offers();
        let i = find(&b, &a, target, "rd")
            .or_else(|| pass(&a))
            .expect("Ob search or rez");
        b.choose_index(i, None);
    }
    assert!(b.game.run.is_some());
    assert_eq!(b.game.runner.hand.len(), 3);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn the_search_uses_printed_costs_and_always_shuffles_even_when_there_is_no_cheaper_card() {
    ruling!(
        [700, 708, 1245],
        "Ob uses printed non-agenda costs even for discounted Biawak; a zero still shuffles"
    );
    for (source, server) in [("envelopment", "hq"), ("nanoetching_matrix", "new")] {
        let mut b = setup(Corp);
        let identity = identity(&mut b, OB);
        let old = live(&mut b, source, server);
        let ice = top(&mut b, "biawak");
        scored(&mut b, Corp, "greenmail");
        let order = ids(&b.game.corp.deck);
        pay_cost(&mut b, old);
        resolve(&mut b, |b, a| {
            assert!(card(b, a, ice).is_none());
            assert!(!a.iter().any(|v| {
                v["id"]
                    .as_str()
                    .and_then(|s| id(s).ok())
                    .is_some_and(|p| p.card().kind == crate::Kind::Agenda)
            }));
            accept(b)
        });
        assert_eq!(piece(&b, identity).used, Some(b.game.serial));
        assert_ne!(ids(&b.game.corp.deck), order);
    }
}

#[test]
fn spin_doctor_draws_from_the_new_order_before_the_rest_of_the_paid_ability() {
    ruling!(
        [701, 702, 712],
        "Ob finishes search and shuffle before Spin Doctor or the ability that paid the trash cost (fixture)"
    );
    let mut b = setup(Corp);
    identity(&mut b, OB);
    let source = live(&mut b, "tithe", "rd");
    let old = ids(&b.game.corp.deck);
    let target = top(&mut b, "spin_doctor");
    let hq = hand(&mut b, "spin_doctor");
    let before = ids(&b.game.corp.hand);
    pay_cost(&mut b, source);
    resolve(&mut b, |b, a| {
        assert!(card(b, a, hq).is_none());
        find(b, a, target, "new")
    });
    assert!(piece(&b, target).rezzed);
    let drawn = ids(&b.game.corp.hand)
        .into_iter()
        .filter(|u| !before.contains(u))
        .collect::<Vec<_>>();
    assert_eq!(drawn.len(), 2);
    assert_ne!(drawn, old[..2]);
    let card = b.game.take(hq).unwrap();
    b.game.corp.deck.push(card);
    b.game.shuffle(Corp);
    b.game.draw(Corp, 3).unwrap();
    settle(&mut b);
    assert_eq!(b.game.corp.hand.len(), 10);
}

#[test]
fn the_identity_exposes_the_copy_when_an_additional_rez_is_declined_or_unavailable() {
    ruling!(
        [703, 710],
        "Ob reveals a Daily Quest or declined non-credit rez"
    );
    for (source, server, target) in [
        ("nico_campaign", "new", "daily_quest"),
        ("ansel_1_0", "hq", "piranhas"),
    ] {
        let mut b = setup(Corp);
        identity(&mut b, OB);
        let old = live(&mut b, source, server);
        b.game.combined = false;
        b.game.phase = Phase::Start;
        let found = top(&mut b, target);
        pay_cost(&mut b, old);
        let mut revealed = false;
        let mut record = |b: &Board| {
            revealed|=b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids.contains(&id(target).unwrap())));
        };
        resolve(&mut b, |b, a| {
            record(b);
            if installed(b, found) {
                pass(a)
            } else {
                find(b, a, found, "new")
            }
        });
        assert!(
            installed(&b, found) && !piece(&b, found).rezzed,
            "{target} {:?}",
            piece(&b, found)
        );
        record(&b);
        assert!(revealed, "{target}");
    }
}

#[test]
fn game_trashes_for_uniqueness_and_overinstallation_never_trigger_the_search() {
    ruling!([707, 709], "installation and uniqueness never trigger Ob");
    let mut b = setup(Corp);
    let source = identity(&mut b, OB);
    let old = live(&mut b, "nico_campaign", "new");
    let one = live(&mut b, "luana_campos", "new");
    let two = live(&mut b, "luana_campos", "new");
    let server = site(&b, old);
    install(&mut b, "greenmail", &server);
    assert!(has(&b.game.corp.discard, old) && has(&b.game.corp.discard, one));
    assert!(piece(&b, two).rezzed);
    assert_ne!(piece(&b, source).used, Some(b.game.serial));
}

#[test]
fn the_replacement_for_an_encountered_copy_is_outside_the_runner() {
    ruling!(
        [711],
        "ice replaced mid-encounter is outside the Runner (fixture)"
    );
    let mut b = setup(Runner);
    identity(&mut b, OB);
    let old = live(&mut b, "envelopment", "rd");
    let next = top(&mut b, "f2p");
    edit(&mut b, old).power = 0;
    start_run(&mut b, "rd");
    resolve(&mut b, |b, a| find(b, a, next, "rd"));
    assert!(piece(&b, next).rezzed);
    assert_eq!(b.game.runner_state.encounter_count, 1);
}

#[test]
fn resolving_a_trash_cost_places_the_new_install_into_each_post_cost_target_set() {
    ruling!(
        [713, 715, 716],
        "targets of an ability paid for by trashing can include the Ob install (fixtures)"
    );
    for continuation in ["swap", "advance", "same root"] {
        let mut b = setup(Corp);
        identity(&mut b, OB);
        let old = live(&mut b, "nico_campaign", "new");
        let server = site(&b, old);
        let ice = install(&mut b, "tithe", &server);
        let target = top(
            &mut b,
            if continuation == "swap" {
                "tithe"
            } else {
                "malapert_data_vault"
            },
        );
        pay_cost(&mut b, old);
        resolve(&mut b, |b, a| find(b, a, target, &server));
        assert!(installed(&b, target));
        assert_eq!(site(&b, target), server);
        if continuation == "swap" {
            runner::swap_ice(&mut b.game, Corp, ice, target).unwrap();
            assert_eq!(b.game.server(&server).unwrap().ice[0].uid, target);
        } else {
            if continuation == "same root" {
                assert!(
                    b.game
                        .server(&server)
                        .unwrap()
                        .root_cards()
                        .any(|p| p.uid == target)
                );
            }
            b.game.place_advancement(target, 1).unwrap();
            assert_eq!(piece(&b, target).advancement, 1);
        }
    }
}

#[test]
fn the_identity_cannot_recreate_an_empty_attacked_server_by_installing_into_it() {
    ruling!(
        [717, 1232],
        "Ob cannot install in the vanished remote after its last card leaves (fixture)"
    );
    for lamp in [true, false] {
        let mut b = setup(Runner);
        identity(&mut b, OB);
        let old = if lamp {
            install(&mut b, "greenmail", "new")
        } else {
            live(&mut b, "nico_campaign", "new")
        };
        let server = site(&b, old);
        if lamp {
            live(&mut b, "lamplighter", &server);
        }
        let target = top(&mut b, "malapert_data_vault");
        start_run(&mut b, &server);
        if !lamp {
            pay_cost(&mut b, old);
        }
        resolve(&mut b, |b, a| {
            if b.game.side == Corp && has(&b.game.corp.discard, old) {
                assert!(destination(b, &server).is_none());
            }
            b.game
                .actions()
                .iter()
                .position(|a| matches!(a, Action::Encounter(run::Choice::Pay(3))))
                .or_else(|| card(b, a, old))
                .or_else(|| a.iter().position(|v| v["access"] == "steal"))
                .or_else(|| find(b, a, target, "new"))
        });
        assert!(piece(&b, target).rezzed);
        assert_ne!(site(&b, target), server);
    }
}

use super::*;

fn ability(uid: Uid) -> Action {
    Action::Ability { uid, index: 0 }
}
fn host(uid: Uid) -> Action {
    Action::Runner(Choice::Host(uid))
}
fn pick(uid: Uid) -> Action {
    Action::Runner(Choice::Pick(uid))
}

#[test]
fn hosted_ice_accepts_trojans_and_checks_both_virus_thresholds_after_reopen() {
    for (program, threshold, rezzed) in [("trypano", 5, false), ("parasite", 3, true)] {
        let mut g = table();
        let center = install(&mut g, "awakening_center");
        let other = crate::test_support::hosted_ice(&mut g, center, "viktor_1_0", false);
        let target = crate::test_support::hosted_ice(&mut g, center, "viktor_1_0", false);
        if rezzed {
            g.complete_rez(target, 0).unwrap();
            g.settle().unwrap();
        }
        let wall = install(&mut g, "ice_wall");
        let forbidden = install(&mut g, "tithonium");
        let credits = g.runner.credits;
        let source = play(&mut g, program);
        let mut g = restore(&g);
        let menu = g.actions();
        assert!(menu.contains(&host(wall)));
        assert!(menu.contains(&host(target)));
        assert_eq!(menu.contains(&host(other)), !rezzed);
        assert!(!menu.contains(&host(forbidden)));
        if !rezzed {
            let offer = crate::view::action(&g, &host(target));
            assert_eq!(offer["card"], g.uid(target));
            assert!(offer["id"].is_null());
            assert!(!offer.to_string().contains("viktor_1_0"));
        }
        g.apply(host(target)).unwrap();
        assert_eq!(g.piece(source).unwrap().host, Some(target));
        assert_eq!(
            g.runner.credits,
            credits - id(program).unwrap().card().cost.unwrap()
        );
        g.change_virus(source, threshold - 1).unwrap();
        g.settle().unwrap();
        assert_eq!(g.piece(target).unwrap().host, Some(center));
        let mut g = restore(&g);
        g.change_virus(source, 1).unwrap();
        g.settle().unwrap();
        assert!(g.corp.discard.iter().any(|p| p.uid == target));
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
        assert_eq!(g.piece(other).unwrap().host, Some(center));
        assert!(g.piece(center).unwrap().rezzed);
    }
}

#[test]
fn caissa_distinguish_unpositioned_ice_from_adjacent_or_outermost_ice() {
    let mut g = table();
    let center = install(&mut g, "awakening_center");
    let guest = crate::test_support::hosted_ice(&mut g, center, "viktor_1_0", false);
    let inner = install(&mut g, "ice_wall");
    let outer = install(&mut g, "enigma");
    let choices = |print, from| {
        crate::runner::hosting::destinations(&g, Some(id(print).unwrap()), from)
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    };
    for name in ["bishop", "knight", "rook"] {
        assert!(choices(name, None).contains(&guest));
    }
    assert_eq!(choices("pawn", None), [outer]);
    assert_eq!(choices("knight", Some(inner)), [guest]);
    assert_eq!(choices("rook", Some(inner)), [outer]);
    assert!(choices("bishop", Some(inner)).is_empty());
    assert!(choices("rook", Some(guest)).is_empty());
    assert_eq!(choices("bishop", Some(guest)), [inner, outer]);
    let knight = install(&mut g, "knight");
    g.piece_mut(knight).unwrap().host = Some(guest);
    let rook = install(&mut g, "rook");
    assert!(!crate::runner::hosting::targets(&g, rook).any(|p| p.uid == guest));
}

#[test]
fn ika_can_pay_once_to_move_to_hidden_hosted_ice_after_reopen() {
    let mut g = table();
    let center = install(&mut g, "awakening_center");
    let target = crate::test_support::hosted_ice(&mut g, center, "viktor_1_0", false);
    install(&mut g, "enigma");
    let source = install(&mut g, "ika");
    let before = g.runner.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(ability(source)).unwrap();
    for record in [false, true] {
        let mut branch = restore(&g);
        if record {
            branch.begin_recording();
        }
        branch.apply(pick(target)).unwrap();
        assert_eq!(branch.piece(source).unwrap().host, Some(target));
        assert_eq!(branch.runner.credits, before - 2);
        assert!(!branch.piece(target).unwrap().rezzed);
        if record {
            let receipts: Vec<_> = branch
                .activity()
                .events
                .iter()
                .filter_map(|entry| match &entry.fact {
                    crate::Occurrence::Rehosted {
                        card,
                        host,
                        hidden_server,
                    } => Some((card.uid, host.uid, hidden_server.as_deref())),
                    _ => None,
                })
                .collect();
            assert_eq!(receipts, [(source, target, Some("hq"))]);
        }
    }
}

#[test]
fn replacement_destination_precedes_install_payment_and_activation() {
    let mut g = table();
    g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
    let old = install(&mut g, "gourmand");
    let before = (g.runner.credits, memory(&g));
    let new = play(&mut g, "rising_tide");
    g.apply(Action::Runner(Choice::Replace(old))).unwrap();
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.runner.credits, before.0);
    let restored = restore(&g);
    let v = restored.observe(Side::Corp, &restored.actions()).unwrap();
    assert_eq!(v.runner.memory, i64::from(before.1));
    assert_eq!(v.rig[0].uid, restored.uid(old));
    assert_eq!(v.runner.other.last().unwrap().uid, restored.uid(new));
    assert!(!restored.rig.iter().any(|p| p.uid == new));
    for remove in [true, false] {
        let mut branch = restore(&restored);
        branch
            .apply(if remove {
                Action::Select(old)
            } else {
                Action::Answer(false)
            })
            .unwrap();
        let settled = restore(&branch);
        assert_eq!(settled.runner.credits, before.0 - 1);
        assert_eq!(settled.rig.iter().filter(|p| p.uid == new).count(), 1);
        assert_eq!(settled.runner.removed.iter().any(|p| p.uid == old), remove);
        assert_eq!(settled.runner.discard.iter().any(|p| p.uid == old), !remove);
    }
}

#[test]
fn a_pending_heap_destination_preserves_host_waivers_and_memory_providers() {
    for (parent, child, hosted) in [
        ("leprechaun", "cleaver", true),
        ("knobkierie", "fermenter", false),
        ("patchwork", "cleaver", false),
    ] {
        let mut g = table();
        g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
        let provider = install(&mut g, parent);
        let program = install(&mut g, child);
        if hosted {
            g.piece_mut(program).unwrap().host = Some(provider);
        }
        let before = (memory(&g), max_memory(&g));
        g.trash_as_cost(provider).unwrap();
        g.settle().unwrap();
        let pending = restore(&g);
        assert!(pending.actions().contains(&Action::Select(provider)));
        let v = pending.observe(Side::Corp, &pending.actions()).unwrap();
        assert_eq!(v.runner.memory, i64::from(before.0));
        assert_eq!(v.runner.max_memory, i64::from(before.1));
        for side in [Side::Corp, Side::Runner] {
            let board = crate::visibility::Board {
                g: &pending,
                seat: side,
            };
            let mut sources = Vec::new();
            let visible = memory::visible_with_sources(&board, |p, amount| {
                sources.push((p.uid, amount));
            });
            assert_eq!(visible, before);
            if parent == "patchwork" {
                assert_eq!(sources, [(provider, 1)]);
            }
        }
        let mut finished = pending;
        finished.apply(Action::Select(provider)).unwrap();
        let after = (memory(&finished), max_memory(&finished));
        assert_ne!(before, after);
        let board = crate::visibility::Board {
            g: &finished,
            seat: Side::Runner,
        };
        assert_eq!(memory::visible(&board), after);
    }
}

#[test]
fn forced_memory_cannot_drop_a_host_when_its_grant_is_worth_more_than_it_uses() {
    let mut g = table();
    let host = install(&mut g, "leprechaun");
    let space = install(&mut g, "reboot_negative_space");
    g.piece_mut(space).unwrap().host = Some(host);
    let opus = install(&mut g, "magnum_opus");
    let breakers = ["corroder", "mimic", "unity"].map(|name| install(&mut g, name));
    assert_eq!(memory(&g), 4);
    memory::reduce(&mut g, 2, 0, 0, 0);
    let trash = |uid| Action::Runner(Choice::Trash(uid));
    let legal = [opus, breakers[0], breakers[1], breakers[2]].map(trash);
    assert_eq!(g.actions(), legal);
    assert!(g.apply(trash(host)).is_err());

    // Older versions offered the host without accounting for the lost
    // utility slots. There is no legal completion of that tentative pick.
    let Some(Pending::OverMemory { selected, .. }) = &mut g.runner_pending else {
        panic!("missing forced trash");
    };
    selected.push(host);
    let mut g = restore(&g);
    assert_eq!(g.actions(), legal);
    g.apply(trash(opus)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), breakers.map(trash));
    assert!(g.runner.discard.is_empty());
    g.apply(trash(breakers[1])).unwrap();
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [opus, breakers[1]]
    );
    assert!(g.rig.iter().any(|p| p.uid == host));
    assert_eq!((memory(&g), max_memory(&g)), (2, 2));
}

#[test]
fn forced_memory_counts_the_loss_of_a_hosted_breaker_only_once() {
    let mut g = table();
    let host = install(&mut g, "baba_yaga");
    let child = install(&mut g, "corroder");
    g.piece_mut(child).unwrap().host = Some(host);
    let other = ["mimic", "unity"].map(|name| install(&mut g, name));
    memory::reduce(&mut g, 2, 0, 0, 0);
    let trash = |uid| Action::Runner(Choice::Trash(uid));
    let mut entire = restore(&g);
    entire.apply(trash(host)).unwrap();
    assert_eq!(entire.rig.iter().map(|p| p.uid).collect::<Vec<_>>(), other);
    g.apply(trash(child)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), other.map(trash));
    assert!(g.apply(trash(host)).is_err());
    g.apply(trash(other[0])).unwrap();
    assert_eq!(
        g.rig.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [host, other[1]]
    );
}

#[test]
fn forced_memory_matches_exhaustive_slot_assignments_and_minimal_trash_sets() {
    // Assign each MU individually. A Bishop fits either restricted type,
    // a Knight only chess and each of Magnum Opus's two MU only utility.
    fn assign(units: &[u8], slots: u8) -> bool {
        let Some((&first, rest)) = units.split_first() else {
            return true;
        };
        (0..8).any(|i| slots & first & (1 << i) != 0 && assign(rest, slots ^ (1 << i)))
    }
    let mut base = table();
    install(&mut base, "deep_red");
    install(&mut base, "reboot_negative_space");
    let programs = [
        "reboot_bishop",
        "knight",
        "magnum_opus",
        "mimic",
        "corroder",
    ]
    .map(|name| install(&mut base, name));
    for general in 0..=2 {
        for chess in 0..=2 {
            for utility in 0..=2 {
                let mut g = base.clone();
                let loss = 9 - general - chess - utility;
                memory::reduce(&mut g, loss as u8, 0, 3 - chess, 2 - utility);
                let any = (1 << general) - 1u8;
                let red = ((1 << chess) - 1u8) << 2;
                let space = ((1 << utility) - 1u8) << 4;
                let permissions = [red | space, red, space, 0, 0];
                let fits = |mask: u8| {
                    let units: Vec<_> = [0, 1, 2, 2, 3, 4]
                        .into_iter()
                        .filter(|i| mask & (1 << i) == 0)
                        .map(|i| permissions[i] | any)
                        .collect();
                    assign(&units, any | red | space)
                };
                // Both public forecasts must agree with the independent
                // assignment, including after every subset of removals.
                let handles = programs.map(|uid| g.handle(g.piece(uid).unwrap()));
                for side in [Side::Runner, Side::Corp] {
                    let mut actor = g.clone();
                    actor.side = side;
                    let view = actor.observe(side, &[]).unwrap();
                    for removed in 0..32u8 {
                        let rig = view.faceup_rig(None).filter(|p| {
                            handles
                                .iter()
                                .enumerate()
                                .all(|(i, uid)| removed & (1 << i) == 0 || uid != &p.uid)
                        });
                        let allocation = view.allocate_memory(view.runner.hand_size as i16, rig);
                        assert_eq!(
                            allocation.free() >= 0,
                            fits(removed),
                            "{side:?} slots {general}/{chess}/{utility}, removed {removed:b}"
                        );
                    }
                }
                let minimal: Vec<_> = (1..32u8)
                    .filter(|&m| {
                        fits(m) && (0..5).all(|i| m & (1 << i) == 0 || !fits(m ^ (1 << i)))
                    })
                    .collect();
                for prior in (0..32u8).filter(|m| !fits(*m)) {
                    let chosen: Vec<_> = programs
                        .iter()
                        .enumerate()
                        .filter_map(|(i, &uid)| (prior & (1 << i) != 0).then_some(uid))
                        .collect();
                    for (i, &uid) in programs.iter().enumerate() {
                        let pick = 1 << i;
                        let expected =
                            prior & pick == 0 && minimal.iter().any(|&m| (prior | pick) & !m == 0);
                        assert_eq!(
                            memory::valid_trash(&g, &chosen, g.piece(uid).unwrap()),
                            expected,
                            "slots {general}/{chess}/{utility}, prior {prior:b}, pick {i}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn replacing_a_memory_provider_requires_the_full_install_to_fit_the_surviving_rig() {
    let keep = Action::Runner(Choice::Keep);
    let replace = |uid| Action::Runner(Choice::Replace(uid));
    for penalty in [false, true] {
        let mut g = table();
        let space = install(&mut g, "reboot_negative_space");
        let breakers = ["corroder"; 3].map(|name| install(&mut g, name));
        let (to_free, limit) = if penalty {
            // Bad Times initially affects only the two utility slots.
            memory::reduce(&mut g, 2, 0, 0, 2);
            ([breakers[0], breakers[1]], 2)
        } else {
            (["reboot_hype"; 2].map(|name| install(&mut g, name)), 4)
        };
        assert_eq!((memory(&g), max_memory(&g)), (3, 4));
        let before = g.runner.credits;
        let next = play(&mut g, "corroder");
        assert!(g.actions().contains(&keep));
        // A voluntary replacement may remove a zero-MU program. Doing so
        // here displaces two utility users or transfers two MU of penalty.
        g.apply(replace(space)).unwrap();
        for target in to_free {
            g = restore(&g);
            assert!(!g.actions().contains(&keep));
            assert!(g.clone().apply(keep.clone()).is_err());
            assert_eq!(g.runner.credits, before);
            assert!(g.runner.discard.is_empty());
            assert!(g.rig.iter().any(|p| p.uid == space));
            g.apply(replace(target)).unwrap();
        }
        let mut g = restore(&g);
        g.apply(keep.clone()).unwrap();
        assert_eq!(g.runner.credits, before - 2);
        assert!(g.rig.iter().any(|p| p.uid == next));
        assert!(!g.rig.iter().any(|p| p.uid == space));
        assert_eq!((memory(&g), max_memory(&g)), (limit, limit));
        assert!(!matches!(
            g.runner_pending,
            Some(Pending::OverMemory { .. })
        ));
    }
}

#[test]
fn a_memory_provider_cannot_be_replaced_if_the_incoming_program_alone_would_exceed_the_limit() {
    let mut g = table();
    let space = install(&mut g, "reboot_negative_space");
    let old = install(&mut g, "corroder");
    memory::reduce(&mut g, 2, 0, 0, 2);
    play(&mut g, "hyperdriver");
    let mut g = restore(&g);
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Replace(space)))
    );
    assert!(g.actions().contains(&Action::Runner(Choice::Replace(old))));
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    assert_eq!((memory(&g), max_memory(&g)), (4, 4));
}

#[test]
fn removable_programs_can_yield_their_restricted_slots_but_a_required_payer_must_fit() {
    let mut g = table();
    let space = install(&mut g, "reboot_negative_space");
    let hype = ["reboot_hype"; 2].map(|name| install(&mut g, name));
    let bank = install(&mut g, "cezve");
    g.piece_mut(bank).unwrap().credits = 1;
    memory::reduce(&mut g, 2, 0, 0, 0);
    g.apply(Action::Run("rd".into())).unwrap();
    g.runner.credits = 0;
    g.runner.hand[0].id = id("hyperdriver").unwrap();
    let incoming = &g.runner.hand[0];
    // Both utility slots are occupied. Releasing both Hypes makes room
    // for the 3-MU program and leaves Cezve installed to pay for it.
    assert!(install::eligible_free(&g, incoming));
    assert!(install::affordable(&g, incoming, Default::default()));
    assert_eq!(
        replacement_options(&g, incoming, &[])
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        hype
    );
    assert!(needs_memory(&g, incoming, &hype[..1]));
    assert!(!needs_memory(&g, incoming, &hype));
    assert!(needs_memory(&g, incoming, &[space, bank, hype[0], hype[1]]));

    // With one less ordinary slot, the free install can still discard
    // the bank. The paid one needs both programs and cannot go ahead.
    memory::reduce(&mut g, 1, 0, 0, 0);
    let incoming = &g.runner.hand[0];
    assert!(install::eligible_free(&g, incoming));
    assert!(!install::affordable(&g, incoming, Default::default()));
}

#[test]
fn a_shared_host_counts_once_and_must_fit_for_both_icebreaker_discounts() {
    let mut g = table();
    let daemon = install(&mut g, "leprechaun");
    for _ in 0..2 {
        let breaker = install(&mut g, "unity");
        g.piece_mut(breaker).unwrap().host = Some(daemon);
    }
    g.runner.hand[0].id = id("principia").unwrap();
    g.runner.credits = 2;
    memory::reduce(&mut g, 2, 0, 0, 0);
    let incoming = &g.runner.hand[0];
    assert!(install::affordable(&g, incoming, Default::default()));
    assert!(replacement_options(&g, incoming, &[]).next().is_none());

    // Now keeping the daemon uses the only available slot. Removing it
    // also loses the two hosted discounts that made Principia affordable.
    memory::reduce(&mut g, 1, 0, 0, 0);
    let incoming = &g.runner.hand[0];
    assert!(!install::affordable(&g, incoming, Default::default()));
    assert_eq!(
        g.hand_quote(incoming).blocker,
        Some(crate::play::HandBlock::Credits {
            required: 4,
            available: 2
        })
    );
    g.runner.credits = 4;
    assert!(install::affordable(
        &g,
        &g.runner.hand[0],
        Default::default()
    ));
}

#[test]
fn using_hosted_utility_slots_requires_keeping_the_daemon_but_releasing_both_is_legal() {
    let mut g = table();
    let daemon = install(&mut g, "leprechaun");
    for name in ["reboot_negative_space", "unity"] {
        let child = install(&mut g, name);
        g.piece_mut(child).unwrap().host = Some(daemon);
    }
    g.runner.hand[0].id = id("hyperdriver").unwrap();
    memory::reduce(&mut g, 2, 0, 0, 0);
    // Leprechaun and Hyperdriver need four MU between them. The hosted
    // program provides two, leaving two ordinary MU to cover.
    assert!(install::affordable(
        &g,
        &g.runner.hand[0],
        Default::default()
    ));
    assert!(install::eligible_free(&g, &g.runner.hand[0]));
    memory::reduce(&mut g, 1, 0, 0, 0);
    let incoming = &g.runner.hand[0];
    assert!(!install::affordable(&g, incoming, Default::default()));
    assert!(!install::eligible_free(&g, incoming));
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a, Action::Install {uid, ..} if *uid == incoming.uid))
    );

    // Corroder fits the one ordinary MU without using the utility slots.
    // Releasing the daemon and its children is still a valid choice.
    g.runner.hand[0].id = id("corroder").unwrap();
    assert!(install::eligible_free(&g, &g.runner.hand[0]));
    let breaker = play(&mut g, "corroder");
    g.apply(Action::Runner(Choice::Replace(daemon))).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    assert_eq!(g.rig.iter().map(|p| p.uid).collect::<Vec<_>>(), [breaker]);
    assert_eq!((memory(&g), max_memory(&g)), (1, 1));
}

#[test]
fn choosing_a_host_for_replacement_still_allows_selecting_its_program_once() {
    let mut g = table();
    let host = install(&mut g, "muse");
    let child = install(&mut g, "propeller");
    g.piece_mut(child).unwrap().host = Some(host);
    let incoming = play(&mut g, "fermenter");
    let replace = |uid| Action::Runner(Choice::Replace(uid));
    g.apply(replace(host)).unwrap();
    let g = restore(&g);
    assert!(!g.actions().contains(&replace(host)));
    assert!(g.actions().contains(&replace(child)));
    assert!(g.rig.iter().any(|p| p.uid == child));
    for (answer, actor) in [
        (replace(child), Some(Runner)),
        (Action::Runner(Choice::Keep), None),
    ] {
        let mut fork = restore(&g);
        fork.begin_recording();
        fork.apply(answer).unwrap();
        let losses: Vec<_> = fork
            .activity()
            .events
            .iter()
            .filter_map(|event| match &event.fact {
                crate::Occurrence::Trash { card, by, .. } => Some((card.uid, *by)),
                _ => None,
            })
            .collect();
        assert_eq!(losses, [(host, Some(Runner)), (child, actor)]);
        assert_eq!(
            fork.runner
                .discard
                .iter()
                .map(|p| p.uid)
                .collect::<Vec<_>>(),
            [host, child]
        );
        assert!(fork.rig.iter().any(|p| p.uid == incoming));
    }
}

#[test]
fn simultaneous_replacements_move_both_hosts_before_their_dependents() {
    let mut g = table();
    let [first, second] = ["muse"; 2].map(|name| install(&mut g, name));
    let [a, b] = [first, second].map(|host| {
        let child = install(&mut g, "propeller");
        g.piece_mut(child).unwrap().host = Some(host);
        child
    });
    let incoming = play(&mut g, "fermenter");
    // Pick in the opposite order to the rig. Resume before commitment.
    for uid in [second, first] {
        g.apply(Action::Runner(Choice::Replace(uid))).unwrap();
    }
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    let expected = [second, first, b, a];
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(g.rig.iter().map(|p| p.uid).collect::<Vec<_>>(), [incoming]);
    let losses: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|event| match &event.fact {
            crate::Occurrence::Trash { card, by, .. } => {
                Some((card.uid, *by, event.id, event.parent))
            }
            _ => None,
        })
        .collect();
    assert_eq!(losses.iter().map(|e| e.0).collect::<Vec<_>>(), expected);
    for (host, child) in losses[..2].iter().zip(&losses[2..]) {
        assert_eq!(host.1, Some(Runner));
        assert_eq!(child.1, None);
        assert_eq!(child.3, Some(host.2));
    }
}

#[test]
fn choosing_a_zero_mu_host_frees_its_children_before_the_next_replacement() {
    let mut g = table();
    let daemon = install(&mut g, "scheherazade");
    let children = ["rising_tide"; 2].map(|title| install(&mut g, title));
    for child in children {
        g.piece_mut(child).unwrap().host = Some(daemon);
    }
    let breaker = install(&mut g, "audrey_v2");
    assert_eq!(memory(&g), 4);
    let incoming = play(&mut g, "gourmand");
    g.apply(Action::Runner(Choice::Decline)).unwrap();
    let keep = Action::Runner(Choice::Keep);
    let replace = |uid| Action::Runner(Choice::Replace(uid));
    assert!(!g.actions().contains(&keep));
    g.apply(replace(daemon)).unwrap();

    // The children still occupy the live rig until commitment, but the
    // pending replacement already frees both. Extra trashes are optional.
    let mut g = restore(&g);
    assert_eq!(memory(&g), 4);
    assert_eq!(
        g.actions(),
        [
            replace(children[0]),
            replace(children[1]),
            replace(breaker),
            keep.clone()
        ]
    );
    g.apply(keep).unwrap();
    assert_eq!(memory(&g), 3);
    assert!(g.rig.iter().any(|p| p.uid == incoming && p.host.is_none()));
    assert!(g.rig.iter().any(|p| p.uid == breaker));
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [daemon, children[0], children[1]]
    );
}

#[test]
fn simultaneous_replacements_cannot_leave_a_facedown_child_on_a_missing_host() {
    let mut g = table();
    let host = install(&mut g, "muse");
    let child = install(&mut g, "harbinger");
    g.piece_mut(child).unwrap().host = Some(host);
    let incoming = play(&mut g, "fermenter");
    for targets in [[host, child], [child, host]] {
        let mut fork = restore(&g);
        for uid in targets {
            fork.apply(Action::Runner(Choice::Replace(uid))).unwrap();
        }
        let heap: Vec<_> = fork.runner.discard.iter().map(|p| p.uid).collect();
        assert_eq!(heap, targets);
        assert_eq!(fork.rig.len(), 1);
        assert_eq!(fork.rig[0].uid, incoming);
    }
}

#[test]
fn losing_an_installed_host_puts_it_in_the_heap_before_its_attachment() {
    let mut g = table();
    let program = install(&mut g, "inti");
    let hardware = install(&mut g, "reboot_the_personal_touch");
    g.rig.iter_mut().find(|p| p.uid == hardware).unwrap().host = Some(program);
    let mut g = restore(&g);
    g.begin_recording();
    g.trash_unpreventable(Side::Corp, program).unwrap();
    let history = g.activity();
    let losses: Vec<_> = history
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            crate::Occurrence::Trash { card, .. } => Some((card.uid, e.id, e.parent)),
            _ => None,
        })
        .collect();
    assert_eq!(losses.len(), 2);
    assert_eq!((losses[0].0, losses[1].0), (program, hardware));
    assert_eq!(losses[1].2, Some(losses[0].1));
    let g = restore(&g);
    let heap = g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>();
    assert!(heap.ends_with(&[program, hardware]));
}

#[test]
fn holding_a_grip_card_draws_a_replacement_then_cashout_rescues_it_before_host_loss() {
    let mut g = table();
    let card = g.runner.hand[1].uid;
    let old_handle = g.runner.hand[1].handle;
    let len = g.runner.deck.len();
    let program = play(&mut g, "read_write_share");
    let mut g = restore(&g);
    g.apply(pick(card)).unwrap();
    let held = g.piece(card).unwrap();
    assert_eq!(held.host, Some(program));
    assert_ne!(held.handle, old_handle);
    assert!(!held.faceup);
    assert_eq!(g.runner.deck.len(), len - 1);
    let mut g = restore(&g);
    g.apply(ability(program)).unwrap();
    assert_eq!(g.runner.deck.len(), len);
    assert!(
        g.runner
            .deck
            .iter()
            .any(|p| p.uid == card && p.host.is_none())
    );
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
}

#[test]
fn releasing_a_host_shuffles_the_stack_from_top_placements_in_host_order() {
    let mut g = table();
    let first = g.runner.hand[1].uid;
    let host = play(&mut g, "read_write_share");
    g.apply(pick(first)).unwrap();
    let created = g.create_event(id("easy_mark").unwrap()).unwrap();
    let mut expected: Vec<_> = g.runner.deck.iter().map(|p| p.uid).collect();
    expected.insert(0, first);
    for uid in [created, g.runner.hand[0].uid] {
        let card = g.take(uid).unwrap();
        g.host_card(card, host, false).unwrap();
        if uid != created {
            expected.insert(0, uid);
        }
    }
    let mut resumed = restore(&g);
    for last in (1..expected.len()).rev() {
        expected.swap(last, g.random(last + 1));
    }
    resumed.apply(ability(host)).unwrap();
    assert_eq!(
        resumed
            .runner
            .deck
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(resumed.random_index, g.random_index);
    assert!(resumed.runner.removed.iter().any(|p| p.uid == created));
    assert!(resumed.runner.discard.iter().any(|p| p.uid == host));
}

#[test]
fn revealing_the_stack_does_not_install_the_selected_programs_or_expose_the_sixth() {
    let mut g = table();
    g.manual_windows = [false; 2];
    for (index, card) in g.runner.deck.iter_mut().take(6).enumerate() {
        card.id = id(match index {
            0 | 5 => "corroder",
            1 => "datasucker",
            _ => "sure_gamble",
        })
        .unwrap();
    }
    let card = g.runner.deck[0].uid;
    let other = g.runner.deck[1].uid;
    let program = play(&mut g, "customized_secretary");
    let before = memory(&g);
    assert_eq!(g.revealed.len(), 5);
    assert_eq!(
        g.actions(),
        [pick(card), pick(other), Action::Runner(Choice::Pass)]
    );
    g.apply(pick(card)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [pick(other), Action::Runner(Choice::Pass)]);
    g.apply(Action::Runner(Choice::Pass)).unwrap();
    assert_eq!(memory(&g), before);
    assert_eq!(g.piece(card).unwrap().host, Some(program));
    assert!(g.runner.deck.iter().any(|p| p.uid == other));
    advance(&mut g);
    g.apply(ability(program)).unwrap();
    g.apply(pick(card)).unwrap();
    assert_eq!(g.piece(card).unwrap().host, None);
    assert_eq!(
        memory(&g),
        before + id("corroder").unwrap().card().memory.unwrap()
    );
}

#[test]
fn a_pile_search_skips_only_the_free_mandatory_pick_and_preserves_the_host_choice() {
    use trace7_cards::selection::ProgramArea;
    for (print, manual) in [("stowaway", false), ("stowaway", true), ("botulus", false)] {
        let mut g = table();
        g.manual_windows[Runner as usize] = manual;
        let ice = install(&mut g, "ice_wall");
        let second = install(&mut g, "ice_wall");
        let mut program = g.runner.deck.pop().unwrap();
        program.id = id(print).unwrap();
        let uid = program.uid;
        g.runner.discard.push(program);
        play(&mut g, "muse");
        let before = g.runner.credits;
        g.apply(Action::Runner(Choice::Area(ProgramArea::Heap)))
            .unwrap();
        let mut g = restore(&g);
        let cost = id(print).unwrap().card().cost.unwrap();
        if manual || cost > 0 {
            assert_eq!(g.actions(), [pick(uid)]);
            g.apply(pick(uid)).unwrap();
        }
        assert!(g.actions().contains(&host(ice)));
        assert!(g.actions().contains(&host(second)));
        g.apply(host(second)).unwrap();
        assert_eq!(g.piece(uid).unwrap().host, Some(second));
        assert_eq!(g.runner.credits, before - cost);
    }
}

#[test]
fn mandatory_attachment_charges_memory_while_trojans_keep_their_ice_target() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let ice = install(&mut g, "ice_wall");
    let item = g.runner.hand[1].uid;
    g.runner.hand[1].id = id("corroder").unwrap();
    g.runner.hand[2].id = id("djinn").unwrap();
    g.runner.hand[3].id = id("botulus").unwrap();
    let trojan = g.runner.hand[3].uid;
    let program = play(&mut g, "muse");
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Area(
        trace7_cards::selection::ProgramArea::Grip,
    )))
    .unwrap();
    assert_eq!(g.actions(), [pick(item), pick(trojan)]);
    let mut hosted = restore(&g);
    let before = memory(&g);
    hosted.apply(pick(item)).unwrap();
    assert_eq!(hosted.piece(item).unwrap().host, Some(program));
    assert_eq!(
        memory(&hosted),
        before + id("corroder").unwrap().card().memory.unwrap()
    );
    g.apply(pick(trojan)).unwrap();
    assert_eq!(g.piece(trojan).unwrap().host, Some(ice));
}

#[test]
fn only_affordable_host_is_offered_and_the_new_program_uses_no_extra_mu() {
    let mut g = table();
    let parent = install(&mut g, "dhegdheer");
    let price = id("corroder").unwrap().card().cost.unwrap();
    g.runner.credits = price - 1;
    let before = memory(&g);
    let program = play(&mut g, "corroder");
    assert_eq!(g.actions(), [host(parent)]);
    assert_eq!(g.runner.credits, price - 1);
    let mut g = restore(&g);
    g.apply(host(parent)).unwrap();
    assert_eq!(g.piece(program).unwrap().host, Some(parent));
    assert_eq!(g.runner.credits, 0);
    assert_eq!(memory(&g), before);
    g.trash(parent).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
}

#[test]
fn a_parent_or_ancestor_cannot_be_trashed_to_install_on_its_child() {
    let mut g = table();
    let outer = install(&mut g, "leprechaun");
    let inner = install(&mut g, "leprechaun");
    let other = install(&mut g, "datasucker");
    g.piece_mut(inner).unwrap().host = Some(outer);
    let child = play(&mut g, "corroder");
    g.apply(host(inner)).unwrap();
    let mut g = restore(&g);
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Replace(outer)))
    );
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Replace(inner)))
    );
    assert!(
        g.actions()
            .contains(&Action::Runner(Choice::Replace(other)))
    );
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    assert_eq!(g.piece(child).unwrap().host, Some(inner));
    assert_eq!(memory_cost(&g, g.piece(child).unwrap()), 0);
    g.trash(outer).unwrap();
    for uid in [outer, inner, child] {
        assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    }
}

#[test]
fn one_physical_virus_survives_a_purge_only_on_the_protected_program() {
    let mut g = table();
    let parent = install(&mut g, "progenitor");
    let unprotected = install(&mut g, "datasucker");
    let child = play(&mut g, "datasucker");
    g.apply(host(parent)).unwrap();
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    g.piece_mut(unprotected).unwrap().virus = 3;
    g.piece_mut(child).unwrap().virus = 3;
    let mut g = restore(&g);
    g.begin_recording();
    g.purge().unwrap();
    let purge = g
        .activity()
        .events
        .iter()
        .find_map(|entry| match &entry.fact {
            crate::Occurrence::Purged {
                removed,
                click_cost: 0,
            } => Some(removed),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        purge
            .iter()
            .map(|(card, n)| (card.uid, *n))
            .collect::<Vec<_>>(),
        [(unprotected, 3), (child, 2)]
    );
    assert_eq!(g.piece(child).unwrap().virus, 1);
    assert_eq!(g.piece(unprotected).unwrap().virus, 0);
    let mut g = restore(&g);
    for seat in [Side::Corp, Side::Runner] {
        let view = crate::view::view(&g, seat, &[]);
        let card = |uid| {
            view["rig"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["uid"] == g.uid(uid))
                .unwrap()
        };
        assert_eq!(card(unprotected)["counters"]["virus"], 0);
        let hosted = &card(parent)["hosted"][0];
        assert_eq!(hosted["uid"], g.uid(child));
        assert_eq!(hosted["counters"]["virus"], 1);
        assert!(card(parent)["counters"].get("virus").is_none());
    }
    assert!(
        program_hosts::destinations(&g, g.piece(unprotected).unwrap())
            .next()
            .is_none()
    );
    g.trash(unprotected).unwrap();
    assert_eq!(
        g.piece(unprotected)
            .unwrap()
            .counter(crate::CounterKind::Virus),
        None
    );
}

#[test]
fn hosting_with_income_still_consumes_the_program_memory() {
    let mut g = table();
    let host_card = install(&mut g, "scheherazade");
    let before = memory(&g);
    let incoming = play(&mut g, "corroder");
    let fee = id("corroder").unwrap().card().cost.unwrap();
    assert!(g.actions().contains(&Action::Runner(Choice::Decline)));
    g.apply(host(host_card)).unwrap();
    assert_eq!(g.piece(incoming).unwrap().host, Some(host_card));
    assert_eq!(g.runner.credits, 12 - fee + 1);
    assert_eq!(memory(&g), before + 1);
}

#[test]
fn search_reveals_only_a_virus_and_puts_it_in_the_grip() {
    let mut g = table();
    let source = install(&mut g, "djinn");
    let other = g.runner.deck[1].uid;
    g.runner.deck[0].id = id("datasucker").unwrap();
    let virus = g.runner.deck[0].uid;
    g.apply(ability(source)).unwrap();
    let mut g = restore(&g);
    assert_eq!((g.runner.credits, g.runner.clicks), (11, 3));
    assert!(!g.actions().contains(&Action::Runner(Choice::Reveal(other))));
    g.begin_recording();
    g.apply(Action::Runner(Choice::Reveal(virus))).unwrap();
    assert!(g.runner.hand.iter().any(|p| p.uid == virus));
    assert_eq!(g.revealed, [id("datasucker").unwrap()]);
    let mut events = g.activity().events.iter();
    let reveal = events
        .find(|e| {
            matches!(
                e.fact,
                crate::Occurrence::Reveal {
                    by_source: true,
                    ..
                }
            )
        })
        .unwrap()
        .id;
    assert!(events.any(|e| matches!(e.fact, crate::Occurrence::Shuffled { side: Runner, .. })));
    assert!(events.any(|e| e.parent == Some(reveal)
        && matches!(e.fact, crate::Occurrence::ToHand { card, .. } if card.uid == virus)));
}

#[test]
fn only_a_direct_trash_can_leave_a_facedown_card_on_its_host() {
    let mut g = table();
    let source = install(&mut g, "harbinger");
    assert!(!g.trashed_program());
    g.trash_as_cost(source).unwrap();
    let mut g = restore(&g);
    assert!(g.rig.iter().any(|p| p.uid == source && !p.faceup));
    assert!(!g.runner.discard.iter().any(|p| p.uid == source));
    assert!(g.trashed_program());
    g.trash(source).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == source && p.faceup));

    let host = install(&mut g, "leprechaun");
    let child = install(&mut g, "harbinger");
    g.piece_mut(child).unwrap().host = Some(host);
    g.trash(host).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == child));
    assert!(!g.rig.iter().any(|p| p.host == Some(host)));
}

#[test]
fn swaps_ask_before_charging_and_keep_the_existing_host() {
    let mut g = table();
    g.runner_state.always_review_programs = true;
    let daemon = install(&mut g, "leprechaun");
    let other = install(&mut g, "corroder");
    g.piece_mut(other).unwrap().host = Some(daemon);
    let old = install(&mut g, "vamadeva");
    g.phase = Phase::Response;
    assert!(!g.actions().contains(&ability(old)));
    g.runner.hand[0].id = id("aghora").unwrap();
    let replacement = g.runner.hand[0].uid;
    let mut blocked = g.clone();
    blocked.runner_state.turn_effects.install_prohibited = Some(blocked.serial);
    assert!(!blocked.actions().contains(&ability(old)));
    assert!(blocked.apply(ability(old)).is_err());
    assert_eq!(blocked.runner.credits, 12);
    let mut expired = g.clone();
    expired.apply(ability(old)).unwrap();
    expired.runner_state.turn_effects.install_prohibited = Some(expired.serial);
    assert!(!expired.actions().contains(&pick(replacement)));
    assert!(expired.apply(pick(replacement)).is_err());
    assert_eq!(expired.runner.credits, 12);
    // A full host still has the outgoing slot. A spare slot cannot
    // invite an unhosted replacement onto the daemon.
    for host in [Some(daemon), None] {
        let mut branch = g.clone();
        branch.piece_mut(old).unwrap().host = host;
        branch.apply(ability(old)).unwrap();
        let mut branch = restore(&branch);
        assert_eq!(branch.runner.credits, 12);
        assert!(!branch.actions().contains(&pick(branch.runner.hand[1].uid)));
        branch.apply(pick(replacement)).unwrap();
        assert!(branch.runner.hand.iter().any(|p| p.uid == old));
        assert!(
            branch
                .rig
                .iter()
                .any(|p| p.uid == replacement && p.host == host)
        );
        assert_eq!(branch.piece(other).unwrap().host, Some(daemon));
        assert_eq!((branch.runner.credits, branch.runner.clicks), (10, 4));
    }
}

fn move_during_run(print: &str, manual: bool, outside: i16) -> (Game, Uid, Uid) {
    let mut g = table();
    g.manual_funding[Runner as usize] = manual;
    let ice = install(&mut g, "enigma");
    install(&mut g, "shackleton_grid");
    let source = install(&mut g, print);
    // Four damage has a deterministic consequence with exactly four cards.
    g.runner.deck.extend(g.runner.hand.split_off(4));
    g.runner.hand[0].id = id("sadyojata").unwrap();
    let intended = if print == "ika" {
        ice
    } else {
        g.runner.hand[0].uid
    };
    g.bad_pub = 2;
    g.runner.credits = if outside == 2 { 0 } else { 2 };
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(ability(source)).unwrap();
    let mut g = restore(&g);
    g.apply(pick(intended)).unwrap();
    if outside != 2 {
        assert!(g.funding.is_some());
        g = restore(&g);
        g.apply(Action::Funding(outside)).unwrap();
    }
    if outside != 0 {
        assert_eq!(g.side, Side::Corp);
        assert!(g.actions().contains(&Action::Answer(true)));
        assert!(g.rig.iter().any(|p| p.uid == source && p.host.is_none()));
        assert_eq!(g.runner.hand[0].id, id("sadyojata").unwrap());
        let corp = crate::view::view(&g, Side::Corp, &g.actions());
        assert_eq!(corp["promptMessage"]["key"], "Do {0} meat damage?");
        assert!(!corp.to_string().contains("sadyojata"));
    }
    (g, source, intended)
}

#[test]
fn damage_hits_the_original_grip_before_swapping_or_changing_hosts() {
    for print in ["vamadeva", "ika"] {
        for (manual, outside) in [(false, 2), (true, 1), (true, 0)] {
            let (g, source, intended) = move_during_run(print, manual, outside);
            for damage in [false, true] {
                if outside == 0 && damage {
                    continue;
                }
                for mut branch in [g.clone(), restore(&g)] {
                    if outside != 0 {
                        branch.apply(Action::Answer(damage)).unwrap();
                    }
                    assert_eq!((branch.phase, branch.side), (Phase::Run, Runner));
                    assert!(branch.runner_pending.is_none() && branch.funding.is_none());
                    assert_eq!(branch.run.as_ref().unwrap().credits, 2 - outside);
                    assert_eq!(branch.runner.credits, i16::from(outside == 1));
                    assert_eq!(branch.runner.hand.len(), if damage { 0 } else { 4 });
                    if print == "ika" {
                        assert_eq!(branch.piece(source).unwrap().host, Some(intended));
                    } else if damage {
                        assert!(branch.rig.iter().any(|p| p.uid == source));
                        assert!(branch.runner.discard.iter().any(|p| p.uid == intended));
                    } else {
                        assert!(branch.rig.iter().any(|p| p.uid == intended));
                        assert!(branch.runner.hand.iter().any(|p| p.uid == source));
                    }
                }
            }
        }
    }
}

#[test]
fn a_swap_cannot_bypass_a_new_install_prohibition_or_refund_the_trigger() {
    let (g, source, intended) = move_during_run("vamadeva", false, 2);
    for mut branch in [g.clone(), restore(&g)] {
        branch.run.as_mut().unwrap().run_effects_mut().no_install = true;
        branch.apply(Action::Answer(false)).unwrap();
        assert_eq!((branch.phase, branch.side), (Phase::Run, Runner));
        assert!(branch.rig.iter().any(|p| p.uid == source));
        assert!(branch.runner.hand.iter().any(|p| p.uid == intended));
        assert_eq!(branch.run.as_ref().unwrap().credits, 0);
        assert_eq!(branch.runner.credits, 0);
        assert!(branch.runner_pending.is_none() && branch.funding.is_none());
    }
}

#[test]
fn an_expired_move_intent_can_ask_again_but_never_pay_again() {
    for print in ["vamadeva", "ika"] {
        let (mut g, source, intended) = move_during_run(print, false, 2);
        // Isolate a replacement of the source during the reaction. Even
        // the same physical program and handle cannot inherit this effect.
        let mut lost = restore(&g);
        let card = lost.take(source).unwrap();
        lost.rig.push(card);
        lost.apply(Action::Answer(false)).unwrap();
        assert!(lost.rig.iter().any(|p| p.uid == source && p.host.is_none()));
        assert_eq!(lost.phase, Phase::Run);
        assert_eq!(lost.run.as_ref().unwrap().credits, 0);

        let target = if print == "ika" {
            // The same public slot now addresses a different ice offer.
            g.piece_mut(intended).unwrap().handle += 1;
            install(&mut g, "ice_wall")
        } else {
            let removed = g.take(intended).unwrap();
            g.runner.discard.push(removed);
            g.runner.hand[0].id = id("aghora").unwrap();
            g.runner.hand[0].uid
        };
        let mut g = restore(&g);
        g.apply(Action::Answer(false)).unwrap();
        assert!(matches!(g.runner_pending, Some(Pending::PaidMove(_))));
        assert_eq!(g.side, Runner);
        assert!(g.actions().contains(&pick(target)));
        assert_eq!(crate::runner::ability_price(&g, &pick(target)), None);
        let mut g = restore(&g);
        let menu = crate::view::view(&g, Runner, &g.actions());
        assert_eq!(menu["actions"].as_array().unwrap().len(), g.actions().len());
        let corp = crate::view::view(&g, Side::Corp, &[]);
        assert!(!corp.to_string().contains("aghora"));
        assert!(corp["actions"].as_array().unwrap().is_empty());
        g.apply(pick(target)).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Run, Runner));
        assert_eq!(g.run.as_ref().unwrap().credits, 0);
        assert_eq!(g.runner.credits, 0);
        if print == "ika" {
            assert_eq!(g.piece(source).unwrap().host, Some(target));
        } else {
            assert!(g.rig.iter().any(|p| p.uid == target));
        }
    }
}

#[test]
fn a_trashed_source_locks_in_the_maximum_printed_install_cost() {
    let mut g = table();
    let source = install(&mut g, "davinci");
    g.phase = Phase::Response;
    g.runner.credits = 0;
    g.piece_mut(source).unwrap().power = 2;
    g.runner.hand[0].id = id("corroder").unwrap();
    g.runner.hand[1].id = id("gordian_blade").unwrap();
    let child = g.runner.hand[0].uid;
    g.apply(ability(source)).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&pick(g.runner.hand[1].uid)));
    g.apply(pick(child)).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == child));
    assert!(!g.runner_state.free_install());
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn a_designated_server_tax_survives_replacing_the_only_ice() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let source = install(&mut g, "diwan");
    g.trigger(source, Event::Installed).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(Choice::Assign(Some("hq".into()))))
        .unwrap();
    g.corp.hand[0].id = id("enigma").unwrap();
    let uid = g.corp.hand[0].uid;
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.phase = Phase::Action;
    g.corp.clicks = 3;
    g.corp.credits = 0;
    let install = Action::Install {
        uid,
        server: Some("hq".into()),
        cost: 2,
    };
    assert!(!g.actions().contains(&install));
    g.corp.credits = 1;
    g.apply(install).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(ice)).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.server("hq").unwrap().ice[0].uid, uid);
}

#[test]
fn searching_for_distinct_titles_preserves_the_first_copy_until_both_answers_commit() {
    let mut g = table();
    for (index, p) in g.runner.deck.iter_mut().enumerate() {
        p.id = id(match index {
            0 | 1 => "imp",
            2 => "revolver",
            _ => "sure_gamble",
        })
        .unwrap();
    }
    let (first, duplicate, other) = (
        g.runner.deck[0].uid,
        g.runner.deck[1].uid,
        g.runner.deck[2].uid,
    );
    let source = play(&mut g, "asmund_pudlat");
    assert!(g.actions().contains(&pick(duplicate)));
    g.apply(pick(first)).unwrap();
    let g = restore(&g);
    assert_eq!(g.runner.deck[0].uid, first);
    assert!(!g.actions().contains(&pick(duplicate)));
    assert!(g.actions().contains(&pick(other)));
    assert!(!g.hosted.iter().any(|p| p.host == Some(source)));
    for take_second in [false, true] {
        let mut branch = restore(&g);
        branch
            .apply(if take_second {
                pick(other)
            } else {
                Action::Runner(Choice::Pass)
            })
            .unwrap();
        let chosen = branch
            .hosted
            .iter()
            .filter(|p| p.host == Some(source))
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        assert_eq!(
            chosen,
            if take_second {
                vec![first, other]
            } else {
                vec![first]
            }
        );
        assert!(branch.runner.deck.iter().any(|p| p.uid == duplicate));
    }
}

#[test]
fn a_missing_revealed_copy_cannot_be_replaced_with_a_new_one_on_resume() {
    let mut g = table();
    for piece in g.runner.deck.iter_mut().take(6) {
        piece.id = id("corroder").unwrap();
    }
    let first = g.runner.deck[0].uid;
    let later = g.runner.deck[5].uid;
    let source = play(&mut g, "customized_secretary");
    g.apply(pick(first)).unwrap();
    let mut g = restore(&g);
    g.runner.deck.swap(0, 5);
    assert!(!g.actions().contains(&pick(later)));
    assert!(g.apply(Action::Runner(Choice::Pass)).is_err());
    assert_eq!(g.runner.deck[5].uid, first);
    assert!(!g.hosted.iter().any(|p| p.host == Some(source)));
}

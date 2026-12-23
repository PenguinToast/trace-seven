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
    g.apply(Action::Runner(Choice::Reveal(virus))).unwrap();
    assert!(g.runner.hand.iter().any(|p| p.uid == virus));
    assert_eq!(g.revealed, [id("datasucker").unwrap()]);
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
    let host = install(&mut g, "leprechaun");
    let old = install(&mut g, "vamadeva");
    g.piece_mut(old).unwrap().host = Some(host);
    g.phase = Phase::Response;
    assert!(!g.actions().contains(&ability(old)));
    g.runner.hand[0].id = id("aghora").unwrap();
    let replacement = g.runner.hand[0].uid;
    g.apply(ability(old)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.credits, 12);
    assert!(!g.actions().contains(&pick(g.runner.hand[1].uid)));
    g.apply(pick(replacement)).unwrap();
    assert!(g.runner.hand.iter().any(|p| p.uid == old));
    assert_eq!(g.piece(replacement).unwrap().host, Some(host));
    assert_eq!((g.runner.credits, g.runner.clicks), (10, 4));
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
    assert!(!g.runner_state.free_install);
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

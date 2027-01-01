use crate::{
    Action, Side, id, run,
    test_support::{install, restore, table},
};

#[test]
fn active_score_modifier_counts_cards_and_leaves_before_its_own_trash_reward() {
    for (name, gain) in [("the_board", 2), ("reboot_the_board", 1)] {
        let mut g = table();
        let mut agenda = g.corp.hand.pop().unwrap();
        agenda.id = id("offworld_office").unwrap();
        agenda.faceup = true;
        let agenda_uid = agenda.uid;
        g.enter_score_area(agenda, Side::Runner, false).unwrap();
        assert_eq!(g.runner.points, 2);
        let board = install(&mut g, name);
        g.piece_mut(board).unwrap().rezzed = false;
        g.activate(board, 0).unwrap();
        assert_eq!(g.runner.points, 1);
        let mut g = restore(&g);
        let sources = |g: &crate::Game| {
            g.point_sources(Side::Runner)
                .map(|(p, amount)| (p.uid, amount))
                .collect::<Vec<_>>()
        };
        assert_eq!(sources(&g), [(agenda_uid, 2), (board, -1)]);
        g.trash_accessed(board).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.scored.len(), 2);
        assert_eq!(g.runner.points, 2 + gain);
        assert_eq!(sources(&g), [(agenda_uid, 2), (board, gain)]);
    }
}

#[test]
fn rez_targets_track_physical_copies_and_expire_individually() {
    let mut g = table();
    let target = install(&mut g, "daily_casts");
    let other = install(&mut g, "daily_casts");
    let source = install(&mut g, "malia_z0l0k4");
    g.piece_mut(source).unwrap().rezzed = false;
    g.rez(source, 0).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&Action::Select(other)));
    g.apply(Action::Select(target)).unwrap();
    let mut g = restore(&g);
    assert!(g.suppressed(target));
    assert!(!g.suppressed(other));
    g.derez(source).unwrap();
    assert!(!g.suppressed(target));
    g.rez(source, 0).unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(other)).unwrap();
    assert!(g.suppressed(other));
    assert!(!g.suppressed(target));
    g.trash_accessed(source).unwrap();
    assert!(!g.suppressed(other));
    assert!(g.rez_marks.is_empty());
}

#[test]
fn a_rig_trash_frees_memory_before_its_matched_reactions_resolve() {
    // engine/reactions.ts resolveReactions checks memory after matching the
    // trash batch. The cause remains committed across the mandatory choice.
    let mut g = table();
    g.runner.identity.id = id("whizzard_master_gamer").unwrap();
    let observer = install(&mut g, "storgotic_resonator");
    let ice = install(&mut g, "winchester");
    let console = install(&mut g, "grimoire");
    let programs: Vec<_> = (0..5).map(|_| install(&mut g, "corroder")).collect();
    assert_eq!(crate::runner::memory(&g), 5);
    assert_eq!(crate::runner::max_memory(&g), 6);
    g.begin_recording();
    g.trash_from_subroutine(console, ice).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.discard.last().unwrap().uid, console);
    assert_eq!(crate::runner::max_memory(&g), 4);
    assert_eq!(g.piece(observer).unwrap().power, 0);
    for uid in programs {
        let mut resumed = restore(&g);
        resumed.begin_recording();
        resumed
            .apply(Action::Runner(crate::runner::Choice::Trash(uid)))
            .unwrap();
        assert_eq!(resumed.runner.discard.last().unwrap().uid, uid);
        assert_eq!(crate::runner::memory(&resumed), 4);
        assert_eq!(resumed.piece(observer).unwrap().power, 1);
        resumed.settle().unwrap();
        assert_eq!(resumed.piece(observer).unwrap().power, 1);
    }
}

#[test]
fn a_nested_memory_trash_can_invalidate_a_single_matched_observer() {
    let mut g = table();
    let console = install(&mut g, "grimoire");
    let observer = install(&mut g, "reaver");
    let other = install(&mut g, "corroder");
    for _ in 0..3 {
        install(&mut g, "corroder");
    }
    let hand = g.runner.hand.len();
    g.trash_as_cost(console).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), hand);
    for (payment, draws) in [(observer, 0), (other, 1)] {
        let mut resumed = restore(&g);
        resumed
            .apply(Action::Runner(crate::runner::Choice::Trash(payment)))
            .unwrap();
        assert_eq!(crate::runner::memory(&resumed), 4);
        assert_eq!(resumed.runner.discard.last().unwrap().uid, payment);
        assert_eq!(resumed.runner.hand.len(), hand + draws);
    }
}

#[test]
fn revealing_and_trashing_one_copy_spends_the_first_faction_trash_once() {
    let mut g = table();
    g.runner.identity.id = id("whizzard_master_gamer").unwrap();
    let a = g.runner.hand[0].uid;
    let b = g.runner.hand[1].uid;
    for uid in [a, b] {
        g.piece_mut(uid).unwrap().id = id("liberated_account").unwrap();
    }
    let engine = install(&mut g, "storgotic_resonator");
    let watcher = install(&mut g, "vera_ivanovna_shuyskaya");
    g.trigger(watcher, crate::Event::AgendaScored).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&Action::Answer(true)));
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    let legal = g.actions();
    assert!(legal.contains(&Action::Select(a)));
    assert!(legal.contains(&Action::Select(b)));
    let offers = crate::view::view(&g, Side::Corp, &legal);
    let picks = offers["actions"].as_array().unwrap();
    assert_eq!(picks.len(), legal.len());
    assert!(picks.iter().all(|row| row.get("card").is_none()));
    assert_eq!(
        crate::view::view(&g, Side::Runner, &[])["actions"],
        serde_json::json!([])
    );
    g.apply(Action::Select(b)).unwrap();
    assert!(g.runner.hand.iter().any(|p| p.uid == a));
    assert!(g.runner.discard.iter().any(|p| p.uid == b));
    assert_eq!(g.piece(engine).unwrap().power, 1);
    g.trash_by(Side::Corp, a).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(engine).unwrap().power, 1);
}

#[test]
fn first_click_income_checks_the_server_of_the_originating_action() {
    let mut g = table();
    install(&mut g, "sundew");
    let before = g.corp.credits;
    let mut local = g.clone();
    local.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(local.corp.credits, before);
    let mut elsewhere = g.clone();
    elsewhere.apply(Action::Run("rd".into())).unwrap();
    assert_eq!(elsewhere.corp.credits, before + 2);
    g.apply(Action::Credit).unwrap();
    let mut g = restore(&g);
    for _ in 0..2 {
        if g.phase == crate::Phase::Action {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(g.corp.credits, before + 2);
}

#[test]
fn card_income_has_its_own_source_and_only_other_income_can_be_invested() {
    let mut g = table();
    let bank = install(&mut g, "nasx");
    let producer = install(&mut g, "sundew");
    let initial = g.corp.credits;
    g.begin_recording();
    g.card_gain(bank, Side::Corp, 1).unwrap();
    g.settle().unwrap();
    assert!(g.prompt.is_none());
    g.income_from(producer, 2).unwrap();
    let earned = g.activity().events.last().unwrap();
    assert!(matches!(earned.origin.cause, crate::activity::Cause::Card(s) if s.uid == producer));
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(2),
    ))
    .unwrap();
    assert_eq!(g.corp.credits, initial + 1);
    assert_eq!(g.piece(bank).unwrap().power, 2);
}

#[test]
fn hosted_agenda_keeps_a_single_facedown_slot_and_raises_the_hosts_trash_price() {
    let mut g = table();
    let host = install(&mut g, "full_immersion_recstudio");
    let initial = g.trash_cost(g.piece(host).unwrap()).unwrap();
    let secret = install(&mut g, "offworld_office");
    let p = g.piece_mut(secret).unwrap();
    p.rezzed = false;
    p.host = Some(host);
    assert_eq!(g.trash_cost(g.piece(host).unwrap()), Some(initial + 3));
    for side in [Side::Corp, Side::Runner] {
        let board = crate::view::view(&g, side, &[]);
        let site = board["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "hq")
            .unwrap();
        assert_eq!(site["root"].as_array().unwrap().len(), 1);
        let face = &site["root"][0]["hosted"][0];
        assert_eq!(face["hostedState"], "installed");
        let mut copies = Vec::new();
        crate::visibility::visit_slots(&g, side, |handle, zone, print, _| {
            if handle == g.piece(secret).unwrap().handle {
                copies.push((zone, print));
            }
        });
        assert_eq!(
            copies,
            [(
                "installed",
                (side == Side::Corp).then_some(g.piece(secret).unwrap().id)
            )]
        );
        if side == Side::Runner {
            assert_eq!(face["hostedSide"], "corp");
            assert!(face.get("id").is_none());
        } else {
            assert_eq!(face["id"], "offworld_office");
        }
    }
}

#[test]
fn ordered_trace_uses_the_triggering_agenda_after_reopening() {
    let mut g = table();
    let investigator = install(&mut g, "amani_senai");
    let mut agenda = g.corp.hand.pop().unwrap();
    agenda.id = id("offworld_office").unwrap();
    let subject = agenda.uid;
    g.enter_score_area(agenda, Side::Corp, false).unwrap();
    crate::corp_extra::score_reactions(&mut g, subject, None, true, false).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&Action::Select(investigator)));
    let mut g = restore(&g);
    g.apply(Action::Select(investigator)).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    let crate::Effect::Trace(bid) = g.prompt.unwrap().effect else {
        panic!("Expected agenda trace")
    };
    assert_eq!(bid.base, g.requirement(g.piece(subject).unwrap()));
}

#[test]
fn discounted_rez_notifies_only_other_cards_in_the_same_server() {
    let mut g = table();
    let grid = install(&mut g, "surat_city_grid");
    let other = install(&mut g, "ice_wall");
    let receiver = install(&mut g, "eli_1_0");
    g.piece_mut(grid).unwrap().rezzed = false;
    g.piece_mut(other).unwrap().rezzed = false;
    g.piece_mut(receiver).unwrap().rezzed = false;
    g.complete_rez(grid, 0).unwrap();
    g.settle().unwrap();
    assert!(g.prompt.is_none());
    g.complete_rez(other, 0).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let credits = g.corp.credits;
    g.apply(Action::Select(receiver)).unwrap();
    assert!(g.piece(receiver).unwrap().rezzed);
    assert_eq!(g.corp.credits, credits - 1);
}

#[test]
fn pavilion_counts_earlier_draws_only_during_the_runner_turn() {
    let mut g = table();
    let initial = g.runner.hand.len();
    g.draw(Side::Runner, 1).unwrap();
    let uid = install(&mut g, "genetics_pavilion");
    let mut g = restore(&g);
    g.draw(Side::Runner, 3).unwrap();
    assert_eq!(g.runner.hand.len(), initial + 2);
    assert!(!g.actions().contains(&Action::Draw));
    let mut corp_turn = g.clone();
    corp_turn.active = Side::Corp;
    corp_turn.draw(Side::Runner, 3).unwrap();
    assert_eq!(corp_turn.runner.hand.len(), initial + 5);
    g.trash(uid).unwrap();
    assert!(g.actions().contains(&Action::Draw));
}

#[test]
fn executive_agendas_require_access_but_not_rez_or_installation() {
    let mut g = table();
    let director = install(&mut g, "director_haas");
    assert_eq!(g.corp_clicks(), 4);
    g.trash(director).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp_clicks(), 3);
    assert!(g.runner.scored.is_empty());
    for (name, points) in [("chairman_hiro", 2), ("reboot_victoria_jenkins", 1)] {
        let p = &mut g.corp.hand[0];
        p.id = id(name).unwrap();
        let uid = p.uid;
        let before = g.runner.points;
        g.trash_accessed(uid).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.points, before + points);
        assert!(g.runner.scored.iter().any(|p| p.uid == uid));
        assert!(!g.corp.discard.iter().any(|p| p.uid == uid));
    }
}

#[test]
fn sandburg_uses_current_balance_for_all_rezzed_ice() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let base = run::strength(&g, ice).unwrap();
    let grid = install(&mut g, "sandburg");
    for (credits, extra) in [(9, 0), (10, 2), (14, 2), (15, 3), (5, 0), (20, 4)] {
        g.corp.credits = credits;
        assert_eq!(run::strength(&g, ice), Some(base + extra));
    }
    g.trash(grid).unwrap();
    assert_eq!(run::strength(&g, ice), Some(base));
}

#[test]
fn breach_income_survives_its_source_being_trashed_and_counts_actual_accesses() {
    use run::{Choice, Window};
    let mut g = table();
    let source = install(&mut g, "mwanza_city_grid");
    // Up to four cards could be accessed from HQ. Only one is present.
    g.corp.hand.truncate(1);
    let before = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.run
            .as_ref()
            .is_some_and(|r| r.phase == Window::SelectAccess)
        {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(Action::Encounter(Choice::Root(source))).unwrap();
    let trash = g
        .actions()
        .into_iter()
        .find(|action| matches!(action, Action::Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    assert_eq!(g.corp.credits, before);
    let mut g = restore(&g);
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    assert_eq!(g.corp.credits, before + 4);
}

#[test]
fn trashing_an_active_campaign_allows_recycling_after_a_save() {
    for active in [false, true] {
        let mut g = table();
        let uid = install(&mut g, "marilyn_campaign");
        if !active {
            g.derez_by(Side::Corp, uid).unwrap();
        }
        g.trash(uid).unwrap();
        g.settle().unwrap();
        assert_eq!(g.corp.discard.iter().any(|p| p.uid == uid), !active);
        assert_eq!(g.installed().any(|p| p.uid == uid), active);
        assert_eq!(g.actions().contains(&Action::Answer(true)), active);
        if active {
            assert_eq!(g.side, Side::Corp);
            let mut g = restore(&g);
            g.apply(Action::Answer(true)).unwrap();
            assert!(g.corp.deck.iter().any(|p| p.uid == uid));
            assert!(!g.corp.discard.iter().any(|p| p.uid == uid));
            assert!(!g.this_turn.added_archives);
        }
    }
}

#[test]
fn uniqueness_settles_hosted_loss_before_councilman_can_respond_to_the_new_copy() {
    let mut g = table();
    let old = install(&mut g, "worlds_plaza");
    let child = install(&mut g, "marilyn_campaign");
    g.piece_mut(child).unwrap().host = Some(old);
    let new = install(&mut g, "worlds_plaza");
    g.piece_mut(new).unwrap().rezzed = false;
    let observer = install(&mut g, "councilman");
    g.rez(new, 0).unwrap();
    g.settle().unwrap();
    assert_eq!(g.prompt.unwrap().source, child);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == old));
    assert!(g.corp.deck.iter().any(|p| p.uid == child));
    assert_eq!(g.prompt.unwrap().source, observer);
    g.apply(Action::Answer(true)).unwrap();
    assert!(!g.piece(new).unwrap().rezzed);
}

#[test]
fn a_hosted_campaign_redirects_only_its_own_loss_after_reopening() {
    for trash_host in [false, true] {
        let mut g = table();
        let host = install(&mut g, "worlds_plaza");
        let child = install(&mut g, "marilyn_campaign");
        g.piece_mut(child).unwrap().host = Some(host);
        let audrey = install(&mut g, "audrey_v2");
        let before = g.clone();
        let inventory = before.checked_inventory(&before);
        if trash_host {
            g.trash_accessed(host).unwrap();
        } else {
            g.return_to_hand(host).unwrap();
        }
        g.settle().unwrap();
        assert_eq!(g.prompt.unwrap().source, child);
        assert_eq!(g.installed().any(|p| p.uid == host), trash_host);
        assert!(!g.this_turn.added_archives);
        let mut g = restore(&g);
        assert_eq!(g.checked_inventory(&before), inventory);
        if !trash_host {
            let mut broken = g.clone();
            broken.queue = Default::default();
            assert!(std::panic::catch_unwind(|| broken.checked_inventory(&before)).is_err());
        }
        g.begin_recording();
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.checked_inventory(&before), inventory);
        assert_eq!(g.corp.discard.iter().any(|p| p.uid == host), trash_host);
        assert_eq!(g.corp.hand.iter().any(|p| p.uid == host), !trash_host);
        assert!(
            g.corp
                .deck
                .iter()
                .any(|p| p.uid == child && p.host.is_none())
        );
        assert_eq!(g.piece(audrey).unwrap().virus, i16::from(trash_host));
        assert!(g.activity().events.iter().any(
        |e| matches!(e.fact, crate::Occurrence::Trash { card, by: None, .. } if card.uid == child)
    ));
    }
}

#[test]
fn a_rezzed_trash_batch_pays_for_each_settled_copy_after_the_campaign_answer() {
    for (operation, credits, tags) in [
        ("liquidation", 6, 0),
        ("mutually_assured_destruction", 0, 2),
    ] {
        let mut g = table();
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.corp.clicks = 4;
        let campaign = install(&mut g, "marilyn_campaign");
        let other = install(&mut g, "ice_wall");
        let op = g.corp.hand[0].uid;
        g.corp.hand[0].id = id(operation).unwrap();
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == op))
            .unwrap();
        g.apply(play).unwrap();
        let paid = g.corp.credits;
        g.apply(Action::Select(campaign)).unwrap();
        g.apply(Action::Select(other)).unwrap();
        assert_eq!(g.prompt.unwrap().source, campaign);
        assert_eq!((g.corp.credits, g.runner.tags), (paid, 0));
        for shuffle in [false, true] {
            let mut fork = restore(&g);
            fork.apply(Action::Answer(shuffle)).unwrap();
            assert_eq!(fork.corp.deck.iter().any(|p| p.uid == campaign), shuffle);
            assert!(fork.corp.discard.iter().any(|p| p.uid == other));
            assert_eq!(
                (fork.corp.credits, fork.runner.tags),
                (paid + credits, tags)
            );
        }
    }
}

#[test]
fn simultaneous_campaign_interrupts_keep_both_targets_and_one_trash_batch() {
    let mut g = table();
    let first = install(&mut g, "marilyn_campaign");
    let second = install(&mut g, "marilyn_campaign");
    let grid = install(&mut g, "manegarm_skunkworks");
    let group = [first, grid, second];
    g.begin_recording();
    g.trash_corp_group(Side::Runner, group.to_vec(), false)
        .unwrap();
    g.settle().unwrap();
    assert_eq!(g.prompt.unwrap().source, first);
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, second);
    assert!(!g.this_turn.added_archives);
    assert!(group.iter().all(|&id| g.installed().any(|p| p.uid == id)));
    g.begin_recording();
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.corp.deck.iter().any(|p| p.uid == first));
    assert_eq!(
        g.corp.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [grid, second]
    );
    assert!(!g.has_trash_destination());
    let trash = g.activity().events.iter().find(|e| {
        matches!(e.fact, crate::Occurrence::Trash { card, by: Some(Side::Runner), .. } if card.uid == first)
    }).unwrap();
    assert!(g.activity().events.iter().any(|e| {
        matches!(
            e.fact,
            crate::Occurrence::Shuffled {
                side: Side::Corp,
                batch: Some(crate::ShuffleBatch::Discard(0))
            }
        ) && e.origin.cause.source().is_some_and(|s| s.uid == first)
            && e.parent == Some(trash.id)
    }));
}

#[test]
fn heap_lock_blocks_both_offers_and_direct_install_until_the_source_leaves_play() {
    let mut g = table();
    let uid = install(&mut g, "carmen");
    g.trash(uid).unwrap();
    g.settle().unwrap();
    assert!(crate::runner::heap_installable(&g, uid));
    let lock = install(&mut g, "blacklist");
    let mut g = restore(&g);
    assert!(crate::runner::heap_programs(&g).next().is_none());
    assert!(!crate::runner::heap_installable(&g, uid));
    assert!(crate::runner::install_heap_program(&mut g, uid).is_err());
    g.trash(lock).unwrap();
    g.settle().unwrap();
    assert!(crate::runner::heap_installable(&g, uid));
}

#[test]
fn search_sets_aside_only_the_revealed_operation_and_keeps_it_out_of_hq() {
    let mut g = table();
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.runner.tags = 1;
    g.corp.clicks = 3;
    let uid = install(&mut g, "lily_lockwell");
    g.corp.deck[0].id = id("marilyn_campaign").unwrap();
    let invalid = g.corp.deck[0].uid;
    let valid = g.corp.deck[2].uid;
    let before = g.corp.hand.len();
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.runner.tags, 0);
    assert!(!g.actions().contains(&Action::Select(invalid)));
    assert!(g.actions().contains(&Action::Select(valid)));
    let mut g = restore(&g);
    g.apply(Action::Select(valid)).unwrap();
    assert_eq!(g.corp.deck[0].uid, valid);
    assert_eq!(g.corp.hand.len(), before);
    assert_eq!(g.corp.clicks, 2);
}

#[test]
fn paid_lock_only_applies_to_the_attacked_server_and_exempts_icebreakers() {
    let mut g = table();
    let lock = install(&mut g, "navi_mumbai_city_grid");
    let filter = install(&mut g, "feedback_filter");
    let killer = install(&mut g, "carmen");
    let mut rd = g.clone();
    rd.apply(Action::Run("rd".into())).unwrap();
    assert!(!rd.paid_source_disabled(rd.piece(filter).unwrap()));
    g.apply(Action::Run("hq".into())).unwrap();
    let mut g = restore(&g);
    assert!(g.paid_source_disabled(g.piece(filter).unwrap()));
    assert!(!g.paid_source_disabled(g.piece(killer).unwrap()));
    g.trash(lock).unwrap();
    assert!(!g.paid_source_disabled(g.piece(filter).unwrap()));
}

#[test]
fn first_local_advance_excludes_placements_and_other_servers() {
    let mut g = table();
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.corp.clicks = 3;
    let source = install(&mut g, "oberth_protocol");
    let hq = install(&mut g, "ice_wall");
    let rd = install(&mut g, "ice_wall");
    let other = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(other);
    g.place_advancement(hq, 1).unwrap();
    g.complete_advance(rd).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(rd).unwrap().advancement, 1);
    assert_ne!(g.piece(source).unwrap().used, Some(g.serial));
    g.complete_advance(hq).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(hq).unwrap().advancement, 3);
    let mut g = restore(&g);
    g.complete_advance(hq).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(hq).unwrap().advancement, 4);
}

#[test]
fn private_look_retains_pile_owner_separate_from_the_viewer() {
    let mut g = table();
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.corp.clicks = 3;
    let uid = install(&mut g, "kala_ghoda_real_tv");
    let top = g.runner.deck[0].id;
    g.trigger(uid, crate::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.looks[Side::Corp as usize], [(Side::Runner, top)]);
    assert!(g.looks[Side::Runner as usize].is_empty());
    assert!(g.revealed.is_empty());
    assert_eq!(g.runner.deck[0].id, top);
}

#[test]
fn repeated_draw_filters_share_one_batch_and_cannot_return_a_previous_hq_card() {
    let mut g = table();
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.corp.clicks = 3;
    let first = install(&mut g, "daily_business_show");
    let second = install(&mut g, "daily_business_show");
    let previous = g.corp.hand[0].uid;
    let before = g.corp.hand.len();
    let targets: Vec<_> = g.corp.deck.iter().take(3).map(|p| p.uid).collect();
    g.draw(Side::Corp, 1).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.hand.len(), before + 3);
    // Both copies react to the same batch before choosing the returns.
    let sources = g.trigger_order();
    assert!(sources.contains(&first) && sources.contains(&second));
    let mut g = restore(&g);
    for source in [first, second] {
        let action = Action::Select(source);
        assert_eq!(g.ordered_event(&action), Some(crate::Event::FirstCorpDraw));
        assert_eq!(g.order_subject(&action), Some(g.corp.identity.uid));
        assert_eq!(crate::view::action(&g, &action)["trigger"], "draw");
    }
    g.apply(Action::Select(second)).unwrap();
    for uid in targets.iter().copied().take(2) {
        assert!(!g.actions().contains(&Action::Select(previous)));
        g = restore(&g);
        g.apply(Action::Select(uid)).unwrap();
        assert_eq!(g.corp.deck.last().unwrap().uid, uid);
    }
    assert_eq!(g.corp.hand.len(), before + 1);
    g.draw(Side::Corp, 1).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.hand.len(), before + 2);
    assert!(g.prompt.is_none());
}

#[test]
fn declining_an_optional_recycle_does_not_shuffle_rd() {
    let mut g = table();
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.corp.clicks = 3;
    let museum = install(&mut g, "museum_of_history");
    let card = g.corp.hand.pop().unwrap();
    g.discard_card(card);
    let deck: Vec<_> = g.corp.deck.iter().map(|p| p.uid).collect();
    g.trigger(museum, crate::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>(), deck);
    assert_eq!(g.corp.discard.len(), 1);
}

#[test]
fn drawn_ice_install_is_bound_to_the_drawn_copy_and_the_observing_server() {
    let mut g = table();
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.corp.clicks = 3;
    install(&mut g, "jinja_city_grid");
    let print = id("ice_wall").unwrap();
    let original = g.corp.hand[0].uid;
    g.corp.hand[0].id = print;
    let drawn = g.corp.deck[0].uid;
    g.corp.deck[0].id = print;
    g.draw(Side::Corp, 1).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&Action::Answer(true)));
    let mut g = restore(&g);
    let balance = g.corp.credits;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.credits, balance);
    assert!(g.corp.hand.iter().any(|p| p.uid == original));
    assert!(g.server("hq").unwrap().ice.iter().any(|p| p.uid == drawn));
}

#[test]
fn duplicate_event_surcharge_excludes_the_physical_copy_replayed_from_the_heap() {
    let mut g = table();
    let p = g.runner.hand.pop().unwrap();
    let cost = crate::runner::cost(&g, &p);
    g.runner.discard.push(p);
    let tax = install(&mut g, "student_loans");
    assert_eq!(crate::runner::cost(&g, &g.runner.discard[0]), cost);
    assert_eq!(crate::runner::cost(&g, &g.runner.hand[0]), cost + 2);
    g.derez(tax).unwrap();
    assert_eq!(crate::runner::cost(&g, &g.runner.hand[0]), cost);
}

#[test]
fn reserve_amount_is_rechecked_after_restore_and_only_selected_credits_leave_the_card() {
    use crate::corp_extra::orders::Choice;
    let mut g = table();
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.corp.clicks = 3;
    let uid = install(&mut g, "long_term_investment");
    let action = Action::Ability { uid, index: 0 };
    g.piece_mut(uid).unwrap().credits = 7;
    assert!(!g.actions().contains(&action));
    g.piece_mut(uid).unwrap().credits = 8;
    let pool = g.corp.credits;
    g.apply(action).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::CorpChoice(Choice::Amount(9))));
    g.apply(Action::CorpChoice(Choice::Amount(6))).unwrap();
    assert_eq!(g.piece(uid).unwrap().credits, 2);
    assert_eq!(g.corp.credits, pool + 6);
}

#[test]
fn interest_and_deposit_share_one_physical_card_but_can_be_ordered_separately() {
    for (pool, interest_first) in [(10, true), (10, false), (4, true), (4, false)] {
        let mut g = table();
        g.pool_version = pool;
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.corp.clicks = 3;
        g.corp.credits = 5;
        let source = install(&mut g, "c_i_fund");
        g.piece_mut(source).unwrap().credits = 3;
        g.corp_start_triggers().unwrap();
        g.settle().unwrap();
        let g = restore(&g);
        let part = |event| {
            g.actions()
                .into_iter()
                .find(|a| g.ordered_event(a) == Some(event))
                .unwrap()
        };
        let interest = part(crate::Event::FundInterest);
        let deposit = part(crate::Event::FundDeposit);
        let mut g = restore(&g);
        g.apply(if interest_first { interest } else { deposit })
            .unwrap();
        let mut g = restore(&g);
        assert!(!g.actions().contains(&Action::Deposit(4)));
        g.apply(Action::Deposit(3)).unwrap();
        assert_eq!(g.corp.credits, 2);
        assert_eq!(
            g.piece(source).unwrap().credits,
            if interest_first { 6 } else { 8 }
        );
    }
}

#[test]
fn an_exposure_reveals_either_copy_but_only_the_independent_installation_is_remembered() {
    let mut g = table();
    let host = install(&mut g, "reboot_consolidation");
    let hosted = install(&mut g, "reboot_public_support");
    let root = install(&mut g, "reboot_public_support");
    let print = g.piece(root).unwrap().id;
    g.piece_mut(hosted).unwrap().host = Some(host);
    for uid in [hosted, root] {
        g.piece_mut(uid).unwrap().rezzed = false;
        g.begin_recording();
        g.expose(uid).unwrap();
        g.settle().unwrap();
        assert!(g.activity().events.iter().any(|entry| matches!(
            &entry.fact,
            crate::Occurrence::Reveal { side: Side::Runner, ids, .. } if ids == &[print]
        )));
        assert_eq!(g.piece(uid).unwrap().runner_seen, uid == root);
    }

    let mut g = restore(&g);
    // A stale remembered mark from an old position must not turn a
    // hosted card into a separately trackable installation.
    for stale in [false, true] {
        g.piece_mut(hosted).unwrap().runner_seen = stale;
        let observation = g.observe(Side::Runner, &g.actions()).unwrap();
        let site = observation.servers.iter().find(|s| s.id == "hq").unwrap();
        assert_eq!(site.root[1].seen_id, Some(print));
        let child = &site.root[0].hosted[0];
        assert_eq!(child.uid, g.uid(hosted));
        assert_eq!((child.id, child.seen_id), (None, None));
        for side in [Side::Runner, Side::Corp] {
            let board = crate::view::view(&g, side, &[]);
            let site = board["servers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "hq")
                .unwrap();
            let child = &site["root"][0]["hosted"][0];
            assert!(child.get("seenId").is_none());
            if side == Side::Runner {
                assert!(child.get("id").is_none());
                assert_eq!(site["root"][1]["seenId"], print.name());
            } else {
                assert_eq!(child["id"], print.name());
            }
        }
    }
}

#[test]
fn prevented_exposure_never_discloses_the_print_or_pays_a_prediction_reward() {
    use crate::corp_extra::orders::Choice;
    for prevent in [true, false] {
        let mut g = table();
        let target = install(&mut g, "ice_wall");
        g.piece_mut(target).unwrap().rezzed = false;
        let guard = install(&mut g, "zaibatsu_loyalty");
        let reward = g.runner.identity.uid;
        let credits = g.runner.credits;
        g.attempt_exposure(target, crate::runner::Exposure::Reward(reward, 2))
            .unwrap();
        g.settle().unwrap();
        assert!(!g.piece(target).unwrap().runner_seen);
        let mut g = restore(&g);
        g.apply(if prevent {
            Action::CorpChoice(Choice::Amount(0))
        } else {
            Action::Answer(false)
        })
        .unwrap();
        assert_eq!(g.piece(target).unwrap().runner_seen, !prevent);
        assert_eq!(g.runner.credits, credits + if prevent { 0 } else { 2 });
        assert_eq!(g.corp.discard.iter().any(|p| p.uid == guard), prevent);
    }
}

#[test]
fn net_prevention_reduces_the_pending_batch_once_before_recording_damage() {
    let mut g = table();
    let guard = install(&mut g, "prana_condenser");
    let source = g.corp.identity.uid;
    let grip = g.runner.hand.len();
    let balance = g.corp.credits;
    g.damage_from(source, 2, trace7_cards::behavior::Damage::Net)
        .unwrap();
    g.settle().unwrap();
    assert_eq!(g.pending_net(), 2);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(guard).unwrap().power, 1);
    assert_eq!(g.corp.credits, balance + 3);
    assert_eq!(g.runner.hand.len(), grip - 1);
    assert_eq!(g.pending_net(), 0);
}

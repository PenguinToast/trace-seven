use super::*;
use crate::corp_extra::orders::Choice as CorpChoice;
use trace7_cards::orders::modes::ModeId;

// Elevation:202
#[test]
fn charm_offensive_can_trash_a_rezzed_matching_asset_or_ice_with_no_credits_left() {
    ruling!(
        [1190, 1191],
        "Charm Offensive trashes a rezzed copy for free, including ice"
    );
    for print in ["palisade", "nico_campaign"] {
        let mut b = fixture(Runner);
        let target = live(&mut b, print, "new");
        archived(&mut b, print);
        b.game.runner.credits = crate::id("charm_offensive").unwrap().card().cost.unwrap();
        cast(
            &mut b,
            "charm_offensive",
            &[Card(target), Print(print), Branch(true)],
        );
        assert_eq!(b.game.runner.credits, 0);
        assert!(has(&b.game.corp.discard, target));
    }
}

// Elevation:213
#[test]
fn scrounge_requires_an_affordable_install_at_memory_limit_then_can_bottom_its_replacement() {
    ruling!(
        [1192, 1193, 1194, 1195],
        "Scrounge installs when affordable even at full memory, then can bottom the newly trashed program"
    );
    for cash in [true, false] {
        let mut b = fixture(Runner);
        for _ in 0..4 {
            put(&mut b, "cleaver");
        }
        let program = discard(&mut b, "unity");
        b.game.runner.credits = if cash { 10 } else { 1 };
        launch(&mut b, "scrounge");
        until(
            &mut b,
            &[Print("cleaver"), Card(program), Branch(true)],
            |b| {
                if b.game
                    .actions()
                    .contains(&Action::Runner(Pick::Pick(program)))
                    && cash
                {
                    assert!(!b.game.actions().contains(&Action::Runner(Pick::Decline)));
                }
                done(b)
            },
        );
        assert_eq!(installed(&b, program), cash);
        assert_eq!(has(&b.game.runner.deck, program), !cash);
        assert_eq!(
            b.game.runner.deck.last().unwrap().id.name(),
            if cash { "cleaver" } else { "unity" }
        );
    }
}

// Elevation:227
#[test]
fn a_prevented_end_does_not_spend_shred_on_the_first_of_two_walls() {
    ruling!(
        [1197],
        "Banner prohibition leaves Shred available at the next ice"
    );
    let mut b = fixture(Runner);
    let banner = put(&mut b, "banner");
    live(&mut b, "palisade", "hq");
    live(&mut b, "palisade", "hq");
    let event = launch(&mut b, "shred");
    let mut questions = 0;
    for _ in 0..36 {
        if done(&b) {
            break;
        }
        if b.game.side == Corp && b.game.prompt.is_some_and(|p| p.source == event) {
            assert_eq!(b.game.runner_state.encounter_count, 2);
            questions += 1;
            exact(&mut b, Action::Answer(false));
        } else if b.game.runner_state.encounter_count == 1 {
            step(&mut b, &[Card(banner), Branch(true)]);
        } else {
            step(&mut b, &[Site("hq")]);
        }
    }
    assert_eq!(questions, 1);
    assert!(successful(&b, "hq"));
}

// Elevation:244
#[test]
fn cacophony_chooses_before_any_sabotage_without_a_preview_or_a_demolisher_payment() {
    ruling!(
        [1206, 1210],
        "Cacophony cannot inspect R&D first and Demolisher does not profit"
    );
    let mut b = fixture(Runner);
    let source = put(&mut b, "cacophony");
    put(&mut b, "demolisher");
    hand(&mut b, "hedge_fund");
    deck(&mut b, "palisade", 3);
    edit(&mut b, source).power = 2;
    runner::notify(&mut b.game, Event::RunnerActionPhaseEnded).unwrap();
    settle(&mut b);
    for _ in 0..64 {
        if done(&b) {
            break;
        }
        assert!(b.offers().iter().all(|a| a["id"] != "palisade"));
        assert!(b.game.corp.discard.is_empty());
        b.choose_index(0, None);
    }
    assert!(done(&b));
    assert_eq!((b.game.corp.discard.len(), b.game.runner.credits), (3, 20));
}

// Elevation:259
#[test]
fn kpi_shuffles_the_hq_card_before_a_distinct_install_mode() {
    ruling!(
        [1228],
        "KPI shuffles from HQ before choosing a distinct second mode"
    );
    let mut b = fixture(Corp);
    let shuffle = hand(&mut b, "hedge_fund");
    let drawn = top(&mut b, "palisade");
    launch(&mut b, "key_performance_indicators");
    assert_eq!(b.game.actions().len(), 4);
    let draw = Action::CorpChoice(CorpChoice::Mode(ModeId::DrawAndShuffle));
    exact(&mut b, draw.clone());
    assert!(has(&b.game.corp.hand, drawn));
    exact(&mut b, Action::Select(shuffle));
    assert!(has(&b.game.corp.deck, shuffle));
    assert!(!b.game.actions().contains(&draw));
    exact(
        &mut b,
        Action::CorpChoice(CorpChoice::Mode(ModeId::InstallIceForFree)),
    );
    complete(&mut b, &[Card(drawn), Site("hq")]);
    assert!(installed(&b, drawn));
}

// Elevation:275
#[test]
fn humanoid_can_play_petty_cash_during_the_first_action_but_never_afterwards() {
    ruling!(
        [1233, 1234],
        "Petty Cash remains playable during the first action on Humanoid Resources, never after an action"
    );
    let mut b = fixture(Corp);
    let source = live(&mut b, "humanoid_resources", "new");
    let op = hand(&mut b, "petty_cash");
    deck(&mut b, "hedge_fund", 4);
    ability(&mut b, source);
    complete(&mut b, &[Card(op), Branch(true)]);
    assert!(has(&b.game.corp.discard, op));
    assert_eq!(b.game.corp.credits, 26);
    let second = hand(&mut b, "petty_cash");
    assert!(b.game.acted && !playable(&b, second));
}

// Elevation:286
#[test]
fn archives_cash_is_removed_without_hitting_archives_and_counts_as_its_own_action() {
    ruling!(
        [1235, 1236],
        "Petty Cash played from Archives is removed directly and counts separately from playing an operation"
    );
    use crate::corp::history::Repeat;
    let mut b = fixture(Corp);
    let op = archived(&mut b, "petty_cash");
    live(&mut b, "wage_workers", "new");
    let next = hand(&mut b, "hedge_fund");
    grip(&mut b, "hedge_fund", 2);
    b.game.repeats = Some(Vec::new());
    b.game.added_archives = false;
    complete(&mut b, &[]);
    play(&mut b, op);
    complete(&mut b, &[]);
    assert!(!b.game.added_archives);
    assert!(has(&b.game.corp.removed, op));
    assert!(!has(&b.game.corp.resolving, op));
    play(&mut b, next);
    complete(&mut b, &[]);
    assert!(matches!(
        b.game.repeats.as_deref(),
        Some([Repeat::Archive(_), Repeat::Play])
    ));
}

// Elevation:300
#[test]
fn only_a_rezzed_mahkota_persists_to_increase_the_next_accessed_assets_trash_cost() {
    ruling!(
        [1239],
        "Only a rezzed Mahkota persists for the next asset access"
    );
    for active in [true, false] {
        let mut b = fixture(Runner);
        let asset = live(&mut b, "nico_campaign", "new");
        let remote = site(&b, asset);
        let base = b.game.trash_cost(piece(&b, asset)).unwrap();
        let grid = if active {
            live(&mut b, "mahkota_langit_grid", &remote)
        } else {
            install(&mut b, "mahkota_langit_grid", &remote)
        };
        complete(&mut b, &[]);
        b.run(&remote);
        until(&mut b, &[Card(grid), Access("trash")], |b| {
            has(&b.game.corp.discard, grid)
        });
        assert_eq!(
            b.game.trash_cost(piece(&b, asset)).unwrap(),
            base + if active { 2 } else { 0 }
        );
    }
}

// Elevation:312
#[test]
fn mahkota_replenishes_without_reopening_the_rez_window_before_start_triggers() {
    ruling!(
        [1240],
        "No rez window between Mahkota refill and Anthill’s start trigger"
    );
    let mut b = fixture(Corp);
    let bank = live(&mut b, "mahkota_langit_grid", "new");
    let remote = site(&b, bank);
    let contract = install(&mut b, "anthill_excavation_contract", &remote);
    deck(&mut b, "hedge_fund", 3);
    edit(&mut b, bank).credits = 0;
    b.game.corp.credits = 1;
    b.game.begin_turn(Corp).unwrap();
    settle(&mut b);
    until(&mut b, &[], |b| {
        if b.game.window() == Some("start-window") {
            assert!(
                !b.game
                    .actions()
                    .iter()
                    .any(|a| matches!(a,Action::Rez{uid,..}if *uid==contract))
            );
        }
        done(b)
    });
    assert_eq!(b.game.corp.hand.len(), 1);
    assert_eq!(piece(&b, bank).credits, 2);
    assert!(!piece(&b, contract).rezzed);
    let rez = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Rez{uid,..}if *uid==contract))
        .unwrap();
    exact(&mut b, rez);
    assert!(piece(&b, contract).rezzed);
    assert_eq!(piece(&b, contract).credits, 8);
}

use super::*;
use crate::{
    Phase, id,
    test_support::{install, restore, table},
};
use trace7_cards::orders::modes::ModeId;

mod grants;
mod operation_modes;
mod search;

fn corp() -> Game {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g
}

#[test]
fn reversed_groups_keep_the_chosen_half_and_resolve_only_that_group_after_restore() {
    use orders::Choice::{ChooseGroup, Partition};

    let mut g = corp();
    let pulse = agenda(&mut g, "reboot_psychomagnetic_pulse");
    let leech = install(&mut g, "leech");
    let cleaver = install(&mut g, "cleaver");
    g.phase = Phase::Response;
    g.apply(Action::Score(pulse)).unwrap();
    let check_trigger = |g: &Game| {
        assert_eq!(g.prompt.unwrap().event, Some(Event::Scored));
        for seat in [Corp, crate::Side::Runner] {
            let projection = crate::view::view(g, seat, &g.actions());
            assert_eq!(
                projection["reaction"]["source"],
                "reboot_psychomagnetic_pulse"
            );
        }
    };
    check_trigger(&g);
    // Only representatives containing the first clause belong to the signed menu.
    assert_eq!(g.actions().len(), 7);
    assert!(g.apply(Action::CorpChoice(Partition(4))).is_err());
    g.apply_reverse_groups(Action::CorpChoice(Partition(11)))
        .unwrap();
    check_trigger(&g);
    let mut g = restore(&g);
    check_trigger(&g);
    assert_eq!(g.side, crate::Side::Runner);
    assert_eq!(
        g.actions(),
        [
            Action::CorpChoice(ChooseGroup(4)),
            Action::CorpChoice(ChooseGroup(11))
        ]
    );
    let mut queued = restore(&g);
    queued.apply(Action::CorpChoice(ChooseGroup(11))).unwrap();
    check_trigger(&queued);
    let queued = restore(&queued);
    check_trigger(&queued);
    for program in [leech, cleaver] {
        assert!(queued.actions().contains(&Action::Select(program)));
    }
    let before = g.runner.hand.len();
    g.apply(Action::CorpChoice(ChooseGroup(4))).unwrap();
    assert_eq!(g.runner.hand.len(), before - 2);
}

#[test]
fn final_publicity_counter_wins_before_the_mandatory_draw() {
    let mut g = corp();
    let source = install(&mut g, "superdeep_borehole");
    g.trigger(source, crate::Event::Rezzed).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(source).unwrap().publicity, 6);
    g.piece_mut(source).unwrap().publicity = 1;
    g.corp.deck.clear();
    g.begin_turn(Corp).unwrap();
    g.apply(Action::Continue).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.bad_pub, 1);
    assert_eq!(g.piece(source).unwrap().publicity, 0);
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.reason.as_deref(), Some("superdeep_borehole"));
}

fn agenda(g: &mut Game, name: &str) -> Uid {
    let uid = install(g, name);
    let agenda = g.piece_mut(uid).unwrap();
    agenda.rezzed = false;
    agenda.advancement = agenda.id.card().advancement.unwrap();
    uid
}

fn play(g: &mut Game, name: &str) {
    let card = &mut g.corp.hand[0];
    card.id = id(name).unwrap();
    let action = Action::Play {
        uid: card.uid,
        cost: card.id.card().cost.unwrap_or_default(),
    };
    g.apply(action).unwrap();
}

#[test]
fn waiving_rez_costs_preserves_restrictions_but_paid_abilities_check_their_own_terms() {
    let mut g = corp();
    let toy = install(&mut g, "elizas_toybox");
    let judge = install(&mut g, "zealous_judge");
    g.piece_mut(judge).unwrap().rezzed = false;
    g.corp.credits = 0;
    let free = Action::Ability { uid: toy, index: 0 };
    assert!(g.rez_minimum(id("zealous_judge").unwrap(), 0).is_err());
    assert!(!g.actions().contains(&free));
    g.runner.tags = 1;
    g.apply(free).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(judge)).unwrap();
    assert!(g.piece(judge).unwrap().rezzed);
    assert_eq!(g.corp.credits, 0);
    // The tag is checked on rez only. The ability can issue the next first tag.
    g.runner.tags = 0;
    g.corp.clicks = 1;
    g.phase = Phase::Action;
    g.side = Corp;
    let tag = Action::Ability {
        uid: judge,
        index: 0,
    };
    assert!(!g.actions().contains(&tag));
    g.corp.credits = 1;
    g.apply(tag).unwrap();
    assert_eq!((g.corp.credits, g.corp.clicks, g.runner.tags), (0, 0, 1));
}

#[test]
fn sprint_restores_a_partially_chosen_pair_and_shuffles_once() {
    let mut g = corp();
    play(&mut g, "sprint");
    let before = g.random_index;
    assert_eq!(g.corp.hand.len(), 7);
    let (a, b) = (g.corp.hand[0].uid, g.corp.hand[1].uid);
    g.apply(Action::Select(a)).unwrap();
    let mut saved = restore(&g);
    assert_eq!(saved.corp.hand.len(), 7);
    assert_eq!(saved.random_index, before);
    assert!(saved.apply(Action::Select(a)).is_err());
    assert!(saved.apply(Action::Answer(false)).is_err());
    g.begin_recording();
    g.apply(Action::Select(b)).unwrap();
    saved.begin_recording();
    saved.apply(Action::Select(b)).unwrap();
    let moves = &saved.activity().events;
    assert_eq!(
        moves
            .iter()
            .filter(|entry| matches!(
                entry.fact,
                crate::Occurrence::Shuffled {
                    side: Corp,
                    batch: Some(crate::ShuffleBatch::Hand(2))
                }
            ))
            .count(),
        1
    );
    assert!(
        !moves
            .iter()
            .any(|entry| matches!(entry.fact, crate::Occurrence::HandToDeck(_)))
    );
    assert_eq!(saved.corp.hand.len(), 5);
    assert!(saved.random_index > before);
    assert_eq!(
        serde_json::to_value(&saved).unwrap(),
        serde_json::to_value(&g).unwrap()
    );
}

#[test]
fn tech_startup_trashes_itself_as_the_corp_before_searching() {
    let mut g = corp();
    let source = install(&mut g, "tech_startup");
    g.corp.deck[0].id = id("team_sponsorship").unwrap();
    let asset = g.corp.deck[0].uid;
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.activity().events.iter().any(|entry| matches!(
        entry.fact,
        crate::Occurrence::Trash { card, by: Some(Corp), faceup: true, .. } if card.uid == source
    )));
    assert!(!g.this_turn.trashed_corp);
    assert!(g.corp.discard.iter().any(|p| p.uid == source && p.faceup));
    assert!(g.actions().contains(&Action::Select(asset)));
}

#[test]
fn corporate_town_bypasses_protection_without_awarding_runner_trash_bonuses() {
    let mut g = corp();
    let source = install(&mut g, "corporate_town");
    let target = install(&mut g, "kati_jones");
    let protector = install(&mut g, "fall_guy");
    install(&mut g, "tech_trader");
    install(&mut g, "wasteland");
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let credits = g.runner.credits;
    g.begin_recording();
    g.apply(Action::Select(target)).unwrap();
    assert!(g.activity().events.iter().any(|entry| matches!(
        entry.fact,
        crate::Occurrence::Trash { card, by: Some(Corp), faceup: true, .. } if card.uid == target
    )));
    assert!(g.runner.discard.iter().any(|p| p.uid == target));
    assert!(g.rig.iter().any(|p| p.uid == protector));
    assert_ne!(g.runner_state.this_turn.trashed_own, Some(g.serial));
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.phase, Phase::Action);
}

#[test]
fn serum_can_recycle_the_just_trashed_hq_card() {
    let mut g = corp();
    let scored = agenda(&mut g, "longevity_serum");
    let uid = g.corp.hand[0].uid;
    g.phase = Phase::Response;
    g.apply(Action::Score(scored)).unwrap();
    g.apply(Action::Select(uid)).unwrap();
    assert!(g.corp.discard.is_empty());
    g.apply(Action::Answer(false)).unwrap();
    assert!(!g.corp.discard[0].faceup);
    assert!(g.actions().contains(&Action::Select(uid)));
    g.begin_recording();
    g.apply(Action::Select(uid)).unwrap();
    assert!(g.activity().events.iter().any(|entry| matches!(
        entry.fact,
        crate::Occurrence::Shuffled {
            side: Corp,
            batch: Some(crate::ShuffleBatch::Discard(1))
        }
    )));
    assert!(g.corp.deck.iter().any(|p| p.uid == uid));
    assert!(g.corp.discard.is_empty());
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn scoring_block_and_printed_damage_survive_the_extra_clicks() {
    let mut g = corp();
    let first = agenda(&mut g, "luminal_transubstantiation");
    let second = agenda(&mut g, "offworld_office");
    g.phase = Phase::Response;
    assert!(g.actions().contains(&Action::Score(second)));
    g.apply(Action::Score(first)).unwrap();
    assert_eq!(g.corp.clicks, 6);
    assert!(!g.actions().contains(&Action::Score(second)));
    g.combine().unwrap();
    play(&mut g, "neurospike");
    assert_eq!(g.runner.discard.len(), g.corp.points as usize);
    assert!(!g.actions().contains(&Action::Score(second)));
}

#[test]
fn search_excludes_agendas_and_reveals_only_the_selected_print() {
    let mut g = corp();
    install(&mut g, "malapert_data_vault");
    let scored = agenda(&mut g, "offworld_office");
    g.phase = Phase::Response;
    g.corp.deck[0].id = id("tomorrows_headline").unwrap();
    let secret = g.corp.deck[0].uid;
    let found = g.corp.deck[1].uid;
    let before = g.random_index;
    g.apply(Action::Score(scored)).unwrap();
    g.apply(Action::Select(scored)).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert!(!g.actions().contains(&Action::Select(secret)));
    g.apply(Action::Select(found)).unwrap();
    assert_eq!(g.revealed, vec![id("hedge_fund").unwrap()]);
    assert!(g.random_index > before);
    assert!(g.corp.hand.iter().any(|p| p.uid == found && !p.faceup));
    g.apply(Action::Continue).unwrap();
    assert!(g.revealed.is_empty());
}

#[test]
fn greenmail_pays_once_before_smart_search_and_keeps_manual_ordering() {
    for manual in [false, true] {
        let mut g = corp();
        g.manual_windows = [manual; 2];
        let search = install(&mut g, "malapert_data_vault");
        let scored = agenda(&mut g, "greenmail");
        let before = g.corp.credits;
        g.phase = Phase::Response;
        g.apply(Action::Score(scored)).unwrap();
        if manual {
            assert_eq!(g.corp.credits, before);
            assert_eq!(g.trigger_order(), [scored, search]);
            g.apply(Action::Select(scored)).unwrap();
        }
        assert_eq!(g.corp.credits, before + 2);
        assert_eq!(g.prompt.unwrap().source, search);
        let mut g = restore(&g);
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(g.corp.credits, before + 2);
        assert_eq!(g.phase, Phase::Response);
    }
}

#[test]
fn initial_agenda_counters_precede_smart_search_and_survive_manual_interruption() {
    for (print, initial) in [
        ("the_basalt_spire", 2),
        ("flower_sermon", 5),
        ("proprionegation", 1),
    ] {
        for manual in [false, true] {
            let mut g = corp();
            g.manual_windows = [manual; 2];
            let search = install(&mut g, "malapert_data_vault");
            let scored = agenda(&mut g, print);
            g.phase = Phase::Response;
            g.apply(Action::Score(scored)).unwrap();
            if manual {
                assert_eq!(g.trigger_order(), [scored, search]);
                g.apply(Action::Select(search)).unwrap();
            }
            assert_eq!(g.prompt.unwrap().source, search);
            assert_eq!(
                g.piece(scored).unwrap().agenda,
                if manual { 0 } else { initial }
            );
            let mut restored = restore(&g);
            restored.apply(Action::Answer(false)).unwrap();
            assert_eq!(restored.piece(scored).unwrap().agenda, initial);
            assert_eq!(restored.phase, Phase::Response);
        }
    }
}

fn steal_after_restore(g: &mut Game, print: &str, manual: bool) {
    g.corp.deck[0].id = id(print).unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    let steal = Action::Encounter(crate::run::Choice::Steal);
    for _ in 0..24 {
        if g.actions().contains(&steal) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.manual_windows = [manual; 2];
    *g = restore(g);
    g.apply(steal).unwrap();
}

#[test]
fn a_steal_orders_hermes_and_paladin_when_a_card_can_return_to_hq() {
    use crate::runner::Choice::{Order, Pick};
    for (print, points, manual, target) in [
        ("azef_protocol", 2, false, false),
        ("azef_protocol", 2, true, false),
        ("azef_protocol", 2, false, true),
        ("send_a_message", 3, false, false),
    ] {
        let mut g = table();
        let hermes = install(&mut g, "hermes");
        let paladin = install(&mut g, "paladin_poemu");
        let card = install(&mut g, "pad_campaign");
        g.piece_mut(card).unwrap().rezzed = !target;
        steal_after_restore(&mut g, print, manual);
        if manual || target {
            assert!(g.actions().contains(&Action::Runner(Order(hermes))));
            assert!(g.actions().contains(&Action::Runner(Order(paladin))));
            g = restore(&g);
            g.apply(Action::Runner(Order(hermes))).unwrap();
            if target && g.actions().contains(&Action::Runner(Pick(card))) {
                g.apply(Action::Runner(Pick(card))).unwrap();
            }
        }
        assert_eq!(g.corp.hand.iter().any(|p| p.uid == card), target);
        assert_eq!(g.piece(paladin).unwrap().credits, 1);
        assert_eq!(g.runner.points, points);
        assert!(g.run.is_none());
    }
}

#[test]
fn a_steal_grants_both_fixed_rewards_before_returning_to_the_runner() {
    use crate::runner::Choice::Order;
    for manual in [false, true] {
        let mut g = table();
        let power = install(&mut g, "cacophony");
        let credit = install(&mut g, "mystic_maemi");
        steal_after_restore(&mut g, "let_them_dream", manual);
        if manual {
            assert!(g.actions().contains(&Action::Runner(Order(power))));
            assert!(g.actions().contains(&Action::Runner(Order(credit))));
            g = restore(&g);
            g.apply(Action::Runner(Order(credit))).unwrap();
        }
        assert_eq!(g.piece(power).unwrap().power, 1);
        assert_eq!(g.piece(credit).unwrap().credits, 1);
        assert_eq!(g.runner.points, 1);
        assert!(g.run.is_none());
    }
}

fn grid_server(name: &str) -> (Game, Uid, Uid) {
    let mut g = corp();
    let grid = install(&mut g, "djupstad_grid");
    let scored = agenda(&mut g, name);
    let mut remote = crate::Server::new("remote1".into());
    remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
    g.servers.push(remote);
    g.next_remote = 2;
    (g, grid, scored)
}

#[test]
fn smart_scoring_pays_office_before_recovery_and_manual_keeps_the_order_choice() {
    for (manual, empty) in [(false, true), (false, false), (true, true)] {
        let mut g = corp();
        g.manual_windows = [manual; 2];
        g.corp.identity.id = id("haas_bioroid_precision_design").unwrap();
        let design = g.corp.identity.uid;
        let office = agenda(&mut g, "offworld_office");
        if !empty {
            g.corp.discard.push(g.corp.hand.pop().unwrap());
        }
        let credits = g.corp.credits;
        g.phase = Phase::Response;
        g.apply(Action::Score(office)).unwrap();
        if manual {
            assert_eq!(g.trigger_order(), &[office, design]);
            g.apply(Action::Select(design)).unwrap();
        }
        assert_eq!(g.corp.credits, credits + 7);
        if !empty {
            assert_eq!(g.prompt.unwrap().source, design);
            g.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(g.phase, Phase::Response);
    }
}

#[test]
fn fixed_power_precedes_recovery_after_a_saved_hub_draw_only_in_smart_ordering() {
    for print in ["the_red_room", "perfect_recall"] {
        for manual in [false, true] {
            let mut g = corp();
            g.manual_windows = [manual; 2];
            g.corp.identity.id = id("haas_bioroid_precision_design").unwrap();
            let design = g.corp.identity.uid;
            g.corp.discard.push(g.corp.hand.pop().unwrap());
            let power = install(&mut g, print);
            let hub = agenda(&mut g, "superconducting_hub");
            let hq = g.server_mut("hq").unwrap();
            let mut remote = crate::Server::new("remote1".into());
            if print == "perfect_recall" {
                remote.root = std::mem::take(&mut hq.root);
            } else {
                remote.root.push(hq.root.pop().unwrap());
            }
            g.servers.push(remote);
            g.next_remote = 2;
            g.phase = Phase::Response;
            g.apply(Action::Score(hub)).unwrap();
            // Draw and recovery are two independent choices. Both modes
            // must let the Corp choose the draw first.
            assert!(g.actions().contains(&Action::Select(design)));
            g.apply(Action::Select(hub)).unwrap();
            let mut after = restore(&g);
            after.apply(Action::Answer(true)).unwrap();
            assert_eq!(after.corp.hand.len(), g.corp.hand.len() + 2);
            if manual {
                assert_eq!(after.piece(power).unwrap().power, 0);
                assert!(after.actions().contains(&Action::Select(design)));
                after.apply(Action::Select(power)).unwrap();
            }
            assert_eq!(after.piece(power).unwrap().power, 1);
            assert_eq!(after.prompt.unwrap().source, design);
            let mut continued = restore(&after);
            continued.apply(Action::Answer(false)).unwrap();
            assert_eq!(continued.piece(power).unwrap().power, 1);
            assert_eq!(continued.phase, Phase::Response);
        }
    }
}

#[test]
fn deferred_recovery_can_gain_a_target_during_a_saved_score_order() {
    let (mut g, grid, serum) = grid_server("longevity_serum");
    g.manual_windows = [false; 2];
    g.corp.identity.id = id("haas_bioroid_precision_design").unwrap();
    let design = g.corp.identity.uid;
    let target = g.corp.hand[0].uid;
    g.phase = Phase::Response;
    let mut manual = g.clone();
    manual.manual_windows = [true; 2];
    manual.apply(Action::Score(serum)).unwrap();
    g.apply(Action::Score(serum)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.legal_actions(), manual.legal_actions());
    assert_eq!(g.trigger_order(), &[serum, design, grid]);
    // The identity is an eligible source, but currently has nothing to
    // recover. It can still be explicitly resolved before the other cards.
    assert!(!g.trigger_available(design, crate::Event::Scored));
    let mut unused = g.clone();
    unused.apply(Action::Select(design)).unwrap();
    assert_eq!(unused.trigger_order(), &[serum, grid]);
    g.apply(Action::Select(serum)).unwrap();
    g.apply(Action::Select(target)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.trigger_order(), &[design, grid]);
    assert!(g.trigger_available(design, crate::Event::Scored));
    g.apply(Action::Select(design)).unwrap();
    g.apply(Action::Select(target)).unwrap();
    assert!(g.corp.hand.iter().any(|p| p.uid == target));
    assert_eq!(g.runner.core, 1);
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn scoring_orders_the_grid_with_other_effects_and_restores_the_remaining_sources() {
    let (mut g, grid, salvo) = grid_server("salvo_testing");
    g.manual_windows = [false; 2];
    g.corp.identity.id = id("haas_bioroid_precision_design").unwrap();
    let identity = g.corp.identity.uid;
    g.corp.discard.push(g.corp.hand.pop().unwrap());
    g.piece_mut(grid).unwrap().rezzed = false;
    g.phase = Phase::Response;
    g.apply(Action::Rez { uid: grid, cost: 4 }).unwrap();
    g.apply(Action::Score(salvo)).unwrap();
    assert_eq!(g.trigger_order(), &[identity, grid, salvo]);
    let board = crate::view::view(&g, Corp, &g.actions());
    assert_eq!(board["actions"][1]["trigger"], "score");
    assert_eq!(board["actions"][1]["pickPurpose"], "order");
    g.apply(Action::Select(salvo)).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.core, 1);
    let mut g = restore(&g);
    assert_eq!(g.trigger_order(), &[identity, grid]);
    g.apply(Action::Select(grid)).unwrap();
    assert_eq!(g.runner.core, 2);
    assert_eq!(g.runner.hand.len(), 3);
    assert_eq!(g.prompt.unwrap().source, identity);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn replacing_a_region_removes_the_old_score_trigger_without_removing_the_agenda() {
    let (mut g, grid, scored) = grid_server("ontological_dependence");
    g.corp.hand[0].id = id("djupstad_grid").unwrap();
    let incoming = g.corp.hand[0].uid;
    g.apply(Action::Install {
        uid: incoming,
        server: Some("remote1".into()),
        cost: 0,
    })
    .unwrap();
    assert_eq!(g.actions(), [Action::Select(scored), Action::Answer(false)]);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == grid));
    g.apply(Action::Score(scored)).unwrap();
    assert_eq!(g.runner.core, 0);
}

#[test]
fn grid_only_damages_on_a_local_score_after_rez_and_before_the_point_goal() {
    let (mut g, grid, scored) = grid_server("ontological_dependence");
    g.phase = Phase::Response;
    g.runner.hand.clear();
    let mut other = g.clone();
    let moved = other.take(grid).unwrap();
    other.server_mut("hq").unwrap().root.push(moved);
    let mut hidden = g.clone();
    hidden.piece_mut(grid).unwrap().rezzed = false;
    let mut winning = g.clone();
    winning.corp.points = winning.goal - 1;
    let mut stolen = g.clone();
    stolen.steal(scored).unwrap();
    stolen.settle().unwrap();
    assert_eq!(stolen.runner.core, 0);
    for board in [&mut other, &mut hidden, &mut winning] {
        board.apply(Action::Score(scored)).unwrap();
        assert_eq!(board.runner.core, 0);
    }
    assert_eq!(winning.reason.as_deref(), Some("points"));
    g.apply(Action::Score(scored)).unwrap();
    assert_eq!(g.reason.as_deref(), Some("flatline"));
}

#[test]
fn removal_cost_keeps_the_source_out_of_recycle_options() {
    let mut g = corp();
    let uid = install(&mut g, "spin_doctor");
    let top = g.corp.hand.pop().unwrap();
    let target = top.uid;
    g.corp.discard.push(top);
    g.phase = Phase::Response;
    g.combine().unwrap();
    g.begin_recording();
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let removal = g
        .activity()
        .events
        .iter()
        .find(|event| {
            matches!(
                &event.fact, crate::Occurrence::Removed {
                    card, from: crate::Location::Installed(Some(_)), public: true, ..
                } if card.uid == uid
            )
        })
        .unwrap();
    assert_eq!(removal.origin.cause.source().unwrap().uid, uid);
    let mut g = restore(&g);
    assert_eq!(g.corp.removed[0].uid, uid);
    assert!(!g.actions().contains(&Action::Select(uid)));
    g.apply(Action::Select(target)).unwrap();
    assert!(g.corp.deck.iter().any(|p| p.uid == target));
    assert_eq!(g.corp.clicks, 3);
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn drago_spends_only_hosted_advancement_on_the_corps_turn() {
    use crate::priority::smart_stop;

    let mut g = corp();
    g.corp.identity.id = id("nbn_reality_plus").unwrap();
    g.corp.credits = 1;
    let uid = install(&mut g, "drago_ivanov");
    g.piece_mut(uid).unwrap().advancement = 3;
    g.apply(Action::Advance(uid)).unwrap();
    let tag = Action::Ability { uid, index: 0 };
    let menu = g.actions();
    assert!(menu.contains(&tag));
    assert!(!smart_stop(
        &g,
        Corp,
        crate::priority::PaidWindow::Start,
        &menu
    ));
    assert!(smart_stop(
        &g,
        Corp,
        crate::priority::PaidWindow::Response,
        &menu
    ));
    let offer = crate::view::action(&g, &tag);
    assert_eq!(
        offer["labelMessage"],
        serde_json::json!({"key":"{cost} · {effect}","args":{
            "cost":{"key":"Spend {0}","args":{"0":{"key":"{n} advancement counters","args":{"n":2}}}},
            "effect":{"key":"Give {0} tag","args":{"0":1}}
        }})
    );
    assert_eq!(offer["pickVerbMessage"]["key"], "Tag");
    assert_eq!(offer["terms"]["cue"], "tag");
    g.active = crate::Side::Runner;
    assert!(g.apply(tag.clone()).is_err());
    g.active = Corp;
    g.apply(tag.clone()).unwrap();
    assert_eq!(g.piece(uid).unwrap().advancement, 2);
    assert_eq!(g.runner.tags, 1);
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    g.apply(tag.clone()).unwrap();
    assert_eq!(g.piece(uid).unwrap().advancement, 0);
    assert_eq!(g.runner.tags, 2);
    assert_eq!((g.corp.credits, g.corp.clicks), (2, 2));
    assert!(g.prompt.is_none());
    assert!(g.apply(tag).is_err());
}

#[test]
fn first_tag_reaction_is_once_even_if_the_runner_removes_a_tag() {
    let mut g = corp();
    g.corp.identity.id = id("nbn_reality_plus").unwrap();
    g.tag(2).unwrap();
    g.settle().unwrap();
    let credits = g.corp.credits;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.credits, credits + 2);
    g.runner.tags = 0;
    g.tag(1).unwrap();
    g.settle().unwrap();
    assert!(g.prompt.is_none());
}

#[test]
fn dividends_finish_a_free_ice_install_before_turn_change() {
    let mut g = corp();
    let off = agenda(&mut g, "off_the_books");
    g.piece_mut(off).unwrap().advancement += 1;
    install(&mut g, "pharos");
    g.corp.deck[0].id = id("ballista").unwrap();
    let found = g.corp.deck[0].uid;
    g.phase = Phase::Response;
    g.corp.credits = 0;
    g.corp.clicks = 0;
    g.apply(Action::Score(off)).unwrap();
    assert_eq!(g.corp.scored[0].agenda, 1);
    g.combine().unwrap();
    g.apply(Action::EndTurn).unwrap();
    for _ in 0..2 {
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.active, Corp);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.scored[0].agenda, 0);
    g.apply(Action::Select(found)).unwrap();
    assert_eq!(g.revealed, [id("ballista").unwrap()]);
    g.apply(Action::Answer(true)).unwrap();
    g.apply(Action::Install {
        uid: found,
        server: Some("hq".into()),
        cost: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    assert_eq!(g.active, Corp);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.active, crate::Side::Runner);
    assert_eq!(g.phase, Phase::Start);
    assert_eq!(g.server("hq").unwrap().ice[1].uid, found);
    assert_eq!(g.corp.credits, 0);
}

#[test]
fn dividend_counts_excess_advancements_and_can_search_only_for_a_shuffle() {
    let mut g = corp();
    let uid = agenda(&mut g, "embedded_reporting");
    g.piece_mut(uid).unwrap().advancement += 2;
    g.phase = Phase::Response;
    g.apply(Action::Score(uid)).unwrap();
    assert_eq!(g.corp.scored[0].agenda, 4);
    g.phase = Phase::End;
    for _ in 0..2 {
        g.apply(Action::Continue).unwrap();
    }
    let before = g.random_index;
    g.apply(Action::Answer(true)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.random_index > before);
    assert!(g.revealed.is_empty());
    assert_eq!(g.corp.scored[0].agenda, 3);
    assert_eq!(g.active, crate::Side::Runner);
}

#[test]
fn expend_reveals_only_the_payment_and_placement_does_not_count_as_advance() {
    let mut g = corp();
    g.corp.identity.id = id("weyland_consortium_built_to_last").unwrap();
    g.corp.hand[0].id = id("tree_line").unwrap();
    let incoming = g.corp.hand[0].uid;
    let target = install(&mut g, "pharos");
    let before = g.corp.credits;
    g.apply(Action::Ability {
        uid: incoming,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.corp.clicks, 2);
    assert_eq!(g.revealed, [id("tree_line").unwrap()]);
    assert!(g.corp.discard.iter().any(|p| p.uid == incoming && p.faceup));
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.corp.credits, before - 1);
    assert_eq!(g.piece(target).unwrap().advancement, 3);
}

#[test]
fn tag_price_cannot_end_a_run_on_its_own_server() {
    let mut g = table();
    let uid = install(&mut g, "b_1001");
    g.tag(1).unwrap();
    let ability = Action::Ability { uid, index: 0 };
    let mut other = g.clone();
    for (board, site) in [(&mut g, "hq"), (&mut other, "rd")] {
        board.apply(Action::Run(site.into())).unwrap();
        board.apply(Action::Continue).unwrap();
    }
    assert!(!g.actions().contains(&ability));
    other.apply(ability).unwrap();
    assert_eq!(other.runner.tags, 0);
    assert!(other.run.is_none());
}

#[test]
fn dynamic_requirement_and_install_turn_restriction_apply_to_the_offer() {
    let mut g = corp();
    let discount = agenda(&mut g, "freedom_of_information");
    let delayed = agenda(&mut g, "vulnerability_audit");
    g.piece_mut(discount).unwrap().advancement -= 1;
    g.piece_mut(delayed).unwrap().installed = g.serial;
    g.phase = Phase::Response;
    let can_score = |g: &Game, uid| g.actions().contains(&Action::Score(uid));
    assert!(!can_score(&g, discount));
    assert!(!can_score(&g, delayed));
    g.tag(1).unwrap();
    assert!(can_score(&g, discount));
    g.serial += 1;
    assert!(can_score(&g, delayed));
}

#[test]
fn second_remote_is_free_and_only_that_install_cannot_score() {
    let mut g = corp();
    g.corp.identity.id = id("a_teia_ip_recovery").unwrap();
    g.corp.hand[0].id = id("la_costa_grid").unwrap();
    g.corp.hand[1].id = id("project_yagi_uda").unwrap();
    let (a, b) = (g.corp.hand[0].uid, g.corp.hand[1].uid);
    assert!(!g.actions().iter().any(|q|matches!(q,Action::Install{uid,server:Some(site),..} if *uid==a && crate::run::central(site))));
    g.apply(Action::Install {
        uid: a,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(b)).unwrap();
    assert_eq!(g.corp.clicks, 2);
    assert_eq!(g.servers.len(), 5);
    assert_eq!(g.servers[4].root[0].uid, b);
    g.piece_mut(b).unwrap().advancement = 4;
    assert!(!g.actions().contains(&Action::Score(b)));
    let mut installs = Vec::new();
    g.install_options(g.piece(a).unwrap(), &mut installs);
    assert_eq!(installs.len(), 2);
    g.begin_turn(crate::Side::Runner).unwrap();
    assert!(!g.cannot_score(b));
    g.begin_turn(Corp).unwrap();
    g.apply(Action::Score(b)).unwrap();
    assert_eq!(g.corp.scored[0].agenda, 1);
}

#[test]
fn swap_during_approach_rebinds_ice_and_offers_jack_out_without_a_second_install() {
    use crate::Side::Runner;
    let mut g = corp();
    let a = agenda(&mut g, "project_yagi_uda");
    g.piece_mut(a).unwrap().advancement = 4;
    g.phase = Phase::Response;
    g.apply(Action::Score(a)).unwrap();
    g.side = Runner;
    g.active = Runner;
    g.phase = Phase::Action;
    let old = install(&mut g, "palisade");
    g.corp.hand[0].id = id("anemone").unwrap();
    let next = g.corp.hand[0].uid;
    let before = g.uid(next);
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..8 {
        if g.window() == Some("approach-ice") && g.side == Corp {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let mut smart = restore(&g);
    smart.manual_windows[Corp as usize] = false;
    let mut multiple = smart.clone();
    multiple.corp.hand[1].id = id("ice_wall").unwrap();
    let other = multiple.corp.hand[1].uid;
    multiple
        .apply(Action::Ability { uid: a, index: 0 })
        .unwrap();
    assert_eq!(
        multiple.actions(),
        [Action::Select(next), Action::Select(other)]
    );
    let mut multiple = restore(&multiple);
    multiple.apply(Action::Select(other)).unwrap();
    assert_eq!(multiple.run.as_ref().unwrap().ice, Some(other));
    smart.apply(Action::Ability { uid: a, index: 0 }).unwrap();
    assert_eq!(smart.side, Runner);
    assert_eq!(smart.run.as_ref().unwrap().ice, Some(next));
    assert!(smart.actions().contains(&Action::Answer(true)));
    assert!(smart.actions().contains(&Action::Answer(false)));
    g.apply(Action::Ability { uid: a, index: 0 }).unwrap();
    assert_eq!(g.actions(), [Action::Select(old)]);
    g.apply(Action::Select(old)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(next)).unwrap();
    assert_eq!(g.run.as_ref().unwrap().ice, Some(next));
    assert_ne!(g.uid(next), before);
    assert_eq!(g.corp.scored[0].agenda, 0);
    assert!(g.corp.hand.iter().any(|p| p.uid == old && !p.rezzed));
    assert_eq!(g.side, Runner);
    let mut leave = restore(&g);
    leave.apply(Action::Answer(true)).unwrap();
    assert!(leave.run.is_none());
    g.apply(Action::Answer(false)).unwrap();
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Rez{uid,..} if *uid==next))
        .unwrap();
    g.apply(action).unwrap();
    g.apply(Action::Select(old)).unwrap();
    assert_eq!(g.runner.hand.len(), 3);
    assert!(!g.corp.discard.last().unwrap().faceup);
}

#[test]
fn income_draws_before_the_private_return_and_damage_is_capped() {
    use crate::{Side::Runner, view::view};
    let mut g = corp();
    g.runner.tags = 5;
    let first = g.corp.deck[0].uid;
    play(&mut g, "mindscaping");
    let offer = view(&g, Corp, &g.actions());
    assert_eq!(offer["promptMessage"]["key"], "Choose one effect");
    assert_eq!(
        offer["actions"][0]["mode"],
        "gain-4-credits-draw-2-return-1-to-r-d"
    );
    assert_eq!(
        offer["actions"][1]["mode"],
        "deal-net-damage-per-tag-up-to-3"
    );
    assert_eq!(
        offer["actions"][1]["labelMessage"],
        serde_json::json!({"key":"Deal {0} net damage","args":{"0":3}})
    );
    assert!(offer["actions"][1].get("terms").is_none());
    let mut damage = restore(&g);
    assert_eq!(view(&damage, Corp, &damage.actions()), offer);
    damage.apply(Action::Answer(false)).unwrap();
    assert_eq!(damage.runner.hand.len(), 2);
    let credits = g.corp.credits;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.credits, credits + 4);
    assert_eq!(g.corp.hand.len(), 6);
    let mut g = restore(&g);
    let menu = g.actions();
    let target = view(&g, Corp, &menu);
    assert!(target.get("focus").is_none());
    assert_eq!(target["actions"][0]["pickPurpose"], "returnToDeck");
    assert_eq!(target["actions"][0]["pickVerbMessage"]["key"], "Put on top");
    assert_eq!(view(&g, Runner, &menu)["actions"], serde_json::json!([]));
    g.apply(Action::Select(first)).unwrap();
    assert_eq!(g.corp.deck[0].uid, first);
    assert!(g.revealed.is_empty());
}

#[test]
fn first_interference_earns_power_and_top_install_resumes_before_the_reveal() {
    let mut g = corp();
    g.corp.identity.id = id("epiphany_analytica_nations_undivided").unwrap();
    g.runner.points = 2;
    let plaza = install(&mut g, "public_access_plaza");
    g.trash_by(crate::Side::Runner, plaza).unwrap();
    let other = install(&mut g, "nico_campaign");
    g.trash_by(crate::Side::Runner, other).unwrap();
    g.settle().unwrap();
    assert_eq!(g.trigger_order(), &[plaza, g.corp.identity.uid]);
    g.apply(Action::Select(g.corp.identity.uid)).unwrap();
    assert_eq!(g.corp.identity.power, 1);
    assert_eq!(g.runner.tags, 1);
    g.corp.deck[0].id = id("stoke_the_embers").unwrap();
    let target = g.corp.deck[0].uid;
    let start = g.corp.credits;
    g.apply(Action::Ability {
        uid: g.corp.identity.uid,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.looks[Corp as usize].len(), 3);
    assert!(g.revealed.is_empty());
    assert_eq!(g.corp.identity.power, 0);
    g.apply(Action::Select(target)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid: target,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    assert!(!g.this_turn.installed_hq);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.revealed, [id("stoke_the_embers").unwrap()]);
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.piece(target).unwrap().advancement, 1);
    assert_eq!(g.corp.credits, start + 2);
}

#[test]
fn rezzed_trash_reaction_checks_both_scores_when_resolving() {
    for (points, tags) in [(1, 0), (2, 1)] {
        let mut g = corp();
        let uid = install(&mut g, "public_access_plaza");
        g.trash_by(crate::Side::Runner, uid).unwrap();
        g.corp.points = points;
        let mut saved = restore(&g);
        saved.settle().unwrap();
        assert_eq!(saved.runner.tags, tags);
    }
}

#[test]
fn prediction_keeps_the_printed_order_and_looks_before_revealing() {
    use super::orders::Choice;
    let mut g = corp();
    let source = install(&mut g, "balanced_coverage");
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let predict = |kind| Action::CorpChoice(Choice::Predict(kind));
    let actions = g.actions();
    assert_eq!(actions[0], predict(Kind::Agenda));
    assert_eq!(actions[3], predict(Kind::Operation));
    assert_eq!(actions[9], predict(Kind::Identity));
    assert_eq!(actions[10], Action::Answer(false));
    assert!(g.looks[Corp as usize].is_empty());
    let top = g.corp.deck[0].id;
    g.apply(predict(Kind::Operation)).unwrap();
    assert_eq!(g.looks[Corp as usize], [(Corp, top)]);
    assert!(g.revealed.is_empty());
    let mut g = restore(&g);
    let before = g.corp.credits;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.revealed, [top]);
    assert_eq!(g.corp.credits, before + 2);
}

#[test]
fn distribution_resumes_with_the_next_counter_and_all_targets() {
    let mut g = corp();
    g.runner.tags = 2;
    let first = install(&mut g, "pharos");
    let second = install(&mut g, "pharos");
    play(&mut g, "shipment_from_vladisibirsk");
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    let menu = g.actions();
    let view = crate::view::view(&g, Corp, &menu);
    assert_eq!(
        view["promptMessage"],
        serde_json::json!({"key":"Place advancement counter {0} of 4","args":{"0":2}})
    );
    assert_eq!(
        view["pickHintMessage"]["key"],
        "You can split the counters or keep choosing the same card."
    );
    assert!(
        crate::view::view(&g, crate::Side::Runner, &menu)
            .get("pickHintMessage")
            .is_none()
    );
    for target in [first, second, first] {
        g.apply(Action::Select(target)).unwrap();
    }
    assert_eq!(g.piece(first).unwrap().advancement, 3);
    assert_eq!(g.piece(second).unwrap().advancement, 1);
}

#[test]
fn free_ice_quote_survives_destination_and_replacement_prompts() {
    let mut g = corp();
    let source = install(&mut g, "the_powers_that_be");
    install(&mut g, "palisade");
    g.corp.hand[0].id = id("tree_line").unwrap();
    let uid = g.corp.hand[0].uid;
    g.phase = Phase::Response;
    g.trigger(source, Event::AgendaScored).unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(uid)).unwrap();

    let mut g = restore(&g);
    let credits = g.corp.credits;
    g.apply(Action::Install {
        uid,
        server: Some("hq".into()),
        cost: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.credits, credits);
    assert_eq!(g.server("hq").unwrap().ice[1].uid, uid);
}

#[test]
fn warm_reception_prevents_scoring_only_its_own_install() {
    let mut g = corp();
    let source = install(&mut g, "warm_reception");
    g.corp.hand[0].id = id("offworld_office").unwrap();
    let uid = g.corp.hand[0].uid;
    g.phase = Phase::Response;
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(uid)).unwrap();
    assert!(!g.cannot_score(uid));
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    assert!(g.cannot_score(uid));
}

#[test]
fn an_empty_install_resumes_the_next_instruction_with_its_own_targets() {
    for partner in [false, true] {
        let mut g = corp();
        let source = install(&mut g, "warm_reception");
        let other = partner.then(|| install(&mut g, "nico_campaign"));
        for p in &mut g.corp.hand {
            p.id = id("hedge_fund").unwrap();
        }
        g.phase = Phase::Response;
        g.trigger(source, Event::TurnStarted).unwrap();
        g.settle().unwrap();
        if let Some(target) = other {
            assert_eq!(g.actions(), [Action::Select(target), Action::Answer(false)]);
            let mut resumed = restore(&g);
            resumed.apply(Action::Select(target)).unwrap();
            assert!(!resumed.piece(source).unwrap().rezzed);
            assert!(!resumed.piece(target).unwrap().rezzed);
        } else {
            assert!(g.prompt.is_none());
            assert!(g.piece(source).unwrap().rezzed);
            assert_eq!(g.phase, Phase::Response);
        }
    }
}

#[test]
fn warm_reception_checks_protection_after_the_install_even_on_resume() {
    let mut g = corp();
    let source = install(&mut g, "warm_reception");
    let target = install(&mut g, "nico_campaign");
    g.corp.hand[0].id = id("palisade").unwrap();
    let ice = g.corp.hand[0].uid;
    g.phase = Phase::Response;
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert!(decline.actions().contains(&Action::Select(target)));
    decline.apply(Action::Select(target)).unwrap();
    assert!(!decline.piece(source).unwrap().rezzed);
    assert!(!decline.piece(target).unwrap().rezzed);

    g.apply(Action::Select(ice)).unwrap();
    let mut resumed = restore(&g);
    resumed
        .apply(Action::Install {
            uid: ice,
            server: Some("hq".into()),
            cost: 0,
        })
        .unwrap();
    assert!(resumed.prompt.is_none());
    assert!(resumed.piece(source).unwrap().rezzed);
    assert!(resumed.piece(target).unwrap().rezzed);
}

#[test]
fn arranging_and_drawing_before_mandatory_draw_preserves_the_other_cards() {
    let mut g = corp();
    install(&mut g, "federal_fundraising");
    g.phase = Phase::Start;
    let top: Vec<_> = g.corp.deck.iter().take(4).map(|p| p.uid).collect();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    g.apply(Action::Select(top[2])).unwrap();
    let prefix = [top[2], top[0], top[1], top[3]];
    assert_eq!(std::array::from_fn(|i| g.corp.deck[i].uid), prefix);
    let mut g = restore(&g);
    assert_eq!(std::array::from_fn(|i| g.corp.deck[i].uid), prefix);
    let owner = crate::view::view(&g, Corp, &g.actions());
    assert_eq!(owner["actions"][0]["deckPosition"], 2);
    assert_eq!(owner["actions"][1]["deckPosition"], 3);
    let opponent = crate::view::view(&g, crate::Side::Runner, &[]);
    assert!(opponent.get("pickProgress").is_none());
    assert!(!opponent.to_string().contains(&g.uid(top[2])));
    assert!(!g.actions().contains(&Action::Select(top[2])));
    g.apply(Action::Select(top[0])).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.hand[5].uid, top[2]);
    assert_eq!(g.corp.hand[6].uid, top[0]);
    assert_eq!(g.corp.deck[0].uid, top[1]);
    assert_eq!(g.corp.deck[1].uid, top[3]);
}

#[test]
fn taking_credits_requotes_the_pool_and_restores_mode_and_amount_choices() {
    use super::orders::Choice;
    use crate::view::view;
    let mut g = corp();
    g.runner.tags = 6;
    g.runner.credits = 7;
    play(&mut g, "bigger_picture");
    let modes = view(&g, Corp, &g.actions());
    assert_eq!(modes["actions"][0]["mode"], "tag");
    assert_eq!(modes["actions"][1]["mode"], "take");
    assert_eq!(modes["actions"][1]["terms"]["detail"]["args"]["0"], 5);
    let mut tagged = restore(&g);
    assert_eq!(view(&tagged, Corp, &tagged.actions()), modes);
    tagged.apply(Action::Answer(true)).unwrap();
    assert_eq!(tagged.runner.tags, 7);

    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    let offer = view(&g, Corp, &g.actions());
    assert!(offer.get("focus").is_none());
    assert_eq!(
        offer["actions"][2]["labelMessage"],
        serde_json::json!({"key":"Remove {0} · take {1}₡","args":{"0":2,"1":7}})
    );
    assert_eq!(offer["actions"][2]["amountOffer"]["preferred"], true);
    assert!(offer["actions"][3].get("amountOffer").is_none());
    let mut g = restore(&g);
    assert_eq!(view(&g, Corp, &g.actions()), offer);
    let before = g.corp.credits;
    g.runner.credits = 3;
    g.begin_recording();
    g.apply(Action::CorpChoice(Choice::Amount(2))).unwrap();
    assert!(g.activity().events.first().is_some_and(|event| {
        matches!(
            event.fact,
            crate::Occurrence::Tags {
                by: Corp,
                delta: -2,
                purpose: None,
            }
        )
    }));
    assert!(g.this_turn.removed_tag);
    assert_eq!((g.runner.tags, g.runner.credits), (4, 0));
    assert_eq!(g.corp.credits, before + 3);
}

#[test]
fn tag_reactions_precede_the_transfer_and_its_gain_uses_the_actual_loss() {
    let mut g = corp();
    g.corp.identity.id = id("synapse_global_faster_than_thought").unwrap();
    g.corp.hand[1].id = id("tithe").unwrap();
    let ice = g.corp.hand[1].uid;
    g.runner.tags = 1;
    g.runner.credits = 5;
    play(&mut g, "bigger_picture");
    g.apply(Action::Answer(false)).unwrap();
    let pool = g.corp.credits;
    g.apply(Action::CorpChoice(orders::Choice::Amount(1)))
        .unwrap();
    assert!(g.actions().contains(&Action::Select(ice)));
    assert_eq!(g.runner.tags, 0);
    assert_eq!((g.corp.credits, g.runner.credits), (pool, 5));

    for balance in [0, 3, 7] {
        let mut branch = restore(&g);
        // Model a nested effect changing the pool while the install is open.
        branch.runner.credits = balance;
        branch.begin_recording();
        branch.apply(Action::Answer(false)).unwrap();
        let taken = balance.min(5);
        assert_eq!(branch.runner.credits, balance - taken);
        assert_eq!(branch.corp.credits, pool + taken);
        let credits = branch
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, crate::Occurrence::Credits(_)))
            .collect::<Vec<_>>();
        if taken > 0 {
            assert_eq!(credits.len(), 2);
            assert_eq!(credits[1].parent, Some(credits[0].id));
        } else {
            assert!(credits.is_empty());
        }
    }
}

#[test]
fn a_variable_tag_cost_can_interrupt_before_the_operation_is_played() {
    let mut g = corp();
    g.corp.identity.id = id("synapse_global_faster_than_thought").unwrap();
    g.corp.hand[1].id = id("tithe").unwrap();
    let ice = g.corp.hand[1].uid;
    g.runner.tags = 2;
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("offworld_office").unwrap();
    let target = agenda.uid;
    g.runner.points = 2;
    g.runner.scored.push(agenda);
    play(&mut g, "ip_enforcement");
    let before = g.corp.credits;
    g.apply(Action::CorpChoice(orders::Choice::Amount(2)))
        .unwrap();
    assert_eq!((g.corp.credits, g.runner.tags), (before - 2, 0));
    assert!(g.actions().contains(&Action::Select(ice)));
    assert!(!g.this_turn.operation_played);
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.this_turn.operation_played);
    assert!(g.actions().contains(&Action::Select(target)));
    assert_eq!(g.corp.credits, before - 2);
}

#[test]
fn recovering_a_stolen_agenda_spends_printed_points_then_checks_the_remaining_tags() {
    use super::orders::Choice;
    use crate::view::view;
    let mut g = corp();
    g.corp.identity.id = id("nebula_talent_management_making_stars").unwrap();
    g.corp.identity.face = 1;
    g.corp.credits = 8;
    g.runner.tags = 3;
    let mut p = g.corp.deck.pop().unwrap();
    p.id = id("offworld_office").unwrap();
    let uid = p.uid;
    g.runner.points = 2;
    g.runner.scored.push(p);
    let operation = g.corp.hand[0].uid;
    play(&mut g, "ip_enforcement");
    let mut g = restore(&g);
    assert_eq!(g.corp.clicks, 2, "choosing the price precedes play");
    assert_eq!(g.corp.hand[0].uid, operation);
    assert!(g.corp.resolving.is_empty());
    let opponent = view(&g, crate::Side::Runner, &g.actions());
    assert!(!opponent.to_string().contains("ip_enforcement"));
    let offer = view(&g, Corp, &g.actions());
    assert_eq!(
        offer["actions"][2]["amountOffer"],
        serde_json::json!({"value":2,"preferred":true,"pay":2})
    );
    assert_eq!(offer["actions"][2]["pickPurpose"], "recoverAgenda");
    assert!(offer.get("focus").is_none());
    let mut short = g.clone();
    short.corp.credits = 1;
    assert!(short.apply(Action::CorpChoice(Choice::Amount(2))).is_err());
    assert_eq!((short.corp.credits, short.runner.tags), (1, 3));
    let credits = g.corp.credits;
    g.begin_recording();
    g.apply(Action::CorpChoice(Choice::Amount(2))).unwrap();
    assert_eq!(
        g.corp.clicks, 3,
        "the play reaction precedes target selection"
    );
    assert!(g.activity().events.iter().any(|e| {
        matches!(
            e.fact,
            crate::Occurrence::Clicks {
                side: Corp,
                amount: 1,
                spent: false
            }
        ) && e
            .origin
            .cause
            .source()
            .is_some_and(|p| p.uid == g.corp.identity.uid)
    }));
    let mut g = restore(&g);
    assert_eq!(g.corp.credits, credits - 2);
    assert_eq!(g.runner.tags, 1);
    g.apply(Action::Select(uid)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    assert_eq!(
        g.corp.clicks, 3,
        "resuming the target cannot repeat the reward"
    );
    assert_eq!(g.runner.points, 0);
    assert!(g.runner.scored.is_empty());
    assert_eq!(g.piece(uid).unwrap().advancement, 1);
}

#[test]
fn third_basic_action_refunds_exactly_once_after_restoring() {
    let mut g = corp();
    g.this_turn.repeats = Some(Vec::new());
    install(&mut g, "wage_workers");
    for n in 1..=4 {
        if n != 1 {
            g.combine().unwrap();
        }
        g.apply(Action::Credit).unwrap();
        if n == 2 {
            g = restore(&g);
        }
        assert_eq!(g.corp.clicks, 3 + u8::from(n >= 3) - n);
    }
}

mod identities;

#[test]
fn distinct_choices_keep_the_original_limit_and_source_when_it_returns_to_hq() {
    use super::orders::Choice::{Done, Mode};
    use Action::CorpChoice;
    let mut g = corp();
    let source = install(&mut g, "wall_to_wall");
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&CorpChoice(Done)));
    assert!(!g.actions().contains(&CorpChoice(Mode(ModeId::Advance))));
    let credits = g.corp.credits;
    g.apply(CorpChoice(Mode(ModeId::Return))).unwrap();
    assert!(g.corp.hand.iter().any(|p| p.uid == source));
    let mut g = restore(&g);
    let opponent = crate::view::view(&g, crate::Side::Runner, &g.actions());
    assert_eq!(opponent["reaction"]["source"], "wall_to_wall");
    assert!(!opponent.to_string().contains(&g.uid(source)));
    assert!(!g.actions().contains(&CorpChoice(Mode(ModeId::Return))));
    g.apply(CorpChoice(Mode(ModeId::Gain))).unwrap();
    assert_eq!(g.corp.credits, credits + 1);
    assert_eq!(
        g.actions(),
        [CorpChoice(Mode(ModeId::Draw)), CorpChoice(Done)]
    );
    g.apply(CorpChoice(Done)).unwrap();
    assert!(g.prompt.is_none());

    let mut g = corp();
    let source = install(&mut g, "wall_to_wall");
    install(&mut g, "nico_campaign");
    install(&mut g, "diviner");
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&CorpChoice(Mode(ModeId::Advance))));
    assert!(!g.actions().contains(&CorpChoice(Done)));
    g.apply(CorpChoice(Mode(ModeId::Gain))).unwrap();
    assert!(g.prompt.is_none());
}

#[test]
fn agenda_damage_can_spend_power_only_for_the_first_agenda() {
    let mut g = table();
    let source = install(&mut g, "phat_gioan_baotixita");
    let first = agenda(&mut g, "offworld_office");
    let second = agenda(&mut g, "offworld_office");
    g.piece_mut(source).unwrap().power = 3;
    let grip = g.runner.hand.len();
    g.steal(first).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let spend = |n| Action::CorpChoice(super::orders::Choice::Amount(n));
    assert!(!g.actions().contains(&spend(3)));
    g.apply(spend(2)).unwrap();
    assert_eq!(g.runner.hand.len(), grip - 3);
    assert_eq!(g.piece(source).unwrap().power, 1);
    g.steal(second).unwrap();
    g.settle().unwrap();
    assert!(g.prompt.is_none());
    assert_eq!(g.runner.hand.len(), grip - 3);
}

#[test]
fn daily_quest_only_checks_runs_on_its_own_server_in_the_previous_turn() {
    use crate::Side::Runner;
    let mut g = corp();
    let source = install(&mut g, "daily_quest");
    let print = g.piece(source).unwrap().id;
    assert!(g.rez_minimum(print, 0).is_ok());
    g.active = Runner;
    assert!(g.rez_minimum(print, 0).is_err());
    g.this_turn.successful.push("hq".into());
    g.begin_turn(Corp).unwrap();
    let mut g = restore(&g);
    assert!(!g.matches_trigger(g.piece(source).unwrap(), Event::TurnStarted));
    g.begin_turn(Runner).unwrap();
    g.this_turn.successful.push("rd".into());
    g.begin_turn(Corp).unwrap();
    assert!(g.matches_trigger(g.piece(source).unwrap(), Event::TurnStarted));
}

#[test]
fn a_forced_free_rez_uses_the_same_saved_target_and_cost_in_both_modes() {
    let mut g = corp();
    let toy = install(&mut g, "elizas_toybox");
    let ice = install(&mut g, "palisade");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.corp.credits = 0;
    g.begin_recording();
    let action = Action::Ability { uid: toy, index: 0 };
    let mut smart = g.clone();
    smart.manual_windows = [false; 2];
    assert_eq!(g.actions(), smart.actions());
    smart.apply(action.clone()).unwrap();
    g.apply(action).unwrap();
    assert_eq!(g.actions(), [Action::Select(ice)]);
    let mut reviewed = restore(&g);
    reviewed.apply(Action::Select(ice)).unwrap();
    for result in [&smart, &reviewed] {
        assert!(result.piece(ice).unwrap().rezzed);
        assert_eq!((result.corp.credits, result.corp.clicks), (0, 0));
    }
    assert_eq!(smart.phase, reviewed.phase);
    assert_eq!(smart.side, reviewed.side);
}

#[test]
fn optional_archive_dividends_preserve_the_spend_even_without_a_target() {
    for manual in [false, true] {
        let mut g = corp();
        g.manual_windows = [manual; 2];
        let uid = agenda(&mut g, "project_ingatan");
        g.piece_mut(uid).unwrap().advancement += 1;
        install(&mut g, "mark_yale");
        g.phase = Phase::Response;
        g.apply(Action::Score(uid)).unwrap();
        g.phase = Phase::End;
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert!(g.corp.discard.is_empty());
        assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
        let mut decline = restore(&g);
        let credits = g.corp.credits;
        g.apply(Action::Answer(true)).unwrap();
        decline.apply(Action::Answer(false)).unwrap();
        assert_eq!(g.active, crate::Side::Runner);
        assert_eq!(decline.active, g.active);
        assert_eq!((g.corp.scored[0].agenda, g.corp.credits), (0, credits + 1));
        assert_eq!(
            (decline.corp.scored[0].agenda, decline.corp.credits),
            (1, credits)
        );
    }
}

#[test]
fn reconstruction_pays_before_selecting_the_amount_on_every_catalog() {
    for pool in [6, 7] {
        let mut g = corp();
        g.phase = Phase::Response;
        g.pool_version = pool;
        let uid = install(&mut g, "reconstruction_contract");
        let target = install(&mut g, "project_atlas");
        let activation = Action::Ability { uid, index: 0 };
        assert!(g.actions().contains(&activation));
        let offer = crate::view::action(&g, &activation);
        assert_eq!(
            offer["playWarningMessage"]["key"],
            "No advancement counters"
        );
        g.piece_mut(uid).unwrap().advancement = 3;
        g.apply(activation).unwrap();
        if g.actions().contains(&Action::Select(target)) {
            g.apply(Action::Select(target)).unwrap();
        }
        assert!(!g.installed().any(|p| p.uid == uid));
        let mut g = restore(&g);
        g.apply(Action::CorpChoice(orders::Choice::Amount(2)))
            .unwrap();
        assert_eq!(g.piece(target).unwrap().advancement, 2);
        assert_eq!(
            g.corp
                .discard
                .iter()
                .filter(|p| p.id == id("reconstruction_contract").unwrap())
                .count(),
            1
        );
        assert!(!g.installed().any(|p| p.uid == uid));
    }
}

#[test]
fn a_transfer_to_a_runner_card_is_charged_once_across_a_saved_target_prompt() {
    for pool in [6, 7] {
        let mut g = corp();
        g.phase = Phase::Response;
        g.pool_version = pool;
        let uid = install(&mut g, "mumbad_construction_co");
        let ice = install(&mut g, "ice_wall");
        let target = install(&mut g, "daily_casts");
        g.trigger(uid, Event::TurnStarted).unwrap();
        g.settle().unwrap();
        let before = g.corp.credits;
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.corp.credits, before - 2);
        let mut g = restore(&g);
        assert!(g.actions().contains(&Action::Select(ice)));
        assert!(g.actions().contains(&Action::Select(target)));
        g.apply(Action::Select(target)).unwrap();
        assert_eq!(g.corp.credits, before - 2);
        assert_eq!(g.piece(target).unwrap().advancement, 1);
        assert_eq!(g.piece(uid).unwrap().advancement, 0);
        assert_eq!(g.piece(ice).unwrap().advancement, 0);
    }
}

#[test]
fn a_transfer_without_a_counter_or_a_destination_still_costs_the_full_price() {
    for pool in [6, 7] {
        let mut g = corp();
        g.phase = Phase::Response;
        g.pool_version = pool;
        g.corp.credits = 5;
        let uid = install(&mut g, "mumbad_construction_co");
        let hidden = install(&mut g, "project_junebug");
        g.piece_mut(hidden).unwrap().rezzed = false;
        let activate = Action::Ability { uid, index: 0 };
        assert!(g.actions().contains(&activate));
        g.apply(activate.clone()).unwrap();
        assert_eq!(g.corp.credits, 3);
        assert_eq!(g.piece(uid).unwrap().advancement, 0);
        g.trigger(uid, Event::TurnStarted).unwrap();
        g.settle().unwrap();
        g.side = Corp;
        let offer = crate::view::action(&g, &activate);
        assert_eq!(offer["playWarningMessage"]["key"], "No target");
        g.apply(activate.clone()).unwrap();
        assert_eq!(g.corp.credits, 1);
        assert_eq!(g.piece(uid).unwrap().advancement, 1);
        assert_eq!(g.piece(hidden).unwrap().advancement, 0);
        g.corp.credits = 1;
        g.side = Corp;
        assert!(!g.actions().contains(&activate));
    }
}

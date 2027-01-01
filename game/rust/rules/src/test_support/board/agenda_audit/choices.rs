//! Negative and partial branches of the Corp's agenda instructions.
use super::super::{
    identity::{amount, discard, identity},
    roots::{edit, site},
};
use super::*;
use crate::{Event, corp_extra::orders::Choice};

fn pick(b: &mut Board, name: &str) {
    b.choose(|a| a["mode"] == name || a["server"] == name || a["id"] == name);
}

fn refuse(b: &mut Board) {
    let menu = b.game.actions();
    let index = menu.iter().position(|a| {
        matches!(
            a,
            Action::Answer(false)
                | Action::CorpChoice(
                    Choice::Decline
                        | Choice::Done
                        | Choice::SearchPile(None)
                        | Choice::Mode(trace7_cards::orders::modes::ModeId::Decline)
                )
        )
    });
    if let Some(index) = index {
        b.choose_index(index, None);
    } else {
        b.choose(|a| {
            a["mode"] == "decline"
                || a["mode"] == "done"
                || a["mode"] == "0"
                || a["mode"] == 0
                || a["answer"] == false
                || a["defaultDecline"] == true
        });
    }
}

#[test]
fn declining_score_searches_preserves_hq_archives_the_known_top_and_both_budgets() {
    for print in [
        "accelerated_beta_test",
        "architect_deployment_test",
        "bacterial_programming",
        "director_haas_pet_project",
        "eminent_domain",
        "graft",
        "hybrid_release",
        "kingmaking",
        "let_them_dream",
        "license_acquisition",
        "longevity_serum",
        "post_truth_dividend",
        "reeducation",
        "regenesis",
        "remote_enforcement",
        "successful_field_test",
        "superconducting_hub",
    ] {
        let mut b = board();
        let p = agenda(&mut b, print, "new");
        hand(&mut b, "hostile_takeover");
        hand(&mut b, "pad_campaign");
        for print in ["palisade", "hostile_takeover"] {
            let archived = discard(&mut b, print);
            edit(&mut b, archived).faceup = false;
        }
        let known = top(&mut b, "ice_wall");
        let before = piece(&b, known).handle;
        let grip = hand(&mut b, "diesel");
        let c = &b.game.corp;
        let (hq, archives, mut deck) = (ids(&c.hand), ids(&c.discard), ids(&c.deck));
        exact(&mut b, Action::Score(p));
        assert_ne!(b.game.phase, Phase::Action, "{print}");
        // Drawing zero can still leave an optional search or HQ selection.
        for _ in 0..3 {
            if b.game.phase != Phase::Choice {
                break;
            }
            refuse(&mut b);
        }
        let c = &b.game.corp;
        assert_eq!(ids(&c.scored), [p], "{print}");
        assert_eq!(ids(&c.hand), hq, "{print}");
        assert_eq!(ids(&c.discard), archives, "{print}");
        let mut after = ids(&c.deck);
        after.sort_unstable();
        deck.sort_unstable();
        assert_eq!(after, deck, "{print}");
        if print == "bacterial_programming" {
            assert_eq!((c.deck[0].uid, c.deck[0].handle), (known, before));
        }
        assert_eq!(b.game.corp_targets().count(), 0, "{print}");
        assert_eq!(ids(&b.game.runner.hand), [grip]);
        assert_eq!(c.credits, 30);
        assert_eq!(b.game.phase, Phase::Action, "{print}");
    }
}

#[test]
fn declining_with_eligible_targets_preserves_copies_sites_counters_and_damage() {
    for print in [
        "above_the_law",
        "bifrost_array",
        "elivagar_bifurcation",
        "genetic_resequencing",
        "helium_3_deposit",
        "kimberlite_field",
        "mandatory_seed_replacement",
        "next_wave_2",
        "priority_requisition",
        "research_grant",
        "send_a_message",
        "cyberdex_sandbox",
        "salvo_testing",
    ] {
        let mut b = board();
        let target = install(&mut b, "research_grant", "new");
        let wall = install(&mut b, "ice_wall", "hq");
        let bronze = live(&mut b, "next_bronze", "rd");
        let contact = install(&mut b, "kati_jones", "");
        let virus = install(&mut b, "datasucker", "");
        hold_agendas(&mut b, "hostile_takeover", 1, 0);
        let prior = b.game.corp.scored[0].uid;
        edit(&mut b, virus).virus = 2;
        edit(&mut b, bronze).power = 1;
        hand(&mut b, "diesel");
        let p = score(&mut b, print, 0);
        assert_ne!(b.game.phase, Phase::Action, "{print}");
        if print == "bifrost_array" {
            assert!(b.offers().iter().any(|a| {
                a["mode"] == "decline" && a["defaultDecline"] == true && a.get("answer").is_none()
            }));
        }
        refuse(&mut b);
        assert!(installed(&b, target));
        assert!(!piece(&b, wall).rezzed && piece(&b, bronze).rezzed);
        assert_eq!(site(&b, wall), "hq");
        assert_eq!(site(&b, bronze), "rd");
        assert_eq!(piece(&b, bronze).power, 1);
        assert_eq!(piece(&b, virus).virus, 2);
        assert!(installed(&b, contact));
        assert!(has(&b.game.corp.scored, p));
        assert_eq!(piece(&b, prior).agenda, 0);
        assert_eq!(b.game.corp.credits, 30);
        assert_eq!(b.game.runner.core, 0);
        assert_eq!(b.game.phase, Phase::Action, "{print}");
    }
}

#[test]
fn declining_an_optional_cost_retains_unconditional_income_and_existing_tags() {
    for print in [
        "brain_rewiring",
        "broad_daylight",
        "clone_retirement",
        "illicit_sales",
        "meteor_mining",
        "posted_bounty",
        "profiteering",
        "veterans_program",
    ] {
        let mut b = board();
        b.game.bad_pub = 1;
        b.game.runner.tags = 2;
        let card = hand(&mut b, "diesel");
        let p = score(&mut b, print, 0);
        assert_ne!(b.game.phase, Phase::Action, "{print}");
        if print == "meteor_mining" {
            exact(&mut b, Action::CorpChoice(Choice::Amount(1)));
        } else {
            refuse(&mut b);
        }
        assert_eq!(ids(&b.game.runner.hand), [card]);
        assert_eq!(b.game.runner.tags, 2);
        assert_eq!(b.game.bad_pub, 1);
        assert_eq!(
            b.game.corp.credits,
            if print == "illicit_sales" { 33 } else { 30 }
        );
        assert_eq!(piece(&b, p).agenda, i16::from(print == "broad_daylight"));
        assert!(has(&b.game.corp.scored, p));
    }
}

#[test]
fn skipping_a_search_preserves_handles_but_an_unsuccessful_search_shuffles() {
    for print in ["eminent_domain", "remote_enforcement"] {
        for accept in [true, false] {
            let mut b = board();
            let target = top(&mut b, "palisade");
            let handle = piece(&b, target).handle;
            score(&mut b, print, 0);
            if print == "eminent_domain" {
                boolean(&mut b, accept);
                if accept {
                    refuse(&mut b);
                }
            } else {
                pick(&mut b, if accept { "shuffle" } else { "decline" });
            }
            assert!(has(&b.game.corp.deck, target));
            assert_eq!(piece(&b, target).handle != handle, accept);
            assert_eq!(b.game.corp.credits, 30);
        }
    }
}

#[test]
fn remote_enforcement_quotes_the_install_and_archer_still_requires_a_forfeit() {
    let mut b = board();
    let inner = install(&mut b, "ice_wall", "new");
    let archer = top(&mut b, "archer");
    let server = site(&b, inner);
    let source = score(&mut b, "remote_enforcement", 0);
    choose(&mut b, archer);
    let offer = b
        .offers()
        .into_iter()
        .find(|a| a["server"] == server)
        .unwrap();
    assert_eq!(offer["installCost"], 1);
    pick(&mut b, &server);
    if b.game.phase == Phase::Replace {
        decline(&mut b);
    }
    boolean(&mut b, true);
    choose(&mut b, source);
    assert_eq!(site(&b, archer), server);
    assert!(piece(&b, archer).rezzed);
    assert_eq!(b.game.corp.credits, 29);
    assert!(!has(&b.game.corp.scored, source));
}

#[test]
fn shuffle_only_is_available_with_no_ice_at_all() {
    let mut b = board();
    let first = b.game.corp.deck[0].uid;
    let before = piece(&b, first).handle;
    score(&mut b, "remote_enforcement", 0);
    pick(&mut b, "shuffle");
    assert_ne!(piece(&b, first).handle, before);
    assert!(has(&b.game.corp.deck, first));
    assert_eq!(b.game.corp_targets().count(), 0);
}

#[test]
fn smart_score_order_uses_public_target_availability_without_inspecting_facedown_cards() {
    for print in ["regenesis", "hybrid_release", "elivagar_bifurcation"] {
        let cases = match print {
            "elivagar_bifurcation" => &[(None, false), (Some("pad_campaign"), false)][..],
            _ => &[
                (None, false),
                (Some("hostile_takeover"), false),
                (Some("pad_campaign"), false),
                (Some("hostile_takeover"), true),
            ][..],
        };
        for &(target, changed) in cases {
            let mut b = board();
            b.game.manual_windows[Corp as usize] = false;
            hand(&mut b, "sure_gamble");
            hold_agendas(&mut b, "salvo_testing", 1, 0);
            let observer = b.game.corp.scored[0].uid;
            if let Some(card) = target {
                if print == "elivagar_bifurcation" {
                    live(&mut b, card, "new");
                } else {
                    let archived = discard(&mut b, card);
                    edit(&mut b, archived).faceup = false;
                    b.game.this_turn.added_archives = changed;
                }
            }
            let agenda = score(&mut b, print, 0);
            if target.is_some() && !(print == "regenesis" && changed) {
                let order = b.game.trigger_order();
                assert!(
                    order.contains(&observer) && order.contains(&agenda),
                    "{print}"
                );
            } else {
                assert_eq!(b.game.prompt.unwrap().source, observer, "{print}");
                assert_eq!(
                    b.game.actions(),
                    [Action::Answer(true), Action::Answer(false)]
                );
            }
        }
    }
}

#[test]
fn dream_distinguishes_all_origins_and_destinations_when_revealing() {
    for zone in ["hq", "rd", "archives"] {
        for bottom in [false, true] {
            let mut b = board();
            b.game.manual_windows[Corp as usize] = false;
            let witness = b.game.corp.deck[0].uid;
            let handle = piece(&b, witness).handle;
            let add = match zone {
                "hq" => hand,
                "rd" => top,
                _ => discard,
            };
            let target = add(&mut b, "hostile_takeover");
            score(&mut b, "let_them_dream", 0);
            assert!(!super::targets::revealed(&b, "hostile_takeover"));
            pick(&mut b, zone);
            let mut public = super::targets::revealed(&b, "hostile_takeover");
            assert_eq!(public, zone != "rd");
            assert_eq!(
                b.game.actions().contains(&Action::Select(target)),
                zone == "rd"
            );
            if zone == "rd" {
                assert!(b.game.actions().contains(&Action::Answer(false)));
                exact(&mut b, Action::Select(target));
                public |= super::targets::revealed(&b, "hostile_takeover");
            }
            pick(&mut b, if bottom { "bottom" } else { "hq" });
            assert!(
                public || super::targets::revealed(&b, "hostile_takeover"),
                "{zone}"
            );
            assert_eq!(piece(&b, witness).handle != handle, zone == "rd");
            assert_eq!(b.game.corp.deck.last().unwrap().uid == target, bottom);
            assert_eq!(has(&b.game.corp.hand, target), !bottom);
            act(&mut b, Runner);
            let view = b.game.observe(Runner, &b.game.actions()).unwrap();
            let id = piece(&b, target).id;
            use crate::observation::HqChange;
            let changes: Vec<_> = view.hq_changes.recent.iter().map(|(_, c)| *c).collect();
            if zone == "hq" {
                let mut expected = vec![HqChange::Seen(id)];
                if bottom {
                    expected.push(HqChange::Left(id));
                }
                assert!(changes.ends_with(&expected));
            } else {
                assert!(!changes.contains(&HqChange::Left(id)));
            }
        }
    }
}

#[test]
fn mandatory_reveal_preserves_manual_review_and_never_guesses_a_private_target() {
    for zone in ["hq", "archives"] {
        let add = if zone == "hq" { hand } else { discard };
        for (manual, count) in [(false, 0), (false, 2), (true, 1)] {
            let mut b = board();
            b.game.manual_windows[Corp as usize] = manual;
            add(&mut b, "pad_campaign");
            let targets: Vec<_> = (0..count)
                .map(|_| add(&mut b, "hostile_takeover"))
                .collect();
            for p in &mut b.game.corp.discard {
                p.faceup = false;
            }
            score(&mut b, "let_them_dream", 0);
            pick(&mut b, zone);
            assert!(!super::targets::revealed(&b, "hostile_takeover"));
            assert!(!super::targets::revealed(&b, "pad_campaign"));
            if count == 0 {
                assert_eq!(b.game.phase, Phase::Action);
            } else {
                let actions = b.game.actions();
                assert_eq!(actions.len(), count);
                assert!(
                    targets
                        .iter()
                        .all(|&uid| actions.contains(&Action::Select(uid)))
                );
                exact(&mut b, Action::Select(targets[0]));
                assert!(super::targets::revealed(&b, "hostile_takeover"));
            }
        }
    }
}

#[test]
fn failing_to_find_an_eligible_agenda_shuffles_without_revealing() {
    let mut b = board();
    let uid = top(&mut b, "hostile_takeover");
    let before = piece(&b, uid).handle;
    score(&mut b, "let_them_dream", 0);
    pick(&mut b, "rd");
    pick(&mut b, "decline");
    assert_ne!(piece(&b, uid).handle, before);
    assert!(has(&b.game.corp.deck, uid));
    assert!(!super::targets::revealed(&b, "hostile_takeover"));
}

#[test]
fn top_ice_picker_sorts_by_print_and_retains_each_explicit_position() {
    let mut b = board();
    let eli = top(&mut b, "eli_1_0");
    let bronze = top(&mut b, "next_bronze");
    score(&mut b, "reboot_accelerated_beta_test", 0);
    boolean(&mut b, true);
    let b = b.reopen();
    assert_eq!(
        b.game.actions(),
        [
            Action::Select(eli),
            Action::Select(bronze),
            Action::Answer(false)
        ]
    );
    let choices = b.offers();
    assert_eq!(choices[0]["deckPosition"], 2);
    assert_eq!(choices[1]["deckPosition"], 1);
    assert_eq!(ids(&b.game.corp.deck[..2]), [bronze, eli]);
}

#[test]
fn inspecting_then_declining_trashes_exactly_the_beta_test_batch() {
    let mut b = board();
    top(&mut b, "ice_wall");
    top(&mut b, "enigma");
    let mut expected = ids(&b.game.corp.deck[..3]);
    score(&mut b, "accelerated_beta_test", 0);
    boolean(&mut b, true);
    decline(&mut b);
    let mut got = ids(&b.game.corp.discard);
    got.sort_unstable();
    expected.sort_unstable();
    assert_eq!(got, expected);
    assert_eq!(b.game.corp_targets().count(), 0);
}

#[test]
fn partial_publicity_gains_and_removals_are_independent_choices() {
    for n in [1, 2] {
        let mut b = board();
        score(&mut b, "profiteering", 0);
        amount(&mut b, n);
        assert_eq!(i16::from(b.game.bad_pub), n);
        assert_eq!(b.game.corp.credits, 30 + 5 * n);
        score(&mut b, "veterans_program", 0);
        amount(&mut b, 1);
        assert_eq!(i16::from(b.game.bad_pub), n - 1);
    }
}

#[test]
fn partial_kingmaking_draws_can_leave_the_agenda_in_hq() {
    for n in [1, 2] {
        let mut b = board();
        let prize = top(&mut b, "hostile_takeover");
        score(&mut b, "kingmaking", 0);
        let observed = b.game.observe(Corp, &b.game.actions()).unwrap();
        assert_eq!(
            observed
                .offers
                .iter()
                .filter_map(|o| o.mode.as_deref())
                .collect::<Vec<_>>(),
            ["0", "1", "2", "3"]
        );
        pick(&mut b, &n.to_string());
        decline(&mut b);
        assert_eq!(b.game.corp.hand.len(), n as usize);
        assert!(has(&b.game.corp.hand, prize));
        assert_eq!(b.game.corp.scored.len(), 1);
    }
}

#[test]
fn helium_and_bait_allow_partial_or_zero_counter_placement() {
    for n in [0, 1] {
        let mut b = board();
        let ice = install(&mut b, "ice_wall", "hq");
        let powered = live(&mut b, "cold_site_server", "hq");
        edit(&mut b, powered).power = 1;
        score(&mut b, "helium_3_deposit", 0);
        choose(&mut b, powered);
        amount(&mut b, n);
        assert_eq!(piece(&b, powered).power, 1 + n);
        top(&mut b, "award_bait");
        act(&mut b, Runner);
        b.run("rd");
        passes(&mut b);
        choose(&mut b, ice);
        amount(&mut b, n);
        assert_eq!(piece(&b, ice).advancement, n);
    }
}

#[test]
fn each_prediction_prohibits_only_its_matching_defender() {
    use trace7_cards::Class::{Barrier, CodeGate, Sentry};
    for (class, kind) in [
        (CodeGate, "code gate"),
        (Sentry, "sentry"),
        (Barrier, "barrier"),
    ] {
        let mut b = board();
        let ice = ["enigma", "neural_katana", "ice_wall"].map(|p| live(&mut b, p, "rd"));
        act(&mut b, Corp);
        let breaker = install(&mut b, "corroder", "");
        score(&mut b, "unorthodox_predictions", 0);
        exact(&mut b, Action::CorpChoice(Choice::Restrict(class)));
        act(&mut b, Runner);
        b.hold(Runner, "approach-ice");
        b.run("rd");
        for uid in ice {
            b.game.run.as_mut().unwrap().ice = Some(uid);
            assert_eq!(
                b.game.break_limits(breaker).total == 0,
                piece(&b, uid).id.card().has_subtype(kind)
            );
        }
    }
}

fn scored_event(b: &mut Board, event: Event) {
    b.game.begin_recording();
    b.game.scored_reactions(event, false).unwrap();
    b.game.settle().unwrap();
    b.present();
}

#[test]
fn voting_machine_can_pay_yale_even_if_no_click_can_be_lost() {
    for clicks in [0, 4] {
        let mut b = board();
        hold_agendas(&mut b, "voting_machine_initiative", 1, 3);
        live(&mut b, "mark_yale", "new");
        act(&mut b, Runner);
        b.game.runner.clicks = clicks;
        for yes in [false, true] {
            scored_event(&mut b, Event::OpponentTurnStarted);
            boolean(&mut b, yes);
            assert_eq!(b.game.corp.scored[0].agenda, 3 - i16::from(yes));
            assert_eq!(b.game.corp.credits, 30 + i16::from(yes));
            assert_eq!(b.game.runner.clicks, clicks.saturating_sub(u8::from(yes)));
            b.game.serial += 1;
        }
    }
}

#[test]
fn every_dividend_can_be_saved_with_a_legal_target() {
    for print in [
        "embedded_reporting",
        "off_the_books",
        "project_ingatan",
        "sericulture_expansion",
    ] {
        let mut b = board();
        hold_agendas(&mut b, print, 1, 1);
        let archived = discard(&mut b, "pad_campaign");
        let ice = install(&mut b, "ice_wall", "hq");
        let before = b.game.corp.deck[0].handle;
        scored_event(&mut b, Event::DiscardEnded);
        boolean(&mut b, false);
        assert_eq!(b.game.corp.scored[0].agenda, 1);
        assert_eq!(b.game.corp.deck[0].handle, before);
        assert!(has(&b.game.corp.discard, archived));
        assert_eq!(piece(&b, ice).advancement, 0);
        assert_eq!(b.game.corp.credits, 30);
    }
}

#[test]
fn reporting_may_spend_and_shuffle_without_publicly_naming_an_operation() {
    let mut b = board();
    hold_agendas(&mut b, "embedded_reporting", 1, 1);
    let uid = b.game.corp.deck[0].uid;
    let before = piece(&b, uid).handle;
    scored_event(&mut b, Event::DiscardEnded);
    boolean(&mut b, true);
    refuse(&mut b);
    assert_eq!(b.game.corp.scored[0].agenda, 0);
    assert_ne!(piece(&b, uid).handle, before);
    assert!(!super::targets::revealed(&b, "hedge_fund"));
}

#[test]
fn a_declined_reaction_keeps_the_stolen_agenda_and_the_archive_copy_in_place() {
    for (own, prize) in [
        ("divested_trust", "hostile_takeover"),
        ("hostile_takeover", "the_basalt_spire"),
    ] {
        let mut b = board();
        let archived = discard(&mut b, "ice_wall");
        hold_agendas(&mut b, own, 1, 0);
        let source = b.game.corp.scored[0].uid;
        let target = hand(&mut b, prize);
        act(&mut b, Runner);
        b.run("hq");
        passes(&mut b);
        b.choose(|a| a["access"] == "steal");
        assert_eq!(b.game.side, Corp);
        refuse(&mut b);
        assert!(has(&b.game.runner.scored, target));
        assert!(has(&b.game.corp.scored, source));
        assert!(has(&b.game.corp.discard, archived));
        assert_eq!(b.game.corp.credits, 30);
    }
}

#[test]
fn hades_can_pass_without_disclosing_the_eligible_card() {
    let mut b = board();
    let archived = discard(&mut b, "ice_wall");
    edit(&mut b, archived).faceup = false;
    hold_agendas(&mut b, "hades_fragment", 1, 0);
    scored_event(&mut b, Event::TurnStarted);
    refuse(&mut b);
    assert!(has(&b.game.corp.discard, archived));
    assert!(!piece(&b, archived).faceup);
    assert!(!super::targets::revealed(&b, "ice_wall"));
}

#[test]
fn stoke_the_embers_can_decline_its_archive_bonus_and_remain_secret() {
    let mut b = board();
    let uid = discard(&mut b, "stoke_the_embers");
    edit(&mut b, uid).faceup = false;
    b.game.install_corp(uid, "new".into(), 0).unwrap();
    b.game.settle().unwrap();
    refuse(&mut b);
    assert!(installed(&b, uid));
    assert_eq!(piece(&b, uid).advancement, 0);
    assert!(!piece(&b, uid).faceup);
    assert_eq!(b.game.corp.credits, 30);
    assert!(!super::targets::revealed(&b, "stoke_the_embers"));
}

#[test]
fn temporary_rez_can_choose_no_new_ice_and_still_derez_two_at_turn_end() {
    for spend in [false, true] {
        let mut b = board();
        hold_agendas(&mut b, "lightning_laboratory", 1, 1);
        let target = install(&mut b, "palisade", "rd");
        let [first, second, saved] =
            ["ice_wall", "enigma", "tollbooth"].map(|print| live(&mut b, print, "rd"));
        act(&mut b, Runner);
        b.hold(Runner, "approach-ice");
        b.run("rd");
        boolean(&mut b, spend);
        if spend {
            refuse(&mut b);
        }
        assert_eq!(b.game.corp.scored[0].agenda, i16::from(!spend));
        assert!(!piece(&b, target).rezzed);
        crate::run::finish(&mut b.game).unwrap();
        b.game.settle().unwrap();
        end(&mut b);
        if spend {
            choose(&mut b, first);
            choose(&mut b, second);
        }
        assert_eq!(piece(&b, first).rezzed, !spend);
        assert_eq!(piece(&b, second).rezzed, !spend);
        assert!(piece(&b, saved).rezzed);
    }
}

fn run_ability(b: &mut Board, print: &str) {
    hold_agendas(b, print, 1, 1);
    act(b, Runner);
    b.hold(Corp, "initiation");
    b.run("rd");
    super::super::roots::during(b, |a| a["id"] == print && a["kind"] == "ability");
}

#[test]
fn yagi_uda_can_allow_the_jack_out_without_using_labyrinthine_power() {
    let mut b = board();
    hold_agendas(&mut b, "labyrinthine_servers", 1, 0);
    b.game.corp.scored[0].power = 2;
    let wall = install(&mut b, "ice_wall", "rd");
    let next = hand(&mut b, "enigma");
    run_ability(&mut b, "project_yagi_uda");
    // Both singleton steps settle, but the Runner still chooses to jack out.
    assert_eq!(b.game.side, Runner);
    assert_eq!(site(&b, next), "rd");
    assert!(has(&b.game.corp.hand, wall));
    boolean(&mut b, true);
    boolean(&mut b, false);
    assert_eq!(site(&b, next), "rd");
    assert!(has(&b.game.corp.hand, wall));
    assert_eq!(b.game.corp.scored[1].agenda, 0);
    assert_eq!(b.game.corp.scored[0].power, 2);
    assert!(b.game.run.is_none());
}

#[test]
fn sisyphus_may_use_hq_even_if_funded_or_decline_the_repeat() {
    for accept in [false, true] {
        let mut b = board();
        let card = hand(&mut b, "ice_wall");
        hold_agendas(&mut b, "sisyphus_protocol", 1, 0);
        live(&mut b, "pop_up_window", "rd");
        act(&mut b, Runner);
        b.hold(Runner, "movement");
        b.run("rd");
        super::super::roots::during(&mut b, |a| a["mode"] == "pay" && a["creditCost"] == 1);
        super::super::roots::through(&mut b, |b| b.offers().iter().any(|a| a["mode"] == "trash"));
        let before = b.game.corp.credits;
        let encounters = b.game.run.as_ref().unwrap().run_effects().encounters;
        assert!(b.offers().iter().any(|a| a["mode"] == "pay"));
        pick(&mut b, if accept { "trash" } else { "decline" });
        if accept {
            if offered(&b, card) {
                choose(&mut b, card);
            }
            super::super::roots::during(&mut b, |a| a["mode"] == "pay" && a["creditCost"] == 1);
        }
        super::super::roots::through(&mut b, |b| {
            b.offers().iter().any(|a| a["kind"] == "jack-out")
        });
        assert_eq!(b.game.corp.credits, before + i16::from(accept));
        assert!(has(
            if accept {
                &b.game.corp.discard
            } else {
                &b.game.corp.hand
            },
            card
        ));
        assert_eq!(
            b.game.run.as_ref().unwrap().run_effects().encounters,
            encounters + u16::from(accept)
        );
    }
}

#[test]
fn standoff_pays_for_a_runner_decline_only() {
    for runner_declines in [false, true] {
        let mut b = board();
        let target = install(&mut b, "corroder", "");
        let wall = install(&mut b, "ice_wall", "hq");
        let grid = install(&mut b, "manta_grid", "hq");
        score(&mut b, "standoff", 0);
        if !runner_declines {
            choose(&mut b, target);
            assert_eq!(
                b.game.actions(),
                [
                    Action::Select(wall),
                    Action::Select(grid),
                    Action::Answer(false)
                ]
            );
        }
        refuse(&mut b);
        assert_eq!(installed(&b, target), runner_declines);
        assert_eq!(has(&b.game.runner.discard, target), !runner_declines);
        assert!(installed(&b, wall));
        assert!(installed(&b, grid));
        assert_eq!(b.game.corp.credits, if runner_declines { 35 } else { 30 });
        assert_eq!(b.game.corp.hand.len(), usize::from(runner_declines));
    }
}

#[test]
fn standoff_cancels_a_lone_spoilers_reaction_before_it_can_trash_from_rd() {
    let mut b = board();
    let observer = install(&mut b, "spoilers", "");
    install(&mut b, "ice_wall", "hq");
    let top = b.game.corp.deck[0].uid;
    score(&mut b, "standoff", 0);
    exact(&mut b, Action::Select(observer));
    refuse(&mut b);
    assert!(has(&b.game.runner.discard, observer));
    assert_eq!(b.game.corp.deck[0].uid, top);
}

#[test]
fn standoff_only_scores_the_fan_site_still_installed_after_the_trash() {
    // Keep a second target for the Runner's last decision. With Corroder,
    // Fan Site is the only pending Runner reaction to the score.
    for (remove, other, expanded) in [
        (true, "corroder", false),
        (false, "corroder", false),
        (true, "fan_site", false),
        (true, "corroder", true),
    ] {
        let mut b = board();
        if remove {
            identity(&mut b, "skorpios_defense_systems_persuasive_power");
        }
        let fan = install(&mut b, "fan_site", "");
        let kept = install(&mut b, other, "");
        let wall = install(&mut b, "ice_wall", "hq");
        let agenda = score(&mut b, "standoff", 0);
        if expanded {
            // A game saved by the previous server during Standoff already
            // has the single score observer's callback on the stack.
            use crate::effects::Task;
            let pending = b.game.queue.iter_mut().find(|t| {
                matches!(t, Task::RunnerTriggers(group) if group.len() == 1 && group[0].source == fan)
            }).unwrap();
            *pending = Task::Apply {
                owner: Runner,
                source: fan,
                subject: Some(agenda),
                event: Some(Event::Scored),
                sibling: None,
                effect: crate::Effect::Resolve(Event::Scored),
            };
        }
        exact(&mut b, Action::Select(fan));
        if remove {
            exact(&mut b, Action::Select(fan));
        }
        exact(&mut b, Action::Select(wall));
        assert_eq!(b.game.side, Runner);
        refuse(&mut b);

        assert!(has(&b.game.corp.discard, wall));
        assert_eq!(b.game.corp.credits, 35);
        assert_eq!(has(&b.game.runner.removed, fan), remove);
        assert_eq!(has(&b.game.runner.discard, fan), !remove);
        assert_eq!(b.game.runner.points, 0);
        if other == "fan_site" {
            assert_eq!(ids(&b.game.runner.scored), [kept]);
        } else {
            assert!(b.game.runner.scored.is_empty());
            assert!(installed(&b, kept));
        }
    }
}

#[test]
fn declining_the_run_start_benefit_preserves_the_ice_bank_and_run_success() {
    for print in ["advanced_concept_hopper", "stegodon_mk_iv"] {
        let mut b = board();
        hold_agendas(&mut b, print, 1, 0);
        let ice = live(&mut b, "ice_wall", "archives");
        act(&mut b, Runner);
        b.run("rd");
        refuse(&mut b);
        super::super::roots::finish(&mut b);
        assert!(piece(&b, ice).rezzed);
        assert!(b.game.corp.hand.is_empty());
        assert_eq!(b.game.corp.credits, 30);
        assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
    }
}

#[test]
fn declining_better_citizen_consumes_the_first_event_before_a_breaker_install() {
    super::claims::first_run_event(false);
}

#[test]
fn declining_extra_advancements_or_install_leaves_the_ice_and_hq_unchanged() {
    for print in [
        "new_construction",
        "hollywood_renovation",
        "puppet_master",
        "award_bait",
    ] {
        let mut b = board();
        let ice = install(&mut b, "ice_wall", "hq");
        let hq = hand(&mut b, "pad_campaign");
        if print == "puppet_master" {
            hold_agendas(&mut b, print, 1, 0);
            act(&mut b, Runner);
            b.run("rd");
            passes(&mut b);
        } else {
            let source = install(&mut b, print, "new");
            if print == "award_bait" {
                act(&mut b, Runner);
                b.run(&site(&b, source));
                passes(&mut b);
            } else {
                act(&mut b, Corp);
                exact(&mut b, Action::Advance(source));
            }
        }
        refuse(&mut b);
        assert!(has(&b.game.corp.hand, hq));
        assert_eq!(piece(&b, ice).advancement, 0);
    }
}

#[test]
fn canceling_a_partial_swap_does_not_consume_the_next_distinct_pair() {
    let mut b = board();
    let a = install(&mut b, "ice_wall", "rd");
    let x = live(&mut b, "palisade", "hq");
    let y = live(&mut b, "tollbooth", "archives");
    score(&mut b, "mandatory_seed_replacement", 0);
    choose(&mut b, a);
    refuse(&mut b);
    choose(&mut b, x);
    choose(&mut b, y);
    refuse(&mut b);
    assert_eq!([a, x, y].map(|uid| site(&b, uid)), ["rd", "archives", "hq"]);
    assert!(!piece(&b, a).rezzed && piece(&b, x).rezzed && piece(&b, y).rezzed);
}

#[test]
fn timely_installs_between_or_outside_two_ice_without_using_archives() {
    for slot in [1, 2] {
        super::claims::timely(false, slot);
    }
}

#[test]
fn armored_servers_charges_the_chosen_grip_copy() {
    let mut b = board();
    let paid = hand(&mut b, "diesel");
    let saved = hand(&mut b, "corroder");
    install(&mut b, "ice_wall", "rd");
    run_ability(&mut b, "armored_servers");
    super::super::roots::during(&mut b, |a| a["kind"] == "jack-out");
    choose(&mut b, paid);
    assert!(b.game.run.is_none());
    assert_eq!(ids(&b.game.runner.hand), [saved]);
    assert!(has(&b.game.runner.discard, paid));
}

#[test]
fn matching_bids_prevent_corp_hq_selection_and_still_consume_the_first_run() {
    let mut b = board();
    hold_agendas(&mut b, "dedicated_neural_net", 1, 0);
    hand(&mut b, "hedge_fund");
    hand(&mut b, "hedge_fund");
    act(&mut b, Runner);
    for first in [true, false] {
        b.run("hq");
        if first {
            passes(&mut b);
            bids(&mut b, 2, 2);
        }
        super::super::roots::through(&mut b, |b| {
            assert!(
                b.game
                    .run
                    .as_ref()
                    .is_none_or(|r| r.run_effects().hq_selector.is_none())
            );
            assert!(
                b.game
                    .actions()
                    .iter()
                    .all(|a| !matches!(a, Action::Bid(_)))
            );
            b.game.run.is_none()
        });
        assert_eq!(b.game.runner.credits, 28);
        assert_eq!(b.game.corp.credits, 28);
    }
}

#[test]
fn declining_rewiring_differs_from_paying_zero_and_drawing() {
    for pay in [false, true] {
        let mut b = board();
        let old = hand(&mut b, "diesel");
        let drawn = top(&mut b, "sure_gamble");
        score(&mut b, "brain_rewiring", 0);
        if pay {
            amount(&mut b, 0);
        } else {
            refuse(&mut b);
        }
        assert_eq!(b.game.corp.credits, 30);
        assert!(has(&b.game.runner.hand, old));
        assert!(has(
            if pay {
                &b.game.runner.hand
            } else {
                &b.game.runner.deck
            },
            drawn
        ));
    }
}

fn decline_on_access(b: &mut Board, print: &str) {
    let prize = top(b, print);
    act(b, Runner);
    b.run("rd");
    passes(b);
    refuse(b);
    passes(b);
    b.choose(|a| a["access"] == "steal");
    assert!(has(&b.game.runner.scored, prize));
}

#[test]
fn declining_counters_skips_the_amount_prompt_even_with_eligible_targets() {
    let mut b = board();
    let armor = super::super::roots::install(&mut b, "plascrete_carapace", "");
    let ice = install(&mut b, "ice_wall", "hq");
    score(&mut b, "helium_3_deposit", 0);
    refuse(&mut b);
    assert_eq!(piece(&b, armor).power, 4);
    decline_on_access(&mut b, "award_bait");
    assert_eq!(piece(&b, ice).advancement, 0);
}

#[test]
fn no_income_for_a_declined_palooza_on_theft() {
    let mut b = board();
    decline_on_access(&mut b, "explode_a_palooza");
    assert_eq!(b.game.corp.credits, 30);
}

#[test]
fn lotus_haze_moves_a_rezzed_region_only_to_region_free_destinations() {
    for (destination, manual) in [("remote1", false), ("remote3", true), ("archives", false)] {
        let mut b = board();
        hold_agendas(&mut b, "lotus_haze", 1, 3);
        let grid = live(&mut b, "crisium_grid", "hq");
        install(&mut b, "crisium_grid", "rd");
        for print in ["pad_campaign", "la_costa_grid", "nico_campaign"] {
            install(&mut b, print, "new");
        }
        act(&mut b, Corp);
        let source = b.game.corp.scored[0].uid;
        b.game.manual_windows[Corp as usize] = manual;
        choose(&mut b, source);
        assert_eq!(b.game.actions().contains(&Action::Select(grid)), manual);
        if manual {
            choose(&mut b, grid);
        }
        assert!(
            b.game
                .actions()
                .iter()
                .all(|action| matches!(action, Action::CorpChoice(Choice::MoveTo(_))))
        );
        assert!(!b.offers().iter().any(|a| {
            ["rd", "remote2"]
                .iter()
                .any(|&site| a["server"] == site || a["mode"] == site)
        }));
        pick(&mut b, destination);
        assert_eq!(site(&b, grid), destination);
        assert!(piece(&b, grid).rezzed);
        assert_eq!(piece(&b, source).agenda, 2);
    }
}

#[test]
fn next_big_thing_may_keep_the_four_draws_in_order() {
    let mut b = board();
    hold_agendas(&mut b, "next_big_thing", 1, 1);
    let expected = ids(&b.game.corp.deck[..4]);
    let source = b.game.corp.scored[0].uid;
    choose(&mut b, source);
    refuse(&mut b);
    assert_eq!(piece(&b, source).agenda, 0);
    assert_eq!(b.game.corp.clicks, 3);
    assert_eq!(ids(&b.game.corp.hand), expected);
}

#[test]
fn a_dividend_search_hides_rd_order_and_keeps_duplicate_targets_distinct() {
    let mut b = board();
    hold_agendas(&mut b, "off_the_books", 1, 1);
    b.game.corp.deck.clear();
    let first = top(&mut b, "above_the_law");
    let inner = top(&mut b, "afshar");
    let last = top(&mut b, "envelopment");
    let outer = top(&mut b, "afshar");
    act(&mut b, Corp);
    scored_event(&mut b, Event::DiscardEnded);
    boolean(&mut b, true);
    let mut b = b.reopen();
    assert_eq!(
        b.game.actions(),
        [first, outer, inner, last].map(Action::Select)
    );
    assert!(b.offers().iter().all(|a| a.get("deckPosition").is_none()));
    assert_eq!(ids(&b.game.corp.deck), [outer, last, inner, first]);
    choose(&mut b, inner);
    boolean(&mut b, false);
    assert!(has(&b.game.corp.hand, inner));
    assert!(has(&b.game.corp.deck, outer));
}

#[test]
fn corp_click_menu_offers_its_scored_abilities_before_runner_granted_actions() {
    let mut b = board();
    let granted = install(&mut b, "reboot_vipaka", "");
    hold_agendas(&mut b, "domestic_sleepers", 1, 0);
    let scored = b.game.corp.scored[0].uid;
    act(&mut b, Corp);
    let abilities = b
        .reopen()
        .game
        .actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Ability { uid, .. } => Some(uid),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(abilities, [scored, granted]);
}

#[test]
fn off_the_books_reveals_ice_whether_taken_or_installed_outside_for_free() {
    for place in [false, true] {
        let mut b = board();
        hold_agendas(&mut b, "off_the_books", 1, 1);
        let guard = live(&mut b, "architect", "hq");
        let ice = top(&mut b, "palisade");
        act(&mut b, Corp);
        b.game.corp.credits = 0;
        scored_event(&mut b, Event::DiscardEnded);
        boolean(&mut b, true);
        choose(&mut b, ice);
        let reveal = b
            .game
            .activity()
            .events
            .iter()
            .find(|e| {
                matches!(&e.fact, crate::Occurrence::Reveal {
                ids, from:Some(crate::Location::Deck), ..
            } if ids.len()==1 && ids[0].name()=="palisade")
            })
            .expect("the searched copy is public before choosing its destination");
        let (owner, parent) = (reveal.origin, reveal.id);
        let previous = piece(&b, ice).handle;
        assert!(
            b.game
                .pending_receipts()
                .any(|r| r == crate::Receipt::Event(parent))
        );
        boolean(&mut b, place);
        let transferred = b.game.activity().events.iter().find(|e| {
            matches!(&e.fact,
            crate::Occurrence::ToHand { card, from:crate::Location::Deck,
                revealed:true, public:true } if card.uid == ice)
        });
        if place {
            assert!(transferred.is_none());
        } else {
            let moved = transferred.unwrap();
            assert_eq!(moved.parent, Some(parent));
            assert_eq!(moved.origin, owner);
            assert_ne!(piece(&b, ice).handle, previous);
        }
        if place {
            pick(&mut b, "hq");
            if b.game.phase == Phase::Replace {
                decline(&mut b);
            }
            assert_eq!(ids(&b.game.server("hq").unwrap().ice), [guard, ice]);
        } else {
            assert!(has(&b.game.corp.hand, ice));
        }
        assert_eq!(b.game.corp.credits, 0);
        assert_eq!(b.game.corp.scored[0].agenda, 0);
    }
}

#[test]
fn trendsetting_offers_the_click_trade_once_across_two_runner_trashes() {
    for spend in [false, true] {
        let mut b = board();
        hold_agendas(&mut b, "aggressive_trendsetting", 1, 0);
        let targets = [(); 2].map(|_| live(&mut b, "pad_campaign", "new"));
        act(&mut b, Runner);
        for (index, uid) in targets.into_iter().enumerate() {
            b.game.trash_by(Runner, uid).unwrap();
            b.game.settle().unwrap();
            if index == 0 {
                boolean(&mut b, spend);
            }
            assert!(b.game.prompt.is_none());
        }
        assert_eq!(b.game.runner.clicks, 4 - u8::from(spend));
        assert_eq!(b.game.next_clicks, i16::from(!spend));
    }
}

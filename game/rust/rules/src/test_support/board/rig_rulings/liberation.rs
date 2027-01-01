//! Liberation Runner rulings on simultaneous triggers and the pass window.
use super::*;
use crate::{Occurrence, corp_extra::orders::Choice as Order};

pub(super) fn full(menu: &[Action], source: Uid) -> Option<Action> {
    menu.iter()
        .find(|a| matches!(a,Encounter(Choice::FullBreak{uid,..}) if *uid==source))
        .cloned()
}

pub(super) fn remote(g: &Game, uid: Uid) -> String {
    g.servers
        .iter()
        .find(|s| has(&s.root, uid) || has(&s.ice, uid))
        .unwrap()
        .id
        .clone()
}

#[test]
fn rime_rezzes_away_from_approach_but_tatu_bola_locks_all_rez_during_the_encounter() {
    ruling!(rime);
    let mut g = table();
    let rime = put(&mut g, "rime", "hq");
    let ice = rez(&mut g, "tatu_bola", "hq");
    put(&mut g, "manegarm_skunkworks", "hq");
    let p = rig(&mut g, "cleaver");
    let mut offered = false;
    let mut checked = false;
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        if g.run.as_ref().and_then(|r| r.ice) == Some(ice) {
            if at(g, Window::ApproachIce) && g.side == Corp {
                offered = m
                    .iter()
                    .any(|a| matches!(a,Action::Rez{uid,..} if *uid==rime));
            }
            if at(g, Window::EncounterIce) {
                checked |= g.side == Corp;
                assert!(!m.iter().any(|a| matches!(a, Action::Rez { .. })));
                return full(m, p);
            }
        }
        None
    });
    assert!(offered && checked);
    assert!(!g.ice_has_type(piece(&g, rime), "bioroid"));
}

#[test]
fn ob_replaces_depleted_envelopment_behind_the_runner() {
    ruling!(envelopment);
    let mut g = table();
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ice = rez(&mut g, "envelopment", "hq");
    g.piece_mut(ice).unwrap().power = 0;
    g.corp.deck[0].id = id("karuna").unwrap();
    g.corp.deck.truncate(1);
    let fresh = g.corp.deck[0].uid;
    g.begin_recording();
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        target(g, m, fresh).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.corp.discard, ice));
    assert!(
        piece(&g, fresh).rezzed,
        "{:?}",
        g.activity()
            .events
            .iter()
            .map(|e| &e.fact)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Encountered { .. }))
            .count(),
        1
    );
    assert!(!g.this_turn.successful.is_empty());
}

#[test]
fn zato_declares_the_row_before_airblade_prevents_its_encounter_ability() {
    ruling!(airbladex_zato);
    use trace7_cards::{CorpEffect, Effect, Selection};
    let mut g = table();
    let root = rez(&mut g, "zato_city_grid", "new");
    let site = remote(&g, root);
    let ice = rez(&mut g, "palisade", &site);
    let air = rig(&mut g, "airbladex_jsrf_ed");
    let mut order = Vec::new();
    approach(&mut g, &site);
    drive(&mut g, done, |g, m| {
        let row = Action::CorpChoice(Order::Subroutine(0));
        if m.contains(&row) {
            order.push("target");
            return Some(row);
        }
        if g.side == Runner && m.contains(&Answer(true)) {
            order.push("prevent");
            assert!(g.queue.iter().any(|t|matches!(t,crate::effects::Task::Apply{
                source,effect:Effect::Corp(CorpEffect::SelectCards(Selection::ConfirmFire{ice:target,row:0,..})),..
            } if *source==root&&*target==ice)));
            return Some(Answer(true));
        }
        None
    });
    assert_eq!(order, ["target", "prevent"]);
    assert_eq!(piece(&g, air).power, 2);
    assert!(piece(&g, ice).rezzed);
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn lilypad_can_draw_before_begemot_core_damage() {
    ruling!(lilypad);
    let mut g = table();
    let pad = rig(&mut g, "lilypad");
    let b = add(&mut g, "begemot");
    runner::install_free(&mut g, b).unwrap();
    let mut ordered = false;
    play(&mut g, |g, m| {
        if m.contains(&Action::Runner(runner::Choice::Order(pad))) {
            assert!(target(g, m, b).is_some());
            ordered = true;
            return Some(Action::Runner(runner::Choice::Order(pad)));
        }
        prefer(m, Answer(true))
    });
    assert!(ordered);
    assert_eq!(g.runner.core, 1);
    assert!(g.runner.hand.is_empty());
    assert!(g.winner.is_none());
}

fn program_on_hosted_ice(print: &str) -> (Game, Uid, Uid, String) {
    let mut g = table();
    let center = rez(&mut g, "awakening_center", "hq");
    let address = format!("host/{}", g.uid(center));
    let host = rez(&mut g, "viktor_1_0", &address);
    let tool = rig(&mut g, print);
    assert_eq!(piece(&g, tool).host, Some(host));
    assert!(g.server("hq").unwrap().ice.is_empty());
    (g, host, tool, address)
}

#[test]
fn stowaway_follows_its_host_even_when_the_server_is_unprotected() {
    let (g, ..) = program_on_hosted_ice("stowaway");
    for (server, gain) in [("hq", 2), ("rd", 0)] {
        let mut branch = super::super::ice_rows::restore(&g);
        let before = branch.runner.credits;
        approach(&mut branch, server);
        pass(&mut branch);
        assert_eq!(branch.runner.credits, before + gain);
    }
}

#[test]
fn living_mural_on_hosted_ice_can_break_a_sentry_protecting_that_server() {
    let (mut g, _, mural, _) = program_on_hosted_ice("living_mural");
    let here = rez(&mut g, "tithe", "hq");
    let there = rez(&mut g, "tithe", "rd");
    for (ice, allowed) in [(here, true), (there, false)] {
        let mut branch = super::super::ice_rows::restore(&g);
        encounter(&mut branch, ice);
        let menu = branch.actions();
        let action = full(&menu, mural).or_else(|| breaking(&menu, mural));
        assert_eq!(action.is_some(), allowed);
        if let Some(action) = action {
            branch.apply(action).unwrap();
            settle(&mut branch);
            assert_eq!(branch.run.as_ref().unwrap().subs[0].by, Some(mural));
        }
    }
}

#[test]
fn monkeywrench_weakens_its_host_and_local_protectors_but_no_other_hosted_ice() {
    let (mut g, host, _, address) = program_on_hosted_ice("monkeywrench");
    let sibling = rez(&mut g, "viktor_1_0", &address);
    let local = rez(&mut g, "viktor_1_0", "hq");
    let remote = rez(&mut g, "viktor_1_0", "rd");
    let g = super::super::ice_rows::restore(&g);
    assert_eq!(run::strength(&g, host), Some(1));
    assert_eq!(run::strength(&g, local), Some(2));
    assert_eq!(run::strength(&g, sibling), Some(3));
    assert_eq!(run::strength(&g, remote), Some(3));
}

#[test]
fn living_mural_keeps_its_install_boost_and_breaks_only_sentries_on_the_host_server() {
    ruling!(living_mural);
    let mut g = table();
    let host = rez(&mut g, "pharos", "hq");
    let ice = rez(&mut g, "tithe", "hq");
    g.corp.points = 4;
    let p = add(&mut g, "living_mural");
    install_on(&mut g, p, host);
    g.corp.points = 0;
    assert_eq!(run::strength(&g, p), Some(4));
    assert_eq!(piece(&g, p).host, Some(host));
    encounter(&mut g, ice);
    let a = full(&g.actions(), p)
        .or_else(|| breaking(&g.actions(), p))
        .unwrap();
    g.apply(a).unwrap();
    settle(&mut g);
    assert_eq!(g.run.as_ref().unwrap().subs[0].by, Some(p));
    g.serial += 1;
    assert_eq!(run::strength(&g, p), Some(1));
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce) && g.run.as_ref().unwrap().ice == Some(host),
        |_, _| None,
    );
    assert!(full(&g.actions(), p).is_none() && breaking(&g.actions(), p).is_none());
}

#[test]
fn the_second_pichacao_resolved_returns_to_the_grip() {
    ruling!(pichacao);
    let mut g = table();
    put(&mut g, "palisade", "hq");
    let a = rig(&mut g, "pichacao");
    let b = rig(&mut g, "pichacao");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| {
        prefer(m, Action::Runner(runner::Choice::Order(a))).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.rig, a));
    assert!(has(&g.runner.hand, b));
    assert_eq!(g.runner.clicks, 6);
}

#[test]
fn umbrella_gets_active_consent_first_and_deals_both_cards_together() {
    ruling!(umbrella);
    for active in [Runner, Corp] {
        let mut g = table();
        let ice = rez(&mut g, "whitespace", "hq");
        let p = rig(&mut g, "umbrella");
        rig(&mut g, "saci");
        g.active = active;
        encounter(&mut g, ice);
        let rows = (0..2)
            .map(|i| g.run.as_ref().unwrap().row_id(i).unwrap())
            .collect();
        g.begin_recording();
        run::confirm_break(&mut g, ice, p, rows, None).unwrap();
        let mut order = Vec::new();
        play(&mut g, |g, m| {
            if m.contains(&Answer(true)) {
                assert!(g.runner.hand.is_empty() && g.corp.hand.is_empty());
                order.push(g.side);
                return Some(Answer(true));
            }
            None
        });
        assert_eq!(order, [active, active.other()]);
        assert_eq!((g.runner.hand.len(), g.corp.hand.len()), (1, 1));
        assert_eq!(
            g.activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, Occurrence::Draw { .. }))
                .count(),
            2
        );
    }
}

#[test]
fn solidarity_badge_spends_the_counter_to_remove_a_tag() {
    ruling!(solidarity_badge);
    let mut g = table();
    let p = rig(&mut g, "solidarity_badge");
    g.piece_mut(p).unwrap().power = 1;
    g.runner.tags = 1;
    runner::start(&mut g).unwrap();
    play(&mut g, |_, m| {
        prefer(
            m,
            Action::Runner(runner::Choice::Mode(trace7_cards::modes::Key::RemoveTags)),
        )
    });
    assert_eq!(g.runner.tags, 0);
    assert_eq!(piece(&g, p).power, 0);
}

#[test]
fn audrey_trashes_strike_fund_outside_a_run_without_leaving_a_boost() {
    ruling!(audrey_v2);
    let mut g = table();
    let p = rig(&mut g, "audrey_v2");
    let event = add(&mut g, "strike_fund");
    activate(&mut g, p);
    play(&mut g, |g, m| {
        target(g, m, event).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.runner.discard, event));
    assert_eq!(g.runner.credits, 32);
    assert_eq!(run::strength(&g, p), piece(&g, p).id.card().strength);
}

#[test]
fn banner_prevents_only_stops_not_unless_costs_gains_or_hq_trashes() {
    ruling!(banner_unless);
    for print in ["boto", "endless_eula", "tree_line", "meridian"] {
        let mut g = table();
        let b = rig(&mut g, "banner");
        let ice = rez(&mut g, print, "hq");
        encounter(&mut g, ice);
        activate(&mut g, b);
        match print {
            "boto" => {
                for _ in 0..2 {
                    add(&mut g, "hedge_fund");
                }
                arrow(&mut g, ice, 1);
                arrow(&mut g, ice, 2);
                assert_eq!(g.corp.discard.len(), 2);
            }
            "endless_eula" => {
                fire(&mut g, ice, 0);
                play(&mut g, |_, m| {
                    m.iter()
                        .find(|a| matches!(a, Encounter(Choice::Resolve(_))))
                        .cloned()
                });
                assert_eq!(g.runner.credits, 28);
                arrow(&mut g, ice, 1);
                assert_eq!(g.runner.credits, 27);
            }
            "tree_line" => {
                arrow(&mut g, ice, 0);
                assert_eq!(g.corp.credits, 31);
            }
            _ => {
                fire(&mut g, ice, 0);
                play(&mut g, |_, m| prefer(m, Answer(false)));
                assert_eq!(g.corp.credits, 34);
                assert!(has(&g.server("hq").unwrap().ice, ice));
            }
        }
        assert!(!ended(&g));
    }
}

#[test]
fn mic_interrupts_after_the_end_the_run_break_before_envelopment_can_trash_itself() {
    ruling!(m_i_c);
    let mut g = table();
    let mic = rez(&mut g, "m_i_c", "hq");
    let ice = rez(&mut g, "envelopment", "hq");
    let p = rig(&mut g, "marjanah");
    g.piece_mut(ice).unwrap().power = 1;
    g.runner.clicks = 0;
    encounter(&mut g, ice);
    run::boost(&mut g, p, 10);
    let a = breaking(&g.actions(), p).unwrap();
    g.apply(a).unwrap();
    play(&mut g, |_, m| prefer(m, Encounter(Choice::Sub(0))));
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    let mut interrupted = false;
    drive(&mut g, done, |g, _| {
        let a = ability(g, mic)?;
        assert!(g.run.as_ref().unwrap().subs[0].broken);
        interrupted = true;
        Some(a)
    });
    assert!(interrupted && g.this_turn.successful.is_empty());
    assert!(has(&g.corp.discard, mic));
    assert!(piece(&g, ice).rezzed);
}

#[test]
fn ping_retains_corp_priority_but_funhouse_gives_runner_first_chance_at_the_tag() {
    ruling!(ping_priority);
    for print in ["ping", "funhouse"] {
        let mut g = table();
        let bot = rez(&mut g, "b_1001", "new");
        let ice = put(&mut g, print, "hq");
        let lunch = rig(&mut g, "no_free_lunch");
        approach(&mut g, "hq");
        let mut first = None;
        drive(&mut g, done, |g, m| {
            if first.is_none() && g.runner.tags > 0 {
                let a=m.iter().find(|a|matches!(a,Action::Ability{uid,..}if *uid==bot||*uid==lunch&&view::action(g,a)["abilityMode"]=="remove-tag"));
                if let Some(a) = a {
                    first = Some(g.side);
                    return Some(a.clone());
                }
            }
            m.iter()
                .find(|a| matches!(a,Action::Rez{uid,..}if *uid==ice))
                .cloned()
                .or_else(|| prefer(m, Encounter(Choice::TakeTags(1))))
        });
        assert_eq!(first, Some(if print == "ping" { Corp } else { Runner }));
        assert_eq!(has(&g.rig, lunch), print == "ping");
        assert_eq!(has(&g.runner.discard, lunch), print != "ping");
    }
}

fn act_corp(g: &mut Game) {
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
    g.combined = true;
}

#[test]
fn tree_line_expends_from_hq_and_valentao_compares_only_the_credit_pools() {
    ruling!(tree_line);
    let mut g = table();
    let ice = rez(&mut g, "valentao", "hq");
    let p = add(&mut g, "tree_line");
    act_corp(&mut g);
    activate(&mut g, p);
    play(&mut g, |g, m| target(g, m, ice));
    assert_eq!(piece(&g, ice).advancement, 3);
    assert!(has(&g.corp.discard, p));
    g.active = Runner;
    encounter(&mut g, ice);
    g.run.as_mut().unwrap().credits = 10;
    g.runner.credits = g.corp.credits - 1;
    arrow(&mut g, ice, 2);
    assert!(ended(&g));
}

#[test]
fn bypass_and_bankhars_replacement_both_leave_virtual_service_agents_tag_active() {
    ruling!(virtual_service_agent_bypass);
    for bypass in [true, false] {
        let mut g = table();
        rez(&mut g, "virtual_service_agent", "hq");
        if bypass {
            cast(&mut g, "s_dobrado");
        } else {
            rig(&mut g, "tsakhia_bankhar_gantulga");
            runner::start(&mut g).unwrap();
            play(&mut g, |_, m| {
                prefer(m, Action::Runner(runner::Choice::Assign(Some("hq".into()))))
            });
            grip(&mut g, 1);
            approach(&mut g, "hq");
        }
        pass(&mut g);
        if !bypass {
            assert!(g.runner.hand.is_empty());
        }
        assert_eq!(g.runner.tags, 1);
    }
}

#[test]
fn capybara_derez_prevents_bypass_damage_but_keeps_the_pending_heap_observer() {
    ruling!(capybara);
    let mut g = table();
    let ice = rez(&mut g, "anansi", "hq");
    g.corp.points = 3;
    let watch = discard(&mut g, "jeitinho");
    let cap = rig(&mut g, "capybara");
    cast(&mut g, "s_dobrado");
    drive(&mut g, done, |_, m| {
        prefer(m, Action::Runner(runner::Choice::Order(cap))).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.rig, watch));
    assert!(!piece(&g, ice).rezzed);
    assert!(g.winner.is_none());
}

#[test]
fn hybrid_release_installs_before_mandatory_hermes_without_a_rez_window() {
    ruling!(hermes_hybrid_release);
    let mut g = table();
    let p = put(&mut g, "hybrid_release", "new");
    rig(&mut g, "hermes");
    let fresh = discard(&mut g, "palisade");
    g.piece_mut(p).unwrap().advancement = g.requirement(piece(&g, p));
    act_corp(&mut g);
    g.apply(Action::Score(p)).unwrap();
    let mut seen = false;
    play(&mut g, |g, m| {
        assert!(!m.iter().any(|a| matches!(a, Action::Rez { .. })));
        if g.side == Runner && target(g, m, fresh).is_some() {
            seen = true;
            assert!(!piece(g, fresh).rezzed);
            assert_eq!(m.len(), 1);
        }
        target(g, m, fresh).or_else(|| prefer(m, Answer(true)))
    });
    assert!(seen);
    assert!(has(&g.corp.hand, fresh));
}

#[test]
fn hermes_can_return_an_agenda_for_access_later_in_the_same_breach() {
    ruling!(hermes_reaccess);
    let mut g = table();
    rig(&mut g, "hermes");
    rig(&mut g, "docklands_pass");
    let q = put(&mut g, "offworld_office", "new");
    add(&mut g, "offworld_office");
    g.begin_recording();
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        target(g, m, q).or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(access_count(&g), 2);
    assert!(has(&g.runner.scored, q));
}

#[test]
fn tatu_bola_preserves_other_ice_the_public_payout_handle_and_a_teias_install() {
    ruling!(tatu_bola_swap);
    let mut g = table();
    g.corp.identity.id = id("a_teia_ip_recovery").unwrap();
    let ice = rez(&mut g, "tatu_bola", "new");
    let old = piece(&g, ice).handle;
    let site = remote(&g, ice);
    let other = put(&mut g, "tithe", &site);
    g.serial += 1;
    let p = rig(&mut g, "cleaver");
    let extra = add(&mut g, "regolith_mining_license");
    let fresh = add(&mut g, "palisade");
    g.begin_recording();
    approach(&mut g, &site);
    drive(&mut g, done, |g, m| {
        assert_ne!(g.phase, Phase::Replace);
        full(m, p)
            .or_else(|| target(g, m, fresh))
            .or_else(|| target(g, m, extra))
            .or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.corp.hand, ice));
    assert_ne!(piece(&g, ice).handle, old);
    let credit = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(&e.fact,Occurrence::Credits(t)if t.delta==4))
        .unwrap();
    let cause = credit.origin.cause.source().unwrap();
    assert_eq!(cause.uid, ice);
    assert_eq!(cause.handle, old);
    assert_eq!(remote(&g, fresh), site);
    assert_eq!(remote(&g, other), site);
    assert_ne!(remote(&g, extra), site);
}

#[test]
fn attini_at_threat_three_accepts_paid_breaks_but_no_paid_damage_prevention() {
    ruling!(attini);
    let mut g = table();
    let ice = rez(&mut g, "attini", "hq");
    let p = rig(&mut g, "mayfly");
    let filter = rig(&mut g, "feedback_filter");
    g.corp.points = 3;
    encounter(&mut g, ice);
    let a = full(&g.actions(), p).unwrap();
    g.apply(a).unwrap();
    settle(&mut g);
    assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.by == Some(p)));
    grip(&mut g, 1);
    fire(&mut g, ice, 0);
    play(&mut g, |g, m| {
        assert!(target(g, m, filter).is_none());
        None
    });
    assert!(g.runner.hand.is_empty());
    assert!(g.runner.credits >= 3);
}

#[test]
fn a_trashed_tatu_bola_cannot_exchange_with_the_replacement_ice_on_pass() {
    ruling!(tatu_bola_trash);
    let mut g = table();
    let ice = rez(&mut g, "tatu_bola", "hq");
    let p = rig(&mut g, "cleaver");
    rig(&mut g, "hippo");
    add(&mut g, "hedge_fund");
    let fresh = add(&mut g, "palisade");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| {
        full(m, p).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.corp.discard, ice));
    assert!(has(&g.corp.hand, fresh));
}

#[test]
fn pass_triggers_follow_the_original_ice_to_its_new_server_after_sipa() {
    ruling!(virtual_service_agent_moved_ice);
    for print in ["virtual_service_agent", "tatu_bola"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let other = put(&mut g, "tithe", "rd");
        rig(&mut g, "sipa");
        let p = rig(&mut g, "mayfly");
        let fresh = add(&mut g, "palisade");
        approach(&mut g, "hq");
        drive(&mut g, done, |g, m| {
            full(m, p)
                .or_else(|| target(g, m, other))
                .or_else(|| target(g, m, fresh))
                .or_else(|| prefer(m, Answer(true)))
        });
        assert_eq!(remote(&g, other), "hq");
        if print == "tatu_bola" {
            assert_eq!(remote(&g, fresh), "rd");
            assert!(has(&g.corp.hand, ice));
        } else {
            assert_eq!(remote(&g, ice), "rd");
            assert_eq!(g.runner.tags, 1);
        }
    }
}

#[test]
fn sipa_counts_only_the_first_fresh_fully_broken_outermost_ice_across_servers() {
    ruling!(sipa_first_pass);
    let mut g = table();
    let first = rez(&mut g, "tithe", "hq");
    let second = rez(&mut g, "tithe", "rd");
    rig(&mut g, "sipa");
    let p = rig(&mut g, "carmen");
    let mut swaps = 0;
    let mut answer = |g: &Game, m: &[Action]| {
        if g.phase == Phase::Runner
            && [first, second]
                .iter()
                .any(|&uid| target(g, m, uid).is_some())
        {
            swaps += 1;
            return prefer(m, Action::Runner(runner::Choice::Pass));
        }
        full(m, p)
    };
    for site in ["hq", "rd"] {
        approach(&mut g, site);
        drive(&mut g, done, &mut answer);
    }
    assert_eq!(swaps, 1);
    g.serial += 1;
    let outer = put(&mut g, "palisade", "hq");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| full(m, p));
    g.trash(outer).unwrap();
    settle(&mut g);
    grip(&mut g, 2);
    approach(&mut g, "hq");
    pass(&mut g);
    assert_ne!(g.runner_state.this_turn.broke_outer, Some(g.serial));
    assert_eq!(remote(&g, first), "hq");
    assert_eq!(remote(&g, second), "rd");
}

#[test]
fn two_sipas_move_the_same_original_ice_twice() {
    ruling!(sipa_multiple_swaps);
    let mut g = table();
    let ice = rez(&mut g, "whitespace", "rd");
    let a = put(&mut g, "palisade", "new");
    let b = put(&mut g, "tithe", "hq");
    let site = remote(&g, a);
    rig(&mut g, "t400_memory_diamond");
    rig(&mut g, "sipa");
    rig(&mut g, "sipa");
    let p = rig(&mut g, "unity");
    let mut n = 0;
    approach(&mut g, "rd");
    drive(&mut g, done, |g, m| {
        if let Some(a) = target(g, m, if n == 0 { a } else { b }) {
            n += 1;
            return Some(a);
        }
        full(m, p)
    });
    assert_eq!(n, 2);
    assert_eq!(remote(&g, ice), "hq");
    assert_eq!(remote(&g, a), "rd");
    assert_eq!(remote(&g, b), site);
}

#[test]
fn vernissage_returns_living_mural_and_trashes_the_hardware_still_hosted_on_it() {
    let mut g = table();
    let ice = rez(&mut g, "pharos", "hq");
    let mural = rig(&mut g, "living_mural");
    let hardware = rig(&mut g, "gamedragon_pro");
    let exhibition = rig(&mut g, "urban_art_vernissage");
    assert_eq!(piece(&g, mural).host, Some(ice));
    assert_eq!(piece(&g, hardware).host, Some(mural));
    g.begin_recording();
    runner::start(&mut g).unwrap();
    play(&mut g, |g, m| {
        prefer(m, Action::Runner(runner::Choice::Order(hardware)))
            .or_else(|| prefer(m, Answer(false)))
            .or_else(|| target(g, m, mural))
    });
    assert!(piece(&g, ice).rezzed);
    assert!(has(&g.runner.hand, mural));
    assert!(has(&g.runner.discard, hardware));
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact,Occurrence::Trash{card,..}if card.uid==hardware))
    );
    assert_eq!(piece(&g, hardware).host, None);
    assert_eq!(piece(&g, exhibition).credits, 2);
}

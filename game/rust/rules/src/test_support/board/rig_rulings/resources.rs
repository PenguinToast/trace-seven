//! Historical resource rulings. Use the same seat, stack and credit totals
//! when crossing event, payment and simultaneous trigger boundaries.
use super::{liberation::remote, vantage::top, *};
use crate::Occurrence;

fn setup() -> Game {
    let mut g = table();
    g.serial = 7;
    g.runner.identity.id = id("iain_stirling_retired_spook").unwrap();
    g
}

pub(super) fn site(m: &[Action], dest: &str) -> Option<Action> {
    prefer(m, Action::Runner(runner::Choice::Run(dest.to_owned())))
}
fn access_yes(m: &[Action]) -> Option<Action> {
    prefer(m, Answer(true)).or_else(|| prefer(m, Encounter(Choice::Steal)))
}

#[test]
fn two_no_one_homes_can_separately_prevent_either_snare_effect_first() {
    ruling!(
        [288],
        "Two copies of No One Home separately prevent Snare’s tag and net damage"
    );
    for tag_first in [true, false] {
        let mut g = setup();
        let homes = [(); 2].map(|_| rig(&mut g, "no_one_home"));
        add(&mut g, "snare");
        approach(&mut g, "hq");
        let mut bids = 0;
        let mut choices = 0;
        drive(&mut g, done, |_, m| {
            if m.contains(&Action::Bid(0)) {
                bids += 1;
                return Some(Action::Bid(0));
            }
            if bids == 2 && m.contains(&Answer(true)) && choices == 0 {
                choices += 1;
                return Some(Answer(tag_first));
            }
            prefer(m, Answer(true))
        });
        assert_eq!((choices, bids), (1, 4));
        assert!(homes.iter().all(|p| has(&g.runner.discard, *p)));
        assert_eq!(g.runner.tags, 0);
        assert!(g.winner.is_none());
        let later = rig(&mut g, "no_one_home");
        g.tag(1).unwrap();
        play(&mut g, |_, m| prefer(m, Answer(true)));
        assert_eq!(g.runner.tags, 1);
        assert!(has(&g.rig, later));
    }
}

#[test]
fn marathon_checks_the_final_server_on_both_success_and_failure() {
    ruling!(
        [289],
        "Marathon checks success at run end and blocks the final server even on failure"
    );
    for dest in ["rd", "remote1"] {
        for success in [true, false] {
            let mut g = setup();
            put(&mut g, "pad_campaign", "new");
            if !success {
                rez(&mut g, "ice_wall", dest);
            }
            let p = cast(&mut g, "marathon");
            play(&mut g, |_, m| site(m, "remote1"));
            if dest == "rd" {
                run::redirect_outside(&mut g, dest).unwrap();
            }
            drive(&mut g, done, |_, m| prefer(m, Encounter(Choice::Leave)));
            assert_eq!(g.runner.clicks, 3 + u8::from(success));
            assert_eq!(has(&g.runner.hand, p), success);
            assert!(!g.actions().contains(&Action::Run(dest.into())));
        }
    }
}

#[test]
fn glut_cipher_replaces_access_even_below_five_and_the_corp_trashes() {
    ruling!(
        [295],
        "Glut Cipher replaces access even with fewer than five, and the Corp trashes"
    );
    for n in [4, 5] {
        let mut g = setup();
        rez(&mut g, "hostile_infrastructure", "new");
        let ids: Vec<_> = (0..n).map(|_| discard(&mut g, "hedge_fund")).collect();
        g.begin_recording();
        cast(&mut g, "glut_cipher");
        pass(&mut g);
        assert_eq!(access_count(&g), 0);
        assert_eq!(g.corp.discard.len(), n);
        assert!(g.winner.is_none());
        let mut replaced = 0;
        for e in &g.activity().events {
            if let Occurrence::Trash { card, by, from, .. } = &e.fact
                && ids.contains(&card.uid)
            {
                assert_eq!(*by, Some(Corp));
                assert_eq!(*from, crate::Location::Hand);
                replaced += 1;
            }
        }
        if n == 5 {
            assert_eq!(replaced, 5);
        }
    }
}

#[test]
fn contaminate_resolves_without_adding_counters_when_hivemind_supplies_every_virus() {
    ruling!(
        [305],
        "Contaminate resolves without placing counters when Hivemind supplies every virus"
    );
    let mut g = setup();
    let hive = rig(&mut g, "hivemind");
    let sucker = rig(&mut g, "datasucker");
    assert_eq!(piece(&g, hive).virus, 1);
    let p = cast(&mut g, "contaminate");
    settle(&mut g);
    assert!(has(&g.runner.discard, p));
    assert_eq!(piece(&g, sucker).virus, 0);
    assert_eq!(piece(&g, hive).virus, 1);
}

#[test]
fn slipstream_counts_from_the_server_and_requires_the_passed_ice_still_rezzed() {
    ruling!(
        [306],
        "Slipstream counts ice from the server and requires the passed ice still be rezzed"
    );
    let mut g = setup();
    rig(&mut g, "slipstream");
    let inner = rez(&mut g, "ice_wall", "new");
    let server = remote(&g, inner);
    rez(&mut g, "enigma", &server);
    let outer = rez(&mut g, "wall_of_static", &server);
    rez(&mut g, "ice_wall", "hq");
    approach(&mut g, &server);
    assert!(!run::at_pass::central_at_depth(&g, outer));
    g.run.as_mut().unwrap().position = 1;
    assert!(run::at_pass::central_at_depth(&g, inner));
    g.trash_by(Corp, inner).unwrap();
    assert!(!run::at_pass::central_at_depth(&g, inner));
}

#[test]
fn compile_shuffles_the_remaining_stack_before_the_selected_install() {
    ruling!(
        [309],
        "Compile shuffles the remaining stack before installing the selected program"
    );
    let mut g = setup();
    rez(&mut g, "ice_wall", "hq");
    let before: Vec<_> = g.runner.deck.iter().map(|p| p.uid).collect();
    let program = g.create_copy(id("corroder").unwrap()).unwrap();
    let p = program.uid;
    g.runner.deck.insert(0, program);
    g.begin_recording();
    cast(&mut g, "compile");
    drive(
        &mut g,
        |g| has(&g.rig, p) || done(g),
        |g, m| {
            site(m, "hq")
                .or_else(|| target(g, m, p))
                .or_else(|| prefer(m, Answer(true)))
        },
    );
    assert!(has(&g.rig, p));
    let after: Vec<_> = g.runner.deck.iter().map(|p| p.uid).collect();
    assert_eq!(after.len(), before.len());
    assert_ne!(after, before);
    let facts = &g.activity().events;
    let shuffle = facts
        .iter()
        .position(|e| matches!(e.fact, Occurrence::Shuffled { side: Runner, .. }))
        .unwrap();
    let install = facts
        .iter()
        .position(|e| matches!(e.fact, Occurrence::Installed{card,..} if card.uid==p))
        .unwrap();
    assert!(shuffle < install);
}

#[test]
fn logic_bomb_bypasses_at_zero_clicks_and_keeps_the_broken_rows() {
    ruling!(
        [310, 319],
        "Logic Bomb bypasses at zero clicks without clearing broken subroutines"
    );
    let mut g = setup();
    let bomb = rig(&mut g, "logic_bomb");
    let ice = rez(&mut g, "enigma", "rd");
    encounter(&mut g, ice);
    for s in &mut g.run.as_mut().unwrap().subs {
        s.broken = true;
    }
    g.runner.clicks = 0;
    g.begin_recording();
    let a = target(&g, &g.actions(), bomb).unwrap();
    g.apply(a).unwrap();
    settle(&mut g);
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Bypassed { .. }))
    );
    let rows = &g.run.as_ref().unwrap().subs;
    assert!(!rows.is_empty() && rows.iter().all(|s| s.broken));
    assert!(has(&g.runner.discard, bomb));
}

#[test]
fn kasi_string_scoring_without_a_steal_triggers_jackpot_and_frees_its_unique_slot() {
    ruling!(
        [311, 326],
        "A non-stolen Kasi String triggers Jackpot and allows a second unique copy"
    );
    let mut g = setup();
    let kasi = rig(&mut g, "kasi_string");
    let jackpot = rig(&mut g, "jackpot");
    g.trigger(jackpot, Event::TurnStarted).unwrap();
    settle(&mut g);
    g.piece_mut(kasi).unwrap().power = 3;
    let credits = g.runner.credits;
    g.trigger(kasi, Event::FirstRemoteBreachEndedWithoutSteal)
        .unwrap();
    play(&mut g, |_, m| {
        prefer(m, Action::Runner(runner::Choice::Amount(1))).or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(g.runner.credits, credits + 1);
    let second = rig(&mut g, "kasi_string");
    assert!(has(&g.rig, second));
    assert!(has(&g.runner.scored, kasi));
}

#[test]
fn pad_tap_observes_credits_taken_from_adonis() {
    ruling!(
        [324],
        "PAD Tap sees the Corp take hosted credits from Adonis Campaign"
    );
    let mut g = setup();
    let adonis = rez(&mut g, "adonis_campaign", "new");
    rig(&mut g, "pad_tap");
    g.active = Corp;
    let n = g.runner.credits;
    g.trigger(adonis, Event::TurnStarted).unwrap();
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert_eq!(g.runner.credits, n + 1);
}

#[test]
fn guinea_pig_works_alone_and_dadiana_damages_the_grip_before_it_pays() {
    ruling!(
        [329],
        "Guinea Pig works alone and Dadiana damages the grip before the payout"
    );
    for n in [0, 2, 3] {
        let mut g = setup();
        if n > 0 {
            rig(&mut g, "dadiana_chacon");
        }
        grip(&mut g, n);
        g.runner.credits = 4;
        cast(&mut g, "guinea_pig");
        settle(&mut g);
        if n == 2 {
            assert_eq!(g.winner, Some(Corp));
        } else {
            assert_eq!(g.runner.credits, 10);
            assert!(g.runner.hand.is_empty());
            assert!(g.winner.is_none());
        }
    }
}

#[test]
fn district_99_observes_hardware_lost_to_damage_and_ignores_discard() {
    ruling!(
        [332],
        "District 99 counts hardware lost to damage but not a discard"
    );
    let mut g = setup();
    let hw = rig(&mut g, "district_99");
    discard(&mut g, "corroder");
    assert_eq!(piece(&g, hw).power, 0);
    add(&mut g, "desperado");
    g.damage(1, trace7_cards::behavior::Damage::Net).unwrap();
    settle(&mut g);
    assert_eq!(piece(&g, hw).power, 1);
}

fn host_guest(g: &mut Game, fenris: Uid, name: &str) -> Uid {
    runner::install_free(g, fenris).unwrap();
    play(g, |_, m| prefer(m, Action::Name(id(name).unwrap())));
    let card = g.hosted.iter().find(|p| p.host == Some(fenris)).unwrap();
    assert_eq!(card.id.name(), name);
    card.uid
}

#[test]
fn blanking_dj_fenris_keeps_the_guest_but_leaving_play_removes_it() {
    ruling!(
        [339],
        "Blanking DJ Fenris leaves the guest in place, removing Fenris removes the guest"
    );
    let mut g = setup();
    let fenris = add(&mut g, "dj_fenris");
    let base = runner::max_memory(&g);
    let name = "chaos_theory_wunderkind";
    let guest = host_guest(&mut g, fenris, name);
    assert_eq!(runner::max_memory(&g), base + 1);
    g.runner_state.muted.push((fenris, g.serial));
    assert_eq!(runner::max_memory(&g), base);
    assert_eq!(piece(&g, guest).host, Some(fenris));
    g.runner_state.muted.clear();
    assert_eq!(runner::max_memory(&g), base + 1);
    g.piece_mut(fenris).unwrap().faceup = false;
    assert_eq!(runner::max_memory(&g), base);
    g.return_to_hand(fenris).unwrap();
    settle(&mut g);
    assert!(!has(&g.hosted, guest));
    assert!(!has(&g.runner.discard, guest));
    host_guest(&mut g, fenris, name);
}

#[test]
fn divide_and_conquer_skips_central_roots_and_counts_bonuses_per_breach() {
    ruling!(
        [328, 592, 868, 911],
        "Divide and Conquer breaches three times, skips central roots, and counts bonuses by server"
    );
    for bonus in ["none", "eru", "black", "mercury"] {
        let mut g = setup();
        let turtle = rig(&mut g, "aumakua");
        for _ in 0..4 {
            add(&mut g, "hedge_fund");
        }
        put(&mut g, "intake", "hq");
        put(&mut g, "intake", "rd");
        match bonus {
            "eru" => {
                scored(&mut g, "priority_requisition");
                rig(&mut g, "eru_ayase_pessoa");
            }
            "mercury" => g.runner.identity.id = id("mercury_chrome_libertador").unwrap(),
            "black" => {
                cast(&mut g, "black_hat");
                play(&mut g, |g, m| {
                    prefer(m, Action::Bid(if g.side == Runner { 5 } else { 0 }))
                });
            }
            _ => {}
        }
        g.begin_recording();
        cast(&mut g, "divide_and_conquer");
        drive(&mut g, done, |g, m| {
            if bonus == "mercury" && g.run.as_ref().is_some_and(|r| r.breach_server() == "hq") {
                return access_yes(m);
            }
            prefer(m, Answer(false))
        });
        let mut accesses = [0, 0];
        for e in &g.activity().events {
            if let Occurrence::Accessed { card, from, .. } = &e.fact {
                assert_eq!(card.print.name(), "hedge_fund");
                accesses[usize::from(from == "rd")] += 1;
            }
        }
        assert_eq!(piece(&g, turtle).virus, 3, "{bonus}");
        assert_eq!(
            accesses,
            match bonus {
                "black" => [3, 3],
                "mercury" => [2, 1],
                "eru" => [1, 2],
                _ => [1, 1],
            },
            "{bonus}"
        );
    }
}

#[test]
fn longevity_serum_finishes_before_spoilers_can_trash_the_top_card() {
    ruling!(
        [515],
        "The Corp finishes Longevity Serum before Spoilers trashes the top card"
    );
    let mut g = setup();
    rig(&mut g, "spoilers");
    let agenda = put(&mut g, "longevity_serum", "new");
    g.active = Corp;
    g.side = Corp;
    g.piece_mut(agenda).unwrap().advancement = 3;
    let ids: Vec<_> = g.corp.deck.iter().map(|p| p.uid).collect();
    g.corp_apply(Action::Score(agenda)).unwrap();
    play(&mut g, |g, m| {
        assert!(ids.iter().all(|p| target(g, m, *p).is_none()));
        prefer(m, Answer(false))
    });
    assert_eq!(g.corp.discard.len(), 1);
    assert!(ids.contains(&g.corp.discard[0].uid));
}

#[test]
fn ice_carver_reduces_ice_wall_before_chisel_checks_strength() {
    ruling!(
        [560],
        "Ice Carver reduces Ice Wall to zero before Chisel checks strength"
    );
    let mut g = setup();
    let ice = rez(&mut g, "ice_wall", "hq");
    rig(&mut g, "ice_carver");
    rig(&mut g, "chisel");
    approach(&mut g, "hq");
    pass(&mut g);
    assert!(has(&g.corp.discard, ice));
}

#[test]
fn inside_job_ignores_the_first_encounter_toll() {
    ruling!([565], "Inside Job bypass ignores the first encounter toll");
    for print in ["funhouse", "tollbooth"] {
        let mut g = setup();
        rez(&mut g, print, "hq");
        cast(&mut g, "inside_job");
        drive(&mut g, done, |_, m| site(m, "hq"));
        assert_eq!(g.runner.tags, 0);
        assert_eq!(
            g.runner.credits,
            30 - id("inside_job").unwrap().card().cost.unwrap()
        );
        assert_eq!(g.successful.servers(), ["hq"]);
    }
}

#[test]
fn networking_returns_to_the_grip_without_triggering_aniccam() {
    ruling!(
        [566],
        "Networking returned to the grip is not trashed for Aniccam"
    );
    let mut g = setup();
    rig(&mut g, "aniccam");
    g.runner.tags = 1;
    let p = cast(&mut g, "networking");
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.hand[0].uid, p);
}

#[test]
fn citadel_removes_a_tag_at_turn_end_then_gallery_installs_and_autoscripter_grants_a_click() {
    ruling!(
        [593],
        "Citadel Sanctuary removes a tag at turn end, Thunder Art Gallery installs and Autoscripter grants a click"
    );
    let mut g = setup();
    rig(&mut g, "autoscripter");
    rig(&mut g, "thunder_art_gallery");
    let citadel = rig(&mut g, "citadel_sanctuary");
    g.runner.tags = 1;
    g.runner.clicks = 0;
    let p = add(&mut g, "corroder");
    g.trigger(citadel, Event::DiscardEnded).unwrap();
    play(&mut g, |g, m| {
        prefer(m, Action::Bid(if g.side == Runner { 3 } else { 0 })).or_else(|| target(g, m, p))
    });
    assert_eq!(g.runner.tags, 0);
    assert!(has(&g.rig, p));
    assert_eq!(g.runner.clicks, 1);
}

#[test]
fn labor_rights_can_recycle_strike_fund_after_receiving_its_reward() {
    ruling!(
        [855],
        "Labor Rights can recycle Strike Fund after receiving its trash reward"
    );
    let mut g = setup();
    let p = top(&mut g, "strike_fund");
    let event = cast(&mut g, "labor_rights");
    play(&mut g, |g, m| {
        target(g, m, p).or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(
        g.runner.credits,
        32 - piece(&g, event).id.card().cost.unwrap()
    );
    assert!(!has(&g.runner.discard, p));
    assert_eq!(g.runner.hand.len(), 1);
    assert!(has(&g.runner.removed, event));
}

#[test]
fn slipstream_redirect_does_not_erase_kakugos_pending_pass_damage() {
    ruling!(
        [950],
        "Slipstream redirection does not erase Kakugo’s pending pass damage"
    );
    let mut g = setup();
    let ice = rez(&mut g, "kakugo", "rd");
    let dest = rez(&mut g, "ice_wall", "hq");
    let p = rig(&mut g, "slipstream");
    let card = add(&mut g, "sure_gamble");
    encounter(&mut g, ice);
    g.pass_ice_reactions(ice).unwrap();
    runner::passed_ice(&mut g, ice, None, false).unwrap();
    play(&mut g, |g, m| {
        target(g, m, dest).or_else(|| prefer(m, Answer(false)))
    });
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.run.as_ref().unwrap().server, "hq");
    assert!(has(&g.runner.discard, card));
}

#[test]
fn career_fair_reduces_payment_but_keeps_angel_arenas_chosen_x() {
    ruling!(
        [963],
        "Career Fair reduces payment but not the chosen X on Angel Arena"
    );
    let mut g = setup();
    let arena = add(&mut g, "angel_arena");
    cast(&mut g, "career_fair");
    play(&mut g, |g, m| {
        prefer(m, Action::Runner(runner::Choice::Amount(5))).or_else(|| target(g, m, arena))
    });
    assert_eq!(piece(&g, arena).power, 5);
    assert_eq!(g.runner.credits, 28);
}

#[test]
fn film_critic_cancels_fetal_ai_and_hosts_only_one_agenda_without_stealing_it() {
    ruling!(
        [1099],
        "Film Critic cancels Fetal AI damage and only hosts one agenda"
    );
    let mut g = setup();
    let critic = rig(&mut g, "film_critic");
    let fetal = add(&mut g, "fetal_ai");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| g.archives_tool_prompt() == Some((critic, fetal)),
        |_, _| None,
    );
    let mut declined = super::super::ice_rows::restore(&g);
    declined.apply(Answer(false)).unwrap();
    drive(&mut declined, done, |_, _| None);
    assert_eq!(declined.winner, Some(Corp));
    assert_eq!(declined.reason.as_deref(), Some("flatline"));
    g.apply(Answer(true)).unwrap();
    drive(&mut g, done, |_, m| access_yes(m));
    assert!(g.winner.is_none());
    assert_eq!(piece(&g, fetal).host, Some(critic));
    assert!(!g.stolen_this_turn);
    let other = add(&mut g, "hostile_takeover");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| access_yes(m));
    assert_eq!(piece(&g, fetal).host, Some(critic));
    assert!(has(&g.runner.scored, other));
    let stolen = g.stolen_points;
    activate(&mut g, critic);
    settle(&mut g);
    assert!(has(&g.runner.scored, fetal));
    assert_eq!(g.stolen_points, stolen);
}

#[test]
fn daily_casts_installed_by_the_supplier_misses_the_current_payout() {
    ruling!(
        [1115],
        "The Supplier installs Daily Casts too late to pay out at that turn start"
    );
    let mut g = setup();
    let supplier = rig(&mut g, "the_supplier");
    let daily = add(&mut g, "daily_casts");
    activate(&mut g, supplier);
    play(&mut g, |g, m| target(g, m, daily));
    for n in [29, 31] {
        g.begin_turn(Runner).unwrap();
        drive(&mut g, done, |g, m| {
            target(g, m, daily).or_else(|| prefer(m, Answer(true)))
        });
        assert!(has(&g.rig, daily));
        assert_eq!(g.runner.credits, n);
    }
}

#[test]
fn order_of_sol_rewards_an_empty_pool_while_paying_for_sure_gamble() {
    ruling!(
        [1116],
        "Order of Sol rewards an empty pool while paying for Sure Gamble"
    );
    let mut g = setup();
    rig(&mut g, "order_of_sol");
    g.runner.credits = 5;
    cast(&mut g, "sure_gamble");
    settle(&mut g);
    assert_eq!(g.runner.credits, 10);
}

#[test]
fn recon_still_offers_to_jack_out_after_an_unrezzed_outermost_ice() {
    ruling!(
        [1127],
        "Recon still offers jack out after passing an unrezzed outer ice"
    );
    let mut g = setup();
    let inner = rez(&mut g, "enigma", "hq");
    put(&mut g, "ice_wall", "hq");
    cast(&mut g, "recon");
    let mut chose = false;
    drive(&mut g, done, |g, m| {
        if g.run.as_ref().is_some_and(|r| r.ice == Some(inner)) && m.contains(&Answer(true)) {
            chose = true;
            return Some(Answer(true));
        }
        site(m, "hq")
    });
    assert!(chose);
    assert!(g.successful.is_empty());
}

#[test]
fn eureka_can_install_unity_even_when_the_discount_exceeds_the_price() {
    ruling!(
        [1129],
        "Eureka can install Unity even though the discount exceeds its cost"
    );
    let mut g = setup();
    let p = top(&mut g, "unity");
    let event = cast(&mut g, "eureka");
    play(&mut g, |g, m| {
        target(g, m, p).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.rig, p));
    assert_eq!(
        g.runner.credits,
        30 - piece(&g, event).id.card().cost.unwrap()
    );
}

#[test]
fn scavenge_reinstalls_the_same_devadatta_drone_with_fresh_counters() {
    ruling!(
        [1273],
        "Scavenge can reinstall the same Devadatta Drone with fresh counters"
    );
    let mut g = setup();
    let drone = rig(&mut g, "devadatta_drone");
    g.piece_mut(drone).unwrap().power = 0;
    cast(&mut g, "scavenge");
    play(&mut g, |g, m| target(g, m, drone));
    assert!(has(&g.rig, drone));
    assert_eq!(piece(&g, drone).power, 2);
}

#[test]
fn same_old_thing_excludes_priority_events_even_as_the_first_action() {
    ruling!(
        [1274],
        "Same Old Thing excludes priority events even as the first action"
    );
    let mut g = setup();
    let p = rig(&mut g, "same_old_thing");
    let peace = discard(&mut g, "peace_in_our_time");
    let gamble = discard(&mut g, "sure_gamble");
    activate(&mut g, p);
    play(&mut g, |g, m| {
        assert!(target(g, m, peace).is_none());
        target(g, m, gamble)
    });
    assert_eq!(g.runner.credits, 34);
}

#[test]
fn personal_workshop_trashes_impossible_parasite_and_removes_counters_from_held_hardware() {
    ruling!(
        [1280],
        "Personal Workshop trashes an impossible Parasite and uninstalled hosted cards"
    );
    let mut g = setup();
    let workshop = rig(&mut g, "personal_workshop");
    let p = add(&mut g, "parasite");
    activate(&mut g, workshop);
    play(&mut g, |g, m| target(g, m, p));
    assert_eq!(piece(&g, p).host, Some(workshop));
    assert_eq!(piece(&g, p).power, 2);
    for _ in 0..2 {
        g.combined = true;
        while g.phase == Phase::Response && g.side != Runner {
            g.apply(Continue).unwrap();
        }
        g.apply(Action::Ability {
            uid: workshop,
            index: 1,
        })
        .unwrap();
        play(&mut g, |g, m| target(g, m, p));
    }
    assert!(has(&g.runner.discard, p));
    let hardware = add(&mut g, "desperado");
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    activate(&mut g, workshop);
    play(&mut g, |g, m| target(g, m, hardware));
    assert_eq!(piece(&g, hardware).host, Some(workshop));
    g.trash_by(Runner, workshop).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, hardware));
    assert_eq!(piece(&g, hardware).power, 0);
}

#[test]
fn perfect_recall_cannot_protect_unseen_hq_cards_from_clan_vengeance() {
    ruling!(
        [1336],
        "Perfect Recall cannot protect unseen HQ cards from Clan Vengeance"
    );
    let mut g = setup();
    let p = rig(&mut g, "clan_vengeance");
    let q = add(&mut g, "pad_campaign");
    g.protected_titles.push((piece(&g, q).id, g.serial));
    g.piece_mut(p).unwrap().power = 1;
    approach(&mut g, "hq");
    activate(&mut g, p);
    settle(&mut g);
    assert!(has(&g.corp.discard, q));
}

#[test]
fn account_siphon_can_be_declined_and_is_unavailable_after_redirection() {
    ruling!(
        [1397],
        "Account Siphon can be declined and is unavailable on a redirected run"
    );
    for redirect in [false, true] {
        let mut g = setup();
        let card = if redirect {
            top(&mut g, "hostile_takeover")
        } else {
            add(&mut g, "hostile_takeover")
        };
        cast(&mut g, "account_siphon");
        if redirect {
            g.run.as_mut().unwrap().server = "rd".to_owned();
        }
        let mut asked = false;
        drive(&mut g, done, |_, m| {
            if m.contains(&Action::Runner(runner::Choice::Amount(5))) && m.contains(&Answer(false))
            {
                asked = true;
                return prefer(m, Answer(false));
            }
            prefer(m, Encounter(Choice::Steal))
        });
        assert_eq!(asked, !redirect);
        assert!(has(&g.runner.scored, card));
        assert_eq!(g.runner.tags, 0);
    }
}

#[test]
fn bank_job_pays_a_successful_run_on_a_remote_with_an_empty_root() {
    ruling!(
        [1398],
        "Bank Job pays a successful run on a remote with an empty root"
    );
    let mut g = setup();
    let p = rig(&mut g, "bank_job");
    let ice = put(&mut g, "ice_wall", "new");
    let server = remote(&g, ice);
    approach(&mut g, &server);
    drive(&mut g, done, |g, m| {
        m.iter().find(|a| view::action(g, a)["mode"] == 8).cloned()
    });
    assert_eq!(g.runner.credits, 38);
    assert!(has(&g.runner.discard, p));
}

#[test]
fn demolition_run_can_trash_an_agenda_instead_of_stealing_it() {
    ruling!(
        [1399],
        "Demolition Run can trash an agenda instead of stealing it"
    );
    let mut g = setup();
    let p = add(&mut g, "hostile_takeover");
    cast(&mut g, "demolition_run");
    drive(&mut g, done, |g, m| {
        site(m, "hq").or_else(|| {
            m.iter()
                .find(|a| view::action(g, a)["access"] == "trash")
                .cloned()
        })
    });
    assert!(has(&g.corp.discard, p));
    assert!(g.runner.scored.is_empty());
}

#[test]
fn no_one_home_can_allow_the_tag_and_prevent_the_damage_during_a_live_hq_access() {
    ruling!(
        [288],
        "During a live HQ access the Runner can prevent net damage and keep the tag"
    );
    let mut g = setup();
    add(&mut g, "snare");
    rig(&mut g, "no_one_home");
    grip(&mut g, 4);
    g.corp.credits = 20;
    cast(&mut g, "account_siphon");
    let mut bids = 0;
    let mut chose = false;
    drive(&mut g, done, |g, m| {
        if g.phase == Phase::Replace {
            return prefer(m, Answer(false));
        }
        if m.contains(&Action::Bid(0)) {
            bids += 1;
            return Some(Action::Bid(0));
        }
        if bids == 2 && m.contains(&Answer(false)) {
            chose = true;
            return Some(Answer(false));
        }
        prefer(m, Answer(true))
    });
    assert!(chose);
    assert!(g.run.is_none());
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.runner.hand.len(), 4);
}

fn snare_gallery(print: &str) -> (Game, Uid) {
    let mut g = setup();
    let forger = rig(&mut g, "forger");
    let gallery = rig(&mut g, "thunder_art_gallery");
    let held = add(&mut g, print);
    add(&mut g, "sure_gamble");
    let snare = add(&mut g, "snare");
    g.apply(Action::Run("hq".to_owned())).unwrap();
    let mut accepted = vec![];
    drive(
        &mut g,
        |g| {
            matches!(&g.runner_pending,Some(runner::Pending::Discount{source,..}) if *source==gallery)
                || done(g)
        },
        |g, m| {
            if m.contains(&Answer(true)) {
                if let Some(prompt) = g.prompt {
                    accepted.push(prompt.source);
                }
                return Some(Answer(true));
            }
            None
        },
    );
    assert_eq!(accepted, [snare, forger]);
    assert!(has(&g.runner.discard, forger));
    assert!(
        matches!(&g.runner_pending,Some(runner::Pending::Discount{source,..}) if *source==gallery)
    );
    (g, held)
}

#[test]
fn a_new_network_can_interrupt_snare_but_sports_hopper_has_no_window_to_draw() {
    ruling!(
        [593],
        "After Forger avoids the tag, a new Network interrupts Snare but Sports Hopper has no draw window"
    );
    for print in ["bio_modeled_network", "sports_hopper"] {
        let (mut g, p) = snare_gallery(print);
        drive(
            &mut g,
            |g| at(g, Window::Access) || done(g),
            |g, m| target(g, m, p).or_else(|| prefer(m, Answer(true))),
        );
        if print == "sports_hopper" {
            assert_eq!(g.reason.as_deref(), Some("flatline"));
            assert!(has(&g.rig, p));
        } else {
            assert!(has(&g.runner.discard, p));
            assert!(g.runner.hand.is_empty());
        }
        assert_eq!(g.runner.tags, 0);
    }
}

#[test]
fn restoring_after_tag_prevention_preserves_gallery_and_pending_snare_damage() {
    ruling!(
        [593],
        "Saving after avoiding Snare’s tag preserves the Gallery choice and pending net damage"
    );
    for accept in [true, false] {
        let (mut g, network) = snare_gallery("bio_modeled_network");
        let mut restored = super::super::ice_rows::restore(&g);
        let answer = if accept {
            target(&g, &g.actions(), network).unwrap()
        } else {
            Action::Runner(runner::Choice::Pass)
        };
        for game in [&mut g, &mut restored] {
            game.apply(answer.clone()).unwrap();
            if accept {
                let (p, _) = game
                    .incoming_damage()
                    .and_then(|d| d.selection(game))
                    .unwrap();
                assert_eq!(p.uid, network);
                game.apply(Answer(true)).unwrap();
                assert!(game.runner.hand.is_empty());
                assert!(has(&game.runner.discard, network));
                assert!(game.winner.is_none());
                assert!(at(game, Window::Access));
            } else {
                assert_eq!(game.reason.as_deref(), Some("flatline"));
            }
            assert_eq!(game.runner.tags, 0);
            assert_eq!(game.corp.credits, 26);
        }
        assert_eq!(
            serde_json::to_value(&g).unwrap(),
            serde_json::to_value(&restored).unwrap()
        );
    }
}

#[test]
fn hades_shard_replacing_archives_skips_both_extra_divide_and_conquer_breaches() {
    ruling!(
        [328],
        "Installing Hades Shard instead of breaching Archives skips Divide and Conquer’s extra breaches"
    );
    let mut g = setup();
    let shard = add(&mut g, "hades_shard");
    add(&mut g, "hostile_takeover");
    top(&mut g, "hostile_takeover");
    cast(&mut g, "divide_and_conquer");
    drive(&mut g, done, |_, m| prefer(m, Answer(true)));
    assert!(has(&g.rig, shard));
    assert_eq!(g.successful.servers(), ["archives"]);
    assert!(g.breached.is_empty());
    assert_eq!(g.runner.points, 0);
}

#[test]
fn fenris_hosting_smoke_gains_one_non_stealth_icebreaker_credit_next_turn() {
    ruling!(
        [339],
        "DJ Fenris hosting Smoke gains a non-stealth icebreaker credit starting next turn"
    );
    let mut g = setup();
    let fenris = add(&mut g, "dj_fenris");
    let breaker = rig(&mut g, "corroder");
    let guest = host_guest(&mut g, fenris, "ele_smoke_scovak_cynosure_of_the_net");
    let host = piece(&g, fenris);
    assert_eq!(host.credits, 0);
    assert!(!host.id.card().has_subtype("stealth"));
    g.begin_turn(Runner).unwrap();
    drive(&mut g, done, |_, _| None);
    assert_eq!(piece(&g, fenris).credits, 1);
    assert_eq!(piece(&g, guest).credits, 0);
    assert_eq!(crate::pay::ability(&g, breaker), g.runner.credits + 1);
    assert_eq!(crate::pay::stealth(&g, breaker), 0);
}

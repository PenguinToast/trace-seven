//! Source copy, instruction identity and cost timing survive forced rows.
use super::*;
use crate::corp_extra::orders::Choice as Order;

fn copy(g: &mut Game, donor: Uid) {
    approach(g, "hq");
    drive(
        g,
        |g| at(g, Window::EncounterIce),
        |_, m| prefer(m, Action::Select(donor)),
    );
}

fn count(g: &Game, uid: Uid) -> usize {
    run::live_subroutines(g, piece(g, uid)).count()
}

#[test]
fn loki_freezes_next_rows_and_does_not_copy_a_separate_definition_of_x() {
    ruling!(
        [241],
        "Loki freezes copied subroutines before becoming NEXT and cannot copy a separate definition of X"
    );
    for print in ["next_gold", "next_silver", "next_opal"] {
        let mut g = table();
        let loki = rez(&mut g, "loki", "hq");
        let donor = rez(&mut g, print, "rd");
        let p = rig(&mut g, "mimic");
        copy(&mut g, donor);
        assert!(g.ice_has_type(piece(&g, loki), "next"));
        if print == "next_gold" {
            arrow(&mut g, loki, 0);
            arrow(&mut g, loki, 1);
            assert!(g.winner.is_none());
            assert!(has(&g.rig, p));
        } else {
            assert_eq!(count(&g, loki), 2);
            assert_eq!(count(&g, donor), 2);
            rez(&mut g, "next_bronze", "hq");
            assert_eq!(count(&g, loki), 2);
        }
    }
    for stack in [1, 2] {
        let mut g = table();
        let ice = rez(&mut g, "loki", "hq");
        g.runner.deck.truncate(stack);
        encounter(&mut g, ice);
        arrow(&mut g, ice, 0);
        assert_eq!(ended(&g), stack == 1);
    }
}

#[test]
fn copied_mausolus_uses_lokis_advancement() {
    ruling!([320], "Copied Mausolus tests Loki’s own advancement");
    for n in [0, 3] {
        let mut g = table();
        let loki = rez(&mut g, "loki", "hq");
        let donor = rez(&mut g, "mausolus", "rd");
        g.piece_mut(loki).unwrap().advancement = n;
        g.piece_mut(donor).unwrap().advancement = 3 - n;
        copy(&mut g, donor);
        arrow(&mut g, loki, 2);
        assert_eq!(g.runner.tags, 1);
        assert_eq!(ended(&g), n == 3);
    }
}

#[test]
fn meridian_scores_the_original_with_wormhole_or_the_copy_with_loki() {
    ruling!(
        [342, 594],
        "Wormhole resolves Meridian but Loki copies it, changing which ice scores"
    );
    for print in ["wormhole", "loki"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let donor = rez(&mut g, "meridian", "rd");
        if print == "loki" {
            copy(&mut g, donor);
        } else {
            encounter(&mut g, ice);
        }
        arrow(&mut g, ice, 0);
        assert!(has(
            &g.runner.scored,
            if print == "loki" { ice } else { donor }
        ));
        assert_eq!(g.corp.credits, 30);
        assert!(!ended(&g));
    }
}

#[test]
fn banner_can_decline_costs_without_losing_the_remaining_subroutine_effects() {
    ruling!(
        [860, 866],
        "Banner allows declining a subroutine cost while leaving the other effects intact"
    );
    for print in ["meridian", "endless_eula"] {
        let mut g = table();
        let p = rig(&mut g, "banner");
        let ice = rez(&mut g, print, "hq");
        encounter(&mut g, ice);
        activate(&mut g, p);
        drive(
            &mut g,
            |g| ended(g) || at(g, Window::Movement),
            |_, m| {
                prefer(m, Answer(false))
                    .or_else(|| prefer(m, Encounter(Choice::Decline)))
                    .or_else(|| {
                        m.iter()
                            .find(|a| matches!(a, Encounter(Choice::Resolve(_))))
                            .cloned()
                    })
            },
        );
        assert!(g.installed().any(|p| p.uid == ice));
        assert_eq!(g.corp.credits, if print == "meridian" { 34 } else { 30 });
        assert_eq!(g.runner.credits, 28);
        assert!(!ended(&g));
    }
}

#[test]
fn wormhole_installs_inward_of_bloom_on_blooms_own_server() {
    ruling!([49], "Wormhole installs inward of Bloom on Bloom’s server");
    let mut g = table();
    let ice = rez(&mut g, "wormhole", "hq");
    let bloom = rez(&mut g, "bloom", "rd");
    let wall = add(&mut g, "ice_wall");
    encounter(&mut g, ice);
    fire(&mut g, ice, 0);
    play(&mut g, |g, m| {
        prefer(m, Encounter(Choice::Sub(1)))
            .or_else(|| prefer(m, Action::CorpChoice(Order::Subroutine(1))))
            .or_else(|| {
                m.iter()
                    .find(|a| {
                        matches!(a,Action::Install{uid,server:Some(_),..}if *uid==wall)
                            && view::action(g, a)["serverInstall"]["inwardFrom"] == g.uid(bloom)
                    })
                    .cloned()
            })
            .or_else(|| target(g, m, wall))
            .or_else(|| prefer(m, Answer(false)))
    });
    assert_eq!(
        g.server("rd")
            .unwrap()
            .ice
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [wall, bloom]
    );
}

#[test]
fn wormhole_redirects_to_mind_games_server_and_allows_a_paid_jack_out() {
    ruling!(
        [113, 970],
        "Wormhole’s Mind Game can move to Mind Game’s server and permits a paid jack out"
    );
    let mut g = table();
    let ice = rez(&mut g, "wormhole", "hq");
    let mind = rez(&mut g, "mind_game", "rd");
    g.begin_recording();
    let p = rig(&mut g, "mimic");
    encounter(&mut g, ice);
    fire(&mut g, ice, 0);
    play(&mut g, |g, m| {
        prefer(m, Action::Bid(i16::from(g.side == Corp)))
            .or_else(|| target(g, m, mind))
            .or_else(|| {
                prefer(
                    m,
                    Action::CorpChoice(Order::Server(trace7_cards::Central::Rd)),
                )
            })
            .or_else(|| target(g, m, p))
            .or_else(|| prefer(m, Answer(true)))
    });
    assert!(ended(&g));
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(&e.fact,crate::Occurrence::Redirected{server,..} if server=="rd"))
    );
    assert_eq!(g.runner.deck.last().unwrap().uid, p);
}

#[test]
fn metamorph_cannot_swap_bamboo_dome_out_of_rd() {
    ruling!([256, 972], "Metamorph cannot swap Bamboo Dome out of R&D");
    let mut g = table();
    let ice = rez(&mut g, "metamorph", "hq");
    let dome = put(&mut g, "bamboo_dome", "rd");
    put(&mut g, "prisec", "hq");
    encounter(&mut g, ice);
    fire(&mut g, ice, 0);
    play(&mut g, |g, m| {
        assert!(target(g, m, dome).is_none());
        None
    });
    assert!(has(&g.server("rd").unwrap().root, dome));
}

#[test]
fn declining_mirajus_draw_still_shuffles_an_hq_card() {
    ruling!([243], "Declining Mirāju’s draw still shuffles one HQ card");
    let mut g = table();
    let ice = rez(&mut g, "miraju", "hq");
    let q = add(&mut g, "hedge_fund");
    encounter(&mut g, ice);
    fire(&mut g, ice, 0);
    play(&mut g, |g, m| {
        target(g, m, q).or_else(|| prefer(m, Answer(false)))
    });
    assert!(has(&g.corp.deck, q));
    assert!(g.corp.hand.is_empty());
}

#[test]
fn laamb_changes_lotus_field_too_late_for_curupira_or_paperclip() {
    ruling!(
        [307, 938],
        "Laamb paints stronger ice too late to trigger Curupira or Paperclip"
    );
    let mut g = table();
    rez(&mut g, "lotus_field", "hq");
    let p = rig(&mut g, "curupira");
    g.piece_mut(p).unwrap().power = 3;
    rig(&mut g, "laamb");
    let h = discard(&mut g, "paperclip");
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, m| prefer(m, Answer(true)));
    assert_eq!(g.runner.credits, 28);
    assert!(has(&g.runner.discard, h));
    assert_eq!(piece(&g, p).power, 3);
    assert!(g.successful.is_empty());
}

#[test]
fn paintbrush_expires_at_turn_change_without_a_run() {
    ruling!(
        [1257],
        "Paintbrush expires when a new turn begins even without a run"
    );
    let mut g = table();
    let ice = rez(&mut g, "quandary", "hq");
    let p = rig(&mut g, "paintbrush");
    activate(&mut g, p);
    play(&mut g, |g, m| {
        target(g, m, ice)
            .or_else(|| prefer(m, Action::Runner(runner::Choice::Subtype("barrier".into()))))
    });
    assert!(g.ice_has_type(piece(&g, ice), "barrier"));
    g.begin_turn(Corp).unwrap();
    assert!(!g.ice_has_type(piece(&g, ice), "barrier"));
}

#[test]
fn archer_keeps_braintrust_discount_and_send_a_message_waives_the_forfeit() {
    ruling!(
        [549, 577, 1391],
        "Archer keeps Braintrust’s discount when forfeiting it. Send a Message ignores all costs"
    );
    let mut g = table();
    let ice = put(&mut g, "archer", "hq");
    let agenda = scored(&mut g, "braintrust");
    g.piece_mut(agenda).unwrap().agenda = 1;
    let cost = g.discounted_rez_cost(piece(&g, ice), 0).unwrap();
    g.begin_rez(ice, cost).unwrap();
    settle(&mut g);
    assert!(piece(&g, ice).rezzed);
    assert_eq!(g.corp.credits, 27);
    let other = put(&mut g, "archer", "rd");
    let message = put(&mut g, "send_a_message", "new");
    g.piece_mut(message).unwrap().advancement = 5;
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
    g.corp_apply(Action::Score(message)).unwrap();
    play(&mut g, |g, m| target(g, m, other));
    assert!(piece(&g, other).rezzed);
    assert_eq!(g.corp.scored.len(), 1);
    assert_eq!(g.corp.credits, 27);
}

#[test]
fn forfeiting_for_archer_drops_threat_before_s_dobrado_checks_it() {
    ruling!(
        [925],
        "Forfeiting an agenda on Archer rez drops the threat below S-Dobrado’s threshold"
    );
    let mut g = table();
    let ice = put(&mut g, "archer", "hq");
    for _ in 0..2 {
        scored(&mut g, "braintrust");
    }
    rez(&mut g, "vanilla", "hq");
    cast(&mut g, "s_dobrado");
    drive(&mut g, done, |_, m| {
        m.iter()
            .find(|a| matches!(a,Action::Rez{uid,..}if *uid==ice))
            .cloned()
    });
    assert!(piece(&g, ice).rezzed);
    assert!(g.successful.is_empty());
    assert_eq!(g.corp.scored.len(), 1);
}

#[test]
fn tmi_allows_a_second_rez_after_a_tied_trace_in_one_approach() {
    ruling!(
        [1388],
        "TMI can be rezzed again in the same approach after a tied trace"
    );
    let mut g = table();
    let ice = put(&mut g, "tmi", "hq");
    approach(&mut g, "hq");
    let mut count = 0;
    drive(&mut g, ended, |g, m| {
        if count < 2
            && let Some(a) = m
                .iter()
                .find(|a| matches!(a,Action::Rez{uid,..}if *uid==ice))
        {
            count += 1;
            return Some(a.clone());
        }
        prefer(
            m,
            Action::Bid(if g.side == Runner && count == 1 { 2 } else { 0 }),
        )
    });
    assert_eq!(count, 2);
    assert!(piece(&g, ice).rezzed);
    assert!(g.successful.is_empty());
}

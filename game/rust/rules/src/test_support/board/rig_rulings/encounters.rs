//! Historical Runner windows where passive effects and paid abilities meet.
use super::*;
fn subtype(s: &'static str) -> Action {
    Action::Runner(runner::Choice::Subtype(s.into()))
}
fn row_count(g: &Game) -> usize {
    g.run.as_ref().unwrap().subs.len()
}

#[test]
fn panchatantra_offers_only_real_secondary_subtypes() {
    ruling!(
        [145],
        "Panchatantra offers real subtypes but excludes sentry, code gate and barrier"
    );
    let mut g = table();
    let ice = rez(&mut g, "ice_wall", "hq");
    rig(&mut g, "panchatantra");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce),
        |g, m| {
            for a in m {
                if let Action::Runner(runner::Choice::Subtype(s)) = a {
                    assert!(g.secondary_subtypes().contains(&s.as_ref()));
                    assert!(!matches!(
                        s.as_ref(),
                        "sentry" | "code gate" | "barrier" | "unicorn"
                    ));
                }
            }
            prefer(m, subtype("bioroid"))
        },
    );
    assert!(g.ice_has_type(piece(&g, ice), "bioroid"));
}

#[test]
fn hivemind_and_cookbook_only_derez_when_cookbook_precedes_tranquilizer() {
    ruling!(
        [475],
        "With Hivemind sharing one virus, ordering Cookbook first derezzes Tranquilizer’s host"
    );
    for first in ["cookbook", "tranquilizer"] {
        let mut g = table();
        let ice = rez(&mut g, "vanilla", "hq");
        let hive = rig(&mut g, "hivemind");
        g.piece_mut(hive).unwrap().virus = 1;
        let book = rig(&mut g, "cookbook");
        let p = add(&mut g, "tranquilizer");
        runner::install_free(&mut g, p).unwrap();
        play(&mut g, |g, m| {
            target(g, m, if first == "cookbook" { book } else { p })
        });
        assert_eq!(g.viruses(piece(&g, p)), 3);
        assert_eq!(piece(&g, ice).rezzed, first == "tranquilizer");
    }
}

#[test]
fn brahman_can_save_faerie_when_both_broke_cobra_rows() {
    ruling!(
        [173],
        "Brahman can save Faerie at encounter end when both broke subroutines"
    );
    let mut g = table();
    let p = rig(&mut g, "brahman");
    let faerie = rig(&mut g, "faerie");
    let ice = rez(&mut g, "cobra", "hq");
    encounter(&mut g, ice);
    assert_eq!(row_count(&g), 2);
    for (s, uid) in g.run.as_mut().unwrap().subs.iter_mut().zip([p, faerie]) {
        s.broken = true;
        s.by = Some(uid);
    }
    drive(&mut g, ended, |_, m| {
        prefer(m, Action::Runner(runner::Choice::Order(p)))
            .or_else(|| prefer(m, Action::Runner(runner::Choice::Pick(faerie))))
    });
    assert_eq!(g.runner.deck[0].uid, faerie);
}

#[test]
fn persephone_mills_one_stack_card_for_two_fired_zed_rows() {
    ruling!(
        [222],
        "Persephone mills one stack card for two R&D cards after two subroutines fire"
    );
    let mut g = table();
    rez(&mut g, "zed_1_0", "hq");
    rig(&mut g, "persephone");
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, m| prefer(m, Answer(true)));
    assert_eq!((g.runner.deck.len(), g.corp.deck.len()), (7, 6));
}

#[test]
fn a_broken_suppressed_janus_row_does_not_suppress_a_fourth() {
    ruling!(
        [239],
        "Breaking one of three suppressed Janus subroutines leaves the fourth live"
    );
    let mut g = table();
    let p = rig(&mut g, "mass_driver");
    rez(&mut g, "janus_1_0", "hq");
    grip(&mut g, 1);
    approach(&mut g, "hq");
    g.trigger(p, Event::FullBreak).unwrap();
    settle(&mut g);
    drive(&mut g, ended, |g, m| {
        if g.runner.clicks == 4 {
            prefer(m, Encounter(Choice::ClickBreak(1)))
        } else {
            None
        }
    });
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.runner.core, 1);
}

#[test]
fn passing_formicary_reopens_server_approach_for_the_second_copy() {
    ruling!(
        [354],
        "Passing one Formicary creates another approach for a second Formicary"
    );
    let mut g = table();
    let a = put(&mut g, "formicary", "rd");
    let b = put(&mut g, "formicary", "archives");
    grip(&mut g, 4);
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, m| {
        prefer(m, Answer(true)).or_else(|| {
            m.iter()
                .find(|a| matches!(a, Encounter(Choice::TakeDamage(_))))
                .cloned()
        })
    });
    assert!(piece(&g, a).rezzed && piece(&g, b).rezzed);
    assert!(!g.successful.is_empty());
    assert!(g.runner.hand.is_empty());
}

#[test]
fn sync_bre_does_not_omit_information_siftings_last_chosen_access() {
    ruling!(
        [976],
        "Information Sifting replaces the breach, so SYNC BRE cannot omit the chosen pile’s last access"
    );
    let mut g = table();
    let a = add(&mut g, "hostile_takeover");
    add(&mut g, "hedge_fund");
    rez(&mut g, "sync_bre", "hq");
    cast(&mut g, "information_sifting");
    drive(&mut g, done, |g, m| {
        target(g, m, a)
            .or_else(|| prefer(m, Action::Runner(runner::Choice::Amount(0))))
            .or_else(|| prefer(m, Encounter(Choice::Steal)))
            .or_else(|| prefer(m, Answer(false)))
    });
    assert!(has(&g.runner.scored, a));
    assert_eq!(g.runner.tags, 1);
}

#[test]
fn holmegaard_stops_breach_and_its_replacement_only_when_the_trace_succeeds() {
    ruling!(
        [217],
        "Holmegaard only prevents the attacked breach and its replacement on a successful trace"
    );
    for tie in [false, true] {
        let mut g = table();
        let ice = rez(&mut g, "holmegaard", "hq");
        encounter(&mut g, ice);
        fire(&mut g, ice, 0);
        play(&mut g, |g, m| {
            prefer(m, Action::Bid(if tie && g.side == Runner { 4 } else { 0 }))
        });
        let r = g.run.as_ref().unwrap();
        assert_eq!(r.prevent_breach, !tie);
        assert_eq!(r.access_blocked(), !tie);
    }
}

#[test]
fn afterimage_bypass_allows_copycat_redirect_after_passing_cobra() {
    ruling!(
        [1128],
        "Afterimage bypass still passes the sentry and permits Copycat’s redirect"
    );
    let mut g = table();
    let p = rig(&mut g, "copycat");
    rig(&mut g, "ghost_runner");
    rig(&mut g, "afterimage");
    rez(&mut g, "cobra", "hq");
    rez(&mut g, "cobra", "rd");
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, m| prefer(m, Answer(true)));
    assert!(has(&g.runner.discard, p));
    assert!(g.successful.servers().iter().any(|s| s == "rd"));
}

#[test]
fn snitch_can_jack_out_even_after_zaibatsu_prevents_the_expose() {
    ruling!(
        [1278],
        "Snitch can jack out at the outer ice even after Zaibatsu prevents the expose"
    );
    let mut g = table();
    let z = rez(&mut g, "zaibatsu_loyalty", "new");
    put(&mut g, "vanilla", "hq");
    rig(&mut g, "snitch");
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, m| {
        prefer(
            m,
            Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(1)),
        )
        .or_else(|| prefer(m, Encounter(Choice::JackOut)))
        .or_else(|| prefer(m, Answer(true)))
    });
    assert!(g.successful.is_empty());
    assert!(g.corp.credits == 29 || has(&g.corp.discard, z));
}

#[test]
fn only_the_original_passed_ice_triggers_after_inversificator_moves_it() {
    ruling!(
        [348, 356, 828, 964, 965],
        "Only the original ice triggers pass abilities even when swapped away"
    );
    for print in ["thimblerig", "quandary"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let b = rez(
            &mut g,
            if print == "quandary" {
                "thimblerig"
            } else {
                "vanilla"
            },
            "rd",
        );
        let k = rez(&mut g, "kakugo", "archives");
        let spare = add(&mut g, "kakugo");
        let p = rig(&mut g, "inversificator");
        grip(&mut g, 1);
        encounter(&mut g, ice);
        g.run.as_mut().unwrap().last_encountered = Some(ice);
        let row = &mut g.run.as_mut().unwrap().subs[0];
        row.broken = true;
        row.by = Some(p);
        drive(
            &mut g,
            |g| at(g, Window::Movement) || ended(g),
            |g, m| {
                assert!(target(g, m, spare).is_none());
                target(g, m, if g.side == Runner { b } else { k })
                    .or_else(|| prefer(m, Answer(true)))
            },
        );
        assert_eq!(g.runner.hand.len(), 1);
        assert!(has(&g.server("hq").unwrap().ice, b));
        let to = if print == "thimblerig" {
            "archives"
        } else {
            "rd"
        };
        assert!(has(&g.server(to).unwrap().ice, ice));
    }
}

#[test]
fn clot_checks_new_agenda_at_score_time_after_its_final_advancements() {
    ruling!(
        [559],
        "Clot present before the final advancements blocks a newly installed agenda"
    );
    for clot in [false, true] {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        let agenda = put(&mut g, "hostile_takeover", "new");
        if clot {
            rig(&mut g, "clot");
        }
        g.place_advancement(agenda, 2).unwrap();
        assert_eq!(g.may_score_installed(piece(&g, agenda)), !clot);
    }
}

#[test]
fn berserker_counts_galahad_rows_in_active_player_order() {
    ruling!(
        [221],
        "Berserker counts Galahad before or after it gains subroutines according to turn order"
    );
    for active in [Runner, Corp] {
        let mut g = table();
        rez(&mut g, "galahad", "hq");
        let p = rig(&mut g, "berserker");
        g.active = active;
        let q = add(&mut g, "lancelot");
        let base = piece(&g, p).id.card().strength.unwrap();
        let mut high = 0;
        approach(&mut g, "hq");
        drive(
            &mut g,
            |g| {
                if at(g, Window::EncounterIce) {
                    high = high.max(run::strength(g, p).unwrap());
                }
                ended(g)
            },
            |g, m| target(g, m, q),
        );
        assert_eq!(high, base + if active == Runner { 1 } else { 2 });
        assert_eq!(run::strength(&g, p), Some(base));
    }
}

#[test]
fn tithonium_trashes_pawn_but_keeps_oversight_as_a_condition() {
    ruling!(
        [259],
        "Rezzing Tithonium trashes hosted Pawn, but Oversight AI can stay as a condition"
    );
    let mut g = table();
    let ice = put(&mut g, "tithonium", "hq");
    let p = rig(&mut g, "pawn");
    activate(&mut g, p);
    pass(&mut g);
    assert_eq!(piece(&g, p).host, Some(ice));
    g.side = Corp;
    g.active = Corp;
    let op = cast(&mut g, "oversight_ai");
    pass(&mut g);
    assert!(piece(&g, ice).rezzed);
    assert!(has(&g.runner.discard, p));
    assert_eq!(piece(&g, op).host, Some(ice));
}

#[test]
fn cloak_cannot_install_paperclip_but_pays_for_a_short_pump_with_no_breaks() {
    ruling!(
        [75],
        "Cloak cannot install Paperclip and a small boost alone breaks nothing"
    );
    for affordable in [false, true] {
        let mut g = table();
        rez(&mut g, "curtain_wall", "hq");
        let p = discard(&mut g, "paperclip");
        rig(&mut g, "cloak");
        g.runner.credits = piece(&g, p).id.card().cost.unwrap() - i16::from(!affordable);
        approach(&mut g, "hq");
        drive(
            &mut g,
            |g| at(g, Window::EncounterIce) && g.side == Runner,
            |_, m| {
                prefer(m, Action::Runner(runner::Choice::Keep)).or_else(|| prefer(m, Answer(true)))
            },
        );
        if !affordable {
            assert!(has(&g.runner.discard, p));
            continue;
        }
        assert!(has(&g.rig, p));
        g.apply(Encounter(Choice::Pump {
            uid: p,
            cost: 0,
            amount: 0,
        }))
        .unwrap();
        play(&mut g, |_, m| {
            prefer(m, Action::Runner(runner::Choice::Amount(1)))
        });
        assert!(run::strength(&g, p).unwrap() > piece(&g, p).id.card().strength.unwrap());
        assert!(g.run.as_ref().unwrap().subs.iter().all(|s| !s.broken));
    }
}

#[test]
fn null_cannot_reinstall_paperclip_trashed_during_the_same_encounter() {
    ruling!(
        [75],
        "Paperclip trashed by Null was not in the heap when the encounter began"
    );
    let mut g = table();
    g.runner.identity.id = id("null_whistleblower").unwrap();
    rez(&mut g, "ice_wall", "hq");
    let p = add(&mut g, "paperclip");
    approach(&mut g, "hq");
    drive(&mut g, ended, |g, m| {
        target(g, m, p).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.runner.discard, p));
}

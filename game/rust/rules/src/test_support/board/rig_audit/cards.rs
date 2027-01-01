//! Cross-card regressions from tests/engine/runnerCardsAudit.test.ts.
use super::super::{identity::identity, roots::site};
use super::outcomes::fixture;
use super::*;

// runnerCardsAudit:5
#[test]
fn restricted_program_credits_leave_the_activation_price_for_the_pool() {
    let mut b = fixture();
    let cafe = rig(&mut b, "paules_cafe");
    let program = hand(&mut b, "cleaver");
    ability(&mut b, cafe);
    if has(&b.game.runner.hand, program) {
        take(&mut b, program);
    }
    finish(&mut b);
    assert_eq!(piece(&b, program).host, Some(cafe));
    b.game.runner.credits = 3;
    let activate = Action::Ability {
        uid: cafe,
        index: 1,
    };
    let quote = |b: &Board| {
        let index = b
            .game
            .actions()
            .iter()
            .position(|a| a == &activate)
            .expect("hosted installation offer");
        b.offers()[index]["terms"].clone()
    };
    assert_eq!(quote(&b)["detail"]["key"], "No card can be installed now");
    let bank = rig(&mut b, "paladin_poemu");
    edit(&mut b, bank).credits = 3;
    b.game.runner.credits = 1;
    let terms = quote(&b);
    assert_eq!(terms["cost"]["args"]["0"], 4);
    assert_eq!(terms["detail"]["args"], serde_json::json!({"0":1,"1":3}));
    assert_eq!(
        terms["effect"]["args"]["0"],
        crate::view::printed_title(piece(&b, program).id)
    );
    exact(&mut b, activate);
    if !installed(&b, program) {
        take(&mut b, program);
    }
    finish(&mut b);
    assert!(installed(&b, program));
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(piece(&b, bank).credits, 0);
}

// runnerCardsAudit:44
#[test]
fn accumulating_virus_counters_derezzes_the_host_and_pays_saci_once() {
    let mut b = fixture();
    let ice = live(&mut b, "palisade", "hq");
    for name in ["saci", "tranquilizer"] {
        let card = hand(&mut b, name);
        begin_install(&mut b, card);
        if piece(&b, card).host.is_none() {
            take(&mut b, ice);
        }
        finish(&mut b);
        assert_eq!(piece(&b, card).host, Some(ice));
    }
    let before = b.game.runner.credits;
    for i in 1..=3 {
        start(&mut b);
        finish(&mut b);
        assert_eq!(piece(&b, ice).rezzed, i == 1);
        assert_eq!(b.game.runner.credits, before + if i == 1 { 0 } else { 3 });
    }
}

// runnerCardsAudit:54
#[test]
fn the_first_grip_trash_is_remembered_before_its_observers_enter_play() {
    let mut b = fixture();
    hand(&mut b, "sure_gamble");
    b.game.trash_hand(Runner).unwrap();
    settle(&mut b);
    let draw = rig(&mut b, "aniccam");
    let drive = rig(&mut b, "buffer_drive");
    let second = hand(&mut b, "overclock");
    b.game.trash_hand(Runner).unwrap();
    settle(&mut b);
    assert!(has(&b.game.runner.discard, second));
    assert!(b.game.runner.hand.is_empty());
    assert!(b.game.runner_pending.is_none());
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    finish(&mut b);
    let saved = hand(&mut b, "sure_gamble");
    let lost = hand(&mut b, "overclock");
    b.game.trash_hand(Runner).unwrap();
    settle(&mut b);
    let menu = b.game.actions();
    if menu.contains(&Action::Runner(Pick::Order(drive))) {
        assert!(menu.contains(&Action::Runner(Pick::Order(draw))));
        exact(&mut b, Action::Runner(Pick::Order(drive)));
    }
    assert!(offered(&b, lost).is_some());
    take(&mut b, saved);
    finish(&mut b);
    assert_eq!(b.game.runner.hand.len(), 1);
    assert!(has(&b.game.runner.discard, lost));
    assert_eq!(b.game.runner.deck.last().unwrap().uid, saved);
}

// runnerCardsAudit:73
#[test]
fn both_swap_picks_refer_to_the_hidden_ice_by_location_alone() {
    let mut b = fixture();
    let from = install(&mut b, "palisade", "hq");
    let to = install(&mut b, "whitespace", "rd");
    let program = rig(&mut b, "cordyceps");
    // Select through the canonical menu so a one-target automatic
    // second pick cannot skip its private prompt/label assertions.
    b.game.manual_windows[Runner as usize] = true;
    let mut picks = [from, to].into_iter();
    super::super::program_audit::run_to_end(&mut b.game, "hq", |g| {
        let uid = *picks.as_slice().first()?;
        let pick = Action::Runner(Pick::Pick(uid));
        let menu = g.actions();
        let index = menu.iter().position(|a| a == &pick)?;
        assert_eq!(g.side, Runner);
        let view = crate::view::view(g, Runner, &menu);
        let row = &view["actions"][index];
        assert_eq!(row["card"], g.uid(uid));
        assert!(row.get("id").is_none(), "{row}");
        for name in ["palisade", "whitespace"] {
            for message in [&view["promptMessage"], &row["labelMessage"]] {
                assert!(message.is_object(), "{row}");
                assert!(
                    !message.to_string().to_ascii_lowercase().contains(name),
                    "{message}"
                );
            }
        }
        picks.next();
        Some(pick)
    });
    assert_eq!(picks.len(), 0);
    assert_eq!(site(&b, from), "rd");
    assert_eq!(site(&b, to), "hq");
    assert_eq!(piece(&b, program).virus, 1);
}

// runnerCardsAudit:96
#[test]
fn earlier_virus_install_uses_the_turn_limit_before_the_nihilist_arrives() {
    let mut b = fixture();
    rig(&mut b, "pelangi");
    let resource = rig(&mut b, "the_nihilist");
    rig(&mut b, "cordyceps");
    assert_eq!(piece(&b, resource).virus, 0);
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    finish(&mut b);
    rig(&mut b, "fermenter");
    assert_eq!(piece(&b, resource).virus, 2);
}

// runnerCardsAudit:126
#[test]
fn a_mark_success_counts_toward_the_second_run_click_and_returns_the_program() {
    let mut b = fixture();
    identity(&mut b, "nyusha_sable_sintashta_symphonic_prodigy");
    let host = install(&mut b, "palisade", "rd");
    let p = hand(&mut b, "pichacao");
    begin_install(&mut b, p);
    if piece(&b, p).host.is_none() {
        take(&mut b, host);
    }
    finish(&mut b);
    assert_eq!(piece(&b, p).host, Some(host));
    b.game.runner_state.this_turn.mark = Some("hq".into());
    let clicks = b.game.runner.clicks;
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    settle(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.clicks, clicks + 1);
    run::start(&mut b.game, "rd", None, trace7_cards::Run::ANY).unwrap();
    settle(&mut b);
    through(&mut b, |b| b.game.actions().contains(&Action::Answer(true)));
    yes(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.clicks, clicks + 2);
    assert!(has(&b.game.runner.hand, p));
    assert_eq!(piece(&b, p).host, None);
}

// runnerCardsAudit:139
#[test]
fn choosing_charge_requires_exactly_one_of_the_two_powered_targets() {
    let mut b = fixture();
    let room = rig(&mut b, "stoneship_chart_room");
    let vial = rig(&mut b, "poison_vial");
    let boat = rig(&mut b, "endurance");
    exact(
        &mut b,
        Action::Ability {
            uid: room,
            index: 1,
        },
    );
    assert_eq!(b.game.actions().len(), 2);
    assert!(offered(&b, vial).is_some());
    take(&mut b, boat);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, room));
    assert_eq!(piece(&b, boat).power, 4);
    assert_eq!(piece(&b, vial).power, 3);
}

// runnerCardsAudit:150
#[test]
fn the_second_virus_title_is_selected_before_either_program_is_hosted() {
    let mut b = fixture();
    let other = top(&mut b, "cordyceps");
    let spare = top(&mut b, "pelangi");
    let first = top(&mut b, "pelangi");
    let host = hand(&mut b, "asmund_pudlat");
    begin_install(&mut b, host);
    take(&mut b, first);
    assert_eq!(piece(&b, first).host, None);
    assert!(has(&b.game.runner.deck, first));
    assert!(offered(&b, first).is_none());
    assert!(offered(&b, spare).is_none());
    take(&mut b, other);
    finish(&mut b);
    assert_eq!(
        b.game
            .hosted
            .iter()
            .filter(|p| p.host == Some(host))
            .count(),
        2
    );
    assert_eq!(piece(&b, first).host, Some(host));
    assert_eq!(piece(&b, other).host, Some(host));
    assert!(has(&b.game.runner.deck, spare));
}

// runnerCardsAudit:257
#[test]
fn the_turn_strength_grant_survives_the_departed_resource_only_this_turn() {
    let mut b = fixture();
    let support = rig(&mut b, "cybertrooper_talut");
    let program = rig(&mut b, "cleaver");
    let base = piece(&b, program).id.card().strength.unwrap();
    assert_eq!(strength(&b, program), base + 2);
    b.game.trash(support).unwrap();
    settle(&mut b);
    assert!(has(&b.game.runner.discard, support));
    assert_eq!(strength(&b, program), base + 2);
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    finish(&mut b);
    assert_eq!(strength(&b, program), base);
}

fn full(b: &Board, source: Uid) -> Option<Action> {
    b.game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Encounter(run::Choice::FullBreak{uid,..}) if *uid==source))
}

// runnerCardsAudit:170
#[test]
fn hush_installed_during_an_encounter_preserves_the_printed_break_and_its_breaker() {
    let mut b = fixture();
    let ice = live(&mut b, "envelopment", "hq");
    rig(&mut b, "stick_and_poke");
    let boat = rig(&mut b, "endurance");
    let smc = rig(&mut b, "self_modifying_code");
    let hush = top(&mut b, "hush");
    b.hold(Runner, "encounter-ice");
    b.run("hq");
    through(&mut b, |b| {
        b.game.actions().contains(&Action::Ability {
            uid: boat,
            index: 0,
        })
    });
    let r = b.game.run.as_ref().unwrap();
    assert_eq!(r.subs.len(), 6);
    let printed = r.row_id(5).unwrap();
    super::runs::break_with(&mut b, boat, 5);
    through(&mut b, |b| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..}if *uid==smc))
    });
    ability(&mut b, smc);
    for uid in [hush, ice] {
        if offered(&b, uid).is_some() {
            take(&mut b, uid);
        }
    }
    through(&mut b, |b| {
        b.game.run.as_ref().is_some_and(|r| r.subs.len() == 1)
    });
    assert!(has(&b.game.runner.discard, smc));
    assert!(installed(&b, ice));
    assert_eq!(piece(&b, hush).host, Some(ice));
    let r = b.game.run.as_ref().unwrap();
    assert_eq!(r.row_id(0), Some(printed));
    assert!(r.subs[0].broken);
    assert_eq!(r.subs[0].by, Some(boat));
    finish(&mut b);
    assert!(installed(&b, ice));
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
}

// runnerCardsAudit:195
#[test]
fn a_forced_encounter_checks_the_ice_host_and_mark_without_redirecting_the_run() {
    for name in ["living_mural", "tunnel_vision"] {
        let mut b = fixture();
        let ice = live(&mut b, "karuna", "rd");
        let program = hand(&mut b, name);
        begin_install(&mut b, program);
        if !installed(&b, program) {
            take(&mut b, ice);
        }
        finish(&mut b);
        b.game.runner_state.this_turn.mark = Some("rd".into());
        run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
        run::encounter_ice(&mut b.game, ice).unwrap();
        settle(&mut b);
        through(&mut b, |b| full(b, program).is_some());
        let r = b.game.run.as_ref().unwrap();
        assert_eq!(r.ice, Some(ice));
        assert_eq!(r.server, "hq");
        let a = full(&b, program).unwrap();
        exact(&mut b, a);
        finish(&mut b);
        assert_eq!(b.game.this_turn.successful.servers(), ["hq"], "{name}");
    }
}

// runnerCardsAudit:214
#[test]
fn an_inserted_stop_is_not_one_of_the_two_paid_breaks() {
    let mut b = fixture();
    let ice = live(&mut b, "envelopment", "hq");
    edit(&mut b, ice).power = 1;
    let breaker = rig(&mut b, "marjanah");
    // Use the real partial-break reaction as the suspension point for
    // the source audit's injected power gain between paid activations.
    rig(&mut b, "e3_feedback_implants");
    b.hold(Runner, "encounter-ice");
    b.run("hq");
    through(&mut b, |b| full(b, breaker).is_some());
    let r = b.game.run.as_ref().unwrap();
    assert_eq!(r.subs.len(), 2);
    let printed = r.row_id(1).unwrap();
    let a = full(&b, breaker).unwrap();
    exact(&mut b, a);
    assert!(b.game.offered_break().is_some());
    b.game.add_power(ice, 1).unwrap();
    run::resume(&mut b.game).unwrap();
    assert_eq!(b.game.run.as_ref().unwrap().row_index(printed), Some(2));
    decline(&mut b);
    if b.game.offered_break().is_some() {
        decline(&mut b);
    }
    let r = b.game.run.as_ref().unwrap();
    assert_eq!(
        r.subs.iter().map(|s| s.broken).collect::<Vec<_>>(),
        [true, false, true]
    );
    assert_eq!(r.subs[2].by, Some(breaker));
    assert!(!r.fully_broken());
    finish(&mut b);
    assert!(b.game.this_turn.successful.is_empty());
    assert!(installed(&b, ice));
}

// runnerCardsAudit:240
#[test]
fn only_an_actual_spend_of_the_last_prevention_or_access_counter_powers_the_back() {
    for name in ["wake_implant_v2a_jrj", "airbladex_jsrf_ed"] {
        let mut b = fixture();
        let resource = rig(&mut b, "the_back");
        hand(&mut b, "sure_gamble");
        let hardware = rig(&mut b, name);
        edit(&mut b, hardware).power = 1;
        for spend in [false, true] {
            if name == "wake_implant_v2a_jrj" {
                b.run("rd");
                let answer = Action::Runner(Pick::Confirm(spend));
                through(&mut b, |b| b.game.actions().contains(&answer));
                exact(&mut b, answer);
            } else {
                run::start(&mut b.game, "rd", None, trace7_cards::Run::ANY).unwrap();
                b.game.damage(1, Damage::Net).unwrap();
                exact(&mut b, Action::Prevent(usize::from(spend)));
            }
            finish(&mut b);
            assert_eq!(piece(&b, hardware).power, i16::from(!spend), "{name}");
            assert_eq!(piece(&b, resource).power, i16::from(spend), "{name}");
        }
    }
}

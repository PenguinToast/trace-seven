//! Ashes action rulings use the printed costs and active priorities.
use super::*;

// Early:21
#[test]
fn a_resource_being_trashed_can_fund_its_own_cost_but_cannot_react_to_play() {
    ruling!(
        [360, 405],
        "Isolation pays from a resource still available for its simultaneous trash cost (Dadiana fixture)"
    );
    let mut b = fixture(Runner);
    let resource = put(&mut b, "mystic_maemi");
    edit(&mut b, resource).credits = 2;
    b.game.runner.credits = 0;
    cast(&mut b, "isolation", &[Card(resource)]);
    assert!(has(&b.game.runner.discard, resource));
    assert_eq!(b.game.runner.credits, 7);
    let source = put(&mut b, "dadiana_chacon");
    b.game.runner.credits = 2;
    cast(&mut b, "isolation", &[Card(source)]);
    assert!(has(&b.game.runner.discard, source));
    assert_eq!(b.game.runner.credits, 7);
    assert!(b.game.winner.is_none());
}

// Early:44
#[test]
fn the_next_main_access_bonus_needs_ice_and_does_not_expire_on_archives() {
    ruling!(
        [363],
        "Climactic Showdown needs ice and benefits the next HQ or R&D breach only"
    );
    let mut b = fixture(Runner);
    put(&mut b, "climactic_showdown");
    start(&mut b);
    complete(&mut b, &[]);
    assert!(b.game.runner_state.next_main_access.is_empty());
    put(&mut b, "climactic_showdown");
    let _wall = live(&mut b, "palisade", "archives");
    complete(&mut b, &[]);
    start(&mut b);
    complete(&mut b, &[Branch(false)]);
    grip(&mut b, "hedge_fund", 4);
    deck(&mut b, "hedge_fund", 4);
    breach(&mut b, Central::Archives, &[]);
    assert_eq!(b.game.runner_state.next_main_access.len(), 1);
    breach(&mut b, Central::Hq, &[]);
    assert!(b.game.runner_state.next_main_access.is_empty());
    assert_eq!(b.accesses.len(), 3);
    breach(&mut b, Central::Rd, &[]);
    assert_eq!(b.accesses.len(), 4);
}

// Early:63
#[test]
fn a_forced_encounter_after_success_can_still_spend_encounter_program_money() {
    ruling!(
        [364],
        "Fencer can fund a program in a forced encounter after success (forced encounter fixture)"
    );
    let mut b = fixture(Runner);
    let bank = put(&mut b, "fencer_fueno");
    let program = put(&mut b, "cleaver");
    edit(&mut b, bank).credits = 2;
    b.game.runner.credits = 0;
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    assert_eq!(pay::ability(&b.game, program), 0);
    let r = b.game.run.as_mut().unwrap();
    r.successful = true;
    r.phase = run::Window::EncounterIce;
    pay::ability_pay(&mut b.game, program, 2).unwrap();
    assert_eq!(piece(&b, bank).credits, 0);
}

// Early:76
#[test]
fn an_empty_corp_deck_cannot_pay_to_deny_a_virus_funded_draw() {
    ruling!([365], "An empty R&D cannot pay to stop The Nihilist draw");
    let mut b = fixture(Runner);
    let source = put(&mut b, "the_nihilist");
    edit(&mut b, source).virus = 2;
    deck(&mut b, "sure_gamble", 2);
    start(&mut b);
    complete(&mut b, &[Card(source), Answer(true)]);
    assert_eq!(b.game.runner.hand.len(), 2);
}

// Early:128
#[test]
fn baklan_takes_a_tag_even_when_too_weak_and_does_not_reopen_the_rez_window() {
    ruling!(
        [372, 1251, 1252],
        "Baklan is encounter-only, takes the tag even below strength and leaves no rez window"
    );
    for strong in [true, false] {
        let mut b = fixture(Runner);
        let source = put(&mut b, "baklan_bochkin");
        let wall = live(&mut b, "palisade", "hq");
        complete(&mut b, &[]);
        edit(&mut b, source).power = 6;
        assert!(
            !b.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Ability{uid,..} if *uid==source))
        );
        b.run("hq");
        until(
            &mut b,
            &[Use("baklan_bochkin"), Number(if strong { 7 } else { 0 })],
            |b| {
                if has(&b.game.runner.discard, source) {
                    assert!(
                        !b.game
                            .actions()
                            .iter()
                            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==wall))
                    );
                }
                done(b)
            },
        );
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(piece(&b, wall).rezzed, !strong);
    }
}

// Early:145
#[test]
fn the_first_draw_selects_from_the_modified_size_and_the_delayed_draw_requires_a_live_copy() {
    ruling!(
        [373, 499, 500],
        "Class Act sees the modified basic draw size and its late draw can exceed hand size"
    );
    let mut b = fixture(Runner);
    let source = put(&mut b, "the_class_act");
    put(&mut b, "verbal_plasticity");
    deck(&mut b, "sure_gamble", 8);
    exact(&mut b, Action::Draw);
    assert_eq!(b.game.actions().len(), 3);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 2);
    end_effects(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 6);
    b.game.trash(source).unwrap();
    settle(&mut b);
    end_effects(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 6);
    put(&mut b, "the_class_act");
    end_effects(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 8);
}

// Early:177
#[test]
fn a_remote_run_waives_the_corp_identity_only_while_the_run_event_is_played() {
    ruling!(
        [379, 399],
        "Direct Access removes a remote-run identity restriction only during the event (Replicating Perfection fixture)"
    );
    let mut b = fixture(Runner);
    identity(&mut b, "jinteki_replicating_perfection");
    let card = live(&mut b, "nico_campaign", "new");
    let remote = site(&b, card);
    complete(&mut b, &[]);
    let run = Action::Run(remote.clone());
    assert!(!b.game.actions().contains(&run));
    cast(&mut b, "direct_access", &[Site(&remote)]);
    assert!(successful(&b, &remote));
    assert!(!b.game.actions().contains(&run));
}

// Early:186
#[test]
fn console_replacement_sheds_the_excess_program_after_the_rejig() {
    ruling!(
        [380],
        "Rejig checks memory before the incoming console replaces the old one (Astrolabe fixture)"
    );
    let mut b = fixture(Runner);
    put(&mut b, "pennyshaver");
    for _ in 0..5 {
        put(&mut b, "cleaver");
    }
    let incoming = hand(&mut b, "demolisher");
    cast(&mut b, "rejig", &[Card(incoming), Print("pennyshaver")]);
    assert!(installed(&b, incoming));
    assert_eq!(runner::memory(&b.game), 4);
    assert_eq!(
        b.game
            .runner
            .discard
            .iter()
            .filter(|p| p.id.name() == "cleaver")
            .count(),
        1
    );
}

// Early:196
#[test]
fn naming_the_agenda_steals_without_an_access_window_or_bellona_payment() {
    ruling!(
        [381],
        "Whistleblower steals before any access trigger and ignores additional costs"
    );
    let mut b = fixture(Runner);
    let source = put(&mut b, "whistleblower");
    let agenda = hand(&mut b, "bellona");
    b.game.runner.credits = 0;
    b.run("hq");
    until(
        &mut b,
        &[Card(source), Answer(true), Print("bellona")],
        |b| {
            assert!(!b.game.actions().iter().any(|a| matches!(
                a,
                Action::Encounter(AccessChoice::Steal | AccessChoice::Leave)
            )));
            done(b)
        },
    );
    assert!(has(&b.game.runner.scored, agenda));
}

// Early:84
#[test]
fn companion_and_run_tags_are_preventable_while_retaining_bad_publicity_costs_a_tag() {
    ruling!(
        [366, 394, 442],
        "Taka and SYNC tags can be avoided but a Drop Rates tag is a cost (tag avoidance fixture)"
    );
    let mut b = fixture(Runner);
    let taka = put(&mut b, "trickster_taka");
    let hall = put(&mut b, "new_angeles_city_hall");
    edit(&mut b, taka).credits = 3;
    end_effects(&mut b, &[Card(hall), Number(1), Branch(true)]);
    assert!(installed(&b, taka));
    assert_eq!((b.game.runner.tags, b.game.runner.credits), (0, 18));
    action(&mut b, Corp);
    cast(&mut b, "sync_rerouting", &[]);
    action(&mut b, Runner);
    b.run("rd");
    complete(&mut b, &[Card(hall), Number(1), Branch(false)]);
    assert_eq!((b.game.runner.tags, b.game.runner.credits), (0, 16));
    live(&mut b, "increased_drop_rates", "hq");
    breach(&mut b, Central::Hq, &[Answer(false)]);
    assert_eq!(b.game.runner.tags, 0);
    b.game.bad_pub = 1;
    breach(&mut b, Central::Hq, &[Card(hall), Number(1), Branch(true)]);
    assert_eq!((b.game.runner.tags, b.game.bad_pub), (1, 1));
    assert_eq!(b.game.runner.credits, 16);
}

// Early:108
#[test]
fn a_retry_must_encounter_a_reinstalled_copy_of_the_stopping_ice() {
    ruling!(
        [367],
        "Backup Plan cannot bypass a replacement copy of the same ice"
    );
    let mut b = fixture(Runner);
    let ice = live(&mut b, "palisade", "hq");
    launch(&mut b, "always_have_a_backup_plan");
    until(&mut b, &[Site("hq")], |b| {
        b.game.prompt.is_some()
            && b.game
                .run
                .as_ref()
                .is_some_and(|r| r.last_encountered == Some(ice))
    });
    // Reinstall exactly the physical copy, as a new installation between runs.
    b.game.trash_by(Corp, ice).unwrap();
    let copy = b.game.corp.discard.pop().unwrap();
    assert_eq!(copy.uid, ice);
    b.game.corp.hand.push(copy);
    b.game.install_corp(ice, "hq".into(), 0).unwrap();
    b.game.rez(ice, 0).unwrap();
    let mut encounters = 1;
    until(&mut b, &[Answer(true)], |b| {
        encounters += b
            .game
            .activity()
            .events
            .iter()
            .filter(|e| matches!(&e.fact,Occurrence::Encountered { ice: p, .. } if p.uid==ice))
            .count();
        done(b)
    });
    assert_eq!(b.game.ran.servers(), ["hq", "hq"]);
    assert_eq!(encounters, 2);
    assert!(b.game.successful.is_empty());
}

// Early:452
#[test]
fn approach_tolls_use_the_arrival_server_but_repeat_runs_remember_the_declaration() {
    ruling!(
        [478, 511, 1243],
        "Red Team uses the declared server, Manegarm the server approached (Omar fixture)"
    );
    for target in ["hq", "archives"] {
        let mut b = fixture(Runner);
        let team = put(&mut b, "red_team");
        live(&mut b, "manegarm_skunkworks", target);
        cast(&mut b, "maintenance_access", &[Answer(false)]);
        assert_eq!(successful(&b, "hq"), target == "archives");
        assert_eq!(b.game.ran.servers(), ["archives"]);
        ability(&mut b, team);
        assert!(choose_preferred(&b, &[Site("hq")]).is_some());
        assert!(choose_preferred(&b, &[Site("archives")]).is_none());
        complete(&mut b, &[Site("hq")]);
        assert_eq!(b.game.ran.servers(), ["archives", "hq"]);
    }
    let mut b = fixture(Runner);
    let omar = identity(&mut b, "omar_keung_conspiracy_theorist");
    live(&mut b, "manegarm_skunkworks", "rd");
    ability(&mut b, omar);
    complete(&mut b, &[Site("rd"), Mode("rd"), Answer(true)]);
    assert_eq!(b.game.successful.servers(), ["rd"]);
    assert_eq!(b.game.runner.credits, 20);
}

// Early:211
#[test]
fn defended_remote_count_is_sampled_after_the_first_effect_then_fixed() {
    ruling!(
        [386],
        "Fully Operational counts defended occupied remotes after the first choice, then locks the count (install-on-draw fixture)"
    );
    use crate::corp_extra::orders::Choice;
    use trace7_cards::orders::modes::ModeId;
    let mut b = fixture(Corp);
    let first = live(&mut b, "nico_campaign", "new");
    let second = live(&mut b, "nico_campaign", "new");
    deck(&mut b, "hedge_fund", 6);
    launch(&mut b, "fully_operational");
    for root in [first, second] {
        // Install before each draw at the same resolution boundary as
        // the reference identity. Each round adds one defended remote.
        let remote = site(&b, root);
        let ice = hand(&mut b, "palisade");
        b.game.install_corp(ice, remote, 0).unwrap();
        exact(&mut b, Action::CorpChoice(Choice::Mode(ModeId::DrawCards)));
    }
    assert!(done(&b));
    assert_eq!(b.game.corp.hand.len(), 4);
}

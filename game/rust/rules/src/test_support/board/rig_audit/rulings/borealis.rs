//! Borealis trigger and breach interactions.
use super::*;

// Borealis:21
#[test]
fn an_access_encounter_keeps_position_zero_and_jacking_out_cancels_the_rest_of_the_breach() {
    ruling!(
        [443, 523],
        "Ganked stays at the server and Karunā can interrupt the remaining breach"
    );
    let mut b = fixture(Runner);
    let prize = install(&mut b, "offworld_office", "new");
    let server = site(&b, prize);
    let trap = live(&mut b, "ganked", &server);
    let ice = live(&mut b, "karuna", &server);
    grip(&mut b, "sure_gamble", 4);
    complete(&mut b, &[]);
    run::start(&mut b.game, &server, None, trace7_cards::Run::ANY).unwrap();
    let r = b.game.run.as_mut().unwrap();
    r.position = 0;
    r.ice = None;
    r.phase = run::Window::Success;
    r.successful = true;
    run::begin_breach(&mut b.game).unwrap();
    settle(&mut b);
    until(&mut b, &[Card(trap), Card(ice), Answer(true)], |b| {
        b.game.actions().contains(&Action::Answer(true))
    });
    assert_eq!(b.game.run.as_ref().unwrap().position, 0);
    assert!(has(&b.game.corp.discard, trap));
    exact(&mut b, Action::Answer(true));
    complete(&mut b, &[]);
    assert!(b.game.run.is_none());
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(installed(&b, prize));
}

// Borealis:40
#[test]
fn sabotage_trashes_exactly_one_hidden_batch_without_runner_trash_rewards() {
    ruling!(
        [596, 598, 604, 606, 607, 612],
        "Sabotage exhausts available sources in one blind Corp trash batch"
    );
    for (hq, rd) in [(1, 1), (0, 1), (1, 4), (4, 1)] {
        let mut b = fixture(Runner);
        put(&mut b, "demolisher");
        grip(&mut b, "hedge_fund", hq);
        deck(&mut b, "palisade", rd);
        let id = b.game.runner.identity.uid;
        b.game.begin_recording();
        runner::resource::resolve_effect(&mut b.game, id, trace7_cards::Response::Sabotage(2))
            .unwrap();
        settle(&mut b);
        until(&mut b, &[], |b| {
            if done(b) {
                return true;
            }
            assert!(b.game.corp.discard.is_empty());
            assert!(b.offers().iter().all(|a| a["id"] != "palisade"));
            false
        });
        let n = (hq + rd).min(2);
        assert_eq!(b.game.corp.discard.len(), n);
        assert!(b.game.corp.discard.iter().all(|p| !p.faceup));
        let batches = b
            .game
            .activity()
            .events
            .iter()
            .filter_map(|e| match &e.fact {
                Occurrence::Sabotage { cards, .. } => Some(cards.len()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(batches, [n]);
        assert_eq!(b.game.runner.credits, 20);
    }
    let mut b = fixture(Runner);
    put(&mut b, "demolisher");
    put(&mut b, "avgustina_ivanovskaya");
    deck(&mut b, "hedge_fund", 5);
    put(&mut b, "conduit");
    assert_eq!(b.game.corp.discard.len(), 1);
    cast(&mut b, "chastushka", &[]);
    assert_eq!(b.game.corp.discard.len(), 5);
    assert_eq!(b.game.runner.credits, 17);
}

// Borealis:70
#[test]
fn core_damage_cost_can_be_lethal_and_never_allows_prevention() {
    ruling!(
        [597, 603, 605, 608],
        "Running Hot is legal even at lethal hand sizes and core payment cannot be prevented"
    );
    let mut b = fixture(Runner);
    put(&mut b, "monolith");
    let card = hand(&mut b, "cleaver");
    b.game.runner.core = 5;
    let event = launch(&mut b, "running_hot");
    assert!(b.game.prevention.is_none());
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, card));
    assert_eq!(b.game.runner.core, 6);
    assert!(
        !b.game
            .activity()
            .events
            .iter()
            .any(|e| matches!(&e.fact,Occurrence::Trash{card,..}if card.uid==event))
    );
    let hot = hand(&mut b, "running_hot");
    assert!(playable(&b, hot));
    play(&mut b, hot);
    assert_eq!(b.game.winner, Some(Corp));
    assert_eq!(b.game.reason.as_deref(), Some("flatline"));
}

// Borealis:90
#[test]
fn stack_trash_draws_before_the_trashed_card_is_shuffled_back_but_discard_does_not() {
    ruling!(
        [610, 670],
        "Labor Rights fixture draws from Scarring between trash and shuffle instructions, unlike discard"
    );
    let mut b = fixture(Runner);
    let source = discard(&mut b, "steelskin_scarring");
    deck(&mut b, "sure_gamble", 4);
    assert!(b.game.runner.hand.is_empty());
    let card = b.game.runner.discard.remove(0);
    b.game.runner.deck.insert(0, card);
    let batch = b
        .game
        .runner
        .deck
        .iter()
        .take(3)
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    for uid in batch {
        b.game.trash_by(Runner, uid).unwrap()
    }
    settle(&mut b);
    complete(&mut b, &[Answer(true)]);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(has(&b.game.runner.discard, source));
    let card = b.game.take(source).unwrap();
    b.game.runner.deck.push(card);
    b.game.shuffle(Runner);
    b.game.draw(Runner, 1).unwrap();
    assert!(has(&b.game.runner.hand, source));
}

// Borealis:137
#[test]
fn the_burning_root_suppresses_uninstall_reactions_and_removes_the_hosted_copy_in_the_same_batch() {
    ruling!(
        [616, 1367],
        "Light the Fire suppresses Luana through uninstall and removes hosted root cards too (host fixture)"
    );
    let mut b = fixture(Runner);
    let host = live(&mut b, "luana_campos", "new");
    let server = site(&b, host);
    edit(&mut b, host).publicity = 2;
    let grid = live(&mut b, "manegarm_skunkworks", &server);
    edit(&mut b, grid).host = Some(host);
    let source = put(&mut b, "light_the_fire");
    hand(&mut b, "sure_gamble");
    ability(&mut b, source);
    let mut batch = false;
    until(&mut b, &[Site(&server)], |b| {
        let mut seen = Vec::new();
        for e in &b.game.activity().events {
            if let Occurrence::Trash { card, by, .. } = &e.fact
                && (card.uid == grid || card.uid == host)
            {
                assert_eq!(*by, Some(Runner));
                seen.push(card.uid);
            }
        }
        batch |= seen.len() == 2;
        done(b)
    });
    assert_eq!(b.game.bad_pub, 0);
    assert!(has(&b.game.corp.discard, grid));
    assert!(batch);
}

// Borealis:151
#[test]
fn suppression_tracks_a_moved_grid_and_follows_a_redirect_to_hq() {
    ruling!(
        [617, 1350],
        "Light the Fire follows the attacked server and checks current location continuously"
    );
    let mut b = fixture(Runner);
    let grid = live(&mut b, "manegarm_skunkworks", "new");
    let remote = site(&b, grid);
    let c = live(&mut b, "increased_drop_rates", "hq");
    let prize = hand(&mut b, "offworld_office");
    let source = put(&mut b, "light_the_fire");
    hand(&mut b, "sure_gamble");
    ability(&mut b, source);
    until(&mut b, &[Site(&remote)], |b| b.game.run.is_some());
    assert!(b.game.suppressed(grid));
    let piece = b.game.server_mut(&remote).unwrap().root.remove(0);
    b.game.server_mut("rd").unwrap().root.push(piece);
    assert!(!b.game.suppressed(grid));
    b.game.run.as_mut().unwrap().server = "hq".into();
    complete(&mut b, &[Access("steal")]);
    assert!(has(&b.game.corp.discard, c));
    assert!(has(&b.game.runner.scored, prize));
}

// Borealis:207
#[test]
fn two_mark_breaches_each_grant_an_independent_access_allocation() {
    ruling!(
        [623],
        "Each of two Virtuoso breaches gets a separate Twinning allocation"
    );
    let mut b = fixture(Runner);
    let source = put(&mut b, "the_twinning");
    put(&mut b, "virtuoso");
    b.game.runner_state.mark = Some("rd".into());
    edit(&mut b, source).power = 4;
    deck(&mut b, "hedge_fund", 5);
    grip(&mut b, "hedge_fund", 5);
    b.run("rd");
    complete(&mut b, &[Number(2), Site("hq"), Answer(true)]);
    assert_eq!(b.accesses.len(), 6);
    assert_eq!(piece(&b, source).power, 0);
}

// Borealis:242
#[test]
fn a_marked_run_permits_bypassing_an_encounter_on_another_server() {
    ruling!(
        [655],
        "Backstitching can bypass an off-server encounter on a marked run"
    );
    let mut b = fixture(Runner);
    let source = put(&mut b, "backstitching");
    let wall = live(&mut b, "palisade", "rd");
    complete(&mut b, &[]);
    b.game.runner_state.mark = Some("hq".into());
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    run::encounter_ice(&mut b.game, wall).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(source), Answer(true)]);
    assert!(has(&b.game.runner.discard, source));
    assert!(successful(&b, "hq"));
}

// Borealis:106
#[test]
fn the_hidden_blocked_agenda_is_trashed_before_a_bank_job_can_replace_the_breach() {
    ruling!(
        [613, 614, 615, 618, 1334, 1335],
        "Light the Fire trashes hidden blocked agendas and blanks root abilities before any breach replacement fixture"
    );
    for replace in [false, true] {
        let mut b = fixture(Runner);
        let prize = install(&mut b, "bellona", "new");
        let remote = site(&b, prize);
        let toll = live(&mut b, "manegarm_skunkworks", &remote);
        install(&mut b, "palisade", &remote);
        put(&mut b, "bank_job");
        let source = put(&mut b, "light_the_fire");
        hand(&mut b, "sure_gamble");
        ability(&mut b, source);
        until(&mut b, &[Site(&remote)], |b| b.game.run.is_some());
        assert!(b.game.suppressed(toll));
        let id = piece(&b, prize).id;
        let blocker = crate::Source::from(piece(&b, toll));
        b.game
            .run
            .as_mut()
            .unwrap()
            .protected_prints
            .push((id, blocker));
        let mut trashed = false;
        until(&mut b, &[], |b| {
            trashed |= b.game.activity().events.iter().any(
                |e| matches!(e.fact,Occurrence::Trash{card,by:Some(Runner),..} if card.uid==prize),
            );
            b.game.actions().contains(&Action::Runner(Pick::Amount(2)))
        });
        assert!(trashed && has(&b.game.corp.discard, prize));
        if replace {
            amount(&mut b, 2);
        } else {
            decline(&mut b);
        }
        complete(&mut b, &[]);
        assert!(b.game.runner.scored.is_empty());
        assert_eq!(b.game.breached.contains(&remote), !replace);
        assert_eq!(b.game.runner.credits, if replace { 22 } else { 20 });
    }
}

// Borealis:176
#[test]
fn spending_before_install_or_from_a_noninstalled_bank_never_charges_the_twinning() {
    ruling!(
        [619, 620, 621, 622, 625],
        "Twinning looks at the source zone when paying, including out-of-run boosts (recurring credit fixture)"
    );
    let mut b = fixture(Runner);
    let source = put(&mut b, "paladin_poemu");
    edit(&mut b, source).credits = 3;
    let receiver = hand(&mut b, "the_twinning");
    b.choose(|a| a["kind"] == "play" && a["id"] == "the_twinning");
    complete(&mut b, &[Card(source), Number(3)]);
    assert_eq!(piece(&b, source).credits, 0);
    assert_eq!(piece(&b, receiver).power, 0);
    for installed in [false, true] {
        let mut b = fixture(Runner);
        let receiver = put(&mut b, "the_twinning");
        let breaker = put(&mut b, "hyperbaric");
        // Use identical recurring abilities in a test identity slot and in the rig.
        let bank = if installed {
            put(&mut b, "multithreader")
        } else {
            identity(&mut b, "multithreader")
        };
        edit(&mut b, bank).credits = 2;
        ability(&mut b, breaker);
        complete(&mut b, &[Card(bank), Number(2)]);
        assert_eq!(piece(&b, bank).credits, 0);
        assert_eq!(piece(&b, breaker).power, 2);
        assert_eq!(piece(&b, receiver).power, i16::from(installed));
    }
    let mut b = fixture(Runner);
    let receiver = put(&mut b, "the_twinning");
    live(&mut b, "manegarm_skunkworks", "hq");
    launch(&mut b, "overclock");
    let pay = Action::Encounter(AccessChoice::Pay(5));
    until(&mut b, &[Site("hq")], |b| b.game.actions().contains(&pay));
    exact(&mut b, pay);
    complete(&mut b, &[]);
    assert!(successful(&b, "hq"));
    assert_eq!(piece(&b, receiver).power, 0);
    assert_eq!(
        b.game.runner.credits,
        20 - crate::id("overclock").unwrap().card().cost.unwrap()
    );
}

//! Install plans must remain bound to the offered physical copies across
//! host questions, changes to stop preferences and authenticated reloads.
use super::super::tests::starter;
use super::*;
use Side::{Corp, Runner};
use trace7_rules::cards::selection::ProgramArea;
use trace7_rules::runner::{Choice, Pending, memory};

const SEED: &str = "program-reviews";

fn table(rig: &[&str], hand: &[&str]) -> ManualMatch {
    let mut m = starter(SEED);
    let g = &mut m.game;
    g.side = Runner;
    g.active = Runner;
    g.phase = Phase::Action;
    g.turn = 1;
    g.serial = 2;
    g.runner.clicks = 4;
    g.runner.credits = 20;
    g.manual_windows = [false; 2];
    g.runner.deck.append(&mut g.runner.hand);
    for &name in rig {
        let mut p = g.runner.deck.pop().unwrap();
        p.id = id(name).unwrap();
        p.faceup = true;
        g.rig.push(p);
    }
    for &name in hand {
        let mut p = g.runner.deck.pop().unwrap();
        p.id = id(name).unwrap();
        p.faceup = false;
        g.runner.hand.push(p);
    }
    m.menu = g.actions();
    m
}

fn reopen(m: &ManualMatch) -> ManualMatch {
    let binding = Binding {
        key: &[12; 32],
        id: SEED,
        seed: SEED,
        formats: ["starter"; 2],
        step: m.revision() as u32,
    };
    let (_, frame) = binding.save_step(m, &(), None).unwrap();
    let (loaded, ()) = binding.resume_step(&frame).unwrap();
    assert_eq!(loaded.menu, m.menu);
    for seat in [Runner, Corp] {
        assert_eq!(loaded.view(seat), m.view(seat));
    }
    loaded
}

fn install(m: &ManualMatch, card: Uid) -> usize {
    m.menu(Runner)
        .iter()
        .position(|a| matches!(a, Action::Install { uid, .. } if *uid == card))
        .unwrap()
}

fn index(m: &ManualMatch, choice: Choice) -> usize {
    m.menu(Runner)
        .iter()
        .position(|a| *a == Action::Runner(choice.clone()))
        .unwrap()
}

fn choose(m: &mut ManualMatch, choice: Choice) {
    let i = index(m, choice);
    m.apply(Runner, m.revision(), i).unwrap();
}

fn replace(m: &mut ManualMatch, cards: &[Uid]) {
    // A reload starts without a journal. Record the decision on both paths
    // so that the install consumes its original click attribution once.
    m.begin_recording();
    let i = index(
        m,
        cards.first().copied().map_or(Choice::Keep, Choice::Replace),
    );
    let ids = cards.iter().map(|&uid| m.game.uid(uid)).collect::<Vec<_>>();
    m.apply_install(Runner, m.revision(), i, &ids).unwrap();
}

fn installed(m: &ManualMatch, uid: Uid) -> bool {
    m.game.rig.iter().any(|p| p.uid == uid)
}

fn trashed(m: &ManualMatch, uid: Uid) -> bool {
    m.game.runner.discard.iter().any(|p| p.uid == uid)
}

#[test]
fn replacement_choices_reprice_shared_memory_after_each_pick_and_restore() {
    let mut m = table(
        &[
            "reboot_negative_space",
            "corroder",
            "corroder",
            "corroder",
            "reboot_hype",
            "reboot_hype",
        ],
        &["corroder"],
    );
    let space = m.game.rig[0].uid;
    let programs = [m.game.rig[4].uid, m.game.rig[5].uid];
    let incoming = m.game.runner.hand[0].uid;
    let i = install(&m, incoming);
    let action = view::action(&m.game, &m.menu[i]);
    assert_eq!(action["programInstall"], "optional");
    assert!(action.get("programTargets").is_none());
    m.apply_review(Runner, 0, i, None).unwrap();
    let mut m = reopen(&m);
    assert!(board(&m, Runner).get("programInstall").is_none());
    assert!(m.menu(Runner).contains(&Action::Runner(Choice::Keep)));
    choose(&mut m, Choice::Replace(space));
    for uid in programs {
        m = reopen(&m);
        assert!(!m.menu(Runner).contains(&Action::Runner(Choice::Keep)));
        choose(&mut m, Choice::Replace(uid));
    }
    choose(&mut m, Choice::Keep);
    assert!(installed(&m, incoming));
    assert!(trashed(&m, space));
    assert_eq!(memory(&m.game), 4);
}

#[test]
fn a_mandatory_pick_finishes_the_install_as_soon_as_it_fits() {
    let mut m = table(&["cleaver", "carmen", "unity", "leech"], &["cleaver"]);
    let previous = m.game.rig[0].uid;
    let outgoing = m.game.rig[3].uid;
    let incoming = m.game.runner.hand[0].uid;
    let credits = m.game.runner.credits;
    let i = install(&m, incoming);
    m.apply(Runner, 0, i).unwrap();
    let mut m = reopen(&m);
    assert!(!m.menu(Runner).contains(&Action::Runner(Choice::Keep)));
    choose(&mut m, Choice::Replace(outgoing));
    assert!(installed(&m, previous) && installed(&m, incoming));
    assert!(trashed(&m, outgoing));
    assert_eq!(m.game.runner.credits, credits - 3);
    assert_eq!(memory(&m.game), 4);
}

#[test]
fn a_fixed_virus_pool_allows_batch_review_until_two_programs_compete_for_a_slot() {
    for (n, additive) in [(2, true), (3, false)] {
        let mut rig = vec!["memstrips"];
        rig.extend(std::iter::repeat_n("fermenter", n));
        let mut m = table(&rig, &["fermenter"]);
        let i = install(&m, m.game.runner.hand[0].uid);
        m.apply_review(Runner, 0, i, None).unwrap();
        assert_eq!(board(&m, Runner)["programInstall"].is_object(), additive);
    }
}

#[test]
fn voluntary_review_retains_the_price_and_restores_both_replacement_branches() {
    let mut m = table(&["cleaver", "rezeki"], &["unity"]);
    let old = [m.game.rig[0].uid, m.game.rig[1].uid];
    let incoming = m.game.runner.hand[0].uid;
    let i = install(&m, incoming);
    assert_eq!(
        view::action(&m.game, &m.menu[i])["programInstall"],
        "optional"
    );
    let mut direct = reopen(&m);
    direct.apply(Runner, 0, i).unwrap();
    assert_eq!(memory(&direct.game), 3);

    m.apply_review(Runner, 0, i, None).unwrap();
    assert!(!installed(&m, incoming));
    assert!(
        matches!(&m.game.runner_pending,Some(Pending::Memory{incoming: p,..}) if p.uid==incoming)
    );
    assert!(board(&m, Runner)["programInstall"].is_object());
    assert!(board(&m, Corp)["programInstall"].is_null());
    let mut keep = reopen(&m);
    replace(&mut keep, &[]);
    assert_eq!(memory(&keep.game), 3);
    assert_eq!(keep.game.runner.credits, direct.game.runner.credits);

    let mut restored = reopen(&m);
    replace(&mut restored, &old);
    replace(&mut m, &old);
    assert_eq!(restored.game.activity(), m.game.activity());
    assert_eq!(
        serde_json::to_value(&restored.game).unwrap(),
        serde_json::to_value(&m.game).unwrap()
    );
    assert_eq!(memory(&m.game), 1);
    assert!(installed(&m, incoming));
    assert!(old.iter().all(|&uid| trashed(&m, uid)));
    assert!(board(&m, Runner)["reviewPrograms"].is_null());
}

#[test]
fn mandatory_review_rejects_an_invalid_set_without_spending_or_trashing() {
    let mut m = table(&["cleaver", "unity", "leech", "leech"], &["principia"]);
    m.game.runner.credits = 3;
    m.menu = m.game.actions();
    let first = m.game.rig[0].uid;
    let second = m.game.rig[1].uid;
    let third = m.game.rig[2].uid;
    let incoming = m.game.runner.hand[0].uid;
    let i = install(&m, incoming);
    assert_eq!(
        view::action(&m.game, &m.menu[i])["programInstall"],
        "required"
    );
    let other = m.game.uid(incoming);
    m.apply(Runner, 0, i).unwrap();
    let before = board(&m, Runner);
    let review = &before["programInstall"];
    assert!(review.is_object());
    // Both breakers currently discount Principia. Losing both frees
    // enough memory, but the new price then exceeds the available funds.
    assert!(review["memory"].as_i64().unwrap() > review["maxMemory"].as_i64().unwrap());
    let discounts = review["programs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| [first, second].iter().any(|&p| row["uid"] == m.game.uid(p)))
        .map(|row| row["discount"].as_i64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(discounts, [1, 1]);
    assert_eq!(review["credits"], 3);
    assert_eq!(review["cost"], 2);
    assert!(!m.menu.contains(&Action::Runner(Choice::Keep)));
    let i = index(&m, Choice::Replace(first));
    let a = m.game.uid(first);
    let b = m.game.uid(second);
    let state = serde_json::to_value(&m.game).unwrap();
    for bad in [
        vec![],
        vec![a.clone(), a.clone()],
        vec![a.clone(), other],
        vec![b.clone()],
        vec![a, b],
    ] {
        assert!(m.apply_install(Runner, m.revision(), i, &bad).is_err());
        assert_eq!(board(&m, Runner), before);
        assert_eq!(serde_json::to_value(&m.game).unwrap(), state);
    }
    replace(&mut m, &[first, third]);
    assert_eq!(memory(&m.game), 3);
    assert_eq!(m.game.runner.credits, 0);
    assert!(installed(&m, second) && installed(&m, incoming));
    assert!(trashed(&m, first) && trashed(&m, third));
}

fn hosted_program(m: &mut ManualMatch, host: Uid, name: &str) -> Uid {
    let mut p = m.game.runner.deck.pop().unwrap();
    p.id = id(name).unwrap();
    p.host = Some(host);
    p.faceup = true;
    let uid = p.uid;
    m.game.hosted.push(p);
    m.menu = m.game.actions();
    uid
}

#[test]
fn the_selected_copy_is_a_suggestion_even_after_reload() {
    let mut m = table(&["unity", "unity", "madani"], &["cleaver"]);
    let first = m.game.rig[0].uid;
    let second = m.game.rig[1].uid;
    let host = m.game.rig[2].uid;
    let held = hosted_program(&mut m, host, "rezeki");
    let incoming = m.game.runner.hand[0].uid;
    let i = install(&m, incoming);
    let suggestion = m.game.uid(second);
    assert_eq!(
        view::action(&m.game, &m.menu[i])["programTargets"],
        serde_json::json!([m.game.uid(first), suggestion])
    );
    for uid in [incoming, host, held] {
        let invalid = m.game.uid(uid);
        assert!(m.apply_review(Runner, 0, i, Some(&invalid)).is_err());
        assert_eq!(m.revision(), 0);
    }
    m.apply_review(Runner, 0, i, Some(&suggestion)).unwrap();
    assert_eq!(board(&m, Runner)["programInstall"]["target"], suggestion);
    assert!(installed(&m, second));
    assert!(
        matches!(&m.game.runner_pending,Some(Pending::Memory{incoming: p,..}) if p.uid==incoming)
    );
    let mut m = reopen(&m);
    assert_eq!(board(&m, Runner)["programInstall"]["target"], suggestion);
    replace(&mut m, &[first]);
    assert!(trashed(&m, first) && installed(&m, second) && installed(&m, incoming));
    assert!(m.game.runner_state.program_target.is_none());
}

#[test]
fn choosing_ice_preserves_the_suggestion_without_forcing_a_trash() {
    let mut m = table(&["cleaver"], &["botulus"]);
    let mut hq = 0;
    for site in ["rd", "hq"] {
        let mut ice = m.game.corp.deck.pop().unwrap();
        ice.id = id("palisade").unwrap();
        ice.rezzed = false;
        hq = ice.uid;
        m.game.server_mut(site).unwrap().ice.push(ice);
    }
    m.menu = m.game.actions();
    let old = m.game.rig[0].uid;
    let incoming = m.game.runner.hand[0].uid;
    let i = install(&m, incoming);
    let target = m.game.uid(old);
    m.apply_review(Runner, 0, i, Some(&target)).unwrap();
    let mut m = reopen(&m);
    choose(&mut m, Choice::Host(hq));
    assert_eq!(board(&m, Runner)["programInstall"]["target"], target);
    replace(&mut m, &[]);
    assert!(installed(&m, old));
    assert!(
        m.game
            .rig
            .iter()
            .any(|p| p.uid == incoming && p.host == Some(hq))
    );
    assert!(m.game.runner_state.program_target.is_none());
}

fn activate_install(m: &mut ManualMatch, host: Uid) {
    let i = m
        .menu(Runner)
        .iter()
        .position(|a| matches!(a, Action::Ability {uid,index:1} if *uid==host))
        .unwrap();
    m.apply(Runner, m.revision(), i).unwrap();
}

fn pass_window(m: &mut ManualMatch) {
    let seat = m.game.side;
    let i = m
        .menu(seat)
        .iter()
        .position(|a| *a == Action::Continue)
        .unwrap();
    m.apply(seat, m.revision(), i).unwrap();
}

fn click_install(m: &mut ManualMatch, uid: Uid) {
    for _ in 0..2 {
        if m.game.phase != Phase::Response {
            break;
        }
        pass_window(m);
    }
    m.apply(Runner, m.revision(), install(m, uid)).unwrap();
}

#[test]
fn the_next_program_stop_survives_hardware_and_applies_to_a_single_hosted_install() {
    let mut m = table(&["cleaver", "madani"], &["docklands_pass"]);
    let first = m.game.rig[0].uid;
    let host = m.game.rig[1].uid;
    let incoming = hosted_program(&mut m, host, "unity");
    let hardware = m.game.runner.hand[0].uid;
    m.set_priority([false; 2], true, false);
    assert_eq!(board(&m, Runner)["reviewPrograms"], true);
    assert!(board(&m, Corp)["reviewPrograms"].is_null());
    click_install(&mut m, hardware);
    let mut m = reopen(&m);
    assert_eq!(board(&m, Runner)["reviewPrograms"], true);
    activate_install(&mut m, host);
    assert!(board(&m, Runner)["programInstall"].is_object());
    assert!(board(&m, Runner)["reviewPrograms"].is_null());
    replace(&mut m, &[first]);
    assert!(installed(&m, incoming));
    assert!(trashed(&m, first));
}

#[test]
fn switching_off_recurring_reviews_does_not_answer_an_open_review() {
    let mut m = table(&["madani"], &["cleaver", "leech", "rezeki"]);
    let host = m.game.rig[0].uid;
    let held = hosted_program(&mut m, host, "unity");
    let first = m.game.runner.hand[0].uid;
    let next = m.game.runner.hand[1].uid;
    let last = m.game.runner.hand[2].uid;
    m.set_priority([false; 2], false, true);
    click_install(&mut m, first);
    assert!(installed(&m, first));
    assert!(board(&m, Runner)["programInstall"].is_null());
    let mut m = reopen(&m);
    activate_install(&mut m, host);
    assert!(board(&m, Runner)["programInstall"].is_object());
    replace(&mut m, &[]);
    assert!(installed(&m, held));
    click_install(&mut m, next);
    assert!(board(&m, Runner)["programInstall"].is_object());
    m.set_priority([false; 2], false, false);
    replace(&mut m, &[first]);
    assert!(installed(&m, next) && trashed(&m, first));
    click_install(&mut m, last);
    assert!(installed(&m, last));
    assert!(board(&m, Runner)["programInstall"].is_null());
}

fn heap_program(m: &mut ManualMatch) -> Uid {
    let mut unity = m.game.runner.deck.pop().unwrap();
    unity.id = id("unity").unwrap();
    unity.faceup = true;
    let uid = unity.uid;
    m.game.runner.discard.push(unity);
    m.menu = m.game.actions();
    uid
}

#[test]
fn losing_both_discounts_cannot_park_an_unpayable_install_at_a_corp_trash_choice() {
    let mut m = table(&["cleaver", "unity", "leech", "leech"], &["principia"]);
    m.game.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
    m.game.runner.credits = 3;
    m.menu = m.game.actions();
    let [first, second, third] = [0, 1, 2].map(|i| m.game.rig[i].uid);
    let incoming = m.game.runner.hand[0].uid;
    m.apply(Runner, 0, install(&m, incoming)).unwrap();
    let mut m = reopen(&m);
    let before = serde_json::to_value(&m.game).unwrap();
    let revision = m.revision();
    for pair in [[first, second], [second, first]] {
        let i = index(&m, Choice::Replace(pair[0]));
        let ids = pair.map(|uid| m.game.uid(uid));
        assert!(m.check_install(Runner, i, &ids).is_err());
        assert!(m.apply_install(Runner, revision, i, &ids).is_err());
        assert_eq!(m.revision(), revision);
        assert_eq!(serde_json::to_value(&m.game).unwrap(), before);
    }

    // One breaker and one virus leave a payable price. The interruption
    // now belongs to the Corp, with payment still pending until its reply.
    let i = index(&m, Choice::Replace(first));
    let ids = [first, third].map(|uid| m.game.uid(uid));
    m.check_install(Runner, i, &ids).unwrap();
    m.apply_install(Runner, revision, i, &ids).unwrap();
    let mut m = reopen(&m);
    assert_eq!(m.game.side, Corp);
    assert_eq!(m.game.runner.credits, 3);
    assert!(!installed(&m, incoming));
    let pass = m
        .menu(Corp)
        .iter()
        .position(|a| *a == Action::Answer(false))
        .unwrap();
    m.apply(Corp, m.revision(), pass).unwrap();
    assert_eq!(m.game.runner.credits, 0);
    assert!(installed(&m, incoming) && installed(&m, second));
    assert!(trashed(&m, first) && trashed(&m, third));
}

#[test]
fn excess_breaker_discounts_cannot_pay_a_named_fee_after_replacement_trash() {
    let mut m = table(
        &[
            "akamatsu_mem_chip",
            "cleaver",
            "unity",
            "corroder",
            "carmen",
            "sahasrara",
        ],
        &["principia"],
    );
    let g = &mut m.game;
    g.runner.identity.id = id("kate_mac_mccaffrey_digital_tinker").unwrap();
    g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
    let mut tax = g.corp.deck.pop().unwrap();
    tax.id = id("reboot_oddly_specific_horoscope").unwrap();
    tax.faceup = true;
    let incoming = g.runner.hand[0].uid;
    g.named_cards.push((tax.uid, g.runner.hand[0].id));
    g.corp.scored.push(tax);
    let breaker = g.rig[1].uid;
    let bank = g.rig[5].uid;
    g.runner.credits = 2;
    // Four breakers plus Kate exceed the printed price. The three-credit
    // additional cost still needs a real credit on the recurring source.
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a, Action::Install{uid,..} if *uid == incoming))
    );
    g.rig[5].credits = 2;
    m.menu = g.actions();
    m.set_manual_funding([false, true]);
    m.apply(Runner, 0, install(&m, incoming)).unwrap();
    let m = reopen(&m);
    assert!(board(&m, Runner).get("programInstall").is_none());
    assert!(
        !m.menu(Runner)
            .contains(&Action::Runner(Choice::Replace(bank)))
    );
    let i = index(&m, Choice::Replace(breaker));
    let ids = [breaker, bank].map(|uid| m.game.uid(uid));
    assert!(m.check_install(Runner, i, &ids).is_err());
    let mut batch = reopen(&m);
    assert!(
        batch
            .apply_install(Runner, batch.revision(), i, &ids)
            .is_err()
    );

    for bundled in [false, true] {
        let mut m = reopen(&m);
        if bundled {
            replace(&mut m, &[breaker]);
        } else {
            choose(&mut m, Choice::Replace(breaker));
        }
        let mut m = reopen(&m);
        // The Corp decides where the trashed program goes before the
        // remaining accounts can fund this install.
        assert_eq!(m.game.side, Corp);
        assert!(m.game.funding.is_none());
        assert_eq!(m.game.runner.credits, 2);
        assert_eq!(m.game.piece(bank).unwrap().credits, 2);
        let pass = m
            .menu(Corp)
            .iter()
            .position(|a| *a == Action::Answer(false))
            .unwrap();
        m.apply(Corp, m.revision(), pass).unwrap();
        let mut m = reopen(&m);
        assert_eq!(m.game.side, Runner);
        assert_eq!(m.game.funding.as_ref().unwrap().cost, 3);
        assert!(!installed(&m, incoming) && trashed(&m, breaker));
        assert_eq!(m.game.runner.credits, 2);
        assert_eq!(m.game.piece(bank).unwrap().credits, 2);
        let j = m
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Funding(1))
            .unwrap();
        m.apply(Runner, m.revision(), j).unwrap();
        let m = reopen(&m);
        assert!(installed(&m, incoming) && trashed(&m, breaker));
        assert_eq!(m.game.runner.credits, 0);
        assert_eq!(m.game.piece(bank).unwrap().credits, 1);
    }
}

#[test]
fn a_program_cannot_replace_its_only_host_even_in_manual_windows() {
    for manual in [false, true] {
        let mut m = table(&[], &["muse"]);
        let host = m.game.runner.hand[0].uid;
        let incoming = heap_program(&mut m);
        click_install(&mut m, host);
        m.set_priority([false, manual], false, !manual);
        choose(&mut m, Choice::Area(ProgramArea::Heap));
        choose(&mut m, Choice::Pick(incoming));
        assert!(board(&m, Runner)["programInstall"].is_null());
        assert!(installed(&m, incoming));
        assert_eq!(m.game.piece(incoming).unwrap().host, Some(host));
    }
}

#[test]
fn only_the_chosen_stack_program_is_public_while_allocating_its_install_cost() {
    let mut m = table(&["self_modifying_code", "sahasrara"], &[]);
    m.set_manual_funding([false, true]);
    m.game.rig[1].credits = 2;
    let code = m.game.rig[0].uid;
    let print = id("gauss").unwrap();
    let stack = &mut m.game.runner.deck;
    let size = stack.len();
    stack[1].id = print;
    stack[3].id = print;
    let selected = stack[3].uid;
    let sibling = stack[1].uid;
    let hidden = m.game.uid(sibling);
    let handle = m.game.uid(selected);
    m.game.phase = Phase::Response;
    m.menu = m.game.actions();
    let ability = m
        .menu(Runner)
        .iter()
        .position(|a| matches!(a, Action::Ability { uid, .. } if *uid == code))
        .unwrap();
    m.apply(Runner, m.revision(), ability).unwrap();
    let prior = board(&m, Corp);
    assert_eq!(prior["runner"]["deck"], size);
    assert!(!prior.to_string().contains(&handle));
    assert!(!prior.to_string().contains(&hidden));
    choose(&mut m, Choice::Pick(selected));
    assert!(m.game.funding.is_some());
    let mut m = reopen(&m);
    assert!(!installed(&m, selected));
    for seat in [Runner, Corp] {
        let view = board(&m, seat);
        assert_eq!(view["runner"]["deck"], size - 1);
        let installing = view["runner"]["other"].as_array().unwrap();
        assert_eq!(installing.len(), 1);
        assert_eq!(installing[0]["id"], "gauss");
        assert_eq!(installing[0]["uid"], handle);
        assert!(!view.to_string().contains(&hidden));
    }
    let seen = m.observation(Runner).unwrap();
    assert_eq!(seen.runner.deck, size as i64 - 1);
    assert_eq!(seen.runner.other.len(), 1);
    assert_eq!(seen.runner.other[0].id, Some(print));
    assert_eq!(seen.runner.other[0].uid, handle);
    let split = m
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::Funding(1))
        .unwrap();
    m.apply(Runner, m.revision(), split).unwrap();
    assert!(installed(&m, selected));
    assert_eq!(m.game.runner.deck.len(), size - 1);
    assert_eq!(
        board(&m, Runner)["runner"]["other"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn an_install_cannot_spend_hosted_credits_that_leave_with_the_replaced_program() {
    let mut m = table(&["muse", "sahasrara"], &["cleaver"]);
    let host = m.game.rig[0].uid;
    let bank = m.game.rig[1].uid;
    m.game.rig[1].host = Some(host);
    m.game.rig[1].credits = 2;
    let incoming = m.game.runner.hand[0].uid;
    m.game.runner.credits = 3;
    m.set_manual_funding([false, true]);
    m.menu = m.game.actions();
    let i = install(&m, incoming);
    m.apply_review(Runner, m.revision(), i, None).unwrap();

    // Keeping the host leaves an actual payment choice.
    let mut keep = reopen(&m);
    replace(&mut keep, &[]);
    assert!(keep.game.funding.is_some());
    assert!(installed(&keep, bank));
    assert!(
        keep.game
            .check_install_plan(&Action::Runner(Choice::Keep), &[])
            .is_err()
    );

    // Naming the host is sufficient. The child isn't an available account
    // even when the Runner doesn't name that program separately.
    for selected in [&[host][..], &[host, bank][..]] {
        let mut branch = reopen(&m);
        replace(&mut branch, selected);
        assert!(
            branch.game.funding.is_none(),
            "{selected:?} unexpectedly offered a split"
        );
        assert!(installed(&branch, incoming));
        assert!(trashed(&branch, host) && trashed(&branch, bank));
        assert_eq!(branch.game.runner.credits, 0);
    }
}

#[test]
fn a_later_replacement_removes_the_hosted_program_together_with_its_host() {
    let mut m = table(&["cleaver"], &["muse", "mayfly"]);
    let old = m.game.rig[0].uid;
    let muse = m.game.runner.hand[0].uid;
    let later = m.game.runner.hand[1].uid;
    let incoming = heap_program(&mut m);
    click_install(&mut m, muse);
    choose(&mut m, Choice::Area(ProgramArea::Heap));
    let pick = index(&m, Choice::Pick(incoming));
    assert_eq!(
        view::action(&m.game, &m.menu[pick])["programInstall"],
        "optional"
    );
    m.apply_review(Runner, m.revision(), pick, None).unwrap();
    assert!(!m.menu.contains(&Action::Runner(Choice::Replace(muse))));
    replace(&mut m, &[]);
    assert_eq!(m.game.piece(incoming).unwrap().host, Some(muse));
    click_install(&mut m, later);
    let review = &board(&m, Runner)["programInstall"];
    let programs = review["programs"].as_array().unwrap();
    let parent = m.game.uid(muse);
    let child = programs
        .iter()
        .find(|row| row["uid"] == m.game.uid(incoming))
        .unwrap();
    assert_eq!(child["host"], parent);
    let expected = review["memory"].as_i64().unwrap()
        - programs
            .iter()
            .filter(|row| row["uid"] == parent || row["host"] == parent)
            .map(|row| row["memory"].as_i64().unwrap())
            .sum::<i64>();
    let mut both = reopen(&m);
    replace(&mut both, &[muse, incoming]);
    replace(&mut m, &[muse]);
    assert_eq!(i64::from(memory(&m.game)), expected);
    assert_eq!(memory(&m.game), memory(&both.game));
    assert!(installed(&m, later));
    assert!(trashed(&m, muse) && trashed(&m, incoming) && installed(&m, old));
}

#[test]
fn a_single_free_program_can_be_reviewed_before_a_run_install_commits() {
    for (name, rig, blocked) in [
        ("marjanah", &["cleaver"][..], false),
        ("leech", &["cleaver", "dzmz_optimizer"][..], false),
        ("marjanah", &["sahasrara"][..], true),
    ] {
        let mut m = table(rig, &[name]);
        let old = m.game.rig[0].uid;
        let incoming = m.game.runner.hand[0].uid;
        let identity = m.game.runner.identity.uid;
        m.game.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
        m.menu = m.game.actions();
        let credit = m.menu.iter().position(|a| *a == Action::Credit).unwrap();
        m.apply(Runner, m.revision(), credit).unwrap();
        for _ in 0..2 {
            if m.game.phase != Phase::Response {
                break;
            }
            pass_window(&mut m);
        }
        let run = m
            .menu
            .iter()
            .position(|a| *a == Action::Run("rd".into()))
            .unwrap();
        m.apply(Runner, m.revision(), run).unwrap();
        if blocked {
            // RSVP bars spending credits. Replacing the funded program
            // cannot deprive this free install of an eligible source.
            m.game.rig[0].credits = 2;
            m.game.run.as_mut().unwrap().prevent_spending();
            m.menu = m.game.actions();
        }
        let ability = m
            .menu(Runner)
            .iter()
            .position(|a| matches!(a,Action::Ability{uid,..} if *uid==identity))
            .unwrap();
        m.apply(Runner, m.revision(), ability).unwrap();
        let pick = index(&m, Choice::Pick(incoming));
        let row = view::action(&m.game, &m.menu[pick]);
        assert_eq!(row["installCost"], 0);
        assert_eq!(row["programInstall"], "optional");
        assert_eq!(m.game.runner.hand[0].uid, incoming);
        let mut direct = reopen(&m);
        direct.apply(Runner, direct.revision(), pick).unwrap();
        assert!(board(&direct, Runner)["programInstall"].is_null());
        assert!(installed(&direct, incoming) && installed(&direct, old));
        m.apply_review(Runner, m.revision(), pick, None).unwrap();
        assert!(installed(&m, old));
        if blocked {
            let quote = &board(&m, Runner)["programInstall"];
            assert_eq!(quote["credits"], 0);
            assert_eq!(quote["programs"][0]["credits"], 0);
        }
        replace(&mut m, &[old]);
        assert!(trashed(&m, old) && installed(&m, incoming));
        assert_eq!(m.game.runner.credits, direct.game.runner.credits);
        let mut m = reopen(&m);
        let jack = Action::Encounter(trace7_rules::run::Choice::JackOut);
        let jack = (0..12)
            .find_map(|_| {
                let index = m.menu(Runner).iter().position(|a| *a == jack);
                if index.is_none() {
                    pass_window(&mut m);
                }
                index
            })
            .expect("Arissana's install returns control to the run");
        m.apply(Runner, m.revision(), jack).unwrap();
        for _ in 0..12 {
            if m.game.run.is_none() {
                break;
            }
            let seat = m.game.side;
            let menu = m.menu(seat);
            let i = menu
                .iter()
                .position(|a| *a == Action::Continue)
                .or_else(|| (menu.len() == 1).then_some(0))
                .unwrap_or_else(|| panic!("post-run choices {menu:?}"));
            m.apply(seat, m.revision(), i).unwrap();
        }
        assert!(m.game.run.is_none(), "{:?}", m.menu(m.game.side));
        assert!(trashed(&m, incoming));
    }
}

#[test]
fn the_root_cannot_fund_its_own_replacement_when_diwan_taxes_the_install() {
    for credits in [0, 1] {
        let mut m = table(&["diwan"], &[]);
        let g = &mut m.game;
        g.side = Corp;
        g.active = Corp;
        g.corp.clicks = 3;
        g.corp.credits = credits;
        g.corp.hand[0].id = id("red_herrings").unwrap();
        let incoming = g.corp.hand[0].uid;
        let mut root = g.corp.deck.pop().unwrap();
        root.id = id("the_root").unwrap();
        root.rezzed = true;
        root.credits = 3;
        let source = root.uid;
        let handle = g.handle(&root);
        g.servers.push(trace7_rules::Server {
            id: "remote1".into(),
            root: vec![root],
            ice: vec![],
        });
        g.runner_state
            .designated
            .push((g.rig[0].uid, "remote1".into()));
        m.menu = g.actions();

        let i = m.menu(Corp).iter().position(|action| matches!(
            action, Action::Install { uid, server: Some(server), .. } if *uid == incoming && server == "remote1"
        )).unwrap();
        let can_remove = credits == 1;
        assert_eq!(
            view::action(&m.game, &m.menu[i])["serverInstall"].is_object(),
            can_remove
        );
        let mut restored = reopen(&m);
        if !can_remove {
            assert_eq!(
                restored.apply_install(Corp, 0, i, std::slice::from_ref(&handle)),
                Err(INVALID)
            );
            assert_eq!(restored.view(Corp), m.view(Corp));
            assert_eq!(restored.revision(), 0);
        }
        for game in [&mut m, &mut restored] {
            if can_remove {
                game.apply_install(Corp, 0, i, std::slice::from_ref(&handle))
                    .unwrap();
            } else {
                game.apply(Corp, 0, i).unwrap();
            }
            for _ in 0..8 {
                if game.game.phase == Phase::Action {
                    break;
                }
                let side = game.game.side;
                let pass = game
                    .menu(side)
                    .iter()
                    .position(|a| *a == Action::Continue)
                    .unwrap();
                game.apply(side, game.revision(), pass).unwrap();
            }
            let g = &game.game;
            assert_eq!(g.phase, Phase::Action);
            assert_eq!(g.corp.credits, 0);
            let row = &g.server("remote1").unwrap().root;
            assert!(row.iter().any(|p| p.uid == incoming));
            assert_eq!(g.corp.discard.iter().any(|p| p.uid == source), can_remove);
            assert_eq!(
                row.iter().find(|p| p.uid == source).map(|p| p.credits),
                (!can_remove).then_some(2)
            );
        }
        for side in [Corp, Runner] {
            assert_eq!(restored.view(side), m.view(side));
        }
    }
}

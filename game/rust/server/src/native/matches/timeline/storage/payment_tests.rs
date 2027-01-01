//! Cold reads of a partially funded command check the elected action,
//! independently of the currently offered payment choices.
use super::*;
use serde_json::json;
use trace7_live::manual::{Action, Side::Runner};

fn command(game: &mut ManualMatch, action: Action) {
    let actor = game.trusted_game().side;
    let menu = game.menu(actor);
    let index = menu
        .iter()
        .position(|a| a == &action)
        .unwrap_or_else(|| panic!("{action:?} absent from {menu:?}"));
    game.apply(actor, game.revision(), index).unwrap();
}

fn commitment(game: &ManualMatch) -> Option<PaymentGuard> {
    payment_guard(game).expect("valid payment terms")
}

fn pending() -> ManualMatch {
    pending_event("sure_gamble", 5, &[])
}

#[test]
fn funding_an_optional_click_keeps_only_the_accepted_instruction_across_reopen() {
    use trace7_live::manual::Side::Corp;
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":1,"turns":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "rig":["algernon","mantle"]
    }))
    .unwrap();
    game.set_manual_funding([true; 2]);
    for _ in 0..24 {
        let menu = game.menu(game.trusted_game().side);
        if menu.contains(&Action::Answer(true)) {
            break;
        }
        let next = [Action::Credit, Action::EndTurn, Action::Continue]
            .into_iter()
            .find(|a| menu.contains(a))
            .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
        command(&mut game, next);
    }
    let balances = |game: &ManualMatch| {
        let g = game.trusted_game();
        (g.runner.credits, g.rig[1].credits, g.runner.clicks)
    };
    let mut decline = restore(&game, None, Mode::Resume).unwrap();
    command(&mut decline, Action::Answer(false));
    assert_eq!(balances(&decline), (5, 1, 4));
    assert!(decline.trusted_game().funding.is_none());
    command(&mut game, Action::Answer(true));
    assert_eq!(balances(&game), (5, 1, 4));
    assert!(game.menu(Corp).is_empty());
    let pending = game.trusted_game();
    assert_eq!(commitment(&game).unwrap().version, 2);
    let old = json!(pending.payment_v1().unwrap());
    let current = json!(pending.payment_v2().unwrap());
    assert_eq!(old["answer"], json!([null, 2, 0, "Ability"]));
    assert_eq!(
        current["answer"],
        json!([null, 2, 0, "Ability", {
            "immediate":"MarkUsed",
            "then":[{"GainClicks":1},"DelayUntilTurnEnd"]
        }])
    );
    // Reproduce losing the printed instruction while the command and
    // its old price still exist. A new save must not degrade to v1.
    let mut unbound = pending.clone();
    unbound.generation = 0;
    unbound.rig[0].id = pending.rig[1].id;
    let unbound = ManualMatch::opened(unbound);
    assert!(payment_guard_for(&unbound, 1).is_some());
    assert!(payment_guard_for(&unbound, 2).is_none());
    assert!(payment_guard(&unbound).is_err());

    let mut stale = payment_guard_for(&game, 1).unwrap();
    stale.version = 2;
    assert!(restore(&game, Some(stale), Mode::Resume).is_err());
    for version in [1, 2] {
        let guard = payment_guard_for(&game, version).unwrap();
        let mut resumed = restore(&game, Some(guard), Mode::Resume).unwrap();
        assert_eq!(balances(&resumed), (5, 1, 4));
        assert_eq!(
            resumed.menu(Runner),
            [Action::Funding(1), Action::Funding(0)]
        );
        command(&mut resumed, Action::Funding(1));
        let done = restore(&resumed, None, Mode::Resume).unwrap();
        assert_eq!(balances(&done), (4, 0, 5));
        assert!(done.trusted_game().funding.is_none());
        assert!(!done.menu(Runner).contains(&Action::Answer(true)));
    }
}

fn pending_event(print: &str, cost: i16, hardware: &[&str]) -> ManualMatch {
    let mut rig = vec![json!({"id":"mystic_maemi","counters":{"credit":2}})];
    rig.extend(hardware.iter().map(|id| json!({"id": id})));
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","hand":[print],
                  "credits":7,"deck":["creative_commission"]},
        "rig":rig
    }))
    .unwrap();
    game.set_manual_funding([true; 2]);
    let uid = game.trusted_game().runner.hand[0].uid;
    let play = Action::Play { uid, cost };
    for _ in 0..8 {
        if game.menu(Runner).contains(&play) {
            command(&mut game, play);
            return game;
        }
        command(&mut game, Action::Continue);
    }
    panic!("did not reach event play")
}

#[test]
fn a_funded_event_pays_only_once_before_its_separate_hardware_payment() {
    let game = pending_event("trade_in", 1, &["box_e", "akamatsu_mem_chip"]);
    let g = game.trusted_game();
    let hardware = g.rig.iter().find(|p| p.id.name() == "box_e").unwrap().uid;
    let balance = |game: &ManualMatch| {
        let g = game.trusted_game();
        (g.runner.credits, g.rig[0].credits)
    };
    // An earlier writer accepted a different credit price for this play.
    // The continuation must be rejected before touching either account.
    let mut changed = g.clone();
    changed.generation = 0;
    changed.funding.as_mut().unwrap().cost += 1;
    let stale = commitment(&ManualMatch::opened(changed));
    assert!(restore(&game, stale, Mode::Resume).is_err());
    assert_eq!(balance(&game), (7, 2));
    let mut paid = restore(&game, commitment(&game), Mode::Resume).unwrap();
    command(&mut paid, Action::Funding(1));
    assert_eq!(balance(&paid), (7, 1));
    assert!(paid.trusted_game().funding.is_none());
    let mut resumed = restore(&paid, None, Mode::Resume).unwrap();
    assert!(!resumed.menu(Runner).contains(&Action::Funding(1)));
    command(&mut resumed, Action::Select(hardware));
    assert_eq!(balance(&resumed), (9, 1));
    let g = resumed.trusted_game();
    assert!(g.runner.discard.iter().any(|p| p.uid == hardware));
    assert!(g.rig.iter().any(|p| p.id.name() == "akamatsu_mem_chip"));
}

fn opening(game: &ManualMatch, payment: Option<PaymentGuard>) -> (Match, Frame) {
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut seats = crate::native::matches::test_seats();
    for side in SIDES {
        seats[side.name()]["deck"]["format"] =
            game.trusted_game().formats[side as usize].clone().into();
    }
    let m: Match = serde_json::from_value(json!({
        "id":"quoted","seed":"puzzle/quoted","title":"Payment","at":1,
        "revision":0,"branch":0,"head":0,"score":{},"seats":seats
    }))
    .unwrap();
    let facts: Facts = Facts {
        release: None,
        memory: None,
        at: Some(1),
        timing: Timing::manual(),
        decision: None,
        activity: None,
        payment,
        seek: Offsets {
            observers: None,
            logs: [0; 2],
            events: [0; 2],
            anchors: Default::default(),
        },
    };
    let (_, frame) = m.binding(0).save_step(game, &facts, None).unwrap();
    (m, frame)
}

fn restore(game: &ManualMatch, payment: Option<PaymentGuard>, mode: Mode) -> Result<ManualMatch> {
    let (m, frame) = opening(game, payment);
    match mode {
        Mode::Playback => m.read(frame, None, None).map(|(g, _)| g),
        Mode::Resume => m.recover(frame, None, None)?.current().map(|(g, _)| g),
        Mode::ConcedeOnly(_) => unreachable!(),
    }
}

#[test]
fn a_missing_payment_proof_is_never_a_retired_price() {
    let game = pending();
    let (table, frame) = opening(&game, None);
    assert!(matches!(
        table.decode(&frame, Mode::Resume),
        Err(Failure::Corrupt)
    ));
    let (mut history, _) = table.read(frame, None, None).unwrap();
    assert!(history.menu(Runner).is_empty());
    assert!(history.concede(Runner).is_err());
    assert_eq!(history.trusted_game().runner.credits, 7);
    let (table, frame) = opening(
        &game,
        Some(PaymentGuard {
            version: 0,
            digest: 0,
        }),
    );
    assert!(matches!(
        table.decode(&frame, Mode::Resume),
        Err(Failure::Unsupported)
    ));
    // Neither a Runner seat nor a Heist summary alone authorizes closure.
    assert!(table.recover(frame.clone(), None, Some(Runner)).is_err());
    let mut heist = table;
    heist.settings.insert("heistSeed".into(), "test".into());
    assert!(heist.recover(frame, None, Some(Runner)).is_err());
}

#[test]
fn a_retired_heist_decision_only_allows_the_runner_to_close_the_actual_head() {
    let seed = "warehouse";
    let request = json!({"edition":trace7_heist::EDITION,"job":"warehouse","attempt":1,
        "security":1,"signature":"docklands_pass"});
    let attempt = crate::native::account::heist::entry(&request, None, seed).unwrap();
    let deal = attempt.briefing().deal(seed).unwrap();
    let mut game = trace7_rules::Game::from_heist("puzzle/quoted", attempt, deal).unwrap();
    // Model a signed older writer that cannot supply today's answer owner.
    game.phase = trace7_rules::Phase::Runner;
    let (mut table, frame) = opening(&ManualMatch::opened(game), None);
    table.settings.insert("heistSeed".into(), seed.into());
    assert!(table.recover(frame.clone(), None, None).is_err());
    assert!(
        table
            .recover(frame.clone(), None, Some(Side::Corp))
            .is_err()
    );
    table.head = 1;
    assert!(table.recover(frame.clone(), None, Some(Runner)).is_err());
    table.head = 0;
    let (mut playback, _) = table.read(frame.clone(), None, None).unwrap();
    assert!(playback.concede(Runner).is_err());
    let Head::RetiredHeist(mut head, _) = table.recover(frame, None, Some(Runner)).unwrap() else {
        panic!("retired continuation issued a live menu")
    };
    assert!(head.menu(Runner).is_empty());
    assert!(head.concede(Side::Corp).is_err());
    head.concede(Runner).unwrap();
    assert_eq!(head.trusted_game().winner, Some(Side::Corp));
    assert!(head.concede(Runner).is_err());
}

#[test]
fn a_discounted_install_resumes_at_the_final_price_without_repeating_the_grip_cost() {
    use trace7_rules::runner::Choice;
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker",
                  "hand":["gordian_blade","sure_gamble"],"credits":7,"deck":["creative_commission"]},
        "rig":["patchwork",{"id":"paladin_poemu","counters":{"credit":1}}]
    })).unwrap();
    game.set_manual_funding([true; 2]);
    let g = game.trusted_game();
    let uid = g.runner.hand[0].uid;
    let trash = g.runner.hand[1].uid;
    let bank = g.rig[1].uid;
    for _ in 0..8 {
        if let Some(install) = game
            .menu(Runner)
            .iter()
            .find(|a| matches!(a, Action::Install { uid: target, .. } if *target == uid))
            .cloned()
        {
            command(&mut game, install);
            break;
        }
        command(&mut game, Action::Continue);
    }
    command(&mut game, Action::Runner(Choice::Pick(trash)));
    let guard = commitment(&game).expect("the discounted installation is committed");
    let g = game.trusted_game();
    assert_eq!(g.funding.as_ref().unwrap().cost, 2);
    assert_eq!(g.funded_placement().unwrap().incoming.uid, uid);
    let mut changed = g.clone();
    changed.generation = 0;
    changed.funding.as_mut().unwrap().cost += 1;
    let stale = commitment(&ManualMatch::opened(changed));
    assert!(stale.is_some());
    assert!(restore(&game, stale, Mode::Resume).is_err());
    let mut resumed = restore(&game, Some(guard), Mode::Resume).unwrap();
    for side in SIDES {
        let board = resumed.view(side).unwrap();
        assert_eq!(board["runner"]["other"][0]["id"], "gordian_blade");
    }
    command(&mut resumed, Action::Funding(1));
    let completed = restore(&resumed, None, Mode::Resume).unwrap();
    let g = completed.trusted_game();
    assert_eq!((g.runner.credits, g.piece(bank).unwrap().credits), (6, 0));
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [trash]
    );
    assert_eq!(g.rig.iter().filter(|p| p.uid == uid).count(), 1);
}

#[test]
fn changing_payment_preferences_keeps_the_commitment_and_pays_once() {
    let mut game = pending();
    let original = commitment(&game).unwrap();
    assert_eq!(original.version, 1);
    game.set_manual_funding([false; 2]);
    assert_eq!(commitment(&game).as_ref(), Some(&original));
    let mut game = restore(&game, Some(original), Mode::Resume).unwrap();
    let g = game.trusted_game();
    assert_eq!((g.runner.credits, g.rig[0].credits), (7, 2));
    command(&mut game, Action::Funding(2));
    let g = game.trusted_game();
    assert!(g.funding.is_none());
    assert_eq!((g.runner.credits, g.rig[0].credits), (13, 0));
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].id.name(), "sure_gamble");
    let after = restore(&game, None, Mode::Resume).unwrap();
    assert_eq!(after.trusted_game().runner.credits, 13);
    assert!(!after.menu(Runner).contains(&Action::Funding(2)));
}

#[test]
fn mismatched_price_or_physical_card_blocks_resume_but_not_historical_read() {
    let game = pending();
    for reinstalled in [false, true] {
        let mut changed = game.trusted_game().clone();
        changed.generation = 0;
        if reinstalled {
            changed.runner.hand[0].handle = changed.next_handle();
        } else {
            changed.funding.as_mut().unwrap().cost += 1;
        }
        let changed = ManualMatch::opened(changed);
        assert_ne!(commitment(&changed), commitment(&game));
        assert!(restore(&game, commitment(&changed), Mode::Resume).is_err());
        let playback = restore(&game, commitment(&changed), Mode::Playback).unwrap();
        let g = playback.trusted_game();
        assert_eq!((g.runner.credits, g.rig[0].credits), (7, 2));
    }
}

#[test]
fn interrupted_rez_requires_the_cost_and_owner_before_committing_the_grid_payment() {
    let mut game=ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "servers":[{"id":"rd","root":[{"id":"mahkota_langit_grid","rezzed":true,"counters":{"credit":2}}],"ice":[{"id":"piranhas","rezzed":false}]}]
    })).unwrap();
    game.set_manual_funding([true; 2]);
    let uid = game.trusted_game().server("rd").unwrap().ice[0].uid;
    assert!(!game.trusted_game().piece(uid).unwrap().rezzed);
    let run = Action::Run("rd".into());
    let rez = Action::Rez { uid, cost: 5 };
    for _ in 0..12 {
        let state = game.trusted_game();
        let menu = game.menu(state.side);
        if menu.contains(&rez) {
            break;
        }
        if menu.contains(&Action::Answer(false)) {
            command(&mut game, Action::Answer(false));
            continue;
        }
        assert!(
            !menu.iter().any(|a| matches!(a, Action::Rez { .. })),
            "{menu:?}"
        );
        if menu.contains(&run) {
            command(&mut game, run.clone());
        } else {
            command(&mut game, Action::Continue);
        }
    }
    command(&mut game, rez);
    assert_eq!(game.trusted_game().funding.as_ref().unwrap().cost, 5);
    assert!(restore(&game, None, Mode::Resume).is_err());
    for change_price in [false, true] {
        let mut changed = game.trusted_game().clone();
        // Construct a distinct opening only to compute the conflicting guard.
        changed.generation = 0;
        if change_price {
            changed.funding.as_mut().unwrap().cost = 4;
        } else {
            let handle = changed.server("rd").unwrap().ice[0].handle;
            changed.server_mut("rd").unwrap().ice[0].handle = handle + 1;
        }
        let changed = ManualMatch::opened(changed);
        assert_ne!(commitment(&changed), commitment(&game));
        assert!(restore(&game, commitment(&changed), Mode::Resume).is_err());
    }
    let mut resumed = restore(&game, commitment(&game), Mode::Resume).unwrap();
    let g = resumed.trusted_game();
    assert_eq!(
        (
            g.bad_pub,
            g.corp.credits,
            g.server("rd").unwrap().root[0].credits
        ),
        (0, 5, 2)
    );
    command(&mut resumed, Action::Funding(2));
    let done = restore(&resumed, None, Mode::Resume).unwrap();
    let g = done.trusted_game();
    assert_eq!(
        (
            g.bad_pub,
            g.corp.credits,
            g.server("rd").unwrap().root[0].credits
        ),
        (1, 2, 0)
    );
    assert!(g.server("rd").unwrap().ice[0].rezzed);
}

impl Match {
    /// A prior writer understood a payment format that this reader cannot
    /// certify for live execution. Preserve the actual position and events,
    /// changing only the signed continuation metadata for the fixture.
    pub(in crate::native::matches) async fn retired_payment_frame(
        &self,
        tx: &Transaction<'_>,
    ) -> Vec<u8> {
        let cache::Pair { frame, parent, .. } = self.load_pair(tx, self.head).await.unwrap();
        let binding = self.binding(self.head);
        let (game, mut facts): (_, Facts) = binding.read_step(&frame).unwrap();
        facts.payment = Some(PaymentGuard {
            version: 0,
            digest: 0,
        });
        binding.save_step(&game, &facts, parent.as_ref()).unwrap().0
    }
}

impl Match {
    /// Model an older writer that could commit a contradictory continuation.
    /// Keep the authenticated payload and the real pending cost guard intact.
    pub(in crate::native::matches) async fn conflicting_opening(
        &self,
        tx: &Transaction<'_>,
        revise: impl FnOnce(&mut trace7_rules::Game),
    ) -> Vec<u8> {
        assert_eq!(self.head, 0);
        let pair = self.load_pair(tx, 0).await.unwrap();
        let binding = self.binding(0);
        let (game, facts): (_, Facts) = binding.read_step(&pair.frame).unwrap();
        let mut saved = game.trusted_game().clone();
        saved.generation = 0;
        revise(&mut saved);
        let modified = ManualMatch::opened(saved);
        if trace7_rules::pay::validate_commitment(modified.trusted_game()).is_ok() {
            return binding.save_step(&modified, &facts, None).unwrap().0;
        }

        // A current writer rejects inconsistent commitments before sealing.
        // Reproduce the old V3 writer here, leaving the actual checkpoint
        // validator enabled. Keep every other byte of the original CBOR,
        // including the original guard. A bad MAC would make this test pass
        // for the wrong reason, so authenticate the result independently.
        use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
        use std::io::{Read, Write};
        assert!(binding.save_step(&modified, &facts, None).is_err());
        // The fixture deals a mid-game question as its opening, so its
        // archived decision number can differ from its database step.
        // Start both encodings at zero just as the old fixture did.
        let mut original = game.trusted_game().clone();
        original.generation = 0;
        let opening = ManualMatch::opened(original);
        let (mut bytes, _) = binding.save_step(&opening, &facts, None).unwrap();
        let key = b"T7R\x03";
        assert_eq!(&bytes[..4], key);
        assert_eq!(&bytes[40..44], &u32::MAX.to_be_bytes());
        let mut payload = Vec::new();
        ZlibDecoder::new(&bytes[44..])
            .read_to_end(&mut payload)
            .unwrap();
        let mut initial = Vec::new();
        let mut revised = Vec::new();
        opening.write_position(&mut initial);
        modified.write_position(&mut revised);
        let mut offsets = payload
            .windows(initial.len())
            .enumerate()
            .filter(|(_, entry)| *entry == initial);
        let offset = offsets.next().expect("V3 game field").0;
        assert!(offsets.next().is_none());
        payload.splice(offset..offset + initial.len(), revised);
        bytes.truncate(44);
        bytes[4..8].copy_from_slice(&(payload.len() as u32).to_be_bytes());
        let mut encoder = ZlibEncoder::new(bytes, Compression::fast());
        encoder.write_all(&payload).unwrap();
        let mut bytes = encoder.finish().unwrap();
        let [corp, runner] = binding.formats;
        let signature = trace7_entropy::tag(
            binding.key,
            b"checkpoint",
            &[
                key,
                binding.id.as_bytes(),
                binding.seed.as_bytes(),
                corp.as_bytes(),
                runner.as_bytes(),
                &binding.step.to_be_bytes(),
                &bytes[4..8],
                &bytes[40..],
            ],
        );
        bytes[8..40].copy_from_slice(&signature);
        let frame = binding.open_step(&bytes, None).unwrap();
        let (archived, _): (_, Facts) = binding.read_step(&frame).unwrap();
        assert!(trace7_rules::pay::validate_commitment(archived.trusted_game()).is_err());
        bytes
    }
}

//! Recover the interruption from the physical source in the archived decision.
//! At this boundary the active card must have exactly one matching instruction.
//! The archived answer is used only after we have reproduced the question.
use super::{Action, Game, ManualMatch, Phase};
use trace7_archive::{Position, resolution::Owner};
use trace7_live::Checkpoint;
use trace7_rules::{
    Effect, Event,
    cards::{self, Cost},
    definition,
};

/// The frozen corpus records the *question* at a particular copy. Where
/// payment moved before announcement, reconstruct the old unpaid question
/// directly. Today's activation would consume the cost at a different time.
/// Prices, legal answers and the subsequent effects still run in the engine.
pub(super) fn unpaid_picker(a: &cards::Ability) -> Option<Effect> {
    use cards::{
        CorpEffect::{Orders, SelectCards},
        Orders::*,
        Selection::*,
        orders::Transfer,
    };
    Some(match (a.cost, a.effects()) {
        (_, [Effect::Corp(Orders(AdvanceLocal))]) => Effect::Corp(Orders(AdvanceLocal)),
        (Cost::SelectPayment, [Effect::Corp(Orders(SpendToBoost))]) => {
            Effect::Corp(SelectCards(BoostIce {
                local: true,
                power: 0,
            }))
        }
        (Cost::Power(power), [Effect::Corp(Orders(BoostWithPower))]) => {
            Effect::Corp(SelectCards(BoostIce {
                local: false,
                power,
            }))
        }
        (Cost::Power(n), [Effect::Corp(SelectCards(RevealToProtect))]) => {
            Effect::Corp(SelectCards(ProtectCopies(n)))
        }
        (Cost::SelectPayment, [Effect::Corp(SelectCards(SpendForAgenda))]) => {
            Effect::Corp(SelectCards(RevealAndProtect))
        }
        (Cost::Power(1), [Effect::MoveTrojan]) => Effect::RehostTrojan,
        (Cost::TrashAndPay(0), [])
            if matches!(
                a.cash_out_effect(Default::default()),
                Some(Effect::Corp(Orders(WithdrawUpTo(_))))
            ) =>
        {
            Effect::Corp(Orders(TransferCredits(Transfer::Withdraw {
                trash: true,
                reserve: false,
            })))
        }
        _ => return None,
    })
}

pub(super) fn resume(mut g: Game, pos: &Position) -> ManualMatch {
    let checkpoint = Checkpoint::load(pos).unwrap();
    let runtime = checkpoint.runtime;
    let res = runtime.resolution;
    let key = res
        .selection
        .get("p")
        .unwrap()
        .get("$piece")
        .unwrap()
        .as_str()
        .unwrap();
    let uid = runtime.pieces.iter().position(|p| p.key == key).unwrap() as u32;
    let id = g.piece(uid).unwrap().id;
    assert_eq!(res.choice.card, Some(id.name()));
    let owner = id.card().side;
    let def = definition(id).unwrap();
    g.manual_windows = [true; 2];
    let action = match res.active.as_slice() {
        [frame] | [_, frame] => {
            assert!(frame.owner == Owner::Mechanic("trigger"));
            let kind = frame
                .progress
                .get("event")
                .or_else(|| frame.progress.get("remaining")?.get("event"))
                .unwrap()
                .as_str()
                .unwrap();
            if let [wrapper, _] = res.active.as_slice() {
                assert!(matches!(
                    (&wrapper.owner, kind),
                    (Owner::Mechanic("action-phase"), "score")
                ));
                assert_eq!(
                    wrapper.progress.get("timing").and_then(|v| v.as_str()),
                    Some(kind)
                );
                let source = frame.control.as_ref().unwrap().source.as_ref();
                assert!(
                    matches!(source, Some(trace7_archive::resolution::Source::Card { piece, .. }) if *piece == key)
                );
            }
            let declared = |candidate| def.triggers.iter().any(|t| t.on == candidate);
            let event = match kind {
                "advance" => Event::Advanced,
                "actionEnd" if g.active == trace7_rules::Side::Runner => {
                    Event::RunnerActionPhaseEnded
                }
                "score" if declared(Event::AgendaScored) => Event::AgendaScored,
                "score" if declared(Event::ScoredFromServer) => Event::ScoredFromServer,
                "install" => Event::Installed,
                "rez" => Event::Rezzed,
                "turnStart" if owner != g.active => Event::OpponentTurnStarted,
                "turnStart" => Event::TurnStarted,
                "turnEnd" => Event::TurnEnded,
                "score" => Event::Scored,
                "setup" => Event::Setup,
                "moveGrid" => Event::UpgradeMoved,
                k => panic!("unsupported trigger {k}"),
            };
            assert!(
                def.triggers.iter().any(|t| t.on == event),
                "{event:?} not declared"
            );
            // A saved countdown can be inside its final decision. If the
            // physical card is already in discard, resume the declared
            // continuation after the trash without paying the cost twice.
            if cards::effects(id, event).eq([Effect::Countdown])
                && g.player(owner).discard.iter().any(|p| p.uid == uid)
            {
                let mut remaining = cards::effects(id, Event::Emptied);
                assert_eq!(remaining.next(), Some(Effect::TrashSelf));
                let decision = remaining.next().unwrap();
                assert_eq!(remaining.next(), None);
                assert_eq!(decision, Effect::Resolve(Event::Emptied));
                g.effects(owner, uid, &[decision]).unwrap();
            } else {
                g.trigger(uid, event).unwrap();
            }
            Action::Continue
        }
        // Isolated printed instructions have no enclosing play on the
        // saved stack. Start at the first effect, preserving the actual
        // source zone and any already-committed payment.
        [] if !def.play.is_empty() && g.player(owner).hand.iter().any(|p| p.uid == uid) => {
            g.effects(owner, uid, def.play).unwrap();
            Action::Continue
        }
        // A discarded activation has already consumed its source.
        // Re-installing it to pay again could trigger other cards.
        [] if g.player(owner).discard.iter().any(|p| p.uid == uid) => {
            let [ability] = def.abilities else {
                panic!("ambiguous paid effect")
            };
            assert!(matches!(
                ability.cost,
                Cost::TrashAndPay(_)
                    | Cost::ClickAndTrash(_)
                    | Cost::TrashAndAdvance(_)
                    | Cost::Expend { .. }
            ));
            assert!(!ability.effects().is_empty());
            g.effects(owner, uid, ability.effects()).unwrap();
            Action::Continue
        }
        [] if def.abilities.is_empty() && matches!(def.triggers, [_]) => {
            g.trigger(uid, def.triggers[0].on).unwrap();
            Action::Continue
        }
        [] if matches!(def.abilities, [ability] if unpaid_picker(ability).is_some()) => {
            let picker = unpaid_picker(&def.abilities[0]).unwrap();
            g.effects(owner, uid, &[picker]).unwrap();
            Action::Continue
        }
        // Installed click or paid abilities are entered by their exact
        // action. Restore the cost once for the native activation. The
        // before-snapshot comparison then verifies that it was charged.
        [] => {
            let [ability] = def.abilities else {
                panic!("ambiguous ability")
            };
            g.side = owner;
            if let Some(clicks) = ability.cost.clicks() {
                assert_eq!(owner, g.active);
                g.player_mut(owner).clicks += clicks;
            } else {
                g.phase = Phase::Response;
            }
            match ability.cost {
                Cost::Click(_) | Cost::SelectPayment => (),
                Cost::Pay(n) | Cost::ClickAndAbilityPay(n) | Cost::ClickAndPay(n) => {
                    g.player_mut(owner).credits += n
                }
                Cost::Agenda(n) | Cost::ClickAgenda(n) => {
                    g.piece_mut(uid).unwrap().agenda += i16::from(n)
                }
                Cost::Advancement(n) | Cost::ClickAdvance(n) => {
                    g.piece_mut(uid).unwrap().advancement += i16::from(n)
                }
                Cost::Power(n) | Cost::ClickPower(n) => {
                    g.piece_mut(uid).unwrap().power += i16::from(n)
                }
                Cost::Virus(n) | Cost::ClickVirus(n) => {
                    g.piece_mut(uid).unwrap().virus += i16::from(n)
                }
                _ => panic!("unsupported payment {:?}", ability.cost),
            }
            Action::Ability {
                uid,
                index: ability.id,
            }
        }
        _ => panic!("nested interruption"),
    };
    if action == Action::Continue {
        // Resolve the queued instructions at a priority boundary. Passing
        // here costs no click and cannot run another opening instruction.
        g.phase = Phase::Response;
        g.passed = true;
    }
    let side = g.side;
    let mut game = ManualMatch::opened(g);
    let menu = game.menu(side);
    let index = menu
        .iter()
        .position(|a| a == &action)
        .unwrap_or_else(|| panic!("missing {action:?} in {menu:?}"));
    game.apply(side, game.revision(), index).unwrap();
    game.set_priority([false; 2], false, false);
    game.set_smart(true, [true; 2]);
    game
}

// A basic run may be resumed at its first unreplaced encounter. Refund
// the one click, then exercise the real run, approach and encounter
// windows. Only priority passes are allowed to precede the saved question.
pub(super) fn encounter(
    mut g: Game,
    expected: &super::Value,
    aliases: &super::Aliases,
) -> ManualMatch {
    use trace7_rules::{Side::Runner, run::Window};
    assert_eq!(g.active, Runner);
    let site = expected["run"][0].as_str().unwrap();
    g.runner.clicks += 1;
    g.manual_windows = [true; 2];
    let begin = Action::Run(site.into());
    assert!(g.actions().contains(&begin));
    g.apply(begin).unwrap();
    let expected_rows: Vec<(bool, bool)> =
        serde_json::from_value(expected["rows"].clone()).unwrap();
    let mut entered = false;
    for _ in 0..8 {
        let r = g.run.as_mut().unwrap();
        if g.phase != Phase::Run
            || !matches!(
                r.phase,
                Window::Initiation | Window::ApproachIce | Window::EncounterIce
            )
        {
            break;
        }
        if !entered && r.phase == Window::EncounterIce {
            // This adapter supports ordinary firing in printed order. The
            // frozen material already includes the completed prefix. Fire
            // only the interrupted row, whose answer is still outstanding.
            assert_eq!(expected_rows.len(), r.subs.len());
            assert!(expected_rows.iter().all(|row| !row.0));
            let fired = expected_rows.iter().take_while(|row| row.1).count();
            assert!(expected_rows[fired..].iter().all(|row| !row.1));
            for row in r.subs.iter_mut().take(fired.saturating_sub(1)) {
                row.fired = true;
            }
            entered = true;
        }
        assert!(g.actions().contains(&Action::Continue));
        g.apply(Action::Continue).unwrap();
    }
    let r = g.run.as_ref().unwrap();
    assert_eq!(expected["ice"], aliases[&g.uid(r.ice.unwrap())]);
    let rows = r
        .subs
        .iter()
        .map(|s| (s.broken, s.fired))
        .collect::<Vec<_>>();
    assert_eq!(expected_rows, rows);
    // Revision zero represents the reconstructed interruption. No offer
    // from our setup actions may be applied to its new match.
    g.generation = 0;
    let mut game = ManualMatch::opened(g);
    game.set_priority([false; 2], false, false);
    // Compare against the original jack-out decision itself. Pass the
    // earlier paid window separately instead of adding a combined shortcut.
    game.set_smart(false, [true; 2]);
    game
}

use super::super::super::{program_audit::action_install, roots::site};
use super::*;
use crate::{ModifierChange, pay, run::Choice as Access, runner::Choice as Pick};

fn fee(b: &Board, uid: Uid) -> i16 {
    b.game.discounted_rez_cost(piece(b, uid), 0).unwrap()
}

fn event(b: &mut Board, print: &str) -> Uid {
    let uid = hand(b, print);
    let action = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid: target, .. } if *target == uid))
        .unwrap_or_else(|| panic!("missing {print} among {:?}", b.game.actions()));
    b.game.begin_recording();
    b.game.apply(action).unwrap();
    uid
}

fn site_choice(g: &Game, server: &str) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Action::Run(s) | Action::Runner(Pick::Run(s)) if s == server))
}

fn price(g: &Game, target: Uid, (base, paid): (i16, i16), expected: &[(Uid, i16)]) {
    let entry = g
        .activity()
        .events
        .iter()
        .find(|e| {
            matches!(e.fact,
                Occurrence::Played { card, .. } | Occurrence::Rezzed { card, .. }
                    if card.uid == target
            )
        })
        .unwrap();
    let mut parts = g
        .activity()
        .modifiers
        .iter()
        .filter_map(|change| {
            let ModifierChange::Price {
                receipt,
                source,
                base: printed,
                paid: spent,
                amount,
            } = *change
            else {
                return None;
            };
            if receipt != entry.id {
                return None;
            }
            assert_eq!((printed, spent), (base, paid));
            Some((source.unwrap().uid, amount))
        })
        .collect::<Vec<_>>();
    parts.sort_by_key(|&(_, amount)| amount);
    assert_eq!(parts, expected);
}

#[test]
fn ice_rez_discounts_count_the_other_ice_and_stack_with_run_and_rig_taxes() {
    let mut b = fixture();
    let reverb = install(&mut b, "reverb", "archives");
    let ivik = install(&mut b, "ivik", "rd");
    let gate = install(&mut b, "whitespace", "hq");
    let fees = |b: &Board| [fee(b, reverb), fee(b, ivik)];
    assert_eq!(fees(&b), [2, 7]);
    let cost = fee(&b, gate);
    b.game.rez(gate, cost).unwrap();
    b.game.settle().unwrap();
    assert_eq!(fees(&b), [3, 6]);
    put(&mut b, "fransofia_ward");
    assert_eq!(fees(&b), [4, 7]);
    event(&mut b, "tread_lightly");
    let mut taxed = false;
    drain(&mut b.game, |g| {
        if g.run.as_ref().and_then(|r| r.ice) == Some(ivik) {
            taxed = true;
            assert_eq!(g.ice_rez_cost(g.piece(ivik).unwrap()), Some(10));
        }
        site_choice(g, "rd")
    });
    assert!(taxed);
    assert_eq!(fee(&b, ivik), 7);
}

#[test]
fn hq_theft_reduces_install_and_rez_costs_and_ghosttongue_discounts_events() {
    let mut b = fixture();
    let hype = place(&mut b, "hype_machine");
    assert_eq!(fee(&b, hype), 6);
    hand(&mut b, "offworld_office");
    run_to_end(&mut b.game, "hq", |_| None);
    assert_eq!(fee(&b, hype), 0);
    let kit = hand(&mut b, "penumbral_toolkit");
    b.game.runner.credits = 0;
    let action = action_install(&b.game, kit).unwrap();
    b.game.apply(action).unwrap();
    drain(&mut b.game, |_| None);
    assert!(installed(&b, kit));
    hand(&mut b, "unity");
    let ghost = put(&mut b, "ghosttongue");
    b.game.runner.credits = 4;
    let gamble = event(&mut b, "sure_gamble");
    assert_eq!(b.game.runner.credits, 9);
    price(&b.game, gamble, (5, 4), &[(ghost, -1)]);
}

#[test]
fn a_proposed_hq_install_changes_the_same_event_quote_for_the_defender_and_runner() {
    let mut b = fixture();
    hand(&mut b, "unity"); // Ghosttongue's installation damage.
    put(&mut b, "ghosttongue");
    let tailgate = hand(&mut b, "tailgate");
    let id = piece(&b, tailgate).id;
    install(&mut b, "whitespace", "hq");
    b.game.side = Corp;
    let before = b.game.observe(Corp, &[]).unwrap();
    let standing = i64::from(b.game.runner_hand_cost(piece(&b, tailgate)));
    assert!(standing > 0);
    assert_eq!(before.opening_event(id, None).unwrap().price, standing);
    assert_eq!(
        before.opening_event(id, Some("rd")).unwrap().price,
        standing
    );
    b.game.side = Runner;
    install(&mut b, "palisade", "hq");
    let price = i64::from(b.game.runner_hand_cost(piece(&b, tailgate)));
    assert_eq!(price, standing - 1);
    assert_eq!(before.opening_event(id, Some("hq")).unwrap().price, price);
    assert_eq!(
        b.game
            .observe(Runner, &[])
            .unwrap()
            .opening_event(id, None)
            .unwrap()
            .price,
        price
    );
}

#[test]
fn paid_rez_prices_belong_to_the_rez_and_include_all_three_modifiers() {
    let mut b = fixture();
    let vovo = live(&mut b, "vovo_ozetti", "hq");
    let ice = install(&mut b, "palisade", "hq");
    let tax = put(&mut b, "fransofia_ward");
    let tread = event(&mut b, "tread_lightly");
    drain(&mut b.game, |g| {
        site_choice(g, "hq").or_else(|| {
            g.actions()
                .into_iter()
                .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == ice))
        })
    });
    let entry = b
        .game
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Rezzed { card, paid: 5 } if card.uid == ice))
        .unwrap();
    assert_eq!(entry.origin.cause.source().map(|s| s.uid), Some(ice));
    price(&b.game, ice, (3, 5), &[(vovo, -2), (tax, 1), (tread, 3)]);
}

#[test]
fn tucana_can_still_grant_a_free_rez_after_the_runner_trashes_it_then_steals() {
    let mut b = fixture();
    let office = place(&mut b, "offworld_office");
    let server = site(&b, office);
    let grid = live(&mut b, "tucana", &server);
    let ice = top(&mut b, "palisade");
    b.game.begin_recording();
    run_to_end(&mut b.game, &server, |g| {
        g.actions().into_iter().find(|a| match a {
            Action::Encounter(Access::Root(uid)) => *uid == grid,
            Action::Encounter(Access::Trash(_) | Access::Steal) | Action::Answer(true) => true,
            Action::Select(uid) => *uid == ice,
            _ => false,
        })
    });
    assert!(has(&b.game.corp.discard, grid));
    assert!(has(&b.game.runner.scored, office));
    assert!(piece(&b, ice).rezzed);
    assert!(b.game.activity().events.iter().any(
        |e| matches!(e.fact, Occurrence::Rezzed { card, paid: 0 } if card.uid == ice)
            && e.origin.cause.source().is_some_and(|s| s.uid == grid)
    ));
    assert_eq!(b.game.corp.credits, 30);
}

#[test]
fn urban_art_pays_for_installation_and_methuselah_pays_during_the_run() {
    let mut b = fixture();
    let art = put(&mut b, "urban_art_vernissage");
    let meth = put(&mut b, "methuselah");
    for uid in [art, meth] {
        edit(&mut b, uid).credits = 2;
    }
    b.game.runner.credits = 0;
    let gauss = hand(&mut b, "gauss");
    assert_eq!(pay::install(&b.game, piece(&b, gauss).id), 2);
    assert_eq!(pay::event(&b.game, crate::id("sure_gamble").unwrap()), 0);
    let action = action_install(&b.game, gauss).unwrap();
    b.game.apply(action).unwrap();
    drain(&mut b.game, |_| None);
    assert!(installed(&b, gauss));
    assert_eq!(piece(&b, art).credits, 0);
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    assert_eq!(pay::ability(&b.game, gauss), 2);
    pay::ability_pay(&mut b.game, gauss, 2).unwrap();
    assert_eq!(piece(&b, meth).credits, 0);
}

#[test]
fn bahia_bands_only_pays_trash_costs_while_trick_shot_pays_any_run_cost() {
    for print in ["bahia_bands", "trick_shot"] {
        let mut b = fixture();
        let target = top(&mut b, "nico_campaign");
        b.game.runner.credits = crate::id(print).unwrap().card().cost.unwrap();
        let uid = event(&mut b, print);
        let mut spent = false;
        drain(&mut b.game, |g| {
            let menu = g.actions();
            if let Some(a) = menu
                .iter()
                .find(|a| matches!(a, Action::Encounter(Access::Trash(_))))
            {
                assert!(has(&g.corp.deck, target));
                assert_eq!(g.runner.credits, 0);
                let any = print == "trick_shot";
                assert_eq!(pay::trash(g), if any { 6 } else { 4 });
                assert_eq!(pay::ability(g, uid), if any { 6 } else { 0 });
                spent = true;
                return Some(a.clone());
            }
            site_choice(g, "rd").or_else(|| {
                menu.into_iter().find(|a| {
                    matches!(
                        a,
                        Action::Runner(Pick::Mode(runner::Mode::TrashBudget | runner::Mode::Draw))
                    )
                })
            })
        });
        assert!(spent, "{print}");
        assert!(has(&b.game.corp.discard, target));
        assert_eq!(b.game.runner.credits, 0);
    }
}

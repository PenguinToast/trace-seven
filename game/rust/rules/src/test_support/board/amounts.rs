//! Suggested amounts in amountCardChoices and corpAssetAmounts. Check
//! message structure separately from the amount used to select a move.
use super::{
    Board,
    identity::{choose, hand, start},
    operation_modes::{fixture, play},
    roots::{
        ability, activate, amount, answer, archived, edit, finish, has, install, installed, live,
        piece, runner, select, table, through,
    },
};
use crate::{Side::Runner, run};
use serde_json::{Value, json};

pub(super) fn number(key: &str, n: i16) -> Value {
    json!({"key":key,"args":{"0":n}})
}
fn joined(separator: &str, parts: impl IntoIterator<Item = Value>) -> Value {
    let mut v = json!({"key":"@join","args":{"separator":separator}});
    for (i, msg) in parts.into_iter().enumerate() {
        v["args"][i.to_string()] = msg;
    }
    v
}
pub(super) fn series(parts: impl IntoIterator<Item = Value>) -> Value {
    joined(" · ", parts)
}

#[track_caller]
pub(super) fn recommended(b: &Board, n: i16, preview: Option<Value>) -> usize {
    let offers = b.offers();
    let preferred = offers
        .iter()
        .enumerate()
        .filter(|(_, o)| o["amountOffer"]["preferred"] == true)
        .collect::<Vec<_>>();
    assert_eq!(preferred.len(), 1, "{offers:?}");
    let (index, row) = preferred[0];
    assert_eq!(row["amountOffer"]["value"], n, "{row:?}");
    if let Some(p) = preview {
        assert_eq!(row["amountOffer"]["preview"], p);
    }
    index
}

#[track_caller]
fn suggest_mode(b: &mut Board, n: i16, preview: Option<Value>) {
    let i = recommended(b, n, preview);
    assert_eq!(b.offers()[i]["mode"], n);
    b.choose_index(i, None)
}

fn attack(print: &str, credits: i16) -> (Board, Vec<crate::Uid>) {
    let mut b = super::identity::opening();
    start(&mut b, Runner);
    let event = hand(&mut b, print);
    let mut cards = vec![hand(&mut b, "project_atlas")];
    if print == "wanton_destruction" {
        cards.push(hand(&mut b, "hedge_fund"));
    }
    b.game.corp.credits = credits;
    b.game.runner.clicks = 5;
    b.game.runner.credits = 10 + piece(&b, event).id.card().cost.unwrap();
    choose(&mut b, event);
    through(&mut b, |b| {
        b.offers().iter().any(|o| o.get("amountOffer").is_some())
    });
    (b, cards)
}

#[test]
fn drain_previews_cap_the_loss_at_the_current_corp_pool_even_when_overpaying() {
    for (print, pool, n, change, tags) in [
        ("account_siphon", 2, 2, 4, 2),
        ("diversion_of_funds", 7, 5, 5, 0),
        ("vamp", 2, 2, -2, 1),
    ] {
        let (mut b, cards) = attack(print, pool);
        let offers = b.offers();
        assert!(
            offers
                .iter()
                .any(|o| o["amountOffer"]["value"] == 0 && o["amountOffer"]["replaces"] == true)
        );
        let loss = json!({"key":"Corp loses {credits}","args":{"credits":format!("{n}₡")}});
        let preview = match tags {
            1 => {
                let vamp = |x| {
                    series([
                        number("Pay {0}₡", x),
                        loss.clone(),
                        json!({"key":"Take 1 tag"}),
                    ])
                };
                let over = offers
                    .iter()
                    .find(|o| o["amountOffer"]["value"] == 10)
                    .unwrap();
                assert_eq!(over["amountOffer"]["preview"], vamp(10));
                vamp(n)
            }
            2 => series([
                loss,
                series([number("Gain {0}₡", change), json!({"key":"Take 2 tags"})]),
            ]),
            _ => series([loss, number("Gain {0}₡", change)]),
        };
        let i = recommended(&b, n, Some(preview));
        b.choose_index(i, None);
        finish(&mut b);
        assert_eq!(b.game.runner.credits, 10 + change);
        assert_eq!(b.game.corp.credits, pool - n);
        assert_eq!(b.game.runner.tags, tags);
        assert!(has(&b.game.corp.hand, cards[0]));
    }
}

#[test]
fn the_hq_size_caps_the_recommended_clicks_but_leaves_overpayment_legal() {
    let (mut b, cards) = attack("wanton_destruction", 5);
    let preview = |n| json!({"key":"{0}[click] · Trash {1} at random","args":{"0":n,"1":2}});
    let offers = b.offers();
    let all = offers
        .iter()
        .find(|o| o["amountOffer"]["value"] == 4)
        .unwrap();
    assert_eq!(all["amountOffer"]["preview"], preview(4));
    let i = recommended(&b, 2, Some(preview(2)));
    b.choose_index(i, None);
    finish(&mut b);
    assert_eq!(b.game.runner.clicks, 2);
    assert!(cards.iter().all(|&uid| has(&b.game.corp.discard, uid)));
}

#[test]
fn shutdown_only_accounts_for_public_targets_reachable_from_the_remaining_deck() {
    for (size, n) in [(2, 0), (5, 3)] {
        let mut b = fixture();
        b.game.last_runner.attempted = true;
        b.game.corp.deck.truncate(size);
        let target = install(&mut b, "mimic", "");
        let other = install(&mut b, "gordian_blade", "");
        let hidden = super::identity::install(&mut b, "self_modifying_code", "");
        edit(&mut b, hidden).faceup = false;
        play(&mut b, "power_shutdown");
        assert_eq!(b.game.actions().len(), size + 1);
        let i = recommended(&b, n, Some(number("Trash {0} from R&D", n)));
        b.choose_index(i, None);
        if b.game.actions().contains(&crate::Action::Select(target)) {
            choose(&mut b, target);
        }
        finish(&mut b);
        assert_eq!(b.game.corp.deck.len(), size - n as usize);
        assert_eq!(has(&b.game.runner.discard, target), n != 0);
        assert_eq!(installed(&b, target), n == 0);
        assert!(installed(&b, other) && installed(&b, hidden));
        assert!(!piece(&b, hidden).faceup);
    }
}

#[test]
fn archives_damage_suggests_lethal_or_one_and_the_runner_can_take_the_point_instead() {
    for (funds, n) in [(5, 1), (9, 6)] {
        let mut b = table();
        let trap = archived(&mut b, "shi_kyu");
        runner(&mut b);
        b.game.corp.credits = funds;
        b.run("archives");
        through(&mut b, |b| {
            b.offers().iter().any(|a| a.get("amountOffer").is_some())
        });
        let hit = joined(
            " / ",
            [
                number("{0} net damage", n),
                json!({"key":"−1 agenda point"}),
            ],
        );
        suggest_mode(&mut b, n, Some(series([number("Pay {0}₡", n), hit])));
        answer(&mut b, trap, n == 1);
        finish(&mut b);
        assert_eq!(b.game.corp.credits, funds - n);
        assert_eq!(b.game.runner.points, if n == 1 { 0 } else { -1 });
        assert_eq!(b.game.runner.hand.len(), if n == 1 { 4 } else { 5 });
    }
}

#[test]
fn protecting_hq_suggests_only_complete_pairs_but_allows_an_odd_payment() {
    for (size, n, paid) in [(0, 0, 0), (2, 4, 4), (5, 6, 3)] {
        let mut b = fixture();
        let root = live(&mut b, "alexa_belsky", "new");
        b.game.corp.hand.truncate(size);
        b.game.runner.credits = 7;
        activate(&mut b, root);
        let preview = series([
            number("Pay {0}₡", n),
            json!({"key":"HQ"}),
            number("Keep {0}", n / 2),
        ]);
        let i = recommended(&b, n, Some(preview));
        assert_eq!(b.offers()[i]["mode"], n);
        amount(&mut b, root, paid);
        finish(&mut b);
        assert_eq!(b.game.corp.hand.len(), (paid / 2) as usize);
        assert_eq!(b.game.runner.credits, 7 - paid);
        assert!(has(&b.game.corp.discard, root));
    }
}

#[test]
fn deposit_reserves_the_activation_fee() {
    let mut b = fixture();
    let vault = live(&mut b, "sealed_vault", "new");
    b.game.corp.credits = 9;
    ability(&mut b, vault, 0);
    suggest_mode(&mut b, 8, Some(number("Place {0}₡", 8)));
    assert_eq!(piece(&b, vault).credits, 8);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn cashing_out_uses_the_counter_balance_before_trash() {
    let mut b = fixture();
    let contract = live(&mut b, "reconstruction_contract", "new");
    let agenda = install(&mut b, "project_atlas", "new");
    edit(&mut b, contract).advancement = 5;
    activate(&mut b, contract);
    // With one eligible agenda Smart can take the forced target.
    if b.game.actions().contains(&crate::Action::Select(agenda)) {
        select(&mut b, contract, agenda);
    }
    suggest_mode(&mut b, 5, None);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, contract));
    assert_eq!(piece(&b, agenda).advancement, 5);
}

#[test]
fn advancement_transfer_considers_the_break_threshold_and_external_strength_modifiers() {
    for (name, start, boost, n) in [
        ("akhet", 1, false, 2),
        ("akhet", 3, false, 0),
        ("ice_wall", 0, false, 1),
        ("asteroid_belt", 0, false, 0),
        ("vanilla", 0, false, 0),
        ("vanilla", 0, true, 1),
    ] {
        let mut b = fixture();
        let source = live(&mut b, "anson_rose", "new");
        let ice = install(&mut b, name, "rd");
        if boost {
            live(&mut b, "isaac_liberdade", "rd");
        }
        edit(&mut b, source).advancement = 6;
        edit(&mut b, ice).advancement = start;
        b.game.rez(ice, 0).unwrap();
        b.game.settle().unwrap();
        suggest_mode(&mut b, n, None);
        assert_eq!(piece(&b, source).advancement, 6 - n);
        assert_eq!(piece(&b, ice).advancement, start + n);
    }
}

#[test]
fn tax_recommendation_counts_existing_power_and_other_taxes_on_the_server() {
    for (cold, n, fee) in [(false, 2, 6), (true, 1, 5)] {
        let mut b = fixture();
        let service = install(&mut b, "reduced_service", "rd");
        if cold {
            let other = live(&mut b, "cold_site_server", "rd");
            edit(&mut b, other).power = 1;
        }
        b.game.runner.credits = 4;
        b.game.corp.credits = 5;
        edit(&mut b, service).power = 1;
        b.game.rez(service, 0).unwrap();
        b.game.settle().unwrap();
        let tax = joined(" ", [json!({"key":"Run cost"}), number("+{0}₡", fee)]);
        suggest_mode(&mut b, n, Some(series([number("Pay {0}₡", n), tax])));
        assert_eq!(b.game.corp.credits, 5 - n);
        assert_eq!(piece(&b, service).power, 1 + n);
        assert_eq!(
            run::fees::quote(&b.game, b.game.server("rd").unwrap()).credits,
            fee
        );
    }
}

//! Hand actions for the native manual simulator.
//! Quotes never imply that resolution is supported.
use crate::catalog::{Kind, Side, card};
use crate::game::{Action, Game};

/// Private deck searches use a stable ordering by the engine's physical
/// print name. Numeric IDs have this order only in the original catalogue.
/// Keep ties in their original deck order so the chosen copy stays exact.
#[cfg(feature = "catalog-probe")]
pub(crate) fn search_key(action: &Action) -> Option<&'static str> {
    action.id.map(|id| card(id).id.as_str())
}

#[cfg(not(feature = "catalog-probe"))]
pub(crate) fn search_key(action: &Action) -> Option<crate::deal::CardId> {
    action.id
}

pub(crate) fn available(g: &Game, name: &str) -> bool {
    match name {
        // Additional costs require an installed card.
        "isolation" | "sell_out" => g.rig.has_kind(Kind::Resource),
        "spec_work" => g.rig.has_kind(Kind::Program),
        "rejig" => g.rig.has_kind(Kind::Program) || g.rig.has_kind(Kind::Hardware),
        "eye_for_an_eye" | "privileged_access" => g.tags == 0,
        "shipment_from_vladisibirsk" => g.tags >= 2,
        "retribution"
        | "backroom_machinations"
        | "trust_operation"
        | "hypoxia"
        | "end_of_the_line"
        | "bigger_picture"
        | "unleash" => g.tags > 0,
        // Runner success remains relevant throughout the following Corp turn.
        "public_trail" | "focus_group" | "scapenet" => g.success,
        "complete_image" => g.success && g.points[1] >= 3,
        "measured_response" => g.success && g.points[0].max(g.points[1]) >= 4,
        "game_over" | "distributed_tracing" | "reprise" => g.rig.stole,
        "oppo_research" | "active_policing" | "bring_them_home" => g.rig.stole || g.rig.trashed,
        "time_bomb" => g.rig.successful_centrals != 0,
        "deep_dive" | "chain_reaction" => g.rig.all_centrals(),
        "digital_rights_management" => g.serial > 1 && !g.rig.hq_success(),
        "myoshu" => g.scored_older,
        "moshing" => g.hand(Side::Runner).len() >= 4,
        // An ability can refund clicks or increase them above the allotment.
        "in_the_groove" | "petty_cash" => !g.acted,
        _ => true,
    }
}

pub(crate) fn play_clicks(g: &Game, p: &crate::catalog::Card) -> u8 {
    if p.subtypes.iter().any(|s| s == "double") {
        if p.side.is_corp() && crate::servers::roots::double_discount(g) {
            1
        } else {
            2
        }
    } else if p.subtypes.iter().any(|s| s == "triple") {
        3
    } else {
        1
    }
}

/// Append the hand portion of engine/actions.ts basics in physical copy order.
/// A warning (e.g. Seamless Launch without targets) does not remove an option.
pub fn hand_options(g: &Game, out: &mut Vec<Action>) {
    let seat = g.side as usize;
    let clicks = g.clicks[seat];
    if clicks == 0 {
        return;
    }
    let credits = g.credits[seat];
    // Bling adds playable cards after the grip. They remain hosted until
    // actually played, so discard, damage and costs see the true grip.
    let grip = g.hand(g.side);
    let hosted = if g.side == Side::Runner {
        &g.rig.bling[..]
    } else {
        &[]
    };
    let host = (!hosted.is_empty()).then(|| {
        g.rig
            .pieces
            .iter()
            .position(|p| card(p.id).id == "bling")
            .unwrap()
    });
    for (index, &id) in grip.iter().chain(hosted).enumerate() {
        let p = card(id);
        let name = p.id.as_str();
        let hand = (index < grip.len()).then_some(index);
        let rig_hosted = index.checked_sub(grip.len());
        // A printed hand ability precedes the install for the same copy.
        // Expend quotes its price in the label and hides agenda titles.
        if credits >= 1
            && match name {
                "slash_and_burn_agriculture"
                | "eminent_domain"
                | "tree_line"
                | "descent"
                | "tocsin" => true,
                "angelique_garza_correa" => g.points[0].max(g.points[1]) >= 3,
                _ => false,
            }
        {
            out.push(Action {
                kind: "expend",
                id: (p.kind != Kind::Agenda).then_some(id),
                hand,
                ..Action::default()
            });
        }
        if p.kind == Kind::Identity
            || p.memory.is_some_and(|mu| mu > g.rig.max_memory())
            || !(available(g, name)
                || (rig_hosted.is_some() && name == "moshing" && grip.len() == 3))
        {
            continue;
        }
        let mut play = Action {
            kind: "play",
            hand,
            rig: rig_hosted.and(host),
            rig_hosted,
            id: Some(id),
            ..Action::default()
        };
        if g.side.is_corp() && p.kind != Kind::Operation {
            crate::servers::quotes(g, play, out);
            continue;
        }
        if matches!(p.kind, Kind::Operation | Kind::Event) {
            if g.delayed.lockdown.is_some() && p.subtypes.iter().any(|s| s == "lockdown") {
                continue;
            }
            let cost = play_clicks(g, p);
            if cost > clicks {
                continue;
            }
            play.click_cost = (cost > 1).then_some(cost);
            // IP Enforcement has a variable (null) quote and no minimum.
            play.credit_cost = if p.kind == Kind::Event {
                crate::rig::event_price(g, id)
            } else {
                p.cost
            };
        } else {
            if !crate::rig::can_install(g, id) {
                continue;
            }
            play.credit_cost = Some(crate::rig::price(g, id));
        }
        // Program installation already considered MU, discounts and the
        // credits available for this exact target.
        if !g.side.is_corp() && p.kind != Kind::Event {
            out.push(play);
            continue;
        }
        let spendable = if g.side.is_corp() {
            credits
        } else {
            crate::rig::credits::money(g, crate::rig::credits::Purpose::Play)
        };
        if play.credit_cost.unwrap_or(0) <= spendable {
            out.push(play);
        }
    }
    if g.side.is_corp() && !g.acted {
        for (index, &id) in g.discard[0].iter().enumerate() {
            let print = card(id);
            if print.id == "petty_cash" && print.cost.is_some_and(|n| credits >= n) {
                out.push(Action {
                    kind: "play",
                    dynamic: Some("discard-action"),
                    archives: Some(index),
                    id: Some(id),
                    credit_cost: print.cost,
                    ..Action::default()
                });
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn test_game(side: Side, names: &[&str], clicks: u8, credits: i16) -> Game {
    use crate::catalog::{Registration, id};
    use std::collections::BTreeMap;
    let lists: BTreeMap<String, Registration> =
        serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
    let corp = lists["boosted-corp"].expand(Side::Corp).unwrap();
    let runner = lists["boosted-runner"].expand(Side::Runner).unwrap();
    let mut g = Game::new("menu", &corp, &runner).unwrap();
    g.active = side;
    g.side = side;
    g.phase = crate::game::Phase::Action;
    g.serial = if side.is_corp() { 1 } else { 2 };
    g.clicks[side as usize] = clicks;
    g.credits[side as usize] = credits;
    let cards = names.iter().map(|n| id(n).unwrap()).collect();
    if side.is_corp() {
        g.deal.corp.hand = cards;
    } else {
        g.deal.runner.hand = cards;
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn menu(side: Side, names: &[&str], clicks: u8, credits: i16) -> Vec<Action> {
        let g = test_game(side, names, clicks, credits);
        let mut actions = Vec::new();
        hand_options(&g, &mut actions);
        actions
    }

    #[test]
    fn petty_cash_replay_refunds_the_click_but_consumes_first_action() {
        let mut g = test_game(Side::Corp, &["petty_cash"], 3, 3);
        let cash = id("petty_cash").unwrap();
        g.archive(cash, false);
        g.archive(id("hedge_fund").unwrap(), true);
        let mut actions = Vec::new();
        hand_options(&g, &mut actions);
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[1].archives, Some(0));
        g.apply(actions[1]).unwrap();
        assert_eq!((g.clicks[0], g.credits[0]), (3, 5));
        assert_eq!(g.archives_public, [true]);
        assert_eq!(g.discard[0], [id("hedge_fund").unwrap()]);
        assert_eq!(g.servers.removed, [cash]);
        actions.clear();
        hand_options(&g, &mut actions);
        assert!(actions.is_empty());
    }

    #[test]
    fn archives_replay_still_allows_a_hand_operation_as_mirrormorph_bonus() {
        let mut g = test_game(Side::Corp, &["hedge_fund"], 3, 5);
        g.identities[0] = id("mirrormorph_endless_iteration").unwrap();
        g.archive(id("petty_cash").unwrap(), false);
        let mut menu = Vec::new();
        for kind in ["play", "credit", "draw"] {
            g.actions(&mut menu);
            let action = menu
                .iter()
                .find(|a| a.kind == kind && (kind != "play" || a.archives.is_some()))
                .copied()
                .unwrap();
            g.apply(action).unwrap();
            if kind != "draw" {
                for _ in 0..2 {
                    g.actions(&mut menu);
                    g.apply(*menu.iter().find(|a| a.kind == "continue").unwrap())
                        .unwrap();
                }
            }
        }
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.mode == Some("action")).unwrap())
            .unwrap();
        g.actions(&mut menu);
        assert!(menu.iter().any(|a| a.hand == Some(0) && a.kind == "play"));
        assert!(!menu.iter().any(|a| matches!(a.kind, "credit" | "draw")));
    }

    #[test]
    fn tags_unlock_operations_and_forbid_untagged_events() {
        let mut corp = test_game(
            Side::Corp,
            &["retribution", "shipment_from_vladisibirsk"],
            3,
            20,
        );
        let mut runner = test_game(
            Side::Runner,
            &["eye_for_an_eye", "privileged_access"],
            4,
            20,
        );
        for tags in 0..=2 {
            corp.tags = tags;
            runner.tags = tags;
            let mut rows = Vec::new();
            hand_options(&corp, &mut rows);
            assert_eq!(rows.len(), tags as usize);
            rows.clear();
            hand_options(&runner, &mut rows);
            assert_eq!(rows.len(), if tags == 0 { 2 } else { 0 });
        }
    }

    #[test]
    fn empty_servers_are_free_and_warnings_are_not_restrictions() {
        let hq = [
            "public_trail",
            "offworld_office",
            "retribution",
            "seamless_launch",
            "manegarm_skunkworks",
            "government_subsidy",
            "palisade",
        ];
        let rows = menu(Side::Corp, &hq, 1, 1);
        assert_eq!(rows.len(), 10);
        assert_eq!((rows[0].hand, rows[0].server), (Some(1), Some("new")));
        assert_eq!((rows[1].hand, rows[1].credit_cost), (Some(3), Some(1)));
        for (group, slot) in rows[2..].chunks(4).zip([4, 6]) {
            for (row, server) in group.iter().zip(["hq", "rd", "archives", "new"]) {
                assert_eq!(row.server, Some(server));
                assert_eq!(row.hand, Some(slot));
                assert_eq!(row.credit_cost, Some(0));
            }
        }
    }

    #[test]
    fn expend_precedes_install_and_omits_agenda_titles() {
        let hq = ["eminent_domain", "tocsin", "angelique_garza_correa"];
        let rows = menu(Side::Corp, &hq, 1, 1);
        assert_eq!(rows.len(), 11);
        assert_eq!(
            (rows[0].kind, rows[0].hand, rows[0].id),
            ("expend", Some(0), None)
        );
        assert_eq!((rows[1].kind, rows[1].hand), ("play", Some(0)));
        assert_eq!(
            (rows[2].kind, rows[2].id),
            ("expend", Some(id("tocsin").unwrap()))
        );
        assert_eq!(rows[2].credit_cost, None);
        assert!(rows[3..].iter().all(|a| a.kind == "play"));
        assert!(menu(Side::Corp, &hq, 1, 0).iter().all(|a| a.kind == "play"));
    }

    #[test]
    fn preserve_copy_slots_and_last_click_options() {
        let grip = [
            "vrcation",
            "jailbreak",
            "vrcation",
            "creative_commission",
            "botulus",
            "lie_low",
        ];
        let rows = menu(Side::Runner, &grip, 1, 1);
        assert_eq!(rows.len(), 4);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row.hand, Some(i));
            assert_eq!(row.id, Some(id(grip[i]).unwrap()));
            assert_eq!(row.click_cost, None);
        }
        assert_eq!(rows[1].credit_cost, Some(0));
        assert_eq!(menu(Side::Runner, &grip, 2, 1)[4].click_cost, Some(2));
    }
}

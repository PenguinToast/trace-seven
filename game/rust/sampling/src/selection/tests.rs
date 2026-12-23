use super::*;
use serde_json::{Value, json};
use trace7_live::manual::ManualMatch;
use trace7_rules::{Action, Side::Runner};

fn encounter(ice: &str, rig: Value, credits: i16) -> ManualMatch {
    let mut m=ManualMatch::from_puzzle(&json!({
   "id":"selectors", "side":"runner","target":{"kind":"points"},"clicks":3,
   "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund","ice_wall"]},
   "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,"deck":["sure_gamble","diesel"]},
   "servers":[{"id":"hq","ice":[ice],"root":[]}],"rig":rig
 })).unwrap();
    for _ in 0..16 {
        let g = m.trusted_game();
        if g.side == Runner && g.window() == Some("encounter-ice") {
            return m;
        }
        let s = g.side;
        let actions = m.menu(s);
        let choice = actions
            .iter()
            .position(|a| a == &Action::Run("hq".into()))
            .or_else(|| actions.iter().position(|a| a == &Action::Continue))
            .unwrap_or_else(|| panic!("expected run or pass for {s:?}, got {actions:?}"));
        m.apply(s, m.revision(), choice).unwrap();
    }
    panic!("did not encounter {ice}");
}

fn apply(m: &mut ManualMatch, p: &Selection<'_>) {
    let handles = p.handles.iter().map(|h| h.to_string()).collect::<Vec<_>>();
    m.apply_break(Runner, m.revision(), p.offer, p.ice, &handles)
        .unwrap();
}
fn broken(m: &ManualMatch) -> Vec<bool> {
    m.trusted_game()
        .run
        .as_ref()
        .unwrap()
        .subs
        .iter()
        .map(|s| s.broken)
        .collect()
}

#[test]
fn sampled_boost_preserves_the_teacher_menu_and_pays_for_just_two_pharos_rows() {
    let mut m = encounter("pharos", json!(["cleaver"]), 6);
    let view = m.observation(Runner).unwrap();
    let extra = selections(&view);
    let fresh = m.observation(Runner).unwrap();
    assert_eq!(view.offers, fresh.offers);
    assert!(
        view.offers
            .iter()
            .any(|o| o.auto_break && o.credit_cost == 6)
    );
    let mut modes = extra.iter().map(|p| p.mode).collect::<Vec<_>>();
    modes.sort();
    assert_eq!(modes, [1, 2, 3, 4, 5, 6], "{extra:?}");
    let second = extra.iter().find(|p| p.mode == 6).unwrap();
    let context = crate::features::Context::default();
    let base = crate::features::encode(&view, &context).unwrap();
    let expanded = crate::features::encode_with_selections(&view, &context).unwrap();
    assert_eq!(base.actions, expanded.actions[..view.offers.len()]);
    assert_eq!(expanded.board, base.board);
    let row = expanded.actions[view.offers.len() + extra.iter().position(|p| p.mode == 6).unwrap()];
    assert_eq!([row[5], row[8], row[9], row[21], row[27]], [5, 2, 4, 1, 0]);
    assert_eq!(expanded.board[row[3] as usize - 1][1], 15);
    assert_eq!(second.cost.credits, 5);
    assert_eq!(second.rows, [1, 2]);
    let quote = view.offers[second.offer].break_quote.as_deref().unwrap();
    assert_eq!(quote.pump.unwrap().1, 4);
    assert_eq!(second.prevented.end, Some("run"));
    assert_eq!(second.prevented.damage.unwrap_or(0), 0);
    assert_eq!(
        second.ice,
        view.run.as_ref().unwrap().ice.as_ref().unwrap().uid
    );
    apply(&mut m, second);
    assert_eq!(m.trusted_game().runner.credits, 1);
    assert_eq!(broken(&m), [false, true, true]);
    let next = m.observation(Runner).unwrap();
    assert!(
        next.offers
            .iter()
            .any(|o| o.direct_break().is_some_and(|q| q.eligible.len() == 1))
    );
    assert!(selections(&next).is_empty());
}

#[test]
fn printed_caps_grants_double_click_and_exact_counter_breaks_keep_their_costs() {
    let mut m = encounter("afshar", json!(["unity", "stick_and_poke"]), 10);
    let view = m.observation(Runner).unwrap();
    let pairs = selections(&view)
        .into_iter()
        .filter(|p| p.rows.len() == 2)
        .collect::<Vec<_>>();
    assert_eq!(
        pairs.iter().map(|p| p.rows.as_slice()).collect::<Vec<_>>(),
        [&[0, 1], &[0, 2]]
    );
    assert_eq!(pairs[1].prevented.damage, Some(1));
    assert_eq!(pairs[1].prevented.end, Some("run"));
    apply(&mut m, &pairs[1]);
    assert_eq!(broken(&m), [true, false, true]);
    assert_eq!(m.trusted_game().runner.credits, 8);

    let mut h = encounter("tyr", json!([]), 10);
    let view = h.observation(Runner).unwrap();
    let click = selections(&view).into_iter().find(|p| p.mode == 5).unwrap();
    assert_eq!(click.cost.clicks, 2);
    apply(&mut h, &click);
    assert_eq!(h.trusted_game().runner.clicks, 0);
    assert_eq!(h.trusted_game().next_clicks, 2);

    let mut k = encounter(
        "pharos",
        json!([{"id":"lobisomem","counters":{"power":1}}]),
        10,
    );
    for _ in 0..2 {
        let view = k.observation(Runner).unwrap();
        let pump = view
            .offers
            .iter()
            .position(|o| o.pump_strength > 0 && !o.auto_break)
            .unwrap();
        k.apply(Runner, k.revision(), pump).unwrap();
    }
    let view = k.observation(Runner).unwrap();
    let exact = selections(&view)
        .into_iter()
        .filter(|p| {
            let rate = view.offers[p.offer].break_quote.as_deref().unwrap().rate;
            rate.exact && rate.per == trace7_rules::cards::ice::BreakLimit::Fixed(2)
        })
        .collect::<Vec<_>>();
    assert_eq!(exact.len(), 3);
    assert!(exact.iter().all(|p| p.rows.len() == 2));
    apply(&mut k, &exact[0]);
    assert_eq!(k.trusted_game().rig[0].power, 0);
    assert_eq!(k.trusted_game().runner.credits, 6);
}

#[test]
fn large_variable_encounters_explore_every_affordable_size_within_budget() {
    let m = encounter("tyr", json!([]), 10);
    let mut view = m.observation(Runner).unwrap();
    let q = view
        .offers
        .iter_mut()
        .find_map(|o| o.break_quote.as_deref_mut())
        .unwrap();
    q.eligible = (0..60).collect();
    q.rows = (0..60).map(|n| format!("row{n}")).collect();
    q.printed = q.eligible[..30].to_vec();
    q.limit = 1;
    q.max = 31;
    view.run
        .as_mut()
        .unwrap()
        .ice
        .as_mut()
        .unwrap()
        .subs
        .resize_with(60, Default::default);
    let extra = selections(&view);
    use std::collections::BTreeSet;
    assert_eq!(extra.len(), 64);
    assert_eq!(
        extra.iter().map(|p| p.mode).collect::<BTreeSet<_>>().len(),
        64
    );
    assert_eq!(
        extra.iter().map(|p| &p.rows).collect::<BTreeSet<_>>().len(),
        64
    );
    assert_eq!(
        extra
            .iter()
            .map(|p| p.rows.len())
            .collect::<BTreeSet<_>>()
            .len(),
        31
    );
    for p in extra {
        let q = view.offers[p.offer].break_quote.as_deref().unwrap();
        assert!(q.accepts(&p.rows));
    }
}

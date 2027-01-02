//! Permute the declarations themselves, before an offer or a saved
//! answer exists. Reversing an emitted menu cannot catch a wrong default.
use super::*;
use crate::orders::{Rule, modes as corp};
use std::sync::LazyLock;
use trace7_catalog::{Kind, PrintId};

fn permutations<T: Copy + 'static>(
    rows: impl Fn(&'static crate::Definition) -> Option<&'static [T]>,
) -> Vec<(PrintId, Vec<T>)> {
    fn visit<T: Copy>(print: PrintId, order: &mut [T], i: usize, out: &mut Vec<(PrintId, Vec<T>)>) {
        if i == order.len() {
            out.push((print, order.to_vec()));
            return;
        }
        for j in i..order.len() {
            order.swap(i, j);
            visit(print, order, i + 1, out);
            order.swap(i, j);
        }
    }
    let mut out = Vec::new();
    for print in trace7_catalog::prints() {
        if let Some(rows) = crate::definition(print).and_then(&rows) {
            visit(print, &mut rows.to_vec(), 0, &mut out);
        }
    }
    out
}

#[test]
fn automatic_and_remaining_rewards_survive_every_display_order() {
    // Registry rows are static. Give reordered fixtures the same lifetime.
    static ORDERS: LazyLock<Vec<(PrintId, Vec<OptionText>)>> =
        LazyLock::new(|| permutations(|d| Some(d.modes?.choices)));
    for (print, choices) in ORDERS.iter() {
        let original = crate::definition(*print).unwrap().modes.unwrap();
        let menu = Menu {
            choices,
            ..*original
        };
        menu.validate();
        for option in original.options() {
            let key = option.reward.key();
            assert_eq!(menu.named(option.id).unwrap().reward.key(), key);
            let mut picked = Chosen::EMPTY;
            assert!(picked.insert(key));
            let picked = serde_json::from_value(serde_json::to_value(picked).unwrap()).unwrap();
            assert!(menu.recognizes(picked));
            assert_eq!(menu.available(picked).count(), choices.len() - 1);
            assert!(!menu.available(picked).any(|o| o.id == option.id));
        }
        for n in 0..=choices.len() {
            assert_eq!(
                menu.next_power_reward(n).map(Reward::key),
                original.next_power_reward(n).map(Reward::key),
                "{print:?} at {n} power"
            );
        }
        if let Count::OrderAtThreat { .. } = menu.count {
            let threshold = crate::effects(*print, crate::Event::OwnTagApplied)
                .find_map(|e| match e {
                    crate::Effect::RunInstruction(
                        crate::selection::RunInstruction::AllModesAtThreat(n),
                    ) => Some(n),
                    _ => None,
                })
                .unwrap();
            let base = menu.at_threat(threshold, i64::from(threshold) - 1).unwrap();
            assert!(matches!(base, AtThreat::Automatic(_)));
            assert!(matches!(
                base.options(),
                [OptionText {
                    reward: Reward::InstallFromHeap {
                        kind: Kind::Resource,
                        discount: 2
                    },
                    ..
                }]
            ));
            let ordered = menu.at_threat(threshold, threshold.into()).unwrap();
            assert!(matches!(ordered, AtThreat::Order(_)));
            assert_eq!(ordered.options().len(), 2);
        }
    }
}

#[test]
fn corp_progress_and_complement_are_bound_to_the_mode_in_every_display_order() {
    type Row = (corp::ModeId, corp::Benefit);
    static ORDERS: LazyLock<Vec<(PrintId, Vec<Row>)>> = LazyLock::new(|| {
        permutations(|d| {
            let Rule::Modes(menu) = d.order_rule? else {
                return None;
            };
            Some(menu.rows)
        })
    });
    for (print, rows) in ORDERS.iter() {
        let Some(Rule::Modes(original)) = crate::definition(*print).unwrap().order_rule else {
            unreachable!()
        };
        let menu = corp::Menu { rows, ..*original };
        menu.validate();
        for &(key, _) in original.rows {
            let expected = original.other(key).map(|(id, _)| id);
            assert_eq!(menu.other(key).map(|(id, _)| id), expected);
            let after = corp::Progress::AfterFirst(key);
            let after: corp::Progress =
                serde_json::from_value(serde_json::to_value(after).unwrap()).unwrap();
            for &(id, _) in rows {
                assert_eq!(after.available(id), id != key);
            }
        }
    }
}

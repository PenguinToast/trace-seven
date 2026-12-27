//! Only executable rules are shared. Card metadata, legality, physical
//! sources, choice targets and saves always identify the exact print.
mod agenda;
mod asset;
mod event;
mod hardware;
mod ice;
mod identity;
mod inherited;
mod operation;
mod program;
mod resource;
mod upgrade;

use crate::{Definition, Definitions, Effect, ai::Hint};
use trace7_catalog::{Kind, PrintId, id};

pub(super) const TYPES: &[(Kind, Definitions)] = &[
    (Kind::Agenda, agenda::CARDS),
    (Kind::Asset, asset::CARDS),
    (Kind::Event, event::CARDS),
    (Kind::Hardware, hardware::CARDS),
    (Kind::Ice, ice::CARDS),
    (Kind::Identity, identity::CARDS),
    (Kind::Operation, operation::CARDS),
    (Kind::Program, program::CARDS),
    (Kind::Resource, resource::CARDS),
    (Kind::Upgrade, upgrade::CARDS),
];

const fn refill<const CREDITS: i16, const DRAW: u8>() -> Definition {
    Definition {
        ai: &[Hint::Refill],
        play: const { &[Effect::gain_and_draw(CREDITS, DRAW as u16)] },
        ..Definition::EMPTY
    }
}

/// A copied instruction names its rule's author even if an edition shares
/// the same executable definition. The physical print is unchanged.
pub fn rule_print(print: trace7_catalog::PrintId) -> trace7_catalog::PrintId {
    let rows = inherited::SHARED;
    rows.binary_search_by_key(&print.name(), |row| row.0)
        .map_or(print, |i| id(rows[i].1).expect("registered base design"))
}

/// The registered card behind a visible piece. Flips still consume the front,
/// and an identity's extra installation never consumes a copy from its deck.
pub fn deck_print(print: PrintId) -> Option<PrintId> {
    if print.card().kind == Kind::Upgrade
        && identity::CARDS
            .iter()
            .any(|(_, d)| d.starting_upgrade == Some(print.name()))
    {
        return None;
    }
    if let Some(d) = crate::definition(print) {
        for modifier in d.modifiers {
            if let crate::Modifier::FrontPrint(front) = modifier {
                return Some(id(front).expect("registered front print"));
            }
        }
    }
    Some(print)
}

/// Bind once, after all explicit definitions have been validated. A missing
/// base leaves the new print unavailable. Subroutines are immutable here:
/// the run holds the current copy and each subroutine's resolution state.
pub(super) fn inherit(by_print: &mut [Option<&'static Definition>]) {
    assert!(inherited::SHARED.windows(2).all(|w| w[0].0 < w[1].0));
    for &(print, base) in inherited::SHARED {
        let base = id(base).expect("Reboot base design");
        let Some(rule) = by_print[base.index()] else {
            continue;
        };
        let print = id(print).expect("Reboot print");
        by_print[print.index()].get_or_insert(rule);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{definition, ice::BreakLimit::Fixed};
    use std::ptr;
    use trace7_catalog::count;

    #[test]
    fn all_flip_fronts_are_registered_and_extra_upgrades_have_no_front() {
        use trace7_catalog::{CURRENT_CARD_POOL, Scope, prints};
        let pool = Scope::new(CURRENT_CARD_POOL, Some("history:reboot-new_normal:")).unwrap();
        let mut counts = [0, 0];
        for print in prints() {
            let Some(d) = definition(print) else { continue };
            let extra = identity::CARDS
                .iter()
                .any(|(_, d)| d.starting_upgrade == Some(print.name()));
            for modifier in d.modifiers {
                if let crate::Modifier::FrontPrint(front) = modifier {
                    let front = id(front).unwrap();
                    assert!(
                        !pool.has(print) && !extra && pool.has(front),
                        "{}",
                        print.name()
                    );
                    assert_eq!(deck_print(print), Some(front));
                    counts[0] += 1;
                }
            }
            if extra {
                assert!(!pool.has(print));
                assert_eq!(deck_print(print), None);
                counts[1] += 1;
            }
        }
        assert!(counts.iter().all(|&n| n > 0));
    }

    #[test]
    fn only_inherit_available_rules_without_an_override() {
        let base = id("rototurret").unwrap();
        let reboot = id("reboot_rototurret").unwrap();
        let original = definition(base).unwrap();
        let replacement = definition(id("viktor_1_0").unwrap()).unwrap();
        let mut table = vec![None; count()];
        inherit(&mut table);
        assert!(table[reboot.index()].is_none());
        table[base.index()] = Some(original);
        table[reboot.index()] = Some(replacement);
        // The Reboot print of Aurora changes its breaker payments.
        table[id("aurora").unwrap().index()] = definition(id("aurora").unwrap());
        inherit(&mut table);
        assert!(ptr::eq(table[reboot.index()].unwrap(), replacement));
        assert!(table[id("reboot_aurora").unwrap().index()].is_none());
    }

    #[test]
    fn print_specific_rules_replace_the_original_instructions() {
        let rule = |name| definition(id(name).unwrap()).unwrap();
        assert_eq!(rule("aurora").breaker.unwrap().break_count, Fixed(1));
        assert_eq!(rule("reboot_aurora").breaker.unwrap().break_count, Fixed(2));
        assert_eq!(rule("reboot_big_brother").play, &[Effect::Tag(4)]);
        assert_eq!(rule("reboot_napd_contract").steal_fee, 3);
        assert_eq!(rule("reboot_day_job").extra_play_clicks, 3);
    }

    #[test]
    fn market_research_bonus_depends_on_the_print_and_follows_the_counter() {
        use trace7_catalog::Side;

        let scoring = |print| definition(id(print).unwrap()).unwrap().scoring.unwrap();
        let base = scoring("market_research");
        let reboot = scoring("reboot_market_research");
        for side in [Side::Corp, Side::Runner] {
            let bonus = i16::from(side == Side::Corp);
            assert_eq!(base.value(side, 1, 2), 2 + bonus);
            assert_eq!(reboot.value(side, 0, 2), 2);
            assert_eq!(reboot.value(side, 1, 2), 2 + 2 * bonus);
            assert_eq!(reboot.value(side, 2, 2), 2 + 2 * bonus);
        }
    }

    #[test]
    fn inherited_rules_keep_printed_stats_and_physical_identity() {
        for &(print, base) in inherited::SHARED {
            let print = id(print).unwrap();
            let base = id(base).unwrap();
            assert_ne!(print, base);
            assert_eq!(print.card().side, base.card().side);
            assert_eq!(print.card().kind, base.card().kind);
            assert_eq!(
                definition(print).is_some(),
                definition(base).is_some(),
                "{print}"
            );
        }
        let base = id("rototurret").unwrap();
        let print = id("reboot_rototurret").unwrap();
        assert_eq!(base.card().strength, Some(0));
        assert_eq!(print.card().strength, Some(1));
        assert_eq!(definition(print).unwrap().ice.unwrap().subs.len(), 2);
        assert_eq!(serde_json::to_value(print).unwrap(), "reboot_rototurret");
        let program = id("reboot_battering_ram").unwrap();
        assert_eq!(program.card().cost, Some(3));
        assert_eq!(
            definition(program).unwrap().breaker.unwrap().break_count,
            Fixed(2)
        );
    }

    #[test]
    fn each_reboot_print_has_exactly_one_rule_source() {
        use std::collections::BTreeSet;
        let catalog: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../data/rebootCards.json")).unwrap();
        let pools: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/rebootPools.json")).unwrap();
        let mut remaining = catalog
            .iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect::<BTreeSet<_>>();
        for &(kind, definitions) in TYPES {
            for &(name, _) in definitions {
                assert!(
                    remaining.remove(name),
                    "Duplicate or unknown rule for {name}"
                );
                let print = id(name).unwrap();
                assert_eq!(print.card().kind, kind, "{name}");
                assert_eq!(rule_print(print), print);
            }
        }
        for &(print, base) in inherited::SHARED {
            assert!(
                remaining.remove(print),
                "Duplicate or unknown alias {print}"
            );
            assert_eq!(pools["base"][print], base, "{print}");
            assert!(pools["base"].get(base).is_none(), "Chained alias {print}");
            assert!(
                ptr::eq(
                    definition(id(print).unwrap()).unwrap(),
                    definition(id(base).unwrap()).unwrap()
                ),
                "{print}"
            );
        }
        assert!(remaining.is_empty(), "Missing Reboot rules: {remaining:?}");
    }
}

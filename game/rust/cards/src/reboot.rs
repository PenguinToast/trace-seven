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
use trace7_catalog::{Kind, id};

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
        ai: const {
            &[Hint::Refill {
                credits: CREDITS,
                draw: DRAW,
                lose_click: false,
            }]
        },
        play: const { &[Effect::Gain(CREDITS), Effect::Draw(DRAW)] },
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
    use crate::definition;
    use std::ptr;
    use trace7_catalog::count;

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
        // The TS patch for Aurora changes its breaker payments.
        table[id("aurora").unwrap().index()] = definition(id("aurora").unwrap());
        inherit(&mut table);
        assert!(ptr::eq(table[reboot.index()].unwrap(), replacement));
        assert!(table[id("reboot_aurora").unwrap().index()].is_none());
    }

    #[test]
    fn print_specific_rules_replace_the_original_instructions() {
        let rule = |name| definition(id(name).unwrap()).unwrap();
        assert_eq!(rule("aurora").breaker.unwrap().break_count, 1);
        assert_eq!(rule("reboot_aurora").breaker.unwrap().break_count, 2);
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
        assert_eq!(definition(program).unwrap().breaker.unwrap().break_count, 2);
    }

    #[test]
    fn callbacks_that_branch_on_the_print_require_a_distinct_rule() {
        let mut table = vec![None; count()];
        for &(_, base) in inherited::CONDITIONAL {
            table[id(base).unwrap().index()] = Some(&Definition::EMPTY);
        }
        inherit(&mut table);
        for &(print, _) in inherited::CONDITIONAL {
            assert!(table[id(print).unwrap().index()].is_none(), "{print}");
        }
    }
}

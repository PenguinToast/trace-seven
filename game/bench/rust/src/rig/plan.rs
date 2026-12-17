//! Installation choices must leave an affordable route to paying after
//! memory is freed. Match the retained-program calculation in installPlan.ts.
use super::{CardId, Game, Kind, card, credits, hosts, install_price, price};

pub(super) fn affordable(
    g: &Game,
    id: CardId,
    available: i16,
    host: Option<usize>,
    picked: &[usize],
    next: Option<usize>,
) -> bool {
    if hosts::required(id) && g.servers.ice_count() == 0 || price(g, id) > available {
        return false;
    }
    let c = card(id);
    if c.kind != Kind::Program {
        return true;
    }
    let incoming = c.memory.unwrap_or(0);
    let reserved = host
        .and_then(|i| card(g.rig.pieces[i].id).memory)
        .unwrap_or(0);
    let Some(free) = g.rig.max_memory().checked_sub(incoming + reserved) else {
        return false;
    };
    if next.is_none() && picked.is_empty() && g.rig.memory() <= free {
        return true;
    }
    // No program removal can change the price or take away funding.
    if c.id != "principia"
        && !g
            .rig
            .pieces
            .iter()
            .any(|p| p.credit > 0 && card(p.id).kind == Kind::Program)
    {
        return true;
    }
    // Remove program funding from the initial budget, then maximize the
    // credits and price reductions retained within each remaining MU budget.
    let mut needed = install_price(g, id, false) - available;
    let removed = |i| next == Some(i) || picked.contains(&i);
    let free = usize::from(free);
    let mut best = vec![0i16; free + 1];
    for (slot, piece) in g.rig.pieces.iter().enumerate() {
        let program = card(piece.id);
        if program.kind != Kind::Program {
            continue;
        }
        let bank = if piece.credit > 0 && credits::eligible(g, credits::Purpose::Install(id), slot)
        {
            piece.credit
        } else {
            0
        };
        needed += bank;
        let value = bank
            + i16::from(c.id == "principia" && program.subtypes.iter().any(|s| s == "icebreaker"));
        if value == 0 || removed(slot) || g.rig.nested.parent(slot).is_some_and(removed) {
            continue;
        }
        let mu = usize::from(program.memory.unwrap_or(0));
        for n in (mu..=free).rev() {
            best[n] = best[n].max(best[n - mu] + value);
        }
    }
    best[free] >= needed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Side, id};
    use crate::game::{Action, Phase};
    use crate::rig::{can_install, place};

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        actions
    }

    fn run(g: &mut Game) {
        crate::run::initiate(
            g,
            Action {
                kind: "run",
                server: Some("rd"),
                ..Default::default()
            },
        )
        .unwrap();
    }

    #[test]
    fn poemu_covers_the_price_increase_after_trashing_a_breaker() {
        let mut g = crate::menu::test_game(Side::Runner, &["principia"], 4, 2);
        place(&mut g, id("paladin_poemu").unwrap(), 2, None).unwrap();
        place(&mut g, id("unity").unwrap(), 0, None).unwrap();
        let play = menu(&g).into_iter().find(|a| a.kind == "play").unwrap();
        assert_eq!(play.credit_cost, Some(3));
        g.apply(play).unwrap();
        assert_eq!(g.phase, Phase::Program);
        let trash = menu(&g).into_iter().find(|a| a.rig == Some(1)).unwrap();
        g.apply(trash).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!((g.credits[1], g.rig.pieces[0].credit), (0, 0));
        assert_eq!(g.discard[1], [id("unity").unwrap()]);
    }

    #[test]
    fn arissana_can_use_cezve_but_cannot_trash_it_before_payment() {
        let mut g = crate::menu::test_game(Side::Runner, &["fermenter"], 4, 0);
        let identity = id("arissana_rocha_nahu_street_artist").unwrap();
        g.identities[1] = identity;
        place(&mut g, id("cezve").unwrap(), 2, None).unwrap();
        place(&mut g, id("unity").unwrap(), 0, None).unwrap();
        run(&mut g);
        let offer = menu(&g)
            .into_iter()
            .find(|a| a.id == Some(identity))
            .unwrap();
        g.apply(offer).unwrap();
        let select = menu(&g).into_iter().find(|a| a.kind == "select").unwrap();
        g.apply(select).unwrap();
        let choices = menu(&g);
        assert_eq!(
            choices.iter().map(|a| a.rig).collect::<Vec<_>>(),
            [Some(1), None]
        );
        g.apply(choices[0]).unwrap();
        assert_eq!(g.rig.pieces[0].credit, 1);
        assert_eq!(g.phase, Phase::Initiation);
    }

    #[test]
    fn mu_must_fit_both_the_retained_credit_source_and_discounts() {
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 0);
        place(&mut g, id("cezve").unwrap(), 2, None).unwrap();
        place(&mut g, id("unity").unwrap(), 0, None).unwrap();
        place(&mut g, id("mayfly").unwrap(), 0, None).unwrap();
        let incoming = id("principia").unwrap();
        run(&mut g);
        // 4 MU are occupied. No way to retain all 4 credits of value in 3 MU.
        assert!(!can_install(&g, incoming));
        g.credits[1] = 1;
        assert!(can_install(&g, incoming));
        assert!(affordable(&g, incoming, 3, None, &[], Some(1)));
        assert!(!affordable(&g, incoming, 3, None, &[1], Some(2)));
    }

    #[test]
    fn removing_muse_also_forfeits_its_childs_credits() {
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 0);
        place(&mut g, id("muse").unwrap(), 0, None).unwrap();
        g.rig.nested.attaching = Some(0);
        place(&mut g, id("cezve").unwrap(), 2, None).unwrap();
        run(&mut g);
        let incoming = id("fermenter").unwrap();
        assert!(can_install(&g, incoming));
        assert!(!affordable(&g, incoming, 2, None, &[], Some(0)));
    }
}

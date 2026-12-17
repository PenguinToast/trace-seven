//! Manual order for one Corp instruction trashing a batch from HQ.
//! All physical cards have reached Archives before the first choice.
use crate::game::{Action, Game};

fn resolve(g: &mut Game, slot: Option<usize>) -> Result<(), &'static str> {
    // The asset matched its own trash but only pays when the Runner did it.
    if slot.is_none() {
        g.servers.clone_power = g
            .servers
            .clone_power
            .checked_add(1)
            .ok_or("Too much clone power")?;
    }
    Ok(())
}

pub(crate) fn collect(g: &mut Game, start: usize) -> Result<(), &'static str> {
    if ordering(g) {
        return Err("Nested hand trash while ordering reactions");
    }
    let clones = super::corp(g) == "au_co_the_gold_standard_in_clones";
    for slot in start..g.discard[0].len() {
        // Match each target's intrinsic text first. A once-per-trash
        // identity matches the first card only, even across duplicates.
        if super::ob::runner_trash(g.discard[0][slot]) {
            g.identity.hq_order.push(Some(slot));
        }
        if clones && slot == start {
            g.identity.hq_order.push(None);
        }
    }
    finish_single(g)
}

fn finish_single(g: &mut Game) -> Result<(), &'static str> {
    if g.identity.hq_order.len() == 1 {
        let last = g.identity.hq_order.pop().unwrap();
        resolve(g, last)?;
    }
    Ok(())
}

pub(crate) fn ordering(g: &Game) -> bool {
    !g.identity.hq_order.is_empty()
}

pub(crate) fn choices(g: &Game) -> impl Iterator<Item = Action> + '_ {
    g.identity.hq_order.iter().map(|&archives| Action {
        kind: "choice",
        purpose: Some("order"),
        trigger: Some("trash"),
        archives,
        id: Some(archives.map_or(g.identities[0], |i| g.discard[0][i])),
        ..Default::default()
    })
}

pub(crate) fn choose(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let i = choices(g)
        .position(|x| x == a)
        .ok_or("Invalid hand trash order")?;
    let slot = g.identity.hq_order.remove(i);
    resolve(g, slot)?;
    finish_single(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Side, id};

    #[test]
    fn one_clone_per_batch_and_each_archives_copy_once() {
        let mut g = crate::menu::test_game(Side::Corp, &[], 3, 10);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let asset = id("vaporframe_fabricator").unwrap();
        g.archive(asset, false);
        g.archive(asset, false);
        g.archive(asset, false);
        collect(&mut g, 1).unwrap();
        let menu = choices(&g).collect::<Vec<_>>();
        assert_eq!(
            menu.iter().map(|a| a.archives).collect::<Vec<_>>(),
            [Some(1), None, Some(2)]
        );
        for (i, &first) in menu.iter().enumerate() {
            let mut b = g.clone();
            choose(&mut b, first).unwrap();
            assert_eq!(b.servers.clone_power, u8::from(i == 1));
            assert_eq!(choices(&b).count(), 2);
            assert!(choose(&mut b, first).is_err());
            choose(&mut b, menu[(i + 1) % 3]).unwrap();
            assert_eq!(b.servers.clone_power, 1);
            assert!(!ordering(&b));
        }
        g.identity.hq_order.clear();
        g.archive(id("hedge_fund").unwrap(), false);
        g.archive(asset, false);
        collect(&mut g, 3).unwrap();
        assert_eq!(
            choices(&g).map(|a| a.archives).collect::<Vec<_>>(),
            [None, Some(4)]
        );
    }
}

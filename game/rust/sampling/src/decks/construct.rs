use super::*;
use std::collections::HashMap;

fn templates(side: Side, format: &str) -> Vec<List> {
    LIBRARY
        .presets
        .iter()
        .filter(|t| !fixed_list(&t.format) && id(&t.identity).is_ok_and(|p| p.card().side == side))
        .map(|t| List::from_template(t, format))
        .filter(List::eligible)
        .collect()
}

fn prints_for(side: Side, format: &str) -> impl Iterator<Item = PrintId> + '_ {
    prints().filter(move |p| p.card().side == side && p.card().formats.iter().any(|s| s == format))
}

/// Rank by prevalence in presets, breaking ties by the first occurrence in
/// the library. Only agendas contribute to the points target.
fn singleton<'a>(
    identity: PrintId,
    templates: impl IntoIterator<Item = &'a List>,
    format: &str,
) -> List {
    let rules = trace7_formats::Singleton::for_identity(identity.name()).expect("singleton");
    let mut frequency = vec![0usize; trace7_catalog::count()];
    let mut candidates = Vec::new();
    for template in templates {
        for (p, _) in template.entries() {
            let seen = &mut frequency[p.index()];
            if *seen == 0 && rules.accepts_faction(p.name()) {
                candidates.push(p);
            }
            *seen += 1;
        }
    }
    candidates.sort_by_key(|p| std::cmp::Reverse(frequency[p.index()]));
    let mut list = List {
        name: identity.card().title.clone(),
        identity,
        format: format.into(),
        cards: Vec::new(),
    };
    let mut factions = HashMap::new();
    let mut points = 0i32;
    let required = rules.required_points() as i32;
    for &p in &candidates {
        if points >= required {
            break;
        }
        let c = p.card();
        let worth = i32::from(c.points.unwrap_or_default());
        if c.kind != Kind::Agenda || points + worth > required + 1 {
            continue;
        }
        if c.influence.is_none()
            && c.faction != identity.card().faction
            && let Some(limit) = rules.agendas_per_faction()
        {
            let count = factions.entry(&c.faction).or_insert(0);
            if *count >= limit {
                continue;
            }
            *count += 1;
        }
        list.cards.push((p, 1));
        points += worth;
    }
    let remaining = usize::from(identity.card().min_size).saturating_sub(list.cards.len());
    list.cards.extend(
        candidates
            .into_iter()
            .filter(|p| p.card().kind != Kind::Agenda)
            .take(remaining)
            .map(|p| (p, 1)),
    );
    list
}

fn variant(p: PrintId, base: &List, used: Option<&HashSet<Signature>>) -> Option<List> {
    let c = p.card();
    let fresh = |candidate: &List| {
        candidate.eligible() && used.is_none_or(|set| !set.contains(&candidate.signature()))
    };
    if c.kind == Kind::Identity {
        if c.faction != base.identity.card().faction {
            return None;
        }
        let list = List {
            identity: p,
            name: c.title.clone(),
            ..base.clone()
        };
        return fresh(&list).then_some(list);
    }
    for (i, (out, n)) in base.entries().enumerate() {
        let before = out.card();
        if c.kind != before.kind
            || c.points != before.points
            || c.has_subtype("icebreaker") != before.has_subtype("icebreaker")
        {
            continue;
        }
        let mut list = List {
            name: c.title.clone(),
            ..base.clone()
        };
        list.cards.remove(i);
        list.cards.push((p, n));
        if fresh(&list) {
            return Some(list);
        }
    }
    None
}

/// Rotate a successful substitution's base to the back. Otherwise rare
/// cards with the same type would always land in the same preset.
pub(super) fn training(side: Side, format: &str) -> Vec<List> {
    let mut bases = templates(side, format);
    let mut lists = bases.clone();
    for p in prints_for(side, format) {
        if bases.iter().any(|d| d.contains(p)) {
            continue;
        }
        let list = if trace7_formats::Singleton::for_identity(p.name()).is_some() {
            singleton(p, &bases, format)
        } else {
            let (i, list) = bases
                .iter()
                .enumerate()
                .find_map(|(i, base)| Some((i, variant(p, base, None)?)))
                .unwrap_or_else(|| panic!("No legal {format} preset for {}", p.name()));
            bases[i..].rotate_left(1);
            list
        };
        assert!(list.eligible(), "Illegal training list for {}", p.name());
        lists.push(list);
    }
    lists
}

/// Prefer new variants of each scarce card. Substitutions from the first
/// pass are additional donors if the curated presets alone cannot supply it.
pub(super) fn varied(side: Side) -> [Vec<List>; VARIED_PASSES] {
    let bases = templates(side, "open");
    let extras = &OPEN[side as usize][bases.len()..];
    let mut passes = std::array::from_fn(|_| bases.clone());
    let mut used: HashSet<_> = bases.iter().map(List::signature).collect();
    let mut offset = 0;
    for p in prints_for(side, "open") {
        let present = bases.iter().filter(|d| d.contains(p)).count();
        if present >= VARIED_PASSES {
            continue;
        }
        let mut options = Vec::new();
        if trace7_formats::Singleton::for_identity(p.name()).is_some() {
            for i in 0..VARIED_PASSES {
                let list = singleton(
                    p,
                    bases
                        .iter()
                        .enumerate()
                        .filter_map(|(j, d)| (j % VARIED_PASSES != i).then_some(d)),
                    "open",
                );
                assert!(
                    list.eligible() && used.insert(list.signature()),
                    "Missing singleton variant for {}",
                    p.name()
                );
                options.push(list);
            }
        } else {
            for base in bases[offset..].iter().chain(&bases[..offset]).chain(extras) {
                if !base.contains(p)
                    && let Some(list) = variant(p, base, Some(&used))
                {
                    used.insert(list.signature());
                    options.push(list);
                    if options.len() == VARIED_PASSES {
                        break;
                    }
                }
            }
            offset = (offset + 1) % bases.len();
        }
        assert!(
            present > 0 || !options.is_empty(),
            "No training variant for {}",
            p.name()
        );
        for (pass, candidate) in passes.iter_mut().zip(options.iter().cycle()) {
            pass.push(candidate.clone());
        }
    }
    for (i, pass) in passes.iter_mut().enumerate() {
        pass.sort_by_cached_key(|l| {
            let mut hash = Sha256::new().chain_update(i.to_string());
            l.hash_registration(&mut hash);
            hash.finalize()
        });
    }
    passes
}

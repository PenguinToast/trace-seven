//! Mix whole in-faction packages first, then exchange an agenda or breaker.
//! The B list also exchanges one ice or run event.
use super::*;
mod recipes;

struct Recipe {
    identity: &'static str,
    base: &'static str,
    donor: &'static str,
    take: &'static [Kind],
    swap: (&'static str, &'static str),
    alternate: (&'static str, &'static str),
}

fn exchange(cards: &mut Vec<(PrintId, u8)>, (out, into): (&str, &str)) {
    let index = cards
        .iter()
        .position(|(p, _)| p.name() == out)
        .expect("missing family exchange");
    assert!(!cards.iter().any(|(p, _)| p.name() == into));
    let (_, n) = cards.remove(index);
    cards.push((id(into).expect("published replacement"), n));
}

impl Recipe {
    fn build(&self, name: String, alternate: bool) -> List {
        let mut cards = Vec::new();
        for key in [self.base, self.donor] {
            for (print, n) in &preset(key).cards {
                let p = id(print).expect("family card");
                if self.take.contains(&p.card().kind) == (key == self.donor) {
                    cards.push((p, *n));
                }
            }
        }
        exchange(&mut cards, self.swap);
        if alternate {
            exchange(&mut cards, self.alternate);
        }
        let list = List {
            name,
            identity: id(self.identity).expect("family identity"),
            format: "standard".into(),
            cards,
        };
        assert!(list.legal(), "Illegal evaluation list {}", list.name);
        list
    }
}

pub(super) fn lists(pool: Pool) -> Sides {
    let (split, recipes) = match pool {
        Pool::Dev => ("dev", recipes::DEV),
        Pool::Confirm => ("confirm", recipes::CONFIRM),
        _ => unreachable!(),
    };
    [Side::Corp, Side::Runner].map(|side| {
        let groups: Vec<_> = recipes
            .iter()
            .filter(|r| id(r.identity).unwrap().card().side == side)
            .collect();
        let mut lists = Vec::new();
        for version in ['a', 'b'] {
            // Shift the second Runner pass by half a field so six rounds
            // already cross all family pairs before any repeat.
            let offset = if version == 'b' && side == Side::Runner {
                groups.len() / 2
            } else {
                0
            };
            for i in 0..groups.len() {
                let index = (i + offset) % groups.len();
                lists.push(groups[index].build(
                    format!("{split}-{}-{}-{version}", side.name(), index + 1),
                    version == 'b',
                ));
            }
        }
        lists
    })
}

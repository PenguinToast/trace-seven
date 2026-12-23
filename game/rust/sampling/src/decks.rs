//! Reproducible schedules over real, validated registrations. Keep the
//! Swiss field and the two package splits out of the construction pool.
mod construct;
mod data;
mod families;
#[cfg(test)]
mod tests;

use data::{Library, Template};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, collections::HashSet, sync::LazyLock};
use trace7_catalog::{Kind, PrintId, Side, id, prints};
use trace7_formats::{Deck as Submission, Registration, fixed_list};
use trace7_rules::Deck;

pub const VARIED_PASSES: usize = 3;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum Pool {
    All,
    Standard,
    Open,
    Swiss,
    Starter,
    Varied,
    Dev,
    Confirm,
}

/// Preserve insertion order for choosing replacements and sort only when
/// dealing. Applying a registration's counts must not depend on hash order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct List {
    pub name: String,
    pub identity: PrintId,
    pub format: String,
    cards: Vec<(PrintId, u8)>,
}

pub type Pair = [&'static List; 2];
type Sides = [Vec<List>; 2];
type Signature = (PrintId, Vec<(PrintId, u8)>);

static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
    postcard::from_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/lists.bin")))
        .expect("compiled presets")
});

/// Only the public faction and advanced lists are opponent priors.
/// A matching identity never implies a custom or held-out registration.
pub(crate) fn sparring(identity: PrintId) -> Vec<trace7_ai::List> {
    let mut presets: Vec<_> = LIBRARY
        .presets
        .iter()
        .filter(|t| {
            (t.key.starts_with("adv-") || t.key.starts_with("spar-"))
                && t.identity == identity.name()
        })
        .collect();
    presets.sort_by_key(|t| (t.key.starts_with("adv-"), t.key.as_str()));
    presets
        .into_iter()
        .map(|t| {
            t.cards
                .iter()
                .map(|(name, n)| (id(name).expect("known sparring print"), u16::from(*n)))
                .collect()
        })
        .collect()
}

#[cfg(test)]
pub(crate) fn preset_deck(key: &str) -> Deck {
    let list = preset(key);
    List::from_template(
        list,
        if list.format.is_empty() {
            "open"
        } else {
            &list.format
        },
    )
    .deck()
}

fn preset(key: &str) -> &'static Template {
    LIBRARY
        .presets
        .iter()
        .find(|l| l.key == key)
        .unwrap_or_else(|| panic!("Missing preset {key}"))
}

impl List {
    fn from_template(t: &Template, format: &str) -> Self {
        Self {
            name: t.name.clone(),
            identity: id(&t.identity).expect("preset identity"),
            format: format.into(),
            cards: t
                .cards
                .iter()
                .map(|(name, n)| (id(name).expect("preset print"), *n))
                .collect(),
        }
    }

    pub fn side(&self) -> Side {
        self.identity.card().side
    }

    pub fn entries(&self) -> impl ExactSizeIterator<Item = (PrintId, u8)> + '_ {
        self.cards.iter().copied()
    }

    pub fn contains(&self, p: PrintId) -> bool {
        self.identity == p || self.cards.iter().any(|&(q, _)| q == p)
    }

    fn signature(&self) -> Signature {
        let mut cards = self.cards.clone();
        cards.sort_unstable_by_key(|(p, _)| p.name());
        (self.identity, cards)
    }

    /// Preserve the original schedule hash framing. Print names are stable
    /// ASCII identifiers, never display titles.
    fn hash_registration(&self, hash: &mut Sha256) {
        hash.update(b"[\"");
        hash.update(self.identity.name());
        hash.update(b"\",[");
        for (i, (p, n)) in self.signature().1.into_iter().enumerate() {
            if i > 0 {
                hash.update(b",")
            }
            hash.update(b"[\"");
            hash.update(p.name());
            hash.update(b"\",");
            hash.update(n.to_string());
            hash.update(b"]");
        }
        hash.update(b"]]");
    }

    pub fn deck(&self) -> Deck {
        let copies = self
            .signature()
            .1
            .into_iter()
            .flat_map(|(p, n)| std::iter::repeat_n(p, n.into()))
            .collect();
        Deck {
            identity: self.identity,
            format: self.format.clone(),
            copies,
        }
    }

    pub(crate) fn legal(&self) -> bool {
        Registration::check(Submission {
            name: Cow::Borrowed(&self.name),
            side: self.side().name().into(),
            format: Cow::Borrowed(&self.format),
            identity: self.identity.name().into(),
            cards: self.entries().map(|(p, n)| (p.name().into(), n)).collect(),
            plan: Cow::Borrowed(""),
        })
        .is_ok()
    }

    fn eligible(&self) -> bool {
        self.legal() && !HELD_OUT.contains(&self.signature())
    }
}

static SWISS: LazyLock<Sides> = LazyLock::new(|| {
    let format = if LIBRARY
        .swiss
        .iter()
        .all(|l| List::from_template(l, "standard").legal())
    {
        "standard"
    } else {
        "open"
    };
    let mut lists = Sides::default();
    for t in &LIBRARY.swiss {
        let list = List::from_template(t, format);
        assert!(list.legal(), "Illegal Swiss registration {}", list.name);
        lists[list.side() as usize].push(list);
    }
    lists
});
static HELD_OUT: LazyLock<HashSet<Signature>> =
    LazyLock::new(|| SWISS.iter().flatten().map(List::signature).collect());

static LESSONS: LazyLock<[[List; 2]; 2]> = LazyLock::new(|| {
    ["starter", "boosted"].map(|format| {
        ["corp", "runner"].map(|seat| {
            let list = List::from_template(preset(&format!("{format}-{seat}")), format);
            assert!(list.legal(), "Illegal teaching list {}", list.name);
            list
        })
    })
});
static STANDARD: LazyLock<Sides> =
    LazyLock::new(|| [Side::Corp, Side::Runner].map(|s| construct::training(s, "standard")));
static OPEN: LazyLock<Sides> =
    LazyLock::new(|| [Side::Corp, Side::Runner].map(|s| construct::training(s, "open")));
static VARIED: LazyLock<[Sides; VARIED_PASSES]> = LazyLock::new(|| {
    let mut all: [Sides; VARIED_PASSES] = Default::default();
    for side in [Side::Corp, Side::Runner] {
        for (pair, lists) in all.iter_mut().zip(construct::varied(side)) {
            pair[side as usize] = lists;
        }
    }
    all
});
static DEV: LazyLock<Sides> = LazyLock::new(|| families::lists(Pool::Dev));
static CONFIRM: LazyLock<Sides> = LazyLock::new(|| families::lists(Pool::Confirm));

/// Rotate the shorter registration list for a complete cross product. A
/// varied round changes the substitutions before rotating opponents.
pub fn matchups(pool: Pool, round: usize) -> Vec<Pair> {
    let lessons = || LESSONS.iter().map(|[corp, runner]| [corp, runner]);
    let [corps, runners]: &'static Sides = match pool {
        Pool::Starter => return lessons().collect(),
        Pool::All | Pool::Open => &OPEN,
        Pool::Standard => &STANDARD,
        Pool::Swiss => &SWISS,
        Pool::Varied => &VARIED[round % VARIED_PASSES],
        Pool::Dev => &DEV,
        Pool::Confirm => &CONFIRM,
    };
    let n = corps.len();
    let m = runners.len();
    let rotation = if pool == Pool::Varied {
        round / VARIED_PASSES
    } else {
        round
    } % n.min(m);
    let mut out: Vec<Pair> = (0..n.max(m))
        .map(|i| {
            if n >= m {
                [&corps[i], &runners[(i + rotation) % m]]
            } else {
                [&corps[(i + rotation) % n], &runners[i]]
            }
        })
        .collect();
    if matches!(pool, Pool::All | Pool::Varied) {
        out.extend(lessons());
    }
    out
}

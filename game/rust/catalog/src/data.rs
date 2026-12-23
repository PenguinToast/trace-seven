use super::{PrintId, model::Catalog};
use std::{collections::HashMap, num::NonZeroU16, sync::LazyLock};

pub(super) static CATALOG: LazyLock<Catalog<'static>> = LazyLock::new(|| {
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/catalog.bin"));
    let (catalog, rest) = postcard::take_from_bytes(bytes).expect("compiled print catalog");
    assert!(rest.is_empty(), "trailing catalog data");
    catalog
});

// The lookup table borrows its keys from stable catalog storage.
pub(super) fn lookup(name: &str) -> Option<PrintId> {
    static IDS: LazyLock<HashMap<&'static str, PrintId>> = LazyLock::new(|| {
        CATALOG
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| {
                (
                    c.id.as_str(),
                    PrintId(NonZeroU16::new((i + 1) as u16).unwrap()),
                )
            })
            .collect()
    });
    IDS.get(name).copied()
}

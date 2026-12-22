use crate::shared::prelude::*;

const HANH_DRAW: u8 = 2;

pub(crate) const CARDS: crate::Definitions = &[(
    "nurse_hanh",
    &Definition {
        ai: &[Hint::ExtraDraw],
        reactions: &[Reaction::new(Event::ArchivesFlipped, |g| {
            OrderHint::draw(g, Side::Runner, HANH_DRAW)
        })
        .only_if(|g| g.archives_flipped() >= 2)],
        triggers: &[on(Event::ArchivesFlipped, Effect::Draw(HANH_DRAW))],
        ..Definition::EMPTY
    },
)];

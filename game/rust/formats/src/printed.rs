//! Construction rules apply to a registration, before there is a game or
//! any physical copy. Rebalanced identities inherit the original's text
//! unless their own printing specifies a replacement.
#[derive(Default, Clone, Copy)]
pub(super) struct Identity {
    pub singleton: bool,
    pub faction_agendas: Option<u8>,
    pub excluded_faction: Option<&'static str>,
    pub free_first_program: bool,
    pub two_point_limit: Option<u8>,
}

const STANDARD: Identity = Identity {
    singleton: false,
    faction_agendas: None,
    excluded_faction: None,
    free_first_program: false,
    two_point_limit: None,
};

const IDENTITIES: &[(&str, Identity)] = &[
    (
        "ampere_cybernetics_for_anyone",
        Identity {
            singleton: true,
            faction_agendas: Some(2),
            ..STANDARD
        },
    ),
    (
        "nova_initiumia_catalyst_impetus",
        Identity {
            singleton: true,
            ..STANDARD
        },
    ),
    (
        "reboot_gandiva_therapeutics_tailored_security",
        Identity {
            two_point_limit: Some(2),
            ..STANDARD
        },
    ),
    (
        "custom_biotics_engineered_for_success",
        Identity {
            excluded_faction: Some("jinteki"),
            ..STANDARD
        },
    ),
    (
        "the_professor_keeper_of_knowledge",
        Identity {
            free_first_program: true,
            ..STANDARD
        },
    ),
];

pub(super) fn identity(print: &str, original: &str) -> Identity {
    let find = |id| {
        IDENTITIES
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, rule)| *rule)
    };
    find(print).or_else(|| find(original)).unwrap_or(STANDARD)
}

#[derive(Clone, Copy)]
pub(super) enum Discount {
    NonAllianceInFaction(u32),
    AtLeast(&'static str, u32),
    AtMost(&'static str, u32),
    Copies(&'static str, u8),
    Size(u32),
}

const ALLIANCE: &[(&str, Discount)] = &[
    ("mumba_temple", Discount::AtMost("ice", 15)),
    ("museum_of_history", Discount::Size(50)),
    ("pad_factory", Discount::Copies("pad_campaign", 3)),
    ("mumbad_virtual_tour", Discount::AtLeast("asset", 7)),
];

pub(super) fn alliance(id: &str) -> Discount {
    ALLIANCE
        .iter()
        .find(|(key, _)| *key == id)
        .map_or(Discount::NonAllianceInFaction(6), |(_, rule)| *rule)
}

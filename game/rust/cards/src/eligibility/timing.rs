use trace7_catalog::Side;

/// Smart timing must never depend on private targets in HQ. This is a
/// separate input from paid eligibility so even an unpayable ability can
/// keep a bluff open without exposing whether a replacement exists.
pub struct Window<'a> {
    pub name: &'a str,
    pub active: Side,
    pub server: Option<&'a str>,
    pub at_server: bool,
    pub occupied: bool,
    pub hq: usize,
    pub rd: usize,
    pub archives: usize,
    pub agenda: i16,
    pub tags: u8,
    pub passed_tag: bool,
    pub approach_cards: usize,
    pub rez_draw: usize,
}

type Stop = fn(&Window<'_>) -> bool;

#[derive(Clone, Copy)]
pub enum Pass {
    UntilNextTag,
}

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub smart_stop: Option<Stop>,
    pub smart_rez: Option<Stop>,
    pub smart_bluff: Option<Stop>,
    /// Passing a usable response can suppress repeated stops until the
    /// Runner takes a new tag. It never prevents a manual activation.
    pub on_pass: Option<fn(&Window<'_>) -> Option<Pass>>,
}

impl Timing {
    pub const DEFAULT: Self = Self {
        smart_stop: None,
        smart_rez: None,
        smart_bluff: None,
        on_pass: None,
    };
}

use trace7_catalog::Side;

/// Evaluate the public board only if a paid option needs this information.
pub trait RunnerTiming {
    fn can_trash_first_corp_card(&self) -> bool;
    fn demands_clicks(&self, window: &str) -> bool;
    fn stack_read(&self, window: &str) -> bool;
    fn turn_start_threat(&self) -> bool;
    fn charge_at_start(&self) -> bool;
    fn encounter_effect(&self) -> bool;
    fn heap_install_window(&self, window: &str) -> bool;
}

/// Smart timing must never depend on private targets in HQ. This is a
/// separate input from paid eligibility so even an unpayable ability can
/// keep a bluff open without exposing whether a replacement exists.
pub struct Window<'a> {
    pub name: &'a str,
    pub active: Side,
    pub mode: Option<&'static str>,
    pub runner: &'a dyn RunnerTiming,
    pub stack: usize,
    pub first_success: bool,
    pub first_central: bool,
    pub may_steal: bool,
    pub first_agenda: bool,
    pub advancement: i16,
    pub corp_credits: i16,
    pub runner_clicks: u8,
    pub unprotected_root: bool,
    pub early_advance: bool,
    pub root_occupied: bool,
    pub can_advance_ice: bool,
    pub approached: Option<trace7_catalog::PrintId>,
    pub server: Option<&'a str>,
    pub at_server: bool,
    pub occupied: bool,
    pub has_ice_ahead: bool,
    pub hq: usize,
    pub rd: usize,
    pub archives: usize,
    pub agenda: i16,
    pub tags: u8,
    pub passed_tag: bool,
    pub broken_subroutine: bool,
    pub advanced_ice_ahead: bool,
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
    /// A hidden root may change the next approach. Preserve the same
    /// paid window for every hidden card in an eligible public pool.
    pub before_approach: bool,
    pub uses_advancement_at_start: bool,
    /// A concealed global defense can matter before an agenda is stolen.
    pub before_steal: bool,
    /// Minimum threat at which approaching this card may demand a Runner click.
    pub click_threat: Option<i16>,
    pub smart_stop: Option<Stop>,
    pub smart_rez: Option<Stop>,
    pub smart_bluff: Option<Stop>,
    pub reads_stack: Option<Stop>,
    pub threatens_start: Option<Stop>,
    /// A purge before the next trigger changes its outcome.
    pub purge_at_start: Option<fn(viruses: i16, host_rezzed: bool) -> bool>,
    /// A charge at this exact counter count changes a start-of-turn effect.
    pub charge_at_start: Option<i16>,
    /// Passing a usable response can suppress repeated stops until the
    /// Runner takes a new tag. It never prevents a manual activation.
    pub on_pass: Option<fn(&Window<'_>) -> Option<Pass>>,
}

impl Timing {
    pub const DEFAULT: Self = Self {
        before_approach: false,
        uses_advancement_at_start: false,
        before_steal: false,
        click_threat: None,
        smart_stop: None,
        smart_rez: None,
        smart_bluff: None,
        reads_stack: None,
        threatens_start: None,
        purge_at_start: None,
        charge_at_start: None,
        on_pass: None,
    };
}

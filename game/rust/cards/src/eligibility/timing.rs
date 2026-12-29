use super::PaidWindow;
use trace7_catalog::Side;

/// Evaluate the public board only if a paid option needs this information.
pub trait RunnerTiming {
    fn installed_viruses(&self) -> i16;
    fn grip_at_limit(&self) -> bool;
    fn may_access_during_run(&self) -> bool;
    fn trojan_before_encounter(&self) -> bool;
    fn emergency_credits(
        &self,
        window: PaidWindow,
        source: trace7_catalog::PrintId,
        amount: i16,
    ) -> bool;
    fn can_trash_first_corp_card(&self) -> bool;
    fn demands_clicks(&self, window: PaidWindow) -> bool;
    fn purge_before(&self, window: PaidWindow) -> bool;
    fn stack_read(&self, window: PaidWindow) -> bool {
        self.other_stack_read(window, None)
    }
    fn other_stack_read(&self, window: PaidWindow, except: Option<u32>) -> bool;
    fn turn_start_threat(&self) -> bool;
    fn charge_at_start(&self) -> bool;
    fn can_affect_ice(&self) -> bool;
    fn unrezzed_program_search(&self, source: u32, install: i16) -> bool;
    fn approach_funding(&self, source: u32) -> bool;
    fn encounter_effect(&self) -> bool;
    fn revealed_run_threat(&self) -> bool;
    fn can_spend_outside_pool(&self) -> bool;
    fn faces_net_damage(&self) -> bool;
    fn facedown_in_archives(&self) -> bool;
    fn hidden_install_window(&self, window: PaidWindow) -> bool;
    fn heap_install_window(&self, window: PaidWindow, new_install_at_end: bool) -> bool;
    fn grip_install_window(&self, window: PaidWindow) -> bool;
}

/// Smart timing must never depend on private targets in HQ. This is a
/// separate input from paid eligibility so even an unpayable ability can
/// keep a bluff open without exposing whether a replacement exists.
pub struct Window<'a> {
    pub source: trace7_catalog::PrintId,
    pub paid: PaidWindow,
    pub active: Side,
    pub installed_this_turn: bool,
    pub face: u8,
    pub power: i16,
    pub mode: Option<&'static str>,
    pub runner: &'a dyn RunnerTiming,
    pub stack: usize,
    pub grip: usize,
    pub held: usize,
    pub uid: u32,
    pub first_success: bool,
    pub first_central: bool,
    pub may_steal: bool,
    pub first_agenda: bool,
    pub forced_encounter: bool,
    pub advancement: i16,
    pub corp_credits: i16,
    pub runner_clicks: u8,
    pub unprotected_root: bool,
    pub early_advance: bool,
    pub root_occupied: bool,
    pub used: bool,
    pub other_hidden_root: bool,
    pub other_advanceable_root: bool,
    pub can_advance_ice: bool,
    pub approached: Option<trace7_catalog::PrintId>,
    pub server: Option<&'a str>,
    pub at_server: bool,
    pub success_blocked: bool,
    pub occupied: bool,
    pub has_ice_ahead: bool,
    pub innermost_ice: bool,
    pub hq: usize,
    pub rd: usize,
    pub archives: usize,
    pub agenda: i16,
    pub tags: u16,
    pub passed_tag: bool,
    pub passed_removal: bool,
    pub passed_setup: bool,
    pub broken_subroutine: bool,
    pub live_subroutine: bool,
    pub advanced_ice_ahead: bool,
    pub approach_cards: usize,
    pub rez_draw: usize,
}

type Stop = fn(&Window<'_>) -> bool;

#[derive(Clone, Copy)]
pub enum Pass {
    UntilNextTag,
    FirstSetup,
}

/// What a paid card can contribute to removing the current ice after
/// every subroutine has resolved. A reduction alone never warrants a stop.
#[derive(Clone, Copy, Debug)]
pub enum IceRemoval {
    DerezPerPower,
    ReducePerVirus,
    ReducePerStealth { subtype: &'static str, amount: i16 },
    ReduceOnce(i16),
    Trash { price: i16, threshold: i16 },
}

/// What accepting the optional access branch adds to the outcome.
#[derive(Clone, Copy, Debug)]
pub enum AccessBenefit {
    PerAdvancement,
    Purge,
}

/// Public facts about the approached ice. A possible defense cannot
/// inspect hidden cards, including the card occupying the candidate slot.
pub struct Approach<'a> {
    pub rezzed: bool,
    pub innermost: bool,
    pub advanced: bool,
    pub has_subtype: &'a dyn Fn(&str) -> bool,
    pub strength_matters: &'a dyn Fn() -> bool,
    pub runner: &'a dyn RunnerTiming,
}

type Useful = fn(&Approach<'_>) -> bool;

/// A defense at the attacked root, in any remote, or protecting this ice's server.
#[derive(Clone, Copy, Debug)]
pub enum EncounterRez {
    Root(Useful),
    Remote(Useful),
    Ice(Useful),
}

#[derive(Clone, Copy, Debug)]
pub struct DamageThreat {
    /// Includes additional tags from active modifiers when calculating damage.
    pub effective_tags: u16,
    /// A declined tag removal can respond only to actual counters.
    pub removable_tags: u16,
    pub grip: usize,
    pub scored: i16,
    /// Can the declined response increase the size of the grip?
    pub can_draw: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub access_benefit: Option<AccessBenefit>,
    /// Public effects that may change the last useful paid window before
    /// success. These previews never execute the underlying trigger.
    pub first_mark_breach: Option<crate::Central>,
    pub access_for_power: Option<(crate::Central, u8)>,
    pub ice_removal: &'static [IceRemoval],
    pub before_rez: bool,
    pub before_encounter: bool,
    /// A hidden root may change the next approach. Preserve the same
    /// paid window for every hidden card in an eligible public pool.
    pub before_approach: bool,
    /// A concealed region could move this many advancement counters to
    /// another root card after the Runner discards.
    pub after_discard_move: Option<i16>,
    /// Ice that can also rez like a root card while its server is attacked.
    pub local_rez: bool,
    pub encounter_rez: Option<EncounterRez>,
    pub uses_advancement_at_start: bool,
    /// Whether this trigger can change a simultaneous payout on another card.
    pub changes_advancement_at_start: Option<fn(&dyn crate::reactions::Facts) -> bool>,
    /// A concealed global defense can matter before an agenda is stolen.
    pub before_steal: bool,
    /// Minimum threat at which approaching this card may demand a Runner click.
    pub click_threat: Option<i16>,
    /// Clicks that must remain when this ice is passed to keep access.
    pub pass_access_clicks: i16,
    pub smart_stop: Option<Stop>,
    pub funds_rez: bool,
    pub carry_from_start: bool,
    pub smart_rez: Option<Stop>,
    pub smart_bluff: Option<Stop>,
    pub reads_stack: Option<Stop>,
    pub threatens_start: Option<Stop>,
    /// An otherwise lethal operation can be prevented by a fixed payment.
    pub preventable_damage: Option<crate::combat::DamageOffer>,
    /// Public risk from a newly affordable operation, independent of HQ contents.
    pub damage_threat: Option<fn(DamageThreat) -> bool>,
    /// A purge before the next trigger changes its outcome.
    pub purge_at_start: Option<fn(viruses: i16, host_rezzed: bool) -> bool>,
    pub purge_at_response: Option<i16>,
    pub purge_rig_at_start: Option<i16>,
    pub purge_bluff: bool,
    /// A charge at this exact counter count changes a start-of-turn effect.
    pub charge_at_start: Option<i16>,
    /// Passing a usable response can suppress repeated stops until the
    /// Runner takes a new tag. It never prevents a manual activation.
    pub on_pass: Option<fn(&Window<'_>) -> Option<Pass>>,
}

impl Window<'_> {
    /// An installation during discard has no following click or response
    /// menu. Use the public installation turn, including after restore.
    pub(crate) fn new_runner_install_at_end(&self) -> bool {
        self.paid == PaidWindow::End && self.active == Side::Runner && self.installed_this_turn
    }

    /// Returning cards can protect Archives or shuffle a known top of R&D.
    /// Keep this stop independent of the identities of the threatened cards.
    pub(crate) fn central_pile(&self) -> bool {
        match self.server {
            Some("rd") => self.rd > 0,
            Some("archives") => self.archives > 0,
            _ => false,
        }
    }

    fn archive_recovery(&self) -> bool {
        match self.paid {
            PaidWindow::Start => self.active == Side::Corp && self.rd == 0 && self.archives > 0,
            PaidWindow::ApproachServer => self.at_server || self.central_pile(),
            _ => false,
        }
    }

    pub fn remove_tag(&self) -> bool {
        self.tags > 0
            && if self.server.is_some() {
                !self.passed_removal
            } else {
                self.paid == PaidWindow::Response
                    || (self.paid == PaidWindow::End && self.active == Side::Runner)
            }
    }
    pub fn pass_removal(&self) -> Option<Pass> {
        (self.tags > 0 && self.server.is_some()).then_some(Pass::UntilNextTag)
    }
    pub fn end_run(&self) -> bool {
        self.paid == PaidWindow::ApproachServer
            || self.paid == PaidWindow::EncounterIce && self.forced_encounter
    }
}

impl Timing {
    /// An instant recycler may need to rez and then act in the same window.
    /// Cards with a compulsory on-rez effect can further restrict that rez.
    pub(crate) const ARCHIVE_RECOVERY: Self = Self {
        smart_stop: Some(|w| w.archive_recovery()),
        smart_rez: Some(|w| w.archive_recovery()),
        ..Self::DEFAULT
    };

    pub(crate) const fn ice_removal(effects: &'static [IceRemoval]) -> Self {
        Self {
            ice_removal: effects,
            smart_stop: Some(|w| w.runner.can_affect_ice()),
            ..Self::DEFAULT
        }
    }

    pub const END_RUN: Self = Self {
        smart_stop: Some(|window| window.end_run()),
        ..Self::DEFAULT
    };

    pub const ADVANCED_AMBUSH: Self = Self {
        access_benefit: Some(AccessBenefit::PerAdvancement),
        ..Self::DEFAULT
    };

    pub const DEFAULT: Self = Self {
        access_benefit: None,
        first_mark_breach: None,
        access_for_power: None,
        ice_removal: &[],
        before_rez: false,
        before_encounter: false,
        before_approach: false,
        after_discard_move: None,
        local_rez: false,
        encounter_rez: None,
        uses_advancement_at_start: false,
        changes_advancement_at_start: None,
        before_steal: false,
        click_threat: None,
        pass_access_clicks: 0,
        smart_stop: None,
        funds_rez: false,
        carry_from_start: false,
        smart_rez: None,
        smart_bluff: None,
        reads_stack: None,
        threatens_start: None,
        preventable_damage: None,
        damage_threat: None,
        purge_at_start: None,
        purge_at_response: None,
        purge_rig_at_start: None,
        purge_bluff: false,
        charge_at_start: None,
        on_pass: None,
    };
}

//! Printed terms for shared Corp selections. Checkpoints store the source
//! and selected copies. The definitions own the text and follow-up rules.
pub mod modes;
mod threat;
use crate::{CorpEffect, Effect, ability::Text, selection::PickPurpose};
use serde::{Deserialize, Serialize};
pub use threat::{Bonus, TagPlay, ThreatOffer};
use trace7_catalog::Kind;

/// The selected server identifies a face only through this identity's printed rule.
pub fn central_face(identity: trace7_catalog::PrintId, central: crate::Central) -> Option<u8> {
    let Rule::SecretCentral { face, .. } = crate::definition(identity)?.order_rule? else {
        return None;
    };
    Some(face(central))
}

/// A split offers one representative per pair of complementary masks.
/// The first printed clause belongs to A unless the player reverses groups.
#[derive(Clone, Copy, Debug)]
pub struct Partition(&'static [Clause]);

#[derive(Clone, Copy, Debug)]
pub struct Clause {
    pub label: &'static str,
    pub effect: Effect,
    pub fallback: Option<(Kind, &'static str)>,
}

impl Clause {
    pub const fn new(label: &'static str, effect: Effect) -> Self {
        Self {
            label,
            effect,
            fallback: None,
        }
    }

    pub const fn trash(kind: Kind, label: &'static str, empty: &'static str) -> Self {
        Self {
            label,
            effect: Effect::Corp(CorpEffect::RunnerTrash(kind)),
            fallback: Some((kind, empty)),
        }
    }
}

impl Partition {
    pub const fn new(clauses: &'static [Clause]) -> Self {
        assert!(clauses.len() >= 2 && clauses.len() <= u8::BITS as usize);
        Self(clauses)
    }

    pub fn clauses(self) -> &'static [Clause] {
        self.0
    }

    fn all(self) -> u8 {
        u8::MAX >> (u8::BITS as usize - self.0.len())
    }

    pub fn splits(self) -> impl Iterator<Item = u8> {
        (1..self.all()).step_by(2)
    }

    pub fn complement(self, mask: u8) -> u8 {
        self.all() ^ mask
    }

    pub fn valid(self, mask: u8) -> bool {
        (1..self.all()).contains(&mask)
    }

    pub fn group(self, mask: u8) -> impl Iterator<Item = &'static Clause> {
        self.0
            .iter()
            .enumerate()
            .filter_map(move |(i, clause)| (mask & (1 << i) != 0).then_some(clause))
    }
}

/// Terms of the printed action that plays this copy from Archives.
/// Granted plays use the card's play instructions and their own cleanup.
#[derive(Clone, Copy, Debug)]
pub struct ArchivePlay {
    pub gain: i16,
    pub refund: u8,
}

/// Commit a physical group together. The values belong to the printed
/// effect, not to the choices sent back by a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Batch {
    RevealHq {
        max: u8,
    },
    GrantFromHq {
        class: crate::Class,
        max: u8,
    },
    TrashHq {
        max: Option<u8>,
        purpose: bool,
    },
    TrashRezzed {
        max: Option<u8>,
    },
    OrderTop(u8),
    OrderIce {
        first: u32,
    },
    Derez,
    RunnerTrashKind {
        kind: Kind,
        per: i16,
    },
    SelectRezzed {
        kind: Kind,
        count: u8,
    },
    SelectRig(u8),
    BottomHq,
    ShuffleHand {
        max: Option<u16>,
        announce_count: bool,
    },
    StageFacedown(u8),
    ShuffleStaged(u8),
    TopStaged,
    TakeFromRd(u8),
    PartitionRd(u8),
    RevealTrashHq(u8),
    RevealFacedownAndShuffle(u8),
    ExchangeHand(u16),
    ExchangeArchives(u16),
    ShuffleRig(u16),
    TrashExceptProgram(u8),
    TrashInstalledKind {
        kind: trace7_catalog::Kind,
        max: u16,
    },
    DiscardHq(u8),
    Advance {
        max: u8,
        each: i16,
        #[serde(default)]
        single_prompt: bool,
        focus: bool,
    },
    RecycleArchives(u8),
    RecycleAgendas(u8),
    RecoverFacedown(u16),
    RecoverFromArchives(u16),
}

/// How many physical cards a printed batch can select. The rules
/// layer supplies legal targets and the size of any exchange pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchLimit {
    Single,
    All,
    UpTo(u16),
    Require(u8),
    Exchange(u16),
}

impl Batch {
    pub fn limit(self) -> BatchLimit {
        use BatchLimit::*;
        match self {
            Self::TopStaged => Single,
            Self::OrderIce { .. }
            | Self::Derez
            | Self::RunnerTrashKind { .. }
            | Self::BottomHq
            | Self::ShuffleHand { max: None, .. }
            | Self::TrashHq { max: None, .. }
            | Self::TrashRezzed { max: None } => All,
            Self::ExchangeHand(max) => Exchange(max),
            Self::SelectRig(n) => Require(n),
            Self::GrantFromHq { max, .. }
            | Self::RevealHq { max, .. }
            | Self::TrashHq { max: Some(max), .. }
            | Self::Advance { max, .. }
            | Self::DiscardHq(max)
            | Self::TrashExceptProgram(max)
            | Self::OrderTop(max)
            | Self::SelectRezzed { count: max, .. }
            | Self::StageFacedown(max)
            | Self::ShuffleStaged(max)
            | Self::TakeFromRd(max)
            | Self::PartitionRd(max)
            | Self::TrashRezzed { max: Some(max) }
            | Self::RecycleAgendas(max)
            | Self::RecycleArchives(max)
            | Self::RevealTrashHq(max)
            | Self::RevealFacedownAndShuffle(max) => UpTo(u16::from(max)),
            Self::ShuffleRig(max)
            | Self::ExchangeArchives(max)
            | Self::RecoverFromArchives(max)
            | Self::ShuffleHand { max: Some(max), .. }
            | Self::RecoverFacedown(max)
            | Self::TrashInstalledKind { max, .. } => UpTo(max),
        }
    }

    pub(crate) fn default_verb(self) -> &'static str {
        match self {
            Self::RunnerTrashKind { .. } => "Trash",
            Self::OrderTop(_) => "Top",
            Self::OrderIce { .. } => "Apply order",
            Self::Derez => "Derez",
            Self::RevealFacedownAndShuffle(_)
            | Self::RevealHq { .. }
            | Self::GrantFromHq { .. } => "Reveal",
            Self::ExchangeHand(_) | Self::ExchangeArchives(_) => "Swap",
            Self::ShuffleRig(_) => "Shuffle",
            Self::TrashHq { .. } | Self::TrashRezzed { .. } => "Trash",
            Self::DiscardHq(_) => "Discard",
            Self::RevealTrashHq(_) => "Trash",
            Self::TrashExceptProgram(_) | Self::TrashInstalledKind { .. } => "Trash",
            Self::SelectRezzed { .. } | Self::SelectRig(_) => "Choose",
            Self::BottomHq => "Bottom",
            Self::ShuffleHand { .. } | Self::ShuffleStaged(_) => "Shuffle",
            Self::StageFacedown(_) => "Flip",
            Self::TopStaged => "Top",
            Self::TakeFromRd(_) => "Add",
            Self::PartitionRd(_) => "Trash",
            Self::Advance { .. } => "Advance",
            Self::RecycleArchives(_) | Self::RecycleAgendas(_) => "Shuffle",
            Self::RecoverFacedown(_) => "Add",
            Self::RecoverFromArchives(_) => "Add to HQ",
        }
    }

    pub(crate) fn default_purpose(self) -> PickPurpose {
        match self {
            Self::OrderIce { .. } => PickPurpose::Order,
            Self::RunnerTrashKind { .. } | Self::Derez | Self::OrderTop(_) => {
                PickPurpose::Unspecified
            }
            Self::GrantFromHq { .. }
            | Self::RevealHq { .. }
            | Self::TrashHq { purpose: false, .. } => PickPurpose::Unspecified,
            Self::TrashHq { .. } | Self::TrashRezzed { .. } | Self::TrashInstalledKind { .. } => {
                PickPurpose::Trash
            }
            Self::ExchangeHand(_)
            | Self::ExchangeArchives(_)
            | Self::ShuffleRig(_)
            | Self::RecoverFromArchives(_)
            | Self::ShuffleHand { .. }
            | Self::SelectRezzed { .. }
            | Self::SelectRig(_)
            | Self::BottomHq
            | Self::StageFacedown(_)
            | Self::TopStaged
            | Self::TakeFromRd(_)
            | Self::PartitionRd(_) => PickPurpose::Unspecified,
            Self::DiscardHq(_) | Self::TrashExceptProgram(_) => PickPurpose::Unspecified,
            Self::RevealTrashHq(_) => PickPurpose::Trash,
            Self::RevealFacedownAndShuffle(_) => PickPurpose::Recycle,
            Self::ShuffleStaged(_) => PickPurpose::Recycle,
            Self::Advance { .. } => PickPurpose::Advance,
            Self::RecycleArchives(_) => PickPurpose::Recycle,
            Self::RecoverFacedown(_) | Self::RecycleAgendas(_) => PickPurpose::Unspecified,
        }
    }
}

/// Which installed cards can receive a printed advancement effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    Installed,
    InstalledThenScore,
    Advanceable,
    PreviouslyInstalled,
    AdvanceableIce,
}

/// The same printed choice is used for an explicit target and for the
/// private reminder when only one legal target remains.
#[derive(Clone, Copy, Debug)]
pub struct PlacementOffer {
    pub prompt: fn(u8) -> Text,
    pub purpose: Option<PickPurpose>,
}

impl PlacementOffer {
    pub fn for_source(source: Option<trace7_catalog::PrintId>) -> Self {
        match source
            .and_then(crate::definition)
            .and_then(|d| d.order_rule)
        {
            Some(Rule::Placement(offer)) => *offer,
            _ => Self {
                prompt: |_| Text::Key("Place advancement counters"),
                purpose: None,
            },
        }
    }
}

/// A transfer reserves its counters while choosing a target and moves
/// them in one instruction. A trash cost can trigger effects in between.
#[derive(Debug)]
pub enum LocalAdvancement {
    Place(fn(bool) -> i16),
    TrashThenPlace(i16),
    Transfer(u8),
}

#[derive(Debug)]
pub enum LocalCards {
    AdvanceableIce,
    IceAndRoot,
    OtherRoot,
    AdvanceableRoot,
}

/// Advice requiring the current legally visible targets. Recompute from
/// the live board, without embedding a target in the paid instruction.
#[derive(Debug, Clone, Copy)]
pub enum AmountHint {
    Draw,
    Advance,
    TrashEquipment,
    DamageOrPoints,
    ProtectHq { per_card: i16 },
}

#[derive(Debug)]
pub enum Rule {
    /// Quote original positions, then return the complete prefix to R&D
    /// face down, from the last card to the first.
    DeferredOrder,
    PlayFromDeck {
        subtype: Option<&'static str>,
        reveal: bool,
    },
    /// One private choice, shared by every copy of the same front face.
    ReversePrints(&'static [&'static str]),
    AmountHint(AmountHint),
    /// Choose one physical source and another destination. A variable
    /// transfer asks for the amount only after both choices are locked.
    Transfer {
        ice_only: bool,
        amount_limit: Option<(u8, &'static str)>,
        origin: &'static str,
        destination: &'static str,
        purposes: bool,
    },
    SecretCentral {
        face: fn(crate::Central) -> u8,
        prompt: &'static str,
        hint: &'static str,
    },
    FindAndReveal {
        shuffle_only: bool,
        prompt: &'static str,
        eligible: fn(&trace7_catalog::Card) -> bool,
    },
    SearchSubtypes(&'static [&'static str]),
    CardType {
        effect: &'static str,
    },
    Modes(modes::Menu),
    BreakRestriction(&'static [crate::Class]),
    TrashOrReveal {
        trash: &'static [Effect],
        reveal: &'static [Effect],
        trash_hint: &'static str,
        reveal_hint: &'static str,
    },
    TrashFromHq {
        optional: bool,
        prompt: Text,
        effects: &'static [Effect],
    },
    Placement(PlacementOffer),
    AdvanceLocal {
        targets: LocalCards,
        cost: i16,
        counters: LocalAdvancement,
        prompt: &'static str,
    },
    Swap(crate::selection::Swap),
    Target(crate::selection::Target),
    TargetThenInstall {
        target: crate::selection::Target,
        hint: &'static str,
        install: Install,
    },
    ReplaceIce {
        archives: bool,
        prompt: &'static str,
        hint: &'static str,
        verb: &'static str,
        decline: &'static str,
    },
    Install(Install),
    /// The choice of X identifies the printed points of an agenda in
    /// the Runner's score area. The installation happens after payment.
    RecoverAgenda(Install),
    InstallOrExpend {
        install: Install,
        expend: Install,
    },
    Reorder(fn(Reordered) -> Option<Orders>),
    Prediction {
        kinds: &'static [Kind],
        prompt: &'static str,
    },
    Distribution {
        total: u8,
        prompt: &'static str,
        hint: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallPrice {
    Standard,
    Free,
    /// Pay any additional costs and wait for the site before quoting ice.
    WaiveCredits,
    /// The effect asks for a normal site choice, then waives the price.
    FreeAfterSelection,
    /// Reduce installation alone, with no rez offer.
    Discount(i16),
    /// Divide the allowance between installation and rez.
    Split(i16),
}

/// A destination is quoted before replacements. A split must reserve the
/// full price until the Corp decides how much of the allowance to keep for rez.
#[derive(Debug, Clone, Copy)]
pub enum InstallQuote {
    Fixed(i16),
    FreeAfterSelection(i16),
    Split { full: i16, allowance: i16, fee: i16 },
}

impl InstallQuote {
    /// Amount needed if the Corp keeps every card and spends as much of
    /// the allowance as possible on installation.
    pub fn fee(self) -> i16 {
        match self {
            Self::Fixed(fee) | Self::Split { fee, .. } => fee,
            Self::FreeAfterSelection(_) => 0,
        }
    }

    /// The amount on the signed destination choice.
    pub fn selection(self) -> i16 {
        match self {
            Self::FreeAfterSelection(full) => full,
            _ => self.fee(),
        }
    }
}

impl InstallPrice {
    /// Additional costs survive a discount or waiver of the install cost.
    /// Only effects ignoring all costs waive the server charge.
    pub fn quote(self, full: i16, additional: i16) -> InstallQuote {
        let reduced = |n: i16| (full - n).max(additional);
        match self {
            Self::Standard => InstallQuote::Fixed(full),
            Self::Discount(n) => InstallQuote::Fixed(reduced(n)),
            Self::WaiveCredits => InstallQuote::Fixed(additional),
            Self::Free => InstallQuote::Fixed(0),
            Self::FreeAfterSelection => InstallQuote::FreeAfterSelection(full),
            Self::Split(allowance) => InstallQuote::Split {
                full,
                allowance,
                fee: reduced(allowance),
            },
        }
    }

    pub fn fee(self, full: i16, additional: i16) -> i16 {
        self.quote(full, additional).fee()
    }
}

/// Instructions before an installation. These immutable card terms
/// also expose which resources a quoted placement can actually spend.
#[derive(Debug, Clone, Copy)]
pub enum InstallLead {
    SearchWithoutScoring(Search),
    FundAndDraw(crate::behavior::Count, Origin),
}

impl InstallLead {
    pub(crate) fn apply(self, g: &mut dyn crate::behavior::Actions) -> crate::behavior::Result {
        match self {
            Self::SearchWithoutScoring(search) => {
                g.prevent_scoring_this_turn();
                g.queue(&[
                    Effect::Corp(CorpEffect::ToHq(search)),
                    Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Hand))),
                ])
            }
            Self::FundAndDraw(count, origin) => {
                let n = g.count(count);
                if n <= 0 {
                    return Ok(());
                }
                let left = u16::try_from(n).map_err(|_| "Agenda count limit")?;
                g.queue(&[
                    Effect::Gain(n),
                    Effect::Corp(CorpEffect::Orders(Orders::DrawUpTo(left))),
                    Effect::Corp(CorpEffect::Orders(Orders::InstallSeveral { origin, left })),
                ])
            }
        }
    }
}

/// Printed Corp installation terms. The staged choice carries only the
/// source and zone, so saved decisions never store card closures.
#[derive(Debug, Clone, Copy)]
pub struct Install {
    pub lead: Option<InstallLead>,
    /// A mandatory pick can still follow a legal activation with an empty hand.
    pub allows_empty_activation: bool,
    pub pick: Option<(&'static str, Text)>,
    pub note: Option<Text>,
    pub top_prompt: Option<&'static str>,
    /// From the top of R&D, offer just eligible cards. There is no
    /// separate instruction to look at the entire group first.
    pub only_installable: bool,
    /// Offer the same source zone again after each successful selection.
    pub repeat: bool,
    /// The count comes from a choice or a board measurement at issuance.
    /// Fixed-length sequences use their declared instruction instead.
    pub variable_sequence: Option<Origin>,
    /// No site prompt when the effect specifies a fresh remote.
    pub new_remote: bool,
    pub prompt: &'static str,
    pub destination: Option<&'static str>,
    pub reveal: bool,
    /// Install faceup instead of revealing and installing facedown.
    pub faceup: bool,
    pub filter: Filter,
    pub remote: bool,
    pub except_attacked: bool,
    pub unprotected: bool,
    pub price: InstallPrice,
    pub optional: bool,
    pub focus: bool,
    pub purpose: bool,
    pub quote: bool,
    pub decline: Option<&'static str>,
    pub empty_hint: Option<&'static str>,
    pub hint: Option<fn(Installed) -> Option<&'static str>>,
    pub after: Option<fn(Installed) -> Option<Benefit>>,
    pub after_rez: Option<fn(trace7_catalog::PrintId) -> &'static [Effect]>,
}

impl Install {
    pub const DEFAULT: Self = Self {
        lead: None,
        allows_empty_activation: false,
        repeat: false,
        variable_sequence: None,
        pick: None,
        note: None,
        top_prompt: None,
        only_installable: false,
        new_remote: false,
        prompt: "Choose a card to install",
        filter: Filter::Any,
        destination: None,
        reveal: false,
        faceup: false,
        remote: false,
        except_attacked: false,
        unprotected: false,
        price: InstallPrice::Standard,
        optional: true,
        focus: true,
        purpose: true,
        quote: false,
        decline: None,
        hint: None,
        empty_hint: None,
        after: None,
        after_rez: None,
    };
}

impl crate::Definition {
    /// Check a saved cursor against the card's own sequences. Never call
    /// the effect again to infer a count from later resources or scores.
    pub fn permits_install_progress(&self, order: Orders) -> bool {
        use Orders::{FinishPair, InstallPair, InstallSeveral};
        if let InstallSeveral { origin, left } = order {
            if left == 0 {
                return false;
            }
            let initial = match origin {
                Origin::HandTogether(_) => Origin::HandTogether(None),
                other => other,
            };
            if self
                .install_order(false)
                .and_then(|spec| spec.variable_sequence)
                == Some(initial)
            {
                return true;
            }
        }
        self.play
            .iter()
            .chain(self.abilities.iter().flat_map(|a| a.effects()))
            .copied()
            .chain(self.triggers.iter().filter_map(|t| t.effect(None)))
            .any(|effect| {
                let Effect::Corp(CorpEffect::Orders(start)) = effect else {
                    return false;
                };
                match (start, order) {
                    (
                        InstallSeveral {
                            origin,
                            left: limit,
                        },
                        InstallSeveral { origin: from, left },
                    ) => from == origin && left <= limit,
                    (
                        InstallPair { counters, .. },
                        InstallPair { counters: n, .. } | FinishPair { counters: n, .. },
                    ) => n == counters,
                    _ => false,
                }
            })
    }

    pub fn install_order(&self, expended: bool) -> Option<&'static Install> {
        match self.order_rule? {
            Rule::Install(install)
            | Rule::RecoverAgenda(install)
            | Rule::TargetThenInstall { install, .. } => Some(install),
            Rule::Modes(menu) => menu.install.as_ref(),
            Rule::InstallOrExpend { install, expend } => {
                Some(if expended { expend } else { install })
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    RezzableSubtype(&'static str),
    Agenda,
    Any,
    ExceptUpgrade,
    Asset,
    NonAgenda,
    AssetOrUpgrade,
    Facedown,
    Barrier,
    Ice,
    CentralIce,
    Root,
}

pub struct Installed {
    pub source_advancement: i16,
    pub removable_tags: u16,
    pub tagged: bool,
}

/// CR 1.16.5a–b. Both leave non-credit payments in force.
#[derive(Clone, Copy)]
pub enum RezWaiver {
    RezCost,
    CreditCosts,
}

pub enum Benefit {
    MoveSourceHere,
    Attach,
    RezAndRemoveCopies,
    AdvanceAndLockUntilCorp(i16),
    RezFree,
    WaiveRezCredits {
        waiver: RezWaiver,
        reveal_if_unrezzed: bool,
    },
    OfferTagForAdvancement,
    PreventScore,
    Advance(i16),
}

pub struct Reordered {
    pub looked: bool,
    pub protected: bool,
}

/// Corp-only facts available when quoting an amount. The menu and the
/// payment use the same quote, rebuilt when a choice is committed.
#[derive(Clone, Copy, Default)]
pub struct Budget {
    /// A play effect can waive additional costs while still charging X.
    pub waive_additional: bool,
    /// The selectable X is the printed price before play discounts.
    pub event_adjustment: i16,
    pub additional: i16,
    pub cheapest_rezzed: Option<i16>,
    pub unrezzed: bool,
    pub power: i16,
    /// The currently attacked location can have several contributing fees.
    pub run_fee: i16,
    pub run_fee_per_power: i16,
    /// How many of the requested installations current credits can also rez.
    pub planned_installs: i16,
    pub credits: i16,
    pub bad_pub: i16,
    pub removable_tags: i16,
    pub runner_credits: i16,
    pub runner_funds: i16,
    pub rd: i16,
    pub effective_tags: i16,
}

pub struct Scored {
    pub printed: i16,
    pub value: i16,
}

#[derive(Debug)]
pub struct Amount {
    /// Variable costs are chosen before the operation leaves HQ. Other
    /// amounts are instructions on an already resolving card.
    pub play_cost: bool,
    pub confirm_zero: bool,
    /// Expose an explicit numeric value for amount pickers.
    pub numeric: bool,
    pub prompt: fn(Budget) -> Option<Text>,
    pub purpose: PickPurpose,
    pub limit: fn(Budget) -> i16,
    pub preferred: fn(Budget, &mut dyn Iterator<Item = Scored>) -> i16,
    pub quote: fn(Budget, i16) -> Quote,
}

impl Amount {
    /// A forecast and a resumed decision must both respect the printed
    /// range before asking the card to turn X into payments and effects.
    pub fn quote_for(&self, budget: Budget, x: i16) -> Option<Quote> {
        (0..=(self.limit)(budget))
            .contains(&x)
            .then(|| (self.quote)(budget, x))
    }

    pub(crate) const fn confirm_zero(mut self) -> Self {
        self.confirm_zero = true;
        self
    }

    pub(crate) const fn remove_publicity<const N: i16>(prompt: fn(Budget) -> Option<Text>) -> Self {
        Self {
            play_cost: false,
            confirm_zero: false,
            numeric: true,
            prompt,
            purpose: PickPurpose::Unspecified,
            limit: |b| b.bad_pub.min(N),
            preferred: |b, _| b.bad_pub.min(N),
            quote: |_, n| Quote {
                label: None,
                pay: None,
                remove_tags: 0,
                then: smallvec::smallvec![Effect::RemoveBadPublicity(n as u8)],
            },
        }
    }
}

impl crate::Definition {
    /// Even choosing zero draws can offer an agenda from HQ. Read the
    /// printed point ceiling without drawing or inspecting either pile.
    pub fn draw_for_agenda(&self) -> Option<i16> {
        let amount = self.amount?;
        if amount.purpose != PickPurpose::Draw {
            return None;
        }
        let quote = amount.quote_for(Budget::default(), 0)?;
        quote.then.into_iter().find_map(|e| match e {
            Effect::Corp(CorpEffect::Orders(Orders::AddAgenda(AgendaSource::Hand {
                max_points,
            }))) => Some(max_points),
            _ => None,
        })
    }

    pub fn tag_placement(&self) -> Option<&'static Amount> {
        match self.order_rule? {
            Rule::AmountHint(AmountHint::Advance) => self.amount,
            _ => None,
        }
    }

    pub fn agenda_recovery(&self) -> Option<(&'static Amount, &'static Install)> {
        match self.order_rule? {
            Rule::RecoverAgenda(install) => Some((self.amount?, install)),
            _ => None,
        }
    }

    pub fn variable_play_cost(&self) -> bool {
        self.amount.is_some_and(|a| a.play_cost)
    }
}

pub struct Quote {
    /// Unlabelled quantities appear as plain decimal numbers.
    pub label: Option<Text>,
    pub pay: Option<i16>,
    pub remove_tags: u16,
    pub then: smallvec::SmallVec<[Effect; 2]>,
}

/// A credit charge and an independently waivable physical tag cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TagPayment {
    pub credits: i16,
    pub remove: u16,
}

impl Quote {
    pub fn tag_payment(&self) -> TagPayment {
        TagPayment {
            credits: self.pay.unwrap_or_default(),
            remove: self.remove_tags,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transfer {
    Deposit,
    Withdraw { trash: bool, reserve: bool },
}

impl Transfer {
    pub fn prompt(self) -> Text {
        match self {
            Self::Deposit => Text::Key("spend how many credits?"),
            Self::Withdraw { reserve: true, .. } => Text::Key("Take credits"),
            Self::Withdraw { .. } => Text::Opaque("Take {0}₡", "X"),
        }
    }
}

impl Orders {
    pub const BARE_DRAW: u8 = 1;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orders {
    OfferAtThreat(ThreatOffer),
    RevealToStack {
        count: u8,
        shuffle: bool,
    },
    PlayNonterminal,
    PlayTopOperations(u8),
    TrashIceForSlot,
    InstallFirstIce(Option<(crate::selection::Site, u16)>),
    RezInstalledIce(u32),
    ClearViruses,
    PlayOrInstallAtThreat(i16),
    TrashForScoredAdvancement(u32),
    ReduceMemory(u8),
    ChooseIceToOrder,
    GainForInstalled(Kind, i16),
    RezForDiscount(i16),
    TrashStackPerPurged(u8),
    RevealAccessInRd,
    TrashIceForInstall,
    InstallIfInArchives(u32),
    PriceSearch,
    PayToSearch(i16),
    TransferCredits(Transfer),
    ChooseReverse,
    InstallReverse(Option<trace7_catalog::PrintId>),
    Modes(modes::Progress),
    ShuffleOneFromHq,
    ShuffleHandPick,
    DerezWithSource,
    Place(u8),
    PlaceOn {
        count: i16,
        target: Placement,
    },
    Distribute(u8),
    /// Different sources can place repeatedly, transfer existing counters,
    /// or add to a card even when it cannot normally be advanced.
    PlaceAnywhere(u8),
    OptionalPlaceAnywhere(u8),
    AdvanceFreshIce,
    RefundRez,
    PlaceIndividually(u8),
    MoveAllAdvancements,
    Recover(i16),
    InstallFrom(Origin),
    ReturnResource,
    Move {
        optional: bool,
    },
    ChooseUpgrade,
    MoveUpgrade,
    ChooseCentral,
    BlockBreaks,
    RevealAgenda(Origin),
    PlaceRevealed,
    AdvanceLocal,
    /// The cost has settled. The server survives movement of the source,
    /// while membership of the target set is checked at announcement.
    AdvanceAt(crate::selection::Site),
    SwapInstalled,
    SpendToBoost,
    BoostAt(crate::selection::Site, i16),
    BoostWithPower,
    /// Last known hosted balance, before trashing the source.
    WithdrawUpTo(i16),
    Predict(i16),
    SecretCentral,
    ChooseCardType,
    GrantByGrip,
    PlayOperations {
        origin: Origin,
        remaining: u8,
    },
    OfferChosenHqBreach,
    ExchangeSelfIce(i16),
    MoveFromHere,
    OfferOutermost,
    RezAndIntercept,
    RedirectAndTaxExit,
    ReturnForExit,
    MuteResource(i16),
    TakeHostedProgram,
    SwapOther,
    SwapPartner(u32),
    InheritDefense,
    ShuffleGripOrEnd,
    ForbidRunnerInstall,
    StackNominated([u32; 2]),
    DrawUpTo(u16),
    OrderOrShuffle(u8),
    OfferHqForResource,
    ChooseTrashResource,
    TrashIfInstalled,
    Intercept,
    DamageOrEnd(u8),
    AdvanceThenAccess {
        max: u8,
        fee: i16,
    },
    SetAdvance {
        ice: u32,
        max: u8,
        fee: i16,
    },
    PayOrAccess {
        card: u32,
        fee: i16,
    },
    DiscountIceRez(i16),
    LeaseInward(u32),
    TrashGripToBreak,
    GainIceTypes {
        multiple: bool,
    },
    TrashRevealedType,
    RevealGrip,
    RevealAndTrashGrip,
    /// Reveal a stack prefix. Give a selected card to the Runner and
    /// gain its printed cost before shuffling and trashing this card.
    GiveFromStack(u8),
    TrashInstalled(crate::ice::TrashTarget),
    DisableProgram,
    PreventBreaking,
    TrashVirus,
    RemoveHeapVirus,
    ProtectPrinted,
    OfferIceSearch,
    BuyIcePower,
    /// An optional swap, or a mandatory target with a deferred click cost.
    SwapIce(Option<u8>),
    /// Look at the top card before deciding whether to move it.
    OfferBottom {
        inspect: bool,
    },
    RecycleToRd,
    PlaceInRd(u32),
    ForceAnotherEncounter,
    BuyAdvancement(u8),
    ChooseAdvancement(u8),
    BuyBreakLimit {
        credits: i16,
        count: u8,
    },
    DistinctReward {
        actions: u8,
        credits: i16,
    },
    Reveal(i16),
    Look(u8),
    Arrange(u8),
    DrawIfBare(bool),
    /// Keep the selected copy as the focus while retaining the ability
    /// that quoted its installation costs.
    DestinationFor {
        source: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        except_root: Option<crate::selection::Site>,
    },
    AfterInstall {
        target: u32,
    },
    ChooseAmount,
    PlaceCounters(Counter, u8),
    AddAgenda(AgendaSource),
    /// Delay both advancement grants until the entire installation
    /// sequence has resolved, including post-install reactions.
    InstallPair {
        first: Option<u32>,
        counters: i16,
    },
    FinishPair {
        first: u32,
        second: Option<u32>,
        counters: i16,
    },
    InstallSeveral {
        origin: Origin,
        left: u16,
    },
    KeepHidden,
    AdvanceForTag {
        target: u32,
    },
    OfferRez,
    OfferScore(u32),
    DerezOrPublicity(u8),
    DivideDiscount {
        total: i16,
        full: i16,
    },
    DiscountedRez(i16),
    ConfirmAdditionalRez(i16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgendaSource {
    Hand { max_points: i16 },
    FacedownArchives { unchanged: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Counter {
    Advancement,
    Power,
}

/// Before placement an installation can still await a destination,
/// replacement or funding. Once placed, a same-server instruction owns
/// the site even if the installed card moves. Earlier saves only named
/// the incoming card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum InstallSite {
    Incoming(u32),
    Bound { site: crate::selection::Site },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Hand,
    /// The previous successful install fixes the site for each later one.
    HandTogether(Option<InstallSite>),
    /// The chosen card may protect this server but not enter its root.
    HandExceptRoot(crate::selection::Site),
    Top(u8),
    HandOrArchives,
    Score,
    Archives,
    /// A mandatory search, including the selected copy in the shuffle.
    Deck,
    /// A voluntary search sets the copy aside before shuffling.
    Search,
}

/// Searches have different disclosure and failure rules even when they
/// choose from the same pile. Every R&D search finishes with a shuffle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Search {
    Sysops(u16),
    AgendaOrOperation(i16),
    IceUnder {
        cost: i16,
        archives: bool,
    },
    Product,
    /// For R&D, first is the physical copy already selected. Archives
    /// starts with a named print, so every physical copy remains optional.
    Copies {
        print: trace7_catalog::PrintId,
        first: Option<u32>,
    },
    /// An ordinary Archives pick without a title-grouped search menu.
    FromArchives,
    RevealMatchingArchives,
    Archives,
    RecoverOperation,
    Recover,
    OptionalArchives,
    Deck,
    Agenda,
    RevealAgenda,
    RevealIce,
    Reveal,
    Any,
    Unrestricted,
    /// Move up to this many unrevealed copies to HQ before shuffling R&D.
    UpTo(u8),
    Many {
        count: u8,
        optional: bool,
        reveal: bool,
    },
}

impl Search {
    pub fn from_archives(self) -> bool {
        matches!(
            self,
            Self::IceUnder { archives: true, .. }
                | Self::Copies { first: None, .. }
                | Self::Archives
                | Self::FromArchives
                | Self::RevealMatchingArchives
                | Self::OptionalArchives
                | Self::Recover
                | Self::RecoverOperation
        )
    }

    pub fn optional(self) -> bool {
        matches!(
            self,
            Self::Agenda
                | Self::AgendaOrOperation(_)
                | Self::RevealAgenda
                | Self::RevealIce
                | Self::RecoverOperation
                | Self::OptionalArchives
                | Self::IceUnder {
                    archives: false,
                    ..
                }
                | Self::Product
                | Self::Copies { .. }
                | Self::UpTo(_)
                | Self::Sysops(_)
                | Self::Many { optional: true, .. }
        )
    }
}

pub(crate) const fn order(effect: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(effect))
}

/// Multi-install continuations. Top picks retain the original physical
/// copies, even when an intervening install rearranges R&D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Build {
    Protect { left: u8, refill: u8 },
    OfferTop(u8),
    Top([Option<u32>; 3]),
    OfferSearch(i16),
    Search(i16),
}

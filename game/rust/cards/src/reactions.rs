//! A card can gate its response and opt an event into Smart ordering. A missing rule or
//! a rule returning None keeps the player's choice. Only public facts are
//! available, including whether another active card may react.
use crate::{Definition, Effect, Event, Trigger, TriggerCallback, behavior};
use smallvec::SmallVec;
use trace7_catalog::Side;

/// The exact scope of an inert negative answer is a property of the card.
/// Copies concern one subject. Trashes concern one observer and a single
/// simultaneous group of movements, with one possible payout per target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Decline {
    Copies(Event),
    Trashes(Event),
}

pub trait Facts {
    fn successful_last_turn(&self) -> bool;
    fn ran_last_turn(&self) -> bool;
    fn faceup_points(&self) -> i16;
    fn successful_here_last_turn(&self) -> bool;
    fn hq_at_limit(&self) -> bool;
    fn may_score_installed(&self) -> bool;
    fn has_hq_or_facedown_archive(&self) -> bool;
    fn facedown_archive(&self) -> bool;
    fn added_to_archives(&self) -> bool;
    fn visible_archive_install(&self) -> bool;
    fn has_installed_card(&self) -> bool;
    fn has_rezzed_card(&self) -> bool;
    fn has_unrezzed_card(&self) -> bool;
    fn can_offer_run(&self, target: crate::Target) -> bool;
    fn visible_transaction(&self) -> bool;
    fn runner_clicks(&self) -> u8;
    fn lost_click_in_run_last_turn(&self) -> bool;
    fn runner_credits(&self) -> i16;
    fn credits(&self) -> i16;
    fn viruses(&self) -> i16;
    fn local_viruses(&self) -> i16;
    fn installed_viruses(&self) -> i16;
    fn virus_program(&self) -> bool;
    fn power(&self) -> i16;
    fn at_designated_server(&self) -> bool;
    fn agenda(&self) -> i16;
    fn agenda_counter_income(&self) -> bool;
    fn can_charge(&self) -> bool;
    fn unused_memory(&self) -> i16;
    fn ice_passed(&self) -> usize;
    fn protecting_ice(&self) -> usize;
    fn has_rezzed_protector(&self) -> bool;
    fn can_restore_ice(&self) -> bool;
    fn can_exchange_ice(&self) -> bool;
    fn rezzed_ice_count(&self) -> usize;
    fn in_attacked_root(&self) -> bool;
    fn ice_in_hq(&self) -> bool;
    fn expiring_install(&self) -> bool;
    fn revealed_in_hand(&self) -> bool;
    fn archives_flipped(&self) -> usize;
    fn archives_empty(&self) -> bool;
    fn heap_empty(&self) -> bool;
    fn has_unrezzed_ice(&self) -> bool;
    fn other_rezzed_ice(&self) -> bool;
    fn can_move_advancement(&self) -> bool;
    fn can_shift_advancement(&self) -> bool;
    fn other_advanceable(&self) -> bool;
    fn unprotected_root(&self) -> bool;
    fn attacked_chosen_server(&self) -> bool;
    fn has_resource(&self) -> bool;
    fn other_scored_copy(&self) -> bool;
    fn has_target(&self) -> bool;
    fn has_board_target(&self) -> bool;
    fn scored_this_turn(&self) -> bool;
    fn stolen(&self) -> bool;
    fn tagged(&self) -> bool;
    fn removable_tags(&self) -> u16;
    fn run_source(&self) -> Option<trace7_catalog::PrintId>;
    fn bad_publicity(&self) -> u8;
    fn incoming_tags(&self) -> u16;
    fn first_tag_in_run(&self) -> bool;
    fn can_lower_to_zero(&self) -> bool;
    fn can_trade(&self) -> bool;
    fn has_stack(&self) -> bool;
    fn host_is_ice(&self) -> bool;
    fn host_rezzed(&self) -> bool;
    fn host_protects_attacked(&self) -> bool;
    fn own_run(&self) -> bool;
    fn attempted_stop(&self) -> bool;
    fn attacked_root_size(&self) -> usize;
    fn unused_in_run(&self) -> bool;
    fn encountering_subtype(&self, subtype: &str) -> bool;
    fn fully_broken_by_source(&self) -> bool;
    fn spent_recurring_credit(&self) -> bool;
    fn has_hosted(&self) -> bool;
    fn held_count(&self) -> usize;
    fn has_facedown_held(&self) -> bool;
    fn can_spend_host(&self, cost: i16) -> bool;
    fn runner_has_drawn(&self) -> bool;
    fn grip_size(&self) -> usize;
    fn grip_limit(&self) -> usize;
    fn earned_this_action(&self) -> bool;
    fn has_mark(&self) -> bool;
    fn rig_size(&self) -> usize;
    fn action_count(&self) -> usize;
    fn distinct_actions(&self, count: usize) -> bool;
    fn operation_played(&self) -> bool;
    fn attacked(&self, id: &str) -> bool;
    fn observes(&self, change: Change) -> bool;
    fn corp_credits(&self) -> i16;
    fn advancement(&self) -> i16;
    fn claimed_first_advance(&self) -> bool;
    fn target_at_same_server(&self) -> bool;
    fn pending_advancement(&self) -> bool;
    fn excess_counters(&self) -> Option<i16>;
    fn used(&self) -> bool;
    fn pending_trace(&self) -> i16;
    fn first_active_copy(&self) -> bool;
    fn first_of_tag_or_net(&self) -> bool;
    fn successful_hq(&self) -> bool;
    fn own_turn(&self) -> bool;
    fn successful_this_turn(&self) -> bool;
    fn successful_run(&self) -> bool;
    fn unsuccessful_run(&self) -> bool;
    fn attacked_server(&self) -> Option<&str>;
    fn during_run(&self) -> bool;
    fn broke_subroutine(&self) -> bool;
    fn subject_installed_this_turn(&self) -> bool;
    fn subject_rez_cost(&self) -> Option<i16>;
    fn subject_ice_has_subtype(&self, subtype: &str) -> bool;
    fn ability_credits(&self) -> i16;
    fn resolved_subroutine(&self) -> bool;
    fn breached_target(&self) -> bool;
    fn face(&self) -> u8;
    fn access_count(&self) -> usize;
    fn accessed_this_turn(&self) -> bool;
    fn all_centrals(&self) -> bool;
    fn threat(&self) -> i16;
    fn corp_ahead(&self) -> bool;
    fn can_install_from_heap(&self) -> bool;
    fn playable_from_heap(&self) -> bool;
    fn accessible_heap_len(&self) -> usize;
    fn rewarded_empty_pool(&self) -> bool;
    fn agenda_op_credit(&self) -> bool;
    fn hq_size(&self) -> usize;
    fn rd_size(&self) -> usize;
    fn made_prediction(&self) -> bool;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Change {
    Trash,
    AgendaOpCredit,
    BeforeDraw(Side),
    Draw(Side),
}

/// Independent effects can accompany any one group. Distinct groups
/// may interact, even if each would be safe to resolve on its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    Draw(Side),
    OptionalCorpDraw,
    RevealRd,
    SelfTrash,
    Mark,
    /// An assignment to a fixed set of destinations, independent of root movements.
    Assignment,
    /// Moving the last card out of a remote can remove a later destination.
    MoveRoot,
    /// Resolution cannot change the board, even after another reaction.
    Inert,
    /// A different reaction could create a legal target before resolution.
    NoTargets,
    /// One optional decision may follow independent mandatory instructions.
    SingleChoice,
}

#[derive(Clone, Copy, Debug)]
pub struct Hint {
    pub group: Option<Group>,
    pub corp_draws: u8,
}

impl Hint {
    pub const FIXED: Self = Self {
        group: None,
        corp_draws: 0,
    };

    pub const CHOICE: Self = Self {
        group: Some(Group::SingleChoice),
        corp_draws: 0,
    };

    pub const ASSIGNMENT: Self = Self {
        group: Some(Group::Assignment),
        corp_draws: 0,
    };

    pub const NO_TARGETS: Self = Self {
        group: Some(Group::NoTargets),
        corp_draws: 0,
    };

    pub fn draw(g: &dyn Facts, side: Side, count: u8) -> Option<Self> {
        (!g.observes(Change::BeforeDraw(side)) && !g.observes(Change::Draw(side))).then_some(Self {
            group: Some(Group::Draw(side)),
            corp_draws: if side == Side::Corp { count } else { 0 },
        })
    }
}

pub struct Quote {
    pub parts: SmallVec<[crate::ability::Text; 3]>,
    pub income: Option<i16>,
    /// A change in these terms should flag the previous choice for review.
    pub review: Option<i16>,
}

impl Quote {
    pub fn text(key: &'static str) -> Self {
        Self {
            parts: smallvec::smallvec![crate::ability::Text::Key(key)],
            income: None,
            review: None,
        }
    }
}

/// Public facts shared by the resolving reaction and a proposed run.
#[derive(Clone, Copy)]
pub struct RunFacts {
    pub via: Option<trace7_catalog::PrintId>,
    pub successful: bool,
}

impl RunFacts {
    pub fn run_event(self) -> bool {
        self.via.is_some_and(|id| id.card().is_run_event())
    }
}

/// Public inputs for pricing the same optional branches that will resolve
/// on a card. No hidden target or mutable game is needed to build them.
#[derive(Clone, Copy, Debug, Default)]
pub struct ChoiceFacts {
    pub available: bool,
    pub removable_tags: u16,
    pub bad_pub: u8,
    pub runner_installed: usize,
}

impl Trigger {
    /// Attach an ordering rule to the instruction that earns it. The event
    /// is declared once and cannot drift between execution and automation.
    pub(crate) const fn ordered(rule: &'static Reaction, effect: Effect) -> Self {
        Self {
            on: rule.event,
            body: crate::Body::Instruction(effect, Some(rule)),
        }
    }

    pub(super) fn order_rule(&self) -> Option<&'static Reaction> {
        match self.body {
            crate::Body::Instruction(_, rule) => rule,
            crate::Body::Callback(TriggerCallback::Ordered(rule, _)) => Some(rule),
            _ => None,
        }
    }

    pub(crate) const fn ordered_when(
        rule: &'static Reaction,
        callback: behavior::Callback,
    ) -> Self {
        Self::bound(rule.event, TriggerCallback::Ordered(rule, callback))
    }

    /// A fixed initial balance on the agenda itself is independent of a
    /// simultaneous optional choice. Variable loads and compound score effects
    /// must declare their own ordering rules.
    pub(crate) const fn agenda_counters<const N: i16>(owner: Side) -> Self {
        const SCORED: Reaction = Reaction::fixed(Event::Scored);
        const STOLEN: Reaction = Reaction::fixed(Event::Stolen);
        match owner {
            Side::Corp => Self::ordered_when(&SCORED, |_| {
                behavior::Decision::Apply(|g| g.load_agenda_counters(Side::Corp, N))
            }),
            Side::Runner => Self::ordered_when(&STOLEN, |_| {
                behavior::Decision::Apply(|g| g.load_agenda_counters(Side::Runner, N))
            }),
        }
    }

    pub(super) const fn bound(on: Event, callback: TriggerCallback) -> Self {
        Self {
            on,
            body: crate::Body::Callback(callback),
        }
    }

    pub(crate) const fn if_tagged(event: Event, apply: behavior::Handler) -> Self {
        Self::bound(event, TriggerCallback::IfTagged(apply))
    }

    pub(crate) const fn optional(event: Event, choose: fn() -> behavior::Choice) -> Self {
        Self::bound(event, TriggerCallback::Optional(choose))
    }

    pub(crate) const fn optional_if(
        event: Event,
        choose: fn(ChoiceFacts) -> Option<behavior::Choice>,
    ) -> Self {
        Self::bound(event, TriggerCallback::Conditional(choose))
    }

    pub(crate) const fn on_face(event: Event, face: u8, build: behavior::BuildSteps) -> Self {
        Self::bound(event, TriggerCallback::OnFace(face, build))
    }

    pub(crate) const fn queue(event: Event, build: behavior::BuildSteps) -> Self {
        Self::bound(event, TriggerCallback::Queue(build))
    }
}

impl Definition {
    pub(super) fn binding(&self, event: Event) -> Option<TriggerCallback> {
        self.triggers
            .iter()
            .filter(|t| t.on == event)
            .find_map(|t| t.body.callback())
    }

    pub fn triggers_if_tagged(&self, event: Event) -> bool {
        matches!(self.binding(event), Some(TriggerCallback::IfTagged(_)))
    }

    pub fn optional_choice(&self, event: Event, facts: ChoiceFacts) -> Option<behavior::Choice> {
        match self.binding(event)? {
            TriggerCallback::Optional(choose) => Some(choose()),
            TriggerCallback::Conditional(choose) => choose(facts),
            _ => None,
        }
    }

    pub fn first_success_look(&self) -> bool {
        let Some(TriggerCallback::Optional(choose)) = self.binding(Event::FirstSuccessfulRun)
        else {
            return false;
        };
        let choice = choose();
        choice.side == Side::Runner
            && choice.yes.price.credits == 0
            && choice.yes.price.clicks == 0
            && matches!(
                choice.yes.instructions(),
                Some([Effect::LookTop {
                    pile: Side::Corp,
                    count: 1..,
                    ..
                }])
            )
    }

    /// Read an unconditional sequence on the visible face. No choices
    /// or dynamic effects can be inferred from a matching event alone.
    pub fn face_effects(&self, event: Event, current: u8, credits: i16) -> SmallVec<[Effect; 3]> {
        match self.binding(event) {
            Some(TriggerCallback::OnFace(face, steps))
                if face == current && self.reaction(event).is_none() =>
            {
                steps(credits).unwrap_or_default()
            }
            _ => SmallVec::new(),
        }
    }

    /// Only pure bindings can be evaluated for a proposed run. Unknown
    /// constraints or an unrelated callback grant no predicted effects.
    pub fn run_effects(&self, event: Event, run: RunFacts, credits: i16) -> SmallVec<[Effect; 3]> {
        let Some(TriggerCallback::Queue(build)) = self.binding(event) else {
            return SmallVec::new();
        };
        if let Some(reaction) = self.reaction(event)
            && !matches!(reaction.condition, Condition::Run(test) if test(run))
        {
            return SmallVec::new();
        }
        build(credits).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Condition {
    State(fn(&dyn Facts) -> bool),
    UnusedMemory(i16),
    BelowGripLimit,
    PriorTurn(fn(bool) -> bool),
    RepeatedAction(u8),
    Run(fn(RunFacts) -> bool),
    Breach { from: crate::Central, threat: i16 },
    TaggedCentralAccess(u8),
    UnbrokenCentralAccess(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Reaction {
    pub event: Event,
    pub(crate) condition: Condition,
    /// Checked at each ordering decision. An earlier resolution can supply
    /// a missing target without creating another triggering occurrence.
    pub available: fn(&dyn Facts) -> bool,
    /// Only an explicit opt-in lets Smart decline a legal optional payment
    /// after other instructions have had a chance to make it useful.
    pub decline_when_unavailable: bool,
    /// No is inert and may cover later occurrences of this reaction on
    /// this copy within the same multi-activation break, with explicit consent.
    pub decline_for_break: bool,
    pub hint: fn(&dyn Facts) -> Option<Hint>,
    pub quote: Option<fn(&dyn Facts) -> Quote>,
}

impl Reaction {
    pub(crate) const fn on_run(event: Event, condition: fn(RunFacts) -> bool) -> Self {
        Self {
            condition: Condition::Run(condition),
            ..Self::new(event, |_| None)
        }
    }

    pub(crate) const fn identify_mark() -> Self {
        Self::new(Event::TurnStarted, |g| {
            Some(Hint {
                group: Some(if g.has_mark() {
                    Group::Inert
                } else {
                    Group::Mark
                }),
                ..Hint::FIXED
            })
        })
    }

    pub(crate) const fn new(event: Event, hint: fn(&dyn Facts) -> Option<Hint>) -> Self {
        Self {
            event,
            condition: Condition::State(|_| true),
            available: |_| true,
            decline_when_unavailable: false,
            decline_for_break: false,
            hint,
            quote: None,
        }
    }

    pub(crate) const fn on_breach(mut self, from: crate::Central, threat: i16) -> Self {
        self.condition = Condition::Breach { from, threat };
        self
    }

    pub fn breach_eligible(&self, attacked: Option<&str>, threat: i16) -> Option<bool> {
        let Condition::Breach {
            from,
            threat: minimum,
        } = self.condition
        else {
            return None;
        };
        Some(attacked == Some(from.id()) && threat >= minimum)
    }

    pub(crate) const fn unbroken_access(event: Event, count: u8) -> Self {
        Self {
            condition: Condition::UnbrokenCentralAccess(count),
            ..Self::new(event, |_| None)
        }
    }

    pub fn unbroken_access_count(&self) -> Option<u8> {
        match self.condition {
            Condition::UnbrokenCentralAccess(n) => Some(n),
            _ => None,
        }
    }

    pub fn eligible(&self, facts: &dyn Facts) -> bool {
        match self.condition {
            Condition::State(predicate) => predicate(facts),
            Condition::UnusedMemory(_) => self.enabled_by_memory(i64::from(facts.unused_memory())),
            Condition::BelowGripLimit => {
                self.enabled_by_grip(facts.grip_size() as i64, facts.grip_limit() as i64)
            }
            Condition::PriorTurn(test) => test(facts.successful_last_turn()),
            Condition::RepeatedAction(n) => facts.action_count() == usize::from(n),
            Condition::Run(predicate) => predicate(RunFacts {
                via: facts.run_source(),
                successful: facts.successful_run(),
            }),
            Condition::TaggedCentralAccess(_) => facts.tagged(),
            Condition::UnbrokenCentralAccess(_) => {
                facts.attacked_server().is_some() && !facts.broke_subroutine() && !facts.used()
            }
            Condition::Breach { .. } => self
                .breach_eligible(facts.attacked_server(), facts.threat())
                .expect("breach condition"),
        }
    }

    pub(crate) const fn when(event: Event, eligible: fn(&dyn Facts) -> bool) -> Self {
        Self::new(event, |_| None).only_if(eligible)
    }

    pub(crate) const fn with_unused_memory(mut self, minimum: i16) -> Self {
        self.condition = Condition::UnusedMemory(minimum);
        self
    }

    pub fn enabled_by_memory(&self, available: i64) -> bool {
        matches!(self.condition, Condition::UnusedMemory(n) if available >= i64::from(n))
    }

    pub(crate) const fn below_grip_limit(mut self) -> Self {
        self.condition = Condition::BelowGripLimit;
        self
    }

    pub fn enabled_by_grip(&self, held: i64, limit: i64) -> bool {
        matches!(self.condition, Condition::BelowGripLimit) && held < limit
    }

    pub(crate) const fn only_if(mut self, eligible: fn(&dyn Facts) -> bool) -> Self {
        self.condition = Condition::State(eligible);
        self
    }

    pub(crate) const fn optional(event: Event, available: fn(&dyn Facts) -> bool) -> Self {
        Self::new(event, |_| None).available_if(available)
    }

    /// A mandatory pick with no target still belongs to this timing window.
    pub(crate) const fn board_target(event: Event) -> Self {
        Self::new(event, |g| {
            (!g.has_board_target()).then_some(Hint::NO_TARGETS)
        })
    }

    pub(crate) const fn available_if(mut self, available: fn(&dyn Facts) -> bool) -> Self {
        self.available = available;
        self
    }

    pub(crate) const fn decline_for_break(mut self) -> Self {
        self.decline_for_break = true;
        self
    }

    pub(crate) const fn decline_when_unavailable(mut self) -> Self {
        self.decline_when_unavailable = true;
        self
    }

    pub(crate) const fn excess_placement() -> Self {
        Self::new(Event::Scored, |g| {
            Some(Hint {
                group: (g.excess_counters()? == 0).then_some(Group::Inert),
                ..Hint::FIXED
            })
        })
    }

    pub(crate) const fn after_runner_turn(eligible: fn(bool) -> bool) -> Self {
        Self {
            condition: Condition::PriorTurn(eligible),
            ..Self::new(Event::TurnStarted, |_| None)
        }
    }

    pub(crate) const fn repeated_action(times: u8) -> Self {
        Self {
            condition: Condition::RepeatedAction(times),
            ..Self::fixed(Event::CorpAction)
        }
    }

    pub(crate) const fn fixed(event: Event) -> Self {
        Self::new(event, |_| Some(Hint::FIXED))
    }

    pub(crate) const fn move_root(event: Event) -> Self {
        Self::new(event, |_| {
            Some(Hint {
                group: Some(Group::MoveRoot),
                ..Hint::FIXED
            })
        })
    }

    /// An agenda or operation payout can open a nested decision before
    /// the next instruction. Keep that ordering explicit while observed.
    pub(crate) const fn agenda_op_income(event: Event) -> Self {
        Self::new(event, |g| {
            (!g.observes(Change::AgendaOpCredit)).then_some(Hint::FIXED)
        })
    }

    /// Quote a score reward without adding it to batchable turn-start income.
    pub(crate) const fn score_credits<const N: i16>() -> Self {
        Self::agenda_op_income(Event::Scored).quoted(|_| Quote {
            parts: smallvec::smallvec![crate::ability::Text::Number("Gain {0}₡.", N.into())],
            income: None,
            review: None,
        })
    }

    pub(crate) const fn quoted(mut self, quote: fn(&dyn Facts) -> Quote) -> Self {
        self.quote = Some(quote);
        self
    }
}

impl Definition {
    /// The extra card is earned in the breach window. Keep its printed
    /// quantity available for planning without applying it to access twice.
    pub(crate) const fn extra_central_while_tagged<const N: u8>() -> Self {
        use crate::{Effect, RunnerEffect, on};
        Self {
            triggers: const {
                &[
                    on(
                        Event::HqBreach,
                        Effect::Runner(RunnerEffect::ExtraAccess(N)),
                    ),
                    on(
                        Event::RdBreach,
                        Effect::Runner(RunnerEffect::ExtraAccess(N)),
                    ),
                ]
            },
            reactions: const {
                &[
                    Reaction {
                        condition: Condition::TaggedCentralAccess(N),
                        ..Reaction::fixed(Event::HqBreach)
                    },
                    Reaction {
                        condition: Condition::TaggedCentralAccess(N),
                        ..Reaction::fixed(Event::RdBreach)
                    },
                ]
            },
            ..Self::EMPTY
        }
    }

    pub fn tagged_central_access(&self) -> Option<u8> {
        self.reactions
            .iter()
            .find_map(|reaction| match reaction.condition {
                Condition::TaggedCentralAccess(n) => Some(n),
                _ => None,
            })
    }

    pub fn reaction(&self, event: Event) -> Option<&Reaction> {
        self.reactions
            .iter()
            .find(|rule| rule.event == event)
            .or_else(|| self.triggers.iter().find(|t| t.on == event)?.order_rule())
    }
}

/// An instruction may expand into separately orderable parts at the
/// beginning of a turn. Freeze the expansion at trigger time, then quote
/// each part against the current counters when an order is requested.
#[derive(Debug)]
pub struct Split {
    pub when: fn(&dyn Facts) -> bool,
    pub parts: &'static [Part],
}

#[derive(Debug)]
pub struct Part {
    pub event: Event,
    pub key: &'static str,
    /// The instruction remains the same when an earlier part changes
    /// its usefulness. The live preview is never a promised result.
    pub instruction: crate::ability::Text,
    pub effective_now: fn(&dyn Facts) -> bool,
}

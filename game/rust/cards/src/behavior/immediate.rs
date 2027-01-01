//! Operations performed as part of accepting an answer. Queued Effects
//! instead run one at a time after the payment checkpoint. Turning a
//! synchronous action into a queued one would change what observers see.
use super::{Actions, Damage, Kind, Result, Side};

#[derive(Clone, Copy, serde::Serialize)]
pub(crate) enum Immediate {
    Together(&'static [Self]),
    MarkUsed,
    Flip,
    DeferAccessedRd,
    RunClicks {
        gain: u8,
        keep_through: u8,
    },
    ScoredVictory {
        side: Side,
        count: usize,
        #[serde(skip)]
        matches: fn(trace7_catalog::PrintId) -> bool,
        reason: &'static str,
    },
    Gain(Side, i16),
    LoseCredits(Side, i16),
    GainClicks(Side, u8),
    NextClicks(i16),
    PreventDamage {
        clicks: u8,
        kind: Damage,
        amount: u8,
    },
    UnpreventableTag(u8),
    ChangeVirus(i16),
    SpendAdvancement(u8),
    SpendAgendaCounters(u8),
    Advance(i16),
    AddAgendaCounters(Side, i16),
    AddToAgendas(Side, u8),
    AddPublicityCounters(i16),
    Remove(crate::Removal),
    ShuffleSelf,
    TrashSelf,
    TrashRandomGrip(Side),
    TrashRunnerType(Kind, &'static [&'static str]),
    PreventRunEnd,
    JackOut,
    IceStrength(i16),
    ProtectTitle,
    ReturnToHand,
    Look(Side),
    Impact(crate::combat::Impact),
    DamagePerProtectingIce(Damage),
}

impl Immediate {
    pub(crate) fn apply(self, g: &mut dyn Actions) -> Result {
        match self {
            Self::Together(parts) => parts.iter().try_for_each(|part| part.apply(g)),
            Self::MarkUsed => g.mark_used(),
            Self::Flip => g.flip().map(|_| ()),
            Self::DeferAccessedRd => {
                if g.context().power > 0 && g.defer_accessed_rd() {
                    g.queue(&[crate::Effect::Countdown])?;
                }
                Ok(())
            }
            Self::RunClicks { gain, keep_through } => {
                g.gain_clicks(Side::Runner, gain)?;
                if g.count(super::Count::ClickGainsDuringRuns) > i16::from(keep_through) {
                    g.return_to_hand()?;
                }
                Ok(())
            }
            Self::ScoredVictory {
                side,
                count,
                matches,
                reason,
            } => {
                g.scored_victory(side, count, matches, reason);
                Ok(())
            }
            Self::Gain(side, n) => g.gain(side, n),
            Self::LoseCredits(side, n) => {
                g.lose_credits(side, n);
                Ok(())
            }
            Self::GainClicks(side, n) => g.gain_clicks(side, n),
            Self::NextClicks(n) => g.change_next_clicks(n),
            Self::PreventDamage {
                clicks,
                kind,
                amount,
            } => {
                if clicks > 0 {
                    g.lose_clicks(Side::Runner, clicks)?;
                }
                g.prevented_damage(Side::Runner, amount.into(), kind)
            }
            Self::UnpreventableTag(n) => g.unpreventable_tag(n),
            Self::ChangeVirus(n) => g.change_virus(n),
            Self::SpendAdvancement(n) => g.spend_advancement(n),
            Self::SpendAgendaCounters(n) => g.spend_agenda_counters(n),
            Self::Advance(n) => g.advance_source(n),
            Self::AddAgendaCounters(side, n) => g.add_agenda_counters(side, n),
            Self::AddToAgendas(side, n) => g.add_counters_to_agendas(side, n),
            Self::AddPublicityCounters(n) => g.change_bad_publicity_counters(n, None),
            Self::Remove(reason) => g.remove_from_game(reason),
            Self::ShuffleSelf => g.shuffle_source_into_deck(),
            Self::TrashSelf => g.trash_source(),
            Self::TrashRandomGrip(side) => g.trash_random_grip_by(side),
            Self::TrashRunnerType(kind, subtypes) => g.trash_runner_type(kind, subtypes),
            Self::PreventRunEnd => g.prevent_run_end(),
            Self::JackOut => g.jack_out(),
            Self::IceStrength(n) => g.change_ice_strength(n),
            Self::ProtectTitle => g.protect_title(),
            Self::ReturnToHand => g.return_to_hand(),
            Self::Look(side) => {
                g.runner_look(side);
                Ok(())
            }
            Self::DamagePerProtectingIce(kind) => {
                g.damage(g.count(super::Count::ProtectingIce) as usize, kind)
            }
            Self::Impact(impact) => impact.apply(g),
        }
    }
}

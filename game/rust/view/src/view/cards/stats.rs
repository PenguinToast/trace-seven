//! Typed before/after values for the receipt renderer. Observe the same
//! rules as the board, but never render labels for unchanged ice.
use super::{Game, Kind, Piece, PrintId, Side, Value, replacement, resolved_sub, run};
use crate::{Origin, Source};
use trace7_cards::ice::{Assignment, Row, RowLabel};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct IceTypes(u8);

impl IceTypes {
    const ORDER: [&'static str; 3] = ["barrier", "code gate", "sentry"];

    pub(super) fn displayed(g: &Game, p: &Piece) -> Option<Self> {
        if !(g
            .run
            .as_ref()
            .is_some_and(|r| r.displayed().ice == Some(p.uid))
            || p.rezzed && g.runner_state.primary_types.contains(&p.uid))
        {
            return None;
        }
        let mut mask = 0;
        for (i, ty) in Self::ORDER.into_iter().enumerate() {
            if g.ice_has_type(p, ty) {
                mask |= 1 << i;
            }
        }
        Some(Self(mask))
    }

    pub fn labels(self) -> Value {
        Value::Array(
            Self::ORDER
                .into_iter()
                .enumerate()
                .filter(|(i, _)| self.0 & (1 << i) != 0)
                .map(|(_, ty)| ty.into())
                .collect(),
        )
    }
}

#[derive(Clone)]
pub struct Rows {
    labels: Vec<(Row, Option<&'static Assignment>)>,
    no_end: bool,
    pub replaced_by: Option<Source>,
}

impl Rows {
    fn capture(g: &Game, ice: &Piece) -> Self {
        let labels: Vec<_> = run::displayed_subroutines(g, ice)
            .map(|(slot, row)| (row, slot.and_then(|i| replacement(g, ice, i))))
            .collect();
        let replaced_by = g
            .assigned_sub(ice.uid)
            .filter(|_| labels.iter().any(|(_, replacement)| replacement.is_some()))
            .map(Source::from);
        let no_end = g
            .run
            .as_ref()
            .is_some_and(|r| r.ice == Some(ice.uid) && r.subroutine_end_prevented());
        Self {
            labels,
            no_end,
            replaced_by,
        }
    }
    pub fn changed(&self, other: &Self) -> bool {
        self.no_end != other.no_end
            || self.labels.len() != other.labels.len()
            || self
                .labels
                .iter()
                .zip(&other.labels)
                .any(|(a, b)| a.1.is_some() != b.1.is_some())
    }
    /// Encounter grants with their own named template use its print.
    /// Live variable counts, shared operation instructions and self-grants
    /// are attributed to the physical ice. A label alone cannot distinguish
    /// the two since all these rows are displayed as granted.
    pub fn changed_grant(&self, previous: &Self, ice: PrintId) -> Option<PrintId> {
        let encounter = trace7_cards::definition(ice)
            .and_then(|d| d.ice?.extra)
            .is_some_and(|extra| {
                matches!(extra.count, trace7_cards::ice::RowCount::OnEncounter(_))
            });
        let source = |row: &Row| match row.label {
            RowLabel::Granted(_) if encounter => Some(trace7_cards::rule_print(ice)),
            RowLabel::GrantedBy(id, _) if id != ice && id.card().kind != Kind::Operation => {
                Some(trace7_cards::rule_print(id))
            }
            _ => None,
        };
        let count = |rows: &Rows, id| {
            rows.labels
                .iter()
                .filter(|(row, _)| source(row) == Some(id))
                .count()
        };
        let mut changed = None;
        for id in self
            .labels
            .iter()
            .chain(&previous.labels)
            .filter_map(|(r, _)| source(r))
        {
            if changed == Some(id) || count(self, id) == count(previous, id) {
                continue;
            }
            if changed.replace(id).is_some() {
                return None;
            }
        }
        changed
    }

    pub fn labels(&self, id: PrintId) -> Value {
        Value::Array(
            self.labels
                .iter()
                .map(|&(row, replace)| {
                    resolved_sub(id, row, replace, self.no_end)["labelMessage"].take()
                })
                .collect(),
        )
    }
}

#[derive(Clone, Default)]
pub struct Strength {
    pub total: i16,
    pub turn: i16,
    pub run: i16,
    pub encounter: i16,
    pub intrinsic: i16,
    pub lasting: Vec<(Origin, i16)>,
    pub modifiers: Vec<Contribution>,
}

/// A public hosted operation supplies its text but not a stable board slot.
/// Snapshot disclosure while the source is still active.
#[derive(Clone, Copy)]
pub struct Contribution {
    pub card: Source,
    pub amount: i16,
    pub print_only: bool,
    pub public: bool,
}

impl Strength {
    fn capture(g: &Game, p: &Piece) -> Option<Self> {
        use run::StrengthSource::*;
        let mut parts = Self::default();
        parts.total = run::with_sources(g, p, |source, n| match source {
            Run => parts.run += n,
            Turn => parts.turn += n,
            Encounter => parts.encounter += n,
            Printed | Server(..) => parts.intrinsic += n,
            Contributor(piece) if n != 0 => {
                let card = crate::Source::from(piece);
                if let Some(old) = parts.modifiers.iter_mut().find(|p| p.card == card) {
                    old.amount += n;
                } else {
                    let print_only = piece.host.is_some()
                        && matches!(piece.id.card().kind, Kind::Operation | Kind::Event);
                    parts.modifiers.push(Contribution {
                        card,
                        amount: n,
                        print_only,
                        public: piece.faceup
                            || piece.rezzed
                            || g.run
                                .as_ref()
                                .and_then(|r| r.initiating_play())
                                .is_some_and(|o| o.cause.source() == Some(card)),
                    });
                }
            }
            _ => (),
        })?;
        if let Some(r) = &g.run {
            parts.lasting.extend(
                r.lasting_strength
                    .iter()
                    .filter(|(target, ..)| *target == Source::from(p))
                    .map(|&(_, origin, n)| (origin, n)),
            );
        }
        Some(parts)
    }
}

#[derive(Clone)]
pub struct Card {
    pub card: Source,
    pub public: bool,
    pub suppressed_by: Option<Source>,
    pub host_suppressor: Option<Source>,
    pub advancement: Option<(i16, i16)>,
    pub strength: Option<Strength>,
    pub types: Option<IceTypes>,
    pub rows: Option<Rows>,
}

impl Card {
    fn capture(g: &Game, p: &Piece) -> Self {
        let c = p.id.card();
        let identity = c.kind == Kind::Identity;
        let ice = c.kind == Kind::Ice;
        let host_suppressor = if ice {
            g.host_suppressor(p.uid).map(Source::from)
        } else {
            None
        };
        let suppressed_by = if identity {
            g.identity_suppressor(c.side)
        } else {
            g.run
                .as_ref()
                .filter(|_| g.run_suppresses(p.uid))
                .and_then(|r| g.piece(r.source?))
        }
        .map(Source::from);
        Self {
            card: Source::from(p),
            public: identity || p.rezzed || p.faceup,
            suppressed_by,
            host_suppressor,
            advancement: (c.kind == Kind::Agenda).then(|| g.requirement_parts(p)),
            strength: c.strength.and_then(|_| Strength::capture(g, p)),
            types: ice.then(|| IceTypes::displayed(g, p)).flatten(),
            rows: (ice && p.rezzed).then(|| Rows::capture(g, p)),
        }
    }
}

pub fn sample(g: &Game) -> Vec<Card> {
    [Side::Corp, Side::Runner]
        .map(|side| &g.player(side).identity)
        .into_iter()
        .chain(&g.rig)
        .chain(
            g.servers
                .iter()
                .flat_map(|site| site.ice.iter().chain(&site.root)),
        )
        .map(|p| Card::capture(g, p))
        .collect()
}

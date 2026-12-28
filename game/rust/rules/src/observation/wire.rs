//! A seat observation carries policy terms omitted from browser previews
//! and signed action identities. Keep both existing representations intact.
use super::Consequence;
use serde::{Serialize, Serializer};
use trace7_cards::selection::breach::{Outcome, Quote};

// A caller must never mistake a partially represented variant for a
// standard position. Refuse the export if the rules need more context.
pub(super) fn standard<T, S: Serializer>(value: &Option<T>, s: S) -> Result<S::Ok, S::Error> {
    if value.is_some() {
        return Err(serde::ser::Error::custom(
            "Expected a standard seat observation",
        ));
    }
    s.serialize_none()
}

pub(super) fn effect<S: Serializer>(row: &Consequence, s: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Terms<'a> {
        #[serde(flatten)]
        preview: &'a Consequence,
        advance: bool,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        return_hq_to_rd: bool,
        net_damage: bool,
        pay_instead: Option<i64>,
        requires_subtype: Option<&'static str>,
        extra_condition: Option<&'static str>,
    }
    Terms {
        preview: row,
        advance: row.advance,
        return_hq_to_rd: row.return_hq_to_rd,
        net_damage: row.net_damage,
        pay_instead: row.pay_instead,
        requires_subtype: row.requires_subtype,
        extra_condition: row.extra_condition,
    }
    .serialize(s)
}

pub(super) fn breach<S: Serializer>(quote: &Option<Quote>, s: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Terms {
        outcome: Outcome,
        preferred: bool,
    }
    quote
        .map(|Quote { outcome, preferred }| Terms { outcome, preferred })
        .serialize(s)
}

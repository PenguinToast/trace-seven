//! A cue selects a legal option from the current acting seat's view. It
//! never retains a capability, a copy handle, or a position in a menu.
use super::super::{Side, board};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use trace7_live::manual::observation::{Card, Observation, Offer, Row};
use trace7_live::manual::observation::{OfferKind, PickPurpose};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Step {
    actor: Actor,
    pick: Selector,
    #[serde(default)]
    pub prelude: bool,
    #[serde(default)]
    pub reveal: Vec<String>,
    pub watch: Option<String>,
    pub allow: Option<Alternative>,
    #[serde(default)]
    pub repeat_on: Vec<String>,
    #[serde(default)]
    pub keep: Vec<String>,
    #[serde(default)]
    notes: Vec<Note>,
    title: Option<String>,
    text: Option<String>,
    pub practice: Option<bool>,
    topic: Option<String>,
    reading: Option<Value>,
    feedback: Option<Value>,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Actor {
    Learner,
    Opponent,
}

#[derive(Serialize, Deserialize)]
enum Action {
    // These cues have always instructed the learner to break every row.
    // Keep the original spelling in the pinned lesson signature.
    #[serde(
        rename(serialize = "dynamic-ability", deserialize = "break-all"),
        alias = "dynamic-ability"
    )]
    BreakAll,
    #[serde(untagged)]
    Kind(String),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Selector {
    kind: Option<Action>,
    id: Option<String>,
    server: Option<String>,
    focus: Option<String>,
    phase: Option<String>,
    run_server: Option<String>,
    access: Option<String>,
    answer: Option<bool>,
    mode: Option<String>,
    pick_purpose: Option<String>,
}

fn print(card: &Card) -> Option<&'static str> {
    card.id.map(|id| id.name())
}

impl Selector {
    fn matches(&self, v: &Observation, a: &Offer) -> bool {
        let eq = |expected: &Option<String>, actual: Option<&str>| {
            expected.as_deref().is_none_or(|s| actual == Some(s))
        };
        let action = match &self.kind {
            Some(Action::BreakAll) => a.auto_break,
            Some(Action::Kind(kind)) => kind == a.kind.key(),
            None => true,
        };
        action
            && eq(&self.id, a.id.map(|i| i.name()))
            && eq(&self.server, a.server.as_deref())
            && eq(&self.focus, v.focus.as_ref().and_then(print))
            && eq(&self.phase, Some(v.phase))
            && eq(&self.run_server, v.run.as_ref().map(|r| r.server.as_str()))
            && eq(&self.mode, a.mode.as_deref())
            && eq(&self.pick_purpose, a.pick_purpose.map(PickPurpose::key))
            && self.answer.is_none_or(|yes| a.answer == Some(yes))
            && (self.access.is_none()
                || (!a.access_source && eq(&self.access, a.access.map(|op| op.key()))))
    }
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) enum Alternative {
    Credit,
    ExtraCredit,
    RetryArchives,
    PartialBreak,
    UseConduit,
    Decline,
    Draw,
    Damage,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum When {
    NoAdvance,
    LastClick,
    Retry,
    NoClicks,
    Partial,
    Both,
    Damage,
    Credit,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    when: When,
    title: Option<String>,
    text: String,
}

fn archive_subs(v: &Observation) -> Option<&[Row]> {
    let run = v.run.as_ref().filter(|r| r.server == "archives")?;
    Some(&run.ice.as_ref()?.subs)
}

impl Note {
    fn applies(&self, v: &Observation) -> bool {
        let clicks = v.runner.clicks;
        match self.when {
            When::NoAdvance => !v
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .any(|face| {
                    print(face) == Some("offworld_office") && face.counters.advancement > 0
                }),
            When::LastClick => clicks == 1,
            When::Retry => v.run.is_none(),
            When::NoClicks => v.run.is_some() && clicks == 0,
            When::Partial => archive_subs(v).is_some_and(|rows| rows.iter().any(|r| r.broken)),
            When::Both | When::Damage | When::Credit => {
                let Some([damage, credit, ..]) = archive_subs(v) else {
                    return false;
                };
                damage.fired != matches!(self.when, When::Credit)
                    && credit.fired != matches!(self.when, When::Damage)
            }
        }
    }
}

impl Step {
    /// Only authored controls are part of a saved exercise's identity.
    /// A translation or wording change must leave the walkthrough usable.
    pub fn contract(&self) -> impl Serialize + '_ {
        (
            &self.actor,
            &self.pick,
            self.prelude,
            &self.reveal,
            &self.allow,
            &self.repeat_on,
            &self.keep,
            self.practice,
        )
    }

    pub fn side(&self, learner: Side) -> Side {
        if self.actor == Actor::Learner {
            learner
        } else {
            learner.other()
        }
    }

    pub fn target(&self, v: &Observation) -> Option<usize> {
        let mut matches = v
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                if self.allow == Some(Alternative::RetryArchives) && v.run.is_none() {
                    a.kind == OfferKind::Run && a.server.as_deref() == Some("archives")
                } else {
                    self.pick.matches(v, a)
                }
            })
            .peekable();
        let (index, first) = matches.next()?;
        if matches.peek().is_none() {
            return Some(index);
        }
        // A print-only cue may refer to identical copies in the acting
        // player's hand. Use that hand's own order to identify the copy.
        // Different actions, prices or unresolved copies need a precise cue.
        let mut copies = std::collections::BTreeMap::new();
        for (i, offer) in std::iter::once((index, first)).chain(matches) {
            let mut same_copy = offer.clone();
            same_copy.card.clone_from(&first.card);
            if first.id.is_none() || same_copy != *first {
                return None;
            }
            let handle = offer.card.as_deref()?;
            let slot = v
                .hand
                .iter()
                .position(|card| card.uid == handle && card.id == first.id)?;
            if copies.insert(slot, i).is_some() {
                return None;
            }
        }
        copies.into_values().next()
    }

    pub fn accepts(&self, v: &Observation, a: &Offer) -> bool {
        let clicks = v.runner.clicks;
        let id = a.id.map(|id| id.name());
        self.allow.as_ref().is_some_and(|alt| match alt {
            Alternative::Credit => a.kind == OfferKind::Credit,
            Alternative::ExtraCredit => a.kind == OfferKind::Credit && clicks > 1,
            Alternative::RetryArchives => a.kind == OfferKind::Continue && clicks > 0,
            Alternative::PartialBreak => {
                a.kind == OfferKind::Continue || (id == Some("carmen") && a.break_quote.is_some())
            }
            Alternative::UseConduit => a.kind == OfferKind::Ability && id == Some("conduit"),
            Alternative::Decline => a.answer == Some(false),
            Alternative::Draw => a.mode.as_deref() == Some("draw"),
            Alternative::Damage => a.kind == OfferKind::Play && id == Some("end_of_the_line"),
        })
    }

    pub fn instruction(
        &self,
        v: &Observation,
        visible: impl Iterator<Item = (usize, String)>,
        steps: &[Self],
        pos: usize,
    ) -> Option<Value> {
        // The learner may see only a subset of the engine's legal choices.
        // Each signed key is paired with the offer that produced it.
        let target = &v.offers[self.target(v)?];
        let mut primary = None;
        let mut alternatives = Vec::new();
        for (i, key) in visible {
            let offer = v.offers.get(i)?;
            if self.accepts(v, offer) {
                alternatives.push(key.clone());
            }
            if offer == target {
                primary = Some(key);
            }
        }
        let primary = primary?;
        let note = self.notes.iter().find(|n| n.applies(v));
        let title = note
            .and_then(|n| n.title.as_ref())
            .or(self.title.as_ref())?;
        let text = note.map(|n| &n.text).or(self.text.as_ref())?;
        let count = |list: &[Self]| {
            list.iter()
                .filter(|s| s.actor == Actor::Learner && (self.prelude || !s.prelude))
                .count()
        };
        let mut out = json!({"key":primary,"title":title,"text":text,"practice":self.practice,
            "feedback":self.feedback,"topic":self.topic,"reading":self.reading,
            "number":count(&steps[..=pos]),"total":count(steps)});
        if !self.keep.is_empty() {
            out["keep"] = json!(self.keep);
        }
        if self.allow.is_some() {
            alternatives.sort_unstable();
            out["alternatives"] = json!(alternatives);
        }
        board::omit_nulls(&mut out);
        Some(out)
    }
}

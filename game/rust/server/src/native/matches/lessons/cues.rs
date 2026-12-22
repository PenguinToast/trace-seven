//! A cue selects a legal option from the current acting seat's view. It
//! never retains a capability, a copy handle, or a position in a menu.
use super::super::{Side, board};
use serde::Deserialize;
use serde_json::{Value, json};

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

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Actor {
    Learner,
    Opponent,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Selector {
    kind: Option<String>,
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

impl Selector {
    fn matches(&self, v: &Value, a: &Value) -> bool {
        let eq = |expected: &Option<String>, actual: &Value| {
            expected.as_ref().is_none_or(|s| actual == s)
        };
        eq(&self.kind, &a["kind"])
            && eq(&self.id, &a["id"])
            && eq(&self.server, &a["server"])
            && eq(&self.focus, &v["focus"]["id"])
            && eq(&self.phase, &v["phase"])
            && eq(&self.run_server, &v["run"]["server"])
            && eq(&self.mode, &a["mode"])
            && eq(&self.pick_purpose, &a["pickPurpose"])
            && self.answer.is_none_or(|yes| a["answer"] == yes)
            && self
                .access
                .as_ref()
                .is_none_or(|intent| a["access"] == *intent && a["accessSource"].is_null())
    }
}

#[derive(Deserialize, PartialEq)]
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

fn archive_subs(v: &Value) -> Option<&[Value]> {
    let server = v["servers"]
        .as_array()?
        .iter()
        .find(|s| s["id"] == "archives")?;
    let ice = server["ice"]
        .as_array()?
        .iter()
        .find(|card| card["uid"] == v["run"]["ice"])?;
    ice["subs"].as_array().map(Vec::as_slice)
}

impl Note {
    fn applies(&self, v: &Value) -> bool {
        let clicks = &v["runner"]["clicks"];
        match self.when {
            When::NoAdvance => !v["servers"].as_array().into_iter().flatten().any(|site| {
                site["root"].as_array().into_iter().flatten().any(|face| {
                    face["id"] == "offworld_office"
                        && face["counters"]["advancement"].as_u64().unwrap_or(0) > 0
                })
            }),
            When::LastClick => clicks == 1,
            When::Retry => v["run"].is_null(),
            When::NoClicks => !v["run"].is_null() && clicks == 0,
            When::Partial => {
                archive_subs(v).is_some_and(|rows| rows.iter().any(|r| r["broken"] == true))
            }
            When::Both | When::Damage | When::Credit => {
                let Some([damage, credit, ..]) = archive_subs(v) else {
                    return false;
                };
                (damage["fired"] == true) == !matches!(self.when, When::Credit)
                    && (credit["fired"] == true) == !matches!(self.when, When::Damage)
            }
        }
    }
}

impl Step {
    pub fn side(&self, learner: Side) -> Side {
        if self.actor == Actor::Learner {
            learner
        } else {
            learner.other()
        }
    }

    pub fn target(&self, v: &Value) -> Option<usize> {
        if v["decision"] != v["side"] || !v["winner"].is_null() {
            return None;
        }
        v["actions"].as_array()?.iter().position(|a| {
            if self.allow == Some(Alternative::RetryArchives) && v["run"].is_null() {
                a["kind"] == "run" && a["server"] == "archives"
            } else {
                self.pick.matches(v, a)
            }
        })
    }

    pub fn accepts(&self, v: &Value, a: &Value) -> bool {
        let clicks = v["runner"]["clicks"].as_u64().unwrap_or(0);
        self.allow.as_ref().is_some_and(|alt| match alt {
            Alternative::Credit => a["kind"] == "credit",
            Alternative::ExtraCredit => a["kind"] == "credit" && clicks > 1,
            Alternative::RetryArchives => a["kind"] == "continue" && clicks > 0,
            Alternative::PartialBreak => {
                a["kind"] == "continue" || (a["id"] == "carmen" && !a["breakQuote"].is_null())
            }
            Alternative::UseConduit => a["kind"] == "ability" && a["id"] == "conduit",
            Alternative::Decline => a["answer"] == false,
            Alternative::Draw => a["mode"] == "draw",
            Alternative::Damage => a["kind"] == "play" && a["id"] == "end_of_the_line",
        })
    }

    pub fn instruction(&self, v: &Value, steps: &[Self], pos: usize) -> Option<Value> {
        let index = self.target(v)?;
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
        let mut out = json!({"key":v["actions"][index]["key"],"title":title,"text":text,"practice":self.practice,
            "feedback":self.feedback,"topic":self.topic,"reading":self.reading,
            "number":count(&steps[..=pos]),"total":count(steps)});
        if !self.keep.is_empty() {
            out["keep"] = json!(self.keep);
        }
        if self.allow.is_some() {
            out["alternatives"] = v["actions"]
                .as_array()?
                .iter()
                .filter(|a| self.accepts(v, a))
                .map(|a| a["key"].clone())
                .collect();
        }
        board::omit_nulls(&mut out);
        Some(out)
    }
}

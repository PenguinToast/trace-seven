//! Assemble the deciding seat's selection before encoding it. Completed
//! steps may disclose a print name without a trackable copy handle.
use super::*;

#[derive(Default)]
pub(super) struct SelectionView {
    pub hint: Option<Message>,
    pub naming: Option<trace7_cards::behavior::Naming>,
    group: Option<PickGroup>,
    progress: Option<Progress>,
    pub steps: Vec<Step>,
    pub split: Vec<Message>,
    pub group_a: Option<u8>,
    pub effects: Option<EffectChoices>,
}

pub(super) struct PickGroup {
    commit: Message,
    pub distinct: Option<bool>,
    pub minimum: Option<usize>,
    pub remainder: Option<Message>,
}

pub(super) struct Step {
    pub zone: Message,
    pub task: Message,
    pub id: Option<PrintId>,
}

pub(super) struct EffectChoices {
    pub step: usize,
    pub limit: Option<usize>,
    pub rows: Vec<EffectRow>,
}

pub(super) struct EffectRow {
    pub mode: &'static str,
    pub label: Message,
    pub taken: u16,
    pub warning: Option<Message>,
}

impl EffectRow {
    fn encode(self) -> Value {
        let mut row = json!({"mode":self.mode, "taken":self.taken});
        row["labelMessage"] = self.label.fields;
        if let Some(warning) = self.warning {
            row["warningMessage"] = warning.fields;
        }
        row
    }
}

struct Progress {
    picked: Vec<String>,
    limit: usize,
    ordered: Option<Vec<PrintId>>,
}

impl SelectionView {
    pub fn group(&mut self, verb: &str) -> &mut PickGroup {
        self.group.insert(PickGroup {
            commit: msg(verb),
            distinct: Some(false),
            minimum: None,
            remainder: None,
        })
    }

    pub fn picked(&mut self, g: &Game, ids: &[Uid], limit: usize) {
        self.handles(ids.iter().map(|&id| g.uid(id)).collect(), limit);
    }

    pub fn handles(&mut self, picked: Vec<String>, limit: usize) {
        self.progress = Some(Progress {
            picked,
            limit,
            ordered: None,
        });
    }

    pub fn ordered(&mut self, picked: Vec<String>, limit: usize, prints: Vec<PrintId>) {
        self.progress = Some(Progress {
            picked,
            limit,
            ordered: Some(prints),
        });
    }

    pub fn write(self, out: &mut Value) {
        if let Some(hint) = self.hint {
            out["pickHintMessage"] = hint.fields;
        }
        if let Some(name) = self.naming {
            out["naming"] = name.name().into();
        }
        if let Some(group) = self.group {
            let mut data = json!({"commitMessage":group.commit.fields});
            if let Some(distinct) = group.distinct {
                data["distinct"] = distinct.into();
            }
            if let Some(minimum) = group.minimum {
                data["minimum"] = minimum.into();
            }
            if let Some(message) = group.remainder {
                data["remainderMessage"] = message.fields;
            }
            out["pickGroup"] = data;
        }
        if let Some(progress) = self.progress {
            let mut data = json!({"limit":progress.limit});
            data["picked"] = progress.picked.into();
            if let Some(prints) = progress.ordered {
                data["orderedPrints"] = prints.into_iter().map(|p| Value::from(p.name())).collect();
            }
            out["pickProgress"] = data;
        }
        if !self.steps.is_empty() {
            out["pickSteps"] = self
                .steps
                .into_iter()
                .map(|s| {
                    let mut row = json!({"zoneMessage":s.zone.fields,"taskMessage":s.task.fields});
                    if let Some(id) = s.id {
                        row["id"] = id.name().into();
                    }
                    row
                })
                .collect();
        }
        if !self.split.is_empty() {
            out["splitEffects"] = self
                .split
                .into_iter()
                .map(|message| message.fields)
                .collect();
        }
        if let Some(mask) = self.group_a {
            out["splitGroupA"] = mask.into();
        }
        if let Some(effects) = self.effects {
            let mut data = json!({"step":effects.step});
            data["rows"] = effects.rows.into_iter().map(EffectRow::encode).collect();
            if let Some(limit) = effects.limit {
                data["limit"] = limit.into();
            }
            out["effectChoices"] = data;
        }
    }
}

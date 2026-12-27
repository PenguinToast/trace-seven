//! Freeze the precise public offer the author accepted, including prices
//! and unused tools. Rebind its copies before the normal Archives validator
//! considers spending credits or deciding which card will be accessed.
use super::Value;
use super::{CopyRef, ManualMatch, Menu, Plan, Result, UNAVAILABLE, board_move};
use serde::{Deserialize, Serialize};
use serde_json::json;
use trace7_live::manual::{Action, ArchiveOffer, ArchiveTool, PrintId, RunChoice, Side};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct Pick {
    target: CopyRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<CopyRef>,
    safe: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    steal: Option<bool>,
    tools: Vec<Tool>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    id: PrintId,
    slot: String,
    action: ToolAction,
    price: i16,
    safe: bool,
    replace: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ToolAction {
    Host,
    Remove,
}

impl Pick {
    pub(in super::super) fn caption(
        &self,
        name: impl Fn(&CopyRef) -> Option<Value>,
    ) -> Option<Value> {
        let target = name(&self.target)?;
        let Some(source) = &self.source else {
            let key = if self.steal == Some(true) {
                "Steal {0}"
            } else {
                "Access {0}"
            };
            return Some(json!({"key":key,"args":{"0":target}}));
        };
        let tool = self.tools.iter().find(|t| t.slot == source.slot)?;
        let verb = match tool.action {
            ToolAction::Host => "Host",
            ToolAction::Remove => "Remove from game",
        };
        let mut parts = vec![name(source)?, json!({"key":verb}), target];
        if tool.price > 0 {
            parts.push(json!({"key":"{0}₡","args":{"0":tool.price}}));
        }
        Some(crate::native::matches::transcript::join(parts))
    }

    pub(super) fn selected(menu: &Menu<'_>, entry: board_move::Pick<'_>) -> Option<Self> {
        let g = menu.game.trusted_game();
        let index = menu.key_index(entry.key)?;
        let Action::Encounter(RunChoice::Archives(card)) =
            menu.game.menu(Side::Runner).get(index)?
        else {
            return None;
        };
        let quote = g.archives_offer(*card)?;
        let target = CopyRef::capture(menu, &g.uid(*card))?;
        let source = match entry.source {
            Some(handle) => Some(CopyRef::capture(menu, handle)?),
            None => None,
        };
        let tools = quote
            .tools
            .into_iter()
            .map(|tool| {
                let handle = g.uid(tool.source);
                let slot = menu.slot_of(&handle)?;
                if menu.location(&slot)?.print != Some(tool.print) {
                    return None;
                }
                Some(Tool {
                    id: tool.print,
                    slot,
                    price: tool.price,
                    action: if tool.remove {
                        ToolAction::Remove
                    } else {
                        ToolAction::Host
                    },
                    safe: tool.safe,
                    replace: tool.replace,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            target,
            source,
            safe: quote.safe,
            steal: quote.steal.then_some(true),
            tools,
        })
    }

    #[cfg(test)]
    pub(super) fn record(v: &Value, entry: board_move::Pick<'_>) -> Option<Self> {
        let a = v["actions"]
            .as_array()?
            .iter()
            .find(|a| a["key"] == entry.key)?;
        let target = CopyRef::capture_wire(v, a["card"].as_str()?)?;
        let source = match entry.source {
            Some(s) => Some(CopyRef::capture_wire(v, s)?),
            None => None,
        };
        let q = &a["archives"];
        let tools = q["tools"]
            .as_array()?
            .iter()
            .map(|t| {
                let mut tool = t.clone();
                let uid = tool.as_object_mut()?.remove("uid")?;
                tool["slot"] = CopyRef::capture_wire(v, uid.as_str()?)?.slot.into();
                serde_json::from_value(tool).ok()
            })
            .collect::<Option<_>>()?;
        Some(Self {
            target,
            source,
            safe: q["safe"].as_bool()?,
            steal: q["steal"].as_bool(),
            tools,
        })
    }

    fn resolve(
        &self,
        game: &ManualMatch,
        v: &super::super::menu::Menu<'_>,
    ) -> Option<(String, ArchiveOffer, Option<String>)> {
        let g = game.trusted_game();
        if !self.target.slot.starts_with("archives.") || self.steal == Some(false) {
            return None;
        }
        let target = self.target.resolve(v)?;
        let source = match &self.source {
            Some(copy) => Some(copy.resolve(v)?),
            None => None,
        };
        let tools = self
            .tools
            .iter()
            .map(|t| {
                let card = v.location(&t.slot)?;
                let p = g
                    .rig
                    .iter()
                    .find(|p| p.faceup && p.id == t.id && card.uid == g.handle(p))?;
                Some(ArchiveTool {
                    source: p.uid,
                    print: t.id,
                    price: t.price,
                    replace: t.replace,
                    remove: matches!(t.action, ToolAction::Remove),
                    safe: t.safe,
                })
            })
            .collect::<Option<_>>()?;
        Some((
            target,
            ArchiveOffer {
                tools,
                safe: self.safe,
                steal: self.steal.unwrap_or(false),
            },
            source,
        ))
    }
}

pub(super) fn order(
    game: &ManualMatch,
    v: &super::super::menu::Menu<'_>,
    index: usize,
    picks: Vec<Pick>,
) -> Result<Plan> {
    let requests = picks
        .iter()
        .map(|p| p.resolve(game, v))
        .collect::<Option<_>>()
        .ok_or(UNAVAILABLE)?;
    Plan::archives(game, index, requests)
}

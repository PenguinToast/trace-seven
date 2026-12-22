//! The label, tappable price and inspection terms must quote the same
//! public counters. Ability identity never depends on the rendered text.
use super::*;
use trace7_cards::{Ability, Access as AccessCount, CorpEffect, Cost, RunnerEffect, Target};

fn pair(key: &str, first: &str, a: &Message, second: &str, b: &Message) -> Message {
    let mut fields = json!({"key":key});
    fields["args"][first] = a.fields.clone();
    fields["args"][second] = b.fields.clone();
    Message {
        text: key
            .replace(&format!("{{{first}}}"), &a.text)
            .replace(&format!("{{{second}}}"), &b.text),
        fields,
    }
}

fn terms(cost: Message, effect: Message, detail: Option<Message>, brief: bool) -> Value {
    let mut terms = json!({"cost":cost.fields,"effect":effect.fields});
    let badge = effect.text.clone();
    let mut action = if brief {
        effect.action("ability")
    } else {
        let label = if let Some(detail) = detail {
            terms["detail"] = detail.fields.clone();
            pair("{effect} · {detail}", "effect", &effect, "detail", &detail)
        } else {
            effect
        };
        pair("{cost} · {effect}", "cost", &cost, "effect", &label).action("ability")
    };
    action["pickVerb"] = badge.into();
    action["pickVerbMessage"] = terms["effect"].clone();
    action["terms"] = terms;
    action
}

fn verb(row: &mut Value, badge: Message) {
    row["pickVerb"] = badge.text.into();
    row["pickVerbMessage"] = badge.fields;
}

/// Shared by enabled and disabled modes. A label is never an action key.
pub fn ability_mode(ability: &Ability) -> Option<(&'static str, u8)> {
    ability.mode.map(|mode| (mode.id, mode.order))
}

pub(super) fn offer(g: &Game, ability: &Ability, p: &Piece) -> Value {
    let mut row = describe(g, ability, p);
    if let Some((mode, order)) = ability_mode(ability) {
        row["abilityMode"] = mode.into();
        row["abilityOrder"] = order.into();
    }
    row
}

fn describe(g: &Game, ability: &Ability, p: &Piece) -> Value {
    if matches!(ability.effects, [Effect::Runner(RunnerEffect::TopFromHeap)]) {
        let mut row = terms(
            nested("Remove {0} from the game", printed(p.id)),
            msg("Put a heap card on top of your stack"),
            None,
            false,
        );
        row["terms"]["cue"] = "remove".into();
        verb(&mut row, msg("To stack"));
        return row;
    }
    if matches!(ability.cost, Cost::Expend { .. }) {
        let mut row = nested("Expend {0} for 1 credit", printed(p.id)).action("expend");
        row["terms"] = ability_terms(ability, p.credits, p.virus);
        return row;
    }
    if let Cost::ClickCredits(cost) = ability.cost
        && let [
            Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::AdvanceLocal { base, bonus })),
        ] = ability.effects
    {
        let counters = *base + if g.installed_hq { 0 } else { *bonus };
        let mut row = terms(
            number("{0}₡", cost),
            number("Place {0} advancement counters", counters),
            Some(msg("Choose a card in this server’s root or protecting it.")),
            false,
        );
        row["clickCost"] = 1.into();
        row["creditCost"] = cost.into();
        return row;
    }
    let mut row = render(ability, p.credits, p.virus);
    if let Some(count) = row["breakCount"].as_u64()
        && let Some(r) = &g.run
        && let Some(ice) = r.ice
    {
        let eligible: Vec<_> = r
            .subs
            .iter()
            .enumerate()
            .filter_map(|(i, s)| (!s.broken && !s.fired).then_some(i))
            .collect();
        let cost = &row["terms"]["cost"];
        // These counter spends fund a single activation at a time.
        row["breakQuote"] = json!({
            "ice":g.uid(ice),"eligible":eligible,"boost":0,"price":0,
            "per":count, "max":count.min(eligible.len() as u64).min(run::break_limit(g,r) as u64),
            "otherCostMessage":cost, "otherCost":cost["key"],
        });
    }
    row
}

/// Reuse the same price and effect text for blocked abilities. No handle,
/// hidden state or executable choice is needed to inspect public counters.
pub fn ability_terms(ability: &Ability, credits: i16, viruses: i16) -> Value {
    if let Cost::Expend { clicks, credits } = ability.cost {
        let effect = match ability.effects {
            [Effect::Corp(CorpEffect::AdvanceIce(3))] => {
                msg("Place 3 advancement counters on 1 installed piece of ice")
            }
            _ => return Value::Null,
        };
        let spend = nested("Spend {0}", number("{0}[click]", clicks));
        let reveal = pair(
            "{first} + {second}",
            "first",
            &number("{0}₡", credits),
            "second",
            &msg("Reveal and trash"),
        );
        let cost = pair("{first} + {second}", "first", &spend, "second", &reveal);
        return json!({"effect":effect.fields, "cost":cost.fields});
    }
    render(ability, credits, viruses)["terms"].take()
}

fn render(ability: &Ability, credits: i16, viruses: i16) -> Value {
    use Effect::*;
    if let Cost::ClickPower(n) = ability.cost {
        let cost = number("{0} power", n);
        let mut row = match ability.effects {
            [
                Corp(CorpEffect::Orders(trace7_cards::Orders::InstallFrom(
                    trace7_cards::Origin::Top(top),
                ))),
            ] => terms(
                cost,
                msg(&format!("Look at the top {top} cards of R&D")),
                Some(msg("You may install 1 of those cards")),
                false,
            ),
            [Gain(gain), rest @ ..] => terms(
                cost,
                number("Gain {0}₡", *gain),
                (!rest.is_empty())
                    .then(|| msg("Put an installed resource on top of the Runner’s stack.")),
                false,
            ),
            _ => return Value::Null,
        };
        row["clickCost"] = 1.into();
        return row;
    }
    let Cost::Click(n) = ability.cost else {
        if let Cost::ClickAndTrash(n) = ability.cost
            && let [Gain(credits), tag] = ability.effects
        {
            let spend = nested("Spend {0}", number("{0}[click]", n));
            let cost = pair(
                "{first} + {second}",
                "first",
                &spend,
                "second",
                &msg("Trash this card"),
            );
            let detail = if matches!(tag, Tag(_)) {
                "Take {0} tag"
            } else {
                "Remove {0} tag"
            };
            let mut row = terms(
                cost,
                number("Gain {0}₡", *credits),
                Some(number(detail, 1)),
                false,
            );
            if let Some(obj) = row.as_object_mut() {
                obj.remove("pickVerb");
                obj.remove("pickVerbMessage");
            }
            row["terms"]["creditGain"] = true.into();
            row["dynamic"] = "resource-action".into();
            return row;
        }
        return match ability.effects {
            [Runner(RunnerEffect::SearchProgram)] => {
                let Cost::TrashAndPay(n) = ability.cost else {
                    return Value::Null;
                };
                let mut row = terms(
                    number("Pay {0}₡ + trash", n),
                    msg("Install a program from your stack"),
                    Some(msg("Pay the program’s install cost.")),
                    false,
                );
                row["terms"]["cue"] = "install".into();
                verb(&mut row, msg("Install"));
                row
            }
            [Runner(RunnerEffect::Charge { .. })] => {
                let mut row = terms(msg("Trash"), msg("Charge an installed card"), None, false);
                row["terms"]["cue"] = "charge".into();
                verb(&mut row, msg("Charge"));
                row
            }
            [Runner(RunnerEffect::Power(n))] => {
                let Cost::Pay(fee) = ability.cost else {
                    return Value::Null;
                };
                let mut row = terms(
                    number("Pay {0}₡", fee),
                    number("Place {0} power counter", *n),
                    None,
                    false,
                );
                row["quickAbility"] = json!({"repeat":true,"cost":fee});
                verb(&mut row, number("+{0} power", *n));
                row
            }
            [Draw(n)] if matches!(ability.cost, Cost::TrashAndPay(0)) => {
                let mut row = terms(msg("Trash"), number("Draw {0} cards", *n), None, false);
                row["terms"]["cue"] = "draw".into();
                row
            }
            [Corp(CorpEffect::Campaign(trace7_cards::CampaignEffect::Swap))] => {
                let mut row = terms(
                    msg("1 agenda counter"),
                    msg(
                        "Swap 1 card from HQ with 1 card in the root of or protecting the attacked server",
                    ),
                    Some(msg("The Runner may jack out")),
                    false,
                );
                row["terms"]["cue"] = "move".into();
                verb(&mut row, msg("Swap"));
                row
            }
            [Corp(CorpEffect::RemoveTagAndEndRun)] => {
                terms(number("Remove {0} tag", 1), msg("End the run"), None, false)
            }
            [Corp(CorpEffect::Recycle(count))] => {
                let mut row = terms(
                    msg("Remove from game"),
                    number("Shuffle up to {0} from Archives into R&D", *count),
                    None,
                    false,
                );
                row["terms"]["cue"] = "remove".into();
                verb(&mut row, msg("Remove"));
                row
            }
            [WeakenIce(change)] if matches!(ability.cost, Cost::TakeTags(1)) => {
                let mut row = msg("Take 1 tag to give the ice −2 strength").action("ability");
                let detail = msg("Once per turn").join(" · ", msg("Until this encounter ends"));
                row["terms"] = json!({"effect":number("Ice gets −{0} strength",*change).fields,"cost":msg("Take 1 tag").fields,"cue":"weaken","detail":detail.fields});
                row
            }
            [Runner(RunnerEffect::TrashEncounteredIce { maximum })] => {
                let Cost::TrashAndPay(n) = ability.cost else {
                    return Value::Null;
                };
                let cost = pair(
                    "{first} + {second}",
                    "first",
                    &number("Pay {0}₡", n),
                    "second",
                    &msg("trash this card"),
                );
                let mut row = terms(
                    cost,
                    msg("Trash the encountered ice"),
                    Some(number("Strength {0} or less", *maximum)),
                    false,
                );
                row["terms"]["cue"] = "trash".into();
                let fields = row.as_object_mut().unwrap();
                fields.remove("pickVerb");
                fields.remove("pickVerbMessage");
                row
            }
            [WeakenIce(change)] => {
                let cost = Message {
                    text: "1 virus counter".into(),
                    fields: json!({"key":"{n} virus counter","args":{"n":1}}),
                };
                let mut row = terms(
                    cost,
                    number("This ice gets −{0} strength this encounter", *change),
                    None,
                    false,
                );
                row["terms"]["cue"] = "weaken".into();
                row["quickAbility"] = json!({"repeat":true,"spend":{"type":"virus","count":1}});
                verb(&mut row, msg("Weaken"));
                row
            }
            [Runner(RunnerEffect::BreakHost(count))] => {
                let mut row = msg("Break 1 · spend a virus").action("ability");
                row["terms"] = json!({"effect":number("Break {0}",*count).fields,"cost":msg("1 virus").fields});
                row["breakCount"] = (*count).into();
                row
            }
            [Runner(RunnerEffect::BreakAny(count))] => {
                let mut row =
                    msg("Spend 2 power counters to break up to 2 subroutines").action("ability");
                row["terms"] = json!({"effect":number("Break up to {0}",*count).fields, "cost":msg("2 power").fields});
                row["breakCount"] = (*count).into();
                row
            }
            _ => msg("Ability").action("ability"),
        };
    };
    let cost = nested("Spend {0}", number("{0}[click]", n));
    let empty = || msg("Trashed when empty");
    let mut row = match ability.effects {
        [Gain(n)] => {
            let mut row = terms(cost, number("Gain {0}₡", *n), None, false);
            row["terms"]["creditGain"] = true.into();
            row
        }
        [Gain(n), Draw(cards)] => {
            let effect = Message {
                text: format!("Gain {n}₡, then draw {cards} cards"),
                fields: json!({"key":"Gain {0}₡, then draw {1} cards","args":{"0":n,"1":cards}}),
            };
            terms(cost, effect, None, true)
        }
        [Load(1), TakeAll] => {
            let mut row = terms(cost, msg("Load 1 and take all credits"), None, true);
            verb(&mut row, msg("Collect"));
            row
        }
        [Take(limit)] => {
            let mut row = terms(
                cost,
                number("Take {0}₡", credits.min(*limit)),
                Some(empty()),
                false,
            );
            row["terms"]["creditGain"] = true.into();
            row
        }
        [Load(amount)] => {
            let detail = msg("When your turn begins, take 1[credit] from this resource.");
            let mut row = terms(cost, number("Place {0}₡", *amount), Some(detail), false);
            row["terms"]["stores"] = "credit".into();
            row
        }
        [StartRun(run)] if run.target == Target::Archives => {
            let mut row = terms(
                cost,
                msg("Run Archives"),
                Some(msg(
                    "At Archives, may pay 1 stealth ₡ to switch to HQ or R&D",
                )),
                false,
            );
            row["terms"]["cue"] = "run".into();
            row["runTargets"] = json!(["archives"]);
            row
        }
        [StartRun(run)] if run.target == Target::Rd && run.extra_access == AccessCount::Virus => {
            let mut row = terms(cost, msg("Run R&D · extra access per virus"), None, true);
            verb(&mut row, msg("Run R&D"));
            row
        }
        [StartRun(run)] if run.target == Target::Rd && ability.once => {
            let mut row = terms(
                cost,
                msg("Run R&D"),
                Some(msg("Instead of breaching R&D, reveal 3 · Trash 1")),
                false,
            );
            row["terms"]["cue"] = "run".into();
            row
        }
        [StartRun(run)] if run.target == Target::UnrunCentral => {
            let detail = number("Take {0}₡ on success", credits.min(run.take_on_success))
                .join(" · ", empty());
            let mut row = terms(
                cost,
                msg("Run a central you haven’t run this turn"),
                Some(detail),
                false,
            );
            row["terms"]["cue"] = "run".into();
            verb(&mut row, msg("Run"));
            row
        }
        [Runner(RunnerEffect::CashInVirus(rate))] => {
            let price = pair(
                "{first} + {second}",
                "first",
                &cost,
                "second",
                &msg("Trash this card"),
            );
            let amount = i32::from(*rate) * i32::from(viruses);
            let mut row = terms(price, number("Gain {0}₡", amount), None, false);
            row["terms"]["creditGain"] = true.into();
            row["terms"]["boardPrice"] = json!({"trash":true,"clicks":n});
            row["quickAbility"] = json!({});
            row
        }
        _ => return msg("Ability").action("ability"),
    };
    if n == 1 && row["terms"]["boardPrice"].is_null() {
        row["singleClick"] = true.into();
    }
    row
}

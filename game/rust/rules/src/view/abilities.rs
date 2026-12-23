//! The same card quote supplies inspection terms and selectable actions.
//! Only this module needs to know how the client encodes them.
use super::*;
use trace7_cards::{
    Ability, Cost,
    ability::{Badge, Counters, Encounter, Label, Offer, Quick},
};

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

/// Shared by enabled and disabled modes. A label is never an action key.
pub fn ability_mode(ability: &Ability) -> Option<(&'static str, u8)> {
    let mode = ability.mode?;
    Some((mode.id?, mode.order))
}

fn plus(a: Message, b: Message) -> Message {
    pair("{first} + {second}", "first", &a, "second", &b)
}

fn clicks(n: u8) -> Message {
    nested("Spend {0}", number("{0}[click]", n))
}

fn price(cost: Cost) -> Message {
    match cost {
        Cost::Click(n) => clicks(n),
        Cost::Power(n) => number("{0} power", n),
        Cost::ClickVirus(n) => plus(clicks(1), price(Cost::Virus(n))),
        Cost::ClickPower(n) => {
            let key = if n == 1 {
                "{n} power counter"
            } else {
                "{n} power counters"
            };
            plus(clicks(1), counter(key, n))
        }
        Cost::ClickAgenda(n) => plus(clicks(1), price(Cost::Agenda(n))),
        Cost::ClickRemoveTag => plus(clicks(1), price(Cost::RemoveTag)),
        Cost::ClickThenPay(n) => plus(clicks(1), number("{0}₡", n)),
        Cost::ClickAndPay(n) => plus(clicks(1), number("Pay {0}₡", n)),
        Cost::Agenda(1) => counter("{n} agenda counter", 1),
        Cost::Agenda(n) => counter("{n} agenda counters", n),
        Cost::Advancement(n) => {
            let key = if n == 1 {
                "{n} advancement counter"
            } else {
                "{n} advancement counters"
            };
            nested("Spend {0}", counter(key, n))
        }
        Cost::ClickAndTrash(n) => plus(clicks(n), msg("Trash this card")),
        Cost::ClickAdvance(n) => {
            let key = if n == 1 {
                "{n} advancement counter"
            } else {
                "{n} advancement counters"
            };
            plus(clicks(1), counter(key, n))
        }
        Cost::TrashAndAdvance(0) => msg("Trash this card"),
        Cost::TrashAndAdvance(n) => {
            let key = if n == 1 {
                "{n} advancement counter"
            } else {
                "{n} advancement counters"
            };
            msg("Trash this card").join(" · ", counter(key, n))
        }
        Cost::Pay(n) => number("{0}₡", n),
        Cost::Stealth(n) => encounter::stealth(n),
        Cost::TakeTags(1) => msg("Take 1 tag"),
        Cost::TakeTags(n) => number("Take {0} tags", n),
        Cost::TrashAndPay(0) => msg("Trash this card"),
        Cost::TrashAndPay(n) => plus(number("Pay {0}₡", n), msg("trash this card")),
        Cost::RemoveTag => number("Remove {0} tag", 1),
        Cost::TrashTarget => msg("Trash"),
        Cost::Virus(n) => {
            let key = if n == 1 {
                "{n} virus counter"
            } else {
                "{n} virus counters"
            };
            counter(key, n)
        }
        Cost::RemoveSelf => msg("Remove from game"),
        Cost::ForfeitSelf => msg("Forfeit this agenda"),
        Cost::Expend { clicks: n, credits } => plus(
            clicks(n),
            plus(number("{0}₡", credits), msg("Reveal and trash")),
        ),
    }
}

fn counter(key: &str, n: u8) -> Message {
    Message {
        text: key.replace("{n}", &n.to_string()),
        fields: json!({"key":key,"args":{"n":n}}),
    }
}

struct Terms {
    cost: Message,
    effect: Message,
    detail: Option<Message>,
    quote: Offer,
}

impl Terms {
    fn new(ability: &Ability, print: PrintId, counters: Counters) -> Self {
        let quote = (ability.quote)(counters);
        let render = |text| Message::from_text(text, Some(print));
        let mut cost = quote
            .cost
            .map(render)
            .unwrap_or_else(|| price(ability.cost));
        if ability.requirement == Some(trace7_cards::ability::Requirement::ProgramTrade)
            && !counters.trashed_program
        {
            cost = plus(cost, msg("Trash a program"));
        }
        if matches!(ability.cost, Cost::ClickAdvance(_)) && quote.cost.is_some() {
            cost = plus(clicks(1), cost);
        }
        if let Some(extra) = ability.extra {
            let additional = render(extra.label);
            cost = match ability.cost {
                Cost::ClickAndTrash(n) => plus(clicks(n), plus(msg("Trash this card"), additional)),
                _ => plus(cost, additional),
            };
        }
        if matches!(quote.quick, Some(Quick::Trash))
            && !matches!(ability.cost, Cost::ClickAndTrash(_))
        {
            cost = plus(cost, msg("Trash this card"));
        } else if matches!(quote.quick, Some(Quick::TrashAndPay))
            && let Cost::TrashAndPay(n) = ability.cost
        {
            cost = plus(number("Pay {0}₡", n), msg("Trash this card"));
        }
        let detail = Message::from_parts(
            quote
                .detail
                .into_iter()
                .chain(quote.note.map(trace7_cards::ability::Text::Key)),
            print,
        );
        Self {
            cost,
            effect: render(quote.effect),
            detail,
            quote,
        }
    }

    fn fields(&self, cost: Cost) -> Value {
        let mut fields = json!({"effect":self.effect.fields,"cost":self.cost.fields});
        if let Some(detail) = &self.detail {
            fields["detail"] = detail.fields.clone();
        }
        if let Some(cue) = self.quote.cue {
            fields["cue"] = cue.into();
        }
        if let Some(counter) = self.quote.stores {
            fields["stores"] = counter.into();
        }
        if self.quote.credit_gain {
            fields["creditGain"] = true.into();
        }
        if let (Some(Quick::Spend), Cost::ClickPower(n)) = (self.quote.quick, cost) {
            fields["boardPrice"] = json!({"counter":{"count":n,"type":"power"},"clicks":1});
        }
        if let (Some(Quick::Spend), Cost::ClickVirus(n)) = (self.quote.quick, cost) {
            fields["boardPrice"] = json!({"counter":{"count":n,"type":"virus"},"clicks":1});
        }
        if matches!(self.quote.quick, Some(Quick::SpendForCredits)) {
            let payment = match cost {
                Cost::Power(n) => Some(("power", n)),
                Cost::Virus(n) => Some(("virus", n)),
                _ => None,
            };
            if let Some((kind, n)) = payment {
                fields["boardPrice"] = json!({"counter":{"count":n,"type":kind}});
            }
        }
        if let (Cost::Pay(n), Some(Quick::Pay)) = (cost, self.quote.quick) {
            fields["boardPrice"] = json!({"credits":n});
        }
        if matches!(self.quote.quick, Some(Quick::Forfeit)) {
            fields["boardPrice"] = json!({"forfeit":true,"clicks":cost.clicks()});
        } else if matches!(self.quote.quick, Some(Quick::Trash)) {
            fields["boardPrice"] = json!({"trash":true,"clicks":cost.clicks()});
        } else if matches!(self.quote.quick, Some(Quick::TrashAndPay))
            && let Cost::TrashAndPay(n) = cost
        {
            fields["boardPrice"] = json!({"trash":true,"credits":n});
        }
        fields
    }

    fn row(self, ability: &Ability, print: PrintId) -> (Value, String) {
        let terms = self.fields(ability.cost);
        let badge = match self.quote.badge {
            Badge::Hidden => None,
            Badge::Verb(text) => Some(Message::from_text(text, Some(print))),
            Badge::Effect => Some(Message {
                text: self.effect.text.clone(),
                fields: terms["effect"].clone(),
            }),
        };
        let label = match self.quote.label {
            _ if print.card().kind == trace7_catalog::Kind::Agenda
                && matches!(ability.cost, Cost::Expend { .. }) =>
            {
                let Cost::Expend { credits, .. } = ability.cost else {
                    unreachable!()
                };
                nested("Reveal and trash {0}", printed(print)).join(" · ", number("{0}₡", credits))
            }
            Label::Custom(text) => Message::from_text(text, Some(print)),
            Label::Brief => self.effect,
            Label::Full => {
                let effect = if let Some(detail) = self.detail {
                    pair(
                        "{effect} · {detail}",
                        "effect",
                        &self.effect,
                        "detail",
                        &detail,
                    )
                } else {
                    self.effect
                };
                pair("{cost} · {effect}", "cost", &self.cost, "effect", &effect)
            }
        };
        let mut row = label.action("ability");
        if let Some(badge) = badge {
            row["pickVerb"] = badge.text.into();
            row["pickVerbMessage"] = badge.fields;
        }
        if let Some(dynamic) = self.quote.dynamic {
            row["dynamic"] = dynamic.into();
        }
        match ability.cost {
            Cost::Pay(amount) | Cost::Stealth(amount) if amount > 0 => {
                row["creditCost"] = amount.into()
            }
            Cost::Click(1) if ability.single_click && terms.get("boardPrice").is_none() => {
                row["singleClick"] = true.into()
            }
            Cost::ClickPower(_) if print.card().kind == Kind::Identity => {
                row["clickCost"] = 1.into()
            }
            _ => (),
        }
        match (self.quote.quick, ability.cost) {
            (Some(Quick::Clicks), Cost::Click(n)) => {
                row["clickCost"] = n.into();
                row["quickAbility"] = json!({});
            }
            (Some(Quick::Pay), Cost::Pay(_)) => row["quickAbility"] = json!({"repeat":true}),
            (Some(Quick::SpendForCredits), _) => {
                row["quickAbility"] = json!({"repeat":true,"spend":terms["boardPrice"]["counter"]});
            }
            (Some(Quick::Spend), Cost::Virus(n)) => {
                row["quickAbility"] = json!({"repeat":true,"spend":{"type":"virus","count":n}})
            }
            (Some(Quick::Forfeit | Quick::Trash | Quick::TrashAndPay), _) => {
                row["quickAbility"] = json!({})
            }
            _ => (),
        }
        row["terms"] = terms;
        (row, self.cost.text)
    }
}

pub fn ability_terms(ability: &Ability, print: PrintId, counters: Counters) -> Value {
    Terms::new(ability, print, counters).fields(ability.cost)
}

pub(super) fn offer(g: &Game, ability: &Ability, p: &Piece) -> Value {
    let counters = g.ability_counters(p);
    let (mut row, price) = Terms::new(ability, p.id, counters).row(ability, p.id);
    if let Some(mode) = ability.mode {
        if let Some(name) = mode.id {
            row["abilityMode"] = name.into();
        }
        row["abilityOrder"] = mode.order.into();
    }
    if let Some(Encounter::Break { count, .. } | Encounter::Interface(count)) = ability.encounter()
        && let Some(r) = &g.run
        && let Some(ice) = r.ice
    {
        let mut count = usize::from(count);
        let mut credits = 0;
        if let Cost::Stealth(n) = ability.cost {
            count = count
                .min(g.break_limits(p.uid).total)
                .min(r.subs.iter().filter(|s| !s.broken && !s.fired).count());
            let effect = number(
                if count == 1 {
                    "Break {0}"
                } else {
                    "Break up to {0}"
                },
                count as i64,
            );
            let price = encounter::stealth(n);
            let terms = json!({"effect":effect.fields,"cost":price.fields});
            row = effect.join(" · ", price).action("ability");
            row["terms"] = terms;
            row["creditCost"] = n.into();
            credits = n;
        }
        row["breakCount"] = count.into();
        let cost = &row["terms"]["cost"];
        row["breakQuote"] = encounter::quote(
            g,
            r,
            p.uid,
            json!({
                "ice":g.uid(ice),"boost":0,"price":credits,"per":count,
                "otherCostMessage":cost, "otherCost":price,
            }),
            count,
        );
    }
    if matches!(ability.encounter(), Some(Encounter::Sweep)) {
        row["breakCount"] = 999.into();
    }
    row
}

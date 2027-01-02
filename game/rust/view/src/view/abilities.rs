//! The same card quote supplies inspection terms and selectable actions.
//! Only this module needs to know how the client encodes them.
use super::*;
use trace7_cards::{
    Ability, Cost,
    ability::{Badge, Counters, Encounter, Label, Offer, PumpOffer, Quick},
};

pub(super) fn pair(key: &str, first: &str, a: &Message, second: &str, b: &Message) -> Message {
    let mut fields = json!({"key":key});
    fields["args"][first] = a.fields.clone();
    fields["args"][second] = b.fields.clone();
    Message { fields }
}

/// Shared by enabled and disabled modes. A label is never an action key.
pub fn ability_mode(ability: &Ability) -> Option<(&'static str, Option<u8>)> {
    let mode = ability.mode?;
    Some((mode.id?, mode.order))
}

pub(super) fn plus(a: Message, b: Message) -> Message {
    let mut fields = json!({"key":"{first} + {second}"});
    fields["args"]["first"] = a.fields;
    fields["args"]["second"] = b.fields;
    Message { fields }
}

fn clicks(n: u8) -> Message {
    nested("Spend {0}", number("{0}[click]", n))
}

fn ability_price(ability: &Ability) -> Message {
    ability
        .break_click_loss()
        .map(super::behavior::click_loss)
        .unwrap_or_else(|| price(ability.cost))
}

fn price(cost: Cost) -> Message {
    match cost {
        Cost::SelectPayment => msg("Choose a card"),
        Cost::Click(n) => clicks(n),
        Cost::Power(n) => number("{0} power", n),
        Cost::ClickVirus(n) => plus(clicks(1), price(Cost::Virus(n))),
        Cost::ClickPowerAndTrash(n) => plus(
            clicks(1),
            plus(msg("Trash this card"), price(Cost::Power(n))),
        ),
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
        Cost::ClickAndAbilityPay(n) => plus(clicks(1), number("{0}₡", n)),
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
        Cost::TrashGrip => msg("Trash a card from the grip"),
        Cost::AnyInstalledVirus => price(Cost::Virus(1)),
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
        fields: json!({"key":key,"args":{"n":n}}),
    }
}

pub(super) fn row_cost(
    price: Option<i16>,
    extra: trace7_cards::ability::AdditionalCost,
) -> Message {
    let value = price.map_or_else(|| Value::from("X"), Value::from);
    use trace7_cards::ability::AdditionalCost;
    let other = match extra {
        AdditionalCost::OncePerRun => msg("once per run"),
        AdditionalCost::FlipHostedCopy => msg("flip one copy"),
        AdditionalCost::Power { count, .. } => counter(
            if count == 1 {
                "{n} power counter"
            } else {
                "{n} power counters"
            },
            count,
        ),
    };
    Message {
        fields: json!({"key":"{0}₡ + {1}","args":{"0":value, "1":other.fields}}),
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
            .unwrap_or_else(|| match ability.cost {
                Cost::SelectPayment
                    if matches!(
                        ability.effects(),
                        [trace7_cards::Effect::Corp(
                            trace7_cards::CorpEffect::Orders(trace7_cards::Orders::SpendToBoost)
                        )]
                    ) =>
                {
                    plus(
                        render(trace7_cards::ability::Text::Opaque("Pay {0}₡", "X")),
                        msg("trash this card"),
                    )
                }
                Cost::Power(n) if print.card().side == Side::Corp => nested(
                    "Spend {0}",
                    counter(
                        if n == 1 {
                            "{n} power counter"
                        } else {
                            "{n} power counters"
                        },
                        n,
                    ),
                ),
                Cost::Click(n) if quote.regain_clicks => {
                    nested("Spend and regain {0}", number("{0}[click]", n))
                }
                _ => ability_price(ability),
            });
        if ability.requirement == Some(trace7_cards::ability::Requirement::ProgramTrade)
            && !counters.trashed_program
        {
            cost = plus(cost, msg("Trash a program"));
        }
        // Public quotes describe the additional payment. Include the click
        // payment exactly once, even for actions with custom counter text.
        if let Some(trace7_cards::ability::Encounter::PerRow(extra)) = ability.encounter() {
            cost = row_cost(None, extra);
        }
        if quote.cost.is_some() {
            if let Some(n) = ability.cost.clicks().filter(|&n| n > 0) {
                cost = plus(clicks(n), cost);
            } else if let Cost::TrashAndAdvance(n @ 1..) = ability.cost {
                let key = if n == 1 {
                    "{n} advancement counter"
                } else {
                    "{n} advancement counters"
                };
                cost = plus(cost, counter(key, n));
            }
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
        if matches!(self.quote.quick, Some(Quick::SpendOnce)) {
            return json!({"effect":self.effect.fields});
        }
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
        match (self.quote.quick, cost) {
            (Some(Quick::TrashAndCounter), Cost::ClickVirus(n)) => {
                fields["boardPrice"] =
                    json!({"trash":true,"counter":{"count":n,"type":"virus"},"clicks":1})
            }
            (Some(Quick::TrashAndGrip), Cost::Click(n)) => {
                fields["boardPrice"] = json!({"trash":true,"grip":1,"clicks":n})
            }
            (Some(Quick::RemoveProgram), Cost::Click(n)) => {
                fields["boardPrice"] = json!({"remove":"program","clicks":n})
            }
            (Some(Quick::RezPrice), Cost::Click(n)) => {
                fields["boardPrice"] = json!({"credits":"X","clicks":n})
            }
            _ => (),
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
        if matches!(self.quote.quick, Some(Quick::Pay)) {
            match cost {
                Cost::Pay(n) => fields["boardPrice"] = json!({"credits":n}),
                Cost::ClickAndAbilityPay(n) => {
                    fields["boardPrice"] = json!({"credits":n,"clicks":1})
                }
                _ => (),
            }
        }
        if matches!(self.quote.quick, Some(Quick::RemoveSelf)) {
            fields["boardPrice"] = json!({"remove":"self","clicks":cost.clicks()});
        } else if matches!(self.quote.quick, Some(Quick::Forfeit)) {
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

    fn row(self, ability: &Ability, print: PrintId) -> Value {
        let terms = self.fields(ability.cost);
        let badge = match self.quote.badge {
            Badge::Hidden => None,
            Badge::Verb(text) => Some(Message::from_text(text, Some(print))),
            Badge::Effect => Some(self.effect.clone()),
        };
        let label = match self.quote.label {
            _ if print.card().kind == trace7_catalog::Kind::Agenda && ability.is_expend() => {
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
            row["pickVerbMessage"] = badge.fields;
        }
        if let Some(dynamic) = self.quote.dynamic {
            row["dynamic"] = dynamic.into();
        }
        match ability.cost {
            Cost::Pay(amount) | Cost::Stealth(amount)
                if self.quote.quote_credits
                    && amount > 0
                    && (print.card().side == Side::Runner || self.quote.cost.is_none()) =>
            {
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
        if self.quote.repeating_quick(ability.cost) {
            let mut quick = json!({"repeat":true});
            match (self.quote.quick, ability.cost) {
                (Some(Quick::SpendForCredits), _) => {
                    quick["spend"] = terms["boardPrice"]["counter"].clone()
                }
                (Some(Quick::Spend), Cost::Virus(n)) => {
                    quick["spend"] = json!({"type":"virus","count":n})
                }
                _ => {}
            }
            row["quickAbility"] = quick;
        } else {
            match (self.quote.quick, ability.cost) {
                (Some(Quick::Clicks), Cost::Click(n)) => {
                    row["clickCost"] = n.into();
                    row["quickAbility"] = json!({});
                }
                (Some(Quick::SpendOnce), Cost::Virus(n)) => {
                    row["quickAbility"] = json!({"spend":{"type":"virus","count":n}});
                    return row;
                }
                (Some(Quick::Pay), Cost::ClickAndAbilityPay(_))
                | (
                    Some(
                        Quick::RemoveSelf
                        | Quick::Forfeit
                        | Quick::Trash
                        | Quick::TrashAndPay
                        | Quick::RemoveProgram
                        | Quick::RezPrice
                        | Quick::TrashAndGrip
                        | Quick::TrashAndCounter,
                    ),
                    _,
                ) => row["quickAbility"] = json!({}),
                _ => (),
            }
        }
        row["terms"] = terms;
        row
    }
}

pub fn ability_terms(ability: &Ability, print: PrintId, counters: Counters) -> Value {
    Terms::new(ability, print, counters).fields(ability.cost)
}

fn pump_offer(g: &Game, p: &Piece, pump: PumpOffer, row: &mut Value) {
    row["dynamic"] = "pump".into();
    let terms = g.ability_pump_terms(p, pump);
    if encounter::secondary_boost(g, terms.priority) {
        row["secondary"] = true.into();
    }
    let Some(pump) = terms.grip else { return };
    row["gripPump"] = pump.amount.into();
    if let Some(q) = pump.combo {
        row["gripBreak"] = q.selection.attach(
            json!({"ice":g.uid(q.ice),"boost":0, "per":q.selection.wire_capacity(),"cards":q.cards}),
        );
    }
}

/// Hosts that publish their targets also publish the exact install price
/// when there is only one choice. Private, facedown holdings never enter it.
fn equipment_offer(g: &Game, p: &Piece, activation: i16, once: bool) -> Value {
    let mut choices = crate::runner::holding::install_offers(g, p, activation);
    let Some((card, price)) = choices.next() else {
        let effect = number("Pay {0}₡", activation);
        let warning = msg("No card can be installed now");
        let mut row = number("Pay {0}₡", activation)
            .join(" · ", msg("No card can be installed now"))
            .action("ability");
        row["terms"] = json!({"effect":effect.fields,"detail":warning.fields});
        return row;
    };
    let only = choices.next().is_none();
    let effect = if only {
        nested("Install {0}", printed(card.id))
    } else {
        msg("Install a hosted card")
    };
    let install = if only {
        number("{0}₡", price)
    } else {
        msg("install cost")
    };
    let cost = if activation > 0 {
        Message {
            fields: json!({"key":"{0}₡ + {1}","args":{"0":activation,"1":install.fields}}),
        }
    } else {
        install
    };
    let mut fields = json!({"effect":effect.fields,"cue":"install","cost":cost.fields});
    let mut label = effect.join(" · ", cost);
    if once {
        label = label.join(" · ", msg("once per turn"));
        fields["detail"] = msg("Once per turn").fields;
    } else if only {
        fields["cost"] = number("Pay {0}₡ total", activation + price).fields;
        fields["detail"] = json!({"key":"{0}₡ to use the ability + {1}₡ to install.","args":{"0":activation,"1":price}});
    }
    let mut row = label.action("ability");
    if once {
        row["quickAbility"] = json!({"badge":"Install","badgeMessage":msg("Install").fields});
    }
    row["terms"] = fields;
    row
}

pub(super) fn offer(
    g: &Game,
    ability: &Ability,
    p: &Piece,
    single: bool,
    action: &crate::terms::ActionTerms,
) -> Value {
    use super::encounter::BreakQuote;
    let selection = action.breaks.as_ref();
    let counters = g.ability_counters(p);
    let mut terms = Terms::new(ability, p.id, counters);
    if let Some(discount) = ability.release_discount()
        && !crate::runner::holding::can_release(g, p.uid, discount)
    {
        let effect = msg("Trash this card");
        let detail = msg("No card can be installed now");
        let mut row =
            pair("{effect} · {detail}", "effect", &effect, "detail", &detail).action("ability");
        row["terms"] = json!({"effect":effect.fields,"detail":detail.fields});
        return row;
    }
    if matches!(ability.encounter(), Some(Encounter::Infect(_)))
        && let Some(ice) = g
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| g.piece(uid))
            .filter(|p| p.rezzed)
    {
        terms.effect = terms.effect.join(" · ", printed(ice.id));
    }
    let offer = terms.quote;
    let mut row = terms.row(ability, p.id);
    use trace7_cards::ability::Requirement;
    if let Cost::Pay(n) = ability.cost
        && matches!(ability.requirement, Some(Requirement::InstallHeld { .. }))
    {
        row = equipment_offer(g, p, n, ability.once);
    }
    if let Some(detail) = action
        .boost_duration
        .and_then(encounter::boost_detail)
        .map(msg)
    {
        row["terms"]["detail"] = detail.fields.clone();
        let label = Message {
            fields: row["labelMessage"].take(),
        }
        .join(" · ", detail);
        row["labelMessage"] = label.fields;
    }
    if let Some(pump) = ability.pump {
        pump_offer(g, p, pump, &mut row);
    }
    // A counter shortcut promises a single printed action with a local spend.
    // Shared virus pools require payment review even if this copy can pay alone.
    if matches!(ability.cost, Cost::Virus(_) | Cost::ClickVirus(_))
        && counters.viruses > counters.physical_viruses
    {
        row.as_object_mut().unwrap().remove("quickAbility");
    } else if single
        && matches!(offer.quick, Some(Quick::Spend))
        && matches!(ability.cost, Cost::ClickPower(_) | Cost::ClickVirus(_))
    {
        row["quickAbility"] = json!({});
    }
    if let Some(mode) = ability.mode {
        if let Some(name) = mode.id {
            row["abilityMode"] = name.into();
        }
        if let Some(order) = mode.order {
            row["abilityOrder"] = order.into();
        }
    }
    if let Some(selection) = selection
        && let Some(ice) = selection.ice
    {
        let count = selection.per_activation();
        let payment = selection.rate.ability.unwrap_or(ability.cost);
        if matches!(ability.encounter(), Some(Encounter::BreakType { .. })) {
            let effect = number(
                if count == 1 {
                    "Break {0}"
                } else {
                    "Break up to {0}"
                },
                count as i64,
            );
            let cost = ability_price(ability);
            let terms = json!({"effect":effect.fields,"cost":cost.fields});
            row = effect.join(" · ", cost).action("ability");
            row["terms"] = terms;
            if let Cost::Pay(n) = payment {
                row["creditCost"] = n.into();
            }
        }
        if let Cost::TrashAndPay(n) = payment
            && n > 0
            && matches!(ability.encounter(), Some(Encounter::Interface(_)))
        {
            let effect = Message {
                fields: row["terms"]["effect"].clone(),
            };
            let cost = Message {
                fields: json!({"key":"{0}₡ + {1}", "args":{"0":n,"1":row["terms"]["cost"]}}),
            };
            row["terms"]["cost"] = cost.fields.clone();
            row["labelMessage"] = effect.join(" · ", cost).fields;
            row["creditCost"] = n.into();
        }
        if let Cost::Stealth(n) = payment {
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
        }
        row["breakCount"] = count.into();
        if selection.rate.payment.counter().is_some() {
            row["breakQuote"] = selection.attach(json!({
                "ice":g.uid(ice),"boost":0,"per":selection.wire_capacity(),
            }));
            return row;
        }
        let cost = &row["terms"]["cost"];
        row["breakQuote"] = selection.attach(json!({
            "ice":g.uid(ice),"boost":0,"per":count,
            "otherCostMessage":cost,
        }));
    }
    if matches!(ability.encounter(), Some(Encounter::Sweep)) {
        if let Cost::Stealth(n) = g.break_ability_cost(ability) {
            let cost = encounter::stealth(n);
            let effect = Message {
                fields: row["terms"]["effect"].clone(),
            };
            row["terms"]["cost"] = cost.fields.clone();
            row["labelMessage"] = effect.join(" · ", cost).fields;
            row["creditCost"] = n.into();
        }
        row["breakCount"] = g
            .run
            .as_ref()
            .map_or(0, |r| r.subs.len())
            .max(encounter::ANY_NUMBER)
            .into();
    }
    row
}

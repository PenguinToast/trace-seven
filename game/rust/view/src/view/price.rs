//! Use the public parts of the actual payment for both available actions and
//! shortfalls. Identical prints share a line, opposite signs stay separate.
use super::*;
use crate::terms::PriceQuote;

pub fn price_explanation(
    quote: &PriceQuote,
    target: Uid,
    shortfall: Option<Value>,
) -> Option<Value> {
    let mut groups = Vec::<(Option<PrintId>, i16)>::new();
    for (print, amount) in quote.explanation(target) {
        if let Some((_, total)) = groups
            .iter_mut()
            .find(|(p, n)| *p == print && n.signum() == amount.signum())
        {
            *total += amount;
        } else {
            groups.push((print, amount))
        }
    }
    let label = |id: Option<PrintId>| id.map(printed).unwrap_or_else(|| msg("Card ability"));
    let payment = |n: i16| number("{0}₡", i64::from(n).abs());
    let reason = shortfall.map(|fields| Message { fields });
    if let [(id, n)] = groups.as_slice() {
        let reason = reason.unwrap_or_else(|| nested("Additional cost · {0}", payment(*n)));
        return Some(label(*id).join("\n", reason).fields);
    }
    groups
        .into_iter()
        .map(|(id, n)| label(id).join(if n < 0 { " −" } else { " +" }, payment(n)))
        .chain(reason)
        .reduce(|a, b| a.join("\n", b))
        .map(|m| m.fields)
}

/// Additional card payments have the same sources in the quote and in
/// an unavailable action. Never include the selected private hand cards.
pub fn hq_explanation(
    cost: &crate::terms::HandCost,
    target: Uid,
    reason: Option<Value>,
) -> Option<Value> {
    let mut count = 0;
    let names = cost
        .parts
        .iter()
        .filter(|(p, _)| p.uid != target)
        .map(|(p, n)| {
            count += usize::from(*n);
            printed(p.print)
        })
        .reduce(|a, b| a.join(" + ", b));
    let names = names?;
    let detail = reason
        .map(|fields| Message { fields })
        .unwrap_or_else(|| number("Trash {0} from HQ", count as i64));
    Some(names.join("\n", detail).fields)
}

/// The minimum legal payment is shared by the disabled offer and the
/// Corp's private priority prompt. Other seats cannot learn the ice cost.
pub fn rez_shortfall(g: &Game, target: &Piece, quote: &PriceQuote, minimum: i16) -> Option<Value> {
    let short = i64::from(minimum) - i64::from(g.rez_funds(target.uid));
    if short <= 0 {
        return None;
    }
    let key = if matches!(
        definition(target.id).and_then(|d| d.rez_cost),
        Some(trace7_cards::rez::Cost::Forfeit {
            discount: Some(_),
            ..
        })
    ) {
        "Rezzing costs at least {0}₡. You’re {1}₡ short."
    } else {
        "Rezzing costs {0}₡. You’re {1}₡ short."
    };
    let reason = json!({"key":key,"args":{"0":minimum,"1":short}});
    price_explanation(quote, target.uid, Some(reason))
}

pub fn approach_hint(g: &Game, seat: Side, menu: &[Action]) -> Option<Value> {
    if seat != Side::Corp
        || seat != g.side
        || g.phase != Phase::Run
        || g.funding.is_some()
        || g.prevention.is_some()
    {
        return None;
    }
    let r = g.run.as_ref()?;
    if r.phase != run::Window::ApproachIce {
        return None;
    }
    let ice = g.server(&r.server)?.ice.get(r.position.checked_sub(1)?)?;
    if ice.rezzed
        || r.ice != Some(ice.uid)
        || menu
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==ice.uid))
    {
        return None;
    }
    let quote = g.rez_quote(ice)?;
    let minimum = g.rez_minimum_for(ice, quote.paid).ok()?;
    rez_shortfall(g, ice, &quote, minimum)
}

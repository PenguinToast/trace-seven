type Plan = {
  diff: number; left: number; max: number; money: number; pump: number; pumpCost: number
  breaks: number; breakCost: number; canTarget: boolean
  counterCost?: number; counters?: number; boostStrength?: number; boostBalance?: number
  gripPump?: number; hand: number
}
type Offers = {
  grip?: { cards: number; charges: number }
  quick?: { times: number; spend: number; affordable: number; boostCounters?: number; total?: number }
}

export function planBreak(plan: Plan): Offers {
  const { diff, left, max, money, pump, pumpCost, breaks, breakCost, counterCost, boostStrength, gripPump } = plan
  const charges = counterCost ? Math.floor((plan.counters ?? 0) / counterCost) : Infinity
  const offers: Offers = {}
  if (!charges || !breaks) return offers
  if (gripPump && diff > 0) {
    const cards = Math.ceil(diff / gripPump)
    if (cards <= plan.hand) offers.grip = { cards, charges }
  }
  if (!plan.canTarget) return offers
  const boostCounters = boostStrength && diff > 0 && !pump ? Math.ceil(diff / boostStrength) : undefined
  if (boostCounters && (plan.boostBalance ?? 0) < boostCounters) return offers
  const times = diff <= 0 || boostCounters ? 0 : pump <= 0 ? Infinity : Math.ceil(diff / pump)
  const spend = times * pumpCost
  if (!Number.isFinite(times) || money < spend + breakCost) return offers
  const affordable = Math.min(charges, breakCost ? Math.floor((money - spend) / breakCost) : left)
  const total = spend + Math.ceil(left / breaks) * breakCost
  offers.quick = { times, spend, affordable, boostCounters }
  if (left <= max && left <= affordable * breaks && money >= total) offers.quick.total = total
  return offers
}

type Activation = {
  quotedCount: number; quotedPrice: number; count?: number; price?: number
  counter?: number; taxed?: boolean; pending: number
}

// A saved plan can resume only the selected interface. A price or batch
// change cancels the next activation before the player spends anything.
export function authorizedBatch(activation: Activation) {
  const { quotedCount, quotedPrice, count, price, counter, taxed, pending } = activation
  const batch = Math.min(quotedCount, pending)
  const valid = counter === undefined ? count === quotedCount && price === quotedPrice
    : counter === quotedCount && count !== undefined && count >= batch &&
      (taxed === undefined || (!taxed && price === quotedPrice))
  return valid ? batch : 0
}

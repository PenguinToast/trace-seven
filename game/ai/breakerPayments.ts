import { cardHints } from '../registry.ts'
import type { Face, Server } from '../types.ts'
import { suppressesHosted } from './breakDiscounts.ts'
import type { Context } from './context.ts'
import { breakCost, breaksNeeded } from './encounters.ts'
import { breakerFunds } from './runEconomy.ts'

// A quote that matches an installed breaker can use its restricted
// funding. Other payments, including an ice's own toll, cannot.
export function fundBreak(x: Context, ice: Face, s: Server, via: string, price: number, bank: number, taxed?: Set<string>) {
  const local = ice.hosted && !suppressesHosted(ice) ? breakerFunds(x.v, ice) : 0
  if ((!bank && !local && !taxed) || !Number.isFinite(price) || !breaksNeeded(ice, s, x.v)) return
  let payment: { pool: number; used: number; uid: string; loss: number } | undefined
  for (const b of x.breakers) {
    if (breakCost(x, b, ice, s, via) !== price) continue
    const fee = taxed && !taxed.has(b.uid) ? cardHints[b.id!]?.successfulBreakLoss ?? 0 : 0
    if (payment && payment.loss <= fee) continue
    const net = Math.max(0, price - local), used = Math.min(bank, net)
    payment = { pool: net - used, used, uid: b.uid, loss: fee }
  }
  return payment
}

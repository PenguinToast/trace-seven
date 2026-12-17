import { cards } from '../../catalog.ts'
import type { Context } from '../context.ts'
import { classes, supports } from '../encounters.ts'
import { programFits, programPrice } from '../runner/programs.ts'
import { counters } from '../shared.ts'
import { projectedAccesses } from '../../engine/accessHints.ts'
import { cardHints } from '../../registry.ts'
import type { Server, View } from '../../types.ts'
import { contestBank } from '../runEconomy.ts'

export const extraCosts = Object.keys(cardHints).filter(id => cardHints[id]?.stealCost)

export function installClicks(x: Context, id: string) {
  const { identity } = x.v.runner
  return identity.id === 'arissana_rocha_nahu_street_artist' && !identity.suppressed &&
    cards[id].type === 'program' ? 0 : 1
}

// The tutor is one possible grip card. Its target must still be
// possible in the stack. The first-install discount is already
// spent, and trashing the tutor frees its memory for the breaker.
export function* stackBreakers(x: Context, id: string) {
  const o = x.opponent, fee = cardHints[id]?.stackSearchCost
  if (fee === undefined || !o?.list || !x.v.runner.deck || !programFits(x.v, id)) return
  const cost = programPrice(x.v, id) + fee
  for (const target in o.list) {
    if (!classes[target] || cardHints[target]?.stackSearchCost !== undefined ||
        o.possible(target) <= (o.held?.filter(t => t === target).length ?? 0)) continue
    yield { target, total: cost + (cards[target].cost ?? 0) }
  }
}

// Stress each later window with setup clicks before the attack turn.
// Use unknown grip slots. A real install, successful run or spent tool
// replaces this scenario on the next menu.
export function preparedRunner(x: Context, turns: number) {
  if (!turns) return x
  const r = x.v.runner
  const draws = Math.min(2 * turns, r.deck, Math.max(0, r.handSize - r.hand.length))
  const runner = { ...r, credits: r.credits + 2 * turns, deck: r.deck - draws,
    hand: r.hand.concat(Array.from({ length: draws }, () => ({ uid: '' }))) }
  return { ...x, v: { ...x.v, runner } }
}

export function nextTurn(v: View) {
  const { runner } = v
  const rig = v.rig.filter(f => !f.suppressed && !f.facedown)
  const clicks = 4 + rig.reduce((n, f) => n + (cardHints[f.id!]?.extraClicks?.clicks ?? 0), 0)
  const bank = Array.from({ length: clicks }, (_, spare) => contestBank(v, spare))
  const fresh = { ...v, runner: { ...runner, identity: { ...runner.identity, turnLimits: undefined } },
    rig: rig.map(f => f.turnLimits ? { ...f, turnLimits: undefined } : f) }
  function accessWidth(site: Server, base: number, via: string, credits: number, repeat = false, split?: { once: boolean; power: number }) {
    return projectedAccesses(fresh, site, cardHints, base + (split?.power ?? 0), {
      via, credits, usable(id) {
        if (split && id === 'the_twinning') return false
        const hint = cardHints[id]?.access
        const limited = hint?.once || hint?.cost || typeof hint?.cards === 'object'
        return !limited || (!repeat && (split?.once !== false || !!hint?.server))
      },
    })
  }
  return { rig, clicks, bank, accessWidth }
}

// HQ samples without replacement within a breach. At the next breach
// all retained cards can be seen again. Track the distribution of unique
// positions, so two small agendas can win without counting either twice.
export function hqSample(size: number, first: number, repeat: number, runs: number, power: number) {
  let mass: number[] = []
  mass[Math.min(size, first)] = 1
  for (let i = 1; i < runs && mass[size] !== 1; i++) {
    const extra = Math.min(2, power)
    power -= extra
    for (let j = 0; j < Math.min(size, repeat + extra); j++) {
      const next: number[] = []
      mass.forEach((p, k) => {
        const fresh = p * (size - k) / (size - j)
        if (fresh) next[k + 1] = (next[k + 1] ?? 0) + fresh
        if (fresh < p) next[k] = (next[k] ?? 0) + p - fresh
      })
      mass = next
    }
  }
  return mass
}

// Make room by giving up recurring income or a breaker that does
// nothing on this route. Keep access programs and their counters.
export function makeRoom(x: Context, site: Server, id: string) {
  if (programFits(x.v, id)) return x
  const { rig, runner } = x.v
  const need = (cards[id].memory ?? 0) + (runner.memory ?? 0) - (runner.maxMemory ?? 4)
  const spare = rig.find(f => (cards[f.id!]?.memory ?? 0) >= need &&
    (f.id === 'cezve' || (classes[f.id!] && !site.ice.some(ice => supports(f.id!, ice)))))
  if (!spare) return
  return { ...x, breakers: x.breakers.filter(f => f !== spare),
    v: { ...x.v, rig: rig.filter(f => f !== spare) } }
}

// Baker passes Archives ice and then approaches the destination's root.
// Reserve the mandatory stealth payment before pricing either defense.
export function bakerRoute(x: Context, target: Server) {
  const { v } = x
  const install = !v.rig.some(f => f.id === 'baker' && !f.suppressed && !f.facedown)
  if (install && (!v.runner.hand.length || !x.opponent?.possible('baker'))) return
  const archives = v.servers.find(s => s.id === 'archives')
  if (!archives) return
  const site = { ...archives, root: target.root }
  const setup = install ? makeRoom(x, site, 'baker') : x
  if (!setup) return
  let paid = false
  const rig = setup.v.rig.map(f => {
    if (f.facedown || f.suppressed || !cards[f.id!]?.subtypes.includes('stealth')) return f
    let credit = f.id === 'mantle' ? 1 : counters(f, 'credit') + Number(f.id === 'trickster_taka')
    if (!paid && credit) {
      paid = true
      credit--
    }
    return { ...f, counters: { ...f.counters, credit } }
  })
  if (paid) return { site, install, setup: { ...setup, v: { ...setup.v, rig } } }
}

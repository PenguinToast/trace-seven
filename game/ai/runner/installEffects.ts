import { cards } from '../../catalog.ts'
import { breakerRates, cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { activeBreakers, baseIceStrength, classes } from '../encounters.ts'
import type { InstallChoice } from '../shared.ts'
import { freshProgram } from './freshProgram.ts'
import { icePool } from './ice.ts'
import { hostOptions, projectHost } from './projectHost.ts'

export function routeTool(id: string, turn = false) {
  const h = cardHints[id]
  return !!(classes[id] || h?.markedBypass || h?.virus?.weakensIce || turn && (h?.passHost || h?.jackIncome) ||
    h?.discount?.kind === 'break' && h.discount.counter)
}

function hosted(id: string) {
  const h = cardHints[id]
  return !!h?.passHost || h?.virus?.weakensIce || h?.discount?.target === 'host' || breakerRates[id]?.target === 'hostServer'
}

export function bindsOnInstall(id: string) {
  const h = cardHints[id]
  return hosted(id) || h?.markedBypass || h?.onInstallStrengthCost ||
    breakerRates[id]?.target === 'chosenServer'
}

function bonuses(x: Context) {
  let run = 0, install = 0
  for (const f of x.v.rig) if (!f.facedown && !f.suppressed) {
    const h = cardHints[f.id!]
    run += h?.chooseBreakerStrength ?? 0
    install += h?.onInstallBreakerStrength ?? 0
  }
  return { run, install }
}

// Bind a strength before pricing any hidden layers. Prefer common matches
// across the server, including copies the Runner has actually seen.
function settings(x: Context, sites: Server[], base: number) {
  let pool: [string, number][] | undefined
  const { run, install } = bonuses(x)
  // Consider both this turn and a later turn, and whether this breaker
  // gets the run bonus. The route quote still has to assign the bonus.
  const gains = new Set([0, run, install, run + install])
  const targets = new Map([[0, 0]])
  for (const site of sites) for (const ice of site.ice) {
    const known = ice.id ?? ice.seenId
    if (!known && !pool) {
      const counts = x.opponent?.list && icePool(x)
      pool = counts ? [...counts] : []
      const total = pool.reduce((n, t) => n + t[1], 0)
      if (total) pool = pool.map(([id, count]) => [id, count / total])
    }
    for (const [id, weight] of known ? [[known, 1] as const] : pool!) {
      const need = baseIceStrength(x.v, ice.id ? ice : { ...ice, id }, site) - base
      for (const gain of gains) {
        const n = need - gain
        if (n >= 0) targets.set(n, (targets.get(n) ?? 0) + weight)
      }
    }
  }
  return [...targets].sort((a, b) => b[1] - a[1] || a[0] - b[0])
    .slice(0, 4).map(([power]) => ({ power }))
}

export function installOptions(x: Context, f: Face, site?: Server): (InstallChoice | undefined)[] {
  const h = cardHints[f.id!]
  const sites = site ? [site] : x.v.servers
  if (hosted(f.id!)) return hostOptions(x, f, site)
  if (h?.markedBypass) {
    const marks = sites.flatMap(s => s.ice.map(t => ({ card: t.uid })))
    return marks.length ? marks : [undefined]
  }
  if (h?.onInstallStrengthCost) return settings(x, sites, cards[f.id!].strength ?? 0)
  if (breakerRates[f.id!]?.target === 'chosenServer') return sites.map(s => ({ server: s.id }))
  return [undefined]
}

export function installExtra(f: Face, choice?: InstallChoice) {
  return (choice?.power ?? 0) * (cardHints[f.id!]?.onInstallStrengthCost ?? 0)
}

// Apply after paying any costs (including memory) and removing the card
// from its origin. 'turns' counts Runner turn starts *after* this install.
export function projectInstall(x: Context, f: Face, choice?: InstallChoice, turns = 0): Context {
  const id = f.id!, h = cardHints[id]
  let card = freshProgram(f, x.v)
  const install = !turns && cards[id].subtypes.includes('icebreaker') && bonuses(x).install
  if (install) x = { ...x, installBoost: { ...x.installBoost, [card.uid]: install } }
  if (hosted(id)) return choice?.card ? projectHost(x, card, choice, turns) : x
  if (choice?.power !== undefined && h?.onInstallStrengthCost) card = {
    ...card, counters: { ...card.counters, power: choice.power },
    strength: (cards[id].strength ?? 0) + choice.power,
  }
  const choices = choice?.card || choice?.server
    ? [...x.v.choices ?? [], { id, source: card.uid, ...choice, effect: '' }] : x.v.choices
  const v = { ...x.v, choices, rig: [...x.v.rig, card] }
  return { ...x, v, breakers: activeBreakers(v) }
}

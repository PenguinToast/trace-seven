import { scoreWindow } from './scoreWindow.ts'
import { icePool } from './ice.ts'
import { breakerRates, cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { drawOffers, matches } from '../dig.ts'
import { stealFee } from './targets.ts'
import { runnerTraits } from '../traits.ts'
import { drawOdds } from '../drawOdds.ts'
import { breakCost, classes, encounterInstallCost, firstEncounter, iceClicks, iceEffects, iceFee, subDanger, supports } from '../encounters.ts'
import { remainingDeck } from '../remaining.ts'
import { has, plan, remote, type Pick } from '../shared.ts'
import { coreCost } from './core.ts'
import { availableDraws } from './grinder.ts'
import { bindsOnInstall, routeTool } from './installEffects.ts'
import { installPrice, programFits } from './programs.ts'
import { opening, setup } from './setup.ts'
import { routeHorizon } from './routeHorizon.ts'

type Gap = { site: string; weight: number; expiry: number; cost: number; turn: number }
export type Answer = { id: string; held?: Face; cost: number; gaps: Gap[]; directed: boolean }

// Expected number of consequential layers a tool opens. Count marginal
// coverage, not a guaranteed breach: the other layers may still stop us.
// Weight a partial answer less on a deep server. A held answer already
// competes with a draw, even if the install won't be affordable until later.
function answers(x: Context, stack: Record<string, number>) {
  const { v } = x, r = v.runner
  const tools: Answer[] = []
  for (const id of new Set([...r.hand.map(t => t.id!), ...Object.keys(stack).filter(t => stack[t])])) {
    const h = cardHints[id]
    const directed = routeTool(id) && (!classes[id] || !!bindsOnInstall(id))
    if ((!routeTool(id) && h?.stackSearchCost === undefined) || (!directed && has(x.breakers, id)) || !programFits(v, id) || coreCost(id) ||
        h?.conditionalPlay || breakerRates[id]?.target === 'host') continue
    const held = r.hand.find(t => t.id === id)
    const offer = held && v.actions.find(a => a.kind === 'play' && a.card === held.uid && !a.secondary)
    const cost = offer?.installCost ?? offer?.creditCost ?? installPrice(v, id)
    if (offer?.playWarningMessage || held && !offer && cost <= r.credits) continue
    tools.push({ id, held, cost, gaps: [], directed })
  }
  if (!tools.length) return tools
  const searches = v.rig.filter(f => !f.suppressed && !f.facedown && cardHints[f.id!]?.stackSearchCost !== undefined)
  const pool = icePool(x)
  const total = [...pool.values()].reduce((a, b) => a + b, 0)
  for (const site of v.servers) {
    if (!site.ice.length || site.id === 'archives') continue
    const expiry = scoreWindow(x, site).ready
    const feeToSteal = stealFee(x, 0, site)
    const priority = (remote(site) ? 1.2 : 1) / Math.sqrt(site.ice.length)
    for (const layer of site.ice) {
      const known = layer.id ?? layer.seenId
      for (const [id, count] of known ? [[known, 1] as const] : pool) {
        const face = known && layer.id ? layer : { ...layer, id }
        const ice = layer === site.ice.at(-1) ? firstEncounter(x, face) : face
        const fee = layer.rezzed ? 0 : iceFee(x, face, site)
        const turn = Math.max(0, Math.ceil((fee - v.corp.credits) / 3))
        if (turn > 2 || x.breakers.some(b => supports(b.id!, ice) && Number.isFinite(breakCost(x, b, ice, site)))) continue
        const effects = iceEffects(ice, site, v)
        const danger = Math.max(0, ...effects.map(subDanger))
        if (danger < 9) continue
        const weight = priority * (known ? 1 : count / total) * (danger < 12 || iceClicks(ice) ? 0.45 : 1)
        if (searches.some(b => Number.isFinite(encounterInstallCost(x, b.id!, ice, site, 0)))) continue
        let held = Infinity
        for (const tool of tools) {
          // One strength or physical host cannot cover all possible
          // guards. Leave these choices to the bound route estimate.
          if (cardHints[tool.id]?.onInstallStrengthCost || breakerRates[tool.id]?.target === 'hostServer') continue
          const search = cardHints[tool.id]?.stackSearchCost !== undefined
          if (!search && !supports(tool.id, ice)) continue
          const b = { id: tool.id, uid: '' }
          const next = { ...x, v: { ...v, rig: [...v.rig, b] } }
          const cost = feeToSteal + (search ? encounterInstallCost(x, tool.id, ice, site, tool.cost) :
            tool.cost + breakCost(next, b, ice, site))
          if (!Number.isFinite(cost) || !tool.held && held <= cost) continue
          if (tool.held) held = Math.min(held, cost)
          tool.gaps.push({ site: site.id, weight, expiry, cost, turn })
        }
      }
    }
  }
  return tools.filter(t => t.gaps.length || t.directed)
}

// Project each offered first step once. Both the partial coverage
// estimate and the full-route estimate respect these legality gates.
function preparations(x: Context, options: Pick[], limit: number) {
  const start = opening(x), r = x.v.runner
  const fetches = drawOffers(x, 0).filter(d => d.tutor && !d.second)
  const moves = setup(x, true)
  for (const f of fetches) moves.push({ action: f.action, label: f.action.id!, step: s => ({
    ...s, clicks: s.clicks - f.clicks, credits: s.credits + f.credits,
    grip: s.grip + Number(f.action.kind === 'ability'),
  }) })
  const choices = []
  for (const move of moves) {
    const a = move.action
    const option = options.find(t => t.action === a)
    if (!a || !option || option.score < 0) continue
    const s = move.step(start)
    if (!s || s.credits < 0 || s.clicks < 0) continue
    const installed = s.installed[0]
    const filter = fetches.find(f => f.action === a)?.tutor
    const digging = s.drawn > 0
    if (digging ? s.drawn > limit || start.grip > r.handSize : !installed && !filter && s.credits <= start.credits) continue
    choices.push({ move, option, s, install: installed, tutor: filter })
  }
  return choices
}
export type Preparations = ReturnType<typeof preparations>

// Replan after each decision. For the rest of this turn and two future
// turns allocate spare clicks between draws and basic income, leaving
// one click to install and one to attack. No unseen income or draws
// from the opponent are treated as certain.
export function rigHorizon(x: Context, best: Pick, options: Pick[]) {
  const { v } = x, r = v.runner
  if (!x.hard || !x.opponent?.list || !r.clicks || best.score >= 9 || best.prize || best.sequence || r.tags ||
      !v.servers.some(s => s.ice.length && (remote(s) || s.ice.length >= 2 || s.ice.some(f => !f.rezzed)))) return best
  const pool = remainingDeck(v) ?? {}
  const tools = answers(x, pool)
  if (!tools.length && !v.servers.some(s => s.ice.length >= 2)) return best
  const start = opening(x)
  const limit = Math.min(r.deck, availableDraws(x))
  let pick = best
  const forced = v.rig.some(f => !f.suppressed && !f.facedown && runnerTraits.runFirst.has(f.id!))
  const choices = preparations(x, options, limit)
  for (const { move, option, s, install: installed, tutor: filter } of choices) {
    const digging = s.drawn > 0
    const candidates = tools.filter(t => {
      if (filter) return !t.held && matches(t.id, filter)
      if (digging) return !t.held
      if (installed) return t.held?.uid === installed
      return t.held && t.cost + 4 > r.credits
    })
    if (!candidates.length) continue
    for (let turn = 0; turn <= 2; turn++) {
      const spare = s.clicks + (forced ? 3 : 4) * turn - (installed ? 1 : 2)
      const extra = digging ? Math.min(4, limit - s.drawn, spare) : 0
      for (let draws = 0; draws <= extra && draws <= spare; draws++) {
        const bank = s.credits + spare - draws + (installed ? candidates[0].cost : 0)
        const hits = []
        for (const t of candidates) {
          let mass = 0, peak = 0, server: string | undefined
          const bound = breakerRates[t.id]?.target === 'chosenServer'
          const sites = installed || bound ? new Map<string, number>() : undefined
          for (const gap of t.gaps) {
            if (gap.turn > turn || gap.cost > bank) continue
            // The guard can protect later installs, but the current
            // prize can disappear before we get another action.
            const urgency = turn ? 1 - 0.5 * gap.expiry : 1 + gap.expiry
            const weight = urgency * gap.weight / (1 + 0.08 * gap.cost)
            mass += weight
            if (sites) {
              const total = (sites.get(gap.site) ?? 0) + weight
              sites.set(gap.site, total)
              if (total > peak) { peak = total; server = gap.site }
            }
          }
          if (mass > 0) hits.push({ needs: [t.id], server, value: Math.min(1, bound ? peak : mass) })
        }
        if (!hits.length) continue
        hits.sort((a, b) => b.value - a.value)
        const odds = digging ? drawOdds(pool, r.deck, s.drawn + draws, [], hits, 0) : undefined
        const value = (odds?.score ?? hits[0].value) / (1 + 0.18 * turn + 0.16 * draws)
        const gain = s.credits - start.credits
        // Compare a certain search and a speculative draw on the same
        // coverage scale. Keep a draw competitive once the bank can
        // support an install and next turn starts with a free choice.
        const score = digging ? Math.min(7.5, Math.max(option.score, r.credits >= 3 && !forced ? 3.5 : 0) + 6 * value) :
          filter ? Math.min(8.8, option.score + 6 * value) :
          installed ? Math.min(6, option.score + 2.8 * value) :
          Math.min(6.2, option.score + 1.5 * value * Math.min(2, gain))
        if (score <= pick.score) continue
        const id = hits[0].needs[0]
        const reason = filter ? 'Search for a useful card.' : digging ? 'Look for income or a missing icebreaker.' :
          installed ? 'Cover an ice type your rig is missing.' : 'Fund the next install or run with fewer clicks.'
        pick = { ...plan(score, reason), action: option.action, tutor: filter ? id : undefined,
          installChoice: installed && breakerRates[id]?.target === 'chosenServer' ? { server: hits[0].server } : undefined,
          sequence: [move.label, ...(draws ? ['draw ' + draws] : []), ...(digging ? ['if ' + id] : []),
            ...(spare > draws ? ['credit ' + (spare - draws)] : []), ...(!installed ? [id] : []), 'run'],
          nextTurn: turn > 0,
          coverage: { turn, server: hits[0].server, draws: s.drawn + draws, probability: odds?.probability ?? 1,
            tools: digging ? hits.map(h => h.needs[0]) : [id], bank },
        }
      }
    }
  }
  return routeHorizon(x, pick, tools, pool, limit, choices, forced ? 3 : 4)
}

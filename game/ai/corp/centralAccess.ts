import { cards } from '../../catalog.ts'
import { canPayHistoricalSteal, stealGrip } from '../historicalDamage.ts'
import { bakerRoute, breakerSearch, changesRoute, extraCosts, hqSample, installClicks, makeRoom, nextTurn, stackBreakers } from './accessBudget.ts'
import { deepDive, splitDanger } from './splitRuns.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes, supports } from '../encounters.ts'
import { gripChance } from '../opponent.ts'
import { publicRunCredits } from '../runEconomy.ts'
import { programPrice } from '../runner/programs.ts'
import { installedProgram, stealFee } from '../runner/targets.ts'
import { counters, isAgenda, stealValue, threat } from '../shared.ts'
import { agendaRisk } from './agendaRisk.ts'
import { scoringDefense, serverDefense } from './defense.ts'

type Pile = 'hq' | 'rd'
type Exposure = { distinct: number; hit: number; win: number }
const empty = (): Exposure => ({ distinct: 0, hit: 0, win: 0 })
const cache = new WeakMap<Context, Map<string, Exposure>>()
const metrics = ['distinct', 'hit', 'win'] as const

export { splitDanger }

// Each line can spend the Runner's whole turn. Compare the more
// dangerous line when moving cards or credits between servers.
export function centralDanger(x: Context) {
  return Math.max(centralExposure(x, 'hq').win, centralExposure(x, 'rd').win, splitDanger(x))
}

// A hosted tool or bypass applies to one ice. A breaker can work
// across the stack. Charge the setup price outside the repeated toll.
function tryTool(
  x: Context, site: Server, id: string,
  attack: (defense: ReturnType<typeof serverDefense>, id: string, setup: Context) => void,
) {
  const host = id === 'chromatophores' || id === 'physarum_entangler'
  const bypass = cardHints[id]?.bypassIce
  if (!host && !bypass && !(classes[id] && site.ice.some(f => supports(id, f)))) return
  const room = makeRoom(x, site, id)
  if (!room) return
  const tool = { uid: '', id, counters: { power: bypass ? 2 : 0 } }
  if (host) {
    for (const ice of site.ice) {
      const layer = { ...ice, iceTypes: undefined, hosted: [...ice.hosted ?? [], tool] }
      const changed = { ...site, ice: site.ice.map(f => f === ice ? layer : f) }
      attack(serverDefense(room, changed, x.v.corp.credits), id, room)
    }
  } else {
    const next = { ...room, breakers: bypass ? room.breakers : [...room.breakers, tool],
      v: { ...room.v, rig: [...room.v.rig, tool] } }
    if (bypass) for (const ice of site.ice)
      attack(serverDefense(next, site, x.v.corp.credits, ice), id, room)
    else attack(serverDefense(next, site, x.v.corp.credits), id, room)
  }
}

// Each pile gets its own full-turn attack estimate. These are alternatives,
// never additive. The current breach continues to use agendaRisk directly.
export function centralExposure(x: Context, pile: Pile, removed?: Face): Exposure {
  const { v, opponent } = x
  if (v.side !== 'corp' || v.active !== 'corp' || !opponent?.list) return empty()
  if (pile !== 'hq' || !v.corp.hand.some(f => f.uid === removed?.uid)) removed = undefined
  const key = removed ? (isAgenda(removed) ? removed.id! : 'blank') : pile
  let memo = cache.get(x)
  if (!memo) cache.set(x, memo = new Map())
  let result = memo.get(key)
  if (!result) {
    result = forecast(x, pile, removed)
    memo.set(key, result)
  }
  return result
}

function forecast(x: Context, pile: Pile, removed?: Face): Exposure {
  const { v } = x, { corp, runner } = v, opp = x.opponent!
  const target = v.servers.find(s => s.id === pile)!
  const size = pile === 'hq' ? corp.hand.length - Number(!!removed) : corp.deck
  if (!size || !target) return empty()
  const { rig, clicks, bank, accessWidth } = nextTurn(v)
  const fee = stealFee(x, 0, target), program = installedProgram(v)
  const costs = extraCosts.filter(id => pile === 'rd' ? v.decklist?.[id] || x.rd?.includes(id) :
    corp.hand.some(f => f !== removed && f.id === id))
  const risk = new Map<number, Exposure>()
  function sample(k: number, eligible: number) {
    const key = eligible * (size + 1) + k
    let row = risk.get(key)
    if (!row) {
      const payable = (id: string) => costs.includes(id) ? !!(eligible & (1 << costs.indexOf(id))) :
        canPayHistoricalSteal(v, id, runner.hand.length)
      const odds = eligible >= 0 && agendaRisk(v, target, k, removed, payable, x.rd)
      row = { distinct: k, hit: odds ? odds.hit : 0, win: odds ? odds.win : 0 }
      risk.set(key, row)
    }
    return row
  }

  const best = empty()
  const possible = new Map<string, Exposure>()
  const dive = pile === 'rd' && deepDive(x)
  if (dive) {
    const line = { distinct: Math.min(size, 8), hit: dive.hit, win: dive.win }
    if (opp.held?.includes('deep_dive')) Object.assign(best, line)
    else possible.set('deep_dive', line)
  }
  const access = [...rig, runner.identity].filter(f => !f.suppressed && cardHints[f.id!]?.access)
  const paid = access.find(f => cardHints[f.id!]?.access?.server === pile && cardHints[f.id!]?.access?.cost && f.hosted?.length)
  const bonusCost = paid ? cardHints[paid.id!]?.access?.cost ?? 0 : 0
  const growth = rig.filter(f => cardHints[f.id!]?.access?.when === 'growing' &&
    cardHints[f.id!]?.access?.server === pile).length
  const conduit = pile === 'rd' && rig.find(f => f.id === 'conduit')
  const twin = rig.find(f => f.id === 'the_twinning')
  const cataloguer = rig.find(f => f.id === 'cataloguer')
  const unknown = { ...runner, hand: runner.hand.slice(opp.held?.length ?? 0) }

  // Cataloguer replaces the breach with a look at four. Spare
  // clicks and counters can take the best cards without repaying
  // the ice, but no temporary credits carry into those breaches.
  function arrangeRD(out: Exposure, spare: number, carry: number) {
    for (let picks = 1; picks <= Math.min(spare, counters(cataloguer, 'power') - 1); picks++) {
      const cash = bank[spare - picks] + carry - picks * fee
      if (cash < 0) break
      const eligible = (id: string) => {
        const cost = cardHints[id]?.stealCost
        return canPayHistoricalSteal(v, id, runner.hand.length) && !cost?.clicks && !cost?.trashProgram && cash >= (cost?.credits ?? 0)
      }
      const depth = Math.min(size, 4)
      const odds = agendaRisk(v, target, depth, undefined, eligible, x.rd)
      const win = picks > 1 ? odds?.win : agendaRisk(v, target, depth, undefined,
        id => eligible(id) && stealValue(id) >= runner.goal - runner.points, x.rd)?.win
      out.distinct = Math.max(out.distinct, depth)
      out.hit = Math.max(out.hit, odds?.hit ?? 0)
      out.win = Math.max(out.win, win ?? 0)
    }
  }

  function route(site: Server, actionClicks: number, alternate?: number, baker?: ReturnType<typeof bakerRoute>) {
    const badPub = corp.badPub ?? 0
    const base = 1 + (alternate ?? 0)
    const repeat = accessWidth(target, base, '', 0, true)
    // Handle installs from grip below. Their click and setup cost are
    // paid once, including when a reveal makes the answer certain.
    const approach = baker?.setup ?? x
    const installed = opp.held?.length ? { ...approach, opponent: { ...opp, held: undefined } } : approach
    const guard = scoringDefense(installed, site, corp.credits)
    function attack(defense: typeof guard, card = '', setup?: Context, fetched?: number) {
      if (defense.stop) return
      const click = defense.clickBreak
      const midRun = !!setup && card !== 'baker' && !installClicks(x, card)
      // Arissana trashes the program she installs, not the breaker
      // fetched by it. A regular install can also fund repeated runs.
      const temporary = midRun && fetched === undefined && !cards[card].subtypes.includes('trojan')
      const price = fetched ?? (setup ? programPrice(v, card) : Math.max(0,
        (cards[card]?.cost ?? 0) - (cardHints[card]?.access?.discountPerIce ?? 0) * site.ice.length))
      const run = (wall: typeof guard, perRun: number) => {
        attackLine(wall, perRun, card, setup, price, setup && !midRun ? Math.max(1, installClicks(x, card)) : 0, temporary)
        if (temporary && (pile === 'hq' || conduit))
          attackLine(wall, perRun, card, setup, price, 1, false)
      }
      if (!click?.required) run(defense, actionClicks)
      if (click) run({ ...defense, tax: defense.tax - click.tax }, actionClicks + click.clicks)
    }
    function attackLine(defense: typeof guard, perRun: number, card: string, setup: Context | undefined,
      price: number, installClick: number, temporary: boolean) {
      const tools = setup?.v ?? approach.v
      const funding = publicRunCredits(tools, site) - badPub
      const out = !card || opp.held?.includes(card) ? best : possible.get(card) ?? empty()
      if (out !== best) possible.set(card, out)
      const event = setup ? '' : card
      const gift = event === 'trick_shot' ? 4 : cardHints[event]?.runIncome?.funding ?? 0
      const gate = defense.choice
      const removal = defense.removal ?? 0
      const tax = Math.max(defense.toll, defense.tax - (gate?.tax ?? 0) - removal)
      const growing = conduit && alternate === undefined && !event
      const gain = pile === 'rd' && alternate === undefined ? Number(!!growing) + growth : 0
      const arrange = pile === 'rd' && (alternate === undefined || baker) && !event && counters(cataloguer, 'power') >= 2
      const once = baker || changesRoute(event, v) || cardHints[card]?.bypassIce || temporary
      const max = once || (pile === 'rd' && !gain) ? 1 : Math.floor((clicks - installClick) / perRun)
      for (let runs = max; runs >= 1; runs--) {
        for (let gates = 0; gates <= (gate ? runs : 0); gates++) {
          const spare = clicks - installClick - runs * perRun - gates * (gate?.clicks ?? 0)
          if (spare < 0 || bank[spare] < price) break
          // A trashed ice is gone on subsequent runs. Pay its removal
          // once, using that run's bad publicity and event credits.
          const paid = tax + (gate?.credits ?? 0), first = gates < runs ? paid : tax
          const firstTax = first + removal
          const toll = gates * Math.max(0, tax - badPub) + (runs - gates) * Math.max(0, paid - badPub) +
            Math.max(0, firstTax - badPub) - Math.max(0, first - badPub)
          // Bad publicity refreshes each run. Surplus event credits
          // pay for this breach only, never a later trip through the ice.
          const shared = funding - price - toll + Math.min(gift, Math.max(0, firstTax - badPub))
          if (bank[spare] + shared < 0) continue
          const money = shared + Math.max(0, badPub + gift - firstTax)
          const charged = twin && (baker || (funding && firstTax > badPub + gift)) ? 1 : 0
          const extra = counters(twin, 'power') < 2 ? charged : 0
          const left = Math.max(0, counters(twin, 'power') + charged - 2)
          for (const payment of bonusCost && bank[spare] + money >= bonusCost ? [0, bonusCost] : [0]) {
            const first = accessWidth(target, base + extra + (runs - 1) * gain, growing ? 'conduit' : event, payment)
            let eligible = bank[spare] + money - payment < fee ? -1 : 0
            if (eligible >= 0) costs.forEach((id, i) => {
              const grip = runner.hand.length - Number(!!card)
              const draw = Math.max(0, stealGrip(id) - grip)
              if (draw > runner.deck || !canPayHistoricalSteal(tools, id, grip + draw)) return
              const cost = cardHints[id]!.stealCost!, spareClicks = spare - (cost.clicks ?? 0) - draw
              if ((!cost.trashProgram || program || setup) && spareClicks >= 0 && bank[spareClicks] >= price &&
                  bank[spareClicks] + money - payment >= fee + (cost.credits ?? 0)) eligible |= 1 << i
            })
            // R&D always starts at the same top. Only the deepest funded
            // breach adds new positions. Do not stack a run event with Conduit.
            let line = sample(Math.min(size, first), eligible)
            if (pile === 'hq' && runs > 1 && first < size) {
              line = empty()
              hqSample(size, first, repeat, runs, left, growth).forEach((p, k) => {
                const row = sample(k, eligible)
                for (const metric of metrics) line[metric] += p * row[metric]
              })
            }
            for (const metric of metrics) out[metric] = Math.max(out[metric], line[metric])
          }
          if (arrange && runs === 1) arrangeRD(out, spare, Math.min(-price, shared))
          if (!costs.length && !fee && !bonusCost && !arrange) return
        }
      }
    }
    if (baker?.install) return attack(guard, 'baker', approach)
    attack(guard)
    if (!runner.hand.length) return
    for (const id in opp.list) {
      if (!opp.possible(id)) continue
      const event = cardHints[id]?.access
      if (alternate === undefined && cards[id].type === 'event' &&
          (event?.when === 'source' || cardHints[id]?.runIncome?.funding) &&
          (!event?.server || event.server === pile) && !(runner.tags && event?.requiresUntagged) &&
          runner.hand.length > (event?.coreDamage ?? 0))
        attack(guard, id)
      if (alternate === undefined && changesRoute(id, v) && site.ice.length)
        attack(serverDefense(installed, site, corp.credits, undefined, undefined, id), id)
      if (!guard.stop && !guard.clickBreak?.required) continue
      if (!breakerSearch(id)) tryTool(approach, site, id, attack)
      else for (const { target, total } of stackBreakers(approach, id)) {
        if (total <= bank[clicks - 1])
          tryTool(approach, site, target, (wall, _, setup) => attack(wall, id, setup, total))
      }
    }
  }
  route(target, 1)
  const baker = bakerRoute(x, target)
  if (baker) route(baker.site, 1, 0, baker)
  for (const f of rig) {
    const via = cardHints[f.id!]?.alternateAccess
    if (!via || via.breach !== pile) continue
    const from = v.servers.find(s => s.id === via.from)
    if (from) route(pile === 'hq' ? { ...from, root: target.root } : from, via.clicks, threat(v) >= (via.threat ?? 0) ? via.bonus : 0)
  }
  // Estimate the strongest one-card improvement in the unknown grip.
  // Pooled copies make interchangeable answers count only once.
  for (const metric of metrics) {
    const floor = best[metric]
    let copies = 0, seen = 0
    for (const [id, value] of [...possible].sort((a, b) => b[1][metric] - a[1][metric])) {
      if (value[metric] <= floor) break
      copies += opp.possible(id)
      const chance = gripChance(unknown, copies)
      best[metric] += (value[metric] - floor) * (chance - seen)
      seen = chance
    }
  }
  return best
}

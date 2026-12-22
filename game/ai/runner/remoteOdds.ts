import { cards } from '../../catalog.ts'
import { cardHints, icePreview } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { availableForfeits, canPayForIce } from '../corp/defense.ts'
import { estimates } from '../native.ts'
import { iceFee } from '../encounters.ts'
import { counters, isAgenda, remote } from '../shared.ts'
import { hasRootRezzes, rootRezzes, type RootRez } from '../serverSteal.ts'
import { accessTrace, payTrace } from './accessDefense.ts'
import { successSite } from '../runEconomy.ts'
import { icePool } from './ice.ts'
import type { Passage } from './passage.ts'
import { scoreWindow } from './scoreWindow.ts'
import { payOnAccess, stealFee, type StealBudget } from './targets.ts'

export type RouteOdds = {
  breach: number
  /** Chance of getting through and paying, conditional on the specific agenda. */
  agendaReach?: Map<string, number>
  /** Expected payoff at access against the strongest affordable defense. */
  accessValue?: number
  /** Conditional on an agenda being there. Each payable outcome contributes to costs. */
  steal: number
  /** Average required opening bank and clicks among the payable outcomes. */
  spent: number
  clicks: number
  costs: { cash: number; clicks: number; weight: number }[]
}
type World = { site: Server; weight: number }
const worlds = new WeakMap<NonNullable<Context['opponent']>, {
  servers: Server[]; rd: Context['rd']; rows: Map<Server, Map<number, World[]>>
}>()

// Rig and budget projections from one seat compare the same possible
// assignments. Enumerate small pools exactly. Larger pools stratify
// the outer draw and vary each inner draw without replacement.
function assignments(x: Context, site: Server, limit: number): World[] | undefined {
  const o = x.opponent
  const hidden = site.ice.filter(f => !f.id && !f.seenId).reverse()
  if (!hidden.length) return [{ site, weight: 1 }]
  if (!o?.list || hidden.length > 5) return
  let record = worlds.get(o)
  if (!record || record.servers !== x.v.servers || record.rd !== x.rd)
    worlds.set(o, record = { servers: x.v.servers, rd: x.rd, rows: new Map() })
  let row = record.rows.get(site)
  if (!row) record.rows.set(site, row = new Map())
  const cached = row.get(limit)
  if (cached) return cached
  const ids = [...icePool(x)].sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)
  const count = ids.reduce((n, [, copies]) => n + copies, 0)
  if (count < hidden.length) return
  const picks: string[] = [], result: World[] = []
  const faces = hidden.map(() => new Map<string, Face>())
  function take(weight: number) {
    const ice = site.ice.map(f => {
      const i = hidden.indexOf(f)
      if (i < 0) return f
      const id = picks[i]
      let face = faces[i].get(id)
      if (!face) faces[i].set(id, face = { ...f, id, seenId: id })
      return face
    })
    result.push({ site: { ...site, ice }, weight })
  }
  function visit(i: number, weight: number) {
    if (i === hidden.length) return take(weight)
    for (const print of ids) {
      if (!print[1]) continue
      picks[i] = print[0]
      const share = print[1]-- / (count - i)
      visit(i + 1, weight * share)
      print[1]++
      if (result.length > limit) return
    }
  }
  if (!estimates?.ice(ids, hidden.length, limit, picks, take)) visit(0, 1)
  if (result.length > limit) {
    result.length = 0
    const pool = ids.flatMap(([id, copies]) => Array<string>(copies).fill(id))
    const strides = [1 / limit, Math.sqrt(2), Math.sqrt(3), Math.sqrt(5), Math.sqrt(7)]
    for (let i = 0; i < limit; i++) {
      const left = pool.slice()
      for (let j = 0; j < hidden.length; j++) {
        const quantile = (i + 0.5) * strides[j] % 1
        picks[j] = left.splice(Math.floor(quantile * left.length), 1)[0]
      }
      take(1 / limit)
    }
  }
  row.set(limit, result)
  return result
}

function recurringRez(x: Context) {
  return x.roots.reduce((n, f) => n +
    (f.rezzed && !f.suppressed && cardHints[f.id!]?.recurringForIceRez ? counters(f, 'credit') : 0), 0)
}

function threatOrder(id: string) {
  const h = cardHints[id]
  if (h?.rezDamage || h?.stopOnRezUnless || h?.additionalRezCost) return 0
  return icePreview[id]?.subs.some(t => t.end === 'run') ? 1 : 2
}

// Explore one observation at a time. All unrevealed prints share a
// single decline branch. There the Runner learns nothing about this
// slot and must make the same next choice whatever is installed.
export function* rezReplies(p: Passage, pool: ReadonlyMap<string, number>) {
  const { x, via } = p, site = x.server(x.v.run!.server)!
  const layer = site.ice[p.ahead - 1]
  if (!layer || layer.rezzed || x.m.blockOuter && p.ahead === site.ice.length ||
      (p.iceRezzes ?? 0) >= (cardHints[via]?.maxIceRezzes ?? Infinity)) {
    yield undefined
    return
  }
  const known = layer.id ?? layer.seenId
  const ids = known ? [known] : [...pool.keys()].filter(id => pool.get(id)! > 0 && cards[id]?.type === 'ice')
    .sort((a, b) => threatOrder(a) - threatOrder(b))
  // An incomplete inventory is no proof that the Corp must decline.
  if (!ids.length) yield null
  const bank = p.corp + recurringRez(x)
  for (const id of ids) {
    const f = { ...layer, id }
    if (!canPayForIce(x, f)) continue
    const fee = iceFee(x, f, site, !p.iceRezzes, via)
    const discount = cardHints[id]?.forfeitRezDiscount
    if (discount && (discount === 'full' || fee - discount <= bank) &&
        x.v.corp.scored.some(a => !cardHints[a.id!]?.noForfeit)) yield null
    if (fee > bank) continue
    // Forfeiting an agenda or derezzing another guard changes the
    // board. Don't certify a multi-run line without those choices.
    if (cardHints[id]?.additionalRezCost || cardHints[via]?.increaseRunRez === 'bidFirst') yield null
    else {
      yield { id, fee }
      // The Corp can reveal this guard and keep a card in HQ for
      // another defense. That differs from declining the rez.
      const price = cardHints[id]?.rezDamage?.trashHQ
      if (price && price <= x.v.corp.hand.length) yield { id, fee, keepHand: true }
    }
  }
  yield undefined
}

// An unrezzed layer is optional. Try funding the outside first, then
// reserving for each inner layer if the bank cannot cover the row.
// -1 declines a rez. A zero price can still represent an encounter.
type Layer = { i: number; ice: Face; fee: number; first: number; forfeit: boolean }
export function defenses(x: Context, site: Server, via: string, reserveRoot: boolean,
    recurring = recurringRez(x), prices?: Map<Face, Layer | null>) {
  const hint = cardHints[via], max = hint?.maxIceRezzes ?? Infinity
  const bank = x.v.corp.credits + recurring
  const pending: Layer[] = []
  for (let i = site.ice.length - 1; i >= 0; i--) {
    const f = site.ice[i]
    if (!max || f.rezzed || x.m.blockOuter && i === site.ice.length - 1) continue
    let layer = prices?.get(f)
    if (layer === undefined) {
      const ice = f.id ? f : { ...f, id: f.seenId }
      layer = null
      if (canPayForIce(x, ice)) {
        const price = (first: boolean) => iceFee(x, ice, site, first, via)
        const first = price(true)
        const fee = cardHints[x.v.runner.identity.id!]?.firstIceTax ? price(false) : first
        if (fee <= bank) layer = { i, ice, fee, first, forfeit: !!cardHints[ice.id!]?.forfeitToRez }
      }
      prices?.set(f, layer)
    }
    if (layer) pending.push(layer)
  }
  if (estimates && pending.length > 1) {
    const forfeits = pending.some(p => p.forfeit) ? availableForfeits(x) : 0
    const plans = estimates.defenses(site.ice, pending, bank, recurring, max, forfeits, reserveRoot)
    if (plans) return plans
  }
  const result: number[][] = []
  // Declining just one ice can fund a root defense that costs the
  // Runner more than breaking it. Try every subset on small servers.
  const subsets = reserveRoot && pending.length <= 3
  const attempts = subsets ? 1 << pending.length : Math.max(1, Math.min(pending.length, 5))
  for (let priority = 0; priority < attempts; priority++) {
    const fees: number[] = site.ice.map(f => f.rezzed ? 0 : -1)
    let total = 0, count = 0, forfeits = 0
    const reserved = pending[priority]
    for (let i = 0; i < pending.length; i++) {
      if (subsets && !(priority & 1 << i)) continue
      const p = pending[i], hold = !subsets && priority > 0 && p.i > reserved.i
      if (count + (hold ? 1 : 0) >= max) continue
      const fee = count ? p.fee : p.first
      if (total + fee + (hold ? reserved.fee : 0) > bank ||
          p.forfeit && !canPayForIce(x, p.ice, forfeits + Number(!!hold && reserved.forfeit))) continue
      fees[p.i] = Math.max(0, fee - Math.max(0, recurring - total))
      total += fee
      count++
      if (p.forfeit) forfeits++
    }
    if (!result.some(r => r.every((f, i) => f === fees[i]))) result.push(fees)
    if (count === pending.length) break
  }
  if (reserveRoot && !subsets) result.push(site.ice.map(f => f.rezzed ? 0 : -1))
  return result
}

// Routes with different breakers and banks still draw from the same
// observed pool. A reveal creates a new opponent observation.
type Prize = { id: string; weight: number }
const agendaPools = new WeakMap<NonNullable<Context['opponent']>, readonly Prize[]>()
function agendaPool(o: Context['opponent']): readonly Prize[] {
  if (!o?.list) return [{ id: '', weight: 1 }]
  const prior = agendaPools.get(o)
  if (prior) return prior
  const all = []
  for (const id in o.list) {
    if (cards[id].type !== 'agenda') continue
    const weight = o.possible(id)
    if (weight) all.push({ id, weight })
  }
  const total = all.reduce((n, t) => n + t.weight, 0)
  for (const t of all) t.weight /= total
  if (!total) all.push({ id: '', weight: 1 })
  agendaPools.set(o, all)
  return all
}

function prizes(x: Context, site: Server, byAgenda?: boolean) {
  const agenda = site.root.find(isAgenda)
  const forecast = !agenda && remote(site) && site.root.some(f => !f.id) && scoreWindow(x, site)
  const specific = agenda ? [{ id: agenda.id!, weight: 1 }] : forecast && forecast.ready ?
    forecast.candidates.map(t => ({ id: t.id, weight: t.ready / forecast.ready })) : undefined
  if (!specific) return agendaPool(x.opponent)
  if (byAgenda) {
    // Quote every other possible title too, without changing the weight
    // of agendas in this site's current scoring forecast.
    const priced = new Set(specific.map(t => t.id))
    for (const { id } of agendaPool(x.opponent))
      if (id && !priced.has(id)) specific.push({ id, weight: 0 })
  }
  return specific
}

type Walk = (site: Server, fees: number[]) => {
  budget: StealBudget; spent: number; locked: number; bank: number
  after: Context; temporary: number; noSpend: boolean
} | undefined

// A possible defense defeats the line if it can stop the breach or
// leave the steal unpaid. Keep the requirements of the worst payable
// defense so preparation can compare budgets without replaying worlds.
export type Assessment = { byAgenda?: boolean; atAccess?: (budget: StealBudget, site: Server) => number }

export function jointOdds(x: Context, entry: Server, via: string, limit: number, walk: Walk,
    assess?: Assessment): RouteOdds | undefined {
  const rows = assignments(x, entry, Math.max(1, Math.min(24, limit)))
  if (!rows) return
  const site = successSite(x.v, entry, via)
  const r = x.v.runner
  const agendas = prizes(x, site, assess?.byAgenda)
  const reach = assess?.byAgenda ? new Map<string, number>() : undefined
  const placed = Math.max(0, ...site.root.map(f => !f.id || isAgenda(f) ? counters(f) : 0))
  const fee = stealFee(x, placed, site)
  const exposed = hasRootRezzes(site)
  const trace = site.root.some(f => !f.suppressed &&
    cardHints[(f.id ?? f.seenId)!]?.restrictAccessTrace !== undefined)
  const masks = exposed ? new Map<number, RootRez[]>() : undefined
  const recurring = recurringRez(x)
  const out: RouteOdds = { breach: 0, steal: 0, spent: 0, clicks: 0, costs: [] }
  if (reach) out.agendaReach = reach
  if (assess?.atAccess) out.accessValue = 0
  const values = assess?.atAccess && rows.length > 1 ? new Map<string, number>() : undefined
  // Only the neighboring hidden prints vary here. Rez modifiers from
  // the rig, upgrades and hosted cards are fixed until the next quote.
  const prices = rows.length > 1 && entry.ice.length > 1 ? new Map<Face, Layer | null>() : undefined
  let open: ReturnType<Walk> | null
  worlds: for (const row of rows) {
    const paid = []
    const replies = defenses(x, row.site, via, exposed || trace, recurring, prices)
    for (const fees of replies) {
      let path
      if (fees.every(f => f < 0)) {
        if (open === undefined) open = walk(entry, fees) ?? null
        path = open
      } else path = walk(row.site, fees)
      if (!path) continue worlds
      if (!exposed && !trace) {
        paid.push({ ...path, priced: site, fee, mask: '' })
        continue
      }
      const variants = masks?.get(path.bank) ?? rootRezzes(x, site, path.bank)
      if (!variants) return
      masks?.set(path.bank, variants)
      for (let i = 0; i < variants.length; i++) {
        const { site: priced, bank } = variants[i]
        const budget = trace ? payTrace(path.budget, accessTrace(path.after, priced, bank),
          path.temporary, path.noSpend) : path.budget
        if (!budget) continue worlds
        paid.push({ ...path, priced, budget, fee: priced === site ? fee : stealFee(x, placed, priced),
          mask: i ? path.bank + '/' + i : '' })
      }
    }
    out.breach += row.weight
    if (assess?.atAccess) {
      let worst = Infinity
      for (const { budget: b, priced, mask } of paid) {
        const key = values ? [b.clicks, b.hand, b.credits, b.runCredits, b.afterRun, mask].join('/') : ''
        const value = values?.get(key) ?? assess.atAccess(b, priced)
        values?.set(key, value)
        worst = Math.min(worst, value)
      }
      out.accessValue! += row.weight * worst
    }
    prizes: for (const t of agendas) {
      let cash = 0, clicks = 0
      for (const path of paid) {
        const payment = payOnAccess(x, path.budget, t.id, path.fee, path.priced)
        if (!payment) continue prizes
        cash = Math.max(cash, path.spent, r.credits - path.locked - payment.cash)
        clicks = Math.max(clicks, r.clicks - payment.clicks)
      }
      if (reach) reach.set(t.id, (reach.get(t.id) ?? 0) + row.weight)
      if (!t.weight) continue
      const weight = t.weight * row.weight
      const existing = out.costs.find(t => t.cash === cash && t.clicks === clicks)
      if (existing) existing.weight += weight
      else out.costs.push({ cash, clicks, weight })
      out.steal += weight
      out.spent += weight * cash
      out.clicks += weight * clicks
    }
  }
  if (out.steal) {
    out.spent /= out.steal
    out.clicks /= out.steal
  }
  return out
}

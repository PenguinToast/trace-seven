import { openProbability } from '../remoteBelief.ts'
import { cards } from '../../catalog.ts'
import { advanceable, cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { basicAdvanceAllowed, expendableIce, incomeOnAdvance, scoringBlocked, scoringPoints } from '../corp/scoring.ts'
import { startIncome } from '../corp/turnAssets.ts'
import { payout, quote } from '../resources.ts'
import { counters, isAgenda, remote, spec } from '../shared.ts'

export type ScoreWindow = {
  agenda: number
  ready: number
  wins: number
  points: number
  candidates: { id: string; ready: number; points: number }[]
  /** Possible agendas and multiplicities, even if not scorable this turn. */
  inventory?: [string, number][]
}
const empty: ScoreWindow = { agenda: 0, ready: 0, wins: 0, points: 0, candidates: [] }
type Pool = ReturnType<typeof inventory>
type Estimates = { pool: Pool; sites: Map<Server, Map<number, ScoreWindow>> }
const cache = new WeakMap<Context['agendaProbability'], { observed: Context; states: Map<string, Estimates> }>()

type Tool = {
  clicks: number; cost: number; amount: number; income?: number; extra?: number; variable?: boolean; older?: boolean
  transfer?: number | 'all'; sale?: number; copies?: number
}
const basic: Tool = { clicks: 0, cost: 0, amount: 0 }

// Sample unobserved operations across HQ, R&D and facedown Archives.
// The Corp can use the opening hand and the mandatory draw. A revealed
// copy elsewhere in R&D cannot also be in a remote or in that hand.
function inventory(x: Context) {
  const { v, opponent: o } = x
  const held = o?.held ?? [], top = x.rd ?? []
  const known = [...held, ...top.filter(Boolean), ...x.turnSetup?.displacedHQ ?? []]
  const draws = v.corp.hand.length - held.length + Number(!!v.corp.deck && !top[0])
  const unseen = v.corp.deck + v.corp.hand.length + v.corp.discard.filter(f => !f.id).length - known.length
  const agendas: [string, number][] = [], central: [string, number][] = [], tools: Tool[] = [basic]
  let others = 0, advanced = 0
  let canProtect = v.servers.some(s => remote(s) && s.ice.length > 0)
  for (const id in o?.list) {
    const card = cards[id], h = cardHints[id]
    const copies = o!.possible(id)
    if (card.type === 'ice' && copies > 0) canProtect = true
    const count = Math.max(0, copies - known.filter(t => t === id).length)
    if (card.type === 'agenda' && count) {
      central.push([id, count])
      if (!card.subtypes.includes('public')) agendas.push([id, count])
    }
    if (card.type === 'asset' || card.type === 'upgrade') {
      others += count
      if (advanceable.has(id)) advanced += count
    }
    if (card.type !== 'operation' || !(h?.sellRootPerCounter || h?.transferAdvancements || h?.placeCounters || h?.gainClicks || h?.refill?.credits ||
        h?.incomeFromGrip || h?.incomePerScoredTitle) || card.subtypes.includes('terminal')) continue
    if (h.conditionalPlay && !(h.tagTarget === 'advanceAgenda' && v.runner.tags)) continue
    const available = held.includes(id) || top[0] === id
    if (!available && !count) continue
    const op = { uid: '', id }, rule = h.placeCounters
    const { clicks, cost } = quote(x, op)
    const income = payout(x, op)
    const extra = h.gainClicks === 'stolenAgendas' ? v.runner.scored.length : h.gainClicks
    let amount = rule?.amount === 'payUpToTags' ? v.runner.tags ?? 0 : rule?.amount ?? 0
    if (rule?.trashRezzed) amount = Math.min(amount, expendableIce(x, rule.trashRezzed))
    if (h.sellRootPerCounter || h.transferAdvancements || amount || extra || income - cost > clicks)
      tools.push({ clicks, cost, amount, income, extra, transfer: h.transferAdvancements, sale: h.sellRootPerCounter,
        older: rule?.olderTarget, variable: rule?.amount === 'payUpToTags', copies: available ? undefined : count })
  }
  const repeats: number[] = []
  for (const f of [...x.roots, ...v.corp.scored]) {
    if (f.suppressed || !f.rezzed && !v.corp.scored.includes(f)) continue
    const h = cardHints[f.id!], earn = h?.economyAction
    if (h?.repeatClick) repeats.push(h.repeatClick)
    if (!earn || isAgenda(f) && !earn.repeat && !counters(f, 'agenda')) continue
    const income = earn.fromCounters ? Math.min(earn.credits, counters(f, 'credit')) : earn.credits
    if (income > earn.clicks) tools.push({ ...basic, clicks: earn.clicks, income })
  }
  const income = startIncome({ ...x, v: { ...v, active: 'corp' } })
  const sources = tools.some(t => t.transfer || t.sale)
    ? v.rig.concat(x.roots, v.servers.flatMap(t => t.ice)).filter(t => counters(t) > 0) : []
  return { sources, agendas, central, others, advanced, canProtect, tools, draws, unseen, income, repeats }
}

function forecast(x: Context, s: Server, credits: number, pool: Pool, heldAgenda?: string): ScoreWindow {
  const { corp: c, runner: r } = x.v
  const install = !remote(s)
  const shown = s.root.find(isAgenda)
  const blind = s.root.filter(f => !f.id && !x.m.checked?.includes(f.uid))
  if (!install && !shown && (!blind.length || !x.opponent?.list || s.root.some(f => spec(f)?.type === 'asset'))) return empty
  const options: [string, number][] = heldAgenda ? [[heldAgenda, 1]] : install ? pool.central : shown ? [[shown.id!, 1]] : pool.agendas
  const total = options.reduce((n, [, count]) => n + count, 0)
  if (!total) return empty
  const placed = install ? 0 : shown ? counters(shown) : Math.max(...blind.map(f => counters(f)))
  let agenda = 1
  if (install && !heldAgenda) {
    // A random still-hidden central card. Reserve one possible agenda
    // slot in each unidentified remote. No bonus for a known miss.
    const remotes = x.v.servers.filter(t => remote(t) && t.root.some(f => !f.id)).length
    if (total > pool.unseen + remotes) return empty
    agenda = total / (pool.unseen + remotes)
  } else if (!install && !shown && pool.others && !blind.some(f => x.m.agendas?.includes(f.uid))) {
    agenda = x.agendaProbability(s)
    // Leaving a new install open is evidence against an agenda only
    // when the Corp has an iced remote or could still draw/install ice.
    if ((s.ice.length || !pool.canProtect) && !placed && blind.some(f => (x.m.seen?.[f.uid] ?? x.v.turn) === x.v.turn))
      agenda = Math.max(agenda, 0.5 * total / (total + pool.others))
    if (placed) agenda = Math.min(agenda, total / (total + pool.advanced))
  }

  let clicks = install ? 2 : 3, live = 0
  let free = install || c.identity.suppressed || x.m.success || x.v.successfulRun ? 0 :
    cardHints[c.identity.id!]?.advanceIfNoSuccess ?? 0
  const bank = credits + pool.income
  const tools = [...pool.tools]
  for (const f of c.scored) {
    if (f.suppressed) continue
    const h = cardHints[f.id!], effect = h?.agendaAction
    clicks += h?.scoredClicks ?? 0
    const uses = Math.min(counters(f, 'agenda'), effect?.once ? 1 : Infinity)
    if (!install || !effect?.olderTarget) free += uses * (effect?.advance ?? 0)
    if (effect?.clicks && !effect.locksAdvance) clicks += uses * (effect.clicks - 1)
  }
  // A fast score can choose the best existing local discount. Combining
  // upgrades from different sites would invent a faster route.
  const discounts = install ? x.roots.filter(f => f.rezzed) : s.root
  for (const f of discounts) {
    const amount = cardHints[f.id!]?.localScoreDiscount
    if (!amount || f.suppressed) continue
    if (f.rezzed) live = install ? Math.max(live, amount) : live + amount
    else tools.push({ amount, clicks: 0, cost: spec(f).cost ?? 0 })
  }
  const result: ScoreWindow = { ...empty, agenda, candidates: [], inventory: options }
  for (const [id, count] of options) {
    const h = cardHints[id], card = cards[id], rule = h?.advancement
    if (install && (!c.deck || h?.scoreAtTurnStart)) continue
    const copies = h?.scoreTargets?.kind === 'discountCopies' ?
      [...c.scored, ...r.scored].filter(f => f.id === id).length : 0
    const printed = rule === 'grip' ? r.hand.length :
      (card.advancement ?? 0) - copies - (rule === 'discountPerTag' ? r.tags ?? 0 : 0)
    // A visible live requirement already includes the room's modifiers.
    const need = Math.max(0, (shown?.advancement ?? printed - live) - placed - free)
    const target: Face = shown ?? { uid: '', id, counters: { advancement: placed } }
    if (install && scoringBlocked(x, target, true)) continue
    if (!install && h?.scoreTrashInstalled && x.roots.length < 2 && !x.v.servers.some(t => t.ice.length)) continue
    let hits = 0, chance = 0
    for (const tool of tools) {
      if (h?.scoreAtTurnStart || need === 0) { chance = 1; break }
      if (!c.deck) break
      if (install && tool.older) continue
      let amount = tool.amount, income = tool.income ?? 0
      if (tool.transfer || tool.sale) {
        const destination = !install && (shown ?? blind.find(f => counters(f) === placed))
        for (const f of pool.sources) if (!destination || f.uid !== destination.uid) {
          const n = counters(f)
          if (tool.sale && x.roots.includes(f)) income = Math.max(income, n * tool.sale)
          if (tool.transfer) amount = tool.transfer === 'all' ? amount + n : Math.max(amount, Math.min(n, tool.transfer))
        }
      }
      const advanced = Math.min(need, amount)
      const left = need - advanced
      if (left && !basicAdvanceAllowed(x, target)) continue
      const actions = clicks + (tool.extra ?? 0) - tool.clicks
      const fee = tool.cost + (tool.variable ? advanced : 0)
      const refund = placed || advanced || free || c.identity.suppressed ? 0 : incomeOnAdvance(x)
      const cash = !left ? 0 : h?.advanceCash ? 1 : Math.max(1, left - refund)
      // Reach the repeated action before spending its click refund.
      let earn = actions - left
      for (const at of pool.repeats)
        if (at <= left && at <= actions && Math.min(cash, at) + fee <= bank + actions - at + income)
          earn++
      if (earn < 0 || fee > bank + Math.min(clicks - tool.clicks, earn)) continue
      if (cash > bank + earn + income - fee) continue
      if (!tool.copies) { chance = 1; break }
      hits += tool.copies
    }
    // Count interchangeable one-card answers together, without replacement.
    if (!chance && hits) {
      let miss = 1
      // A fast score already uses one of these cards as the agenda.
      const reserved = Number(install && !heldAgenda)
      for (let i = reserved; i < Math.min(pool.unseen, pool.draws); i++)
        miss *= Math.max(0, 1 - hits / (pool.unseen - i))
      chance = 1 - miss
    }
    if (!chance) continue
    const points = scoringPoints(x, target)
    const ready = agenda * chance * count / total
    result.candidates.push({ id, ready, points })
    result.ready += ready
    result.points += points * ready
    if (c.points + points >= c.goal) result.wins += ready
  }
  return result
}

// Probability of next-turn scoring from this installed root. The optional
// balance is after spending on defense, before start-of-turn income.
export function scoreWindow(x: Context, site: Server, credits = x.v.corp.credits): ScoreWindow {
  if (x.v.side !== 'runner' || !remote(site) || !site.root.length) return empty
  return estimate(x, site, credits)
}

// Chance that one blind HQ card (or the mandatory draw) can be
// installed and scored from scratch. HQ and R&D share the same pool.
export function fastWindow(x: Context) {
  const hq = x.server('hq')
  if (!hq || x.v.side !== 'runner' || !x.opponent?.list) return empty
  return estimate(x, hq, x.v.corp.credits)
}

// A spent ambush may still fund a score from another room or from HQ.
// Value removing its counters only to the extent the Corp lacks a substitute.
export function counterDenial(x: Context, source: Face) {
  if (x.v.side !== 'runner' || !x.opponent?.list || !counters(source)) return 0
  const before = inventory(x)
  if (!before.sources.length) return 0
  const known = [...(x.opponent.held ?? []), x.rd?.[0]]
    .filter((id): id is string => !!id && cards[id].type === 'agenda')
  function threat(pool: Pool) {
    const grade = (w: ScoreWindow) => w.points + 8 * w.wins
    let high = 0
    for (const s of x.v.servers) if (remote(s) || s.id === 'hq') {
      const bank = x.v.corp.credits
      high = Math.max(high, grade(forecast(x, s, bank, pool)))
      if (s.id === 'hq')
        for (const id of known) high = Math.max(high, grade(forecast(x, s, bank, pool, id)))
    }
    return high
  }
  return threat(before) - threat({ ...before, sources: before.sources.filter(t => t.uid !== source.uid) })
}

function estimate(x: Context, site: Server, credits: number) {
  // Setup projections share the read from this one decision. An install
  // or draw can change the grip, and a tag clear changes several costs.
  // Keep distinct pools if the board or revealed inventory has changed.
  let record = cache.get(x.agendaProbability)
  const prev = record?.observed
  if (!record || !prev || prev.opponent !== x.opponent || prev.rd !== x.rd ||
      prev.v.corp !== x.v.corp || prev.roots !== x.roots || prev.v.servers !== x.v.servers ||
      prev.v.rig !== x.v.rig || prev.v.runner.scored !== x.v.runner.scored || prev.m !== x.m ||
      prev.v.successfulRun !== x.v.successfulRun)
    cache.set(x.agendaProbability, record = { observed: x, states: new Map() })
  const key = x.v.runner.hand.length + '/' + (x.v.runner.tags ?? 0)
  let state = record.states.get(key)
  if (!state) record.states.set(key, state = { pool: inventory(x), sites: new Map() })
  const { sites, pool } = state
  let balances = sites.get(site)
  if (!balances) sites.set(site, balances = new Map())
  let result = balances.get(credits)
  if (!result) {
    result = forecast(x, site, credits, pool)
    if (result.agenda && remote(site) && site.ice.length && !site.root.some(isAgenda))
      selectWindow(x, site, credits, pool, result)
    balances.set(credits, result)
  }
  return result
}

// A deliberate install behind ice is more likely to be an agenda
// the Corp can finish next turn than one it must expose again. Use the
// bank before any projected defensive spending to infer what was placed.
function selectWindow(x: Context, site: Server, credits: number, pool: Pool, result: ScoreWindow) {
  const blind = site.root.filter(f => !f.id && !x.m.checked?.includes(f.uid))
  const placed = blind.some(f => counters(f))
  const old = blind.every(f => (x.m.seen?.[f.uid] ?? x.v.turn) < x.v.turn)
  const balance = x.v.corp.credits
  const past = old ? Math.min(...blind.map(f => x.m.pastBalance?.[f.uid] ?? Infinity)) : balance
  if (old && (placed || balance <= past)) return
  const staged = credits === balance ? result : forecast(x, site, balance, pool)
  let prior = staged.agenda
  if (old) {
    // Waiting says less if the Corp never had enough cash. Restore
    // only the share of the fresh estimate that has just become live.
    const poor = forecast(x, site, past, pool)
    if (poor.ready >= staged.ready) return
    const seen = { ...x.m.seen }
    for (const f of blind) if (x.m.pastBalance?.[f.uid] === past) seen[f.uid] = x.v.turn
    const fresh = openProbability(x.v, site, seen, x.opponent!)
    prior += Math.max(0, fresh - prior) * (staged.ready - poor.ready) / staged.ready
  }
  // Relative likelihoods for a slower agenda, another root and a
  // timely agenda. Leave room for both bluffs and missed deadlines.
  const weighted = (possible: number, timely: number) => 0.25 * possible + 1.5 * timely
  const mass = weighted(staged.agenda, staged.ready)
  const weight = prior * mass / staged.agenda
  result.agenda = Math.min(placed ? prior : 1, weight / (1 - prior + weight))
  result.ready = result.points = result.wins = 0
  for (const t of result.candidates) {
    const before = result === staged ? t.ready : staged.candidates.find(a => a.id === t.id)?.ready ?? 0
    t.ready = weighted(t.ready, Math.min(before, t.ready)) * result.agenda / mass
    result.ready += t.ready
    result.points += t.points * t.ready
    if (x.v.corp.points + t.points >= x.v.corp.goal) result.wins += t.ready
  }
}

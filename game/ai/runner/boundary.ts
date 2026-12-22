import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { flatlineBlocked } from '../historicalDamage.ts'
import { afterRunIncome, clickIncome, successSite } from '../runEconomy.ts'
import { counters, remote, spec, type BoundaryChoice } from '../shared.ts'
import { traceFunds } from '../traceFunds.ts'
import { availableDraws } from './grinder.ts'
import { accessResult } from './accessResult.ts'
import { accessTrace, spendTracePool } from './accessDefense.ts'
import { historicalIncome } from './historical.ts'
import { grip, projectRun, spendRunCredits, type Inventory, type Passage } from './passage.ts'
import { centralStep } from './rigPayoffs.ts'
import { afterSuccess } from './runs.ts'
import { successDraw, type StealBudget } from './targets.ts'

export type Boundary = {
  kind: 'jack' | 'stop' | 'access' | 'reward'
  x: Context
  carry: Inventory
  budget: StealBudget
  site: string
  via: string
  choices?: BoundaryChoice[]
  removed?: string
}

const live = (f: Face) => !!f.rezzed && !f.suppressed
const backs = new Map(Object.keys(cardHints).filter(id => cardHints[id]?.front).map(id => [cardHints[id]!.front!, id]))
const coreAtEnd = (via: string) => (cardHints[via]?.powerRun ?? 0) + (cardHints[via]?.selfCore ?? 0)

export function endDamage(x: Context, via: string) {
  let damage = coreAtEnd(via)
  if (x.v.runner.tags)
    for (const f of x.roots) if (live(f)) damage += cardHints[f.id!]?.taggedSuccessMeat ?? 0
  return damage
}

function pay(b: Boundary, n: number) {
  const { x, budget } = b
  if (n > budget.credits + budget.runCredits) return
  const temporary = Math.min(n, budget.runCredits)
  const credits = budget.credits - n + temporary
  const v = spendRunCredits(x, x.server(b.site)!, temporary)
  return { ...b, budget: { ...budget, credits, runCredits: budget.runCredits - temporary },
    x: projectRun(x, { ...v, runner: { ...v.runner, credits } }) }
}

export { pay as payBoundary }

function counter(f: Face, name: string, n: number): Face {
  return { ...f, counters: { ...f.counters, [name]: n } }
}

function jackIncome(x: Context) {
  let credits = 0
  for (const f of x.v.rig) if (!f.suppressed && !f.facedown) credits += cardHints[f.id!]?.jackIncome ?? 0
  return credits
}

// Compare against the lowest affordable balance after a safe breach.
// Only the temporary purse expires. Unspent rig counters have value
// on the next run, even when both are shown together as runCredits.
export function dominatesJack(jack: Boundary, success: Boundary, through?: StealBudget) {
  if (jack.kind !== 'jack' || success.kind !== 'access' && success.kind !== 'reward') return false
  if (!through) {
    // A success payout can cover the whole trash on a known remote.
    // Compare the actual remainder before abandoning it for a cheaper
    // trash on a second run. Unpriced reactions cannot prove dominance.
    const site = success.x.server(success.site)
    if (!site || !remote(site) || site.root.length !== 1 || !site.root[0].rezzed ||
        cardHints[success.via]?.alternateAccess || success.budget.credits <= jack.budget.credits) return false
    const result = accessResult(success, site.root[0])
    if (result?.kind !== 'trash') return false
    success = result.boundary
    through = success.budget
  }
  const before = jack.budget
  if (before.runCredits - through.runCredits > (jack.x.v.run?.credits ?? 0)) return false
  if (through.credits + through.afterRun <= before.credits + before.afterRun + jackIncome(jack.x)) return false
  const a = jack.x.v.runner, b = success.x.v.runner
  return through.clicks >= before.clicks && through.hand - endDamage(success.x, success.via) >= before.hand &&
    b.handSize >= a.handSize && (b.tags ?? 0) <= (a.tags ?? 0)
}

// Close only after resolving any access. Neither the temporary run
// purse nor the first-success rewards can be used a second time.
export function closeRun(b: Boundary, budget = b.budget, points = 0): Context | undefined {
  const { x, site, kind, via } = b
  const s = x.server(site)!
  const v = spendRunCredits(x, s, b.budget.runCredits - budget.runCredits)
  const success = kind === 'access' || kind === 'reward'
  const h = cardHints[via]
  const core = coreAtEnd(via)
  let damage = success ? endDamage(x, via) : core
  let credits = Math.max(0, budget.credits + budget.afterRun)
  if (kind === 'jack') {
    for (const f of v.corp.scored) if (!f.suppressed) damage += cardHints[f.id!]?.jackDamage ?? 0
    credits += jackIncome(x)
  }
  if (!success) {
    for (const f of s.root) if (live(f)) damage += cardHints[f.id!]?.failedRunNet ?? 0
  }
  if (budget.hand < damage && !flatlineBlocked(v)) return
  const runner = { ...v.runner, points: v.runner.points + points, credits, clicks: budget.clicks,
    hand: grip(v.runner.hand, Math.max(0, budget.hand - damage), !!damage || budget.hand < b.budget.hand),
    handSize: v.runner.handSize - core }
  const m = { ...x.m, runCard: undefined, attempt: undefined, boundary: undefined }
  if (success) {
    m.success = true
    m.reached = { ...m.reached, [site]: true }
  }
  const centralRuns = success && !remote(s) && !v.centralRuns?.includes(site)
    ? [...v.centralRuns ?? [], site] : v.centralRuns
  // The access estimate already includes Medium's pending counter.
  const rig = success ? v.rig.map(f => {
    const access = cardHints[f.id!]?.access
    return v.phase !== 'access' && !f.facedown && !f.suppressed && access?.when === 'growing' && access.server === site
      ? counter(f, 'virus', 1 + counters(f, 'virus')) : f
  }) : v.rig
  if (success && h?.breakerBankOnSuccess && v.runSource) {
    const id = backs.get(via)
    if (id && cardHints[id]?.runCredit === 'breaker')
      rig.push({ id, uid: v.runSource.uid, counters: { credit: h.breakerBankOnSuccess } })
  }
  const actions = v.actions.filter(a => a.kind === 'ability' &&
    rig.some(f => f.uid === a.card && !f.facedown && !f.suppressed))
  const turnSetup = { ...x.turnSetup, futureMenu: true }
  return projectRun({ ...x, turnSetup, runBoost: undefined, rootRezzesResolved: undefined }, { ...v, runner, rig, centralRuns, phase: 'action',
    successfulRun: success || v.successfulRun || undefined, run: undefined, runSource: undefined,
    actions, accessing: undefined, focus: undefined }, m)
}

// A successful run can still be restricted to one installed card.
// Preserve every other root and pile and pay only for that copy.
export function restrictedTrash(b: Boundary, source: Face): Boundary | undefined {
  const take = accessResult({ ...b, kind: 'access' }, source)
  if (take?.kind === 'trash')
    return { ...take.boundary, kind: 'reward', removed: source.id }
}

function restrictedLeave(b: Boundary, source: Face): Boundary | undefined {
  const left = accessResult({ ...b, kind: 'access' }, source, 0, undefined, 'leave')
  if (left?.kind === 'leave') return { ...left.boundary, kind: 'reward' }
}

// Resume at the last optional installed trash. Success rewards, earlier
// accesses and any trace bids are already reflected in the live balances.
export function finalTrash(p: Passage, trash: Action, leave: Action) {
  const { x, via, carry } = p, { v } = x
  const site = x.server(v.run!.server)!, f = v.focus
  if (!f?.id || !site.root.some(t => t.uid === f.uid) ||
      cardHints[f.id]?.accessEffect || cardHints[via]?.alternateAccess ||
      cardHints[via]?.runIncome?.perAccess) return []
  const budget = { ...p.budget, afterRun: afterRunIncome(via, site, 0) }
  const b: Boundary = { kind: 'access', site: site.id, x, via, carry, budget }
  const paid = accessResult(b, f)
  if (paid?.kind !== 'trash' || paid.points || paid.boundary.budget.credits !== trash.poolAfter) return []
  const kept = restrictedLeave(b, f)
  return kept ? [{ action: trash, b: paid.boundary }, { action: leave, b: kept }] : []
}

function arrive(b: Boundary, p: Passage, s: Server, options: Boundary[], pending?: Boundary[]) {
  const success = successSite(b.x.v, s, b.via)
  if (success !== s) {
    const v = b.x.v
    b = { ...b, site: success.id, x: projectRun(b.x, { ...v, run: { ...v.run!, server: success.id } }) }
    s = success
  }
  const { x, budget, via } = b
  const { v } = x, r = v.runner, h = cardHints[via]
  const step = centralStep(x, s)
  let net = 0, core = 0
  for (const f of s.root) if (live(f)) {
    net += cardHints[f.id!]?.successNet ?? 0
    if (!budget.clicks) core += cardHints[f.id!]?.lastClickCore ?? 0
  }
  const hand = budget.hand
  const draw = successDraw(x) + Number(via === 'jailbreak' && (x.m.runs?.[s.id] ?? 1) <= 1)
  const result = afterSuccess(x, s, { grip: hand, shield: 0, atAccess: hand + draw },
    { grip: hand, damage: net + core, clicks: budget.clicks })
  const damage = net + core + (result?.successDamage ?? 0) + Number(step === 3)
  if (!result || damage > hand) return
  const earned = result.buffer + damage - hand
  const drawn = earned ? Math.min(r.deck, availableDraws(x), earned) : 0
  const bonus = historicalIncome(x, s) + (h?.runIncome?.success ?? 0)
  const clicks = result.clicks
  const corp = { ...v.corp, credits: Math.max(0, v.corp.credits - Number(step === 4)) }
  if (!corp.identity.suppressed && s.id === 'hq' && corp.identity.face && cardHints[corp.identity.id!]?.runEntry)
    corp.identity = { ...corp.identity, face: 0 }
  const runner = { ...r, hand: grip(r.hand, hand + drawn - damage, damage > 0),
    credits: r.credits + bonus, clicks, deck: r.deck - drawn, handSize: r.handSize - core,
    identity: step ? counter(r.identity, 'power', step % 6) : r.identity }
  if (!remote(s) && r.other.length && !v.centralRuns?.length &&
      !x.m.reached?.hq && !x.m.reached?.rd && !x.m.reached?.archives) {
    runner.other = r.other.map(f => {
      const charge = cardHints[f.id!]?.chargeOnCentralSuccess
      if (!charge || f.suppressed || f.otherZone !== 'resolving') return f
      const balance = counters(f, 'credit') + 1
      const back = backs.get(f.id!)
      if (balance !== charge || !back) return counter(f, 'credit', balance)
      runner.credits += balance
      return { ...counter(f, 'credit', 0), id: back }
    })
  }
  const rig = v.rig.map(f => {
    if (f.suppressed || f.facedown) return f
    const trigger = cardHints[f.id!]?.virus?.onSuccess
    if (trigger === 'any' || trigger === s.id || trigger === 'central' && !remote(s))
      return counter(f, 'virus', 1 + counters(f, 'virus'))
    if (f.id === 'temujin_contract' && x.m.marks?.[f.uid] === s.id)
      return counter(f, 'credit', Math.max(0, counters(f, 'credit') - 4))
    return f
  })
  const opens = (f: Face) => live(f) && (s.id === 'hq' && cardHints[f.id!]?.locksRemoteUntilHQ ||
    cardHints[f.id!]?.powerToll?.loseOnCentral && counters(f, 'power'))
  const servers = !remote(s) && x.roots.some(opens) ? v.servers.map(t => ({ ...t, root: t.root.flatMap(f => {
    if (!opens(f)) return [f]
    if (cardHints[f.id!]?.locksRemoteUntilHQ) {
      corp.discard = [...corp.discard, f]
      return []
    }
    return [counter(f, 'power', counters(f, 'power') - 1)]
  }) })) : v.servers
  const next = projectRun(x, { ...v, runner, corp, rig, servers, phase: 'success', run: { ...v.run!, phase: 'success', ice: undefined } })
  if (drawn) next.projectedDraws = (x.projectedDraws ?? 0) + drawn
  const carry = clicks > budget.clicks ? { ...b.carry, gainedClick: true } : b.carry
  const locked = p.noSpend ? runner.credits : 0
  const afterRun = locked + afterRunIncome(via, s, 0) - p.successLoss
  const reached: Boundary = { ...b, x: next, carry, kind: 'reward',
    budget: { ...budget, credits: runner.credits - locked, hand: runner.hand.length, clicks, afterRun } }

  if (h?.skipsCentralAccess || v.run?.replacement) {
    options.push(reached)
    return
  }
  const marked = !x.m.reached?.[s.id] && v.choices?.find(c => c.server === s.id &&
    cardHints[c.id]?.firstMarkedBreach && rig.some(f => f.uid === c.source && !f.suppressed && !f.facedown))
  if (marked) {
    if (h?.breachDrain || h?.replaceBreach) return
    reached.budget.afterRun += cardHints[marked.id]!.firstMarkedBreach!
    options.push(reached)
    return
  }
  const drain = h?.breachDrain
  if (drain && v.runSource?.uid && s.id === 'hq') {
    const source = v.runSource.uid, choices = b.choices ?? []
    const n = Math.min(corp.credits, drain.limit)
    const gain = drain.gain * n
    options.push({ ...reached, choices: [...choices, { source, mode: n }],
      x: projectRun(next, { ...next.v, corp: { ...corp, credits: corp.credits - n },
        runner: { ...runner, tags: (runner.tags ?? 0) + (drain.tags ?? 0), credits: runner.credits + gain } }),
      budget: { ...reached.budget, afterRun: afterRun + gain } })
    reached.choices = [...choices, { source, mode: 'breach' }]
  }
  if (p.noAccess) return
  const trace = accessTrace(next, s, corp.credits)
  // Keep the cheap, conservative quote. In the joint search a paid
  // defense here may open another server. Commit to the approach
  // toll and breach before letting the Runner see the Corp's bid.
  if (pending && trace?.tie && reached.budget.clicks && corp.credits > 0 &&
      corp.credits <= 12 && !traceFunds(next.v).corp &&
      !corp.other.some(f => !f.suppressed && cardHints[f.id!]?.currentEffect === 'traceOrder') &&
      !corp.scored.some(f => !f.suppressed && cardHints[f.id!]?.ignoreFirstTraceLink))
    pending.push(reached)
  accessOptions(reached, p, options, trace)
}

function accessOptions(reached: Boundary, p: Passage, options: Boundary[],
    trace: ReturnType<typeof accessTrace>, observed = false) {
  const next = reached.x, corp = next.v.corp, s = next.server(reached.site)!, h = cardHints[reached.via]
  const fee = remote(s) && s.root.length && !corp.identity.suppressed
    ? cardHints[corp.identity.id!]?.remoteAccessCost ?? 0 : 0
  let access = reached
  if (trace?.tie) {
    const limited = fee ? pay(reached, fee) : reached
    if (limited && (!h?.alternateAccess || h.alternateAccess.changesSuccess)) {
      const removed = restrictedTrash(limited, trace.guard)
      if (removed) options.push(removed)
      const kept = observed && restrictedLeave(limited, trace.guard)
      if (kept) options.push(kept)
    }
    const cost = trace.price(next.v.run?.credits ?? 0)
    const paid = !p.noSpend && pay(reached, cost)
    if (!paid) return
    const rig = spendTracePool(paid.x.v.rig, trace.tie - cost)
    access = rig === paid.x.v.rig ? paid : { ...paid, x: projectRun(paid.x, { ...paid.x.v, rig }) }
  }
  const funded = fee ? pay(access, fee) : access
  if (funded) {
    if (h?.runIncome?.perAccess && s.id === 'rd' && corp.deck) funded.budget.afterRun += h.runIncome.perAccess
    options.push({ ...funded, kind: 'access' })
  }
  else options.push(reached)
}

// Every possible bank bid, including zero. The Runner observes it
// before choosing full access, removal, or keeping the cash.
export function* traceReplies(p: Passage, b: Boundary) {
  const { v } = b.x
  for (let boost = 0; boost <= v.corp.credits; boost++) {
    const credits = v.corp.credits - boost
    const x = boost ? projectRun(b.x, { ...v, corp: { ...v.corp, credits } }) : b.x
    const options: Boundary[] = []
    accessOptions({ ...b, x, choices: undefined }, p, options, accessTrace(x, x.server(b.site)!, credits, boost), true)
    yield { x, options }
  }
}

// An optional Corp stop is not a guaranteed safe exit for the Runner.
// Leave unresolved choices to ordinary play instead of choosing for them.
export function runBoundary(p: Passage, pending?: Boundary[]): Boundary[] {
  const { x, carry, via } = p
  const site = x.v.run!.server, s = x.server(site)!
  const budget = p.noSpend ? { ...p.budget, credits: 0, runCredits: 0, afterRun: p.budget.credits } : p.budget
  const b: Boundary = { x, budget, via, carry, site, kind: 'stop' }
  if (p.phase === 'stopped') return [b]
  const options: Boundary[] = []
  const scored = x.v.corp.scored
  const hidden = s.root.some(f => !f.rezzed && !f.suppressed && f.seenId &&
    (spec({ ...f, id: f.seenId })?.cost ?? 0) <= p.corp &&
    (cardHints[f.seenId]?.serverReactions && cardHints[f.seenId]?.restrictAccessTrace === undefined ||
      cardHints[f.seenId]?.jackProgram))
  if (hidden || !p.ahead && s.root.some(f => live(f) && cardHints[f.id!]?.serverReactions === 'passAllIce'))
    return options
  if ((p.phase === 'movement' || !s.ice.length) &&
      !s.root.some(f => live(f) && cardHints[f.id!]?.jackProgram) &&
      !scored.some(f => !f.suppressed && cardHints[f.id!]?.scoreTargets?.kind === 'preventJack' && counters(f, 'power')))
    options.push({ ...b, kind: 'jack' })
  if (p.ahead || scored.some(f => {
    const payment = cardHints[f.id!]?.endRunCounter
    return !f.suppressed && payment && counters(f, payment)
  })) return options
  let toll: Face | undefined
  for (const f of s.root) {
    if (!live(f)) continue
    const h = cardHints[f.id!], cost = h?.approachCost
    if (cost && (p.corp < cost.credits || x.v.corp.hand.length < cost.cards)) continue
    if (h?.approachToll) {
      if (toll) return options
      toll = f
    } else if (h?.serverReactions && h.restrictAccessTrace === undefined &&
        !h.successNet && !h.lastClickCore && !h.failedRunNet && !h.powerToll) return options
  }
  if (!toll) arrive(b, p, s, options, pending)
  else {
    const source = toll.uid, fee = cardHints[toll.id!]!.approachToll!
    options.push({ ...b, choices: [{ source, mode: 'end' }] })
    const paid = pay(b, fee.credits)
    if (paid) arrive({ ...paid, choices: [{ source, mode: 'pay' }] }, p, s, options, pending)
    if (budget.clicks >= fee.clicks) {
      const clicks = budget.clicks - fee.clicks, gain = clickIncome(x.v, fee.clicks)
      const runner = { ...x.v.runner, clicks, credits: x.v.runner.credits + gain }
      arrive({ ...b, x: projectRun(x, { ...x.v, runner }), choices: [{ source, mode: 'click' }],
        budget: { ...budget, clicks } }, p, s, options, pending)
    }
  }
  return options
}

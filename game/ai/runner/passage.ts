import { cards } from '../../catalog.ts'
import { cardHints, icePreview } from '../../registry.ts'
import type { Face, Server, SubEffect, View } from '../../types.ts'
import { breakPool, suppressesHosted } from '../breakDiscounts.ts'
import { indexFaces, type Context } from '../context.ts'
import { activeBreakers, bypassBlocked, encounterFee, iceEffects } from '../encounters.ts'
import { installDanger, passTag, runStartIce, stopsOnRez } from '../iceConditions.ts'
import { hasServerStealTax } from '../serverSteal.ts'
import { breakerFunds, clickIncome, fundsRun, publicRunCredits } from '../runEconomy.ts'
import { counters, iceBlank, spec, strength } from '../shared.ts'
import { limitedPayment } from '../specialBreakers.ts'
import { coreCost } from './core.ts'
import { bindRun } from './declarations.ts'
import { launchBudget, nextLayer, type Inventory } from './runs.ts'
import { bypassCount, secondBypassClicks, type StealBudget } from './targets.ts'

export type { Inventory }

/** At movement the Runner may jack out. Launch does not grant that choice.
 * A forced stop has paid for the encounter but does not pass that ice.
 * All balances are real. noSpend locks the pool until the run ends. */
export type Passage = {
  phase: 'launch' | 'movement' | 'stopped'
  ahead: number
  x: Context
  via: string
  carry: Inventory
  budget: StealBudget
  corp: number
  damage: number
  tags: number
  noSpend: boolean
  noAccess?: boolean
  successLoss: number
  taxed?: string[]
  bypass?: number
  iceRezzes?: number
}

// Keep unchanged zones shared. The search can then skip a jack-out
// that gained nothing and left the same defenses in place.
function mapChanges<T>(list: T[], update: (f: T) => T) {
  let changed: T[] | undefined
  for (let i = 0; i < list.length; i++) {
    const next = update(list[i])
    if (next !== list[i]) (changed ??= list.slice())[i] = next
  }
  return changed ?? list
}

// Preserve grants, counters and turn-long bonuses. A movement menu may
// still show broken rows from the last encounter, and boosts that will
// expire when the Runner jacks out.
function expireRun(f: Face): Face {
  if (f.subs?.some(s => s.broken || s.fired))
    f = { ...f, subs: f.subs.map(s => ({ ...s, broken: false, fired: false })) }
  if (f.runLimits?.some(t => t.used))
    f = { ...f, runLimits: f.runLimits.map(t => ({ ...t, used: false })) }
  if (f.suppressed?.until === 'run') f = { ...f, suppressed: undefined }
  if (f.strengthSources?.some(t => t.until === 'run')) {
    const expires = f.strengthSources.reduce((n, t) => n + (t.until === 'run' ? t.amount : 0), 0)
    f = { ...f, strength: strength(f) - expires, strengthSources: f.strengthSources.filter(t => t.until !== 'run') }
  }
  const hosted = f.hosted && mapChanges(f.hosted, expireRun)
  if (hosted !== f.hosted) f = { ...f, hosted }
  return f
}

function expireServer(s: Server) {
  const ice = mapChanges(s.ice, expireRun), root = mapChanges(s.root, expireRun)
  return ice === s.ice && root === s.root && !s.persistentUpgrades ? s : { ...s, ice, root, persistentUpgrades: undefined }
}

// Never let a closure on the original position resurrect a spent card.
export function projectRun(x: Context, v: View, m = x.m): Context {
  if (x.v.run && !v.run) v = { ...v, choices: v.choices?.filter(t => !t.leavesAtRunEnd),
    rig: mapChanges(v.rig, expireRun), servers: mapChanges(v.servers, expireServer) }
  let byUid: Map<string, Face> | undefined
  const face = (uid?: string) => uid ? (byUid ??= indexFaces(v)).get(uid) : undefined
  const breaker = x.runBoost && face(x.runBoost.breaker.uid)
  const servers = v.servers !== x.v.servers
  return { ...x, v, m, face, server: id => v.servers.find(s => s.id === id),
    roots: servers ? v.servers.flatMap(s => s.root) : x.roots,
    breakers: servers || v.rig !== x.v.rig ? activeBreakers(v) : x.breakers,
    runBoost: x.runBoost && breaker ? { ...x.runBoost, breaker } : x.runBoost }
}

function counter(f: Face, name: string, amount: number) {
  return { ...f, counters: { ...f.counters, [name]: counters(f, name) + amount } }
}

function consume(cards: Face[], amount: number, canPay: (f: Face) => boolean) {
  return !amount ? cards : cards.map(f => {
    const paid = canPay(f) && !f.suppressed && !f.facedown ? Math.min(amount, counters(f, 'credit')) : 0
    amount -= paid
    return paid ? counter(f, 'credit', -paid) : f
  })
}

// The engine's run purse expires, but counters on a card do not refill
// between two runs. Pay with the expiring money first.
export function spendRunCredits(x: Context, site: Server, spent: number): View {
  const { v } = x, run = v.run
  if (!run || spent <= 0) return v
  const balance = (run.credits ?? 0) - spent
  return { ...v, run: { ...run, credits: Math.max(0, balance) },
    rig: consume(v.rig, Math.max(0, -balance), f => fundsRun(f, site)) }
}

// No deterministic continuation may require a particular survivor of
// random damage. Unknown future draws contribute to count only.
export function grip(hand: Face[], size: number, random: boolean): Face[] {
  if (size === hand.length && !random) return hand
  return Array.from({ length: size }, (_, i) => !random && hand[i] || { uid: 'grip-' + i })
}

/** Start from a public action menu, or resume an actual movement without
 * repaying launch costs, drawing again, or granting fresh bad publicity. */
export function launch(x: Context, site: Server, via = '', carry?: Inventory): Passage | undefined {
  const live = x.v.run
  if (!live) x = bindRun(x, site, via)
  const { v, m } = x, { corp, runner } = v
  const held = publicRunCredits(v, site) - (corp.badPub ?? 0)
  const start = !live && launchBudget(x, site, via)
  if (!live && !start || live && live.server !== site.id) return
  const ahead = live ? live.traversal?.iceAhead ?? Math.max(0, live.position - 1) : site.ice.length
  const budget: StealBudget = { hand: runner.hand.length, clicks: runner.clicks, credits: runner.credits,
    runCredits: held + (live?.credits ?? 0), afterRun: 0 }
  let damage = 0, bypass = bypassCount(v, via)
  if (start) {
    const resolving = v.phase === 'choice' && v.focus?.id === via
    const event = start.event ? resolving ? v.focus : runner.hand.find(f => f.id === via) : undefined
    if (start.event && !event) return
    const offered = !via && !carry && v.actions.find(a => a.kind === 'run' && a.server === site.id)
    budget.credits -= Math.max(start.entry, offered ? offered.creditCost ?? 0 : 0) + start.drained
    budget.clicks = Math.min(start.clicks, runner.clicks - (offered ? offered.clickCost ?? 1 : 0))
    budget.runCredits = start.funding
    const core = event && !resolving ? coreCost(via) - (cardHints[via]?.selfCore ?? 0) : 0
    budget.hand = start.grip - start.damage
    damage = start.damage + core
    if (budget.credits < 0 || budget.clicks < 0 || budget.hand < 0 || runner.handSize < core) return
    const hand = event ? runner.hand.filter(f => f !== event) : runner.hand
    const drawn = Math.max(0, start.grip + core - hand.length)
    const servers = event ? mapChanges(v.servers, s => {
      const ice = mapChanges(s.ice, f => runStartIce(f, via))
      return ice === s.ice ? s : { ...s, ice }
    }) : v.servers
    const next: View = { ...v, servers, phase: 'initiation', runSource: event && { id: via, uid: event.uid },
      run: { server: site.id, phase: 'initiation', position: ahead, credits: budget.runCredits - held },
      runner: { ...runner, playedRunEvent: !!event || runner.playedRunEvent,
        clicks: budget.clicks, credits: budget.credits, handSize: runner.handSize - core,
        deck: runner.deck - drawn, hand: grip(hand, budget.hand, damage > 0) } }
    if (drawn) x = { ...x, projectedDraws: (x.projectedDraws ?? 0) + drawn }
    x = projectRun(x, next, { ...m, basicRun: !via || m.basicRun,
      runs: { ...m.runs, [site.id]: (m.runs?.[site.id] ?? 0) + 1 }, runCard: via })
  } else if (live) {
    if (!x.m.runs?.[site.id]) x = { ...x, m: { ...x.m, runs: { ...x.m.runs, [site.id]: 1 } } }
    via ||= v.runSource?.id ?? ''
    bypass = Math.max(0, bypassCount(v, via) - site.ice.slice(ahead).filter(f => f.rezzed).length)
  }
  const iceRezzes = live && cardHints[via]?.maxIceRezzes !== undefined
    ? site.ice.slice(ahead).filter(f => f.rezzed).length : 0
  // Counters and discarded tools are already reflected on the board.
  // Rebuild for newly installed/charged tools, a new grip and per-run
  // limits. A mid-run resume preserves its existing encounter inventory.
  const inventory = live && carry ? carry : {
    pool: breakPool(x), breakerBank: breakerFunds(x.v), gainedClick: carry?.gainedClick,
  }
  return { phase: live?.phase === 'movement' ? 'movement' : 'launch', ahead, x, via, bypass, iceRezzes,
    budget, corp: corp.credits, carry: inventory,
    damage, tags: 0, noSpend: !!live?.noSpend, noAccess: !!(live?.noAccess || live?.noSteal), successLoss: 0 }
}

function withIce(v: View, site: Server, ice: Face) {
  return { ...v, servers: v.servers.map(s => s.id !== site.id ? s :
    { ...s, ice: s.ice.map(f => f.uid === ice.uid ? ice : f) }) }
}

function lose(x: Context, hand: number, tags: number, damage: number) {
  const r = x.v.runner
  return { ...r, hand: grip(r.hand, hand, damage > 0), tags: (r.tags ?? 0) + tags }
}

type Layer = NonNullable<ReturnType<typeof nextLayer>>

// Apply the same physical expenditures to the seat view and inventory:
// later abilities can inspect the actual counters or install a fresh copy.
function spendLayer(p: Passage, site: Server, ice: Face, q: Layer) {
  const x = q.after, used = q.layer.used
  let v = spendRunCredits(x, site, p.budget.runCredits - q.runCredits)
  const removed: Face[] = []
  function charge(f: Face): Face[] {
    const n = used?.[f.uid]
    if (!n) return [f]
    const rule = cardHints[f.id!]?.discount
    const name = rule?.counter ?? (rule ? 'trash' : limitedPayment(f))
    if (!name) return [f]
    if (name === 'power' && !rule && q.pool.limits?.[f.uid] !== undefined)
      return [{ ...f, strength: strength(f), counters: { ...f.counters, power: q.pool.limits[f.uid] } }]
    if (name !== 'trash') return [counter(f, name, -n * (rule?.cost ?? 1))]
    removed.push(f)
    return []
  }
  const restricted = p.carry.breakerBank - q.breakerBank
  let rig = consume(v.rig, restricted, f => cardHints[f.id!]?.runCredit === 'breaker')
  if (used && rig.some(t => used[t.uid])) rig = rig.flatMap(charge)
  if (ice.hosted && (q.layer.local || ice.hosted.some(t => used?.[t.uid]))) {
    const hosted = consume(ice.hosted, q.layer.local, f => cardHints[f.id!]?.runCredit === 'hostBreaker')
    v = withIce(v, site, { ...ice, hosted: hosted.flatMap(charge) })
  }
  // A shared payment can come from another program, even one hosted
  // on another server. The next launch rebuilds from these counters.
  const virus = q.pool.virus
  if (virus?.breakers.some(uid => used?.[uid])) {
    const balances = new Map(virus.sources.map(({ uid }, i) => [uid, virus.remaining[i]]))
    function debit(f: Face): Face {
      const n = balances.get(f.uid)
      if (n !== undefined && n < counters(f, 'virus')) f = counter(f, 'virus', n - counters(f, 'virus'))
      return f.hosted ? { ...f, hosted: f.hosted.map(debit) } : f
    }
    rig = rig.map(debit)
    v = { ...v, servers: v.servers.map(s => s.ice.some(t => t.hosted) ? { ...s, ice: s.ice.map(debit) } : s) }
  }
  const r = lose(x, q.grip - q.damage, q.tags, q.damage)
  if (removed.length) {
    r.discard = [...r.discard, ...removed]
    r.memory = Math.max(0, (r.memory ?? 0) - removed.reduce((sum, f) => sum + (spec(f).memory ?? 0), 0))
  }
  return { ...v, rig, corp: { ...v.corp, credits: q.bankAtSuccess },
    runner: { ...r, credits: r.credits - q.spent + q.rebate, clicks: q.clicks } }
}

function balance(p: Passage, x: Context): Passage {
  const { runner, corp, run } = x.v
  const site = x.server(run!.server)!
  return { ...p, x, corp: corp.credits, budget: { ...p.budget, hand: runner.hand.length,
    credits: runner.credits, clicks: runner.clicks, runCredits:
      (run?.credits ?? 0) + publicRunCredits(x.v, site) - (corp.badPub ?? 0) } }
}

function rezLayer(p: Passage, site: Server, face: Face, id: string, fee: number, keepHand = false) {
  if (face.rezzed || fee < 0 || !icePreview[id] || face.seenId && face.seenId !== id) return
  const { x } = p
  const runner = x.v.runner.identity
  let ice: Face = { ...face, id, rezzed: true, facedown: false }
  const hint = iceBlank(ice) ? undefined : cardHints[id]
  const hit = hint?.rezDamage
  const tag = Number(hint?.runTag === 'rez')
  if (!iceBlank(ice) && icePreview[id]?.onRez &&
      !(hit || tag || hint?.stopOnRezUnless || hint?.passPowerTagCost || hint?.rezTrash || hint?.rezLockClicks)) return
  if (hint?.passPowerTagCost) ice = counter(ice, 'power', 1)
  const trash = hit && !keepHand && (hit.trashHQ ?? 0) <= x.v.corp.hand.length ? hit.trashHQ ?? 0 : 0
  const damage = hit && (trash || !hit.trashHQ) ? hit.net : 0
  if (damage > p.budget.hand) return
  const v = withIce(x.v, site, ice)
  // Restricted rez credits cannot pay an upgrade or a scoring action.
  for (const root of x.roots) {
    if (!fee || !root.rezzed || root.suppressed || !cardHints[root.id!]?.recurringForIceRez) continue
    const n = Math.min(fee, counters(root, 'credit'))
    if (!n) continue
    fee -= n
    v.servers = v.servers.map(s => s.root.includes(root)
      ? { ...s, root: s.root.map(f => f === root ? counter(f, 'credit', -n) : f) } : s)
  }
  if (fee > p.corp) return
  // Price the lock without relying on the Corp to derez any particular
  // defense. Likewise, none of several legal trash targets is guaranteed
  // to survive. Don't credit extra free MU or a particular heap target.
  if (hint?.rezLockClicks && x.v.servers.some(s => s.root.some(t => t.rezzed) || s.ice.some(t => t.rezzed)))
    v.choices = [...v.choices ?? [], { id, source: ice.uid, effect: '' }]
  if (hint?.rezTrash) {
    const removed = new Set<string>()
    const survives = (t: Face) => {
      if (!t.id || t.facedown || !spec(t).subtypes.includes(hint.rezTrash!)) return true
      removed.add(t.uid)
      return false
    }
    v.rig = v.rig.filter(survives)
    v.servers = v.servers.map(s => ({ ...s, ice: s.ice.map(t =>
      t.hosted?.length ? { ...t, hosted: t.hosted.filter(survives) } : t) }))
    const pool = p.carry.pool
    p = { ...p, carry: { ...p.carry, pool: { ...pool, tools: pool.tools.filter(t => !removed.has(t.uid)) } } }
  }
  const m = cardHints[runner.id!]?.firstIceTax ? { ...x.m, usedTools: [...x.m.usedTools ?? [], runner.uid] } : x.m
  const corp = { ...v.corp, credits: p.corp - fee }
  if (trash) {
    corp.hand = corp.hand.slice(trash)
    corp.discard = [...corp.discard, ...Array.from({ length: trash }, (_, i) => ({ uid: ice.uid + '-discard-' + i }))]
  }
  const next = projectRun(x, { ...v, corp, runner: lose(x, p.budget.hand - damage, tag, damage) }, m)
  if (trash) {
    const displacedHQ = [...x.turnSetup?.displacedHQ ?? [], ...x.opponent?.held ?? []]
    next.turnSetup = { ...next.turnSetup, displacedHQ }
    if (next.opponent) next.opponent = { ...next.opponent, held: undefined }
  }
  return balance({ ...p, damage: p.damage + damage, tags: p.tags + tag, iceRezzes: (p.iceRezzes ?? 0) + 1,
    phase: stopsOnRez(x, { ...face, id }) ? 'stopped' : p.phase }, next)
}

function payLayer(p: Passage, site: Server, ice: Face, q: Layer) {
  const v = spendLayer(p, site, ice, q)
  const crew = q.pool.usedCrew?.filter(uid => !q.after.m.usedTools?.includes(uid))
  const m = crew?.length ? { ...q.after.m, usedTools: [...q.after.m.usedTools ?? [], ...crew] } : q.after.m
  const x = projectRun(q.after, v, m)
  return balance({ ...p, damage: p.damage + q.damage, tags: p.tags + q.tags,
    successLoss: p.successLoss + q.successLoss, noSpend: q.noSpend,
    taxed: q.layer.taxed && [...q.layer.taxed],
    carry: { ...p.carry, pool: q.pool, breakerBank: q.breakerBank } }, x)
}

// Price each observable pool balance. Even an intermediate bid could
// pay for the next ice while leaving too little to take with a drain.
// Keep budgeting for any hosted trace credits the Corp could also use.
function* traceBids(q: Layer): Generator<Layer> {
  const trace = q.layer.trace
  if (!trace) return yield q
  for (let bank = trace.bank; bank >= 0; bank--) {
    const saved = Math.min(bank, trace.cost)
    // Undo the last pool payments first, then the run-only credits.
    const cash = Math.min(saved, trace.cash)
    yield { ...q, bankAtSuccess: bank, spent: q.spent - cash, runCredits: q.runCredits + saved - cash }
  }
}

/** Each yield is a modeled response. Undefined leaves that branch unproved. */
export function* iceReplies(p: Passage, rez?: { id: string; fee: number; keepHand?: boolean }): Generator<Passage | undefined> {
  if (!p.ahead || p.phase === 'stopped') return yield undefined
  let x = p.x, site = x.server(x.v.run!.server)!
  const i = p.ahead - 1
  let ice = site.ice[i]
  if (!ice) return yield undefined
  if (rez) {
    const next = rezLayer(p, site, ice, rez.id, rez.fee, rez.keepHand)
    if (!next || next.phase === 'stopped') return yield next
    p = next
    x = p.x
    site = x.server(site.id)!
    ice = site.ice[i]
  }
  const h = ice.rezzed && !iceBlank(ice) ? cardHints[ice.id!] : undefined
  const pass = h?.passIce
  if (pass?.swap) return yield undefined
  if (ice.rezzed) {
    const second = p.bypass === 1 && site.ice.some((f, n) => n > i && f.rezzed)
    const fee = second ? secondBypassClicks(p.via) : 0
    const skip = ((p.bypass ?? 0) > 0 && fee <= p.budget.clicks || p.via === 'spear_phishing' && !i) && !bypassBlocked(ice, site)
    if (skip && fee) {
      x = projectRun(x, { ...x.v, runner: { ...x.v.runner, clicks: p.budget.clicks - fee,
        credits: p.budget.credits + clickIncome(x.v, fee) } })
      p = balance(p, x)
    }
    if (!skip) {
      if (p.noSpend) return yield undefined
      if (h?.encounterCredits) x = projectRun(x, { ...x.v, corp: { ...x.v.corp, credits: p.corp + h.encounterCredits } })
      const q = nextLayer(x, site, p.via, p.budget, p.carry, p.ahead, p.taxed)
      if (!q) {
        const rows = iceEffects(ice, site, x.v)
        if (!encounterFee(ice) && !icePreview[ice.id!]?.encounterLoss && !h?.advancedEncounterDamage &&
            rows.length && rows.every(fx => fx?.end === 'run' && Object.keys(fx).length === 1))
          return yield balance({ ...p, phase: 'stopped' }, x)
        return yield undefined
      }
      if (q.clicks < 0 || q.grip < q.damage || p.budget.credits < Math.max(q.spent, q.upfront)) return yield undefined
      for (const bid of traceBids(q)) {
        const paid = payLayer(p, site, ice, bid)
        if (q.layer.restore) yield* restoreDefense(paid, q.layer.restore)
        else yield* finishEncounter(paid, q.layer.broken)
      }
      return
    }
  }
  yield* finishEncounter(p, false)
}

// A faceup copy leaving Archives identifies the new facedown root.
// Enumerate only complete sets of observable replies. A hidden HQ
// choice or an unpriced install trigger can't stand in for a decline.
function* restoreDefense(p: Passage, fx: SubEffect): Generator<Passage | undefined> {
  const { x } = p, { v } = x, { corp, runner, servers } = v
  const site = x.server(v.run!.server)!
  if (fx.installFrom !== 'archives' && (fx.installFrom !== 'hqArchives' ||
      installDanger(x, site, { installFrom: 'hq' }))) return yield undefined
  const reacts = (f: Face) => !f.facedown && !f.suppressed && cardHints[f.id!]?.installListener
  if (reacts(corp.identity) || reacts(runner.identity) ||
      [corp.scored, runner.scored, corp.other, runner.other, v.rig, x.roots].some(zone => zone.some(reacts)) ||
      servers.some(s => s.ice.some(reacts))) return yield undefined
  const copies = new Map<string, Face>()
  for (const f of corp.discard) {
    if (!f.id || f.facedown) return yield undefined
    const card = spec(f), hint = cardHints[f.id]
    if (card.type === 'operation') continue
    if (card.type !== 'upgrade' || hint?.specialPlacement || card.subtypes.includes('region') ||
        card.unique && x.roots.some(t => t.id === f.id) ||
        !hasServerStealTax(f.id) && hint?.restrictAccessTrace === undefined) return yield undefined
    copies.set(f.id, f)
  }
  if (!copies.size) return yield undefined
  for (const [id, copy] of copies) {
    const moved = { ...corp, discard: corp.discard.filter(f => f !== copy) }
    const guard: Face = { uid: copy.uid, id, seenId: id, facedown: true }
    const room: Server = { id: 'remote-' + servers.length, label: '', root: [], ice: [] }
    // A defense installed elsewhere matters on a later visit too.
    for (const dest of [site, ...servers.filter(s => s !== site), room]) {
      const guarded = { ...dest, root: [...dest.root, guard] }
      const placed = dest === room ? [...servers, guarded] : servers.map(s => s === dest ? guarded : s)
      const next = projectRun(x, { ...v, corp: moved, servers: placed })
      yield* finishEncounter({ ...p, x: next }, false)
    }
  }
  if (!fx.installRequired) yield* finishEncounter(p, false)
}

function* finishEncounter(p: Passage, broken: boolean) {
  let { x } = p
  const site = x.server(x.v.run!.server)!, ice = site.ice[p.ahead - 1]
  if (ice.rezzed) {
    const runner = x.v.runner.identity, identity = cardHints[runner.id!]
    const used = identity?.firstEncounterType || p.carry.pool.tools.some(t => t.uid === runner.uid && !t.uses)
    if (used && !x.m.usedTools?.includes(runner.uid))
      x = { ...x, m: { ...x.m, usedTools: [...x.m.usedTools ?? [], runner.uid] } }
    p = { ...p, bypass: Math.max(0, (p.bypass ?? 0) - 1) }
  }
  if (ice.rezzed && passTag(ice, p.corp)) yield finishLayer(p, x, site, ice, broken, true)
  yield finishLayer(p, x, site, ice, broken, false)
}

function finishLayer(p: Passage, x: Context, site: Server, ice: Face, broken: boolean, tagged: boolean) {
  const i = p.ahead - 1
  const h = ice.rezzed && !iceBlank(ice) ? cardHints[ice.id!] : undefined
  const pass = h?.passIce
  const net = pass?.net ?? 0
  if (net > p.budget.hand) return
  const tags = Number(tagged) + Number(p.budget.hand >= (pass?.tagAtGrip ?? Infinity))
  if (tagged) ice = counter(ice, 'power', -1)
  const bank = p.corp + (pass?.credits ?? 0) - (tagged ? h!.passPowerTagCost! : 0)
  const r = lose(x, p.budget.hand - net, tags, net)
  let gainedClick = p.carry.gainedClick
  if (ice.hosted && (!ice.rezzed || !suppressesHosted(ice))) {
    const hosted = ice.hosted.filter(f => {
      const effect = cardHints[f.id!]?.passHost
      if (!effect || f.suppressed || f.facedown) return true
      r.credits += effect.credits ?? 0
      r.clicks += effect.clicks ?? 0
      const returned = effect.returnOnRepeat && (gainedClick || f.turnLimits?.[0]?.used)
      if (effect.clicks) gainedClick = true
      if (!returned) return true
      r.hand = [...r.hand, { uid: f.uid, id: f.id }]
      r.memory = Math.max(0, (r.memory ?? 0) - (spec(f).memory ?? 0))
      return false
    })
    if (hosted.length !== ice.hosted.length) ice = { ...ice, hosted }
  }
  if (broken && pass?.flipIfFullyBroken) {
    const id = pass.flipIfFullyBroken
    ice = { ...ice, id, iceTypes: undefined, subs: undefined,
      strength: strength(ice) + (cards[id].strength ?? 0) - (spec(ice).strength ?? 0) }
  }
  const tax = site.root.reduce((n, t) =>
    n + (t.rezzed && !t.suppressed ? cardHints[t.id!]?.serverTax?.perIce ?? 0 : 0), 0)
  const temporary = Math.min(p.budget.runCredits, tax)
  if (tax && p.noSpend || tax > temporary + r.credits) return
  r.credits -= tax - temporary
  const view = spendRunCredits(x, site, temporary)
  const v = ice === site.ice[i] ? view : withIce(view, site, ice)
  const noSteal = !!pass?.noAccessActionWithoutClick && r.clicks === 0
  const moved = projectRun(x, { ...v, runner: r, phase: 'movement', corp: { ...v.corp, credits: bank },
    run: { ...v.run!, position: i + 1, ice: ice.uid, phase: 'movement', traversal: { iceAhead: i, reached: false },
      ...(p.noSpend && { noSpend: true }), ...(noSteal && { noSteal: true }) } })
  return balance({ ...p, ahead: i, phase: 'movement', damage: p.damage + net, tags: p.tags + tags,
    noAccess: p.noAccess || noSteal,
    carry: { ...p.carry, gainedClick } }, moved)
}

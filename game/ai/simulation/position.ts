/** Offline, seat-perspective positions. Nothing in this module takes a live
 * Match, a real seed, or the other player's private observations. */
import { knownCards } from '../revealed.ts'
import { remote } from '../shared.ts'
import { cards, deckCopies, decks, type Deck } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { eventCursor } from '../../engine/eventWindow.ts'
import { attachInstalled } from '../../engine/pieces.ts'
import { turnChoice } from '../../engine/persistentChoices.ts'
import { openingSerial, removedCopy, type Puzzle, type Slot } from '../../puzzles/types.ts'
import type { Action, Face, View } from '../../types.ts'
import { corpDeal } from '../../heist/corp.ts'
import { bossFor, divisions, factionFor, factionKeys, lineups, type CorpKey, type IceClass } from '../../heist/plans.ts'
import { heistEdition, runnerIds, type Heist, type Site } from '../../heist/model.ts'
import { runnerFor } from '../../heist/kits.ts'
import { heistCardIds } from '../../heist/physical.ts'
import { registry } from '../../registry.ts'
import { runnerLists, runnerPools, sparLists, visibleGear } from './priors.ts'
import type { Context } from '../context.ts'
import type { Memory } from '../memory.ts'
import type { OpponentList } from '../opponent.ts'

const classes: IceClass[] = ['barrier', 'code gate', 'sentry']

// Use a separate generator for the hypothetical order. A handle is an
// address only. Its bits, the live shuffle and the deal index are never inputs.
function generator(index: number, turn: number) {
  let s = Math.imul(index + 1, 0x9e3779b9) ^ Math.imul(turn, 0x85ebca6b)
  return () => {
    s ^= s << 13
    s ^= s >>> 17
    s ^= s << 5
    return (s >>> 0) / 4294967296
  }
}
function shuffle<T>(array: T[], rand: () => number) {
  for (let i = array.length - 1; i > 0; i--) {
    const j = Math.floor(rand() * (i + 1))
    ;[array[i], array[j]] = [array[j], array[i]]
  }
  return array
}
function subtract(pool: string[], faces: Face[]) {
  for (const f of faces) if (f.id && !heistCardIds.has(f.id)) {
    const i = pool.indexOf(f.id)
    if (i === -1) return false
    pool.splice(i, 1)
  }
  return true
}

function scenario(v: View, corp: CorpKey, commander: boolean, security?: Heist['security']): Heist {
  const h = v.heist!, systems = h.systems!
  const runner = runnerIds.find(r => runnerFor({ runner: r, edition: heistEdition }).identity === v.runner.identity.id)
  const sites: Site[] = [
    ...systems.runner.map(system => ({ job: 'warehouse' as const, system, loot: '', result: 'stolen' as const })),
    ...systems.corp.map(system => ({ job: 'relay' as const, system, loot: '', result: 'lost' as const })),
  ]
  const edition = h.edition === 15 ? 15 : heistEdition
  return { job: 'hq', stage: edition === 15 ? 3 : 4, edition, first: 'warehouse', attempt: 2, security: commander ? 4 : (security ?? 1),
    corp, runner, sites, rule: 'surveillance', caches: 0, intel: [], loot: [],
    signature: h.centralRuns ? 'jeitinho' : 'docklands_pass',
    gear: systems.probe ? [systems.probe.id] : undefined,
    dossier: { plan: h.plan, ice: h.ice } }
}

export type Evidence = {
  // Explicitly supplied in offline open-list matches only. Heist and the
  // historical sparring expert continue using their original public priors.
  registered?: OpponentList
  stack?: readonly string[]
  // Seen during opening setup. The current rig may have changed since.
  gear?: string[]
  security?: Heist['security']
  ice?: IceClass
  guards?: ReadonlyMap<string, string>
  remote?: (s: View['servers'][number]) => number
  hq?: number
}

// Use designed lists as priors, keeping only hypotheses consistent with
// the current projection. Deck order is sampled for BOTH seats.
export function information(x: Context, evidence: Evidence = {}) {
  const v = x.v, c = v.corp, r = v.runner, h = v.heist
  if (v.decision !== v.side || v.active !== v.side || v.phase !== 'action' || v.run || !v.decklist ||
      (h && (h.job !== 'hq' || (h.edition !== heistEdition && h.edition !== 15) || !h.systems)) || v.mission ||
      [...c.other, ...r.other].some(f => f.otherZone !== 'removed') || c.deckOrder || r.deckOrder) return
  if (evidence.registered && (h || !c.identity.id || !r.identity.id || v.winner || !v.actions.length)) return
  const boss = (k: CorpKey) => bossFor({ corp: k, security: 4, edition: heistEdition })?.identity === c.identity.id
  const faction = factionFor(c.identity.id) ?? factionKeys.find(boss)
  if (h && !faction) return
  const installed = v.servers.flatMap(s => [...s.ice, ...s.root])
  const attached = [...installed, ...v.rig].flatMap(host => (host.hosted ?? []).map(f => ({ f, host })))
  if (attached.some(({ f }) => f.hostedState !== 'installed' || !f.id || cards[f.id].side !== 'runner' || f.hosted?.length)) return
  const rig = [...v.rig, ...attached.map(({ f }) => f)]
  const owned = r.scored.filter(f => f.id && cards[f.id].side === 'runner')
  const stolen = r.scored.filter(f => !owned.includes(f))
  const visible = [...r.hand, ...r.discard, ...r.other, ...rig, ...owned]
  const runnerIsUs = v.side === 'runner'
  const pools = runnerPools(runnerIsUs ? [v.decklist] : evidence.registered ? [evidence.registered] :
    runnerLists(v, evidence.gear ?? visibleGear(v)),
    visible, r.deck + r.hand.filter(f => !f.id).length)
  if (!pools.length) return
  const commander = !!(h && faction && boss(faction))
  const scene = h && faction ? scenario(v, faction, commander, evidence.security) : undefined
  const granted = scene && bossFor(scene)?.scoredAgenda
  const scored = granted ? c.scored.filter(f => f.id !== granted) : c.scored
  const known = (f: Face) => !f.id && evidence.guards?.has(f.uid) ? { ...f, id: evidence.guards.get(f.uid) } : f
  const seen = [...c.hand, ...c.discard, ...c.other, ...scored, ...stolen, ...installed].map(known)
  const hypotheses: string[][] = []
  const lists: Record<string, number>[] = []
  if (!runnerIsUs) lists.push(v.decklist)
  else if (evidence.registered) lists.push(evidence.registered)
  else if (!scene || !faction || !h) lists.push(...sparLists(v, 'corp'))
  else {
    // At IV the visible commander replaces the raid identity. Keep every
    // compatible division until a report or a seen card rules one out.
    const ice = evidence.ice ?? h.ice
    for (const division of h.edition === 15 ? [faction] : lineups[faction]) {
      const { identity, plans } = divisions[division]
      if (!commander && identity !== c.identity.id) continue
      for (const [i, plan] of plans.entries()) for (const [j, cls] of classes.entries()) {
        if ((h.plan && plan !== h.plan) || (ice && cls !== ice)) continue
        const draw = Buffer.alloc(7)
        draw[0] = j
        draw[6] = i
        lists.push(corpDeal({ ...scene, division }, draw).corp.cards)
      }
    }
  }
  for (const list of lists) {
    const pool = deckCopies(list)
    if (!subtract(pool, seen) || pool.length !== seen.filter(f => !f.id).length + c.deck) continue
    hypotheses.push(pool)
  }
  if (!hypotheses.length) return
  // Reserve disclosed cards before any zone draws from these pools. Only
  // the R&D prefix can include gaps from filtered private looks.
  const held: string[] = [], top: string[] = []
  const revealed = knownCards(v, x.m)
  if (evidence.registered && revealed) {
    const hand = (runnerIsUs ? c : r).hand
    if (revealed.size !== c.deck || revealed.handSize !== hand.length) return
    top.push(...revealed.top)
    for (const id of new Set(revealed.hand)) if (!hand.some(f => f.id === id)) held.push(id)
    if (held.length > hand.filter(f => !f.id).length || top.length > c.deck) return
    function reserve(pool: string[], names: string[]) {
      for (const id of names) if (id) {
        const i = pool.indexOf(id)
        if (i < 0) return false
        pool.splice(i, 1)
      }
      return true
    }
    if (!reserve(hypotheses[0], top) || !reserve(runnerIsUs ? hypotheses[0] : pools[0], held)) return
  }
  const stackTop = evidence.registered && evidence.stack || []
  if (stackTop.length > r.deck) return
  for (const id of stackTop) {
    const i = pools[0].indexOf(id)
    if (i < 0) return
    pools[0].splice(i, 1)
  }
  return { scene, hypotheses, pools, attached, rig, owned, stolen, evidence, held, top, stackTop }
}

type Information = NonNullable<ReturnType<typeof information>>
const counts = (ids: string[]) => {
  const out: Record<string, number> = {}
  for (const id of ids) out[id] = (out[id] || 0) + 1
  return out
}

export function sample(x: Context, info: Information, index: number) {
  const { v } = x, c = v.corp, r = v.runner, h = v.heist
  const open = !!info.evidence.registered
  const rand = generator(index, v.turn)
  const pool = shuffle([...info.hypotheses[Math.floor(rand() * info.hypotheses.length)]], rand)
  const ids = new Map<Face, string>()
  const take = (test: (id: string) => boolean) => {
    const i = pool.findIndex(test)
    return i < 0 ? undefined : pool.splice(i, 1)[0]
  }
  for (const s of v.servers) {
    for (const f of s.ice) if (!f.id) {
      const id = info.evidence.guards?.get(f.uid) ?? take(id => cards[id].type === 'ice')
      if (!id) return
      ids.set(f, id)
    }
    if (open) for (const f of s.root) {
      const known = info.evidence.guards?.get(f.uid)
      if (!f.id && known) ids.set(f, known)
    }
    const shown = s.root.map(f => f.id ?? ids.get(f)).filter((id): id is string => !!id)
    let occupied = shown.some(id => cards[id].type !== 'upgrade')
    let region = open && shown.some(id => cards[id].subtypes.includes('region'))
    const unknown = shuffle(s.root.filter(f => !f.id && !ids.has(f)), rand)
    const agenda = unknown.length && rand() < (info.evidence.remote?.(s) ?? x.agendaProbability(s))
    for (const f of unknown) {
      const allowed = (id: string) => {
        const t = cards[id].type
        if (registry[id]?.faceup) return false
        if (region && cards[id].subtypes.includes('region')) return false
        // Mitosis can place counters on ordinary assets. In open-list search
        // counters affect the prior above but cannot exclude these designs.
        if (!open && info.evidence.remote && f.counters?.advancement && t !== 'agenda' && !registry[id]?.advanceable) return false
        return t === 'upgrade' || (remote(s) && !occupied && (t === 'asset' || t === 'agenda'))
      }
      const id = take(id => allowed(id) && (cards[id].type === 'agenda') === !!agenda) ?? take(allowed)
      if (!id) return
      if (cards[id].type !== 'upgrade') occupied = true
      if (open && cards[id].subtypes.includes('region')) region = true
      ids.set(f, id)
    }
  }
  const hiddenHQ = c.hand.filter(f => !f.id)
  function fillHand(hand: Face[], source: string[]) {
    const dealt = [...info.held]
    while (dealt.length < hand.length) {
      const id = source.pop()
      if (!id) return false
      dealt.push(id)
    }
    shuffle(dealt, rand)
    hand.forEach((f, i) => ids.set(f, dealt[i]))
    return true
  }
  if (open && v.side === 'runner') {
    if (!fillHand(hiddenHQ, pool)) return
  } else if (info.evidence.hq !== undefined && hiddenHQ.length) {
    const wantAgenda = rand() < info.evidence.hq
    const deal: string[] = []
    for (let i = 0; i < hiddenHQ.length; i++) {
      const id = (wantAgenda && i > 0 ? pool.pop() :
        take(id => (cards[id].type === 'agenda') === wantAgenda)) ?? pool.pop()
      if (!id) return
      deal.push(id)
    }
    shuffle(deal, rand)
    hiddenHQ.forEach((f, i) => ids.set(f, deal[i]))
  }
  for (const f of [...c.hand, ...c.discard, ...c.other]) if (!f.id && !ids.has(f)) {
    const id = pool.pop()
    if (!id) return
    ids.set(f, id)
  }
  info.top.forEach((id, i) => { if (id) pool.splice(i, 0, id) })
  if (pool.length !== c.deck) return
  const name = (f: Face) => f.id ?? ids.get(f)!
  const slot = (f: Face): Slot => ({ id: name(f), rezzed: !!f.rezzed, counters: f.counters,
    ...(open && f.installedThisTurn && { installed: openingSerial(v) }) })
  const choice = info.pools.length === 1 ? 0 : Math.floor(rand() * info.pools.length)
  const stack = shuffle([...info.pools[choice]], rand)
  if (open && v.side === 'corp') {
    if (!fillHand(r.hand.filter(f => !f.id), stack)) return
  } else for (const f of r.hand) if (!f.id) {
    const id = stack.pop()
    if (!id) return
    ids.set(f, id)
  }
  stack.unshift(...info.stackTop)
  if (stack.length !== r.deck) return
  const flags: Record<string, number> = {}
  for (const k of h?.systems?.used ?? []) flags['system:' + k] = 1
  for (const s of h?.centralRuns ?? v.centralRuns ?? []) flags['success:' + s] = 1
  if (h?.systems?.expressServer) flags['breach:' + h.systems.expressServer] = 1
  for (const s of h?.systems?.repeatTargets ?? []) flags['breach:' + s] = 1
  if (h?.systems?.corp.includes('afterimage')) flags.runs = Object.values(x.m.runs ?? {}).reduce((n, count) => n + count, 0)
  if (r.playedRunEvent) flags.playedRunEvent = 1
  if (open) {
    if (c.playedDouble) flags.double = 1
    if (v.successfulRun) flags.success = 1
    if (v.lastSuccessfulRun) flags.lastSuccess = 1
    for (const server of v.servers) if (server.marked) flags['mark:' + server.id] = 1
    if (v.side === 'runner') {
      flags.runs = Math.max(flags.success ?? 0, Object.values(x.m.runs ?? {}).reduce((n, count) => n + count, 0))
      for (const id of Object.keys(x.m.reached ?? {})) if (x.m.reached![id]) flags['success:' + id] = 1
    }
  }
  const puzzle: Puzzle = {
    id: 'rollout', side: v.side, title: 'Rollout', difficulty: 1, insight: '',
    hints: ['', ''], art: '', target: { kind: 'points' }, clicks: v[v.side].clicks, flags,
    corp: { identity: c.identity.id!, credits: c.credits, hand: c.hand.map(name), discard: c.discard.map(name),
      other: c.other.map(f => removedCopy(name(f))), deck: pool, scored: c.scored.map(name) },
    runner: { identity: r.identity.id!, credits: r.credits, tags: r.tags, hand: r.hand.map(name),
      discard: [...r.discard, ...info.owned].map(name), other: r.other.map(f => removedCopy(name(f))),
      deck: stack, scored: info.stolen.map(name) },
    servers: v.servers.map(s => ({id: s.id, ice: s.ice.map(slot), root: s.root.map(slot)})),
    rig: info.rig.map(slot),
  }
  const installed = v.servers.flatMap(s => [...s.ice, ...s.root])
  const corp: Deck = {
    side: 'corp', identity: c.identity.id!, name: 'Hypothesis', format: 'open',
    cards: counts([...c.hand, ...c.discard, ...c.other, ...c.scored, ...info.stolen, ...installed].map(name).concat(pool)),
  }
  const runner: Deck = {
    side: 'runner', identity: r.identity.id!, name: 'Runner', format: 'open',
    cards: counts([...r.hand, ...r.discard, ...r.other, ...info.rig, ...info.owned].map(name).concat(stack)),
  }
  if (open) {
    // Insertion order in counts() follows the sampled hand and draw pile.
    // Supply only normalized starting lists, even to non-neural pilots.
    for (const d of [corp, runner]) d.cards = Object.fromEntries(Object.entries(d.cards).sort())
    if (c.goal === 6 && r.goal === 6 && c.identity.id === decks['starter-corp'].identity &&
        r.identity.id === decks['starter-runner'].identity) corp.format = runner.format = 'starter'
  }
  const knownCampus = open && v.choices?.find(t => t.id === 'melies_u_only_the_brightest')?.server
  const campus = (knownCampus && ['hq', 'rd', 'archives'].indexOf(knownCampus) + 1) || 1 + Math.floor(rand() * 3)
  return { puzzle, corp, runner, campus, info, seed: 'search/' + v.turn + '/' + index, scene: info.scene }
}

type World = NonNullable<ReturnType<typeof sample>>

// Projection retains definition order but filters inapplicable limits.
// Only a complete vector has unambiguous positions. Limits derived from
// game events have no stamp and must still come from the observed history.
function restoreTurnLimits(f: Face, p: Piece, serial: number) {
  const limits = registry[p.id]?.turnLimits
  if (!limits || f.id !== p.id || f.turnLimits?.length !== limits.length) return false
  for (const [i, { stamp }] of limits.entries()) {
    const status = f.turnLimits[i]
    if (typeof status?.used !== 'boolean') return false
    if (stamp && status.used) p.marks[stamp] = serial
  }
  return true
}

// Rebuild declarations without replaying their effects (payments, installs,
// counters). Reject a missing source or an ambiguous installation instead
// of binding to another copy of the same design.
function restoreRestrictions(g: Match, v: View, ref: Map<string, Piece>, rig: Face[]) {
  const muted = new Set(rig.filter(f => f.suppressed))
  for (const choice of v.choices ?? []) {
    if (choice.id !== 'mitosis' && choice.id !== 'klevetnik') continue
    const source = ref.get(choice.source), target = choice.card && ref.get(choice.card)
    if (source?.id !== choice.id || !target || target.zone !== 'installed') return false
    if (choice.id === 'mitosis') {
      if (g.active !== 'corp' || target.owner !== 'corp') return false
      target.marks.noScoreRez = g.serial
      turnChoice(g, source, { card: target, rule: 'scoreRezLock' })
    } else {
      const f = rig.find(p => p.uid === choice.card)
      if (!f || !muted.delete(f) || f.suppressed?.source !== choice.id || target.card.type !== 'resource') return false
      const next = f.suppressed.until === 'nextCorpTurn'
      if (!next && (f.suppressed.until !== 'corpTurn' || g.active !== 'corp')) return false
      const nextCorp = g.serial + (g.active === 'runner' ? 1 : 2)
      target.marks.muted = next ? nextCorp : g.serial
      turnChoice(g, source, { card: target, rule: 'mute', turn: g.turn + Number(next) }, target.marks.muted)
    }
  }
  return !muted.size
}

export function branch(x: Context, w: World, manualAction = false) {
  const v = x.v
  const open = !!w.info.evidence.registered
  if (manualAction && (!open || !v.manualWindows || v.phase !== 'action' || v.window || v.run || v.active !== v.side))
    return
  // placePuzzle builds real engine pieces with fresh addresses.
  // Restore all visible effects before computing the legal action menu.
  const ref = new Map<string, Piece>()
  const address = (id: string) => ref.get(id)?.uid
  const mem: Memory = {
    ...(v.side === 'corp' || open ? structuredClone(x.m) : {}),
    turn: v.turn, runs: { ...x.m.runs }, reached: { ...x.m.reached }, success: x.m.success,
    checked: [], agendas: [], marks: {}, knownRoots: {}, seen: {}, bankhar: x.m.bankhar,
  }
  const systems = new Map<string, Piece>()
  let restored = true
  function pair(f: Face, p: Piece) {
    ref.set(f.uid, p)
    if (f.face) p.marks.face = f.face
    if (f.counters) Object.assign(p.counters, f.counters)
    if (open) {
      if (f.seenId) p.marks.runnerSeen = 1
      if (f.turnLimits && !restoreTurnLimits(f, p, openingSerial(w.puzzle))) restored = false
    }
    if (f.facedown || !f.id) p.faceup = false
    // Bangun can install an ordinary agenda faceup. A remembered hidden
    // agenda also has an ID in the Runner's context, but stays facedown.
    else if (p.zone === 'installed' && p.card.type === 'agenda') p.faceup = true
    if (heistCardIds.has(p.id)) systems.set(p.id, p)
  }
  function link(f: Face[], p: Piece[]) { f.forEach((q, i) => pair(q, p[i])) }
  function restore(g: Match) {
    g.turn = v.turn
    g.corp.badPub = v.corp.badPub ?? 0
    if (g.corp.identity.id === 'melies_u_only_the_brightest' && (!open || v.side === 'runner' ||
        v.choices?.some(choice => choice.id === g.corp.identity.id))) g.corp.identity.marks.secret = w.campus
    // A scored Jeitinho still belongs to the Runner. The standard puzzle
    // loader draws the scored pile from the Corp, so move these copies now.
    const owned = g.runner.discard.splice(v.runner.discard.length)
    const stolen = [...g.runner.scored]
    g.runner.scored = v.runner.scored.map(f => {
      const p = w.info.owned.includes(f) ? owned.shift()! : stolen.shift()!
      p.zone = 'scored'
      // An Archive moved to the score area costs a point. Replaying its
      // access trigger here would charge the Runner for the choice twice.
      if (p.id === 'nightmare_archive') p.marks.bonusPoints = -1
      p.faceup = true
      return p
    })
    for (const side of ['runner', 'corp'] as const) {
      pair(v[side].identity, g[side].identity)
      for (const zone of ['hand', 'scored', 'discard', 'other'] as const) link(v[side][zone], g[side][zone])
    }
    link(w.info.rig, g.rig)
    for (const server of v.servers) {
      const s = g.servers.find(q => q.id === server.id)!
      link(server.ice, s.ice)
      link(server.root, s.root)
    }
    for (const { f, host } of w.info.attached) {
      const child = ref.get(f.uid)!, parent = ref.get(host.uid)!
      if (open) attachInstalled(child, parent)
      else child.host = parent
    }
    if (open && restored) restored = restoreRestrictions(g, v, ref, w.info.rig)
    g.heistEffects?.bind(systems, g)
    // Only infer previously incurred core damage from the visible hand limit.
    g.runner.core = Math.max(0, g.handSize('runner') - v.runner.handSize)
    for (const f of v.rig) {
      const p = ref.get(f.uid)!
      if (f.id === 'boomerang') {
        const name = (open && v.choices?.find(t => t.source === f.uid)?.card) || x.m.marks?.[f.uid]
        p.marks.chosen = 1
        if (name && address(name)) {
          mem.marks![p.uid] = address(name)!
          p.marks[address(name)!] = 1
        }
      }
      if (f.id === 'tsakhia_bankhar_gantulga' && x.m.bankhar) p.marks['bankhar:' + x.m.bankhar] = g.serial
    }
  }
  const timing = manualAction
    ? { corp: { manualWindows: true }, runner: { manualWindows: true } }
    : open ? { [v.side]: { manualWindows: v.manualWindows, stops: v.stops } } : undefined
  const g = new Match(w.seed, w.corp, w.runner, w.scene ? { heist: w.scene, setup: {} } : undefined,
    { position: w.puzzle, restore }, false, undefined, timing)
  if (!restored) return
  if (manualAction) {
    // Puzzle setup starts before the paid response window. The observed
    // manual action proves that both seats already passed. Restore just
    // those passes, with no abilities or future timing decisions assumed.
    for (let i = 0; i < 2 && !g.winner; i++) {
      const side = g.actingSeat, view = g.project(side)
      if (view.phase !== 'response' || view.window !== 'response') break
      const passes = view.actions.filter(a => a.kind === 'continue')
      if (passes.length !== 1) return
      g.apply(side, passes[0].key)
    }
    if (g.winner || g.actingSeat !== v.side) return
  }
  for (const id of x.m.checked ?? []) if (address(id)) mem.checked!.push(address(id)!)
  for (const id of x.m.agendas ?? []) if (address(id)) mem.agendas!.push(address(id)!)
  for (const [k, t] of Object.entries(x.m.seen ?? {})) if (address(k)) mem.seen![address(k)!] = t
  for (const [k, id] of Object.entries(x.m.knownRoots ?? {})) if (address(k)) mem.knownRoots![address(k)!] = id
  mem.usedTools = (x.m.usedTools ?? []).flatMap(id => address(id) ?? [])
  const synthetic = g.project(v.side)
  if (synthetic.runner.points !== v.runner.points || synthetic.corp.points !== v.corp.points ||
      synthetic.runner.handSize !== v.runner.handSize || synthetic.runner.memory !== v.runner.memory ||
      synthetic.runner.goal !== v.runner.goal || synthetic.corp.goal !== v.corp.goal) return
  if (open) {
    if (g.winner || synthetic.phase !== 'action' || synthetic.decision !== v.side ||
        synthetic.active !== v.active || synthetic[v.side].clicks !== v[v.side].clicks) return
    // Keep the seat's remembered disclosures, with the cursor at the start
    // of this branch's new transcript. The other seat begins with no history.
    const disclosed = knownCards(v, mem)
    if (disclosed) disclosed.cursor = eventCursor(synthetic)
    else delete mem.revealed
    delete mem.optionalVisits
    delete mem.attempt
  }
  // Match a legal action by intent. The engine keys are scoped to a
  // particular decision and cannot be replayed across simulated games.
  const resolve = (a: Action) => synthetic.actions.find(t => t.kind === a.kind && t.server === a.server &&
    t.id === a.id && t.card === (a.card ? address(a.card) : undefined) &&
    t.abilityMode === a.abilityMode && t.abilityIndex === a.abilityIndex && t.creditCost === a.creditCost &&
    t.mode === a.mode && t.serverInstall?.server === a.serverInstall?.server &&
    (!open || (t.dynamic === a.dynamic && t.clickCost === a.clickCost && t.installCost === a.installCost &&
      t.target === (a.target ? address(a.target) : undefined) && t.serverInstall?.cost === a.serverInstall?.cost)))
  if (open) {
    // Temporary restrictions and paid windows may be impossible to infer.
    // Never compare candidates from a different action window.
    if (synthetic.actions.length !== v.actions.length) return
    const matches = new Set(v.actions.map(resolve))
    if (matches.has(undefined) || matches.size !== v.actions.length) return
    // Compare restored declarations by their physical links. The duration of
    // a suppression is checked by restoreRestrictions, never by its reminder.
    // A value-only declaration has no reconstructible target in this sampler.
    const pending = [...(synthetic.choices ?? [])]
    for (const choice of v.choices ?? []) {
      const source = address(choice.source), card = choice.card && address(choice.card)
      if (!source || (choice.card && !card) || (!card && !choice.server)) return
      const index = pending.findIndex(t => t.id === choice.id && t.source === source &&
        t.server === choice.server && t.card === card && t.leavesAtRunEnd === choice.leavesAtRunEnd)
      if (index < 0) return
      pending.splice(index, 1)
    }
    if (pending.length) return
  }
  return { g, mem, resolve, synthetic }
}

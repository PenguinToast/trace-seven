/** Offline, Runner-perspective positions. Nothing in this module takes a live
 * Match, a real seed, the opposing decklist, or a private input transcript. */
import { cards, type Deck } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import type { Puzzle, Slot } from '../../puzzles/types.ts'
import type { Action, Face, View } from '../../types.ts'
import { corpDeal } from '../../heist/corp.ts'
import { bossFor, corps, type CorpKey, type IceClass } from '../../heist/plans.ts'
import { heistEdition, type Heist, type Site } from '../../heist/model.ts'
import { runnerFor } from '../../heist/kits.ts'
import { heistCardIds } from '../../heist/physical.ts'
import type { Context } from '../context.ts'
import type { Memory } from '../memory.ts'

const classes: IceClass[] = ['barrier', 'code gate', 'sentry']
const copies = (list: Record<string, number>) => Object.entries(list).flatMap(([id, n]) => Array<string>(n).fill(id))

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

function scenario(v: View, corp: CorpKey, commander: boolean): Heist {
  const h = v.heist!, systems = h.systems!
  const runner = (['criminal', 'anarch', 'shaper'] as const).find(r => runnerFor({ runner: r, edition: heistEdition }).identity === v.runner.identity.id)
  const sites: Site[] = [
    ...systems.runner.map(system => ({ job: 'warehouse' as const, system, loot: '', result: 'stolen' as const })),
    ...systems.corp.map(system => ({ job: 'relay' as const, system, loot: '', result: 'lost' as const })),
  ]
  return { job: 'hq', stage: 3, edition: heistEdition, first: 'warehouse', attempt: 2, security: commander ? 4 : 1,
    corp, runner, sites, rule: 'surveillance', caches: 0, intel: [], loot: [],
    signature: h.centralRuns ? 'jeitinho' : 'docklands_pass',
    gear: systems.probe ? [systems.probe.id] : undefined,
    dossier: { plan: h.plan, ice: h.ice } }
}

// Use the designed archetype lists as an offline prior for this identity. Discard
// hypotheses contradicted by a report, a scored agenda or a revealed card.
// Unknown ice can never be used as an agenda, or vice versa.
export function information(x: Context) {
  const v = x.v, c = v.corp, r = v.runner, h = v.heist
  if (v.side !== 'runner' || v.decision !== 'runner' || v.active !== 'runner' || v.phase !== 'action' ||
      v.run || !v.decklist || h?.job !== 'hq' || h.edition !== heistEdition || !h.systems ||
      [...c.other, ...r.other].some(f => f.otherZone !== 'removed') || c.deckOrder || r.deckOrder) return
  const boss = (k: CorpKey) => bossFor({ corp: k, security: 4, edition: heistEdition })?.identity === c.identity.id
  const faction = (Object.keys(corps) as CorpKey[]).find(k => corps[k].identity === c.identity.id || boss(k))
  if (!faction) return
  const installed = v.servers.flatMap(s => [...s.ice, ...s.root])
  // One visible level of installed Runner cards (e.g. Chisel on ice).
  // Held cards and nested hosting need extra hidden-zone accounting.
  const attached = [...installed, ...v.rig].flatMap(host => (host.hosted ?? []).map(f => ({ f, host })))
  if (attached.some(({ f }) => f.hostedState !== 'installed' || !f.id || cards[f.id].side !== 'runner' || f.hosted?.length)) return
  const rig = [...v.rig, ...attached.map(({ f }) => f)]
  const owned = r.scored.filter(f => f.id && cards[f.id].side === 'runner')
  const stolen = r.scored.filter(f => !owned.includes(f))
  const available = copies(v.decklist)
  if (!subtract(available, [...r.hand, ...r.discard, ...r.other, ...rig, ...owned]) || available.length !== r.deck) return
  const commander = boss(faction)
  // The commander's public starting Hub is granted outside the 44-card deck.
  const scored = c.scored.filter(f => !(commander && f.id === 'superconducting_hub'))
  const seen = [...c.hand, ...c.discard, ...c.other, ...scored, ...stolen, ...installed]
  const hypotheses: string[][] = []
  const scene = scenario(v, faction, commander)
  const plans = corps[faction].plans
  for (let i = 0; i < plans.length; i++) for (let j = 0; j < classes.length; j++) {
    if ((h.plan && plans[i] !== h.plan) || (h.ice && classes[j] !== h.ice)) continue
    const draw = Buffer.alloc(7)
    draw[0] = j
    draw[6] = i
    const pool = copies(corpDeal(scene, draw).corp.cards)
    if (!subtract(pool, seen) || pool.length !== seen.filter(f => !f.id).length + c.deck) continue
    hypotheses.push(pool)
  }
  if (!hypotheses.length) return
  return { scene, hypotheses, available, attached, rig, owned, stolen }
}

type Information = NonNullable<ReturnType<typeof information>>
const counts = (ids: string[]) => {
  const out: Record<string, number> = {}
  for (const id of ids) out[id] = (out[id] || 0) + 1
  return out
}

export function sample(x: Context, info: Information, index: number) {
  const { v } = x, c = v.corp, r = v.runner, h = v.heist!
  const rand = generator(index, v.turn)
  const pool = shuffle([...info.hypotheses[Math.floor(rand() * info.hypotheses.length)]], rand)
  const ids = new Map<Face, string>()
  const take = (test: (id: string) => boolean) => {
    const i = pool.findIndex(test)
    return i < 0 ? undefined : pool.splice(i, 1)[0]
  }
  for (const s of v.servers) {
    for (const f of s.ice) if (!f.id) {
      const id = take(id => cards[id].type === 'ice')
      if (!id) return
      ids.set(f, id)
    }
    let occupied = s.root.some(f => f.id && cards[f.id].type !== 'upgrade')
    const unknown = shuffle(s.root.filter(f => !f.id), rand)
    const agenda = unknown.length && rand() < x.agendaProbability(s)
    for (const f of unknown) {
      const allowed = (id: string) => cards[id].type === 'upgrade' || (s.id.startsWith('remote') && !occupied &&
        (cards[id].type === 'asset' || cards[id].type === 'agenda'))
      const id = take(id => allowed(id) && (cards[id].type === 'agenda') === !!agenda) ?? take(allowed)
      if (!id) return
      if (cards[id].type !== 'upgrade') occupied = true
      ids.set(f, id)
    }
  }
  for (const f of [...c.hand, ...c.discard, ...c.other]) if (!f.id) {
    const id = pool.pop()
    if (!id) return
    ids.set(f, id)
  }
  if (pool.length !== c.deck) return
  const name = (f: Face) => f.id ?? ids.get(f)!
  const slot = (f: Face): Slot => ({ id: name(f), rezzed: !!f.rezzed, counters: f.counters })
  const stack = shuffle([...info.available], rand)
  const flags: Record<string, number> = {}
  for (const k of h.systems!.used) flags['system:' + k] = 1
  for (const s of h.centralRuns ?? []) flags['success:' + s] = 1
  if (h.systems!.expressServer) flags['breach:' + h.systems!.expressServer] = 1
  if (r.playedRunEvent) flags.playedRunEvent = 1
  const puzzle: Puzzle = {
    id: 'rollout', side: 'runner', title: 'Rollout', goal: '', difficulty: 1, intel: '', insight: '',
    hints: ['', ''], art: '', solution: '', target: { kind: 'points' }, clicks: r.clicks, flags,
    corp: { identity: c.identity.id!, credits: c.credits, hand: c.hand.map(name), discard: [...c.discard, ...c.other].map(name),
      deck: pool, scored: c.scored.map(name) },
    runner: { identity: r.identity.id!, credits: r.credits, tags: r.tags, hand: r.hand.map(name),
      discard: [...r.discard, ...r.other, ...info.owned].map(name), deck: stack, scored: info.stolen.map(name) },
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
  const campus = 1 + Math.floor(rand() * 3)
  return { puzzle, corp, runner, campus, info, seed: 'search/' + v.turn + '/' + index, scene: info.scene }
}

type World = NonNullable<ReturnType<typeof sample>>
export function branch(x: Context, w: World) {
  const v = x.v
  // placePuzzle builds real engine pieces with fresh addresses.
  // Restore all visible effects before computing the legal action menu.
  const ref = new Map<string, Piece>()
  const address = (id: string) => ref.get(id)?.uid
  const mem: Memory = {
    turn: v.turn, runs: { ...x.m.runs }, reached: { ...x.m.reached }, success: x.m.success,
    checked: [], agendas: [], marks: {}, knownRoots: {}, seen: {}, bankhar: x.m.bankhar,
  }
  const systems = new Map<string, Piece>()
  function pair(f: Face, p: Piece) {
    ref.set(f.uid, p)
    if (f.face) p.marks.face = f.face
    if (f.counters) Object.assign(p.counters, f.counters)
    if (f.facedown || !f.id) p.faceup = false
    if (heistCardIds.has(p.id)) systems.set(p.id, p)
  }
  function link(f: Face[], p: Piece[]) { f.forEach((q, i) => pair(q, p[i])) }
  function restore(g: Match) {
    g.turn = v.turn
    g.corp.badPub = v.corp.badPub ?? 0
    if (g.corp.identity.id === 'melies_u_only_the_brightest') g.corp.identity.marks.secret = w.campus
    // A scored Jeitinho still belongs to the Runner. The standard puzzle
    // loader draws the scored pile from the Corp, so move these copies now.
    const owned = g.runner.discard.splice(v.runner.discard.length + v.runner.other.length)
    const stolen = [...g.runner.scored]
    g.runner.scored = v.runner.scored.map(f => {
      const p = w.info.owned.includes(f) ? owned.shift()! : stolen.shift()!
      p.zone = 'scored'
      p.faceup = true
      return p
    })
    for (const side of ['runner', 'corp'] as const) {
      pair(v[side].identity, g[side].identity)
      for (const p of g[side].discard.splice(v[side].discard.length)) {
        p.zone = 'other'
        p.marks.removed = 1
        g[side].other.push(p)
      }
      link(v[side].other, g[side].other)
      for (const zone of ['hand', 'scored', 'discard'] as const) link(v[side][zone], g[side][zone])
    }
    link(w.info.rig, g.rig)
    for (const server of v.servers) {
      const s = g.servers.find(q => q.id === server.id)!
      link(server.ice, s.ice)
      link(server.root, s.root)
    }
    for (const { f, host } of w.info.attached) ref.get(f.uid)!.host = ref.get(host.uid)!
    g.heistEffects?.bind(systems, p => g.activeCorpInstall(p))
    // Only infer previously incurred core damage from the visible hand limit.
    g.runner.core = Math.max(0, g.handSize('runner') - v.runner.handSize)
    for (const f of v.rig) {
      const p = ref.get(f.uid)!
      if (f.id === 'boomerang') {
        const name = x.m.marks?.[f.uid]
        p.marks.chosen = 1
        if (name && address(name)) {
          mem.marks![p.uid] = address(name)!
          p.marks[address(name)!] = 1
        }
      }
      if (f.id === 'tsakhia_bankhar_gantulga' && x.m.bankhar) g.flags[p.uid + x.m.bankhar] = 1
    }
  }
  const g = new Match(w.seed, w.corp, w.runner, { heist: w.scene, setup: {} }, { position: w.puzzle, restore })
  for (const id of x.m.checked ?? []) if (address(id)) mem.checked!.push(address(id)!)
  for (const id of x.m.agendas ?? []) if (address(id)) mem.agendas!.push(address(id)!)
  for (const [k, t] of Object.entries(x.m.seen ?? {})) if (address(k)) mem.seen![address(k)!] = t
  for (const [k, id] of Object.entries(x.m.knownRoots ?? {})) if (address(k)) mem.knownRoots![address(k)!] = id
  const synthetic = g.project('runner')
  if (synthetic.runner.points !== v.runner.points || synthetic.corp.points !== v.corp.points ||
      synthetic.runner.handSize !== v.runner.handSize || synthetic.runner.memory !== v.runner.memory ||
      synthetic.runner.goal !== v.runner.goal || synthetic.corp.goal !== v.corp.goal) return
  // Match a legal action by intent. The engine keys are scoped to a
  // particular decision and cannot be replayed across simulated games.
  const resolve = (a: Action) => synthetic.actions.find(t => t.kind === a.kind && t.server === a.server &&
    t.id === a.id && t.card === (a.card ? address(a.card) : undefined) &&
    t.abilityMode === a.abilityMode && t.abilityIndex === a.abilityIndex && t.creditCost === a.creditCost)
  return { g, mem, resolve, synthetic }
}

import { cards } from '../catalog.ts'
import type { Action, Face, View } from '../types.ts'
import { corpStyle, type CorpStyle, runnerStyle } from './decks.ts'
import { activeBreakers } from './encounters.ts'
import { observe } from './remoteBelief.ts'
import { runTarget } from './runs.ts'
import { isAgenda } from './shared.ts'

export type Difficulty = 'easy' | 'medium' | 'hard'
export interface Memory {
  seen?: Record<string, number>
  // For ablations in offline self-play only.
  beliefWeight?: number
  turn?: number
  runs?: Record<string, number>
  success?: boolean
  checked?: string[]
  agendas?: string[]
  reached?: Record<string, boolean>
  runCard?: string
  marks?: Record<string, string>
  installedAgenda?: boolean
  installedHQ?: boolean
  corpStyle?: CorpStyle
  initialRoots?: string[]
  usedTools?: string[]
  cannotScore?: boolean
  disguised?: boolean
  install?: string
  disableBluff?: boolean
  bluffSlot?: number
  bluffFailed?: boolean
}
export function context(v: View, difficulty: Difficulty, m: Memory) {
  const faces = new Map<string, Face>()
  function register(c: Face) {
    faces.set(c.uid, c)
    c.hosted?.forEach(register)
  }
  for (const p of [v.runner, v.corp]) {
    ;[p.identity, ...p.hand, ...p.scored, ...p.discard, ...p.other].forEach(register)
  }
  v.rig.forEach(register)
  v.servers.forEach((s) => [...s.root, ...s.ice].forEach(register))
  if (v.focus && !faces.has(v.focus.uid)) register(v.focus)
  return {
    v,
    m,
    easy: difficulty === 'easy',
    hard: difficulty === 'hard',
    faces,
    estimates: new Map<string, number>(),
    breakers: activeBreakers(v),
    style: runnerStyle(v),
    roots: v.servers.flatMap((s) => s.root),
    server: (key?: string) => v.servers.find((s) => s.id === key || s.label === key),
  }
}
export type Context = ReturnType<typeof context>

/** Refresh only the observations available to this seat before ranking. */
export function observeDecision(view: View, difficulty: Difficulty, m: Memory): Context {
  if (view.side === 'runner' && view.phase === 'action') m.seen = observe(view, m.seen)
  if (m.turn !== view.turn) {
    m.turn = view.turn
    if (view.side === 'corp') {
      m.initialRoots = view.servers.flatMap((s) => s.root.map((t) => t.uid))
      m.cannotScore = false
      m.installedHQ = false
      if (m.disguised && !view.servers.some((s) => s.root.some(isAgenda))) m.bluffFailed = true
      m.disguised = false
      // Use shuffled HQ order as private entropy. Opaque handles can change on replay.
      let slot = view.turn
      for (const f of view.corp.hand) for (const ch of f.id ?? '') slot += ch.charCodeAt(0)
      slot += Math.max(0, view.corp.hand.findIndex(isAgenda))
      m.bluffSlot = slot % 3
      m.usedTools = []
    }
    m.runs = {}
    m.reached = {}
    m.success = false
    m.installedAgenda = false
    m.runCard = undefined
    const visible = new Set(view.servers.flatMap((s) => s.root.map((f) => f.uid)))
    m.checked = (m.checked ?? []).filter((uid) => visible.has(uid))
    if (m.agendas) m.agendas = m.agendas.filter((uid) => visible.has(uid))
    if (m.marks)
      for (const uid of Object.keys(m.marks)) if (!view.rig.some((f) => f.uid === uid)) delete m.marks[uid]
  }
  if (view.side === 'corp') m.corpStyle ??= corpStyle(view)
  const x = context(view, difficulty, m)
  if (view.side === 'runner' && view.run && /success|access|breach/.test(view.run.phase)) {
    m.success = true
    m.reached ??= {}
    m.reached[view.run.server] = true
    if (m.runs && !m.runs[view.run.server]) m.runs[view.run.server] = 1
  }
  // Access can be replaced, redirected, or limited to a single card.
  // Remember only the root card that appeared in this seat's access menu.
  const accessed = view.phase === 'access' && view.focus
  if (view.side === 'runner' && accessed && accessed.id && x.roots.some((f) => f.uid === accessed.uid)) {
    const seen = isAgenda(accessed) ? (m.agendas ??= []) : (m.checked ??= [])
    if (!seen.includes(accessed.uid)) seen.push(accessed.uid)
  }
  if (view.side === 'corp') {
    const newAgenda = x.roots.find((f) => isAgenda(f) && m.initialRoots && !m.initialRoots.includes(f.uid))
    if (newAgenda) m.installedAgenda = true
  }
  return x
}

/** Record the legal action so later decisions can build on it. */
export function rememberAction(x: Context, a: Action) {
  const { v: view, m } = x
  if (
    view.side === 'runner' &&
    a.card &&
    view.focus?.id === 'boomerang' &&
    view.prompt?.startsWith('Mark ice')
  ) {
    m.marks ??= {}
    m.marks[view.focus.uid] = a.card
  }
  if (view.side === 'runner' && !view.run) {
    const id = x.faces.get(a.card ?? '')?.id ?? a.id
    if (['run', 'play', 'ability'].includes(a.kind)) m.runCard = id
    const fixed =
      (a.kind === 'ability' || (a.kind === 'play' && id && cards[id]?.type === 'event')) && runTarget(id || '')
    const target = a.server ?? (fixed || a.label)
    const server = x.server(target)
    if (server && ['run', 'choice', 'ability', 'play'].includes(a.kind)) {
      m.runs ??= {}
      m.runs[server.id] = (m.runs[server.id] ?? 0) + 1
    }
  }
  if (a.kind === 'play' && cards[a.id ?? '']?.type === 'agenda') m.installedAgenda = true
  if (view.side === 'corp') {
    if (a.kind === 'play' && a.server) {
      m.install = a.server
      m.installedHQ = true
    }
    if (
      a.kind === 'choice' &&
      /^Where should .*installed/.test(view.prompt ?? '') &&
      view.corp.hand.some((f) => f.uid === view.focus?.uid)
    )
      m.installedHQ = true
    if (a.kind === 'score') m.disguised = false
    if (a.kind === 'score' && a.id === 'luminal_transubstantiation') m.cannotScore = true
    if (a.kind === 'play' && a.id === 'digital_rights_management') m.cannotScore = true
    if (a.kind === 'ability' && a.card && ['the_holo_man', 'vladisibirsk_city_grid'].includes(a.id ?? '')) {
      m.usedTools ??= []
      m.usedTools.push(a.card)
    }
    if (a.kind === 'play' && cards[a.id ?? '']?.type === 'agenda' && a.server === 'new' && m.corpStyle?.swarm)
      m.disguised = true
  }
  if (a.kind === 'score') m.success = true
}

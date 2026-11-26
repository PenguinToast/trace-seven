import { cards } from '../catalog.ts'
import type { Action, View } from '../types.ts'
import { context, type Context } from './context.ts'
import { corpStyle, type CorpStyle } from './decks.ts'
import { observe } from './remoteBelief.ts'
import { isAgenda } from './shared.ts'
import { runTarget } from './runner/targets.ts'

// Persisted with the match and restored on rewind. Tactical estimates
// belong to Context. Only facts available to this seat belong here.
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

function beginTurn(view: View, m: Memory) {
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

function observeRun(x: Context, m: Memory) {
  const view = x.v
  if (view.run && /success|access|breach/.test(view.run.phase)) {
    m.success = true
    m.reached ??= {}
    m.reached[view.run.server] = true
    if (m.runs && !m.runs[view.run.server]) m.runs[view.run.server] = 1
  }
  // Access can be replaced, redirected, or limited to a single card.
  // Remember only the root card that appeared in this seat's access menu.
  const accessed = view.phase === 'access' && view.focus
  if (accessed && accessed.id && x.roots.some((f) => f.uid === accessed.uid)) {
    const seen = isAgenda(accessed) ? (m.agendas ??= []) : (m.checked ??= [])
    if (!seen.includes(accessed.uid)) seen.push(accessed.uid)
  }
}

export function observeDecision(view: View, difficulty: Difficulty, m: Memory): Context {
  if (view.side === 'runner' && view.phase === 'action') m.seen = observe(view, m.seen)
  if (m.turn !== view.turn) beginTurn(view, m)
  if (view.side === 'corp') m.corpStyle ??= corpStyle(view)
  const x = context(view, difficulty, m)
  if (view.side === 'runner') observeRun(x, m)
  else if (m.initialRoots && x.roots.some(f => isAgenda(f) && !m.initialRoots!.includes(f.uid)))
    m.installedAgenda = true
  return x
}

function rememberRunner(x: Context, a: Action, m: Memory) {
  const view = x.v
  if (
    a.card &&
    view.focus?.id === 'boomerang' &&
    view.prompt?.startsWith('Mark ice')
  ) {
    m.marks ??= {}
    m.marks[view.focus.uid] = a.card
  }
  if (!view.run) {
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
}

function rememberCorp(view: View, a: Action, m: Memory) {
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

// Observing the board and committing a chosen action are deliberately
// separate. Scoring another candidate never spends a once-per-turn tool.
export function rememberAction(x: Context, a: Action, m: Memory) {
  if (x.v.side === 'runner') rememberRunner(x, a, m)
  if (a.kind === 'play' && cards[a.id ?? '']?.type === 'agenda') m.installedAgenda = true
  if (x.v.side === 'corp') rememberCorp(x.v, a, m)
  if (a.kind === 'score') m.success = true
}

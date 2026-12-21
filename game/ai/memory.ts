import { baseDesign } from '../reboot.ts'
import { cards } from '../catalog.ts'
import type { Intent, BoundaryIntent } from './intent.ts'
import { cardHints } from '../registry.ts'
import type { Action, View } from '../types.ts'
import type { Observations, OpponentList } from './opponent.ts'
import { context, type Context } from './context.ts'
import { corpStyle, type CorpStyle } from './decks.ts'
import { observe } from './remoteBelief.ts'
import { isAgenda, runServer } from './shared.ts'
import { runTarget } from './runner/targets.ts'
import { observeAttempt, rememberAttempt, type RunAttempt, type RunBudget } from './runner/retries.ts'
import { esa } from './runner/core.ts'
import { actionType } from './corp/mirrormorph.ts'
import { wageKey } from './corp/rezAssets.ts'
import { observeCards, rememberCards, type RevealedCards } from './revealed.ts'

// Persisted with the match and restored on rewind. Tactical estimates
// belong to Context. Only facts available to this seat belong here.
export type Difficulty = 'easy' | 'medium' | 'hard'
export interface Memory {
  /** Observed opening additions, independent of where these copies move. */
  startingCards?: string[]
  // Restore the choice, remaining branches and visit counts together.
  puzzle?: {
    line: number
    next: number
    used?: number
    candidates?: { line: number; next: number }[]
    visits?: Record<string, { occurrence: number; window?: number; offer?: number }>
  } | null
  // Replay older puzzle answers with the original priority scoring.
  legacyPriority?: true
  seen?: Record<string, number>
  /** Last Corp balance observed during the Runner's turn. */
  corpBalance?: number
  /** Largest observed balance entering a turn this hidden root survived. */
  pastBalance?: Record<string, number>
  shown?: Observations
  // For ablations in offline self-play only.
  beliefWeight?: number
  turn?: number
  collectedDraw?: boolean
  runs?: Record<string, number>
  basicRun?: boolean
  attempt?: RunAttempt
  stoppedRuns?: RunBudget[]
  optionalVisits?: number[]
  iceVisits?: Partial<Record<'reset' | 'access', { visit: number; amounts: number[]; repeats: number }>>
  sakaiAccess?: string
  success?: boolean
  checked?: string[]
  agendas?: string[]
  // Only installed roots the Runner actually accessed retain their handles.
  knownRoots?: Record<string, string>
  revealed?: RevealedCards
  // True only while every R&D card accessed this turn left the deck.
  freshRD?: boolean
  reached?: Record<string, boolean>
  runCard?: string
  marks?: Record<string, string>
  bankhar?: string
  /** Reevaluate this turn's objective after leaving and entering runs. */
  runGoal?: { goals: string[]; resources: string[]; guide?: string[]; byVisit: number }
  installedHQ?: boolean
  lostRooms?: string[]
  hqFlood?: { turn: number; count: number; points: number }
  lastPurge?: number
  intent?: Intent
  boundary?: BoundaryIntent
  searched?: { source: string; uid: string; id: string }
  orderedDraw?: { source: string; cards: string[] }
  relocated?: boolean
  mirrorActions?: string[]
  distinctMode?: 'action' | 'gain'
  wageActions?: Record<string, number>
  corpStyle?: CorpStyle
  // Variable prices are chosen before play. The amount menu has no focus.
  variableCost?: string
  swapIce?: string
  nasirIce?: string
  blockOuter?: boolean
  testProgram?: string
  usedTools?: string[]
  cannotScore?: boolean
  disguised?: boolean
  disableBluff?: boolean
  bluffSlot?: number
  bluffFailed?: boolean
}

function beginTurn(view: View, m: Memory) {
  delete m.collectedDraw
  m.turn = view.turn
  delete m.runGoal
  delete m.intent
  delete m.boundary
  if (view.side === 'corp') {
    m.cannotScore = false
    m.installedHQ = false
    delete m.orderedDraw
    delete m.relocated
    delete m.distinctMode
    if (cardHints[view.corp.identity.id!]?.distinctReward) m.mirrorActions = []
    if (Object.keys(view.decklist ?? {}).some(id => cardHints[id]?.repeatClick) ||
        view.servers.some(s => s.root.some(t => cardHints[t.id!]?.repeatClick)))
      m.wageActions = {}
    if (m.disguised && !view.servers.some((s) => s.root.some(isAgenda))) m.bluffFailed = true
    m.disguised = false
    // Use shuffled HQ order as private entropy. Opaque handles can change on replay.
    let slot = view.turn
    for (const f of view.corp.hand) for (const ch of f.id ?? '') slot += ch.charCodeAt(0)
    slot += Math.max(0, view.corp.hand.findIndex(isAgenda))
    m.bluffSlot = slot % 3
  }
  delete m.testProgram
  delete m.blockOuter
  m.usedTools = []
  delete m.optionalVisits
  delete m.iceVisits
  m.runs = {}
  delete m.basicRun
  m.reached = {}
  m.freshRD = undefined
  m.success = false
  m.runCard = undefined
  m.bankhar = undefined
  const visible = new Set(view.servers.flatMap((s) => s.root.map((f) => f.uid)))
  if (m.corpBalance !== undefined) {
    const past: Record<string, number> = {}
    for (const uid of visible) if ((m.seen?.[uid] ?? view.turn) < view.turn)
      past[uid] = Math.max(m.corpBalance, m.pastBalance?.[uid] ?? 0)
    m.pastBalance = past
    delete m.corpBalance
  }
  m.checked = (m.checked ?? []).filter((uid) => visible.has(uid))
  if (m.agendas) m.agendas = m.agendas.filter((uid) => visible.has(uid))
  if (m.knownRoots)
    for (const uid of Object.keys(m.knownRoots)) if (!visible.has(uid)) delete m.knownRoots[uid]
  if (m.marks)
    for (const uid of Object.keys(m.marks)) if (!view.rig.some((f) => f.uid === uid)) delete m.marks[uid]
}

function reached(m: Memory, server: string) {
  m.success = true
  m.reached ??= {}
  m.reached[server] = true
  if (m.runs && !m.runs[server]) m.runs[server] = 1
}

function observeRun(x: Context, m: Memory) {
  const view = x.v
  const runner = view.runner.identity
  if (cardHints[runner.id!]?.firstIceTax && !m.usedTools?.includes(runner.uid) &&
      view.boardReceipts?.some(e => e.kind === 'rez' && cards[x.face(e.uid)?.id ?? '']?.type === 'ice'))
    (m.usedTools ??= []).push(runner.uid)
  if (x.skirmish && m.attempt) observeAttempt(view, m)
  // A successful run can finish between decisions, even on a remote.
  // The next action still needs to account for the Corp's response.
  if (x.skirmish) {
    if (view.successfulRun) m.success = true
    for (const server of view.centralRuns ?? []) reached(m, server)
  }
  // Bankhar replaces subs on the first ice encountered at the chosen
  // server this turn, even if we ended up breaking all of them.
  if (view.run?.phase === 'encounter-ice' && view.run.server === m.bankhar) m.bankhar = undefined
  if (view.run && ['success', 'access', 'breach'].includes(view.run.phase)) reached(m, view.run.server)
  // Access can be replaced, redirected, or limited to a single card.
  // Remember only the root card that appeared in this seat's access menu.
  const accessed = view.phase === 'access' && view.focus
  if (accessed && accessed.id && x.roots.some((f) => f.uid === accessed.uid)) {
    ;(m.knownRoots ??= {})[accessed.uid] = accessed.id
    const seen = isAgenda(accessed) ? (m.agendas ??= []) : (m.checked ??= [])
    if (!seen.includes(accessed.uid)) seen.push(accessed.uid)
  }
}

// Count distinct turns spent holding multiple agendas without scoring.
// Drawing out of a thin hand later in the same turn still counts.
function observeFlood(v: View, m: Memory) {
  const { turn, corp } = v
  const prior = m.hqFlood
  if (prior && (prior.points !== corp.points || prior.turn < turn - 1)) delete m.hqFlood
  if (v.active !== 'corp' || v.phase !== 'action' || m.hqFlood?.turn === turn) return
  if (corp.hand.filter(isAgenda).length >= 2)
    m.hqFlood = { turn, points: corp.points, count: (m.hqFlood?.count ?? 0) + 1 }
}

export function observeDecision(view: View, difficulty: Difficulty | number, m: Memory, opponentList?: OpponentList, skirmish = true): Context {
  if (view.side === 'runner' && view.phase === 'action') m.seen = observe(view, m.seen)
  if (skirmish && !view.heist && !view.mission && opponentList && (difficulty === 'hard' || difficulty === 2))
    observeCards(view, m)
  if (m.turn !== view.turn) beginTurn(view, m)
  if (view.side === 'corp') m.corpStyle ??= corpStyle(view)
  if (view.side === 'runner' && view.turn <= 1 && !m.startingCards) {
    const seed = cardHints[view.runner.identity.id!]?.startingRig
    if (seed) {
      const extra = view.rig.flatMap(f => f.id && seed.choices.includes(f.id) ? [f.id] : [])
      if (extra.length === seed.count) m.startingCards = extra
    }
  }
  const x = context(view, difficulty, m, opponentList, skirmish)
  if (x.opponent) m.shown = x.opponent.seen
  if (x.opponent?.list && view.side === 'corp') observeFlood(x.v, m)
  if (x.opponent?.list && view.side === 'runner' && view.active === 'runner') m.corpBalance = view.corp.credits
  if (cardHints[view.runner.identity.id!]?.firstEncounterType &&
      view.run?.phase === 'encounter-ice' && !m.usedTools?.includes(view.runner.identity.uid))
    (m.usedTools ??= []).push(view.runner.identity.uid)
  if (view.side === 'runner' && cardHints[view.runner.identity.id!]?.replacePoolOnRez) {
    const ice = view.run?.phase === 'approach-ice' ? x.face(view.run.ice) : undefined
    if (!ice) delete m.nasirIce
    else if (!ice.rezzed) m.nasirIce = ice.uid
  }
  if (view.side === 'runner') observeRun(x, m)
  return x
}

function rememberRunner(x: Context, a: Action, m: Memory) {
  const view = x.v
  if (a.kind === 'ability' && a.card === view.runner.identity.uid && cardHints[a.id!]?.discount)
    (m.usedTools ??= []).push(a.card)
  // A second Sakai can replace the first indefinitely. Each swap changes
  // the hidden handle and breach count, but it is still the same server.
  if (view.accessing?.id === 'toshiyuki_sakai' && !view.focus && a.answer)
    m.sakaiAccess = view.accessing.from
  else if (m.sakaiAccess && !view.run && !view.accessing) delete m.sakaiAccess
  if ((a.kind === 'ability' && a.id === 'arissana_rocha_nahu_street_artist') ||
      (a.answer && (view.focus?.id === 'mercury_chrome_libertador' || view.focus?.id === esa)))
    (m.usedTools ??= []).push(view.runner.identity.uid)
  if (a.pickPurpose === 'install' && view.decklist?.scavenge) {
    if (baseDesign(view.focus?.id ?? '') === 'test_run') m.testProgram = a.card
    else if (a.card === m.testProgram) delete m.testProgram
  }
  if (a.kind === 'ability' && cardHints[a.id!]?.denyOuterRez)
    m.blockOuter = true
  if (a.answer && view.focus?.id === 'security_nexus')
    (m.usedTools ??= []).push(view.focus.uid)
  if (a.kind === 'ability' && (cardHints[a.id!]?.oncePerTurnBreakClicks || cardHints[a.id!]?.clickExpose || cardHints[a.id!]?.reorderStackPerCredit) && a.card)
    (m.usedTools ??= []).push(a.card)
  // R&D can be breached on a successful run on a different server.
  // Keep the original success for effects that count successful runs.
  const from = x.opponent?.list && view.accessing?.from || view.run?.server
  if (view.phase === 'access' && from === 'rd' && a.access && view.focus && !cardHints[m.runCard!]?.bottomAccess &&
      !x.roots.some(f => f.uid === view.focus!.uid)) {
    // The first retained card stays on top even if a later access in
    // this multiaccess breach trashes or steals a deeper card.
    m.freshRD = m.freshRD !== false && (a.access === 'steal' || a.access === 'trash')
  }
  if (view.focus?.id === 'tsakhia_bankhar_gantulga' && a.pickPurpose === 'targetServer')
    m.bankhar = typeof a.mode === 'string' && a.mode !== 'decline' ? a.mode : undefined
  if (view.focus?.id === 'temujin_contract' && typeof a.mode === 'string' && x.server(a.mode))
    (m.marks ??= {})[view.focus.uid] = a.mode
  if (a.card && view.focus && a.pickPurpose === 'markIce') {
    m.marks ??= {}
    m.marks[view.focus.uid] = a.card
  }
  if (!view.run) {
    const id = x.face(a.card)?.id ?? a.id
    if (a.kind === 'run') m.basicRun = true
    if (['run', 'play', 'ability'].includes(a.kind)) m.runCard = id
    const fixed =
      (a.kind === 'ability' || (a.kind === 'play' && id && cards[id]?.type === 'event')) && runTarget(id || '')
    const target = runServer(a) ?? (fixed || undefined)
    const server = x.server(target)
    if (server && ['run', 'choice', 'ability', 'play'].includes(a.kind)) {
      m.runs ??= {}
      m.runs[server.id] = (m.runs[server.id] ?? 0) + 1
      if (x.skirmish) rememberAttempt(x, server, a.kind === 'choice' ? view.focus?.id ?? m.runCard : id, m)
    }
  }
}

function rememberCorp(x: Context, a: Action, m: Memory) {
  const view = x.v
  const runner = view.runner.identity
  if (cardHints[runner.id!]?.firstIceTax && !m.usedTools?.includes(runner.uid) &&
      a.kind === 'rez' && cards[a.id!]?.type === 'ice')
    (m.usedTools ??= []).push(runner.uid)
  // Only handles are retained between selections. Remember this print
  // for the next pick in the same search, before it actually reaches HQ.
  if (a.kind === 'select' && a.card && a.id && view.focus?.id && cardHints[view.focus.id]?.pairedSearch &&
      view.pickProgress?.limit === 2 && !view.pickProgress.picked.length)
    m.searched = { source: view.focus.uid, uid: a.card, id: a.id }
  else if (m.searched) delete m.searched
  if (a.kind === 'play' && a.id === 'hasty_relocation') m.relocated = true
  else if (m.relocated && view.phase === 'action') delete m.relocated
  if (x.skirmish && a.kind === 'purge') m.lastPurge = view.turn
  // Only the adjacent draw offer can use this order. The final card
  // is implicit, and another decision (even another look) expires it.
  delete m.orderedDraw
  if (x.opponent?.list && a.pickPurpose === 'order' && a.id && view.focus?.id &&
      cardHints[view.focus.id]?.optionalStartDraw === 'afterOrder') {
    const rest = view.actions.filter(t => t.pickPurpose === 'order' && t.key !== a.key)
    if (rest.length === 1 && rest[0].id)
      m.orderedDraw = { source: view.focus.uid, cards: [...(view.pickProgress?.orderedPrints ?? []), a.id, rest[0].id] }
  }
  if (m.wageActions && view.phase === 'action') {
    const type = wageKey(a)
    if (type) m.wageActions[type] = (m.wageActions[type] ?? 0) + 1
  }
  if (m.mirrorActions && view.phase === 'action' &&
      m.mirrorActions.length < (cardHints[view.corp.identity.id!]?.distinctReward?.actions ?? 0)) {
    const type = actionType(a)
    if (type) m.mirrorActions.push(type)
  }
  if (a.kind === 'play' && a.server) m.installedHQ = true
  if (
    a.kind === 'choice' &&
    a.server && a.pickPurpose === 'install' &&
    view.corp.hand.some((f) => f.uid === view.focus?.uid)
  )
    m.installedHQ = true
  if (a.answer && view.focus?.id && cardHints[view.focus.id]?.firstNetSelect)
    (m.usedTools ??= []).push(view.focus.uid)
  if (a.kind === 'score') m.disguised = false
  if (a.kind === 'score' && a.id === 'luminal_transubstantiation') m.cannotScore = true
  if (a.kind === 'play' && a.id === 'digital_rights_management') m.cannotScore = true
  if (a.kind === 'ability' && a.card && (cardHints[a.id!]?.agendaAction?.locksAdvance ||
      ['the_holo_man', 'vladisibirsk_city_grid'].includes(a.id ?? ''))) {
    m.usedTools ??= []
    m.usedTools.push(a.card)
  }
  if (a.kind === 'play' && cards[a.id ?? '']?.type === 'agenda' && a.server === 'new' && m.corpStyle?.swarm)
    m.disguised = true
}

// Observing the board and committing a chosen action are deliberately
// separate. Scoring another candidate never spends a once-per-turn tool.
export function rememberAction(x: Context, a: Action, m: Memory) {
  if (a.kind === 'draw' && x.opponent?.list && x.v.side === 'runner') m.collectedDraw = true
  if (a.kind === 'play' && a.creditCost === null) m.variableCost = a.id
  else if (m.variableCost) delete m.variableCost
  if (x.opponent?.list) rememberCards(x.v, a, m)
  if (x.v.side === 'runner') rememberRunner(x, a, m)
  // The second Seed Replacement menu focuses the selected ice, not the agenda.
  if (x.v.focus?.id === 'mandatory_seed_replacement' && a.kind === 'select') m.swapIce = a.card
  else if (m.swapIce) delete m.swapIce
  if (x.v.side === 'corp') rememberCorp(x, a, m)
  if (a.kind === 'score') m.success = true
}

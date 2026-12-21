import type { Context } from './context.ts'
import type { Memory } from './memory.ts'
import type { Action } from '../types.ts'
import type { BoundaryChoice, PreparedInstall, Pick } from './shared.ts'

// An immediate effect can ask several questions after the initiating
// action (including how to pay). Carry objectives, never option keys.
// Only the resolving physical source can use them. Consumers still
// have to find and evaluate a legal option in the current projection.
export type Intent = { source: string; title?: string; server?: string; install?: PreparedInstall }
export type BoundaryIntent = { site: string; via?: string; at: number; choices: BoundaryChoice[] }

function currentBoundary({ v, m }: Context) {
  const b = m.boundary
  if (!b || v.run?.server !== b.site || v.runSource?.uid !== b.via || v.eventCount === undefined) return
  const n = v.eventCount - b.at
  if (n < 0 || n > (v.events?.length ?? 0)) return
  if (n && v.events!.slice(-n).some(e => e.kind === 'run' && (e.start || e.redirect))) return
  return b
}

export function boundaryAnswer(x: Context, a: Action) {
  const { v } = x
  if (!x.m.boundary || v.phase !== 'choice' || v.funding || v.earlyChoice && v.window || a.trigger) return
  const choice = currentBoundary(x)?.choices.find(t => v.focus?.uid === t.source)
  if (!choice) return
  if (v.actions.some(t => t.amountOffer?.replaces))
    return choice.mode === (a.amountOffer?.value ?? 'breach')
  if (v.actions.some(t => t.mode === 'end')) return choice.mode === a.mode
}

export function currentIntent({ v, m }: Context) {
  if (v.phase !== 'choice' || v.funding || !v.focus || v.focus.uid !== m.intent?.source) return
  return m.intent
}

// Undefined means an intermediate prompt. If the intended parameter
// isn't offered, the ordinary picker handles this menu and expires it.
export function installAnswer(x: Context, a: Action) {
  const wanted = currentIntent(x)?.install
  if (!wanted || x.v.side !== 'runner' || a.trigger) return
  if (wanted.sacrifice && a.pickPurpose === 'trash') return a.card === wanted.sacrifice
  if (wanted.target) return a.pickPurpose === 'install' ? a.card === wanted.target : undefined
  if (wanted.card && (a.pickPurpose === 'hostOnIce' || a.pickPurpose === 'markIce'))
    return a.card === wanted.card
  const server = a.mode ?? a.server
  if (wanted.server && typeof server === 'string' && x.server(server))
    return server === wanted.server
  if (wanted.power !== undefined && typeof a.mode === 'number')
    return a.mode === wanted.power
}

export function completedVisits(x: Context) {
  const starts = Object.values(x.m.runs ?? {}).reduce((a, b) => a + b, 0)
  return starts - Number(!!(x.v.run && x.m.runs?.[x.v.run.server]))
}

export function rememberIntent(x: Context, pick: Pick, m: Memory) {
  if (pick.itinerary) {
    const { goals, resources, guide, visits } = pick.itinerary
    m.runGoal = { goals, resources, guide, byVisit: completedVisits(x) + visits }
  } else if (m.runGoal && x.v.phase === 'action' && !x.v.run) delete m.runGoal
  const { v } = x
  if (pick.boundaryChoices?.length && v.run && v.eventCount !== undefined)
    m.boundary = { site: v.run.server, via: v.runSource?.uid, at: v.eventCount, choices: pick.boundaryChoices }
  else if (m.boundary) {
    const active = currentBoundary(x)
    if (!active || v.phase === 'movement' || v.accessing) delete m.boundary
    else if (boundaryAnswer(x, pick.action) !== undefined) {
      const choices = active.choices.filter(t => t.source !== v.focus?.uid)
      if (choices.length) m.boundary = { ...active, choices }
      else delete m.boundary
    }
  }
  if (pick.distinctMode) m.distinctMode = pick.distinctMode
  else if (m.distinctMode && x.v.phase === 'action') delete m.distinctMode
  const source = pick.action.card
  const install = pick.installChoice
  const server = install?.server ?? pick.breachServer ?? pick.coverage?.server
  const pending = currentIntent(x)?.install
  if (pending?.target && installAnswer(x, pick.action)) {
    const { target, card, power, server } = pending
    if (pick.action.pickPurpose === 'trash') {
      m.intent = { source: x.v.focus!.uid, install: { target, card, server, power } }
    } else if (card || server || power !== undefined) {
      // The program being installed now owns its own on-install prompts.
      m.intent = { source: target, install: { card, server, power } }
    } else delete m.intent
    return
  }
  if (source && (pick.tutor || server || install) && (pick.action.kind === 'play' || pick.action.kind === 'ability')) {
    m.intent = { source, title: pick.tutor, server, ...(install && { install }) }
  } else if (m.intent && (x.v.phase === 'action' || x.v.run ||
      currentIntent(x) && (!m.intent.install || installAnswer(x, pick.action) !== undefined))) {
    delete m.intent
  }
}

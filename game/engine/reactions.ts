import { discardEvents } from '../registry.ts'
import type { Side } from '../types.ts'
import { choiceValue, duringRun, type Effect, type Flow, type Piece } from './api.ts'
import { noteOccurrence } from './turnHistory.ts'
import { refreshSubs } from './encounterSubs.ts'
import type { Match } from './match.ts'
import { enforceMemory } from './memory.ts'
import { action, def, title } from './pieces.ts'
import { isVisible } from './projection.ts'
import { other, sides, type Occurrence } from './state.ts'

// CR 9.12.2. Occurrences of one instruction share one reaction window.
export type ReactionWindow = Occurrence & {
  batch?: Occurrence[]
  retained?: Piece[] // Sources which see their own removal.
  conflicts?: Piece[] // Mandatory removals after matching install reactions.
}

type Pending = {
  card: Piece
  rule: string
  effect: Effect
  target?: Piece
  requiresActive: boolean
  marks?: Piece['marks']
  epoch?: number
}

function pending(
  card: Piece,
  rule: string,
  effect: Effect,
  target: Piece | undefined,
  requiresActive: boolean,
): Pending {
  return {
    card, rule, effect, target, requiresActive,
    marks: requiresActive || rule === 'trash' ? card.marks : undefined,
    epoch: card.marks.derezzed,
  }
}

// An exception to the active-card rule must apply to this occurrence.
// A single batch can contain different events (e.g. break and fullBreak).
function eventSources(g: Match, common: Piece[], event: string, retained?: Piece[]) {
  const persistent = g.run?.persistent
  const searchDiscards = discardEvents.has(event)
  if (!persistent && !searchDiscards && !retained?.length) return common

  const sources = common.slice()
  if (persistent && (duringRun(g) || event === 'runEnd'))
    for (const p of persistent)
      if (def(p).persistent?.on?.includes(event)) sources.push(p)
  if (searchDiscards)
    for (const side of sides)
      for (const p of g[side].discard)
        if (def(p).discardTriggers?.includes(event)) sources.push(p)
  if (retained) sources.push(...retained)
  return sources
}

function matchReactions(g: Match, window: ReactionWindow, delayed: Piece[]): Pending[] {
  const { event, target, batch, retained } = window
  if (g.run?.phase === 'encounter-ice') refreshSubs(g)
  const common = g.activeCards()
  const activeCount = common.length
  if (g.run?.flags.useSource && g.run.source && !common.includes(g.run.source))
    common.push(g.run.source)
  if (event === 'forfeit' && target && !common.includes(target)) common.push(target)
  if (event === 'derez' && target) {
    for (const key of Object.keys(target.marks)) if (key.startsWith('gained:')) delete target.marks[key]
    target.marks.derezzed = (target.marks.derezzed || 0) + 1
    if (g.run && target.card.type === 'ice') g.run.flags.derezzedIce = 1
  }
  if (event === 'runEnd' && g.run?.deferred) common.push(...g.run.deferred)
  common.push(...delayed)

  const queue: Pending[] = []
  const seen = new Set<Piece>()
  for (const { event: e, target: t, extra } of batch ?? [window]) {
    const sources = eventSources(g, common, e, retained)
    noteOccurrence(g, e, t)
    if (extra && t) {
      const index = sources.indexOf(t)
      queue.push(pending(t, e, extra, t, e !== 'access' && index >= 0 && index < activeCount))
    }
    for (let i = 0; i < sources.length; i++) {
      const p = sources[i]
      const d = def(p)
      const effect = d.on?.[e]
      if (!effect || d.when?.[e]?.(g, p, t) === false) continue
      // "One or more" matches only once. Preserve the target of a trash
      // instruction even if it changes zones during subsequent reactions.
      if (d.oncePerTrash && e === 'trash') {
        if (seen.has(p)) continue
        seen.add(p)
      }
      const subject = batch && event === 'trash' && t ? { ...t } : t
      queue.push(pending(p, 'on/' + e, effect, subject, i < activeCount))
    }
  }
  return queue
}

// CR 9.6.10. Zone changes replace marks. A derez also invalidates a
// pending ability even if its source has already been rezzed again.
function sourceValid({ card, marks, epoch, requiresActive }: Pending, active: Piece[]) {
  if (!marks) return true
  return (
    marks === card.marks &&
    epoch === marks.derezzed &&
    !marks.muted &&
    !marks.suppressHost &&
    (!requiresActive || active.includes(card))
  )
}

function windowClosed(g: Match, event: string) {
  const r = g.run
  if (!r) return false
  if (event === 'replaceBreach') return !!r.flags.noBreach
  if (event === 'encounter' && r.flags.bypass) return true
  return (r.ended || !!r.flags.redirected) &&
    (event === 'encounter' || event === 'approachIce' || event === 'approachServer' || event === 'runStart')
}

function* chooseReaction(g: Match, side: Side, list: Pending[], grouped: boolean): Flow<number> {
  const options = list.map((reaction) => {
    const { card, target, rule } = reaction
    let label = title(card)
    if (card.zone === 'installed' && list.some((o) => o.card !== card && o.card.id === card.id))
      label += ' · ' + (card.owner === 'corp' ? g.hiddenName(card) : 'Rig ' + (g.rig.indexOf(card) + 1))
    if (grouped && target && list.some((o) => o !== reaction && o.card === card) && isVisible(side, target))
      label += ' · ' + title(target)
    return { ...action('choice', label, card), [choiceValue]: JSON.stringify([rule, target?.uid]) }
  })
  return yield { side, phase: 'choice', prompt: 'Resolve which ability first?', options }
}

export function* resolveReactions(g: Match, window: ReactionWindow, delayed: Piece[]): Flow {
  const { event, batch, conflicts } = window
  const queue = matchReactions(g, window, delayed)
  // CR 10.3.1a / 9.2.4e. Match before checking uniqueness or memory.
  // Nested removals may invalidate sources before either player gets priority.
  let changed = false
  if (
    event === 'trash' &&
    batch?.some((o) => o.target?.marks.fromInstalled && o.target.owner === 'runner') &&
    g.memory() > g.maxMemory()
  ) {
    yield* enforceMemory(g)
    changed = true
  }
  if (conflicts?.length) {
    yield* g.trashMany(conflicts, 'game')
    changed = true
  }
  if (!queue.length) return

  for (const side of [g.active, other(g.active)]) {
    let list = queue.filter((e) => e.card.owner === side)
    while (list.length) {
      if (windowClosed(g, event)) return
      if (changed) {
        const active = g.activeCards(side)
        list = list.filter((e) => sourceValid(e, active))
        if (!list.length) break
      }
      const index = list.length === 1 ? 0 : yield* chooseReaction(g, side, list, !!batch)
      const { card, target, effect } = list.splice(index, 1)[0]
      changed = true
      if (event === 'encounter' && effect === window.extra && g.run) {
        // Interrupt the actual instruction. An earlier bypass may have
        // closed this reaction window before the ice ever triggers.
        g.run.flags.preventEncounter = 0
        yield* g.emit('beforeEncounter', card)
        if (g.run.flags.preventEncounter) continue
      }
      yield* g.controlled(card.owner, () => effect(g, card, target), card)
      yield* g.resolveEndRun()
      g.check()
    }
  }
}

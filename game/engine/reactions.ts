import { ask } from './ask.ts'
import { appendLabel, cardName, english, joinMessages, msg } from './messages.ts'
import { TurnOrder } from './turnOrder.ts'
import { rigCopies } from '../decisionLabels.ts'
import { discardEvents } from '../registry.ts'
import type { Side, View } from '../types.ts'
import { promptFields, hintFields, choiceValue, sourcePiece, duringRun, type Decision, type Effect, type Flow, type Piece } from './api.ts'
import { noteOccurrence } from './turnHistory.ts'
import { refreshSubs } from './encounterSubs.ts'
import type { Match } from './match.ts'
import { enforceMemory } from './memory.ts'
import { action, def, title } from './pieces.ts'
import { isVisible, publicCard, type Viewer } from './projection.ts'
import { central, other, sides, type Occurrence } from './state.ts'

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

// A conservative query for events emitted by a nested effect. Even a
// currently false "when" may match later. Don't inspect private discards.
export function observes(g: Match, event: string, delayed: Piece[], target?: Piece) {
  if (discardEvents.has(event)) return true
  const sources = eventSources(g, g.activeCards(), event)
  sources.push(...delayed)
  if (g.run?.flags.useSource && g.run.source) sources.push(g.run.source)
  if (event === 'runEnd' && g.run?.deferred) sources.push(...g.run.deferred)
  return sources.some(p => {
    const d = def(p)
    return d.on?.[event] && d.couldReact?.[event]?.(g, p, target) !== false
  })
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
  if (event === 'wouldEndRun') return !!r.preventEnd
  if (event === 'encounter' && (r.flags.bypass || !r.ice?.rezzed)) return true
  return (r.ended || !!r.flags.redirected) &&
    (event === 'encounter' || event === 'approachIce' || event === 'approachServer' || event === 'runStart')
}

// Decide one resolution at a time, after source validation. A missing target
// may appear after another reaction, so only invariant no-ops can be taken
// out of a group containing an unknown or interactive effect.
function orderHint(g: Match, { effect, card, target, rule }: Pending) {
  // An ice's own encounter instruction also opens an interrupt window.
  if (rule === 'encounter') return undefined
  return typeof effect.order === 'function' ? effect.order(g, card, target) : effect.order
}

// Keep unavailable optional abilities matched. An earlier decision can pay
// for one, create its target or lower the strength of the encountered ice.
function readyReactions(g: Match, side: Side, list: Pending[]) {
  return g.manualTiming(side) ? list : list.filter(p => orderHint(g, p) !== 'unavailable')
}

// Even a payout currently worth zero can increase before it resolves.
function variableIncome(g: Match, p: Pending, list: Pending[]) {
  return p.rule === 'on/turnStart' && def(p.card).usesAdvancementsAtTurnStart &&
    list.some(q => def(q.card).changesTurnStartAdvancements?.(g, q.card, p.card))
}

function smartOrder(g: Match, list: Pending[]) {
  const hints = list.map(p => {
    const hint = orderHint(g, p)
    if (typeof hint !== 'object') return hint
    return variableIncome(g, p, list) ? undefined : 'fixed'
  })
  const inert = hints.indexOf('inert')
  if (inert >= 0) return inert
  if (hints.every(h => h === 'noTargets' || h === 'dormant')) return 0
  if (hints.every(h => h === 'mark' || h === 'fixed' || h === 'noTargets')) return 0
  if (hints.every(h => h === 'finalPayout' || h === 'fixed')) return 0
  // Revealing the same top card twice is safe. A draw between reveals
  // changes what the Runner learns. Never auto-order a possible deck-out.
  if (hints.every(h => h === 'revealRD' || h === 'fixed')) return 0
  if (hints.every(h => h === 'corpDraw' || h === 'fixed') &&
      g.corp.deck.length >= hints.filter(h => h === 'corpDraw').length &&
      !g.observes('beforeDraw', g.corp.identity) && !g.observes('draw', g.corp.identity)) return 0
  if (hints.every(h => h === 'runnerDraw' || h === 'fixed') &&
      !g.observes('beforeDraw', g.runner.identity) && !g.observes('draw', g.runner.identity)) return 0
  // Optional single draws with no other consequences are interchangeable.
  // Keep each yes/no choice, including after seeing the previous draw.
  if (hints.every(h => h === 'optionalCorpDraw' || h === 'fixed') &&
      !g.observes('beforeDraw', g.corp.identity) && !g.observes('draw', g.corp.identity))
    return Math.max(0, hints.indexOf('fixed'))
  // Separate assignments can each go straight to their own target picker.
  // Two moves compete if the first can remove the other's destination.
  if (hints.every(h => h === 'assignment' || h === 'moveGrid' || h === 'fixed' || h === 'noTargets')) {
    const automatic = hints.findIndex(h => h === 'fixed' || h === 'noTargets')
    if (automatic >= 0) return automatic
    if (hints.indexOf('moveGrid') === hints.lastIndexOf('moveGrid')) return 0
    const movers = new Set(list.flatMap((e, i) => hints[i] === 'moveGrid' ? [e.card] : []))
    if (g.servers.every(s => central(s.id) || s.ice.length || s.root.some(p => !movers.has(p)))) return 0
  }
  // Put mandatory changes before a choice that can't interfere with them.
  // Archives recovery is also safe alongside the public no-target checks.
  const choice = hints.findIndex(h => h === 'recover' || h === 'soloChoice')
  if (choice < 0) return
  const independent = hints.every((h, i) =>
    i === choice || h === 'fixed' || (h === 'noTargets' && hints[choice] === 'recover'))
  if (independent) return hints.findIndex((_, i) => i !== choice)
}

// A nested window suspends the current ability and any plan for its siblings.
export type Resolving = {
  source?: string
  pending?: Pending[]
  turnOrder?: TurnOrder
  owner: Side
  event: string
  parent?: Resolving
}

export function suspendedOrder(g: Match, side: Side) {
  for (let step = g.resolving; step; step = step.parent)
    if (step.owner === side && step.turnOrder?.queued.length) return step
}

export function reactionView(g: Match, viewer: Viewer, d: Decision): View['reaction'] {
  const current = g.resolving
  const ordering = !!d.options[0]?.trigger
  if (d.phase === 'finished' || (!current && !ordering)) return
  const view: NonNullable<View['reaction']> = {}
  const plan = viewer === d.side ? suspendedOrder(g, d.side) : undefined
  if (plan?.pending) {
    const active = g.activeCards(d.side)
    if (plan.pending.every(p => sourceValid(p, active))) {
      const ids = new Map(plan.pending.map(({card}) => [card.uid, card.id]))
      view.queued = plan.turnOrder!.queued.map(uid => ({uid, id: ids.get(uid)!}))
    }
  }
  if (d.phase !== 'choice') return view.queued ? view : undefined
  if (viewer === d.side && d.turnOrder) view.order = d.turnOrder.menu(d.options)
  if (ordering && (viewer === d.side || viewer === 'omni' || d.options.every(o => publicCard(o[sourcePiece]))))
    view.ordering = true
  if (current?.source) view.source = g.resources.publicSource ?? current.source
  const parent = view.source !== current?.source ? current?.source : current?.parent?.source
  if (parent && parent !== view.source) view.parent = parent
  // Restate only choices this seat already saw. An install, derez or
  // bypass during the chosen ability can invalidate the rest.
  if (!ordering && (viewer === d.side || viewer === 'omni')) {
    for (let step = current; step; step = step.parent) {
      if (view.queued && step === plan) continue
      if (step.owner !== d.side || !step.pending?.length || windowClosed(g, step.event)) continue
      const active = g.activeCards(step.owner)
      const left = readyReactions(g, step.owner, step.pending.filter(p => sourceValid(p, active))).map(p => p.card.id)
      if (left.length) {
        view.pending = left
        break
      }
    }
  }
  return view.ordering || view.source || view.parent || view.pending || view.queued ? view : undefined
}

// Only decorate a menu that actually opens. Semantic IDs for an automatic
// resolution use the same menu without building explanations.
function explainOrder(g: Match, d: Decision, list: Pending[], grouped: boolean): Decision {
  let draws = 0
  let copies: Map<string, number> | undefined
  for (const [i, option] of d.options.entries()) {
    const p = list[i]
    const { card, target } = p
    if (card.zone === 'installed' && list.some(o => o.card !== card && o.card.id === card.id)) {
      if (card.owner === 'corp') appendLabel(option, g.hiddenMessage(card))
      else if (card.host) {
        const host = isVisible(d.side, card.host) ? cardName(title(card.host)) : g.hiddenMessage(card.host)
        appendLabel(option, msg('on {0} · {1}', host, g.hosted(card.host).indexOf(card) + 1))
      } else {
        copies ??= rigCopies(g.rig.filter(p => !p.host))
        const copy = copies.get(card.uid)
        appendLabel(option, copy ? msg('#{0}', copy) : msg('Rig'))
      }
    }
    if (grouped && target && list.some(o => o !== p && o.card === card) && isVisible(d.side, target))
      appendLabel(option, cardName(title(target)))
    const hint = orderHint(g, p)
    if (hint === 'runnerDraw') draws++
    if (!grouped && option.trigger === 'turnStart' && typeof hint === 'object') {
      if (hint.income > 0) option.triggerIncome = hint.income
      option.triggerMessage = msg('Gain {0}₡.', hint.income)
      if (variableIncome(g, p, list)) {
        option.variableIncome = true
        option.triggerMessage = msg('Gain {0}₡ now. Each advancement on this card is worth 1₡.', hint.income)
      }
    }
    const note = def(p.card).orderText?.[option.trigger!]
    if (hint === 'unavailable') option.triggerMessage = msg('Can’t use this ability right now.')
    else if (note) option.triggerMessage = typeof note === 'function' ? note(g, p.card) : note
    else if (hint === 'dormant' || hint === 'noTargets' || hint === 'inert')
      option.triggerMessage = msg('No effect if resolved now.')
    if (option.triggerMessage) option.triggerText = english(option.triggerMessage)
  }
  if (draws > 1) {
    const before = g.activeCards('runner').find(p => def(p).on?.beforeDraw &&
      def(p).couldReact?.beforeDraw?.(g, p, g.runner.identity))
    const text = before && def(before).orderText?.beforeDraw
    if (before && text) Object.assign(d, hintFields(joinMessages([cardName(title(before)), typeof text === 'function' ? text(g, before) : text])))
  }
  if (d.options.every(a => a.trigger === 'wouldEndRun'))
    Object.assign(d, hintFields(list[0].target
      ? msg('Only one can prevent this {0} effect.', cardName(title(list[0].target)))
      : msg('Only one can prevent this stop.')))
  return d
}

function reactionMenu(side: Side, list: Pending[]): Decision {
  const options = list.map(({ card, target, rule }) => ({
    ...action('choice', cardName(title(card)), card), pickPurpose: 'order' as const,
    trigger: rule.startsWith('on/') ? rule.slice(3) : rule,
    [sourcePiece]: card, [choiceValue]: JSON.stringify([rule, target?.uid]),
  }))
  return { side, phase: 'choice', ...promptFields(msg('Resolve which ability first?')), options }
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
    let ordered = false
    let turnOrder: TurnOrder | undefined
    while (list.length) {
      if (windowClosed(g, event)) return
      if (changed) {
        const active = g.activeCards(side)
        list = list.filter((e) => sourceValid(e, active))
        if (!list.length) break
      }
      const ready = list.length > 1 ? readyReactions(g, side, list) : list
      const scheduled = turnOrder?.next(ready)
      let index = 0
      if (scheduled !== undefined) index = list.indexOf(ready[scheduled])
      else if (list.length > 1) {
        // Always record and restore against the full set of matched effects.
        // Only the player's order picker uses the shorter list.
        const automatic = g.effectOrder(side, () => {
          if (!ready.length) return 0
          const pick = ready.length === 1 ? 0 : smartOrder(g, ready)
          return pick === undefined ? undefined : list.indexOf(ready[pick])
        }, () => reactionMenu(side, list))
        if (automatic === undefined) {
          ordered = true
          const offered = ready.length > 1 ? ready : list
          const menu = () => explainOrder(g, reactionMenu(side, offered), offered, !!batch)
          if (event === 'turnStart' && !batch && !window.extra)
            turnOrder ??= new TurnOrder(g.turnOrders ??= new Map(), side + '/' + g.active, menu().options)
          const selected = yield* ask(() => {
            const decision = menu()
            if (turnOrder) decision.turnOrder = turnOrder
            return decision
          })
          index = list.indexOf(offered[selected])
        } else index = automatic
      }
      const { card, target, effect } = list.splice(index, 1)[0]
      turnOrder?.take(card.uid)
      changed = true
      if (event === 'encounter' && effect === window.extra && g.run) {
        // Interrupt the actual instruction. An earlier bypass may have
        // closed this reaction window before the ice ever triggers.
        g.run.flags.preventEncounter = 0
        yield* g.emit('beforeEncounter', card)
        if (g.run.flags.preventEncounter) continue
      }
      const parent = g.resolving
      g.resolving = {
        // Capture visibility now. Later movement must not reveal an
        // unrevealed R&D access or link a hidden card to an installed copy.
        source: publicCard(card) ? card.id : undefined,
        owner: side, event, turnOrder, pending: ordered ? list : undefined, parent,
      }
      try {
        yield* g.controlled(card.owner, () => effect(g, card, target), card)
      } finally {
        g.resolving = parent
      }
      yield* g.resolveEndRun()
      g.check()
    }
  }
}

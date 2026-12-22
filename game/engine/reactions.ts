import { supportsEarlyQuestion } from './legacyQuestions.ts'
import { nextEvents, precedesIce, type ChoiceWindow } from './timing.ts'
import { nextIce } from './priority.ts'
import { reply, type Activity, type Offer, type Position, mechanic, domainQuestion } from './effects.ts'
import { appendLabel, cardName, english, joinMessages, msg } from './messages.ts'
import { TurnOrder } from './turnOrder.ts'
import { nativeReactions } from './native.ts'
import { nativeReady, nativeResolution, nativeSources, nativeWindowClosed, type Resolution } from './nativeReactions.ts'
import { rigCopies } from '../decisionLabels.ts'
import { ruleIndex } from './ruleIndex.ts'
import type { Side, View } from '../types.ts'
import { registry, promptFields, hintFields, choiceValue, sourcePiece, duringRun, type Decision, type Effect, type Flow, type Piece } from './api.ts'
import { noteOccurrence } from './turnHistory.ts'
import { refreshSubs } from './encounterSubs.ts'
import type { Match } from './match.ts'
import { enforceMemory } from './memory.ts'
import { declinedInArchives, declineRestOption, declineTiming } from './declineRest.ts'
import { action, copiedAgenda, def, programLocked } from './pieces.ts'
import { isVisible, publicCard, type Viewer } from './projection.ts'
import { interchangeableOrder } from './interchangeable.ts'
import { central, other, sides, type Occurrence } from './state.ts'
import { traceRule, traceSuccess, type TraceResult } from './trace.ts'

// CR 9.12.2. Occurrences of one instruction share one reaction window.
export type ReactionWindow = Occurrence & {
  trace?: TraceResult
  batch?: Occurrence[]
  retained?: Piece[] // Sources which see their own removal.
  conflicts?: Piece[] // Mandatory removals after matching install reactions.
}

export type Pending = {
  trace?: TraceResult
  card: Piece
  trigger: string
  intrinsic?: true
  target?: Piece
  requiresActive: boolean
  marks?: Piece['marks']
  epoch?: number
}

function pending(
  card: Piece,
  trigger: string,
  target: Piece | undefined,
  requiresActive: boolean,
  intrinsic?: true,
): Pending {
  return {
    card, trigger, intrinsic, target, requiresActive,
    marks: requiresActive || (intrinsic && trigger === 'trash') || def(card).inactiveTriggers ? card.marks : undefined,
    epoch: card.marks.derezzed,
  }
}

// The source has already matched. Read its printed text without asking
// whether it could trigger again now. The saved marks and epoch decide
// whether a later zone change or derez invalidated this occurrence.
function matchedEffect({ card, marks, trigger, intrinsic, trace }: Pending): Effect {
  if (trace) {
    const rule = traceRule(trace.origin)
    if (trigger !== 'successfulTrace' || !intrinsic || !Number.isSafeInteger(trace.margin) || trace.margin <= 0 ||
        !rule.success || trace.bonus && rule.repeatAt === undefined)
      throw Error('Invalid pending trace result')
    return (g, p) => traceSuccess({ g, p, ...trace })
  }
  const source = registry[card.id]
  const print = source.copiesAgendaText ? registry[copiedAgenda(card, marks) ?? card.id] : source
  if (intrinsic) {
    switch (trigger) {
      case 'access': case 'empty': case 'encounter': case 'install':
      case 'rez': case 'score': case 'steal': case 'trash': {
        const effect = print[trigger]
        if (effect) return effect
      }
    }
  } else if (print.on && Object.hasOwn(print.on, trigger)) return print.on[trigger]
  throw Error('Missing printed ability for ' + card.id + ' at ' + trigger)
}

// An ability in the opposing queue may be invisible throughout this
// decision. A missing printed rule must still block a live handoff.
export function verifyMatchedAbility(ability: Pending) {
  matchedEffect(ability)
}

// An exception to the active-card rule must apply to this occurrence.
// A single batch can contain different events (e.g. break and fullBreak).
function eventSources(g: Match, common: Piece[], event: string, retained?: Piece[]) {
  if (event === 'replaceBreach') common = common.concat(g.runner.hand.filter(p => def(p).replacesFromGrip && !g.run?.flags['lateReplacement:' + p.uid]))
  if (event === 'approachServer') common = common.concat(g.installed('corp').filter(p => !p.rezzed && def(p).rezOnApproach))
  if (event === 'beforeBreak') common = common.concat(g.installed('corp').filter(p => !p.rezzed && def(p).rezBeforeBreak))
  if (event === 'expose') common = common.concat(g.installed('corp').filter(p => !p.rezzed && def(p).on?.expose))
  if (event === 'beforeExpose') common = common.concat(g.installed('corp').filter(p => !p.rezzed && def(p).rezBeforeExpose))
  for (const { zone, events } of ruleIndex().inactiveEvents) {
    if (!events.has(event)) continue
    for (const side of sides) {
      const list = zone === 'installed' ? g.installed(side) : g[side][zone]
      common = common.concat(list.filter(p => def(p).inactiveTriggers?.[zone]?.includes(event) && !common.includes(p)))
    }
  }
  const persistent = g.run?.persistent
  const searchDiscards = ruleIndex().discardEvents.has(event)
  if (!persistent && !searchDiscards && !retained?.length) return common

  const sources = common.slice()
  if (persistent && (duringRun(g) || event === 'runEnd'))
    for (const p of persistent)
      if (def(p).persistent?.on?.includes(event)) sources.push(p)
  if (searchDiscards)
    for (const side of sides)
      for (const p of g[side].discard)
        if (def(p).discardTriggers?.includes(event)) sources.push(p)
  // A persistent upgrade can also see its own removal. Both exceptions
  // use the same snapshot, so match that source only once per occurrence.
  if (retained) for (const p of retained) if (!sources.includes(p)) sources.push(p)
  return sources
}

// A conservative query for events emitted by a nested effect. Even a
// currently false "when" may match later. Don't inspect private discards.
export function observes(g: Match, event: string, delayed: Piece[], target?: Piece) {
  if (ruleIndex().discardEvents.has(event)) return true
  const sources = eventSources(g, g.activeCards(), event)
  sources.push(...delayed)
  if (g.run?.flags.useSource && g.run.source) sources.push(g.run.source)
  if (event === 'runEnd' && g.run?.deferred) sources.push(...g.run.deferred)
  return sources.some(p => {
    const d = def(p)
    return d.on?.[event] && d.couldReact?.[event]?.(g, p, target) !== false
  })
}

// Only preview the very next trigger. Never choose reaction order, look
// through a redirect, or inspect a hidden zone to construct this offer.
export function earlyQuestion(
  g: Match, delayed: Piece[], side: Side, window: ChoiceWindow, stopping: boolean, previous?: Piece,
) {
  const r = g.run
  if (g.priorityIntent?.state === 'queued') return
  if (r ? r.ended || r.flags.redirected || r.flags.forcedDepth || r.flags.offRun : side !== g.active) return
  const beforeIce = precedesIce(window)
  const target = beforeIce ? nextIce(g) : undefined
  if (beforeIce ? !target : r?.position) return
  // At turn boundaries the active seat resolves its own triggers first.
  // Public turn questions must be independent of recurring refills.
  const common = g.activeCards(r ? undefined : side)
  if (r?.flags.useSource && r.source && !common.includes(r.source)) common.push(r.source)
  common.push(...delayed)
  for (const event of nextEvents[window]) {
    // At either turn boundary the active player resolves their own abilities first.
    // Never look through their opponent's facedown Archives for a preview.
    const ownDiscard = (event === 'turnStart' || event === 'turnEnd') && !r
    if (!ownDiscard && ruleIndex().discardEvents.has(event)) return
    const sources = ownDiscard
      ? common.concat(g[side].discard.filter(p => def(p).discardTriggers?.includes(event)))
      : eventSources(g, common, event)
    const matches = sources.filter(p => {
      const d = def(p)
      if (!d.on?.[event]) return false
      // Only an inferred question guarantees a public condition that
      // is valid before the occurrence is counted.
      const conditions = d.questions?.[event] && supportsEarlyQuestion(g, p, event) ? d.when : d.couldReact
      return conditions?.[event]?.(g, p, target) !== false
    })
    if (!matches.length) continue
    const [p] = matches
    if (matches.length !== 1 || !publicCard(p) || !supportsEarlyQuestion(g, p, event)) return
    // A queued preview is bound to the physical card's printed question.
    // Resolve copied questions at the actual trigger window instead.
    if (registry[p.id].copiesAgendaText) return
    const question = def(p).questions?.[event]
    if (!question || question.canAsk?.(g, p, target) === false) return
    const choices = question.offer({ g, p }, 'preview')
    const offer = choices.open()
    if (offer.side !== side || (offer.focus && offer.focus !== p) || offer.phase !== 'choice' ||
        !offer.options.length || offer.pickProgress || offer.pickSteps || offer.pickGroup) return
    if (question.publicTargets) {
      // Preserve automatic resolution of a forced target or an empty picker.
      if (!offer.options.some(o => o.kind === 'select') ||
          (offer.options.length === 1 && !offer.reviewTarget)) return
      const board = new Set([...g.installed('corp'), ...g.rig,
        ...g.hosted(p).filter(t => t.faceup)].map(t => t.uid))
      if (offer.options.some(o => o.kind === 'select' && !board.has(o.card!))) return
    }
    if (offer.options.some(o => !o.labelMessage || (o.kind === 'select'
      ? !question.publicTargets : o.kind !== 'choice' || o[choiceValue] === undefined))) return
    const unavailable = choices.unavailable || orderHint(g, pending(p, event, target, true)) === 'unavailable'
    // Reopen a question already offered in this window. Several paid
    // plays may be needed to make its affirmative answer available again.
    if (unavailable && ((!stopping && previous !== p) || !offer.options.some(o => o.answer === false))) return
    return { source: p, event, unavailable }
  }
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
  // CR 10.8.5: the printed result and effects observing a successful
  // trace become pending together. Copied subroutines retain their origin.
  if (window.trace && target)
    queue.push({ ...pending(target, event, target, false, true), trace: window.trace })
  const seen = new Set<Piece>()
  for (const { event: e, target: t, intrinsic } of batch ?? [window]) {
    const sources = eventSources(g, common, e, retained)
    noteOccurrence(g, e, t)
    if (intrinsic && t) {
      const index = sources.indexOf(t)
      queue.push(pending(t, e, t, e !== 'access' && index >= 0 && index < activeCount, intrinsic))
    }
    for (let i = 0; i < sources.length; i++) {
      const p = sources[i]
      const d = def(p)
      const effect = d.on?.[e]
      if (!effect || e === d.staticTrigger || d.when?.[e]?.(g, p, t) === false) continue
      if (e === 'encounter' && t && (def(t).noBypass || g.mod('noBypass', t)) && (d.ai?.optional?.kind === 'bypass' || d.ai?.bypassIce)) continue
      if (programLocked(g, p) && d.paidPrevention && e === 'beforeDamage') continue
      if ((e === 'beforeArchivesAccess' || e === 'access') && t && declinedInArchives(g, p, t, e)) continue
      if (d.nonrecursiveTrigger === e && resolvingTrigger(g.resolving, p, e)) continue
      // "One or more" matches only once. Preserve the target of a trash
      // instruction even if it changes zones during subsequent reactions.
      if (d.oncePerTrash && e === 'trash') {
        if (seen.has(p)) continue
        seen.add(p)
      }
      const subject = batch && e === 'trash' && t ? t.snapshot() : t
      const split = e === 'turnStart' && !g.legacyChoices && d.splitTurnStart?.(g, p)
      if (split) for (const trigger of split) queue.push(pending(p, trigger, subject, i < activeCount))
      else queue.push(pending(p, e, subject, i < activeCount))
    }
  }
  // Strength can change without a paid ability (e.g. entering an encounter).
  for (let i = 0; i < activeCount; i++) {
    const p = common[i]
    if (event !== 'weakHost' && p.host && def(p).when?.weakHost?.(g, p))
      queue.push(pending(p, 'weakHost', p.host, true))
    const trigger = staticCondition(g, p)
    if (trigger && !queue.some(entry => entry.card === p && entry.intrinsic && entry.trigger === 'install'))
      queue.push(pending(p, trigger, undefined, true))
  }
  return queue
}

// CR 9.6.7. Becoming tagged need not involve taking a tag. A static
// condition can match again, but never while the ability is still pending.
export function staticCondition(g: Match, p: Piece) {
  const d = def(p), trigger = d.staticTrigger
  if (!trigger || !d.on?.[trigger] || !d.when?.[trigger]?.(g, p)) return
  const queued = (entry: Pending) => entry.card === p &&
    (entry.trigger === trigger || entry.intrinsic && entry.trigger === 'install')
  for (let step = g.resolving; step; step = step.parent) {
    if (step.activeCard === p || step.remaining?.list.some(queued) || step.remaining?.opposing.some(queued)) return
  }
  return trigger
}

// CR 9.6.10. Zone changes replace marks. A derez also invalidates a
// pending ability even if its source has already been rezzed again.
function sourceValid(g: Match, { card, marks, epoch, requiresActive, intrinsic, trigger }: Pending, active: Piece[]) {
  // Film Critic and By Any Means move the accessed card before the Corp's
  // own access ability resolves. Independent observers can still resolve.
  if (intrinsic && trigger === 'access' && g.movedDuringAccess(card)) return false
  if (!marks) return true
  return (
    marks === card.marks &&
    epoch === marks.derezzed &&
    !marks.muted &&
    !marks.suppressHost &&
    (!requiresActive || active.includes(card))
  )
}

function validSources(g: Match, list: Pending[], active: Piece[]) {
  return nativeReactions ? nativeSources(g, list, active) : list.filter(p => sourceValid(g, p, active))
}

function windowClosed(g: Match, event: string) {
  const r = g.run
  if (!r) return false
  if (nativeReactions) return nativeWindowClosed(r, event)
  if (event === 'replaceBreach') return !!r.flags.noBreach
  if (event === 'wouldEndRun') return !!r.preventEnd
  if (event === "approachServer" && r.position > 0) return true
  if (event === 'encounter' && (r.flags.bypass || !r.ice?.rezzed)) return true
  return (r.ended || !!r.flags.redirected) &&
    (event === 'encounter' || event === 'approachIce' || event === 'approachServer' || event === 'runStart')
}

// Decide one resolution at a time, after source validation. A missing target
// may appear after another reaction, so only invariant no-ops can be taken
// out of a group containing an unknown or interactive effect.
function orderHint(g: Match, entry: Pending) {
  // An ice's own encounter instruction also opens an interrupt window.
  if (entry.intrinsic && entry.trigger === 'encounter') return undefined
  const { card, target } = entry
  const effect = matchedEffect(entry)
  if (effect.ready?.(g, card, target) === false) return 'unavailable'
  return typeof effect.order === 'function' ? effect.order(g, card, target) : effect.order
}

// Keep unavailable optional abilities matched. An earlier decision can pay
// for one, create its target or lower the strength of the encountered ice.
function readyReactions(g: Match, side: Side, list: Pending[]) {
  if (g.manualTiming(side) || !list.length) return list
  return nativeReactions ? nativeReady(g, list, orderHint) : list.filter(p => orderHint(g, p) !== 'unavailable')
}

// Even a payout currently worth zero can increase before it resolves.
function variableIncome(g: Match, p: Pending, list: Pending[]) {
  return !p.intrinsic && p.trigger === 'turnStart' && def(p.card).usesAdvancementsAtTurnStart &&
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
  activeCard: Piece
  pending?: Pending[]
  remaining?: Reactions
  turnOrder?: TurnOrder
  owner: Side
  event: string
  parent?: Resolving
}

// Copies with the same title are independent. The ongoing trigger already
// records its physical source, including when a nested choice is restored.
export function resolvingTrigger(active: Resolving | undefined, card: Piece, event: string) {
  for (let current = active; current; current = current.parent)
    if (current.event === event && current.activeCard === card) return true
  return false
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
    const pending = plan.pending
    if (!windowClosed(g, plan.event) && validSources(g, pending, active).length === pending.length) {
      const matches = plan.turnOrder!.queued.map(q =>
        typeof q === 'string' ? pending.find(p => p.card.uid === q) : pending.includes(q) ? q : undefined)
      if (matches.every(p => p !== undefined)) view.queued = matches.map(p => {
        const { uid, id } = p.card
        const repeated = p.card === plan.activeCard || pending.some(o => o !== p && o.card === p.card)
        return repeated && publicCard(p.target) ? { uid, id, subject: p.target.id } : { uid, id }
      })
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
      const left = readyReactions(g, step.owner, validSources(g, step.pending, active)).map(p => p.card.id)
      if (left.length) {
        view.pending = left
        break
      }
    }
  }
  return view.ordering || view.source || view.parent || view.pending || view.queued ? view : undefined
}

// The picker and the comparison of matching copies use the same quoted
// effects. Other automatic resolutions do not need these explanations.
function explainOrder(g: Match, d: Decision, list: Pending[], grouped: boolean): Decision {
  let draws = 0
  let copies: Map<string, number> | undefined
  for (const [i, option] of d.options.entries()) {
    const p = list[i]
    const { card, target } = p
    if (card.zone === 'installed' && list.some(o => o.card !== card && o.card.id === card.id)) {
      if (card.owner === 'corp') appendLabel(option, g.hiddenMessage(card))
      else if (card.host) {
        const host = isVisible(d.side, card.host) ? cardName(card.host) : g.hiddenMessage(card.host)
        appendLabel(option, msg('on {0} · {1}', host, g.hosted(card.host).indexOf(card) + 1))
      } else {
        copies ??= rigCopies(g.rig.filter(p => !p.host))
        const copy = copies.get(card.uid)
        appendLabel(option, copy ? msg('#{0}', copy) : msg('Rig'))
      }
    }
    if (grouped && target && list.some(o => o !== p && o.card === card) && isVisible(d.side, target)) {
      appendLabel(option, cardName(target))
      if (publicCard(target)) option.triggerSubject = target.uid
    }
    const hint = orderHint(g, p)
    if (hint === 'runnerDraw') draws++
    if (!grouped && option.trigger === 'turnStart' && typeof hint === 'object') {
      if (variableIncome(g, p, list)) {
        option.triggerMessage = msg('Gain {0}₡ now. Each advancement on this card is worth 1₡.', hint.income)
      } else {
        if (hint.income > 0) option.triggerIncome = hint.income
        option.triggerMessage = msg('Gain {0}₡.', hint.income)
      }
    }
    const rule = def(card)
    const delayed = card.marks.delayedInstance && p.trigger === 'turnEnd' ? rule.orderText?.delayedTurnEnd : undefined
    const note = delayed ?? rule.orderText?.[p.trigger] ?? (g.run?.flags.reactionShortcuts &&
      rule.declineRest?.timing === p.trigger ? rule.declineRest.hint : undefined)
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
    if (before && text) Object.assign(d, hintFields(joinMessages([cardName(before), typeof text === 'function' ? text(g, before) : text])))
  }
  if (d.options.every(a => a.trigger === 'wouldEndRun'))
    Object.assign(d, hintFields(list[0].target
      ? msg('Only one can prevent this {0} effect.', cardName(list[0].target))
      : msg('Only one can prevent this stop.')))
  return d
}

function reactionMenu(g: Match, side: Side, list: Pending[]): Decision {
  const options = list.map(({ card, target, trigger, intrinsic }) => {
    const identity = [intrinsic ? trigger : 'on/' + trigger, target?.uid]
    const entry = action('choice', cardName(card), card)
    // Repeated activations can outlive a single physical source. Keep the
    // durable activation number even if a different trigger resolves first.
    if (card.marks.delayedInstance) {
      identity.push('delayed/' + card.marks.delayedInstance)
      const copies = list.filter(p => p.card.uid === card.uid && p.card.marks.delayedInstance)
      if (copies.length > 1) {
        const earlier = copies.filter(p => p.card.marks.delayedInstance < card.marks.delayedInstance)
        appendLabel(entry, msg('#{0}', earlier.length + 1))
      }
    }
    // A single installed copy can defer an effect for several accesses
    // in the same run. The snapshots share a UID, but their creation
    // order persists even after a different queued effect resolves.
    if (trigger === 'runEnd' && g.run?.deferred?.includes(card) && !card.marks.delayedInstance) {
      const copies = g.run.deferred.filter(p => p.uid === card.uid && !p.marks.delayedInstance)
      if (copies.length > 1) {
        const instance = copies.indexOf(card) + 1
        identity.push('runEnd/' + instance)
        const number = msg('#{0}', instance)
        appendLabel(entry, number)
        // The table shows a physical copy number instead of the suffix
        // when there are several identical cards in the rig.
        if (g.rig.some(p => p.uid !== card.uid && p.id === card.id))
          entry.triggerMessage = joinMessages([msg('Ability'), number])
      }
    }
    // Delayed effects retain their public source even after a private move.
    // Two plays can share a UID. Use the opaque play key in the saved answer
    // and show only the relative play number, never a seat's log position.
    if (g.cardPoolVersion >= 6 && card.playAction) {
      const plays = [...new Set(list.flatMap(p =>
        p.card.id === card.id && p.card.playAction ? [p.card.playAction.key] : []))]
      if (plays.length > 1) {
        identity.push(card.playAction.key)
        appendLabel(entry, msg('#{0}', plays.indexOf(card.playAction.key) + 1))
      }
    }
    return { ...entry, pickPurpose: 'order' as const, trigger, [sourcePiece]: card, [choiceValue]: JSON.stringify(identity) }
  })
  // Grouping requires the same trigger and target on every option.
  return { side, phase: 'choice', orderSubject: list[0].target, ...promptFields(msg('Resolve which ability first?')), options }
}

type Matched = {
  g: Match
  event: string
  batch: boolean
  learnOrder: boolean
  queue: Pending[]
  changed: boolean
}

export function* resolveReactions(g: Match, window: ReactionWindow, delayed: Piece[]): Flow {
  const { event, batch, conflicts } = window
  const matched: Matched = {
    g, event, batch: !!batch, learnOrder: event === 'turnStart' && !batch && !window.intrinsic,
    queue: matchReactions(g, window, delayed), changed: false,
  }
  // Stored start orders identify each source by UID. Use occurrence-based
  // scheduling when two independent abilities have the same UID.
  if (matched.learnOrder && new Set(matched.queue.map(p => p.card)).size < matched.queue.length)
    matched.learnOrder = false
  // CR 10.3.1a / 9.2.4e. Match before checking uniqueness or memory.
  // Nested removals may invalidate sources before either player gets priority.
  if (conflicts?.length) {
    matched.changed = true
    return yield* simultaneous.resolve({ matched }, g.trashMany(conflicts, 'game'))
  }
  if (event === 'trash' && batch?.some(o => o.target?.marks.fromInstalled && o.target.owner === 'runner') &&
      g.memory() > g.maxMemory()) {
    matched.changed = true
    return yield* simultaneous.resolve({ matched }, enforceMemory(g))
  }
  return yield* startReactions(matched)
}

// Each window owns its matched reactions. An install can cause a trash
// window, which in turn owns any memory check caused by those removals.
const simultaneous = mechanic('simultaneous', ({ matched }: { matched: Matched }) => startReactions(matched),
  (child, { matched }) => matched.event === 'install' ? child.trash :
    matched.event === 'trash' && child.memory && child.mechanic !== 'simultaneous')

type Reactions = Omit<Matched, 'queue'> & {
  side: Side
  list: Pending[]
  opposing: Pending[]
  ordered: boolean
  turnOrder?: TurnOrder
}

function* startReactions({ queue, ...window }: Matched): Flow {
  if (!queue.length) return
  const side = window.g.active
  return yield* nextReaction({
    ...window, side, ordered: false,
    list: queue.filter(e => e.card.owner === side),
    opposing: queue.filter(e => e.card.owner !== side),
  })
}

// A decline must have no other effect. Only opted-in printed abilities
// at one occurrence can share an answer across copies.
function declineSources({ g, event, batch }: Reactions, ready: Pending[]) {
  if (batch || (event !== 'encounter' && event !== 'beforeArchivesAccess')) return
  const target = ready[0].target
  if (event === 'beforeArchivesAccess' && (target?.zone !== 'discard' || !target.faceup)) return
  if (ready.some(p => p.target !== target || p.trigger !== event)) return
  const seen = new Set<string>(), repeated = new Map<string, Piece>()
  for (const { card, intrinsic } of ready) {
    if (intrinsic || declineTiming(g, card) !== event) continue
    if (seen.has(card.id)) repeated.set(card.id, card)
    seen.add(card.id)
  }
  if (repeated.size) return [...repeated.values()]
}

function matchingCopy(p: Pending, event: string, id: string, target: Piece | undefined) {
  return !p.intrinsic && p.trigger === event && p.card.id === id && p.target === target
}

// Each flag belongs to a single frozen offer. Earlier versions might
// have answered an offer without recognizing one of its shortcuts.
function clearReactionShortcuts(g: Match) {
  delete g.flags.declineCopies
  delete g.flags.jointDecline
  if (g.run) delete g.run.flags.reactionShortcuts
}

// Both menus answer the printed ability by its original index. A joint
// decline replaces the ordinary decline only on newly opened questions.
export function reactionAnswers<T>(g: Match, focus: Piece | undefined, offer: Offer<T>): Offer<T> {
  const { flags, resolving } = g
  const count = flags.declineCopies || flags.jointDecline
  if (!count || !focus || resolving?.activeCard !== focus ||
      declineTiming(g, focus) !== resolving.event ||
      !resolving.pending?.length || count !== resolving.pending.length + 1) return offer
  const { event, pending } = resolving
  if (event === 'trash') {
    if (!resolving.remaining?.batch || !pending.every(p => !p.intrinsic && p.card === focus && p.trigger === event)) return offer
  } else if (!pending.every(p => matchingCopy(p, event, focus.id, pending[0].target))) return offer
  const mode = event === 'trash' ? 'skip-trashes' : event === 'encounter' ? 'skip-encounter' :
    event === 'beforeArchivesAccess' ? 'skip-card' : 'skip-window'
  let original: Decision, decline: number
  return {
    ...offer,
    open() {
      original = offer.open()
      decline = original.options.findIndex(o => o.answer === false || o.mode === 'decline' || o[choiceValue] === 'decline')
      if (decline < 0) return original
      const options = original.options.slice()
      if (!flags.declineCopies) options.splice(decline, 1)
      options.push(declineRestOption(focus, mode))
      return { ...original, options }
    },
    take(index, d) {
      clearReactionShortcuts(g)
      const answer = d.options[index]
      if (answer.mode === mode) {
        // The current seat's ordered list is shared with the window, even
        // after a restore. The opposing seat and later windows are untouched.
        pending.length = 0
        return offer.take(decline, original)
      }
      return offer.take(original.options.indexOf(answer), original)
    },
  }
}

type ReactionOrder = { reactions: Reactions; ready?: Pending[] }
// Bind both single answers and scheduled orders to the same occurrences.
// The live menu can be reordered without moving a trigger to another card.
const occurrences = new WeakMap<Decision, Map<Decision['options'][number], Pending>>()
function orderDecision({ reactions, ready }: ReactionOrder): Decision {
  const { g, side, event, batch, turnOrder, list } = reactions
  const offered = ready ?? list
  const decision = explainOrder(g, reactionMenu(g, side, offered), offered, batch)
  const matched = new Map(offered.map((p, i) => [decision.options[i], p]))
  occurrences.set(decision, matched)
  const declines = g.run?.flags.reactionShortcuts && declineSources(reactions, offered)
  if (declines) {
    const mode = event === 'encounter' ? 'skip-encounter' : 'skip-card'
    if (mode === 'skip-card') decision.focus = offered[0].target
    for (const card of declines)
      decision.options.push({ ...declineRestOption(card, mode), [sourcePiece]: card })
  }
  if (turnOrder) {
    decision.turnOrder = turnOrder
    if (!reactions.learnOrder) turnOrder.offer(matched)
  }
  return decision
}

const onOrder = reply(function* ({ reactions, ready }: ReactionOrder, { decision, index }: { decision: Decision; index: number }): Flow {
  const chosen = decision.options[index]
  // An order restored from an older build never implied a joint answer.
  clearReactionShortcuts(reactions.g)
  if (chosen.mode === 'skip-encounter' || chosen.mode === 'skip-card') {
    // Keep unavailable matches. An intervening ability can still enable one.
    const offered = ready ?? reactions.list
    const declined = new Set(offered.filter(p => matchingCopy(p, reactions.event, chosen.id!, offered[0].target)))
    reactions.list = reactions.list.filter(p => !declined.has(p))
    return yield* nextReaction(reactions)
  }
  const selected = reactions.list.indexOf(occurrences.get(decision)!.get(chosen)!)
  if (selected < 0) throw Error('Missing matched ability')
  return yield* takeReaction(reactions, selected)
})

const chooseOrder = domainQuestion({ choose: 'trigger-order' }, orderDecision, onOrder, true)

// Resolve at most one ability. Its payment, installation or nested window
// can change both availability and ordering before the next occurrence.
function resolution({ g, side, event, list, turnOrder }: Reactions): Resolution {
  if (list.length === 1 && !turnOrder?.queued.length) return { pick: 0 }
  if (nativeReactions) return nativeResolution(g, side, event, list, turnOrder, orderHint)
  // Offers that use the determined central quota (Rip Deal) follow
  // choices that increase that quota, such as Nerve Agent.
  const adjusting = event === 'accessCount' && !g.legacyChoices && list.some(e => def(e.card).usesAccessQuota)
    ? list.filter(e => !def(e.card).usesAccessQuota) : undefined
  const candidates = adjusting?.length ? adjusting : list
  if (candidates !== list && candidates.length === 1) return { pick: list.indexOf(candidates[0]) }
  const ready = candidates.length > 1 ? readyReactions(g, side, candidates) : candidates
  const scheduled = turnOrder?.next(ready)
  if (scheduled !== undefined) return { pick: list.indexOf(ready[scheduled]) }
  if (list.length === 1) return { pick: 0 }
  if (!g.manualTiming(side)) {
    if (!ready.length) return { pick: list.indexOf(candidates[0]) }
    const pick = ready.length === 1 ? 0 : smartOrder(g, ready)
    if (pick !== undefined) return { pick: list.indexOf(ready[pick]) }
  }
  return { ready }
}

function* nextReaction(reactions: Reactions): Flow {
  const { g, event, changed } = reactions
  clearReactionShortcuts(g)
  // CR 8.4.3b. A card swapped into a batch of drawn cards takes
  // the original's place for subsequent reactions to that draw.
  if (event === 'draw' && changed) {
    for (const entry of [...reactions.list, ...reactions.opposing]) {
      if (entry.trigger !== 'cardDrawn' || entry.target?.zone !== 'discard') continue
      const key = 'drawSwap:' + entry.target.uid
      const next = g.corp.hand.find(p => p.marks[key])
      if (next) entry.target = next
    }
  }
  while (reactions.list.length || reactions.opposing.length) {
    if (windowClosed(g, event)) return
    if (!reactions.list.length) {
      reactions.side = other(reactions.side)
      reactions.list = reactions.opposing
      reactions.opposing = []
      reactions.ordered = false
      reactions.turnOrder = undefined
    }
    const { side } = reactions
    if (changed) {
      const active = g.activeCards(side)
      reactions.list = validSources(g, reactions.list, active)
      if (!reactions.list.length) continue
    }
    const { list } = reactions
    // Simultaneous trashes can award one optional counter per card. Only
    // coalesce identical, target-independent rewards on one physical copy
    // once this player's remaining abilities have no ordering alternatives.
    if (reactions.batch && list.length > 1 && !g.manualTiming(side) && g.cardPoolVersion >= 6) {
      const first = list[0], effect = matchedEffect(first)
      if (effect.repeatCounters && list.every(e => e.card === first.card &&
          e.trigger === first.trigger && matchedEffect(e) === effect)) {
        const count = list.length
        list.length = 0
        reactions.changed = true
        return yield* resolveAbility(reactions, first, count)
      }
      // A payment or payout may itself trigger abilities. Resolve each
      // acceptance separately. Only a decline covers the other identical
      // offers; an intervening effect or another copy keeps its own order.
      if ((event === 'trash' || event === 'damage') && declineTiming(g, first.card) === 'trash' &&
          list.every(e => !e.intrinsic && e.card === first.card && e.trigger === 'trash' && matchedEffect(e) === effect)) {
        reactions.ordered = true
        g.flags.jointDecline = list.length
        return yield* takeReaction(reactions, 0)
      }
    }
    const choice = resolution(reactions)
    if ('pick' in choice) return yield* takeReaction(reactions, choice.pick)
    const { ready } = choice
    // Only the player's order picker uses the shorter list. Freeze the
    // offered subset before pausing so a new Smart policy cannot replay it.
    if (!g.manualTiming(side)) {
      const { card, target } = ready[0]
      if (!reactions.batch && !reactions.learnOrder && ready.length === list.length &&
          ready.every(p => matchingCopy(p, event, card.id, target)) &&
          interchangeableOrder(g, explainOrder(g, reactionMenu(g, side, ready), ready, false))) {
        reactions.ordered = true
        if (event !== 'trash' && declineTiming(g, card) === event &&
            (event !== 'beforeArchivesAccess' || target?.zone === 'discard' && target.faceup))
          g.flags.jointDecline = ready.length
        return yield* takeReaction(reactions, 0)
      }
    }
    reactions.ordered = true
    const order: ReactionOrder = { reactions, ready: ready.length > 1 && ready.length < list.length ? ready : undefined }
    // As with Archives, remember whether this offer included shortcuts.
    // The existing saved list identifies the copies, even after a restart.
    if (g.run && !g.manualTiming(side) && declineSources(reactions, ready))
      g.run.flags.reactionShortcuts = 1
    reactions.turnOrder ??= reactions.learnOrder
      ? new TurnOrder(g.turnOrders ??= new Map(), side + '/' + g.active, orderDecision(order).options)
      : new TurnOrder()
    return yield* chooseOrder(order)
  }
}

function* takeReaction(reactions: Reactions, index: number): Flow {
  const { g, event, list, turnOrder } = reactions
  const pending = list.splice(index, 1)[0]
  turnOrder?.take(pending.card.uid)
  reactions.changed = true
  if (event === 'encounter' && pending.intrinsic && pending.trigger === 'encounter' && g.run) {
    // Interrupt the ice's own encounter instruction. An earlier bypass
    // may have closed the window before this ability ever triggered.
    g.run.flags.preventEncounter = 0
    return yield* encounterInterrupt.resolve({ reactions, pending }, g.emit('beforeEncounter', pending.card))
  }
  return yield* resolveAbility(reactions, pending)
}

const encounterInterrupt = mechanic('encounter-ability', function* (
  { reactions, pending }: { reactions: Reactions; pending: Pending },
): Flow {
  if (reactions.g.run!.flags.preventEncounter) return yield* nextReaction(reactions)
  return yield* resolveAbility(reactions, pending)
}, child => child.event === 'beforeEncounter')

function* resolveAbility(reactions: Reactions, entry: Pending, copies?: number): Flow {
  const { card, target } = entry
  const effect = matchedEffect(entry)
  const { g, event, list, ordered, turnOrder } = reactions
  const ability = g.controlled(card.owner, () => copies ? effect.repeatCounters!(g, card, copies) : effect(g, card, target), card)
  const concealed = publicCard(card) ? undefined : true
  const occurrence: Trigger = list.length || reactions.opposing.length
    ? { g, concealed, remaining: reactions }
    : { g, concealed, event, ordered, turnOrder }
  if (event === 'install' && def(card).tracksGripHardware) occurrence.hardware = target
  enterReaction(occurrence, card, card.owner)
  return yield* triggered.resolve(occurrence, ability)
}

// Only the chosen agenda resolves. Don't score it again or notify observers
// of a new score. It owns any printed choices nested under the copying card.
export function repeatScore(g: Match, card: Piece): Flow {
  return startReactions({
    g, event: 'scoreAbility', batch: false, learnOrder: false, changed: false,
    queue: [pending(card, 'score', card, false, true)],
  })
}

// When siblings remain, the shared reaction window owns their order and
// event. The last ability needs only the facts still visible while it resolves.
type Trigger = { g: Match; concealed?: true; hardware?: Piece } & (
  | { remaining: Reactions }
  | { event: string; ordered: boolean; turnOrder?: TurnOrder }
)

// Read the occurrence that actually interrupted the parent. Looking any
// deeper could attribute a nested payment or install to the wrong ability.
export function directReactionEvent(child: Activity | undefined, { choice, selection }: Position): string | undefined {
  if (!child) return choice.choose === 'trigger-order' ? (selection as { reactions: Reactions }).reactions.event : undefined
  if (!('mechanic' in child.owner)) return
  const state = child.state
  switch (child.owner.mechanic) {
    case 'encounter-ability': return 'encounter'
    case 'trigger': {
      const trigger = state as Trigger
      return 'remaining' in trigger ? trigger.remaining.event : trigger.event
    }
    case 'reactions': return (state as { window: ReactionWindow }).window.event
    case 'simultaneous': return (state as { matched: Matched }).matched.event
    case 'reaction-window': {
      const window = state as InterruptedWindow
      return 'remaining' in window ? window.remaining.event : window.event
    }
  }
}

function enterReaction(data: Trigger, card: Piece, owner: Side, print = card.id) {
  const { g, concealed } = data
  const { event, ordered, turnOrder } = 'remaining' in data ? data.remaining : data
  const list = 'remaining' in data ? data.remaining.list : []
  // Damage and the cards it trashes share one simultaneous trash window
  // for nonrecursive triggers and grouping.
  g.resolving = {
    event: event === 'damage' ? 'trash' : event, owner, source: concealed ? undefined : print, activeCard: card,
    parent: g.resolving, pending: ordered ? list : undefined, turnOrder,
    remaining: 'remaining' in data ? data.remaining : undefined,
  }
}

export function restoreReaction({ owner, state, control }: Activity) {
  if (!('mechanic' in owner) || owner.mechanic !== 'trigger') return
  const data = state as Trigger
  const source = control?.source
  if (!source || typeof source === 'string' || !control.side || control.subroutine ||
      ('remaining' in data && data.remaining.side !== control.side))
    throw Error('Invalid active trigger')
  // The trigger may have flipped its own card before opening a question.
  // Its action keeps the public print that began resolving.
  const { action, card } = source
  const print = action?.kind === 'ability' && action.uid === card.uid ? action.id : card.id
  enterReaction(data, card, control.side, print)
}

const triggered = mechanic('trigger', function* (data: Trigger): Flow {
  const { g } = data
  if (g.run?.wouldEnd) {
    const window = 'remaining' in data ? { g, remaining: data.remaining } : { g, event: data.event }
    return yield* interrupted.resolve(window, g.resolveEndRun())
  }
  g.check()
  if ('remaining' in data) return yield* nextReaction(data.remaining)
}, (child, state) => {
  const side = child.parent.control?.side
  if (!side || child.source?.owner !== side || !child.ability ||
      ('remaining' in state && state.remaining.side !== side)) return false
  // The printed install question already stores its subject, including
  // in older positions. Keep it when the next install opens its own window.
  if (child.trigger === 'install' && def(child.source).tracksGripHardware && child.ownChoice) {
    const hardware = (child.selection as { t?: Piece }).t
    return hardware?.card.type === 'hardware' && { hardware }
  }
  return !state.hardware || (child.trigger === 'install' && !!def(child.source).tracksGripHardware &&
    state.hardware.card.type === 'hardware')
}, ({ g }) => { g.resolving = g.resolving!.parent })

type InterruptedWindow = { g: Match } & ({ remaining: Reactions } | { event: string })

const interrupted = mechanic('reaction-window', function* (window: InterruptedWindow): Flow {
  window.g.check()
  if ('remaining' in window) return yield* nextReaction(window.remaining)
}, child => child.mechanic === 'run-interrupt')

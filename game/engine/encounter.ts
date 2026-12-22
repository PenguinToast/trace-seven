import { declaresRule } from '../reboot.ts'
import { ruleIndex } from './ruleIndex.ts'
import { publicCard } from './projection.ts'
import { cardOrigin } from './logOrigin.ts'
import { ask, reply, domainQuestion, mechanic, type Position } from './effects.ts'
import type { Interruption } from './interruption.ts'
import type { Action, BreakPlan, CardAction, CascadeRow } from '../types.ts'
import { InvalidBreak } from './errors.ts'
import { cardName, labeled, msg } from './messages.ts'
import * as L from './logMessages.ts'
import { promptFields, choiceValue, type BreakTargets, type Decision, type ManualBreak, type Flow, type Game, type Piece, type Run, type Site, type Subroutine, type Option } from './api.ts'
import type { Match } from './match.ts'
import { def, encounterAbility } from './pieces.ts'
import { breakRestriction } from './breakRequirements.ts'
import { passIce } from './run.ts'
import { bag, offRun } from './state.ts'
import { describeSub, EncounterRow, refreshSubs, replacementSub, settleSub } from './encounterSubs.ts'
import { iceBreakRestriction } from './requirements.ts'
import { printedCap } from './encounterData.ts'
import { nativeBreakers } from './native.ts'
import { nativeLimits, nativeRemaining } from './nativeBreakers.ts'
import { isVisible } from './projection.ts'
import type { LiveCascadeRow, Resolution } from './cascades.ts'

function breakLimits(g: Game, ice: Piece, source: Piece, printedOnly: boolean) {
  const key = 'printedLimit:' + ice.uid
  const rule = def(ice).maxPrintedBreak
  const cap = typeof rule === 'function' ? rule(g, ice, source)
    : printedCap(rule, ice.server, (ice.counters.advancement ?? 0) + (rule?.advancement ? g.mod('virtualAdvancements', ice, 'corp') : 0))
  const runCap = g.run?.flags[key], encounterCap = g.run?.boosts[key], gripPerRow = g.run?.flags.gripRunCost
  // Recheck the ice's own ability after every payment and reaction.
  const restricted = !printedOnly && source === ice && !!iceBreakRestriction(g, def(ice).iceBreakRestriction)
  // Most encounters have no limits. Avoid marshalling their rows.
  if (cap === Infinity && runCap === undefined && encounterCap === undefined &&
      (printedOnly || !gripPerRow && !restricted)) return Infinity
  const rows = g.run!.subs
  if (nativeBreakers) return nativeLimits(rows, cap, runCap, encounterCap, gripPerRow, g.runner.hand.length, restricted, printedOnly)
  const limit = Math.min(cap, runCap ?? Infinity, encounterCap ?? Infinity)
  const left = Math.max(0, limit - rows.filter(s => s.native && s.broken).length)
  if (printedOnly) return left
  if (restricted) return 0
  const budget = gripPerRow ? Math.floor(g.runner.hand.length / gripPerRow) : Infinity
  return Math.min(budget, left + rows.filter(s => !s.native && !s.broken && !s.fired).length)
}
export function printedLeft(g: Game, ice: Piece, source: Piece) {
  return breakLimits(g, ice, source, true)
}
export function breakLimit(g: Game, ice: Piece, source: Piece) {
  return breakLimits(g, ice, source, false)
}
export function* breakSubs(g: Match, p: Piece, n: number, targets?: BreakTargets, creditsPaid = 0, action?: CardAction): Flow {
  const r = g.run!,
    ice = r.ice!
  const remaining = (Array.isArray(targets) ? targets : r.subs).filter((s) => !s.broken && !s.fired)
  const max = g.breakLimit(ice, p)
  if (!n || breakRestriction(g, p, remaining.length, max)) return
  n = Math.min(n, remaining.length, max)
  const data: Breaking = { g, r, p, n, creditsPaid, indices: [], action }
  if (typeof targets === 'string') data.selection = targets
  return yield* chooseBreak(data, targets && !data.selection ? remaining : undefined)
}

type Breaking = {
  g: Match; r: Run; p: Piece; n: number; creditsPaid: number; indices: number[]
  action?: CardAction; selection?: ManualBreak
}

type Batch = Pick<Breaking, 'g' | 'r' | 'p'> & Partial<Pick<Breaking, 'indices' | 'selection'>>
function breakStep(data: Batch, automatic?: Run['subs']) {
  const { g, r, p, indices, selection } = data
  const candidates = automatic ?? r.subs, printed = g.printedLeft(r.ice!, p), endOnly = !!def(p).onlyEndSub
  if (nativeBreakers) return nativeRemaining(candidates, printed, endOnly, indices?.length ?? 0, selection, !!automatic)
  const remaining = candidates.filter(s => !s.broken && !s.fired && (printed || !s.native)
    && (!endOnly || /^End the run\.?$/i.test(s.label)))
  const next = !remaining.length ? 'finish' : !automatic && (remaining.length > 1 || canStop(data)) ? 'prompt' : 'break'
  return { remaining, next }
}

const breakable = (data: Batch) => breakStep(data).remaining

export function paidSubOffer(g: Match, p: Piece, price: number, skipRepeats = false): Action['paidSub'] {
  const r = g.run
  if (!r?.ice?.rezzed || breakRestriction(g, p)) return
  const legal = new Set(breakable({ g, r, p }))
  if (legal.size) return { ice: r.ice.uid, price, skipRepeats, eligible: r.subs.flatMap((s, i) => legal.has(s) ? [i] : []) }
}

// A hint cannot outlive this Yes. Funding and interrupts get real decisions.
// Never feed a row to a new trigger, even one from the same source.
export function planPaidSub(g: Match, p: Piece, offer: NonNullable<Action['paidSub']>, plan: BreakPlan) {
  const r = g.run, ice = r?.ice, index = plan?.subs?.[0]
  if (!ice || !r || ice.uid !== offer.ice || plan?.ice !== offer.ice ||
      !Array.isArray(plan.subs) || plan.subs.length !== 1 || !offer.eligible.includes(index) ||
      !paidSubOffer(g, p, offer.price)?.eligible.includes(index))
    throw new InvalidBreak('Invalid subroutine selection')
  const row = r.subs[index], replacement = replacementSub(g), noEnd = r.flags.noEtr
  return (d: Decision) => {
    if (g.run !== r || r.ice !== ice || ice.uid !== offer.ice || r.subs[index] !== row || !ice.rezzed ||
        replacementSub(g) !== replacement || r.flags.noEtr !== noEnd ||
        d.side !== 'runner' || d.phase !== 'choice' || d.focus !== p)
      return -1
    const targets = new Set(offer.eligible)
    for (const o of d.options)
      if (o.subIndex === undefined || !targets.delete(o.subIndex) || o[choiceValue] !== 'sub/' + ice.uid + '/' + o.subIndex)
        return -1
    return targets.size ? -1 : d.options.findIndex(o => o.subIndex === index)
  }
}

const canStop = ({ indices, selection }: Batch) =>
  selection === 'optional' || (!!indices?.length && selection !== 'exact')

function* chooseBreak(data: Breaking, automatic?: Run['subs']): Flow {
  while (data.indices.length < data.n) {
    const { remaining, next } = breakStep(data, automatic)
    if (next === 'finish') break
    if (next === 'prompt') return yield* breakChoice(data)
    recordBreak(data, remaining[0])
  }
  return yield* finishBreak(data)
}

const onBreakChoice = reply(function* (data: Breaking, option: Option): Flow {
  if (option.mode === 'done' && canStop(data)) return yield* finishBreak(data)
  const chosen = data.r.subs[option.subIndex!]
  if (!breakable(data).includes(chosen)) throw new InvalidBreak('Invalid selection of subroutines')
  recordBreak(data, chosen)
  return yield* chooseBreak(data)
})

const breakChoice = domainQuestion({ choose: 'break-subroutine' }, (data: Breaking) => {
  const { g, r, p } = data
  const ice = r.ice!, remaining = breakable(data), replacement = replacementSub(g)
  const options: Option[] = remaining.map((s) => {
    const subIndex = r.subs.indexOf(s)
    const { labelMessage } = describeSub(replacement ?? s, r.flags.noEtr)
    return { kind: 'choice', ...labeled(msg('↳ {0}', labelMessage)), subIndex, [choiceValue]: 'sub/' + ice.uid + '/' + subIndex }
  })
  if (canStop(data)) options.push({ kind: 'choice', ...labeled(msg('Done')), mode: 'done', [choiceValue]: 'done' })
  return { side: 'runner', phase: 'choice', ...promptFields(msg('Break a subroutine · {0}', cardName(ice))), focus: p, options }
}, onBreakChoice)

function recordBreak({ g, p, r, indices }: Breaking, s: Run['subs'][number]) {
  settleSub(s, replacementSub(g), r.flags.noEtr)
  s.by = p
  s.broken = true
  indices.push(r.subs.indexOf(s))
  r.flags.broken = (r.flags.broken || 0) + 1
}

// Only this activation's selected rows can be protected. Resolve interrupts
// before reporting the break, which also keeps full-break reactions honest.
function* finishBreak(data: Breaking): Flow {
  const { g, r, indices } = data
  if (!indices.length) return
  if (r.flags.gripRunCost || g.servers.some(s => s.root.some(t => def(t).rezBeforeBreak && def(t).when?.beforeBreak?.(g, t, r.ice)))) {
    for (const i of indices) r.boosts['breaking:' + i] = 1
    return yield* protectBreak.resolve(data, g.emit('beforeBreak', r.ice))
  }
  return yield* reportBreak(data)
}

const protectBreak = mechanic('protect-subroutine', function* (data: Breaking): Flow {
  const { r } = data
  const indices = data.indices.filter(i => {
    const key = 'breaking:' + i
    const broken = !!r.boosts[key]
    delete r.boosts[key]
    if (!broken) {
      const row = r.subs[i]
      row.broken = false
      delete row.by
      delete row.settled
      r.flags.broken--
    }
    return broken
  })
  return yield* reportBreak({ ...data, indices })
}, child => child.event === 'beforeBreak')

function* reportBreak({ g, r, p, creditsPaid, indices, action }: Breaking): Flow {
  const ice = r.ice!
  const allBroken = r.subs.every((s) => s.broken)
  // Record resolved targets before triggers can move either card. Never
  // link a hidden handle to its identity in a public transcript.
  const result = isVisible('runner', ice) && isVisible('runner', p) && isVisible('corp', p)
    ? Object.freeze({
        source: Object.freeze({ id: p.id, uid: p.uid }),
        ice: Object.freeze({ id: ice.id, uid: ice.uid }),
        indices: Object.freeze(indices),
        live: r.subs.filter((s) => !s.broken && !s.fired).length,
        full: allBroken,
      })
    : undefined
  // A bioroid's price is per activation, even if the Runner chose fewer
  // subroutines than it can break. The ice is the target, not the actor.
  const cost = p === ice ? def(ice).iceBreakCost : undefined
  const broken = indices.length
  r.flags.brokenNow = broken
  if (broken && g.subtype(p, 'icebreaker') && g.deckIncludes('corp', d => !!d.tracksBreakers))
    r.flags['breaker:' + p.uid] = 1
  const text = cost === undefined
    ? L.line(p.owner, 'ice', L.text(broken === 1 ? '{card} breaks {n} subroutine' : '{card} breaks {n} subroutines',
        { card: L.card(p), n: broken }), !!creditsPaid && L.amount('credits', L.credits(creditsPaid)))
    : L.line('runner', 'ice', cost < 0
        ? L.text(broken === 1 ? 'Runner spends {clicks} and breaks {n} subroutine' : 'Runner spends {clicks} and breaks {n} subroutines',
          { clicks: L.clicks(-cost), n: broken })
        : L.text(broken === 1 ? 'Runner spends {credits} and breaks {n} subroutine' : 'Runner spends {credits} and breaks {n} subroutines',
          { credits: L.credits(cost), n: broken }), result ? L.card(ice) : L.msg('ice'))
  const origin = result && action && { ...cardOrigin(result.source, undefined, p.uid), action }
  const entry = g.report({ kind: 'run', side: 'runner', break: result }, text, undefined, undefined, origin)
  if (cost && cost < 0) g.transcript.detail(entry, { kind: 'clicks', side: 'runner', amount: cost })
  if (creditsPaid || (cost && cost > 0)) g.resources.claim(entry, 'break', p === ice ? undefined : p)
  if (!broken) return
  const full = !r.boosts.fullyBroken && allBroken
  if (full) r.boosts.fullyBroken = 1
  const onBreak = def(p).breaker?.onBreak
  if (onBreak) return yield* breakEvent.resolve({ g, r, p, full }, onBreak(g, p, ice))
  return yield* emitBreak({ g, r, p, full })
}

const breakEvent = mechanic('subroutine-break', emitBreak, child => child.choosing('active-player-draw', 'inactive-player-draw') || child.draw || child.trash || child.paying)
function* emitBreak({ g, r, p, full }: { g: Match; r: Run; p: Piece; full: boolean }): Flow {
  if (full) {
    return yield* g.triggers({
      event: 'break',
      target: p,
      batch: [
        { event: 'break', target: p },
        { event: 'fullBreak', target: r.subs.every((s) => s.by === p) ? p : undefined },
      ],
    })
  } else return yield* g.emit('break', p)
}
export function* fireSub(g: Match, ice: Piece, s: Subroutine, encounter?: Encounter, instruction: Subroutine = replacementSub(g) ?? s): Flow {
  const r = g.run
  const { labelMessage } = describeSub(instruction, r?.ice === ice ? r.flags.noEtr : undefined)
  const action = g.cardAction(ice, 'subroutine')
  let replacedBy: { id: string; uid: string } | undefined
  if (instruction !== s) replacementSub(g, p => {
    if (def(p).replacementSub === instruction && publicCard(p)) replacedBy = { id: p.id, uid: p.uid }
  })
  const entry = g.report({ kind: 'run', side: 'corp', ...(replacedBy && { replacedBy }) },
    L.source(ice, labelMessage), undefined, undefined, { ...g.resources.cardOrigin(ice), action })
  const standalone = encounter ? undefined : g.cascades.begin(ice, true)
  const resolution = encounter?.cascade ?? standalone
  const row = resolution?.resolve(s, instruction, entry, r?.ice === ice ? r.flags.noEtr : undefined)
  const added = instruction !== s || s.native === false || (!s.native && !!r?.subs.some(q => q === s))
  const blocksSpend = ice.rezzed && !!def(ice).blocksSubSpending?.(g)
  const ability = g.controlled('corp', () => instruction.effect(g, ice), ice, undefined, { row, blocksSpend, added, action })
  const arrow = row ? { row } : { instruction }
  const fired = encounter ? { ...encounter, ...arrow } : { g, standaloneIce: ice, standalone, ...arrow }
  return yield* firing.resolve(fired, ability)
}

type Fired = Encounter & { standaloneIce?: Piece; standalone?: Resolution; row?: CascadeRow; instruction?: Subroutine }

// A copied or granted arrow is identified by the rule that supplied it,
// independently of the ice that fired it. Never rebuild the list of subs.
function checkFired(child: Interruption, state: Fired) {
  const { row, instruction, standaloneIce, standalone, cascade } = state
  if (!!row === !!instruction || standalone && !standaloneIce || cascade && standaloneIce) return false
  const view = (standalone ?? cascade)?.view
  if (!!view !== !!row || view && (view.complete || !view.rows.includes(row!) || row!.status !== 'resolving' ||
      !!view.standalone !== !!standaloneIce)) return false
  const fired = instruction ?? (row as LiveCascadeRow).instruction
  const rule = fired instanceof EncounterRow ? fired.instruction : fired
  const definition = ruleIndex().subroutines.get(rule)
  if (!definition) return false
  const { ref: [print, arrow], during } = definition
  const { control } = child.parent
  if (!control) {
    // A pending run stop has already left the ability's control.
    const stop = child.child?.state as { event?: string; row?: CascadeRow; source?: Piece } | undefined
    return child.mechanic === 'run-interrupt' && stop?.event === 'wouldEndRun' && stop.row === row &&
      (!standaloneIce || stop.source === standaloneIce) && (!view || view.ice.id === stop.source?.id)
  }
  const source = control.source
  if (!control.subroutine || control.side !== 'corp' || typeof source !== 'object' ||
      standaloneIce && source.card !== standaloneIce ||
      view && (view.ice.id !== source.card.id || source.slot && view.ice.uid !== source.slot)) return false
  // A compound ability belongs to the printed instruction even when
  // another ice fired it. The physical source is always the firing ice.
  const owner = child.child ? child.card : child.position.choice.card
  // Rebalanced prints can delegate the continuation to the original
  // instruction without changing either the firing ice or the trace.
  if (owner && !declaresRule(print, owner)) return false
  if (owner && child.selection.p && child.selection.p !== source.card) return false
  if (child.card && 'arrow' in child.selection && child.selection.arrow !== arrow) return false
  if (during) return during(child, source.card)
  return !child.card && (!!owner || child.ability)
}

// Compare open public rows with their private owners in causal order.
// A dropped outer owner cannot be detected by inspecting its child alone.
export function validateFiredParents(game: Match, { active }: Position) {
  const open = game.cascades.pending
  let seen = 0
  for (const { owner, state } of active) {
    if (!('mechanic' in owner) || (owner.mechanic !== 'subroutine' && owner.mechanic !== 'encounter')) continue
    const { row, standalone, cascade } = state as Fired
    const resolution = standalone ?? cascade
    if (resolution && (open[seen++] !== resolution.view || !resolution.matches(row)))
      throw Error('Invalid firing subroutine order or status')
  }
  if (seen !== open.length) throw Error('Missing firing subroutine')
}

function closeInstruction({ g, standalone, cascade, row }: Fired, aborted: boolean) {
  // Lethal damage still leaves its consequence in the public cascade.
  if (row) row.status = 'fired'
  g.cascades.finish(standalone)
  if (aborted) g.cascades.finish(cascade)
}

// The fired subroutine owns its outstanding end-run attempt and public
// cascade. The attempt is consumed by resolveEndRun before its interrupts.
const firing = mechanic('subroutine', function* (data: Fired): Flow {
  const { g } = data
  if (g.run?.wouldEnd) return yield* firing.resolve(data, g.resolveEndRun())
  closeInstruction(data, false)
  if (g.run) g.run.flags.resolved = (g.run.flags.resolved || 0) + 1
  if (data.standaloneIce) return yield* g.emit('fire', data.standaloneIce)
  const { standaloneIce, standalone, row, instruction, ...encounter } = data
  return yield* encounterTiming.resolve({ ...encounter, event: 'fire' }, g.emit('fire', g.run!.ice!))
}, (child, state) => checkFired(child, state), (data, aborted) => {
  if (aborted) closeInstruction(data, true)
})

// A normal encounter owes a pass on its original server. A forced one
// restores an outer encounter instead. Nested runs and encounters restore
// the active run and ice before the enclosing obligation can resume.
type Encounter = {
  g: Match; first?: boolean; cascade?: Resolution; offRun?: boolean
  passing?: Site; previousRun?: Run
  outer?: Pick<Run, 'ice' | 'phase' | 'subs' | 'beforeSubs' | 'boosts'> & { bypass: number | null; noEtr: number | null }
}

export function* encounterIce(g: Match, ice: Piece, passing?: Site, previousRun?: Run): Flow {
  const standalone = !g.run || undefined
  const r = g.run ??= offRun(ice.server!)
  const outer = r.phase !== 'approach-ice' || r.ice !== ice
    ? { ice: r.ice, phase: r.phase, subs: r.subs, beforeSubs: r.beforeSubs, boosts: r.boosts,
        bypass: r.flags.bypass ?? null, noEtr: r.flags.noEtr ?? null }
    : undefined
  if (outer) {
    r.boosts = bag()
    r.flags.forcedDepth = (r.flags.forcedDepth || 0) + 1
  }
  r.ice = ice
  if (r.flags.doubleNext) {
    r.boosts.double = r.flags.doubleNext
    delete r.flags.doubleNext
  }
  if (r.flags.nextUnresolved) {
    r.boosts.skipFirst = r.flags.nextUnresolved
    delete r.flags.nextUnresolved
  }
  if (r.flags.nextNoBreak) {
    delete r.flags.nextNoBreak
    r.boosts.noBreak = 1
  }
  delete r.flags.jackUntilEncounter
  r.flags.bypass = 0
  r.flags.noEtr = 0
  g.flags.encounters = (g.flags.encounters || 0) + 1
  r.flags.encounters = (r.flags.encounters || 0) + 1
  if (r.persistent?.length) r.boosts.encounterIndex = r.flags.encounters
  r.lastEncountered = ice.marks
  r.beforeSubs = undefined
  r.phase = 'encounter-ice'
  for (const source of r.persistent ?? []) {
    if (!source.marks.grantNext || source.marks.applied) continue
    const sub = def(source).encounterGrantedSub
    if (!sub) continue
    source.marks.applied = 1
    ;((r.gainedSubs ??= {})[ice.uid] ??= []).push(sub)
  }
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  const first = !g.flags['encountered:' + ice.server] || undefined
  g.flags['encountered:' + ice.server] = 1
  if (first) g.firstEncounters.push(ice)
  // Ordinary traversal can still be inside a run event's effect.
  const via = passing ? [] : g.attribution()
  g.report({ kind: 'run', side: 'runner' }, L.line('runner', 'ice', L.text('Encounter {card}', { card: L.card(ice) }), ...via))
  r.flags.preventEncounter = 0
  const triggers = g.triggers({ event: 'encounter', target: ice, intrinsic: encounterAbility(g, ice) && true })
  return yield* encounterTiming.resolve({
    g, first, outer, offRun: standalone, passing, previousRun, event: 'encounter',
  }, triggers)
}

type EncounterProgress = Encounter & (
  | { event: 'encounter' | 'bypass' | 'fire' | 'encounterEnd' }
  | { window: 'encounter-ice' }
)

const encounterTiming = mechanic('encounter', function* (state: EncounterProgress): Flow {
  const { g } = state
  if ('window' in state) {
    const { window, ...encounter } = state
    const r = g.run!
    // Reactions to bypassing happen before the Runner passes this ice.
    if (r.flags.bypass)
      return yield* encounterTiming.resolve({ ...encounter, event: 'bypass' }, g.emit('bypass', r.ice!))
    return yield* nextSub(encounter)
  }
  const { event, ...encounter } = state
  switch (event) {
    case 'encounter':
      return yield* encounterTiming.resolve({ ...encounter, window: 'encounter-ice' }, g.window('encounter-ice'))
    case 'fire': return yield* nextSub(encounter)
    case 'bypass': return yield* finishEncounter(encounter)
    case 'encounterEnd': return yield* leaveEncounter(encounter)
  }
}, (child, state) =>
  'window' in state ? child.window(state.window) : child.event === state.event, ({ g, cascade }, aborted) => {
  if (aborted) g.cascades.finish(cascade)
})

function* nextSub(encounter: Encounter): Flow {
  const { g } = encounter
  const r = g.run!, ice = r.ice!
  if (r.ended || r.flags.redirected || !ice.rezzed || r.flags.bypass) return yield* finishEncounter(encounter)
  refreshSubs(g)
  const live = liveSubs(encounter)
  if (!live.length) return yield* finishEncounter(encounter)
  if (r.boosts.orderedSubs) {
    live.sort((a, b) => orderRank(r, b) - orderRank(r, a))
  } else if (live.length > 1 && g.mod('chooseFiringOrder')) return yield* firingOrder(encounter)
  return yield* fireNext(encounter, live[0])
}

const liveSubs = ({ g }: Encounter) => g.run!.subs.slice(g.run!.boosts.skipFirst || 0).filter(s => !s.broken && !s.fired)
// Street Magic commits the entire order before any subroutine fires.
const rankKey = (r: Run, s: Run['subs'][number]) => 'order:' + r.subs.indexOf(s)
const orderRank = (r: Run, s: Run['subs'][number]) => r.boosts[rankKey(r, s)] || 0
const unorderedSubs = (e: Encounter) => liveSubs(e).filter(s => !orderRank(e.g.run!, s))
const firingOrder = ask({ choose: 'firing-order' }, (encounter: Encounter) => {
  const { g } = encounter
  return g.choose('runner', msg('Choose a subroutine'), unorderedSubs(encounter).map(s => {
    const index = g.run!.subs.indexOf(s)
    return { value: index, orderSub: index, ...labeled(describeSub(replacementSub(g) ?? s).labelMessage) }
  }), g.run!.ice)
}, function* (encounter, i): Flow {
  const r = encounter.g.run!, rows = unorderedSubs(encounter)
  r.boosts[rankKey(r, rows[i])] = rows.length
  if (rows.length > 2) return yield* firingOrder(encounter)
  r.boosts[rankKey(r, rows[1 - i])] = 1
  r.boosts.orderedSubs = 1
  return yield* nextSub(encounter)
})

function* fireNext(encounter: Encounter, s: Run['subs'][number]): Flow {
  const { g } = encounter, r = g.run!, ice = r.ice!
  encounter.cascade ??= g.cascades.begin(ice)
  const replacement = replacementSub(g)
  encounter.cascade?.sync(r.subs, replacement, r.flags.noEtr)
  settleSub(s, replacement, r.flags.noEtr)
  s.fired = true
  if (r.flags.blockFirstSub) {
    delete r.flags.blockFirstSub
    return yield* nextSub(encounter)
  }
  return yield* fireSub(g, ice, s, encounter, replacement ?? s)
}

function* finishEncounter({ first, cascade, ...encounter }: Encounter): Flow {
  const { g, outer } = encounter
  const r = g.run!, ice = r.ice!
  g.cascades.finish(cascade)
  if (!outer) r.flags.lastFullyBroken = r.boosts.fullyBroken || 0
  if (first) g.firstEncounters.pop()
  return yield* encounterTiming.resolve({ ...encounter, event: 'encounterEnd' }, g.emit('encounterEnd', ice))
}

function* leaveEncounter({ g, outer, offRun, passing, previousRun }: Encounter): Flow {
  const r = g.run!
  r.flags.noEtr = 0
  r.boosts = bag()
  if (outer) {
    if (r.flags.offRun && outer.phase !== 'encounter-ice') r.ended = false
    r.ice = outer.ice
    r.phase = outer.phase
    r.subs = outer.subs
    r.beforeSubs = outer.beforeSubs
    r.boosts = outer.boosts
    if (outer.bypass === null) delete r.flags.bypass
    else r.flags.bypass = outer.bypass
    if (outer.noEtr === null) delete r.flags.noEtr
    else r.flags.noEtr = outer.noEtr
    // CR 6.5.9d: change the underlying run's target immediately,
    // but finish every forced encounter before approaching it.
    if (!--r.flags.forcedDepth && r.flags.redirectAfterEncounter) {
      delete r.flags.redirectAfterEncounter
      r.flags.redirected = 1
    }
  }
  if (offRun) g.run = undefined
  if (passing) return yield* passIce({ g, site: passing, previousRun })
}

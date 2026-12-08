import { reply, domainQuestion, mechanic, type Position } from './effects.ts'
import type { Interruption } from './interruption.ts'
import type { CascadeRow } from '../types.ts'
import { cardName, labeled, msg } from './messages.ts'
import * as L from './logMessages.ts'
import { promptFields, choiceValue, type Flow, type Game, type Piece, type Run, type Site, type Subroutine, type Option } from './api.ts'
import type { Match } from './match.ts'
import { def, encounterAbility, sub, title } from './pieces.ts'
import { passIce } from './run.ts'
import { bag, offRun } from './state.ts'
import { describeSub, EncounterRow, iceSubs, refreshSubs, replacementSub, settleSub, subroutineDefinitions } from './encounterSubs.ts'
import { isVisible } from './projection.ts'
import type { LiveCascadeRow, Resolution } from './cascades.ts'

export function subs(g: Game, ice: Piece) {
  const base = iceSubs(g, ice)
  if (ice.marks.suppressHost) return base
  const r = g.run
  const before = r?.phase === 'encounter-ice' && r.ice === ice ? r.beforeSubs : undefined
  const extra = r?.gainedSubs?.[ice.uid]
  return before || extra ? [...(before ?? []), ...base, ...(extra ?? [])] : base
}
export function printedLeft(g: Game, ice: Piece, source: Piece) {
  const key = 'printedLimit:' + ice.uid
  const limit = Math.min(
    def(ice).maxPrintedBreak?.(g, ice, source) ?? Infinity,
    g.run?.flags[key] ?? Infinity,
    g.run?.boosts[key] ?? Infinity,
  )
  return limit === Infinity
    ? limit
    : Math.max(0, limit - g.run!.subs.filter((s) => s.native && s.broken).length)
}
export function breakLimit(g: Game, ice: Piece, source: Piece) {
  const left = g.printedLeft(ice, source)
  const max = def(ice).maxBreak?.(g, ice, source) ?? Infinity
  if (left === Infinity) return max
  return Math.min(max, left + g.run!.subs.filter((s) => !s.native && !s.broken && !s.fired).length)
}
export function* breakSubs(g: Match, p: Piece, n: number, auto?: true | Run['subs'], creditsPaid = 0): Flow {
  if (g.run?.flags['noBreak' + p.uid] || (!sub(p, 'icebreaker') && g.mod('nonBreaker', p))) return
  const r = g.run!,
    ice = r.ice!
  const remaining = (Array.isArray(auto) ? auto : r.subs).filter((s) => !s.broken && !s.fired)
  n = Math.min(n, remaining.length, g.breakLimit(ice, p))
  if (!n || (p.owner === 'runner' && g.mod('preventBreak', ice))) return
  return yield* chooseBreak({ g, r, p, n, creditsPaid, indices: [] }, auto ? remaining : undefined)
}

type Breaking = {
  g: Match; r: Run; p: Piece; n: number; creditsPaid: number; indices: number[]
}

function breakable({ g, r, p }: Breaking, candidates = r.subs) {
  const printed = g.printedLeft(r.ice!, p)
  return candidates.filter(s => !s.broken && !s.fired && (printed || !s.native))
}

function* chooseBreak(data: Breaking, automatic?: Run['subs']): Flow {
  while (data.indices.length < data.n) {
    const remaining = breakable(data, automatic)
    if (!remaining.length) break
    if (!automatic && (remaining.length > 1 || data.indices.length > 0))
      return yield* breakChoice(data)
    recordBreak(data, remaining[0])
  }
  return yield* finishBreak(data)
}

const onBreakChoice = reply(function* (data: Breaking, i: number): Flow {
  const chosen = breakable(data)[i]
  if (!chosen) return yield* finishBreak(data)
  recordBreak(data, chosen)
  return yield* chooseBreak(data)
})

const breakChoice = domainQuestion({ choose: 'break-subroutine' }, (data: Breaking) => {
  const { g, r, p, indices } = data
  const ice = r.ice!, remaining = breakable(data), replacement = replacementSub(g)
  const options: Option[] = remaining.map((s) => {
    const subIndex = r.subs.indexOf(s)
    const { labelMessage } = describeSub(replacement ?? s, r.flags.noEtr)
    return { kind: 'choice', ...labeled(msg('↳ {0}', labelMessage)), subIndex, [choiceValue]: 'sub/' + ice.uid + '/' + subIndex }
  })
  if (indices.length) options.push({ kind: 'choice', ...labeled(msg('Done')), mode: 'done', [choiceValue]: 'done' })
  return { side: 'runner', phase: 'choice', ...promptFields(msg('Break a subroutine · {0}', cardName(title(ice)))), focus: p, options }
}, onBreakChoice)

function recordBreak({ g, p, r, indices }: Breaking, s: Run['subs'][number]) {
  settleSub(s, replacementSub(g), r.flags.noEtr)
  s.by = p
  s.broken = true
  indices.push(r.subs.indexOf(s))
  r.flags.broken = (r.flags.broken || 0) + 1
}

function* finishBreak({ g, r, p, creditsPaid, indices }: Breaking): Flow {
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
  const text = cost === undefined
    ? L.line(p.owner, 'ice', L.text(broken === 1 ? '{card} breaks {n} subroutine' : '{card} breaks {n} subroutines',
        { card: L.card(title(p)), n: broken }), !!creditsPaid && L.amount('credits', L.credits(creditsPaid)))
    : L.line('runner', 'ice', cost < 0
        ? L.text(broken === 1 ? 'Runner spends {clicks} and breaks {n} subroutine' : 'Runner spends {clicks} and breaks {n} subroutines',
          { clicks: L.clicks(-cost), n: broken })
        : L.text(broken === 1 ? 'Runner spends {credits} and breaks {n} subroutine' : 'Runner spends {credits} and breaks {n} subroutines',
          { credits: L.credits(cost), n: broken }), result ? L.card(title(ice)) : L.msg('ice'))
  g.report({ kind: 'run', side: 'runner', break: result }, text)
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
  g.report({ kind: 'run', side: 'corp' }, L.source(title(ice), labelMessage))
  const added = s.native === false || (!s.native && !!r?.subs.some(q => q === s))
  const blocksSpend = ice.rezzed && !!def(ice).blocksSubSpending?.(g)
  const standalone = encounter ? undefined : g.cascades.begin(ice, true)
  const resolution = encounter?.cascade ?? standalone
  const row = resolution?.resolve(s, instruction, r?.ice === ice ? r.flags.noEtr : undefined)
  const ability = g.controlled('corp', () => instruction.effect(g, ice), ice, undefined, { row, blocksSpend, added })
  const arrow = row ? { row } : { instruction }
  const fired = encounter ? { ...encounter, ...arrow } : { g, standaloneIce: ice, standalone, ...arrow }
  return yield* firing.resolve(fired, ability)
}

type Fired = Encounter & { standaloneIce?: Piece; standalone?: Resolution; row?: CascadeRow; instruction?: Subroutine }

let definitions: ReturnType<typeof subroutineDefinitions> | undefined

// A copied or granted arrow is identified by the rule that supplied it,
// independently of the ice that fired it. Never rebuild the list of subs.
function checkFired(child: Interruption, state: Fired) {
  const { row, instruction, standaloneIce, standalone, cascade } = state
  if (!!row === !!instruction || standalone && !standaloneIce || cascade && standaloneIce) return false
  const view = (standalone ?? cascade)?.view
  if (!!view !== !!row || view && (view.complete || !view.rows.includes(row!) || row!.status !== 'resolving' ||
      !!view.standalone !== !!standaloneIce)) return false
  const fired = instruction ?? (row as LiveCascadeRow).instruction
  const ref = (definitions ??= subroutineDefinitions()).get(fired instanceof EncounterRow ? fired.instruction : fired)
  if (!ref) return false
  const [print, arrow] = ref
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
  if (child.card && (child.card !== print || child.selection.p && child.selection.p !== source.card)) return false
  if (child.mechanic === 'subroutine') {
    const nested = child.child!.state as Fired
    return print === 'mycoweb' && (arrow === 3 || arrow === 4) && !!nested.standaloneIce &&
      nested.standaloneIce !== source.card
  }
  if (child.choice === 'pay-ice-toll')
    return child.position.choice.card === print && child.position.choice.ordinal === arrow && child.selection.p === source.card
  if (child.mechanic === 'ice-trash-cost')
    return print === 'boto' && arrow !== 1 && Reflect.get(child.selection, 'print') === print && child.selection.p === source.card
  if (child.mechanic === 'trace' || child.choice === 'bid' && child.position.choice.contest === 'trace') {
    const origin = Reflect.get(child.selection, 'origin')
    const number = print === 'winchester' ? [null, 'trash-program', 'trash-hardware', 'end-run'].indexOf(String(arrow)) : arrow
    return origin?.print === print && origin.arrow === number && child.selection.p === source.card
  }

  // Compound arrows must own their unfinished consequence. A tail effect
  // can run directly once that obligation has been discharged.
  const owned = child.card === print
  const numbered = owned && Reflect.get(child.selection, 'arrow') === arrow
  switch (print) {
    case 'tyr': return arrow === 2 ? numbered : arrow === 1 && child.damage
    case 'tributary':
      if (arrow === 1) return numbered || child.install ||
        child.choosing('install-ice-from-hq', 'different-server') && child.selection.p === source.card
      break
    case 'empiricist':
      if (arrow === 1) return numbered || child.choice === 'hq-card-for-top-of-rd' && child.selection.p === source.card
      if (arrow === 2) return numbered || child.tag
      break
    case 'vicsek': return numbered || (arrow === 1 ? child.tag : child.trash)
    case 'diviner': return arrow === 1 && owned
    case 'karuna':
      if (arrow === 1) return owned || child.choice === 'jack-out' && child.selection.p === source.card ||
        child.mechanic === 'run-interrupt' && Reflect.get(child.selection, 'event') === 'jackOut'
      break
    case 'knowledge_seeker': return arrow === 2 && owned && Reflect.get(child.selection, 'action') === 'arrange'
    case 'stick_and_poke': return owned || child.draw
    case 'saisentan': return owned
  }
  if (child.choice && child.position.choice.card) {
    if (child.position.choice.card !== print) return false
    if (child.choice === 'trash-to-continue-run') return Reflect.get(child.selection, 'ice') === source.card
    return !child.selection.p || child.selection.p === source.card
  }
  return !child.card && child.ability
}

// Compare open public rows with their private owners in causal order.
// A dropped outer owner cannot be detected by inspecting its child alone.
export function validateFiredParents(game: Match, { active }: Position) {
  const open = game.cascades.pending
  let seen = 0
  for (const [index, { owner, state }] of active.entries()) {
    if ('mechanic' in owner) {
      if (owner.mechanic !== 'subroutine' && owner.mechanic !== 'encounter') continue
      const { row, standalone, cascade } = state as Fired
      const resolution = standalone ?? cascade
      if (resolution && (open[seen++] !== resolution.view || !resolution.matches(row)))
        throw Error('Invalid firing subroutine order or status')
    } else if (['tyr', 'tributary', 'empiricist', 'vicsek', 'diviner', 'karuna', 'stick_and_poke', 'saisentan'].includes(owner.card) ||
        owner.card === 'knowledge_seeker' && Reflect.get(state, 'action') === 'arrange') {
      const parent = active[index - 1]?.owner
      if (!parent || !('mechanic' in parent) || parent.mechanic !== 'subroutine')
        throw Error('Missing firing subroutine')
    }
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
  r.flags.bypass = 0
  r.flags.noEtr = 0
  g.flags.encounters = (g.flags.encounters || 0) + 1
  r.flags.encounters = (r.flags.encounters || 0) + 1
  r.lastEncountered = ice.marks
  r.beforeSubs = undefined
  r.phase = 'encounter-ice'
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  const first = !g.flags['encountered:' + ice.server] || undefined
  g.flags['encountered:' + ice.server] = 1
  if (first) g.firstEncounters.push(ice)
  g.report({ kind: 'run', side: 'runner' }, L.line('runner', 'ice', L.text('Encounter {card}', { card: L.card(title(ice)) })))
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
  const s = r.subs.find((t) => !t.broken && !t.fired)
  if (!s) return yield* finishEncounter(encounter)
  encounter.cascade ??= g.cascades.begin(ice)
  const replacement = replacementSub(g)
  encounter.cascade?.sync(r.subs, replacement, r.flags.noEtr)
  settleSub(s, replacement, r.flags.noEtr)
  s.fired = true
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

import { after, follow, question, request } from './effects.ts'
import type { CascadeRow } from '../types.ts'
import { cardName, labeled, msg } from './messages.ts'
import * as L from './logMessages.ts'
import { promptFields, choiceValue, type Flow, type Game, type Piece, type Run, type Subroutine, type Option } from './api.ts'
import type { Match } from './match.ts'
import { def, encounterAbility, sub, title } from './pieces.ts'
import { bag, offRun } from './state.ts'
import { describeSub, refreshSubs, replacementSub } from './encounterSubs.ts'
import { isVisible } from './projection.ts'
import type { Resolution } from './cascades.ts'

export function subs(g: Game, ice: Piece) {
  const base = iceSubs(g, ice)
  if (ice.marks.suppressHost) return base
  const r = g.run
  const before = r?.phase === 'encounter-ice' && r.ice === ice ? r.beforeSubs : undefined
  const extra = r?.gainedSubs?.[ice.uid]
  return before || extra ? [...(before ?? []), ...base, ...(extra ?? [])] : base
}
function iceSubs(g: Game, ice: Piece): Subroutine[] {
  const subs = (!ice.rezzed ? def(ice).printedSubs : undefined) ?? def(ice).subs ?? []
  if (typeof subs === 'function') return subs(g, ice)
  // A quoted subroutine in an ability (e.g. Starlit Knight) isn't a
  // printed arrow. Granted subroutines bring their own labels.
  const arrow = '[subroutine]'
  const labels = ice.card.text.split('\n')
    .filter(line => line.startsWith(arrow))
    .map(line => line.slice(arrow.length).trim())
  return subs.map((effect, i) => ({ label: labels[i] ?? 'Subroutine ' + (i + 1), effect }))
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
  return yield* chooseBreak({ g, r, ice, p, n, auto: !!auto, creditsPaid, remaining, indices: [], replacement: replacementSub(g) })
}

type Breaking = {
  g: Match; r: Run; ice: Piece; p: Piece; n: number; auto: boolean; creditsPaid: number
  remaining: Run['subs']; indices: number[]; replacement?: Subroutine
}

const breakChoice = question('break', 'subroutine', ({ r, p, ice, remaining, indices, replacement }: Breaking) => {
  const options: Option[] = remaining.map((s) => {
    const subIndex = r.subs.indexOf(s)
    const { labelMessage } = describeSub(replacement ?? s, r.flags.noEtr)
    return { kind: 'choice', ...labeled(msg('↳ {0}', labelMessage)), subIndex, [choiceValue]: 'sub/' + ice.uid + '/' + subIndex }
  })
  if (indices.length) options.push({ kind: 'choice', ...labeled(msg('Done')), mode: 'done', [choiceValue]: 'done' })
  return { side: 'runner', phase: 'choice', ...promptFields(msg('Break a subroutine · {0}', cardName(title(ice)))), focus: p, options }
})

function* chooseBreak(data: Breaking): Flow {
  const { g, ice, p, n, auto, remaining, indices } = data
  while (indices.length < n) {
    if (!g.printedLeft(ice, p)) {
      for (let j = remaining.length - 1; j >= 0; j--) if (remaining[j].native) remaining.splice(j, 1)
    }
    if (!auto && (remaining.length > 1 || indices.length > 0)) {
      return yield* follow(request(breakChoice, data), onBreakChoice, data)
    }
    recordBreak(data, 0)
  }
  return yield* finishBreak(data)
}

const onBreakChoice = after('break', 'selection', function* (data: Breaking, i: number): Flow {
  if (i === data.remaining.length) return yield* finishBreak(data)
  recordBreak(data, i)
  return yield* chooseBreak(data)
})

function recordBreak({ p, r, indices, remaining, replacement }: Breaking, i: number) {
  const s = remaining.splice(i, 1)[0]
  s.settled = describeSub(replacement ?? s, r.flags.noEtr)
  s.by = p
  s.broken = true
  indices.push(r.subs.indexOf(s))
  r.flags.broken = (r.flags.broken || 0) + 1
}

function* finishBreak({ g, r, p, ice, creditsPaid, indices }: Breaking): Flow {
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
  if (onBreak) return yield* follow(onBreak(g, p, ice), afterBreaker, { g, r, p, full })
  return yield* emitBreak({ g, r, p, full })
}

const afterBreaker = after('break', 'breaker', emitBreak)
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
export function* fireSub(g: Match, ice: Piece, s: Subroutine, encounter?: Resolution, instruction: Subroutine = replacementSub(g) ?? s): Flow {
  const r = g.run
  const { labelMessage } = describeSub(instruction, r?.ice === ice ? r.flags.noEtr : undefined)
  g.report({ kind: 'run', side: 'corp' }, L.source(title(ice), labelMessage))
  const added = r?.boosts.addedSub
  if (r) r.boosts.addedSub = +(s.native === false || (!s.native && r.subs.some((q) => q === s)))
  const prior = g.flags.noSpend
  if (ice.rezzed && def(ice).blocksSubSpending?.(g)) g.flags.noSpend = 1
  const resolution = encounter ?? g.cascades.begin(ice, true)
  const row = resolution?.resolve(s, labelMessage)
  const controlled = g.controlled('corp', () => instruction.effect(g, ice), ice, undefined, { row })
  const firing = follow(controlled, afterInstruction, { g, r, prior, added })
  return yield* follow(firing, afterFire, { g, r, ice, standalone: !encounter, resolution, row })
}

type Spending = { g: Match; r?: Run; prior: number; added?: number }
const afterInstruction = after('subroutine', 'instruction', function* ({ g }: Spending): Flow {
  return yield* g.resolveEndRun()
}, ({ g, r, prior, added }) => {
  g.flags.noSpend = prior
  if (r) r.boosts.addedSub = added || 0
})

type Fired = { g: Match; r?: Run; ice: Piece; standalone: boolean; resolution?: Resolution; row?: CascadeRow }
const afterFire = after('subroutine', 'fire', function* ({ g, r, ice }: Fired): Flow {
  if (r) r.flags.resolved = (r.flags.resolved || 0) + 1
  return yield* g.emit('fire', ice)
}, ({ g, standalone, resolution, row }) => {
  // Even lethal damage leaves the subroutine's consequence in the cascade.
  if (row) row.status = 'fired'
  if (standalone) g.cascades.finish(resolution)
})

type Encounter = {
  g: Match; r: Run; ice: Piece; first: boolean; cascade?: Resolution
  outer?: Pick<Run, 'ice' | 'phase' | 'subs' | 'beforeSubs' | 'boosts'> & { bypass: number; noEtr: number }
}

export function* encounterIce(g: Match, ice: Piece): Flow {
  const r = g.run
  if (!r) {
    g.run = offRun(ice.server!)
    return yield* follow(g.encounterIce(ice), afterOffRun, { g })
  }
  const outer = r.phase !== 'approach-ice' || r.ice !== ice
    ? { ice: r.ice, phase: r.phase, subs: r.subs, beforeSubs: r.beforeSubs, boosts: r.boosts, bypass: r.flags.bypass, noEtr: r.flags.noEtr }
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
  r.subs = g.subs(ice).map((s) => ({ ...s, native: s.native ?? true, fired: false, broken: false }))
  const first = !g.flags['encountered:' + ice.server]
  g.flags['encountered:' + ice.server] = 1
  if (first) g.firstEncounters.push(ice)
  g.report({ kind: 'run', side: 'runner' }, L.line('runner', 'ice', L.text('Encounter {card}', { card: L.card(title(ice)) })))
  r.flags.preventEncounter = 0
  const triggers = g.triggers({ event: 'encounter', target: ice, extra: encounterAbility(g, ice) })
  return yield* follow(triggers, afterEncounterTrigger, { g, r, ice, first, outer })
}

const afterOffRun = after('encounter', 'offRun', function* ({ g }: { g: Match }): Flow {
  g.run = undefined
})

const afterEncounterTrigger = after('encounter', 'triggers', function* (encounter: Encounter): Flow {
  return yield* follow(encounter.g.window('encounter-ice'), afterWindow, encounter)
})

const afterWindow = after('encounter', 'window', function* (encounter: Encounter): Flow {
  const { g, r, ice } = encounter
  // Reactions to bypassing happen before the Runner passes this ice.
  if (r.flags.bypass) return yield* follow(g.emit('bypass', ice), afterBypass, encounter)
  return yield* follow(nextSub(encounter), afterCascade, encounter)
})

const onFired = after('encounter', 'subroutine', nextSub)
function* nextSub(encounter: Encounter): Flow {
  const { g, r, ice } = encounter
  if (r.ended || r.flags.redirected || !ice.rezzed || r.flags.bypass) return
  refreshSubs(g)
  const s = r.subs.find((t) => !t.broken && !t.fired)
  if (!s) return
  encounter.cascade ??= g.cascades.begin(ice)
  const replacement = replacementSub(g)
  encounter.cascade?.sync(r.subs, replacement, r.flags.noEtr)
  s.settled = describeSub(replacement ?? s, r.flags.noEtr)
  s.fired = true
  return yield* follow(fireSub(g, ice, s, encounter.cascade, replacement ?? s), onFired, encounter)
}

const afterBypass = after('encounter', 'bypass', finishEncounter)
const afterCascade = after('encounter', 'cascade', finishEncounter, ({ g, cascade }) => g.cascades.finish(cascade))
function* finishEncounter({ g, r, ice, first, outer }: Encounter): Flow {
  if (!outer) r.flags.lastFullyBroken = r.boosts.fullyBroken || 0
  if (first) g.firstEncounters.pop()
  return yield* follow(g.emit('encounterEnd', ice), afterEncounterEnd, { r, outer })
}

const afterEncounterEnd = after('encounter', 'end', function* ({ r, outer }: Pick<Encounter, 'r' | 'outer'>): Flow {
  r.flags.noEtr = 0
  r.boosts = bag()
  if (outer) {
    if (r.flags.offRun && outer.phase !== 'encounter-ice') r.ended = false
    r.ice = outer.ice
    r.phase = outer.phase
    r.subs = outer.subs
    r.beforeSubs = outer.beforeSubs
    r.boosts = outer.boosts
    r.flags.bypass = outer.bypass
    r.flags.noEtr = outer.noEtr
    // CR 6.5.9d: change the underlying run's target immediately,
    // but finish every forced encounter before approaching it.
    if (!--r.flags.forcedDepth && r.flags.redirectAfterEncounter) {
      delete r.flags.redirectAfterEncounter
      r.flags.redirected = 1
    }
  }
})
